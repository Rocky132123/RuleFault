//! Offline only. No gateway, model or network dependencies in this example.
#[path = "../evaluation/holdout/backup.rs"]
mod backup;
#[path = "../evaluation/holdout/demo.rs"]
mod demo;
#[path = "../evaluation/holdout/fixture.rs"]
mod fixture;
#[path = "../evaluation/holdout/metrics.rs"]
mod metrics;
#[path = "../evaluation/holdout/schema.rs"]
mod schema;
#[path = "../evaluation/holdout/store.rs"]
mod store;
use schema::*;
use std::{
    fs,
    path::{Path, PathBuf},
};
use store::*;

/// Fingerprint of the published v1 inputs and proposals.
const DATASET_V1: &str = "3864fd3c9dc38fa08b98953319ea0a4c02e06572aafc12c962e51ace735882ca";
const HELP: &str = "Review commands
  status | pending | manifest | progress | validate
  show ID | proposed ID | saved ID | history ID
  accept ID \"note\" | ambiguous ID \"reason\"
  blind ID answer.json \"note\" | correct ID answer.json \"note\"
  revise ID                                     display the current decision
  revise ID FINGERPRINT accept|ambiguous \"reason\"
  revise ID FINGERPRINT blind|correct answer.json \"reason\"
  recover ID [--apply]                          preview or finish a repair
  backup FOLDER | verify-backup FOLDER | restore FOLDER
  freeze | verify | demo | safety-demo";

fn exactly(args: &[String], n: usize) -> Result<()> {
    if args.len() != n {
        return Err(format!("unexpected or missing arguments\n{HELP}"));
    }
    Ok(())
}
fn healthy(store: &Store) -> Result<()> {
    let problems = store.problems()?;
    if problems.is_empty() {
        return Ok(());
    }
    let list: Vec<_> = problems.iter().map(|p| format!("  {p}")).collect();
    Err(format!(
        "{} problem(s), nothing changed\n{}\nFor a stale decision run revise ID. Otherwise run recover ID.",
        list.len(),
        list.join("\n")
    ))
}
/// Parses `[answer-file] note...` for the given decision word.
fn decide(case: &(Input, Proposal), word: &str, rest: &[String]) -> Result<Review> {
    let decision = match word {
        "accept" => Decision::Accept,
        "correct" => Decision::Correct,
        "blind" => Decision::Blind,
        "ambiguous" => Decision::Ambiguous,
        _ => return Err(format!("unknown command or decision {word:?}\n{HELP}")),
    };
    let (answer, note) = if matches!(decision, Decision::Correct | Decision::Blind) {
        let (path, note) = rest.split_first().ok_or("missing answer file")?;
        let data = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        (Some(serde_json::from_str(&data).map_err(text)?), note)
    } else {
        (None, rest)
    };
    Review::new(case, decision, answer, note.join(" "))
}
fn print_progress(store: &Store) -> Result<()> {
    let p = store.progress()?;
    println!("Category  Done/Total  Accept Correct Blind Ambiguous Pending Stale Corrupt");
    let rows = p.categories.iter().map(|(c, t)| (c.to_string(), t));
    for (name, t) in rows.chain([("All".into(), &p.overall)]) {
        println!(
            "{name:<9} {:>4}/{:<6} {:>6} {:>7} {:>5} {:>9} {:>7} {:>5} {:>7}",
            t.completed(),
            t.total,
            t.accepted,
            t.corrected,
            t.blind,
            t.ambiguous,
            t.pending,
            t.stale,
            t.corrupt
        );
    }
    let t = &p.overall;
    println!(
        "Complete {:.1}%, next pending {}",
        100.0 * t.completed() as f64 / t.total as f64,
        if p.next.is_empty() {
            "none".into()
        } else {
            p.next.join(" ")
        }
    );
    Ok(())
}
fn run(root: &Path, args: &[String], pinned: &str) -> Result<()> {
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    match cmd {
        "demo" => return metrics::demo(),
        "safety-demo" => return demo::run(),
        "help" | "--help" => {
            println!("{HELP}");
            return Ok(());
        }
        _ => (),
    }
    let cases = parse(
        &read(&root.join("inputs.jsonl"))?,
        &read(&root.join("proposals.jsonl"))?,
    )?;
    let multi = audit(&cases)?;
    let store = Store::new(root.join("reviews"), &cases);
    let dir = &store.dir;
    let frozen = store.frozen()?;
    // Inspection and repair must keep working when one record is damaged.
    match cmd {
        "progress" => {
            exactly(args, 1)?;
            return print_progress(&store);
        }
        "validate" => {
            exactly(args, 1)?;
            if store.dataset != pinned {
                return Err(format!("dataset changed, found {}", store.dataset));
            }
            let _lock = if exists(dir)? {
                Some(store.lock()?)
            } else {
                None
            };
            healthy(&store)?;
            if frozen {
                verify(dir, &manifest(&cases, dir, false)?)?;
            }
            println!(
                "Valid. {} saved decisions, dataset matches v1, frozen={frozen}",
                store.progress()?.overall.completed()
            );
            return Ok(());
        }
        "history" => {
            exactly(args, 2)?;
            let chain = store.history(&args[1])?;
            if chain.is_empty() {
                println!("{} has no recorded history", args[1]);
            }
            for e in chain {
                println!(
                    "{} {} {:?} {:?} record {} replaces {} reason {}",
                    e.sequence,
                    utc(e.recorded_at_unix),
                    e.action,
                    e.record.decision,
                    short(&e.record.checksum),
                    e.previous_record.as_deref().map_or("nothing", short),
                    e.reason.as_deref().unwrap_or("-")
                );
            }
            for p in store.diagnose(&args[1])? {
                println!("Attention: {p}");
            }
            return Ok(());
        }
        "recover" => {
            let apply = args.get(2).is_some_and(|a| a == "--apply");
            exactly(args, 2 + usize::from(apply))?;
            let plan = store.recover(&args[1], apply)?;
            if plan.is_empty() {
                println!("{} needs no recovery", args[1]);
            }
            for step in &plan {
                println!("{} {step}", if apply { "Done:" } else { "Would" });
            }
            if !apply && !plan.is_empty() {
                println!("Nothing changed. Add --apply to proceed.");
            }
            return Ok(());
        }
        "verify-backup" => {
            exactly(args, 2)?;
            let m = backup::verify_backup(Path::new(&args[1]))?;
            println!(
                "Backup verified. {} decisions, {} files, created {}, dataset {}",
                m.decisions,
                m.files.len(),
                utc(m.created_at_unix),
                if m.dataset_sha256 == store.dataset {
                    "matches"
                } else {
                    "DIFFERS from the current one"
                }
            );
            return Ok(());
        }
        _ => (),
    }
    if frozen {
        verify(dir, &manifest(&cases, dir, false)?)?;
    }
    match cmd {
        "manifest" => {
            println!("{}", manifest(&cases, dir, false)?);
            return Ok(());
        }
        "pending" | "status" | "verify" => {
            let content = manifest(&cases, dir, cmd == "pending")?;
            let m: serde_json::Value = serde_json::from_str(&content).unwrap();
            println!(
                "{} cases, {multi} multi-turn, {} adjudicated, {} ambiguous, {} pending, frozen={frozen}",
                cases.len(),
                m["adjudicated"],
                m["ambiguous"],
                m["pending"]
            );
            println!("Dataset SHA-256 {}", m["dataset_sha256"]);
            let problems = store.problems()?.len();
            if problems > 0 {
                println!("Attention: {problems} storage problem(s). Run validate.");
            }
            return if cmd == "verify" {
                verify(dir, &content)
            } else {
                Ok(())
            };
        }
        "freeze" => {
            exactly(args, 1)?;
            let content = manifest(&cases, dir, false)?;
            require_complete(&content)?;
            let _lock = store.lock()?;
            healthy(&store)?;
            freeze(dir, &manifest(&cases, dir, false)?)?;
            println!("Frozen. Use verify to recheck.");
            return Ok(());
        }
        "backup" => {
            exactly(args, 2)?;
            let m = backup::backup(&store, Path::new(&args[1]))?;
            println!(
                "Backed up and verified {} decisions, {} files",
                m.decisions,
                m.files.len()
            );
            return Ok(());
        }
        "restore" => {
            exactly(args, 2)?;
            let m = backup::restore(&store, Path::new(&args[1]))?;
            println!("Restored {} decisions. Run validate.", m.decisions);
            return Ok(());
        }
        _ => (),
    }
    let id = args
        .get(1)
        .ok_or_else(|| format!("expected a review command and ID\n{HELP}"))?;
    let case = store.case(id)?;
    match cmd {
        "show" => println!("{}", serde_json::to_string_pretty(&case.0).unwrap()),
        "proposed" => println!("{}", serde_json::to_string_pretty(&case.1).unwrap()),
        "saved" => println!(
            "{}",
            serde_json::to_string_pretty(&load(dir, case)?).unwrap()
        ),
        "revise" => {
            let old = store
                .current(id)?
                .ok_or_else(|| format!("{id} has no decision to revise"))?;
            println!(
                "Current decision for {id}\n{}",
                serde_json::to_string_pretty(&old).unwrap()
            );
            if args.len() == 2 {
                println!(
                    "To replace it: revise {id} {} accept|correct|blind|ambiguous [answer.json] \"reason\"",
                    short(&old.checksum)
                );
                return Ok(());
            }
            let word = args.get(3).ok_or("missing decision type")?;
            let new = decide(case, word, &args[4..])?;
            store.revise(id, &args[2], &new)?;
            println!("Revised {id}. The previous decision is in history {id}.");
        }
        _ => {
            store.create(id, &decide(case, cmd, &args[2..])?)?;
            println!("Saved {id}. Run progress for updated totals.");
        }
    }
    Ok(())
}
fn main() -> std::process::ExitCode {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("evaluation/holdout");
    match run(
        &root,
        &std::env::args().skip(1).collect::<Vec<_>>(),
        DATASET_V1,
    ) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
#[path = "../evaluation/holdout/safety_tests.rs"]
mod safety_tests;
#[cfg(test)]
#[path = "../evaluation/holdout/tests.rs"]
mod tests;
