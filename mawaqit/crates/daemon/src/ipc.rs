use std::sync::Arc;
use anyhow::Context;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::broadcast;
use mawaqit_shared::ipc::{DaemonEvent, IpcMessage, IpcPayload};
use crate::handler::handle_command;
use crate::state::AppState;

pub struct IpcServer {
    listener: UnixListener,
    event_tx: broadcast::Sender<DaemonEvent>,
}

impl IpcServer {
    pub async fn new() -> anyhow::Result<Self> {
        Self::new_at(&socket_path()).await
    }

    pub async fn new_at(path: &str) -> anyhow::Result<Self> {
        let _ = std::fs::remove_file(path);
        let listener = UnixListener::bind(path)
            .with_context(|| format!("binding Unix socket at {}", path))?;
        let (event_tx, _) = broadcast::channel(64);
        Ok(Self { listener, event_tx })
    }

    #[allow(dead_code)]
    pub fn event_sender(&self) -> broadcast::Sender<DaemonEvent> {
        self.event_tx.clone()
    }

    pub async fn run(self, state: Arc<AppState>) -> anyhow::Result<()> {
        loop {
            let (stream, _addr) = self.listener.accept().await?;
            let state = state.clone();
            let event_tx = self.event_tx.clone();
            tokio::spawn(async move {
                if let Err(e) = handle_connection(stream, state, event_tx).await {
                    tracing::warn!("IPC connection closed: {}", e);
                }
            });
        }
    }
}

async fn handle_connection(
    mut stream: UnixStream,
    state: Arc<AppState>,
    event_tx: broadcast::Sender<DaemonEvent>,
) -> anyhow::Result<()> {
    let mut event_rx = event_tx.subscribe();

    loop {
        tokio::select! {
            result = read_message(&mut stream) => {
                match result? {
                    None => break,
                    Some(msg) => {
                        if let IpcPayload::Command(cmd) = msg.payload {
                            let resp_event =
                                handle_command(cmd, state.clone(), state.audio.clone()).await;
                            let response = IpcMessage {
                                id: msg.id,
                                payload: IpcPayload::Event(resp_event),
                            };
                            write_message(&mut stream, &response).await?;
                        }
                    }
                }
            }
            evt = event_rx.recv() => {
                match evt {
                    Ok(event) => {
                        let msg = IpcMessage {
                            id: monotonic_id(),
                            payload: IpcPayload::Event(event),
                        };
                        write_message(&mut stream, &msg).await?;
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!("IPC client lagged by {} events", n);
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
    Ok(())
}

async fn read_message(stream: &mut UnixStream) -> anyhow::Result<Option<IpcMessage>> {
    let mut len_buf = [0u8; 4];
    match stream.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let len = u32::from_be_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf).await?;
    let msg: IpcMessage =
        rmp_serde::from_slice(&buf).context("deserializing IpcMessage")?;
    Ok(Some(msg))
}

async fn write_message(stream: &mut UnixStream, msg: &IpcMessage) -> anyhow::Result<()> {
    let bytes = rmp_serde::to_vec(msg).context("serializing IpcMessage")?;
    let len = (bytes.len() as u32).to_be_bytes();
    stream.write_all(&len).await?;
    stream.write_all(&bytes).await?;
    Ok(())
}

fn socket_path() -> String {
    std::env::var("XDG_RUNTIME_DIR")
        .map(|d| format!("{}/mawaqit.sock", d))
        .unwrap_or_else(|_| "/tmp/mawaqit.sock".to_string())
}

fn monotonic_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CTR: AtomicU64 = AtomicU64::new(1);
    CTR.fetch_add(1, Ordering::Relaxed).to_string()
}
