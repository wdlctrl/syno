//! Quadros na stream QUIC: tamanho (u32 big-endian) seguido do corpo em CBOR.

use crate::{Result, SynoError};
use iroh::endpoint::{RecvStream, SendStream};
use serde::{de::DeserializeOwned, Serialize};

pub async fn write_frame<T: Serialize>(send: &mut SendStream, value: &T, max: usize) -> Result<()> {
    let body = serde_cbor::to_vec(value)?;
    if body.len() > max {
        return Err(SynoError::Protocol(format!("mensagem grande demais: {} bytes", body.len())));
    }
    let transport = |e: iroh::endpoint::WriteError| SynoError::Transport(e.to_string());
    send.write_all(&(body.len() as u32).to_be_bytes()).await.map_err(transport)?;
    send.write_all(&body).await.map_err(transport)
}

pub async fn read_frame<T: DeserializeOwned>(recv: &mut RecvStream, max: usize) -> Result<T> {
    let transport = |e: iroh::endpoint::ReadExactError| SynoError::Transport(e.to_string());
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.map_err(transport)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > max {
        return Err(SynoError::Protocol(format!("mensagem grande demais: {len} bytes")));
    }
    let mut body = vec![0u8; len];
    recv.read_exact(&mut body).await.map_err(transport)?;
    Ok(serde_cbor::from_slice(&body)?)
}
