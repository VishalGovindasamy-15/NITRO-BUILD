use nitro_geometry::Session;
use std::{
    io::{self, Read},
    time::Instant,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let iterations: usize = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "1".into())
        .parse()?;
    if iterations == 0 || iterations > 1000 {
        return Err("iterations must be 1..1000".into());
    }
    let mut script = String::new();
    io::stdin().read_to_string(&mut script)?;
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..iterations {
        let mut session = Session::new();
        let start = Instant::now();
        session.evaluate(&script, Some("mm"))?;
        times.push(start.elapsed().as_secs_f64() * 1000.);
        let mesh = session.mesh("part")?;
        last = Some(serde_json::json!({"inspection":session.inspect("part")?, "mesh": &*mesh}));
    }
    println!(
        "{}",
        serde_json::json!({"evaluation_ms":times,"result":last})
    );
    Ok(())
}
