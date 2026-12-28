use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use native_tls::TlsConnector;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::{Error, Message, Result};
use crate::config::Config;

#[derive(Deserialize)]
struct Action {
    method: String,
    path: String,
    required: Vec<String>,
    permission: Option<String>,
}

/// Sessão autenticada, guiada pelo catálogo `settings/endpoints.json`.
pub struct Client {
    pub config: Config,
    pub(super) tls: TlsConnector,
    actions: HashMap<String, Action>,
    http: ureq::Agent,
    session: Mutex<Option<String>>,
}

impl Client {
    pub fn new(config: Config, catalog: &str) -> Result<Self> {
        let tls = TlsConnector::builder()
            .danger_accept_invalid_certs(!config.iris.verify_tls)
            .danger_accept_invalid_hostnames(!config.iris.verify_tls)
            .build()?;
        let http = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(60))
            .redirects(0)
            .tls_connector(Arc::new(tls.clone()))
            .build();
        let actions = serde_json::from_str(&fs::read_to_string(catalog)?)?;
        Ok(Self { config, tls, actions, http, session: Mutex::new(None) })
    }

    /// Executa uma ação (docs/PARAMETROS.md) e devolve o corpo da resposta.
    pub fn api(&self, name: &str, params: Value) -> Result<Vec<u8>> {
        let (method, path, body) = self.prepare(name, params)?;
        let current = self.current_session();
        let mut session = match current {
            Some(session) => session,
            None => self.login(None)?,
        };
        let mut response = self.send(&method, &path, &session, body.as_ref());
        if matches!(response, Err(ureq::Error::Status(401, _))) {
            session = self.login(Some(&session))?;
            response = self.send(&method, &path, &session, body.as_ref());
        }
        match response {
            Ok(response) => {
                let mut data = Vec::new();
                response.into_reader().read_to_end(&mut data)?;
                Ok(data)
            }
            Err(ureq::Error::Status(code, response)) => {
                let text: String = response.into_string()?.chars().take(300).collect();
                Err(Error::Status(code, text))
            }
            Err(error) => Err(Error::Io(Box::new(error))),
        }
    }

    pub fn reply(&self, message: &Message, text: &str) -> Result<()> {
        self.api(
            "send",
            json!({
                "chatId": message.chat_id,
                // Caractere invisível: impede um parceiro de reagir a respostas.
                "text": format!("\u{200b}{text}"),
                "quotedMsgKey": message.key,
                "quotedBody": message.body,
                "senderParticipant": message.sender_id,
            }),
        )?;
        Ok(())
    }

    fn prepare(&self, name: &str, params: Value) -> Result<(String, String, Option<Value>)> {
        let invalid = |reason: String| Err(Error::Request(reason));
        let Some(action) = self.actions.get(name) else {
            return invalid(format!("Ação desconhecida: {name}"));
        };
        if let Some(permission) = action.permission.as_deref().filter(|p| !self.config.allows(p)) {
            return invalid(format!("'{name}' exige permissions.{permission} no config.json"));
        }
        let Value::Object(mut params) = params else {
            return invalid("Parâmetros: esperado um objeto JSON".into());
        };
        params.retain(|_, value| !value.is_null());
        if let Some(missing) = action.required.iter().find(|key| !params.contains_key(*key)) {
            return invalid(format!("'{name}' exige: {missing}"));
        }

        let mut path = action.path.clone();
        for key in params.keys().cloned().collect::<Vec<_>>() {
            let mark = format!("{{{key}}}");
            if path.contains(&mark) {
                let value = params.remove(&key).map(plain).unwrap_or_default();
                path = path.replace(&mark, &encode(&value));
            }
        }

        if action.method != "GET" && action.method != "DELETE" {
            return Ok((action.method.clone(), path, Some(Value::Object(params))));
        }
        append_query(&mut path, params);
        Ok((action.method.clone(), path, None))
    }

    // O Err do ureq carrega a resposta inteira, por isso é grande.
    #[allow(clippy::result_large_err)]
    fn send(
        &self,
        method: &str,
        path: &str,
        session: &str,
        body: Option<&Value>,
    ) -> std::result::Result<ureq::Response, ureq::Error> {
        let request = self
            .http
            .request(method, &format!("{}{path}", self.config.iris.url))
            .set("Authorization", &format!("Bearer {session}"));
        match body {
            Some(body) => request.send_json(body),
            None => request.call(),
        }
    }

    pub(super) fn current_session(&self) -> Option<String> {
        self.session.lock().expect("sessão envenenada").clone()
    }

    /// Renova a sessão, a menos que outra thread já tenha substituído `stale`.
    pub(super) fn login(&self, stale: Option<&str>) -> Result<String> {
        let mut session = self.session.lock().expect("sessão envenenada");
        if let Some(current) = session.as_deref().filter(|current| Some(*current) != stale) {
            return Ok(current.to_owned());
        }
        let server = &self.config.iris;
        if server.password.is_empty() {
            return Err(Error::Auth("defina IRIS_PASSWORD ou iris.password".into()));
        }
        let response = self
            .http
            .post(&format!("{}/login", server.url))
            .send_json(json!({ "username": server.username, "password": server.password }));
        let body: Value = match response {
            Ok(response) => response.into_json()?,
            Err(ureq::Error::Status(401, response)) => return Err(Error::Auth(response.into_string()?)),
            Err(error) => return Err(Error::Io(Box::new(error))),
        };
        let fresh = body["sessionId"]
            .as_str()
            .ok_or_else(|| Error::Request("Resposta de login sem sessionId".into()))?;
        *session = Some(fresh.to_owned());
        Ok(fresh.to_owned())
    }
}

/// Texto de um valor JSON, sem as aspas das strings.
fn plain(value: Value) -> String {
    match value {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

fn append_query(path: &mut String, params: Map<String, Value>) {
    for (index, (key, value)) in params.into_iter().enumerate() {
        path.push(if index == 0 { '?' } else { '&' });
        path.push_str(&encode(&key));
        path.push('=');
        path.push_str(&encode(&plain(value)));
    }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_reserved_and_multibyte_characters() {
        assert_eq!(encode("123@g.us"), "123%40g.us");
        assert_eq!(encode("ç"), "%C3%A7");
    }
}
