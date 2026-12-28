//! Comunicação com a Iris: REST autenticado e eventos Socket.IO.

mod client;
pub mod events;
mod message;

pub use client::Client;
pub use message::Message;

#[derive(Debug)]
pub enum Error {
    /// Credenciais recusadas. Repetir a tentativa faz a Iris bloquear o IP.
    Auth(String),
    /// Pedido inválido antes de chegar à rede.
    Request(String),
    /// Resposta de erro da Iris.
    Status(u16, String),
    /// Falha de rede, disco ou formato.
    Io(Box<dyn std::error::Error + Send + Sync>),
}

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Auth(reason) => write!(f, "Login recusado pela Iris: {reason}"),
            Self::Request(reason) => f.write_str(reason),
            Self::Status(code, body) => write!(f, "HTTP {code} {body}"),
            Self::Io(source) => source.fmt(f),
        }
    }
}

macro_rules! io_errors {
    ($($source:ty),+) => {$(
        impl From<$source> for Error {
            fn from(error: $source) -> Self {
                Self::Io(error.into())
            }
        }
    )+};
}

io_errors!(std::io::Error, serde_json::Error, native_tls::Error, tungstenite::Error);
