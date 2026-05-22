use std::sync::{Arc, Mutex};

struct AudioInner {
    _stream: rodio::OutputStream,
    handle: rodio::OutputStreamHandle,
    sink: Arc<Mutex<Option<rodio::Sink>>>,
}

pub struct AudioEngine {
    inner: Option<AudioInner>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self { inner: None }
    }
}

impl AudioEngine {
    pub fn new() -> anyhow::Result<Self> {
        match rodio::OutputStream::try_default() {
            Ok((_stream, handle)) => Ok(Self {
                inner: Some(AudioInner {
                    _stream,
                    handle,
                    sink: Arc::new(Mutex::new(None)),
                }),
            }),
            Err(e) => {
                tracing::warn!("No audio output device available: {}", e);
                Ok(Self { inner: None })
            }
        }
    }

    pub fn play(&self, path: &str) -> anyhow::Result<()> {
        let inner = self
            .inner
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("No audio output device"))?;

        {
            let mut guard = inner
                .sink
                .lock()
                .map_err(|_| anyhow::anyhow!("audio sink mutex poisoned"))?;
            if let Some(s) = guard.take() {
                s.stop();
            }
        }

        let file = std::fs::File::open(path)
            .map_err(|e| anyhow::anyhow!("Cannot open audio file '{}': {}", path, e))?;
        let source = rodio::Decoder::new(std::io::BufReader::new(file))
            .map_err(|e| anyhow::anyhow!("Cannot decode audio file '{}': {}", path, e))?;
        let sink = rodio::Sink::try_new(&inner.handle)
            .map_err(|e| anyhow::anyhow!("Cannot create audio sink: {}", e))?;
        sink.append(source);
        *inner
            .sink
            .lock()
            .map_err(|_| anyhow::anyhow!("audio sink mutex poisoned"))? = Some(sink);
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(inner) = &self.inner {
            let mut guard = inner.sink.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = guard.take() {
                s.stop();
            }
        }
    }

    #[allow(dead_code)]
    pub fn is_playing(&self) -> bool {
        self.inner
            .as_ref()
            .and_then(|i| i.sink.lock().ok())
            .and_then(|g| g.as_ref().map(|s| !s.empty()))
            .unwrap_or(false)
    }
}

unsafe impl Send for AudioEngine {}
unsafe impl Sync for AudioEngine {}
