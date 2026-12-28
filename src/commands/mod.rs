//! Registro e despacho de comandos.

mod general;
mod owner;

use crate::iris::{Client, Message, Result};

pub struct Command {
    pub name: &'static str,
    owner_only: bool,
    run: fn(&Client, &Message) -> Result<()>,
}

/// Para criar um comando, escreva a função e acrescente uma linha aqui.
pub const COMMANDS: &[Command] = &[
    Command { name: "rsmenu", owner_only: false, run: general::menu },
    Command { name: "rsping", owner_only: false, run: general::ping },
    Command { name: "rsenv", owner_only: false, run: general::show_env },
    Command { name: "rsgrupo", owner_only: false, run: general::group },
    Command { name: "rsapi", owner_only: true, run: owner::api },
];

const TRIGGERS: [&str; 2] = ["rust test 123 +@", "rusttest123+@"];

pub fn dispatch(client: &Client, message: &Message) {
    if let Err(error) = route(client, message) {
        eprintln!("Falha ao responder: {error}");
    }
}

fn route(client: &Client, message: &Message) -> Result<()> {
    let body = message.body.to_lowercase();
    if TRIGGERS.iter().any(|trigger| body.contains(trigger)) {
        return client.reply(message, "✔️ OK!");
    }
    if !message.is_cmd {
        return Ok(());
    }
    let Some(command) = COMMANDS.iter().find(|command| command.name == message.command) else {
        return match client.config.commands.unknown_reply {
            true => client.reply(message, "Esse comando não existe ainda!"),
            false => Ok(()),
        };
    };
    if command.owner_only && !message.is_owner {
        return Ok(());
    }
    match (command.run)(client, message) {
        Err(error) => client.reply(message, &truncate(&format!("❌ {error}"))),
        done => done,
    }
}

fn truncate(text: &str) -> String {
    text.chars().take(3500).collect()
}
