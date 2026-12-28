use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::Commands;

/// Evento da Iris acrescido dos campos de comando.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub chat_id: String,
    pub sender_id: String,
    #[serde(default)]
    pub sender_name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub is_group: bool,
    #[serde(default)]
    pub from_me: bool,
    pub key: Value,
    /// Demais campos do evento (mídia, citação, menções…).
    #[serde(flatten)]
    pub extra: Map<String, Value>,

    #[serde(skip_deserializing)]
    pub is_cmd: bool,
    #[serde(skip_deserializing)]
    pub prefix: String,
    #[serde(skip_deserializing)]
    pub command: String,
    #[serde(skip_deserializing)]
    pub arg: String,
    #[serde(skip_deserializing)]
    pub args: Vec<String>,
    #[serde(skip_deserializing)]
    pub is_owner: bool,
}

impl Message {
    pub fn parse(payload: Value, commands: &Commands) -> serde_json::Result<Self> {
        let mut message: Self = serde_json::from_value(payload)?;
        if let Some((prefix, rest)) = commands
            .prefixes
            .iter()
            .filter(|prefix| !prefix.is_empty())
            .find_map(|prefix| Some((prefix, message.body.strip_prefix(prefix.as_str())?)))
        {
            let rest = rest.trim_start();
            let (command, arg) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            message.prefix = prefix.clone();
            message.command = command.to_lowercase();
            message.arg = arg.trim_start().to_owned();
        }
        message.is_cmd = !message.command.is_empty();
        message.args = message.arg.split_whitespace().map(str::to_owned).collect();
        message.is_owner = commands.owners.iter().any(|owner| number(owner) == number(&message.sender_id));
        Ok(message)
    }
}

/// Parte do ID antes do domínio e do sufixo de dispositivo.
fn number(jid: &str) -> &str {
    jid.split(['@', ':']).next().unwrap_or(jid)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn splits_command_and_recognizes_owner() {
        let commands = Commands { prefixes: vec!["!".into()], owners: vec!["55".into()], unknown_reply: false, from_me: false };
        let payload = json!({"id": "1", "chatId": "c", "senderId": "55:3@s.whatsapp.net", "key": {}, "body": "!Api send  {\"a\": 1}"});
        let message = Message::parse(payload, &commands).unwrap();
        assert_eq!(message.command, "api");
        assert_eq!(message.arg, "send  {\"a\": 1}");
        assert!(message.is_owner);
    }
}
