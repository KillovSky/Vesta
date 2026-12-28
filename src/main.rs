//! Vesta, plugin em Rust para a Iris.

mod commands;
mod config;
mod iris;
mod update;

use std::process::ExitCode;
use std::sync::mpsc::{self, TrySendError};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use config::Config;
use iris::{Client, Message};

const WORKERS: usize = 4;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> iris::Result<()> {
    let client = Client::new(Config::load("settings/config.json")?, "settings/endpoints.json")?;
    let interval = client.config.updates.interval_seconds;
    if interval > 0 {
        // Fora do escopo abaixo: um login recusado precisa encerrar o processo sem esperar o intervalo.
        thread::spawn(move || update::watch(Duration::from_secs(interval)));
    }
    let (sender, receiver) = mpsc::sync_channel::<Message>(256);
    let receiver = Mutex::new(receiver);

    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| loop {
                let next = receiver.lock().expect("fila envenenada").recv();
                let Ok(message) = next else { break };
                commands::dispatch(&client, &message);
            });
        }

        let error = iris::events::listen(&client, |message| {
            if message.from_me && (!client.config.commands.from_me || message.body.starts_with('\u{200b}')) {
                return;
            }
            if let Err(TrySendError::Full(dropped)) = sender.try_send(message) {
                eprintln!("Fila cheia: mensagem {} descartada.", dropped.id);
            }
        });
        // Fecha o canal para que os trabalhadores terminem antes de o escopo encerrar.
        drop(sender);
        Err(error)
    })
}
