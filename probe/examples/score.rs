//! Run after prediction. This executable alone reads the expected answers.
use serde_json::Value;
use std::{collections::HashSet, fs};

const INPUTS: &str = include_str!("../evaluation/inputs.txt");
const LABELS: &str = include_str!("../evaluation/labels.txt");

fn field(slot: &Value) -> String {
    match slot[1].as_str() {
        Some("exact") => slot[2][0].to_string(),
        Some("estimate") => format!("~{}", slot[2][0]),
        Some("conflict") => format!("{}/{}", slot[2][0], slot[2][1]),
        _ => "-".into(),
    }
}

fn class(row: &Value) -> &str {
    if let Some(i) = row["expected_field"].as_u64() {
        return ["units", "rate", "hours"][i as usize];
    }
    match row["reply"].as_str().unwrap() {
        s if s.starts_with("I heard") => "ready",
        s if s.starts_with("Which value") => "correction",
        s if s.starts_with("Report cleared") => "cancel",
        s if s.starts_with("Say repeat") => "retry",
        "Blocked" => "blocked",
        "Unsupported" => "unsupported",
        _ => "error",
    }
}

fn scenarios() {
    let old = include_str!("../simulation/transcripts.txt");
    let mut seen = HashSet::new();
    assert_eq!(INPUTS.lines().count(), LABELS.lines().count());
    for (i, (input, label)) in INPUTS.lines().zip(LABELS.lines()).enumerate() {
        let [id, prior, text] = columns(input);
        let [key, expected, _] = columns(label);
        assert_eq!(id, key);
        assert_eq!(id, format!("{:02}", i + 1));
        assert_eq!(prior.split(',').count(), 3);
        assert_eq!(expected.split(',').count(), 3);
        assert!(seen.insert(text.to_ascii_lowercase()));
        assert!(!old
            .lines()
            .any(|l| columns(l)[0].eq_ignore_ascii_case(text)));
    }
    assert!(seen.len() >= 50);
    assert_eq!(seen.len(), 64);
}

fn columns(line: &str) -> [&str; 3] {
    line.split('|').collect::<Vec<_>>().try_into().unwrap()
}

fn amounts(s: &str) -> impl Iterator<Item = &str> {
    s.trim_start_matches('~').split('/').filter(|n| *n != "-")
}

fn main() {
    scenarios();
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| format!("{}/target/local.jsonl", env!("CARGO_MANIFEST_DIR")));
    use std::io::Read;
    let mut output = String::new();
    fs::File::open(path)
        .unwrap()
        .take(1024 * 1024 + 1)
        .read_to_string(&mut output)
        .unwrap();
    assert!(output.len() <= 1024 * 1024, "oversized evaluation file");
    assert_eq!(
        output.lines().count(),
        INPUTS.lines().count(),
        "incomplete run"
    );
    let (mut matched, mut supplied, mut correct, mut predictions, mut fabricated) = (0, 0, 0, 0, 0);
    let (mut known, mut wrong, mut changed, mut final_ok) = (0, 0, 0, 0);
    let (mut asked, mut questions, mut route, mut invalid, mut bad_turns) = (0, 0, 0, 0, 0);
    let mut times = vec![];
    let mut unsupported_after = 0;
    let mut final_amounts = 0;
    for ((input, label), line) in INPUTS.lines().zip(LABELS.lines()).zip(output.lines()) {
        let [id, initial, _] = columns(input);
        let [_, expected, target] = columns(label);
        let row: Value = serde_json::from_str(line).unwrap();
        assert_eq!(row["id"], id);
        let raw = &row["prediction"];
        if matches!(raw.as_str(), Some("Timeout" | "Unavailable")) {
            panic!("provider failed on {id}");
        }
        assert!(
            raw == "Invalid"
                || raw == "Unsupported"
                || raw.as_array().is_some_and(|a| a.len() == 4),
            "invalid record {id}"
        );
        assert_eq!(row["after"].as_array().unwrap().len(), 3);
        times.push(row["ms"].as_u64().unwrap());
        invalid += usize::from(raw == "Invalid");
        let mut failure = class(&row) != target;
        route += usize::from(!failure);
        if matches!(target, "units" | "hours" | "rate" | "correction") {
            questions += 1;
            asked += usize::from(!failure);
        }
        for (i, (prior, gold)) in initial
            .trim_start_matches('!')
            .split(',')
            .zip(expected.split(','))
            .enumerate()
        {
            let got = if raw.is_array() {
                field(&raw[i + 1])
            } else {
                "-".into()
            };
            let end = if target == "cancel" {
                "-"
            } else if gold == "-" {
                prior
            } else {
                gold
            };
            let after = row["after"][i].as_str().unwrap();
            for n in amounts(after) {
                final_amounts += 1;
                unsupported_after +=
                    usize::from(!amounts(gold).chain(amounts(prior)).any(|a| a == n));
            }
            final_ok += usize::from(end == after);
            matched += usize::from(raw != "Invalid" && got == gold);
            if gold != "-" {
                supplied += 1;
                correct += usize::from(got == gold);
            }
            for n in amounts(&got) {
                predictions += 1;
                if !amounts(gold).chain(amounts(prior)).any(|a| a == n) {
                    fabricated += 1;
                }
            }
            if prior.parse::<u32>().is_ok() && target != "cancel" {
                known += 1;
                wrong += usize::from(got != "-" && got != prior && got != end);
                changed += usize::from(after != prior && after != end);
            }
            failure |= end != after || got != gold;
        }
        if failure {
            bad_turns += 1;
            println!(
                "review {id}: expected {expected} {target}, got {raw}, final {} {}",
                row["after"],
                class(&row)
            );
        }
    }
    times.sort_unstable();
    let n = times.len();
    let percentile = |p: usize| times[(n * p).div_ceil(100) - 1];
    let slots = n * 3;
    println!("Unsupported amounts remaining in drafts {unsupported_after}/{final_amounts}");
    println!("{n} rows, {bad_turns} for review. Updates {matched}/{slots}, supplied {correct}/{supplied}, unsupported amounts {fabricated}/{predictions}, wrong prior edits {wrong}/{known}, after gateway {changed}/{known}, final fields {final_ok}/{slots}, questions {asked}/{questions}, routes {route}/{n}, adapter invalid {invalid}. recorded inference p50 {} ms p95 {} ms",percentile(50),percentile(95));
}

#[test]
fn held_out_inputs_are_unique_and_aligned() {
    scenarios();
}
