#[path = "edits.rs"]
mod edits;
pub use edits::LayerPatch;
// Local constrained chat. Partial geometry stays private until a clean terminal record.
#[path = "design.rs"]
mod design;
use super::{Editor, Operation, Record};
pub use design::{interactive, quick_preview};
use http_body_util::{BodyExt, Full};
use hyper::{body::Bytes, Request};
use hyper_util::rt::TokioIo;
use nitro_protocol::Unit;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::net::TcpStream;

fn record(editor: &Editor, op: Operation) -> Record {
    let base_rev = editor.scene.revision;
    Record {
        schema: 1,
        base_rev,
        op_id: format!("model-{base_rev}"),
        op,
    }
}
pub fn direct(editor: &Editor, text: &str) -> Option<Record> {
    let words: Vec<_> = text
        .trim()
        .trim_end_matches('.')
        .split_whitespace()
        .collect();
    let [verb, id, axis, "to", value, unit] = words.as_slice() else {
        return None;
    };
    if !verb.eq_ignore_ascii_case("set") || !editor.scene.objects.contains_key(*id) {
        return None;
    }
    let axis = ["length", "width", "height"]
        .iter()
        .position(|a| a == axis)?;
    let scale = match *unit {
        "mm" => 1.,
        "cm" => 10.,
        "m" | "metres" => 1000.,
        "in" | "inches" => 25.4,
        _ => return None,
    };
    Some(record(
        editor,
        Operation::SetDimension {
            target: id.to_string(),
            axis,
            value: value.parse::<f64>().ok()? * scale,
            unit: Unit::Mm,
        },
    ))
}

pub struct Turn {
    original: Editor,
    staged: Editor,
    prompt: String,
    buffer: String,
    steps: Vec<String>,
    clarify: bool,
}
impl Turn {
    pub fn new(editor: Editor, prompt: &str) -> Self {
        Self {
            staged: editor.clone(),
            original: editor,
            prompt: prompt.to_lowercase(),
            buffer: String::new(),
            steps: vec![],
            clarify: false,
        }
    }
    pub fn count(&self) -> usize {
        if self.clarify {
            0
        } else {
            self.steps.len()
        }
    }
    pub fn last_layer(&self) -> Option<&str> {
        self.steps
            .last()
            .map(|s| s.split_whitespace().nth(1).unwrap_or(s))
    }
    pub fn preview(&self) -> &Editor {
        &self.staged
    }
    pub fn feed(&mut self, fragment: &str) -> Result<(), String> {
        self.feed_each(fragment, |_| Ok(()))
    }
    fn feed_each(
        &mut self,
        fragment: &str,
        mut emit: impl FnMut(&Turn) -> Result<(), String>,
    ) -> Result<(), String> {
        self.buffer.push_str(fragment);
        if self.buffer.len() > 8192 {
            return Err("reply limit".into());
        }
        let mut rest = self.buffer.trim_start();
        if rest.is_empty() {
            return Ok(());
        }
        rest = rest.strip_prefix('[').ok_or("expected array")?.trim_start();
        let mut i = 0;
        while !rest.is_empty() && !rest.starts_with(']') {
            if i >= 16 {
                return Err("step limit".into());
            }
            let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<String>();
            let step = match stream.next() {
                Some(Ok(s)) => s,
                Some(Err(e)) if e.is_eof() => break,
                _ => return Err("invalid command".into()),
            };
            if i == self.steps.len() {
                if self.clarify {
                    return Err("mixed clarification".into());
                }
                if step == "clarify" && i == 0 {
                    self.clarify = true;
                } else {
                    let op = parse(&self.prompt, &step)?;
                    self.staged.apply(record(&self.staged, op))?;
                }
                self.steps.push(step);
                emit(self)?;
            }
            i += 1;
            rest = rest[stream.byte_offset()..].trim_start();
            if rest.starts_with(']') || rest.is_empty() {
                break;
            }
            rest = rest
                .strip_prefix(',')
                .ok_or("missing separator")?
                .trim_start();
        }
        Ok(())
    }
    pub fn finish(mut self) -> Result<Option<Editor>, String> {
        let steps: Vec<String> = serde_json::from_str(&self.buffer).map_err(|e| e.to_string())?;
        if steps != self.steps || steps.is_empty() {
            return Err("empty or incomplete reply".into());
        }
        if self.clarify {
            return Ok(None);
        }
        self.staged.history = self.original.history;
        self.staged.history.push(self.original.scene);
        if self.staged.history.len() > 64 {
            self.staged.history.remove(0);
        }
        self.staged.collect_assets();
        Ok(Some(self.staged))
    }
}
fn parse(prompt: &str, step: &str) -> Result<Operation, String> {
    let w: Vec<_> = step.split_whitespace().collect();
    let id = *w.get(1).ok_or("missing target")?;
    if !prompt
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .any(|x| x == id.to_lowercase())
    {
        return Err("target absent from request".into());
    }
    let target = id.to_owned();
    if let ["cube", _, edge] = w.as_slice() {
        let d = edge.parse().map_err(|_| "bad cube size")?;
        return Ok(Operation::CreateBox {
            target,
            size: [d; 3],
            unit: Unit::Mm,
            purpose: "cube".into(),
        });
    }
    if w[0] == "move" {
        if let Some((prefix, _)) = prompt.split_once("centered at") {
            let clause = prefix
                .rsplit(" and ")
                .next()
                .unwrap_or(prefix)
                .rsplit(" then ")
                .next()
                .unwrap_or(prefix);
            if !clause
                .split_whitespace()
                .any(|x| x.eq_ignore_ascii_case(id))
            {
                return Err("placement target mismatch".into());
            }
        }
    }
    let unit = Unit::Mm;
    let number = |x: &str| x.parse::<f64>().map_err(|_| "invalid number");
    if let ["set", _, a, v] = w.as_slice() {
        let axis = ["x", "y", "z"].iter().position(|x| x == a).ok_or("axis")?;
        return Ok(Operation::SetDimension {
            target,
            axis,
            value: number(v)?,
            unit,
        });
    }
    let [kind, _, x, y, z] = w.as_slice() else {
        return Err("invalid step".into());
    };
    let size = [number(x)?, number(y)?, number(z)?];
    let purpose = format!("{kind} primitive");
    Ok(match *kind {
        "box" => Operation::CreateBox {
            target,
            size,
            unit,
            purpose,
        },
        "cylinder" => Operation::CreateCylinder {
            target,
            size,
            unit,
            purpose,
        },
        "ellipsoid" => Operation::CreateEllipsoid {
            target,
            size,
            unit,
            purpose,
        },
        "move" => Operation::Move {
            target,
            position: size,
            unit,
        },
        _ => return Err("unsupported operation".into()),
    })
}

fn placement(text: &str) -> Option<(&str, [f64; 3])> {
    let (prefix, tail) = text
        .trim()
        .trim_end_matches('.')
        .split_once(" centered at (")?;
    let parts = tail
        .strip_suffix(") mm")?
        .split(',')
        .map(|v| v.trim().parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if !parts.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some((prefix, parts.try_into().ok()?))
}
const SKILL: &str = include_str!("../../../skills/nitro-modeling/SKILL.md");
fn guidance(schema: &str, assembly: bool) -> String {
    let body = SKILL.split_once("## Scene decisions").unwrap().1;
    let end = if assembly {
        "## Editor integration"
    } else {
        "## Shape planning"
    };
    format!("{}\n{}", body.split_once(end).unwrap().0.trim(), schema)
}
pub fn payload(editor: &Editor, prompt: &str, seed: u32) -> Value {
    let prompt = placement(prompt).map_or(prompt, |p| p.0);
    let parts: Vec<_> = editor
        .scene
        .objects
        .values()
        .map(|l| {
            let [x, y, z] = l.geometry.size_mm;
            let [a, b, c] = l.transform;
            json!([l.id, l.geometry.recipe, x, y, z, a, b, c])
        })
        .collect();
    json!({"model":"qwen2.5-coder:7b","stream":true,
 "format":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":16},
 "options":{"num_ctx":2048,"num_predict":256,"temperature":0,"seed":seed},
 "messages":[{"role":"system","content":guidance(include_str!("../../../fixtures/model/system.txt"),false)},{"role":"user","content":json!({"parts":parts,"request":prompt}).to_string()}]})
}
pub trait Provider {
    fn stream(
        &self,
        request: Value,
        on_text: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send;
}
pub struct Ollama;
impl Provider for Ollama {
    async fn stream(
        &self,
        request: Value,
        mut on_text: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        let socket = TcpStream::connect("127.0.0.1:11434")
            .await
            .map_err(|e| e.to_string())?;
        let (mut tx, connection) = hyper::client::conn::http1::handshake(TokioIo::new(socket))
            .await
            .map_err(|e| e.to_string())?;
        let task = tokio::spawn(connection);
        struct Close(tokio::task::JoinHandle<Result<(), hyper::Error>>);
        impl Drop for Close {
            fn drop(&mut self) {
                self.0.abort();
            }
        }
        let _close = Close(task);
        let req = Request::post("/api/chat")
            .header("Host", "127.0.0.1:11434")
            .header("Content-Type", "application/json")
            .body(Full::new(Bytes::from(request.to_string())))
            .map_err(|e| e.to_string())?;
        let mut res = tx.send_request(req).await.map_err(|e| e.to_string())?;
        if !res.status().is_success() {
            return Err(res.status().to_string());
        }
        let mut line = Vec::new();
        while let Some(frame) = res.body_mut().frame().await {
            let frame = frame.map_err(|e| e.to_string())?;
            if let Some(data) = frame.data_ref() {
                for &b in data {
                    if b != b'\n' {
                        if line.len() >= 65536 {
                            return Err("oversize".into());
                        }
                        line.push(b);
                        continue;
                    }
                    let r: Value = serde_json::from_slice(&line).map_err(|e| e.to_string())?;
                    line.clear();
                    // Adapted from DeskDive brain/ollama.rs absorb (docs/licenses/DeskDive-MIT.txt).
                    if r.get("error").is_some() || r["message"].get("tool_calls").is_some() {
                        return Err("provider error".into());
                    }
                    let text = r["message"]["content"].as_str().ok_or("invalid fragment")?;
                    if !text.is_empty() {
                        on_text(text)?;
                    }
                    if r["done"] == true {
                        if r["done_reason"] != "stop" {
                            return Err("interrupted".into());
                        }
                        return Ok(());
                    }
                }
            }
        }
        Err("provider disconnected".into())
    }
}
pub async fn run(
    provider: &impl Provider,
    editor: Editor,
    prompt: &str,
    seed: u32,
    mut preview: impl FnMut(&str, &Turn) -> Result<(), String> + Send,
) -> Result<Option<Editor>, String> {
    if let Some(op) = direct(&editor, prompt) {
        let mut e = editor;
        e.apply(op)?;
        return Ok(Some(e));
    }
    if prompt.trim().is_empty() || prompt.len() > 1024 {
        return Err("invalid request".into());
    }
    let lower = prompt.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .collect();
    let names_existing = editor
        .scene
        .objects
        .keys()
        .any(|name| words.contains(&name.to_lowercase().as_str()));
    let is_edit = matches!(
        words.first(),
        Some(&("move" | "set" | "lower" | "raise" | "double" | "halve" | "reduce" | "increase"))
    );
    if (is_edit && !names_existing)
        || (!lower.chars().any(|c| c.is_ascii_digit())
            && !words
                .iter()
                .any(|w| matches!(*w, "double" | "halve" | "half" | "twice")))
    {
        return Ok(None);
    }
    let request = payload(&editor, prompt, seed);
    let mut turn = Turn::new(editor, prompt);
    tokio::time::timeout(
        Duration::from_secs(60),
        provider.stream(request, |s| turn.feed_each(s, |state| preview(s, state))),
    )
    .await
    .map_err(|_| "timeout")??;
    if let Some((prefix, coords)) = placement(prompt) {
        if !turn.clarify {
            let clause = prefix
                .rsplit(" then ")
                .next()
                .unwrap_or(prefix)
                .rsplit(" and ")
                .next()
                .unwrap_or(prefix);
            let mut matches = turn.staged.scene.objects.keys().filter(|id| {
                clause
                    .split_whitespace()
                    .any(|w| w.eq_ignore_ascii_case(id))
            });
            let target = matches.next().ok_or("unknown placement target")?.clone();
            if matches.next().is_some() {
                return Err("ambiguous placement".into());
            }
            let old = turn.staged.scene.objects[&target].transform;
            let op = Operation::Move {
                target,
                position: [0, 1, 2].map(|i| coords[i] - old[i]),
                unit: Unit::Mm,
            };
            turn.staged.apply(record(&turn.staged, op))?;
        }
    }
    turn.finish()
}
