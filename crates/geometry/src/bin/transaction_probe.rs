use nitro_geometry::Session;
use std::time::Instant;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    for count in [1, 10, 100, 500] {
        let mut session = Session::new();
        let script = (0..count)
            .map(|n| format!("p{n} = box(10,5,2,at=({},0,0))", n * 20))
            .collect::<Vec<_>>()
            .join("\n");
        session.evaluate(&script, Some("mm"))?;
        let unrelated = session
            .mesh(&format!("p{}", count - 1))?
            .geometry_fingerprint();
        let mut samples = Vec::new();
        for i in 0..30 {
            let start = Instant::now();
            session.evaluate(&format!("p0 = box({},5,2)", 10 + i % 2), None)?;
            samples.push(start.elapsed().as_secs_f64() * 1000.);
        }
        if count > 1
            && session
                .mesh(&format!("p{}", count - 1))?
                .geometry_fingerprint()
                != unrelated
        {
            return Err("unrelated part changed".into());
        }
        let previous = session.mesh("p0")?.geometry_fingerprint();
        if session
            .evaluate("units(\"in\")\np0 = box(-1,2,3)", None)
            .is_ok()
            || session.unit() != "mm"
            || session.mesh("p0")?.geometry_fingerprint() != previous
        {
            return Err("rollback failed".into());
        }
        rows.push(serde_json::json!({"parts":count,"transaction_ms":samples}));
    }
    println!("{}", serde_json::json!(rows));
    Ok(())
}
