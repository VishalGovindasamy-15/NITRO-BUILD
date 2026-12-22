use nitro_domain::{Edit, Scene};
use nitro_geometry::Session;
use std::time::Instant;
fn mesh(size: [f64; 3]) -> Result<String, String> {
    let mut s = Session::new();
    s.evaluate(
        &format!("part=box({},{},{})", size[0], size[1], size[2]),
        Some("mm"),
    )
    .map_err(|e| e.to_string())?;
    Ok(format!(
        "{:032x}",
        s.mesh("part")
            .map_err(|e| e.to_string())?
            .geometry_fingerprint()
    ))
}
fn run() -> Result<(), String> {
    let mut scene = Scene::table(mesh)?;
    if std::env::args().nth(1).as_deref() == Some("fixture") {
        println!(
            "{}",
            serde_json::to_string_pretty(&scene).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let prototype = scene.objects["top"].clone();
    for i in 0..45 {
        let mut layer = prototype.clone();
        layer.id = format!("extra{i:02}");
        scene.objects.insert(layer.id.clone(), layer);
    }
    let mut samples = Vec::new();
    let mut traces = Vec::new();
    for i in 0..100 {
        let start = Instant::now();
        let target = format!("extra{:02}", i % 45);
        let edit = if i % 2 == 0 {
            Edit::Color {
                target: target.clone(),
                rgba: [0.3, 0.5, i as f32 / 100., 1.],
            }
        } else {
            Edit::Transform {
                target: target.clone(),
                position: [i as f64, 0., 0.],
            }
        };
        let trace = scene.apply(edit, |_| Err("unexpected rebuild".into()))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.);
        if trace.changed != vec![target] || !trace.rebuilt.is_empty() {
            return Err("incorrect invalidation".into());
        }
        traces.push(trace);
    }
    println!(
        "{}",
        serde_json::json!({"objects":scene.objects.len(),"samples_ms":samples,"traces":traces})
    );
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
