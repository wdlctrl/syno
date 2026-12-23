//! Pareamento por código curto ou por QR.
//!
//! Os dois lados provam que conhecem o mesmo segredo com SPAKE2, amarrado às
//! chaves públicas que o TLS já autenticou. Quem estiver no meio do caminho tem
//! outra chave e não consegue concluir, e uma tentativa errada não permite
//! testar outros códigos offline.

use crate::{Result, SynoError};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use iroh::{EndpointAddr, EndpointId};
use rand::{rngs::OsRng, Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity as SpakeId, Password, Spake2};
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use syno_protocol::DeviceInfo;
use thiserror::Error;

pub const PAIRING_WINDOW: Duration = Duration::from_secs(120);
pub const MAX_FAILED_ATTEMPTS: u32 = 5;
const TICKET_PREFIX: &str = "syno1:";

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum PairingError {
    #[error("código incorreto")]
    WrongSecret,
    #[error("o outro dispositivo não está aguardando pareamento")]
    NotPairing,
    #[error("nenhum dispositivo aguardando pareamento foi encontrado na rede local")]
    NoDeviceFound,
    #[error("QR ou código em formato inválido")]
    InvalidFormat,
    #[error("o outro dispositivo não respondeu a tempo")]
    Timeout,
}

/// O que o dispositivo que aguarda pareamento mostra ao usuário.
#[derive(Debug, Clone, Serialize)]
pub struct PairingOffer {
    pub code: String,
    /// Conteúdo do QR code.
    pub ticket: String,
    pub expires_in_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum SecretKind {
    Code,
    Ticket,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct PairHello {
    pub kind: SecretKind,
    pub spake: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct PairConfirm {
    pub mac: Vec<u8>,
    pub device_info: DeviceInfo,
}

/// Janela aberta enquanto o código está na tela. Vale para um único pareamento.
pub(crate) struct PairingWindow {
    pub id: u64,
    code: String,
    ticket_secret: [u8; 16],
    expires_at: Instant,
    failures: u32,
}

impl PairingWindow {
    pub fn new() -> Self {
        let mut ticket_secret = [0u8; 16];
        OsRng.fill_bytes(&mut ticket_secret);
        Self {
            id: OsRng.next_u64(),
            code: format!("{:06}", OsRng.gen_range(0..1_000_000u32)),
            ticket_secret,
            expires_at: Instant::now() + PAIRING_WINDOW,
            failures: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.failures < MAX_FAILED_ATTEMPTS && Instant::now() < self.expires_at
    }

    pub fn record_failure(&mut self) {
        self.failures += 1;
    }

    pub fn secret(&self, kind: SecretKind) -> Vec<u8> {
        match kind {
            SecretKind::Code => self.code.as_bytes().to_vec(),
            SecretKind::Ticket => self.ticket_secret.to_vec(),
        }
    }

    pub fn offer(&self, id: EndpointId, addrs: Vec<SocketAddr>) -> PairingOffer {
        let ticket = Ticket { id: *id.as_bytes(), addrs, secret: self.ticket_secret };
        PairingOffer {
            code: self.code.clone(),
            ticket: ticket.encode(),
            expires_in_secs: PAIRING_WINDOW.as_secs(),
        }
    }
}

/// Formato compacto para o QR ficar fácil de ler:
/// chave (32 bytes), segredo (16 bytes) e endereços separados por vírgula.
pub(crate) struct Ticket {
    id: [u8; 32],
    addrs: Vec<SocketAddr>,
    pub secret: [u8; 16],
}

impl Ticket {
    fn encode(&self) -> String {
        let addrs: Vec<String> = self.addrs.iter().map(ToString::to_string).collect();
        let bytes = [&self.id[..], &self.secret[..], addrs.join(",").as_bytes()].concat();
        format!("{TICKET_PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    pub fn decode(text: &str) -> Result<Self> {
        Self::parse(text).ok_or(SynoError::Pairing(PairingError::InvalidFormat))
    }

    fn parse(text: &str) -> Option<Self> {
        let bytes = URL_SAFE_NO_PAD.decode(text.trim().strip_prefix(TICKET_PREFIX)?).ok()?;
        let (id, rest) = bytes.split_first_chunk::<32>()?;
        let (secret, addrs) = rest.split_first_chunk::<16>()?;
        let addrs = std::str::from_utf8(addrs).ok()?
            .split(',')
            .map(|a| a.parse().ok())
            .collect::<Option<_>>()?;
        Some(Self { id: *id, addrs, secret: *secret })
    }

    pub fn addr(&self) -> Result<EndpointAddr> {
        let id = EndpointId::from_bytes(&self.id)
            .map_err(|_| SynoError::Pairing(PairingError::InvalidFormat))?;
        Ok(self.addrs.iter().fold(EndpointAddr::new(id), |a, ip| a.with_ip_addr(*ip)))
    }
}

/// Aceita "123456", "123 456" e "123-456".
pub(crate) fn normalize_code(code: &str) -> Result<String> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
        Ok(digits)
    } else {
        Err(SynoError::Pairing(PairingError::InvalidFormat))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Initiator,
    Listener,
}

/// Um lado da troca SPAKE2.
pub(crate) struct Exchange(Spake2<Ed25519Group>);

impl Exchange {
    pub fn start(role: Role, secret: &[u8], initiator: EndpointId, listener: EndpointId) -> (Self, Vec<u8>) {
        let password = Password::new(secret);
        let a = SpakeId::new(initiator.as_bytes());
        let b = SpakeId::new(listener.as_bytes());
        let (state, message) = match role {
            Role::Initiator => Spake2::<Ed25519Group>::start_a(&password, &a, &b),
            Role::Listener => Spake2::<Ed25519Group>::start_b(&password, &a, &b),
        };
        (Self(state), message)
    }

    pub fn finish(self, peer_message: &[u8]) -> Result<ConfirmKey> {
        let shared = self.0.finish(peer_message)
            .map_err(|_| SynoError::Pairing(PairingError::WrongSecret))?;
        let mut key = [0u8; 32];
        Hkdf::<Sha256>::new(None, &shared)
            .expand(b"syno-pair-confirm-v1", &mut key)
            .map_err(|e| SynoError::Crypto(e.to_string()))?;
        Ok(ConfirmKey(key))
    }
}

pub(crate) struct ConfirmKey([u8; 32]);

impl ConfirmKey {
    fn hmac(&self, role: Role) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("HMAC aceita qualquer tamanho");
        mac.update(match role {
            Role::Initiator => b"initiator",
            Role::Listener => b"listener",
        });
        mac
    }

    pub fn tag(&self, role: Role) -> Vec<u8> {
        self.hmac(role).finalize().into_bytes().to_vec()
    }

    /// Comparação em tempo constante.
    pub fn verify(&self, role: Role, tag: &[u8]) -> bool {
        self.hmac(role).verify_slice(tag).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_round_trip_and_garbage() {
        let ticket = Ticket {
            id: *iroh::SecretKey::generate().public().as_bytes(),
            addrs: vec!["192.168.0.2:4000".parse().unwrap(), "[fd00::1]:4001".parse().unwrap()],
            secret: [7; 16],
        };
        let text = ticket.encode();
        let back = Ticket::decode(&text).unwrap();
        assert_eq!((back.id, back.addrs, back.secret), (ticket.id, ticket.addrs, ticket.secret));
        for bad in ["", "syno1:", "syno1:AAAA", "https://example.com", &text[..60]] {
            assert!(Ticket::decode(bad).is_err(), "{bad}");
        }
    }
}
