//! Utilidad para las pruebas de compatibilidad.
//! `bru_tool read request|settings|env < a.bru`   imprime el modelo en JSON.
//! `bru_tool write request|settings|env < a.json` imprime el `.bru`.

use std::io::Read;

use firu_lang::BruFile;
use firu_lang::model::{Environment, Request, Settings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let file = BruFile::parse(&input);
    let mut out = BruFile::default();

    match (args[0].as_str(), args[1].as_str()) {
        ("read", "request") => println!("{}", serde_json::to_string(&Request::from_bru(&file))?),
        ("read", "settings") => println!("{}", serde_json::to_string(&Settings::from_bru(&file))?),
        ("read", "env") => println!("{}", serde_json::to_string(&Environment::from_bru(&file))?),
        ("write", kind) => {
            match kind {
                "request" => serde_json::from_str::<Request>(&input)?.apply_to(&mut out),
                "settings" => serde_json::from_str::<Settings>(&input)?.apply_to(&mut out),
                _ => serde_json::from_str::<Environment>(&input)?.apply_to(&mut out),
            }
            print!("{out}");
        }
        _ => return Err("uso: bru_tool read|write request|settings|env".into()),
    }
    Ok(())
}
