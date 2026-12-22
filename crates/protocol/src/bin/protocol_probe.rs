use nitro_protocol::Decoder;
use std::{
    io::{self, Read},
    time::Instant,
};
fn run() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("benchmark") {
        let corpus = include_bytes!("../../../../fixtures/protocol/operations.ndjson");
        let mut samples = Vec::new();
        let mut count = 0;
        for _ in 0..1000 {
            let start = Instant::now();
            let mut d = Decoder::new();
            for chunk in corpus.chunks(7) {
                count += d.feed(chunk)?.len();
            }
            d.finish()?;
            samples.push(start.elapsed().as_secs_f64() * 1000.);
        }
        println!(
            "{}",
            serde_json::json!({"samples_ms":samples,"accepted":count,"fixture_bytes":corpus.len()})
        );
    } else {
        let mut input = Vec::new();
        io::stdin().read_to_end(&mut input)?;
        let mut d = Decoder::new();
        let records = d.feed(&input)?;
        d.finish()?;
        println!("{}", serde_json::to_string(&records)?);
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
