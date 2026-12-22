use axum::{
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use nitro_host::{Editor, Snapshot};
use nitro_protocol::Record;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;
use tower_http::services::ServeDir;
#[derive(Clone)]
struct App {
    editor: Arc<Mutex<Editor>>,
    workers: Arc<Semaphore>,
}
type ApiError = (StatusCode, Json<serde_json::Value>);
fn error(message: impl ToString) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({"error":message.to_string()})),
    )
}
async fn mutate(
    app: App,
    action: impl FnOnce(&mut Editor) -> Result<(), String> + Send + 'static,
) -> Result<Json<Snapshot>, ApiError> {
    let permit = app.workers.clone().try_acquire_owned().map_err(|_| {
        (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({"error":"geometry queue full"})),
        )
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut editor = app.editor.lock().map_err(error)?;
        action(&mut editor).map_err(error)?;
        Ok(Json(editor.snapshot()))
    })
    .await
    .map_err(error)?
}
async fn scene(State(app): State<App>) -> Result<Json<Snapshot>, ApiError> {
    Ok(Json(app.editor.lock().map_err(error)?.snapshot()))
}
async fn table(State(app): State<App>) -> Result<Json<Snapshot>, ApiError> {
    mutate(app, Editor::create_table).await
}
async fn undo(State(app): State<App>) -> Result<Json<Snapshot>, ApiError> {
    mutate(app, Editor::undo).await
}
async fn edit(
    State(app): State<App>,
    Json(record): Json<Record>,
) -> Result<Json<Snapshot>, ApiError> {
    mutate(app, move |e| e.apply(record)).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Script {
    text: String,
}
async fn script(
    State(app): State<App>,
    Json(body): Json<Script>,
) -> Result<Json<Snapshot>, ApiError> {
    mutate(app, move |e| e.apply_script(body.text.as_bytes())).await
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::var("NITRO_PORT")
        .unwrap_or_else(|_| "3210".into())
        .parse::<u16>()?;
    let web = std::env::var("NITRO_WEB_DIR").unwrap_or_else(|_| "web/dist".into());
    let state = App {
        editor: Arc::new(Mutex::new(Editor::new())),
        workers: Arc::new(Semaphore::new(2)),
    };
    let router = Router::new()
        .route(
            "/health",
            get(|| async { Json(serde_json::json!({"status":"ok"})) }),
        )
        .route("/api/scene", get(scene))
        .route("/api/table", post(table))
        .route("/api/edit", post(edit))
        .route("/api/undo", post(undo))
        .route("/api/script", post(script))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .fallback_service(ServeDir::new(web))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    println!("NITRO BUILD http://{}", listener.local_addr()?);
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
