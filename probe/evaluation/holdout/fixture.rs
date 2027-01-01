//! Synthetic storage fixtures for tests and the safety demo. Never touches the holdout or reviews.
use super::schema::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

/// Unique temporary folder, removed when dropped.
pub struct Temp(pub PathBuf);
impl Temp {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rulefault-review-{}-{n}", std::process::id()));
        fs::create_dir(&path).expect("new temporary folder");
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
/// 100 placeholder dialogues with the same ID layout as the real set. Returns inputs and labels.
pub fn corpus() -> (String, String) {
    let (mut inputs, mut labels) = (vec![], vec![]);
    for (cat, count) in ('A'..='I').zip([15, 10, 10, 15, 15, 10, 10, 10, 5]) {
        for n in 1..=count {
            let id = format!("{cat}{n:02}");
            let mut events = vec![format!("Storage fixture {id} makes seven.")];
            let mut steps = vec![serde_json::json!([["7", "=", "="], "rate"])];
            if n <= 5 {
                events.push("Three per hour.".into());
                steps.push(serde_json::json!([["=", "3", "="], "hours"]));
            }
            inputs.push(
                serde_json::json!({"version":1,"id":id,"category":cat,"difficulty":"easy",
                    "initial":["-","-","-"],"question":"none","events":events})
                .to_string(),
            );
            labels.push(
                serde_json::json!({"version":1,"id":id,"status":"provisional",
                    "authority":"none","steps":steps})
                .to_string(),
            );
        }
    }
    (inputs.join("\n"), labels.join("\n"))
}
pub fn cases() -> Cases {
    let (inputs, labels) = corpus();
    parse(&inputs, &labels).expect("valid fixture")
}
