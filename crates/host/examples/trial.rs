use nitro_host::{model::*, Editor};
use serde_json::{json, Value};
use std::io::{self, BufRead};
use std::time::Instant;
#[tokio::main(worker_threads = 2)]
async fn main() {
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut e = Editor::new();
        let mut i = 0;
        for part in input["initial"].as_array().unwrap() {
            let p = part.as_array().unwrap();
            let mut ops = vec![
                json!({"kind":format!("create_{}",p[1].as_str().unwrap()),"target":p[0],"size":p[2..5],"unit":"mm","purpose":"fixture"}),
            ];
            if p.len() == 8 {
                ops.push(json!({"kind":"move","target":p[0],"position":p[5..],"unit":"mm"}));
            }
            for op in ops {
                e.apply(
                    serde_json::from_value(
                        json!({"schema":1,"op_id":format!("init{i}"),"base_rev":i,"op":op}),
                    )
                    .unwrap(),
                )
                .unwrap();
                i += 1;
            }
        }
        let prompt = input["prompt"].as_str().unwrap();
        let seed = input["seed"].as_u64().unwrap() as u32;
        let mut out = json!({"input":input,"direct":direct(&e,prompt).is_some(),"payload":payload(&e,prompt,seed),"chunks":[],"previews":[]});
        let mut n = 0;
        let start = Instant::now();
        let now = || start.elapsed().as_secs_f64() * 1000.;
        let res = run(&Ollama, e, prompt, seed, |s, t| {
            out["chunks"]
                .as_array_mut()
                .unwrap()
                .push(json!([now(), s]));
            if t.count() > n {
                n = t.count();
                out["previews"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!([now(), t.preview().snapshot().scene]));
            }
            Ok(())
        })
        .await;
        out["total_ms"] = json!(now());
        match res {
            Ok(Some(e)) => out["result"] = json!(e.snapshot()),
            Ok(None) => out["result"] = json!("clarify"),
            Err(e) => out["error"] = json!(e),
        }
        println!("{out}");
    }
}
