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
use std::{collections::BTreeMap, fs, path::Path};
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Profiles {
    pub current: String,
    names: BTreeMap<String, String>,
}
impl Default for Profiles {
    fn default() -> Self {
        let mut value: Self = fs::read(".build/google-profiles.json")
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| Self {
                current: "default".into(),
                names: BTreeMap::new(),
            });
        value
            .names
            .entry("default".into())
            .or_insert_with(|| "Personal".into());
        if !value.names.contains_key(&value.current) {
            value.current = "default".into()
        }
        value
    }
}
impl Profiles {
    fn change(
        &mut self,
        action: &str,
        id: Option<&str>,
        label: Option<&str>,
    ) -> Result<(), String> {
        if action == "switch" {
            let id = id.ok_or("Choose an account")?;
            if !self.names.contains_key(id) {
                return Err("Unknown account".into());
            }
            self.current = id.to_owned();
        } else {
            let label = label.unwrap_or("").trim();
            if label.is_empty()
                || label.len() > 80
                || label.chars().any(char::is_control)
                || self.names.values().any(|s| s.eq_ignore_ascii_case(label))
            {
                return Err("Choose a unique profile name (1–80 characters)".into());
            }
            if action == "add" {
                self.current = uuid::Uuid::new_v4().simple().to_string();
            }
            self.names.insert(self.current.clone(), label.to_string());
        }
        Ok(())
    }
    fn save(&self) -> Result<(), String> {
        fs::create_dir_all(".build").map_err(|e| e.to_string())?;
        let path = Path::new(".build/google-profiles.json");
        let tmp = path.with_extension(uuid::Uuid::new_v4().simple().to_string());
        fs::write(&tmp, serde_json::to_vec(self).map_err(|e| e.to_string())?)
            .and_then(|_| fs::rename(tmp, path))
            .map_err(|e| e.to_string())
    }
}
pub async fn configure(
    app: App,
    action: &str,
    account: Option<&str>,
    label: Option<&str>,
) -> Result<Json<Value>, ApiError> {
    let (id, epoch) = {
        let mut a = app.accounts.lock().map_err(error)?;
        if action != "switch" && account.unwrap_or("default") != a.profiles.current {
            return Err(error("Profile changed in another tab. Reopen providers."));
        }
        if matches!(action, "switch" | "logout" | "add" | "disconnect")
            && app.workers.available_permits() < 2
        {
            return Err(error(
                "Wait for the current job to finish before changing profiles",
            ));
        }
        if matches!(action, "switch" | "add" | "rename") {
            let mut next = a.profiles.clone();
            next.change(action, account, label).map_err(error)?;
            next.save().map_err(error)?;
            a.profiles = next;
            if action == "rename" {
                return Ok(Json(json!({"profiles":a.profiles})));
            }
        }
        a.epoch += 1;
        if let Some(task) = a.connecting.take() {
            task.abort()
        }
        a.gemini_error = false;
        if action != "models" {
            a.gemini = false
        }
        if matches!(action, "switch" | "add" | "disconnect") {
            return Ok(Json(json!({"profiles":a.profiles,"disconnected":true})));
        }
        (a.profiles.current.clone(), a.epoch)
    };
    let mut process = Session::start(json!({"action":action,"account":id}))
        .await
        .map_err(error)?;
    let first = timeout(Duration::from_secs(30), process.read())
        .await
        .map_err(error)?
        .map_err(error)?;
    let mut a = app.accounts.lock().map_err(error)?;
    if a.epoch != epoch {
        return Err(error("Superseded account operation"));
    }
    if action == "logout" && first["done"] == true {
        return Ok(Json(first));
    }
    if action == "models" && first["models"].is_array() {
        a.gemini = true;
        return Ok(Json(first));
    }
    if !first["url"].is_string() {
        return Err(error(
            "Unable to open Google sign-in. Try Use saved sign-in.",
        ));
    }
    let weak = std::sync::Arc::downgrade(&app.accounts);
    a.connecting = Some(tokio::spawn(async move {
        let result = process.read().await;
        if let Some(shared) = weak.upgrade() {
            if let Ok(mut accounts) = shared.lock() {
                if accounts.epoch != epoch {
                    return;
                }
                accounts.gemini = result.is_ok_and(|v| v["done"] == true);
                accounts.gemini_error = !accounts.gemini;
                accounts.connecting = None;
            }
        }
    }));
    Ok(Json(first))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_are_distinct() {
        let mut p = Profiles {
            current: "default".into(),
            names: BTreeMap::from([("default".into(), "Personal".into())]),
        };
        p.change("add", None, Some("Work")).unwrap();
        let work = p.current.clone();
        assert_eq!(work.len(), 32);
        assert!(p.change("switch", Some("../x"), None).is_err());
        assert!(p.change("add", None, Some("personal")).is_err());
        p.change("switch", Some("default"), None).unwrap();
        assert_eq!(p.names[&work], "Work");
    }
}
