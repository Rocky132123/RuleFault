//! Walkthrough and local timings on temporary synthetic data.
use super::{backup::*, fixture, metrics::percentile, schema::*, store::*};
use std::time::Instant;

fn time(samples: &mut Vec<u64>, work: impl FnOnce() -> Result<()>) -> Result<()> {
    let start = Instant::now();
    work()?;
    samples.push(start.elapsed().as_micros() as u64);
    Ok(())
}
fn refused(label: &str, r: Result<()>) -> Result<()> {
    match r {
        Err(e) => {
            println!("  refused {label}: {}", e.lines().next().unwrap_or(""));
            Ok(())
        }
        Ok(()) => Err(format!("{label} should have been refused")),
    }
}
pub fn run() -> Result<()> {
    println!("Synthetic fixtures in a temporary folder. No real reviews are read or written.");
    let temp = fixture::Temp::new();
    let cases = fixture::cases();
    let root = temp.0.join("holdout");
    let store = Store::new(root.join("reviews"), &cases);
    let blind = |id: &str, note: &str| {
        let c = store.case(id)?;
        Review::new(c, Decision::Blind, Some(c.1.steps.clone()), note.into())
    };
    let (mut saves, mut revisions) = (vec![], vec![]);
    for id in cases.keys() {
        let r = blind(id, "fixture")?;
        time(&mut saves, || store.create(id, &r))?;
    }
    println!("Saved {} fixture decisions", cases.len());
    refused(
        "second save",
        store.create("A01", &blind("A01", "other fixture")?),
    )?;
    let first = store.current("A01")?.unwrap();
    refused(
        "revision without a reason",
        store.revise("A01", &first.checksum, &blind("A01", "")?),
    )?;
    refused(
        "revision of an unseen decision",
        store.revise("A01", "000000000000", &blind("A01", "changed my mind")?),
    )?;
    for (id, case) in &cases {
        let seen = store.current(id)?.unwrap().checksum;
        let r = Review::new(
            case,
            Decision::Ambiguous,
            None,
            "two fixture readings".into(),
        )?;
        time(&mut revisions, || store.revise(id, &seen, &r))?;
    }
    println!(
        "Revised {} decisions, A01 history has {} entries",
        cases.len(),
        store.history("A01")?.len()
    );
    store.append("A01", Action::Revise, None, &blind("A01", "interrupted")?)?;
    refused(
        "save after an interrupted write",
        store.create("A01", &first),
    )?;
    for step in store.recover("A01", true)? {
        let step = step.replace(&temp.0.display().to_string(), "<temp>");
        println!("  recovered: {step}");
    }
    let (mut check, mut build, mut count) = (vec![], vec![], vec![]);
    let (mut copy, mut compare) = (vec![], vec![]);
    for n in 0..20 {
        time(&mut check, || match store.problems()?.first() {
            None => Ok(()),
            Some(p) => Err(p.to_string()),
        })?;
        time(&mut build, || manifest(&cases, &store.dir, false).map(drop))?;
        time(&mut count, || store.progress().map(drop))?;
        let dest = temp.0.join(format!("backup-{n}"));
        if n < 5 {
            time(&mut copy, || backup(&store, &dest).map(drop))?;
        }
        let dest = temp.0.join("backup-0");
        time(&mut compare, || verify_backup(&dest).map(drop))?;
    }
    println!(
        "Filesystem timings in microseconds, 100 scenarios, 2 to 3 history entries each. Not inference latency."
    );
    for (name, s) in [
        ("save one decision", &saves),
        ("revise one decision", &revisions),
        ("validate all", &check),
        ("build manifest", &build),
        ("progress", &count),
        ("backup and verify", &copy),
        ("verify backup", &compare),
    ] {
        println!(
            "  {name:<20} n={:<3} p50={:<7} p95={:<7} max={}",
            s.len(),
            percentile(s, 50).unwrap(),
            percentile(s, 95).unwrap(),
            s.iter().max().unwrap()
        );
    }
    Ok(())
}
