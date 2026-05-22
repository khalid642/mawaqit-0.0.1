use anyhow::Context;
use mawaqit_shared::{
    ipc::{DaemonCommand, DaemonEvent, IpcMessage, IpcPayload},
    types::{OverlayMode, OverlayProfileData},
    widget::WidgetManifest,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
};

pub struct OverlayIpcClient {
    stream: UnixStream,
}

pub struct OverlayTriggerPayload {
    pub profile_id: String,
    pub mode: OverlayMode,
    pub locked: bool,
    pub duration_seconds: u64,
}

impl OverlayIpcClient {
    pub async fn connect() -> anyhow::Result<Self> {
        let socket_path = std::env::var("XDG_RUNTIME_DIR")
            .map(|d| format!("{}/mawaqit.sock", d))
            .unwrap_or_else(|_| "/tmp/mawaqit.sock".to_string());

        let stream = UnixStream::connect(&socket_path)
            .await
            .with_context(|| format!("Failed to connect to daemon socket at {}", socket_path))?;

        Ok(Self { stream })
    }

    pub async fn wait_for_trigger(&mut self) -> anyhow::Result<OverlayTriggerPayload> {
        loop {
            let msg = Self::read_message(&mut self.stream).await?;
            if let IpcPayload::Event(DaemonEvent::OverlayTrigger { profile_id, mode }) =
                msg.payload
            {
                let locked = matches!(mode, OverlayMode::Jamah);
                let duration_seconds = match mode {
                    OverlayMode::Jamah => 600,
                    OverlayMode::Eyecare => 20,
                    OverlayMode::Zikr => 300,
                    OverlayMode::Reminder => 60,
                };
                return Ok(OverlayTriggerPayload {
                    profile_id,
                    mode,
                    locked,
                    duration_seconds,
                });
            }
        }
    }

    pub async fn request_profile(
        &mut self,
        profile_id: &str,
    ) -> anyhow::Result<OverlayProfileData> {
        let msg = IpcMessage {
            id: format!("get-profile-{}", profile_id),
            payload: IpcPayload::Command(DaemonCommand::GetOverlayProfile {
                profile_id: profile_id.to_string(),
            }),
        };
        Self::write_message(&mut self.stream, &msg).await?;

        loop {
            let resp = Self::read_message(&mut self.stream).await?;
            match resp.payload {
                IpcPayload::Event(DaemonEvent::OverlayProfile(profile)) => {
                    return Ok(profile);
                }
                IpcPayload::Event(DaemonEvent::Error { message }) => {
                    return Err(anyhow::anyhow!("profile error: {}", message));
                }
                _ => continue,
            }
        }
    }

    pub async fn request_widget(&mut self, id: &str) -> anyhow::Result<WidgetManifest> {
        let msg = IpcMessage {
            id: format!("get-widget-{}", id),
            payload: IpcPayload::Command(DaemonCommand::GetWidget {
                id: id.to_string(),
            }),
        };
        Self::write_message(&mut self.stream, &msg).await?;

        loop {
            let resp = Self::read_message(&mut self.stream).await?;
            match resp.payload {
                IpcPayload::Event(DaemonEvent::WidgetData(widget)) => {
                    return Ok(widget);
                }
                IpcPayload::Event(DaemonEvent::Error { message }) => {
                    return Err(anyhow::anyhow!("widget error: {}", message));
                }
                _ => continue,
            }
        }
    }

    pub async fn send_dismissed(&mut self) -> anyhow::Result<()> {
        let msg = IpcMessage {
            id: "overlay-dismiss".to_string(),
            payload: IpcPayload::Command(DaemonCommand::DismissOverlay),
        };
        Self::write_message(&mut self.stream, &msg).await
    }

    async fn read_message(stream: &mut UnixStream) -> anyhow::Result<IpcMessage> {
        let mut len_buf = [0u8; 4];
        stream
            .read_exact(&mut len_buf)
            .await
            .context("read IPC length prefix")?;
        let len = u32::from_be_bytes(len_buf) as usize;
        let mut buf = vec![0u8; len];
        stream
            .read_exact(&mut buf)
            .await
            .context("read IPC payload")?;
        let msg: IpcMessage =
            rmp_serde::from_slice(&buf).context("decode IPC message")?;
        Ok(msg)
    }

    async fn write_message(stream: &mut UnixStream, msg: &IpcMessage) -> anyhow::Result<()> {
        let payload = rmp_serde::to_vec_named(msg).context("encode IPC message")?;
        let len = payload.len() as u32;
        stream
            .write_all(&len.to_be_bytes())
            .await
            .context("write IPC length prefix")?;
        stream
            .write_all(&payload)
            .await
            .context("write IPC payload")?;
        Ok(())
    }
}
