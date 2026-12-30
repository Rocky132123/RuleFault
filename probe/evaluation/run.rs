//! Blind prediction pass. Expected answers are read only by the separate scorer.
use crate::{
    ollama::{self, Ollama},
    simulation::intake::{
        gateway::{Context, Failure, Gateway, Provider},
        Outcome,
    },
};
use serde_json::{json, Value};
use std::{
    io::Write,
    time::{Duration, Instant},
};
const LIMIT: Duration = Duration::from_secs(60);

struct Replay(Result<String, Failure>);
impl Provider for Replay {
    async fn extract(&self, _: &str, _: &Context) -> Result<String, Failure> {
        self.0.clone()
    }
}

async fn seed(initial: &str) -> Gateway {
    let mut g = Gateway::default();
    let clean = initial.trim_start_matches('!');
    if clean != "-,-,-" {
        let mut row = vec![json!("report")];
        for (i, s) in clean.split(',').enumerate() {
            row.push(ollama::slot(i, s).unwrap());
        }
        g.turn("Prior readings", &Replay(Ok(json!(row).to_string())), LIMIT)
            .await
            .unwrap();
    }
    if initial.starts_with('!') {
        g.interrupt();
    }
    g
}

pub async fn evaluate(replay: bool) {
    let mut saved = include_str!("qwen3-cpu.jsonl").lines();
    if replay {
        assert_eq!(
            saved.clone().count(),
            include_str!("inputs.txt").lines().count()
        );
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(if replay {
        "target/replay.jsonl"
    } else {
        "target/local.jsonl"
    });
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut file = std::fs::File::create(path).unwrap();
    for line in include_str!("inputs.txt").lines() {
        let mut cols = line.split('|');
        let (id, initial, text) = (
            cols.next().unwrap(),
            cols.next().unwrap(),
            cols.next().unwrap(),
        );
        let mut g = seed(initial).await;
        let context = g.context();
        let (raw, ms) = if replay {
            let record: Value = serde_json::from_str(saved.next().unwrap()).unwrap();
            assert_eq!(record["id"], id);
            (record["prediction"].clone(), record["ms"].as_u64().unwrap())
        } else {
            let start = Instant::now();
            // Include controls in the isolated benchmark only. Never pass labels.
            let result = tokio::time::timeout(LIMIT, Ollama.predict(text, &context))
                .await
                .unwrap_or(Err(Failure::Timeout));
            let ms = start.elapsed().as_millis() as u64;
            let raw = match result {
                Ok(s) => serde_json::from_str::<Value>(&s).unwrap(),
                Err(Failure::Timeout | Failure::Unavailable) => {
                    panic!("local provider unavailable or timeout on {id}")
                }
                Err(e) => json!(format!("{e:?}")),
            };
            (raw, ms)
        };
        let result = match raw.as_str() {
            Some("Unsupported") => Err(Failure::Unsupported),
            Some(_) => Err(Failure::Invalid),
            None => ollama::checked(text, &context, &raw.to_string()),
        };
        let outcome = match g.turn(text, &Replay(result), LIMIT).await {
            Ok(Outcome::Say(s)) => s,
            Ok(Outcome::Reported(_)) => panic!("unexpected confirmation on row {id}"),
            Err(e) => format!("{e:?}"),
        };
        let record = json!({"id":id,"ms":ms,"prediction":raw,"after":g.context().fields.map(ollama::show),"reply":outcome,"expected_field":g.context().expected});
        println!("{record}");
        writeln!(file, "{record}").unwrap();
    }
}
