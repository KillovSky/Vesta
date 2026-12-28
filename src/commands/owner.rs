use serde_json::{json, Value};

use super::truncate;
use crate::iris::{Client, Error, Message, Result};

/// `!rsapi <ação> {json}` dá acesso a todo o catálogo.
pub fn api(client: &Client, message: &Message) -> Result<()> {
    let (name, raw) = message.arg.split_once(' ').unwrap_or((&message.arg, ""));
    let params: Value = match raw.trim() {
        "" => json!({}),
        raw => serde_json::from_str(raw).map_err(|_| Error::Request("JSON inválido".into()))?,
    };
    let data = client.api(name, params)?;
    let text = match name {
        "media" => format!("{} bytes", data.len()),
        _ => String::from_utf8_lossy(&data).into_owned(),
    };
    client.reply(message, &truncate(&text))
}
