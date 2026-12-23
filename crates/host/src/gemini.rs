// Isolated ACP adapter. Never reads credentials from OpenBot or the user's Google profile.
use super::{error, ApiError, App};
use axum::Json;
use serde_json::{json, Value};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdout, Command},
    time::timeout,
};

pub struct Session {
    child: Child,
    lines: tokio::io::Lines<BufReader<ChildStdout>>,
}
impl Session {
    pub async fn start(req: Value) -> Result<Self, String> {
        let mut child = Command::new("python3")
            .args(["-I", "tools/gemini_plan.py"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| "Install Python 3 for the Gemini connector")?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(format!("{req}\n").as_bytes())
            .await
            .map_err(|_| "Gemini connector unavailable")?;
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Ok(Self { child, lines })
    }
    pub async fn read(&mut self) -> Result<Value, String> {
        let line = self
            .lines
            .next_line()
            .await
            .map_err(|_| "Google CLI disconnected")?
            .ok_or("Google CLI ended")?;
        let value: Value = serde_json::from_str(&line).map_err(|_| "Invalid Google CLI event")?;
        if value.get("error").is_some() {
            return Err("Google CLI unavailable. Check sign-in and the local installation.".into());
        }
        if value["done"] == true || value["models"].is_array() {
            let _ = self.child.wait().await;
        }
        Ok(value)
    }
}
pub async fn configure(app: App, action: &str) -> Result<Json<Value>, ApiError> {
    if action == "disconnect" {
        let mut a = app.accounts.lock().map_err(error)?;
        a.gemini = false;
        if let Some(task) = a.connecting.take() {
            task.abort()
        }
        a.gemini_error = false;
        return Ok(Json(json!({"disconnected":true})));
    }
    let mut process = Session::start(json!({"action":action}))
        .await
        .map_err(error)?;
    let first = timeout(Duration::from_secs(30), process.read())
        .await
        .map_err(error)?
        .map_err(error)?;
    if action == "models" && first["models"].is_array() {
        app.accounts.lock().map_err(error)?.gemini = true;
        return Ok(Json(first));
    }
    if !first["url"].is_string() {
        return Err(error("Unable to open Google sign-in"));
    }
    let mut a = app.accounts.lock().map_err(error)?;
    if let Some(task) = a.connecting.take() {
        task.abort()
    }
    a.gemini_error = false;
    let weak = std::sync::Arc::downgrade(&app.accounts);
    a.connecting = Some(tokio::spawn(async move {
        let result = process.read().await;
        if let Some(shared) = weak.upgrade() {
            if let Ok(mut accounts) = shared.lock() {
                accounts.gemini = result.is_ok_and(|v| v["done"] == true);
                accounts.gemini_error = !accounts.gemini;
                accounts.connecting = None;
            }
        }
    }));
    Ok(Json(first))
}
