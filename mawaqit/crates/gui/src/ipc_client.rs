use anyhow::Context;
use mawaqit_shared::ipc::{DaemonCommand, DaemonEvent, IpcMessage, IpcPayload};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        unix::{OwnedReadHalf, OwnedWriteHalf},
        UnixStream,
    },
    sync::broadcast,
    time::{sleep, Duration},
};

static MSG_COUNTER: AtomicU64 = AtomicU64::new(1);

pub struct GuiIpcClient {
    write: OwnedWriteHalf,
    event_tx: broadcast::Sender<DaemonEvent>,
    socket_path: String,
}

impl GuiIpcClient {
    pub async fn connect() -> anyhow::Result<Self> {
        let socket_path = std::env::var("XDG_RUNTIME_DIR")
            .map(|d| format!("{}/mawaqit.sock", d))
            .unwrap_or_else(|_| "/tmp/mawaqit.sock".to_string());
        let (write, event_tx) = Self::try_connect(&socket_path).await?;
        Ok(Self { write, event_tx, socket_path })
    }

    async fn try_connect(
        socket_path: &str,
    ) -> anyhow::Result<(OwnedWriteHalf, broadcast::Sender<DaemonEvent>)> {
        let stream = UnixStream::connect(socket_path)
            .await
            .with_context(|| format!("connect to {}", socket_path))?;
        let (read, write) = stream.into_split();
        let (event_tx, _) = broadcast::channel::<DaemonEvent>(64);
        let tx = event_tx.clone();
        tokio::spawn(async move {
            Self::reader_task(read, tx).await;
        });
        Ok((write, event_tx))
    }

    async fn reader_task(mut read: OwnedReadHalf, event_tx: broadcast::Sender<DaemonEvent>) {
        loop {
            let mut len_buf = [0u8; 4];
            if read.read_exact(&mut len_buf).await.is_err() {
                break;
            }
            let len = u32::from_be_bytes(len_buf) as usize;
            let mut buf = vec![0u8; len];
            if read.read_exact(&mut buf).await.is_err() {
                break;
            }
            if let Ok(msg) = rmp_serde::from_slice::<IpcMessage>(&buf) {
                if let IpcPayload::Event(event) = msg.payload {
                    let _ = event_tx.send(event);
                }
            }
        }
        tracing::debug!("IPC reader task ended");
    }

    pub async fn send_command(&mut self, cmd: DaemonCommand) -> anyhow::Result<DaemonEvent> {
        let id = MSG_COUNTER.fetch_add(1, Ordering::Relaxed).to_string();
        let msg = IpcMessage {
            id,
            payload: IpcPayload::Command(cmd),
        };
        let mut rx = self.event_tx.subscribe();
        if Self::write_message(&mut self.write, &msg).await.is_err() {
            tracing::warn!("IPC write failed, reconnecting...");
            self.reconnect_with_backoff().await;
            rx = self.event_tx.subscribe();
            Self::write_message(&mut self.write, &msg)
                .await
                .context("send_command after reconnect")?;
        }
        match rx.recv().await {
            Ok(event) => Ok(event),
            Err(_) => anyhow::bail!("IPC event channel closed"),
        }
    }

    #[allow(dead_code)]
    pub async fn subscribe_events(&mut self) -> anyhow::Result<broadcast::Receiver<DaemonEvent>> {
        Ok(self.event_tx.subscribe())
    }

    async fn reconnect_with_backoff(&mut self) {
        let mut wait_secs = 1u64;
        loop {
            sleep(Duration::from_secs(wait_secs)).await;
            match Self::try_connect(&self.socket_path).await {
                Ok((write, event_tx)) => {
                    self.write = write;
                    self.event_tx = event_tx;
                    tracing::info!("Reconnected to daemon");
                    return;
                }
                Err(e) => {
                    tracing::warn!("Reconnect failed (retry in {}s): {}", wait_secs * 2, e);
                    wait_secs = (wait_secs * 2).min(30);
                }
            }
        }
    }

    async fn write_message(
        write: &mut OwnedWriteHalf,
        msg: &IpcMessage,
    ) -> anyhow::Result<()> {
        let payload = rmp_serde::to_vec_named(msg).context("encode IPC message")?;
        let len = payload.len() as u32;
        write
            .write_all(&len.to_be_bytes())
            .await
            .context("write IPC length")?;
        write
            .write_all(&payload)
            .await
            .context("write IPC payload")?;
        Ok(())
    }
}
