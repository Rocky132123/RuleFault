//! Offline only. No gateway, model or network dependencies in this example.
#[path = "../evaluation/holdout/metrics.rs"]
mod metrics;
#[path = "../evaluation/holdout/schema.rs"]
mod schema;
use schema::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

fn hash(value: &impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(value).unwrap()))
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Accept,
    Correct,
    Blind,
    Ambiguous,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    source: String,
    decision: Decision,
    steps: Vec<Step>,
    note: String,
    checksum: String,
}
impl Review {
    fn checksum(&self) -> String {
        hash(&(&self.source, &self.decision, &self.steps, &self.note))
    }
    fn new(
        case: &(Input, Proposal),
        decision: Decision,
        answer: Option<Vec<Step>>,
        note: String,
    ) -> Result<Self> {
        let steps = match (&decision, answer) {
            (Decision::Accept, None) => case.1.steps.clone(),
            (Decision::Ambiguous, None) if !note.trim().is_empty() => vec![],
            (Decision::Correct | Decision::Blind, Some(s)) => {
                case.0.validate(&s)?;
                s
            }
            _ => {
                return Err(
                    "provide an answer file for correct/blind or a reason for ambiguous".into(),
                )
            }
        };
        let mut r = Self {
            source: hash(case),
            decision,
            steps,
            note,
            checksum: String::new(),
        };
        r.checksum = r.checksum();
        Ok(r)
    }
    fn valid(&self, case: &(Input, Proposal)) -> bool {
        self.source == hash(case)
            && self.checksum == self.checksum()
            && match self.decision {
                Decision::Accept => self.steps == case.1.steps,
                Decision::Blind | Decision::Correct => case.0.validate(&self.steps).is_ok(),
                Decision::Ambiguous => self.steps.is_empty() && !self.note.trim().is_empty(),
            }
    }
}
fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn write_new(path: &Path, data: &str) -> Result<()> {
    let mut file = fs::File::create_new(path).map_err(|e| e.to_string())?;
    file.write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}
fn save(dir: &Path, id: &str, r: &Review) -> Result<()> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{id}.tmp"));
    write_new(&tmp, &serde_json::to_string_pretty(r).unwrap())?;
    fs::rename(tmp, dir.join(format!("{id}.json"))).map_err(|e| e.to_string())
}
fn load(dir: &Path, case: &(Input, Proposal)) -> Result<Option<Review>> {
    let path = dir.join(format!("{}.json", case.0.id));
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(None);
    }
    let r: Review =
        serde_json::from_str(&read(&path)?).map_err(|e| format!("{}: {e}", case.0.id))?;
    Ok(r.valid(case).then_some(r))
}
fn manifest(cases: &Cases, dir: &Path, list: bool) -> Result<String> {
    let mut pending = 0;
    let mut excluded = 0;
    let mut records = vec![];
    for (id, case) in cases {
        let r = load(dir, case)?;
        match &r {
            None => {
                pending += 1;
                if list {
                    println!("{id}")
                }
            }
            Some(r) if r.decision == Decision::Ambiguous => excluded += 1,
            _ => (),
        }
        records.push((id, hash(case), r.map(|r| r.checksum)));
    }
    let scored = cases.len() - pending - excluded;
    let eligible = pending == 0 && scored > 0;
    let content = serde_json::json!({
        "version":1, "dataset_sha256":hash(cases), "review_sha256":hash(&records),
        "pending":pending, "adjudicated":scored, "ambiguous":excluded,
        "eligible":eligible, "records":records
    });
    Ok(serde_json::to_string_pretty(&content).unwrap())
}
fn require_complete(content: &str) -> Result<()> {
    let data: serde_json::Value = serde_json::from_str(content).map_err(|e| e.to_string())?;
    if data["eligible"] != true {
        return Err("review incomplete or no scorable cases".into());
    }
    Ok(())
}
fn freeze(dir: &Path, content: &str) -> Result<()> {
    require_complete(content)?;
    write_new(&dir.join("frozen.json"), content)
}
fn verify(dir: &Path, content: &str) -> Result<()> {
    require_complete(content)?;
    if read(&dir.join("frozen.json"))?.replace("\r\n", "\n") != content {
        return Err("frozen dataset or reviews changed".into());
    }
    Ok(())
}
fn run(root: &Path, args: &[String]) -> Result<()> {
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    if cmd == "demo" {
        return metrics::demo();
    }
    let cases = parse(
        &read(&root.join("inputs.jsonl"))?,
        &read(&root.join("proposals.jsonl"))?,
    )?;
    let multi = audit(&cases)?;
    let dir = root.join("reviews");
    let frozen = dir
        .join("frozen.json")
        .try_exists()
        .map_err(|e| e.to_string())?;
    let content = manifest(&cases, &dir, cmd == "pending")?;
    if frozen {
        verify(&dir, &content)?;
    }
    if cmd == "manifest" {
        println!("{content}");
        return Ok(());
    }
    let m: serde_json::Value = serde_json::from_str(&content).unwrap();
    println!(
        "{} cases, {multi} multi-turn, {} adjudicated, {} ambiguous, {} pending, frozen={frozen}",
        cases.len(),
        m["adjudicated"],
        m["ambiguous"],
        m["pending"]
    );
    println!("Dataset SHA-256 {}", m["dataset_sha256"]);
    match cmd {
        "pending" | "status" => return Ok(()),

        "verify" => return verify(&dir, &content),
        "freeze" if args.len() == 1 => {
            freeze(&dir, &content)?;
            println!("Frozen. Use verify to recheck.");
            return Ok(());
        }
        _ => (),
    }
    let id = args
        .get(1)
        .ok_or("expected a review command and ID. See README.md for examples")?;
    let case = cases.get(id).ok_or("unknown ID")?;
    let decision = match cmd {
        "show" => {
            println!("{}", serde_json::to_string_pretty(&case.0).unwrap());
            return Ok(());
        }
        "proposed" => {
            println!("{}", serde_json::to_string_pretty(&case.1).unwrap());
            return Ok(());
        }
        "saved" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&load(&dir, case)?).unwrap()
            );
            return Ok(());
        }
        "accept" => Decision::Accept,
        "correct" => Decision::Correct,
        "blind" => Decision::Blind,
        "ambiguous" => Decision::Ambiguous,
        _ => return Err("unknown command".into()),
    };
    if frozen {
        return Err("frozen, create a new dataset version".into());
    }
    let mut rest = args[2..].iter();
    let answer = if matches!(decision, Decision::Correct | Decision::Blind) {
        let data = read(Path::new(rest.next().ok_or("missing answer file")?))?;
        Some(serde_json::from_str(&data).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let r = Review::new(
        case,
        decision,
        answer,
        rest.cloned().collect::<Vec<_>>().join(" "),
    )?;
    save(&dir, id, &r)?;
    println!("Saved {id}. Run status for updated totals.");
    Ok(())
}
fn main() -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("evaluation/holdout");
    run(&root, &std::env::args().skip(1).collect::<Vec<_>>())
}
#[cfg(test)]
#[path = "../evaluation/holdout/tests.rs"]
mod tests;
