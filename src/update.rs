//! Avisa quando há outra versão publicada.

use std::thread;
use std::time::Duration;

use serde::Deserialize;

const REMOTE: &str = "https://raw.githubusercontent.com/KillovSky/Vesta/main/package.json";

#[derive(Deserialize, PartialEq)]
struct Release {
    version: String,
    build_date: String,
    #[serde(default)]
    build_name: String,
}

pub fn watch(interval: Duration) {
    loop {
        if let Err(error) = check() {
            eprintln!("Não foi possível verificar a versão: {error}");
        }
        thread::sleep(interval);
    }
}

fn check() -> crate::iris::Result<()> {
    let local: Release = serde_json::from_str(&std::fs::read_to_string("package.json")?)?;
    let tls = std::sync::Arc::new(native_tls::TlsConnector::new()?);
    let published: Release = ureq::AgentBuilder::new()
        .tls_connector(tls)
        .timeout(Duration::from_secs(10))
        .build()
        .get(REMOTE)
        .call()
        .map_err(|error| crate::iris::Error::Io(Box::new(error)))?
        .into_json()?;
    if local != published {
        println!("Versão publicada: {} https://github.com/KillovSky/Vesta", published.version);
    }
    Ok(())
}
