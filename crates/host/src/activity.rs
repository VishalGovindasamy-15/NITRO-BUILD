// Report only public completion text, never the provider request or credentials.
use nitro_host::model::Provider;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Sender;

pub struct Observed<'a, P> {
    pub route: &'a P,
    pub events: Option<&'a Sender<String>>,
}

impl<P: Provider + Sync> Provider for Observed<'_, P> {
    async fn stream(
        &self,
        request: Value,
        mut emit: impl FnMut(&str) -> Result<(), String> + Send,
    ) -> Result<(), String> {
        let Some(tx) = self.events else {
            return self.route.stream(request, emit).await;
        };
        let report = |event: Value| {
            tx.try_send(format!("{}\n", json!({"activity":event})))
                .map_err(|_| "Stream closed".to_string())
        };
        report(json!({"kind":"start"}))?;
        let start = Instant::now();
        let mut pending = String::new();
        let mut first = None;
        let mut processing = Duration::ZERO;
        let result = self
            .route
            .stream(request, |text| {
                if !text.is_empty() {
                    first.get_or_insert(start.elapsed().as_secs_f64() * 1000.);
                    if text.len() > 8192 {
                        return Err("Reply too large".into());
                    }
                    pending.push_str(text);
                    // Reserve room for all remaining previews and the terminal events.
                    if tx.capacity() > 52 {
                        report(json!({"kind":"text","delta":pending,"firstMs":first}))?;
                        pending.clear();
                    }
                }
                let tick = Instant::now();
                let result = emit(text);
                processing += tick.elapsed();
                result
            })
            .await;
        report(
            json!({"kind":"end","delta":pending,"firstMs":first,"streamMs":start.elapsed().as_secs_f64()*1000.,"processingMs":processing.as_secs_f64()*1000.}),
        )?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Burst;
    impl Provider for Burst {
        async fn stream(
            &self,
            _: Value,
            mut emit: impl FnMut(&str) -> Result<(), String> + Send,
        ) -> Result<(), String> {
            for _ in 0..200 {
                emit("abc")?;
            }
            Ok(())
        }
    }
    #[tokio::test]
    async fn slow_reader_cannot_exhaust_geometry_budget() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(128);
        let mut actual = String::new();
        Observed {
            route: &Burst,
            events: Some(&tx),
        }
        .stream(json!({"token":"private"}), |s| {
            actual.push_str(s);
            Ok(())
        })
        .await
        .unwrap();
        assert!(tx.capacity() >= 50);
        let mut observed = String::new();
        while let Ok(line) = rx.try_recv() {
            assert!(!line.contains("private"));
            let v: Value = serde_json::from_str(&line).unwrap();
            observed.push_str(v["activity"]["delta"].as_str().unwrap_or(""));
        }
        assert_eq!(observed, actual);
        assert_eq!(actual.len(), 600);
    }
}
