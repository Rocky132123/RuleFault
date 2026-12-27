//! Common wire helpers for the probe and the local exercise.
//! No domain decisions or identity information cross this boundary.
use serde_json::{json, Value};

pub fn final_prompt(event: &Value) -> Option<&str> {
    if event["type"] != "prompt" || event["last"] != true {
        return None;
    }
    event["voicePrompt"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub fn reply(text: &str) -> Value {
    json!({"type":"text","token":text,"last":true})
}
