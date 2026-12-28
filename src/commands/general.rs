use serde_json::{json, Value};

use super::{truncate, COMMANDS};
use crate::iris::{Client, Message, Result};

pub fn menu(client: &Client, message: &Message) -> Result<()> {
    let names: Vec<String> = COMMANDS.iter().map(|command| format!("{}{}", message.prefix, command.name)).collect();
    client.reply(message, &format!("Comandos Vesta:\n{}", names.join("\n")))
}

pub fn ping(client: &Client, message: &Message) -> Result<()> {
    client.api(
        "react",
        json!({
            "chatId": message.chat_id,
            "msgId": message.id,
            "emoji": "🏓",
            "remoteJid": message.key["remoteJid"],
            "senderId": message.sender_id,
        }),
    )?;
    client.reply(message, "Pong! (Rust)")
}

pub fn show_env(client: &Client, message: &Message) -> Result<()> {
    client.reply(message, &truncate(&serde_json::to_string_pretty(message)?))
}

pub fn group(client: &Client, message: &Message) -> Result<()> {
    if !message.is_group {
        return client.reply(message, "Use em um grupo.");
    }
    let data = client.api("group", json!({ "chatId": message.chat_id }))?;
    let response: Value = serde_json::from_slice(&data)?;
    let group = &response["group"];
    let text = format!(
        "{}: {} membros, prefixo {}",
        group["name"].as_str().unwrap_or("?"),
        group["memberCount"],
        group["prefix"].as_str().unwrap_or("?"),
    );
    client.reply(message, &text)
}
