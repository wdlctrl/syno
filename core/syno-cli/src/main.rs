//! Simula um dispositivo syno no terminal, para testar pareamento e conexão.

use anyhow::{bail, Context, Result};
use std::time::Duration;
use syno_core::{CoreEvent, SynoConfig, SynoCore};
use syno_protocol::{DeviceInfo, Message};
use tokio::io::AsyncBufReadExt;

const USAGE: &str = "uso: syno-cli --data <pasta> [--name <nome>] <comando>

comandos:
  listen               mostra um código, recebe textos e envia o que você digitar
  pair <código|syno1:…>  pareia com quem está em listen
  send <texto>         envia texto aos dispositivos pareados
  devices              lista os dispositivos pareados
  remove <nome>        desfaz o pareamento";

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();

    let (mut data, mut name, mut command) = (None, None, Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data" if command.is_empty() => data = args.next(),
            "--name" if command.is_empty() => name = args.next(),
            _ => command.push(arg),
        }
    }
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    let Some(data) = data else { bail!("{USAGE}") };

    let mut config = SynoConfig { data_dir: data.clone(), auto_connect: false, ..Default::default() };
    config.device_name = name.unwrap_or_else(|| {
        let folder = std::path::Path::new(&data).file_name().unwrap_or_default();
        format!("{}-{}", config.device_name, folder.to_string_lossy())
    });
    if !matches!(command[..], ["listen"] | ["pair", _] | ["send", _] | ["devices"] | ["remove", _]) {
        bail!("{USAGE}");
    }

    let core = SynoCore::new(config).await
        .with_context(|| format!("não foi possível abrir {data} (já está em uso por outro terminal?)"))?;
    let result = async {
        match command[..] {
            ["devices"] => {
                for device in core.get_paired_devices().await? {
                    println!("{}  {}", device.id, device.name);
                }
                Ok(())
            }
            ["remove", name] => {
                let device = core.get_paired_devices().await?.into_iter().find(|d| d.name == name)
                    .context("dispositivo não encontrado")?;
                core.remove_device(device.id).await?;
                println!("pareamento com {name} desfeito");
                Ok(())
            }
            _ => {
                core.start().await?;
                match command[..] {
                    ["listen"] => listen(&core).await,
                    ["pair", secret] => pair(&core, secret).await,
                    ["send", text] => send(&core, text).await,
                    _ => unreachable!(),
                }
            }
        }
    }.await;
    core.stop().await?;
    result
}

async fn listen(core: &SynoCore) -> Result<()> {
    let mut events = core.subscribe();
    let offer = core.start_pairing().await?;
    println!("código: {}  (vale por {} s)", offer.code, offer.expires_in_secs);
    println!("qr:     {}", offer.ticket);
    println!("aguardando… digite um texto e Enter para enviar (Ctrl+C para sair)");
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    let mut typing = true;
    loop {
        let event = tokio::select! {
            event = events.recv() => event?,
            line = lines.next_line(), if typing => {
                match line? {
                    Some(text) if !text.is_empty() => {
                        if let Err(e) = send(core, &text).await {
                            eprintln!("{e}");
                        }
                    }
                    Some(_) => {}
                    None => typing = false, // sem terminal
                }
                continue;
            }
            _ = tokio::signal::ctrl_c() => return Ok(()),
        };
        match event {
            CoreEvent::Paired { device } => println!("pareado com {}", device.name),
            CoreEvent::PairingLocked => println!("códigos errados demais; reinicie o listen para gerar outro"),
            CoreEvent::Connected { device_id } => println!("{} conectou", name_of(core, device_id).await),
            CoreEvent::Disconnected { device_id } => println!("{} desconectou", name_of(core, device_id).await),
            CoreEvent::Message { device_id, message } => {
                if let Message::ClipboardText { content, .. } = *message {
                    println!("{}: {content}", name_of(core, device_id).await);
                }
            }
            CoreEvent::Refused { .. } | CoreEvent::Transfer(_) => {}
        }
    }
}

async fn name_of(core: &SynoCore, id: uuid::Uuid) -> String {
    core.get_paired_devices().await.unwrap_or_default().into_iter()
        .find(|d| id == d.id).map(|d| d.name).unwrap_or_else(|| "dispositivo removido".into())
}

async fn pair(core: &SynoCore, secret: &str) -> Result<()> {
    println!("procurando na rede local…");
    let device: DeviceInfo = if secret.starts_with("syno1:") {
        core.pair_by_qr(secret.as_bytes().to_vec()).await?
    } else {
        core.pair_by_code(secret.to_string()).await?
    };
    println!("pareado com {}", device.name);
    Ok(())
}

async fn send(core: &SynoCore, text: &str) -> Result<()> {
    let devices = core.get_paired_devices().await?;
    if devices.is_empty() {
        bail!("nenhum dispositivo pareado");
    }
    let mut failures = 0;
    for device in devices {
        match send_to(core, &device, text).await {
            Ok(()) => println!("entregue a {}", device.name),
            Err(e) => {
                failures += 1;
                eprintln!("falhou para {}: {e}", device.name);
            }
        }
    }
    if failures > 0 {
        bail!("{failures} envio(s) falharam");
    }
    Ok(())
}

async fn send_to(core: &SynoCore, device: &DeviceInfo, text: &str) -> Result<()> {
    let message = Message::ClipboardText { content: text.into(), timestamp: chrono::Utc::now() };
    Ok(core.deliver(device.id, message, Duration::from_secs(10)).await?)
}
