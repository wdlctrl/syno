use crate::wire::write_frame;
use crate::{CoreEvent, Result};
use chrono::{DateTime, Utc};
use iroh::endpoint::{Connection, SendStream};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use syno_protocol::{Message, MAX_MESSAGE_SIZE};
use thiserror::Error;
use tokio::sync::{broadcast, mpsc, Notify, RwLock};
use uuid::Uuid;

/// Códigos de encerramento enviados ao outro lado pelo QUIC.
pub const CLOSE_NORMAL: u32 = 0;
pub const CLOSE_NOT_PAIRED: u32 = 1;
pub const CLOSE_DUPLICATE: u32 = 2;
pub const CLOSE_PROTOCOL: u32 = 3;

const OUTGOING_QUEUE: usize = 64;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("Session closed")]
    Closed,
    #[error("Peer did not confirm in time")]
    ConfirmTimeout,
}

/// Conexão ativa e autenticada com um dispositivo pareado.
pub struct Session {
    pub id: Uuid,
    pub device_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub initiated_by_us: bool,
    connection: Connection,
    outgoing: mpsc::Sender<Message>,
    pong: Notify,
}

impl Session {
    pub(crate) fn new(device_id: Uuid, connection: Connection, mut stream: SendStream, initiated_by_us: bool) -> Arc<Self> {
        let (outgoing, mut queue) = mpsc::channel::<Message>(OUTGOING_QUEUE);
        let writer = connection.clone();
        tokio::spawn(async move {
            while let Some(message) = queue.recv().await {
                if let Err(e) = write_frame(&mut stream, &message, MAX_MESSAGE_SIZE).await {
                    tracing::debug!("escrita encerrada: {e}");
                    writer.close(CLOSE_PROTOCOL.into(), b"write failed");
                    break;
                }
            }
        });
        Arc::new(Self {
            id: Uuid::new_v4(),
            device_id,
            created_at: Utc::now(),
            initiated_by_us,
            connection,
            outgoing,
            pong: Notify::new(),
        })
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub fn is_open(&self) -> bool {
        self.connection.close_reason().is_none()
    }

    pub async fn send(&self, message: Message) -> Result<()> {
        if !self.is_open() {
            return Err(SessionError::Closed.into());
        }
        self.outgoing.send(message).await.map_err(|_| SessionError::Closed.into())
    }

    /// Espera o outro lado processar tudo que já foi enviado. A stream é
    /// ordenada, então o Pong só chega depois das mensagens anteriores.
    pub async fn confirm(&self, timeout: Duration) -> Result<()> {
        self.send(Message::Ping).await?;
        tokio::select! {
            _ = self.pong.notified() => Ok(()),
            _ = self.connection.closed() => Err(SessionError::Closed.into()),
            _ = tokio::time::sleep(timeout) => Err(SessionError::ConfirmTimeout.into()),
        }
    }

    pub(crate) fn pong_received(&self) {
        self.pong.notify_one();
    }

    pub fn close(&self, code: u32, reason: &str) {
        self.connection.close(code.into(), reason.as_bytes());
    }
}

/// No máximo uma sessão por dispositivo.
pub struct SessionManager {
    sessions: RwLock<HashMap<Uuid, Arc<Session>>>,
    events: broadcast::Sender<CoreEvent>,
}

impl SessionManager {
    pub(crate) fn new(events: broadcast::Sender<CoreEvent>) -> Self {
        Self { sessions: RwLock::new(HashMap::new()), events }
    }

    /// Registra a sessão. Se os dois lados discarem ao mesmo tempo, ambos mantêm
    /// a conexão iniciada pelo menor ID; assim chegam à mesma escolha sozinhos.
    pub(crate) async fn register(&self, our_id: Uuid, session: Arc<Session>) -> bool {
        let mut sessions = self.sessions.write().await;
        let previous = sessions.get(&session.device_id).filter(|s| s.is_open()).cloned();
        if let Some(previous) = &previous {
            let prefer_ours = our_id < session.device_id;
            if previous.initiated_by_us != session.initiated_by_us && session.initiated_by_us != prefer_ours {
                session.close(CLOSE_DUPLICATE, "duplicate");
                return false;
            }
            previous.close(CLOSE_DUPLICATE, "replaced");
        }
        let replaced = sessions.insert(session.device_id, session.clone()).is_some();
        if !replaced {
            let _ = self.events.send(CoreEvent::Connected { device_id: session.device_id });
        }
        true
    }

    /// Remove a sessão, a menos que já tenha sido substituída por outra.
    pub(crate) async fn unregister(&self, session: &Session) {
        let mut sessions = self.sessions.write().await;
        if sessions.get(&session.device_id).is_some_and(|s| s.id == session.id) {
            sessions.remove(&session.device_id);
            let _ = self.events.send(CoreEvent::Disconnected { device_id: session.device_id });
        }
    }

    pub async fn get_session(&self, device_id: Uuid) -> Option<Arc<Session>> {
        self.sessions.read().await.get(&device_id).filter(|s| s.is_open()).cloned()
    }

    pub async fn connected_devices(&self) -> Vec<Uuid> {
        self.sessions.read().await.values().filter(|s| s.is_open()).map(|s| s.device_id).collect()
    }

    pub async fn close_session(&self, device_id: Uuid, code: u32, reason: &str) {
        if let Some(session) = self.get_session(device_id).await {
            session.close(code, reason);
        }
    }
}
