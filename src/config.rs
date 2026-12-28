use std::collections::HashMap;
use std::{env, fs};

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Config {
    pub iris: Server,
    pub commands: Commands,
    permissions: HashMap<String, bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub url: String,
    pub username: String,
    pub password: String,
    pub verify_tls: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commands {
    pub prefixes: Vec<String>,
    pub owners: Vec<String>,
    pub unknown_reply: bool,
    #[serde(default)]
    pub from_me: bool,
}

impl Config {
    /// Lê o arquivo e aplica as variáveis de ambiente `IRIS_*`.
    pub fn load(path: &str) -> crate::iris::Result<Self> {
        let mut config: Self = serde_json::from_str(fs::read_to_string(path)?.trim_start_matches('\u{feff}'))?;
        let server = &mut config.iris;
        for (variable, field) in [
            ("IRIS_URL", &mut server.url),
            ("IRIS_USERNAME", &mut server.username),
            ("IRIS_PASSWORD", &mut server.password),
        ] {
            if let Some(value) = env::var(variable).ok().filter(|value| !value.is_empty()) {
                *field = value;
            }
        }
        server.url.truncate(server.url.trim_end_matches('/').len());
        Ok(config)
    }

    pub fn allows(&self, permission: &str) -> bool {
        self.permissions.get(permission).copied().unwrap_or(false)
    }
}
