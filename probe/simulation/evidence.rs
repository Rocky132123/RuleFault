//! Validate normalized local predictions before the gateway sees them.
use super::{json, Context, Failure, Reading, Value};

use crate::simulation::spoken::number;

struct Mention {
    number: u32,
    field: Option<usize>,
    uncertain: bool,
}

fn dimension(tail: &[&str]) -> Option<usize> {
    match tail {
        ["per" | "each" | "every" | "an", "hour", ..]
        | ["hourly", ..]
        | [_, "per" | "each" | "every" | "an", "hour", ..]
        | [_, "hourly", ..] => Some(1),
        ["hour" | "hours" | "hrs" | "hr", ..] | ["working" | "available", "hours", ..] => Some(2),
        ["units" | "parts" | "pieces" | "items", ..] => Some(0),
        _ => None,
    }
}

fn mentions(words: &[&str]) -> Vec<Mention> {
    let mut result = Vec::new();
    let mut i = 0;
    let mut uncertain = false;
    while i < words.len() {
        if let Some((n, len)) = number(&words[i..]) {
            let prefix = &words[..i];
            if !matches!(
                prefix,
                [
                    ..,
                    "id" | "ticket" | "line" | "shift" | "revision" | "machine" | "number" | "code"
                ]
            ) {
                result.push(Mention {
                    number: n,
                    field: dimension(&words[i + len..]),
                    uncertain,
                });
            }
            uncertain = false;
            i += len;
        } else {
            uncertain |= matches!(
                words[i],
                "about"
                    | "roughly"
                    | "approximately"
                    | "maybe"
                    | "around"
                    | "might"
                    | "estimated"
                    | "perhaps"
                    | "probably"
                    | "nearly"
                    | "almost"
            );
            i += 1;
        }
    }
    result
}

fn unsupported(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        matches!(
            *w,
            "minutes"
                | "minute"
                | "min"
                | "mins"
                | "seconds"
                | "kilogram"
                | "pound"
                | "day"
                | "week"
                | "month"
                | "meters"
                | "liters"
                | "kg"
                | "kilo"
                | "kilos"
                | "kilograms"
                | "pounds"
                | "half"
                | "quarter"
                | "minus"
                | "negative"
                | "zero"
                | "days"
                | "weeks"
                | "point"
                | "thousand"
                | "million"
        )
    }) || words.windows(2).any(|w| {
        matches!(
            w,
            [
                "per" | "each" | "every",
                "day" | "shift" | "week" | "second"
            ]
        )
    }) || words
        .windows(2)
        .any(|w| w[1] == "second" && number(w).is_some())
        || text.contains(['/', '−', '%'])
        || text
            .as_bytes()
            .windows(2)
            .any(|w| w[0] == b'-' && w[1].is_ascii_digit())
        || text
            .as_bytes()
            .windows(3)
            .any(|w| w[0].is_ascii_digit() && matches!(w[1], b'.' | b',') && w[2].is_ascii_digit())
}

pub fn checked(text: &str, c: &Context, reply: &str) -> Result<String, Failure> {
    if text.len() > 2048 || reply.len() > 2048 {
        return Err(Failure::Invalid);
    }
    let lower = text.to_ascii_lowercase();
    let words: Vec<_> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if unsupported(&lower, &words) {
        return Err(Failure::Unsupported);
    }
    let mut raw: Value = serde_json::from_str(reply).map_err(|_| Failure::Invalid)?;
    if raw.as_array().map(Vec::len) != Some(4) {
        return Err(Failure::Invalid);
    }
    if raw[0] != "report" && raw[0] != "correct" {
        return Ok(reply.to_owned());
    }
    let mut available = mentions(&words);
    if number(&words).is_some_and(|(_, used)| used == words.len()) && c.expected.is_none() {
        return Err(Failure::Invalid);
    }
    if lower.ends_with('?')
        && available.len() == 1
        && !raw
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .any(|s| s[1] == "estimate")
    {
        return Err(Failure::Invalid);
    }
    let contrast = words.iter().any(|w| {
        matches!(
            *w,
            "or" | "either" | "versus" | "vs" | "between" | "another"
        )
    }) || lower.contains("could be")
        || (words.contains(&"but")
            && available.len() > 1
            && available.iter().any(|m| m.field.is_none()));
    let correction = raw[0] == "correct";
    let mut kept = 0;
    let mut dropped = false;
    let mut anchored = true;
    let mut estimates = Vec::new();
    for (i, old) in c.fields.iter().enumerate() {
        let slot = &raw[i + 1];
        if slot.is_null() {
            continue;
        }
        let numbers = slot[2].as_array().ok_or(Failure::Invalid)?;
        if matches!(old, Reading::Exact(n) if slot[1] == "exact" && numbers.len() == 1 && numbers[0] == n.get())
        {
            raw[i + 1] = Value::Null;
            continue;
        }
        if matches!(old, Reading::Exact(_))
            && correction
            && !c.rejected
            && !words.iter().any(|w| {
                matches!(
                    *w,
                    "correct"
                        | "correction"
                        | "actually"
                        | "instead"
                        | "no"
                        | "wrong"
                        | "now"
                        | "change"
                        | "revise"
                        | "scratch"
                )
            })
        {
            return Err(Failure::Invalid);
        }
        let mut supported = true;
        for n in numbers {
            let Some(pos) = available
                .iter()
                .position(|m| *n == m.number && m.field.is_none_or(|f| f == i))
            else {
                supported = false;
                break;
            };
            let m = available.remove(pos);
            anchored &= m.field.is_some();
            if m.uncertain && slot[1] == "exact" {
                estimates.push(i);
            }
        }
        if !supported {
            // Only salvage independent, explicitly labelled new fields.
            if raw[0] != "report" || *old != Reading::Missing {
                return Err(Failure::Invalid);
            }
            raw[i + 1] = Value::Null;
            dropped = true;
        } else {
            kept += 1;
        }
    }
    // Recovery requires two independently labelled peers. A lone
    // duplicated number remains ambiguous and must be repeated.
    if dropped && (!anchored || kept < 2) {
        return Err(Failure::Invalid);
    }
    if kept == 0 && raw[0] == "report" {
        if let Some(i) = c.expected.filter(|&i| c.fields[i] == Reading::Missing) {
            return Ok(ask(i));
        }
        return Err(Failure::Invalid);
    }
    // A lone estimate is already unresolved, even with wording like "give or take".
    let unresolved =
        kept == 1 && (1..4).any(|i| raw[i][1] == "conflict" || raw[i][1] == "estimate");
    if contrast && !unresolved {
        if let Some(i) = c
            .expected
            .filter(|&i| c.fields[i] == Reading::Missing && kept == 1 && raw[i + 1][1] == "exact")
        {
            return Ok(ask(i));
        }
        return Err(Failure::Invalid);
    }
    // Unexplained numbers can be competing alternatives even without "or".
    if !available.is_empty() && kept > 0 {
        return Err(Failure::Invalid);
    }
    if !estimates.is_empty() && kept == 1 {
        return Err(Failure::Invalid);
    }
    for i in estimates {
        raw[i + 1][1] = json!("estimate");
    }
    // Some models label a direct answer as an edit. Only normalize it
    // when the question and explicit units agree and no prior value changes.
    if correction
        && kept == 1
        && anchored
        && c.expected
            .is_some_and(|i| c.fields[i] == Reading::Missing && !raw[i + 1].is_null())
    {
        raw[0] = json!("report");
    }
    Ok(raw.to_string())
}

fn ask(i: usize) -> String {
    let mut reply = json!(["clarify", null, null, null]);
    reply[i + 1] = json!([(["units", "units/hour", "hours"][i]), "ask", []]);
    reply.to_string()
}
