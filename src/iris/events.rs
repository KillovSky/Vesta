//! Socket.IO (Engine.IO v4) sobre WebSocket.

use std::net::TcpStream;
use std::thread;
use std::time::Duration;

use serde_json::Value;
use tungstenite::client::IntoClientRequest;
use tungstenite::{client_tls_with_config, Connector, Message as Frame};

use super::{Client, Error, Message, Result};

/// Entrega cada mensagem recebida, reconectando com espera exponencial.
/// Só retorna quando o login é recusado.
pub fn listen(client: &Client, mut handle: impl FnMut(Message)) -> Error {
    let mut delay = 1;
    loop {
        let outcome = stream(client, &mut |message| {
            delay = 1;
            handle(message);
        });
        match outcome {
            Err(error @ Error::Auth(_)) => return error,
            Err(error) => eprintln!("Sem conexão ({error}). Nova tentativa em {delay}s."),
            Ok(()) => eprintln!("Conexão encerrada pela Iris. Nova tentativa em {delay}s."),
        }
        thread::sleep(Duration::from_secs(delay));
        delay = (delay * 2).min(60);
    }
}

/// Mantém uma conexão até a Iris encerrá-la ou algo falhar.
fn stream(client: &Client, handle: &mut impl FnMut(Message)) -> Result<()> {
    // A Iris pode ter reiniciado desde a última conexão, então a sessão é renovada.
    let session = client.login(client.current_session().as_deref())?;
    let base = &client.config.iris.url;
    let url = format!("{}/socket.io/?EIO=4&transport=websocket", base.replacen("http", "ws", 1));

    let mut request = url.into_client_request()?;
    let cookie = format!("terminal_sid={session}")
        .parse()
        .map_err(|_| Error::Request("Sessão inválida".into()))?;
    request.headers_mut().insert("Cookie", cookie);

    let authority = base.split("://").nth(1).unwrap_or(base);
    let default_port = if base.starts_with("https") { 443 } else { 80 };
    let address = match authority.contains(':') {
        true => authority.to_owned(),
        false => format!("{authority}:{default_port}"),
    };
    let tcp = TcpStream::connect(address)?;
    tcp.set_read_timeout(Some(Duration::from_secs(90)))?;
    let connector = Connector::NativeTls(client.tls.clone());
    let (mut socket, _) = client_tls_with_config(request, tcp, None, Some(connector))
        .map_err(|error| Error::Io(error.to_string().into()))?;

    loop {
        let Frame::Text(frame) = socket.read()? else { continue };
        let reply = match frame.as_str() {
            "2" => Some("3"),
            open if open.starts_with('0') => Some("40"),
            ack if ack.starts_with("40") => {
                println!("Conectado à Iris.");
                None
            }
            end if end.starts_with("41") || end.starts_with("44") => return Ok(()),
            event if event.starts_with("42") => {
                let (name, payload): (String, Value) = match serde_json::from_str(&event[2..]) {
                    Ok(pair) => pair,
                    Err(_) => continue, // eventos sem carga não interessam
                };
                match name.as_str() {
                    "error" => return Ok(()),
                    "whatsapp:message" => match Message::parse(payload, &client.config.commands) {
                        Ok(message) => handle(message),
                        Err(error) => eprintln!("Mensagem ilegível: {error}"),
                    },
                    _ => {}
                }
                None
            }
            _ => None,
        };
        if let Some(reply) = reply {
            socket.send(Frame::Text(reply.to_owned()))?;
        }
    }
}
