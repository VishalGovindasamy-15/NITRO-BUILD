mod activity;
mod catalogue;
mod chatgpt_sign_in;
mod drafts;
mod gemini;
mod loopback_redirect;
mod provider_oauth;
mod providers;
mod speech;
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
    accounts: Arc<Mutex<providers::Accounts>>,
    drafts: Arc<Mutex<drafts::Drafts>>,
    speech: Arc<tokio::sync::Mutex<Option<speech::Worker>>>,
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
async fn patch_layer(
    State(app): State<App>,
    Json(patch): Json<nitro_host::model::LayerPatch>,
) -> Result<Json<Snapshot>, ApiError> {
    mutate(app, move |e| e.patch(patch)).await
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prompt {
    request: String,
    base_rev: u64,
    provider: Option<String>,
    account: Option<String>,
    model: Option<String>,
    #[serde(default)]
    consent: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    activity: bool,
}
async fn model_turn(
    State(app): State<App>,
    Json(input): Json<Prompt>,
) -> Result<axum::response::Response, ApiError> {
    use axum::{body::Body, response::IntoResponse};
    use nitro_host::model::interactive;
    use serde_json::json;
    let permit = app.workers.clone().try_acquire_owned().map_err(error)?;
    let editor = app.editor.lock().map_err(error)?.clone();
    if editor.snapshot().scene.revision != input.base_rev {
        return Err(error("stale scene"));
    }
    let route = app.accounts.lock().map_err(error)?.route(
        input.provider.as_deref().unwrap_or("ollama"),
        input.model.as_deref().unwrap_or("qwen2.5-coder:7b"),
        input.consent,
    )?;
    if input.provider.as_deref() == Some("antigravity")
        && input.account.as_deref().unwrap_or("default") != route.account
    {
        return Err(error("Gemini profile changed. Select the model again."));
    }
    let job = app.drafts.lock().map_err(error)?.begin();
    let (tx, rx) = tokio::sync::mpsc::channel::<String>(128);
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        tokio::runtime::Handle::current().block_on(async{
 let started=std::time::Instant::now();
 let observed=activity::Observed{route:&route,events:input.activity.then_some(&tx)};
 let mut previous=0;
 let mut known=std::collections::BTreeSet::new();
 if input.draft{
    if let Some(early)=nitro_host::model::quick_preview(&editor,&input.request){
        let snap=early.snapshot();
        let Ok(mut d)=app.drafts.lock() else{return};
        let Ok(frame)=d.frame(job,input.base_rev,&snap.scene) else{return};
        if tx.try_send(format!("{}\n",json!({"job":job,"frame":frame,"layer":"Provisional shape","provisional":true,"preview":snap}))).is_err(){return}
    }
 }
 let result=tokio::select!{
 biased;
 _=tx.closed()=>return,
 r=interactive(&observed,editor,&input.request,23,|_,turn|{
 if !app.drafts.lock().map_err(|_|"Draft lock")?.current(job){return Err("Superseded".into())}
 if turn.count()>previous{
 previous=turn.count();
 let mut snap=turn.preview().snapshot();
 let frame=if input.draft{app.drafts.lock().map_err(|_|"Draft lock")?.frame(job,input.base_rev,&snap.scene)?}else{previous};
 let layer=turn.last_layer();
 snap.meshes.retain(|hash,_|known.insert(hash.clone()));
 tx.try_send(format!("{}\n",json!({"job":job,"frame":frame,"layer":layer,"preview":snap}))).map_err(|_|"cancelled")?;
 }
 Ok(())
 })=>r
 };
 if tx.is_closed(){return}
 let mut event={
 let Ok(mut pending)=app.drafts.lock()else{return};
 if !pending.current(job){return}
 match result{
 Ok(Some(next)) if input.draft=>{
 let snapshot=next.snapshot();
 pending.publish(job,input.base_rev,next);
 json!({"draft":snapshot,"job":job})
 },
 Ok(Some(next))=>match app.editor.lock(){
 Ok(mut current) if current.snapshot().scene.revision==input.base_rev&&!tx.is_closed()=>{
 *current=next;json!({"final":current.snapshot()})
 }
 _=>json!({"error":"Scene changed during modeling"})
 },
 Ok(None)=>json!({"error":"Which object should I change? You can also describe a new object without measurements."}),
 Err(e)=>json!({"error":e})
 }};
 if input.activity {event["hostMs"]=json!(started.elapsed().as_secs_f64()*1000.);}
 let _=tx.send(format!("{event}\n")).await;
 });
    });
    let stream = futures_util::stream::unfold(rx, |mut rx| async {
        rx.recv()
            .await
            .map(|s| (Ok::<_, std::convert::Infallible>(s), rx))
    });
    Ok((
        [
            ("content-type", "application/x-ndjson"),
            ("cache-control", "no-store"),
        ],
        Body::from_stream(stream),
    )
        .into_response())
}
async fn freeze(
    State(app): State<App>,
    Json((job, frame)): Json<(u64, usize)>,
) -> Result<Json<u64>, ApiError> {
    let mut d = app.drafts.lock().map_err(error)?;
    let e = app.editor.lock().map_err(error)?;
    Ok(Json(d.freeze(job, frame, &e).map_err(error)?))
}
async fn resolve(State(app): State<App>, Json(id): Json<u64>) -> Result<Json<Snapshot>, ApiError> {
    let mut pending = app.drafts.lock().map_err(error)?;
    let mut e = app.editor.lock().map_err(error)?;
    if id == 0 {
        pending.begin();
    } else {
        pending.accept(id, &mut e).map_err(error)?;
    }
    Ok(Json(e.snapshot()))
}
async fn local_only(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let h = req.headers();
    let host = h.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
    if !matches!(host.split(':').next(), Some("localhost" | "127.0.0.1"))
        || h.get("origin")
            .is_some_and(|o| o != format!("http://{host}").as_str())
        || (req.method() == "POST"
            && req.uri().path() != "/api/audio"
            && !req.uri().path().starts_with("/api/audio/")
            && !h
                .get("content-type")
                .is_some_and(|v| v.as_bytes().starts_with(b"application/json")))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::var("NITRO_PORT")
        .unwrap_or_else(|_| "3210".into())
        .parse::<u16>()?;
    let web = std::env::var("NITRO_WEB_DIR").unwrap_or_else(|_| "web/dist".into());
    let state = App {
        accounts: Default::default(),
        drafts: Default::default(),
        speech: Arc::new(tokio::sync::Mutex::new(None)),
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
        .route("/api/model", post(model_turn))
        .route("/api/freeze", post(freeze))
        .route("/api/resolve", post(resolve))
        .route("/api/providers", post(providers::configure))
        .route("/api/audio/{id}/{n}", post(speech::audio))
        .route("/api/layer", post(patch_layer))
        .route("/api/edit", post(edit))
        .route("/api/undo", post(undo))
        .route("/api/script", post(script))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .fallback_service(ServeDir::new(web))
        .layer(axum::middleware::from_fn(local_only))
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
