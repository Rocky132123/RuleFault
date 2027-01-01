//! Small deterministic provider for the demo and tests. Not a language model.
//! Its answers pass through the same gateway checks as any other provider.
use crate::simulation::{
    intake::gateway::{Context, Failure, Provider, Reading},
    spoken::{mentions, unsupported},
};
use serde_json::{json, Value};

pub struct Rules;

const LABELS: [&str; 3] = ["units", "units/hour", "hours"];
const EDITS: [&str; 12] = [
    "actually",
    "instead",
    "no",
    "wrong",
    "change",
    "correct",
    "correction",
    "wait",
    "said",
    "make",
    "meant",
    "now",
];

impl Provider for Rules {
    async fn extract(&self, text: &str, c: &Context) -> Result<String, Failure> {
        let lower = text.to_ascii_lowercase();
        let words: Vec<_> = lower
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect();
        let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
        if unsupported(&lower, &words) {
            return Ok(json!(["unsupported", null, null, null]).to_string());
        }
        let mut slots = [Value::Null, Value::Null, Value::Null];
        let found = mentions(&words);
        let choice = has(&["or", "either", "between"]);
        if found.is_empty() {
            return match c.expected {
                Some(i) if has(&["know", "sure", "what", "which"]) => {
                    slots[i] = json!([LABELS[i], "ask", []]);
                    Ok(json!(["clarify", slots[0], slots[1], slots[2]]).to_string())
                }
                _ => Err(Failure::Invalid),
            };
        }
        if choice {
            let [a, b] = found.as_slice() else {
                return Err(Failure::Invalid);
            };
            let i = match (a.field, b.field) {
                (Some(x), Some(y)) if x != y => return Err(Failure::Invalid),
                (x, y) => x.or(y).or(c.expected).ok_or(Failure::Invalid)?,
            };
            slots[i] = json!([LABELS[i], "conflict", [a.number, b.number]]);
        } else {
            for m in &found {
                // An unlabelled number is safe only as the sole answer to the current question.
                let i = m
                    .field
                    .or(c.expected.filter(|_| found.len() == 1))
                    .ok_or(Failure::Invalid)?;
                if !slots[i].is_null() {
                    return Err(Failure::Invalid);
                }
                let status = if m.uncertain { "estimate" } else { "exact" };
                slots[i] = json!([LABELS[i], status, [m.number]]);
            }
        }
        let supplied: Vec<_> = (0..3).filter(|i| !slots[*i].is_null()).collect();
        let edit = matches!(supplied[..], [i] if c.fields[i] != Reading::Missing)
            && (has(&EDITS) || c.rejected);
        let verb = if edit { "correct" } else { "report" };
        Ok(json!([verb, slots[0], slots[1], slots[2]]).to_string())
    }
}
