use super::{error, ApiError, App};
use axum::{
    body::Bytes,
    extract::{Path, State},
    Json,
};
use serde_json::Value;
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdout, Command},
};

pub struct Worker {
    child: Child,
    reader: BufReader<ChildStdout>,
    session: String,
    sequence: u32,
}
impl Worker {
    fn start() -> std::io::Result<Self> {
        let mut child = Command::new(".build/venv/bin/python")
            .args(["-m", "tools.speech"])
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let reader = BufReader::new(child.stdout.take().unwrap());
        Ok(Self {
            child,
            reader,
            session: String::new(),
            sequence: 0,
        })
    }
    async fn frame(&mut self, begin: bool, data: &[u8]) -> std::io::Result<Value> {
        let input = self.child.stdin.as_mut().unwrap();
        input
            .write_u32_le(if begin { 1 } else { data.len() as u32 })
            .await?;
        input.write_all(data).await?;
        input.flush().await?;
        let mut line = String::new();
        self.reader.read_line(&mut line).await?;
        Ok(serde_json::from_str(&line)?)
    }
}
pub async fn audio(
    State(app): State<App>,
    Path((id, n)): Path<(String, u32)>,
    headers: axum::http::HeaderMap,
    data: Bytes,
) -> Result<Json<Value>, ApiError> {
    if headers.get("content-type").and_then(|v| v.to_str().ok()) != Some("application/octet-stream")
        || id.len() != 36
        || data.len() > 16000
        || !data.len().is_multiple_of(2)
        || (n == 0 && !data.is_empty())
    {
        return Err(error("invalid PCM request"));
    }
    let mut guard = app
        .speech
        .try_lock()
        .map_err(|_| error("recognizer busy"))?;
    if n == 0 && guard.is_none() {
        *guard = Some(Worker::start().map_err(error)?);
    }
    let worker = guard.as_mut().ok_or_else(|| error("speech unavailable"))?;
    if n == 0 {
        worker.session = id.clone();
        worker.sequence = 0;
    }
    if worker.session != id || worker.sequence != n {
        return Err(error("stale audio frame"));
    }
    match tokio::time::timeout(Duration::from_secs(10), worker.frame(n == 0, &data)).await {
        Ok(Ok(mut value)) => {
            let pcm: Vec<_> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            let (level, tail) = block_level(&pcm);
            value["rms"] = Value::from(level / 32768.);
            value["trailing_silence"] = Value::from(tail);
            worker.sequence += 1;
            if value["final"] == true || value["stop"] == true {
                worker.session.clear()
            }
            Ok(Json(value))
        }
        _ => {
            *guard = None;
            Err(error("Local speech engine unavailable"))
        }
    }
}

// DeskDive src/models/speech/openai.rs e80f974, MIT, docs/licenses/DeskDive-MIT.txt
// Zero padding can share a block with a short clip. Keep it in the WAV
// and count the trailing samples toward the pause without diluting the RMS.
fn block_level(block: &[i16]) -> (f32, usize) {
    let Some(last) = block.iter().rposition(|&s| s != 0) else {
        return (0.0, block.len());
    };
    let first = block.iter().take_while(|&&s| s == 0).count();
    let signal = &block[first..=last];
    let energy: i64 = signal.iter().map(|&s| i64::from(s).pow(2)).sum();
    let rms = (energy as f32 / signal.len() as f32).sqrt();
    (rms, block.len() - last - 1)
}
