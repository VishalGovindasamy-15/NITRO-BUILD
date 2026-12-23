//! Local, session-scoped connections. Only explicit per-turn selections use cloud inference.
use super::{catalogue, chatgpt_sign_in as login, error, ApiError, App};
use axum::{extract::State, Json};
use nitro_host::model::{Ollama, Provider};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

const GOOGLE: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
const OPENAI: &str = "https://api.openai.com/v1";
const LOCAL: &str = "http://127.0.0.1:11434";
#[derive(Default)]
pub struct Accounts {
    pub gemini: bool,
    pub profiles: super::gemini::Profiles,
    pub epoch: u64,
    pub connecting: Option<tokio::task::JoinHandle<()>>,
    pub gemini_error: bool,
    google: Option<String>,
    plan: Option<String>,
    signing: Option<Arc<login::SignIn>>,
    failure: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    action: String,
    provider: String,
    key: Option<String>,
    account: Option<String>,
    label: Option<String>,
}
#[derive(Clone)]
pub struct Route {
    provider: String,
    model: String,
    token: String,
    pub account: String,
}
fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| "HTTPS unavailable".into())
}
impl Accounts {
    fn token(&self, provider: &str) -> Option<String> {
        match provider {
            "antigravity" if self.gemini => Some(String::new()),
            "google" => self.google.clone(),
            "openai" => self.plan.as_ref().and_then(|s| {
                let v: Value = serde_json::from_str(s).ok()?;
                if v["expires_at"].as_u64()? <= std::time::UNIX_EPOCH.elapsed().ok()?.as_secs() + 30
                {
                    return None;
                }
                Some(v["access_token"].as_str()?.into())
            }),
            "ollama" => Some(String::new()),
            _ => None,
        }
    }
    pub fn route(&self, provider: &str, model: &str, consent: bool) -> Result<Route, ApiError> {
        if !matches!(provider, "antigravity" | "google" | "ollama" | "openai")
            || model.is_empty()
            || model.len() > 128
            || !model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._:/".contains(c))
        {
            return Err(error("Choose a valid model"));
        }
        if provider != "ollama" && !consent {
            return Err(error("Cloud consent required"));
        }
        if provider == "ollama" && (model.contains(":cloud") || model.ends_with("-cloud")) {
            return Err(error("Select a locally installed model"));
        }
        Ok(Route {
            provider: provider.into(),
            account: self.profiles.current.clone(),
            model: model.into(),
            token: self
                .token(provider)
                .ok_or_else(|| error("Connect the selected provider first"))?,
        })
    }
}

pub async fn configure(
    State(app): State<App>,
    Json(c): Json<Command>,
) -> Result<Json<Value>, ApiError> {
    let name = c.provider.as_str();
    if name == "antigravity"
        && matches!(
            c.action.as_str(),
            "login" | "disconnect" | "models" | "add" | "switch" | "logout" | "rename"
        )
    {
        return super::gemini::configure(app, &c.action, c.account.as_deref(), c.label.as_deref())
            .await;
    }
    let token = {
        let mut a = app.accounts.lock().map_err(error)?;
        match c.action.as_str() {
            "status" => {
                return Ok(Json(
                    json!({"profiles":a.profiles,"providers":catalogue::catalogue(),"google":a.google.is_some(),"openai":a.token("openai").is_some(),"antigravity":a.gemini,"waiting":if name=="antigravity"{a.connecting.is_some()}else{a.signing.is_some()},"error":if name=="antigravity"{a.gemini_error.then_some("Google sign-in did not finish.")}else{a.failure.as_deref()}}),
                ))
            }
            "disconnect" => {
                match name {
                    "google" => a.google = None,
                    "openai" => {
                        a.plan = None;
                        a.failure = None;
                        if let Some(s) = a.signing.take() {
                            s.cancel();
                        }
                    }
                    _ => return Err(error("Unknown connection")),
                }
                return Ok(Json(json!({"disconnected":true})));
            }
            "login" if name == "openai" => {
                let host = login::host_id(std::path::Path::new(".")).map_err(error)?;
                let signing = Arc::new(
                    login::SignIn::start(
                        &login::Endpoints::configured(),
                        host,
                        a.plan.as_deref().and_then(login::Registration::from_record),
                    )
                    .map_err(error)?,
                );
                let url = signing.url().to_owned();
                if let Some(old) = a.signing.replace(signing.clone()) {
                    old.cancel()
                }
                a.failure = None;
                let shared = app.accounts.clone();
                tokio::task::spawn_blocking(move || {
                    let outcome = signing.finish();
                    if let Ok(mut a) = shared.lock() {
                        if a.signing.as_ref().is_some_and(|s| Arc::ptr_eq(s, &signing)) {
                            a.signing = None;
                            match outcome{Ok(plan)=>a.plan=Some(plan),Err(_)=>a.failure=Some("Sign-in did not complete. Check account eligibility and retry.".into())}
                        }
                    }
                });
                return Ok(Json(json!({"url":url})));
            }
            "models" => {}
            _ => return Err(error("Unknown action")),
        }
        if name == "google" && c.key.is_some() {
            c.key.as_deref().unwrap_or_default().trim().to_owned()
        } else {
            a.token(name)
                .ok_or_else(|| error("Connect this account first"))?
        }
    };
    let http = client().map_err(error)?;
    let req = match name {
        "google" if !token.is_empty() => http.get(format!("{GOOGLE}/models")).bearer_auth(&token),
        "openai" => http.get(format!("{OPENAI}/models")).bearer_auth(&token),
        "ollama" => http.get(format!("{LOCAL}/api/tags")),
        _ => return Err(error("Enter a Gemini API key")),
    };
    let response = req
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|_| error("Provider unavailable. Check the connection."))?;
    if !response.status().is_success() {
        return Err(error(format!(
            "Model listing failed ({})",
            response.status()
        )));
    }
    let body: Value = response
        .json()
        .await
        .map_err(|_| error("Invalid model catalog"))?;
    let models = catalog(name, &body);
    if models.is_empty() {
        return Err(error("No eligible models available"));
    }
    if name == "google" && c.key.is_some() {
        app.accounts.lock().map_err(error)?.google = Some(token)
    }
    Ok(Json(json!({"models":models})))
}
fn catalog(provider: &str, body: &Value) -> Vec<String> {
    body[if provider == "google" {
        "data"
    } else {
        "models"
    }]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|m| {
        let id = match provider {
            "google" => m["id"].as_str()?.trim_start_matches("models/"),
            "openai" if m["visibility"] == "list" => m["slug"].as_str()?,
            "ollama" if m.get("remote_host").is_none() => m["name"].as_str()?,
            _ => return None,
        };
        if provider == "google"
            && (!id.starts_with("gemini-")
                || ["embedding", "image", "tts", "audio", "live"]
                    .iter()
                    .any(|word| id.contains(word)))
        {
            return None;
        }
        if provider == "ollama" && (id.contains(":cloud") || id.ends_with("-cloud")) {
            return None;
        }
        Some(id.to_owned())
    })
    .collect()
}
impl Provider for Route {
    async fn stream(
        &self,
        mut request: Value,
        mut emit: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        request["model"] = json!(self.model);
        if self.provider == "ollama" {
            return Ollama.stream(request, emit).await;
        }
        if self.provider == "antigravity" {
            let mut p = super::gemini::Session::start(
                json!({"action":"prompt","account":self.account,"model":self.model,"messages":request["messages"]}),
            )
            .await?;
            loop {
                let event = p.read().await?;
                if event["done"] == true {
                    return Ok(());
                }
                emit(
                    event["delta"]
                        .as_str()
                        .ok_or("Missing Google model output")?,
                )?;
            }
        }
        let google = self.provider == "google";
        let (url, body) = if google {
            (
                format!("{GOOGLE}/chat/completions"),
                json!({"model":self.model,"messages":request["messages"],"stream":true,"temperature":0,"response_format":{"type":"json_schema","json_schema":{"name":"commands","schema":request["format"]}}}),
            )
        } else {
            (
                format!("{OPENAI}/responses"),
                json!({"model":self.model,"instructions":request["messages"][0]["content"],"input":request["messages"][1]["content"],"stream":true,"store":false}),
            )
        };
        let mut response = client()?
            .post(url)
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
            .map_err(|_| "Cloud provider unavailable")?;
        if !response.status().is_success() {
            return Err(format!("Cloud request failed ({})", response.status()));
        }
        let mut buffer = Vec::<u8>::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| "Stream disconnected")? {
            buffer.extend_from_slice(&chunk);
            if buffer.len() > 1048576 {
                return Err("Oversize provider event".into());
            }
            while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                let bytes = buffer.drain(..=end).collect::<Vec<_>>();
                let line = std::str::from_utf8(&bytes)
                    .map_err(|_| "Invalid UTF-8")?
                    .trim();
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                if google && data.trim() == "[DONE]" {
                    return Ok(());
                }
                let event: Value =
                    serde_json::from_str(data).map_err(|_| "Invalid provider data")?;
                if !google && event["type"] == "response.completed" {
                    return Ok(());
                }
                if event.get("error").is_some() || event["type"] == "response.failed" {
                    return Err("Provider rejected the request".into());
                }
                if google {
                    if let Some(text) = event["choices"][0]["delta"]["content"].as_str() {
                        emit(text)?
                    }
                } else if event["type"] == "response.output_text.delta" {
                    emit(event["delta"].as_str().ok_or("Missing delta")?)?
                }
            }
        }
        Err("Incomplete cloud response".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_and_consent() {
        assert_eq!(
            catalog(
                "google",
                &json!({"data":[{"id":"models/gemini-flash"},{"id":"gemini-embedding-1"}]})
            ),
            ["gemini-flash"]
        );
        assert_eq!(
            catalog(
                "ollama",
                &json!({"models":[{"name":"small"},{"name":"other:cloud"}]})
            ),
            ["small"]
        );
        let a = Accounts {
            google: Some("fixture".into()),
            ..Default::default()
        };
        assert!(a.route("google", "gemini", false).is_err());
        assert!(a.route("google", "gemini", true).is_ok());
        assert!(a.route("ollama", "model:cloud", false).is_err());
        assert!(a.route("openai", "model", true).is_err());
    }
}
