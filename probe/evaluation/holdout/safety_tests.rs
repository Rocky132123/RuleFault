//! Storage safety on temporary synthetic fixtures. The real review folder is never opened.
use super::*;
use backup::{backup, restore, verify_backup};
use fixture::Temp;
use std::{process::Command, sync::Barrier};

struct Lab {
    temp: Temp,
    cases: Cases,
}
impl Lab {
    fn new() -> Self {
        let temp = Temp::new();
        let root = temp.0.join("holdout");
        fs::create_dir(&root).unwrap();
        let (inputs, labels) = fixture::corpus();
        fs::write(root.join("inputs.jsonl"), inputs).unwrap();
        fs::write(root.join("proposals.jsonl"), labels).unwrap();
        Self {
            temp,
            cases: fixture::cases(),
        }
    }
    fn root(&self) -> PathBuf {
        self.temp.0.join("holdout")
    }
    fn store(&self) -> Store<'_> {
        Store::new(self.root().join("reviews"), &self.cases)
    }
    fn review(&self, id: &str, decision: Decision, note: &str) -> Review {
        let case = &self.cases[id];
        let answer =
            matches!(decision, Decision::Blind | Decision::Correct).then(|| case.1.steps.clone());
        Review::new(case, decision, answer, note.into()).unwrap()
    }
    fn blind(&self, id: &str) -> Review {
        self.review(id, Decision::Blind, "fixture note")
    }
    fn cli(&self, args: &[&str]) -> Result<()> {
        let args: Vec<_> = args.iter().map(|s| s.to_string()).collect();
        run(&self.root(), &args, &hash(&self.cases))
    }
    fn file(&self, name: &str) -> PathBuf {
        self.store().dir.join(name)
    }
    fn kinds(&self) -> Vec<Kind> {
        let found = self.store().problems().unwrap();
        found.iter().map(|p| p.kind).collect()
    }
}
fn message<T>(r: Result<T>) -> String {
    r.err().expect("expected an error")
}

#[test]
fn first_save_creates_record_and_history() {
    let lab = Lab::new();
    let (s, r) = (lab.store(), lab.blind("A01"));
    let before = now().unwrap();
    s.create("A01", &r).unwrap();
    let chain = s.history("A01").unwrap();
    assert_eq!(s.current("A01").unwrap().unwrap().checksum, r.checksum);
    assert_eq!(chain.len(), 1);
    let e = &chain[0];
    assert_eq!((e.version, e.sequence, e.action), (1, 1, Action::Save));
    assert_eq!((&e.id[..], &e.dataset_sha256), ("A01", &s.dataset));
    assert!((before..=now().unwrap()).contains(&e.recorded_at_unix));
    assert!(e.previous_record.is_none() && e.reason.is_none());
    assert!(lab.kinds().is_empty());
}
#[test]
fn every_first_save_command_refuses_to_replace() {
    let lab = Lab::new();
    let answer = lab.temp.0.join("answer.json");
    fs::write(
        &answer,
        serde_json::to_string(&lab.cases["A01"].1.steps).unwrap(),
    )
    .unwrap();
    let answer = answer.to_str().unwrap();
    lab.cli(&["blind", "A01", answer, "fixture"]).unwrap();
    let before = fs::read(lab.file("A01.json")).unwrap();
    for args in [
        vec!["accept", "A01", "again"],
        vec!["ambiguous", "A01", "again"],
        vec!["blind", "A01", answer, "fixture"],
        vec!["correct", "A01", answer, "again"],
    ] {
        assert!(message(lab.cli(&args)).contains("already has a Blind decision"));
    }
    assert_eq!(fs::read(lab.file("A01.json")).unwrap(), before);
    assert_eq!(lab.store().history("A01").unwrap().len(), 1);
}
#[test]
fn revision_keeps_the_previous_decision() {
    let lab = Lab::new();
    let (s, old) = (lab.store(), lab.blind("A01"));
    s.create("A01", &old).unwrap();
    lab.cli(&["revise", "A01"]).unwrap();
    assert_eq!(s.history("A01").unwrap().len(), 1, "display only");
    lab.cli(&[
        "revise",
        "A01",
        short(&old.checksum),
        "ambiguous",
        "two readings remain",
    ])
    .unwrap();
    let chain = s.history("A01").unwrap();
    assert_eq!(chain[0].record.checksum, old.checksum);
    assert_eq!(chain[1].previous_record.as_ref(), Some(&old.checksum));
    assert_eq!(chain[1].reason.as_deref(), Some("two readings remain"));
    assert_eq!(
        s.current("A01").unwrap().unwrap().decision,
        Decision::Ambiguous
    );
}
#[test]
fn revision_needs_reason_fingerprint_change_and_decision() {
    let lab = Lab::new();
    let (s, old) = (lab.store(), lab.blind("A01"));
    let new = lab.review("A01", Decision::Correct, "misread the quantity");
    assert!(message(s.revise("A01", &old.checksum, &new)).contains("no decision"));
    s.create("A01", &old).unwrap();
    for note in ["", "   ", "x", "correction", "a b"] {
        let r = lab.review("A01", Decision::Correct, note);
        assert!(message(s.revise("A01", &old.checksum, &r)).contains("explain"));
    }
    for seen in ["", &old.checksum[..11], "000000000000"] {
        assert!(message(s.revise("A01", seen, &new)).contains("fingerprint"));
    }
    assert!(message(s.revise("A01", &old.checksum, &old)).contains("identical"));
    assert!(message(s.revise("B01", &old.checksum, &new)).contains("no decision"));
    assert_eq!(s.history("A01").unwrap().len(), 1);
}
#[test]
fn a_second_revision_of_the_same_view_is_refused() {
    let lab = Lab::new();
    let (s, old) = (lab.store(), lab.blind("A01"));
    s.create("A01", &old).unwrap();
    let a = lab.review("A01", Decision::Correct, "first reviewer window");
    let b = lab.review("A01", Decision::Correct, "second reviewer window");
    s.revise("A01", &old.checksum, &a).unwrap();
    assert!(message(s.revise("A01", &old.checksum, &b)).contains("fingerprint"));
    assert_eq!(s.current("A01").unwrap().unwrap().checksum, a.checksum);
}
#[test]
fn assisted_decisions_cannot_become_blind() {
    for first in [Decision::Accept, Decision::Correct] {
        let lab = Lab::new();
        let (s, old) = (lab.store(), lab.review("A01", first, "fixture"));
        s.create("A01", &old).unwrap();
        let blind = lab.blind("A01");
        assert!(message(s.revise("A01", &old.checksum, &blind)).contains("cannot become blind"));
        // Passing through ambiguous does not launder provenance.
        let mid = lab.review("A01", Decision::Ambiguous, "two readings");
        s.revise("A01", &old.checksum, &mid).unwrap();
        assert!(message(s.revise("A01", &mid.checksum, &blind)).contains("cannot become blind"));
        assert_eq!(s.history("A01").unwrap()[0].record.decision, first);
    }
}
#[test]
fn interrupted_first_save_and_revision_are_recoverable() {
    let lab = Lab::new();
    let (s, first) = (lab.store(), lab.blind("A01"));
    s.append("A01", Action::Save, None, &first).unwrap();
    assert_eq!(lab.kinds(), [Kind::Interrupted]);
    assert!(message(s.create("A01", &first)).contains("recover A01"));
    assert_eq!(s.recover("A01", false).unwrap().len(), 1);
    assert!(!lab.file("A01.json").exists(), "preview changes nothing");
    s.recover("A01", true).unwrap();
    assert_eq!(s.current("A01").unwrap().unwrap().checksum, first.checksum);

    let next = lab.review("A01", Decision::Correct, "misread the quantity");
    s.append("A01", Action::Revise, Some("x".into()), &next)
        .unwrap();
    assert_eq!(lab.kinds(), [Kind::Interrupted]);
    s.recover("A01", true).unwrap();
    assert_eq!(s.current("A01").unwrap().unwrap().checksum, next.checksum);
    assert!(lab.kinds().is_empty());
    assert!(s.recover("A01", true).unwrap().is_empty());
}
#[test]
fn partial_temporary_files_are_kept_aside() {
    let lab = Lab::new();
    let s = lab.store();
    s.create("A01", &lab.blind("A01")).unwrap();
    fs::write(lab.file("A01.tmp"), "{\"half").unwrap();
    fs::write(lab.file("history/A01/000002.tmp"), "{").unwrap();
    assert_eq!(lab.kinds(), [Kind::Leftover, Kind::Leftover]);
    assert!(message(s.create("A01", &lab.blind("A01"))).contains("Leftover"));
    s.recover("A01", true).unwrap();
    assert!(lab.kinds().is_empty());
    let kept = lab.file("quarantine/A01-001-A01.tmp");
    assert_eq!(fs::read_to_string(kept).unwrap(), "{\"half");
    assert_eq!(s.history("A01").unwrap().len(), 1);
}
#[test]
fn corrupted_json_is_reported_never_replaced() {
    let lab = Lab::new();
    let (s, r) = (lab.store(), lab.blind("A01"));
    s.create("A01", &r).unwrap();
    for bytes in [&b"{\"source\":"[..], b"", b"\xff\xfe"] {
        fs::write(lab.file("A01.json"), bytes).unwrap();
        assert_eq!(lab.kinds(), [Kind::Corrupt]);
        for args in [
            &["status"][..],
            &["validate"],
            &["saved", "A01"],
            &["accept", "A01"],
            &["revise", "A01"],
        ] {
            assert!(lab.cli(args).is_err(), "{args:?}");
        }
        for args in [
            &["progress"][..],
            &["show", "A02"],
            &["history", "A01"],
            &["recover", "A01"],
        ] {
            lab.cli(args).unwrap();
        }
        assert_eq!(fs::read(lab.file("A01.json")).unwrap(), bytes);
        lab.cli(&["recover", "A01", "--apply"]).unwrap();
        assert_eq!(s.current("A01").unwrap().unwrap().checksum, r.checksum);
    }
    assert_eq!(fs::read_dir(lab.file("quarantine")).unwrap().count(), 3);
}
#[test]
fn checksum_mismatch_is_corruption_not_pending() {
    let lab = Lab::new();
    let s = lab.store();
    s.create("A01", &lab.blind("A01")).unwrap();
    let edited = read(&lab.file("A01.json"))
        .unwrap()
        .replace("fixture note", "edited note");
    fs::write(lab.file("A01.json"), edited).unwrap();
    assert_eq!(lab.kinds(), [Kind::Corrupt]);
    let p = s.progress().unwrap().overall;
    assert_eq!((p.corrupt, p.pending, p.completed()), (1, 99, 0));
    assert!(message(manifest(&lab.cases, &s.dir, false)).contains("checksum"));
}
#[test]
fn damaged_legacy_record_needs_a_backup() {
    let lab = Lab::new();
    let s = lab.store();
    fs::create_dir(&s.dir).unwrap();
    fs::write(lab.file("A01.json"), "{").unwrap();
    assert!(message(s.recover("A01", true)).contains("backup"));
    assert_eq!(read(&lab.file("A01.json")).unwrap(), "{");
}
#[test]
fn edited_or_missing_history_is_detected() {
    let lab = Lab::new();
    let (s, old) = (lab.store(), lab.blind("A01"));
    s.create("A01", &old).unwrap();
    let new = lab.review("A01", Decision::Correct, "misread the quantity");
    s.revise("A01", &old.checksum, &new).unwrap();
    let (one, two) = (
        lab.file("history/A01/000001.json"),
        lab.file("history/A01/000002.json"),
    );
    let saved = (read(&one).unwrap(), read(&two).unwrap());
    fs::write(&two, saved.1.replace("misread", "invented")).unwrap();
    assert_eq!(lab.kinds(), [Kind::History]);
    assert!(message(s.recover("A01", true)).contains("backup"));
    fs::write(&two, &saved.1).unwrap();
    fs::remove_file(&one).unwrap();
    assert_eq!(lab.kinds(), [Kind::History]);
    fs::write(&one, &saved.0).unwrap();
    assert!(lab.kinds().is_empty());
    // Dropping the newest entry leaves a valid chain, so the record comparison must catch it.
    fs::remove_file(&two).unwrap();
    assert_eq!(lab.kinds(), [Kind::Diverged]);
}
#[test]
fn changed_scenario_makes_a_decision_stale_and_visible() {
    let mut lab = Lab::new();
    let old = lab.blind("A01");
    lab.store().create("A01", &old).unwrap();
    lab.cases.get_mut("A01").unwrap().0.events[0].push('!');
    assert_eq!(lab.kinds(), [Kind::Stale]);
    let s = lab.store();
    let p = s.progress().unwrap().overall;
    assert_eq!((p.stale, p.pending), (1, 99));
    assert!(message(s.create("A01", &lab.blind("A01"))).contains("already has"));
    let new = lab.review("A01", Decision::Blind, "scenario wording changed");
    s.revise("A01", &old.checksum, &new).unwrap();
    assert!(lab.kinds().is_empty());
}
#[test]
fn another_dataset_fingerprint_is_flagged() {
    let mut lab = Lab::new();
    lab.store().create("A01", &lab.blind("A01")).unwrap();
    lab.cases.get_mut("B01").unwrap().0.events[0].push('!');
    assert_eq!(lab.kinds(), [Kind::Stale]);
    let lab = Lab::new();
    assert!(message(run(&lab.root(), &["validate".into()], DATASET_V1)).contains("dataset changed"));
}
#[test]
fn missing_record_and_unknown_files_are_reported() {
    let lab = Lab::new();
    let s = lab.store();
    assert!(lab.kinds().is_empty(), "no folder is a clean start");
    lab.cli(&["validate"]).unwrap();
    assert!(!s.dir.exists(), "reading creates nothing");
    s.create("A01", &lab.blind("A01")).unwrap();
    fs::remove_file(lab.file("A01.json")).unwrap();
    assert_eq!(lab.kinds(), [Kind::Interrupted]);
    s.recover("A01", true).unwrap();
    fs::write(lab.file("Z99.json"), "{}").unwrap();
    assert_eq!(lab.kinds(), [Kind::Unexpected]);
}
#[test]
fn invalid_ids_touch_nothing() {
    let lab = Lab::new();
    for id in ["", "a01", "A99", "../A01", "..\\A01", "A01.json", "frozen"] {
        for cmd in [
            "show",
            "accept",
            "ambiguous",
            "revise",
            "history",
            "recover",
        ] {
            let args = if cmd == "ambiguous" {
                vec![cmd, id, "reason"]
            } else {
                vec![cmd, id]
            };
            assert!(
                message(lab.cli(&args)).contains("unknown ID"),
                "{cmd} {id:?}"
            );
        }
    }
    assert!(lab.cli(&["nonsense", "A01"]).is_err());
    assert!(!lab.store().dir.exists());
}
#[test]
fn records_written_by_the_earlier_cli_still_work() {
    let lab = Lab::new();
    let (s, old) = (lab.store(), lab.blind("A01"));
    // Exact v1 key set and order, without any history.
    let v1 = format!(
        "{{\"source\":\"{}\",\"decision\":\"blind\",\"steps\":{},\"note\":\"fixture note\",\"checksum\":\"{}\"}}",
        old.source,
        serde_json::to_string(&old.steps).unwrap(),
        old.checksum
    );
    fs::create_dir(&s.dir).unwrap();
    fs::write(lab.file("A01.json"), v1).unwrap();
    assert!(lab.kinds().is_empty());
    assert_eq!(s.progress().unwrap().overall.blind, 1);
    assert!(message(s.create("A01", &old)).contains("already has"));
    let new = lab.review("A01", Decision::Correct, "misread the quantity");
    s.revise("A01", &old.checksum, &new).unwrap();
    let chain = s.history("A01").unwrap();
    assert_eq!(
        [chain[0].action, chain[1].action],
        [Action::Import, Action::Revise]
    );
    assert_eq!(chain[0].record.checksum, old.checksum);
}
#[test]
fn concurrent_saves_keep_exactly_one_decision() {
    let lab = Lab::new();
    let barrier = Barrier::new(8);
    let results: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|n| {
                let (lab, barrier) = (&lab, &barrier);
                scope.spawn(move || {
                    let r = lab.review("A01", Decision::Blind, &format!("window {n}"));
                    barrier.wait();
                    lab.store().create("A01", &r).map(|()| r.checksum)
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let saved: Vec<_> = results.iter().flatten().collect();
    assert_eq!(saved.len(), 1, "{results:?}");
    for e in results.iter().filter_map(|r| r.as_ref().err()) {
        assert!(
            e.contains("already has") || e.contains("another review command"),
            "{e}"
        );
    }
    let s = lab.store();
    assert_eq!(s.current("A01").unwrap().unwrap().checksum, *saved[0]);
    assert_eq!(s.history("A01").unwrap().len(), 1);
}
#[test]
fn a_held_lock_blocks_writers_until_released() {
    let lab = Lab::new();
    let s = lab.store();
    s.create("A01", &lab.blind("A01")).unwrap();
    let held = s.lock().unwrap();
    for r in [
        s.create("A02", &lab.blind("A02")),
        s.recover("A01", true).map(drop),
        backup(&s, &lab.temp.0.join("copy")).map(drop),
    ] {
        assert!(message(r).contains("another review command"));
    }
    drop(held);
    s.create("A02", &lab.blind("A02")).unwrap();
}
#[test]
fn frozen_reviews_reject_every_change() {
    let lab = Lab::new();
    let s = lab.store();
    for id in lab.cases.keys() {
        s.create(id, &lab.blind(id)).unwrap();
    }
    lab.cli(&["freeze"]).unwrap();
    lab.cli(&["validate"]).unwrap();
    lab.cli(&["verify"]).unwrap();
    let old = lab.blind("A01");
    let new = lab.review("A01", Decision::Correct, "misread the quantity");
    assert!(message(s.revise("A01", &old.checksum, &new)).contains("frozen"));
    assert!(message(s.create("A01", &new)).contains("frozen"));
    assert!(message(lab.cli(&["accept", "A01"])).contains("frozen"));
    assert!(lab.cli(&["freeze"]).is_err());
    fs::remove_file(lab.file("A01.json")).unwrap();
    assert!(message(s.recover("A01", true)).contains("frozen"));
    assert!(lab.cli(&["verify"]).is_err());
}
#[test]
fn freeze_refuses_incomplete_or_unhealthy_storage() {
    let lab = Lab::new();
    let s = lab.store();
    assert!(message(lab.cli(&["freeze"])).contains("incomplete"));
    assert!(!s.dir.exists());
    for id in lab.cases.keys() {
        s.create(id, &lab.blind(id)).unwrap();
    }
    fs::write(lab.file("A01.tmp"), "").unwrap();
    assert!(message(lab.cli(&["freeze"])).contains("Leftover"));
    assert!(!lab.file("frozen.json").exists());
}
#[test]
fn progress_counts_each_kind_by_category() {
    let lab = Lab::new();
    let s = lab.store();
    for (id, d) in [
        ("A01", Decision::Accept),
        ("A03", Decision::Correct),
        ("B01", Decision::Blind),
        ("I05", Decision::Ambiguous),
    ] {
        s.create(id, &lab.review(id, d, "fixture")).unwrap();
    }
    let p = s.progress().unwrap();
    let want = Tally {
        total: 100,
        accepted: 1,
        corrected: 1,
        blind: 1,
        ambiguous: 1,
        pending: 96,
        stale: 0,
        corrupt: 0,
    };
    assert_eq!(p.overall, want);
    assert_eq!(p.next, ["A02", "A04", "A05", "A06", "A07"]);
    assert_eq!(
        (p.categories[&'A'].completed(), p.categories[&'A'].total),
        (2, 15)
    );
    assert_eq!(p.categories[&'I'].ambiguous, 1);
    assert_eq!(p.categories.values().map(|t| t.total).sum::<usize>(), 100);
    let m: serde_json::Value =
        serde_json::from_str(&manifest(&lab.cases, &s.dir, false).unwrap()).unwrap();
    assert_eq!(
        (&m["adjudicated"], &m["ambiguous"], &m["pending"]),
        (&3.into(), &1.into(), &96.into())
    );
}
#[test]
fn backup_round_trip_preserves_every_byte() {
    let lab = Lab::new();
    let (s, old) = (lab.store(), lab.blind("A01"));
    let dest = lab.temp.0.join("copy");
    assert!(message(backup(&s, &dest)).contains("no review records"));
    s.create("A01", &old).unwrap();
    let new = lab.review("A01", Decision::Correct, "misread the quantity");
    s.revise("A01", &old.checksum, &new).unwrap();
    let m = backup(&s, &dest).unwrap();
    assert_eq!((m.decisions, m.files.len()), (1, 3));
    let original = fs::read(lab.file("A01.json")).unwrap();
    assert!(message(backup(&s, &dest)).contains("cannot create"));
    assert!(message(restore(&s, &dest)).contains("exists"));
    assert!(message(backup(&s, &lab.root().join("copy"))).contains("outside"));
    fs::rename(&s.dir, lab.root().join("reviews-old")).unwrap();
    restore(&s, &dest).unwrap();
    assert_eq!(fs::read(lab.file("A01.json")).unwrap(), original);
    assert_eq!(s.history("A01").unwrap().len(), 2);
    lab.cli(&["validate"]).unwrap();
}
#[test]
fn damaged_or_incomplete_backups_fail() {
    let lab = Lab::new();
    let s = lab.store();
    s.create("A01", &lab.blind("A01")).unwrap();
    let dest = lab.temp.0.join("copy");
    backup(&s, &dest).unwrap();
    let record = dest.join("records/A01.json");
    let good = fs::read(&record).unwrap();
    fs::write(&record, "changed").unwrap();
    assert!(message(verify_backup(&dest)).contains("changed"));
    fs::remove_file(&record).unwrap();
    assert!(message(verify_backup(&dest)).contains("missing"));
    fs::write(&record, good).unwrap();
    verify_backup(&dest).unwrap();
    fs::write(dest.join("records/extra.json"), "").unwrap();
    assert!(message(verify_backup(&dest)).contains("unlisted"));
    fs::remove_file(dest.join("records/extra.json")).unwrap();
    let index = read(&dest.join("backup.json")).unwrap();
    fs::write(
        dest.join("backup.json"),
        index.replace("\"decisions\": 1", "\"decisions\": 2"),
    )
    .unwrap();
    assert!(message(verify_backup(&dest)).contains("edited"));
    fs::remove_file(dest.join("backup.json")).unwrap();
    assert!(message(verify_backup(&dest)).contains("not a complete backup"));
}
#[test]
fn unhealthy_storage_is_not_backed_up_as_good() {
    let lab = Lab::new();
    let s = lab.store();
    s.create("A01", &lab.blind("A01")).unwrap();
    fs::write(lab.file("A01.json"), "{").unwrap();
    let dest = lab.temp.0.join("copy");
    assert!(message(backup(&s, &dest)).contains("resolve"));
    assert!(!dest.exists());
}
#[test]
fn git_ignores_private_files_and_backups() {
    let git = |dir: &Path, args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let probe = Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in [
        "reviews/A01.json",
        "reviews/.lock",
        "reviews/history/A01/000001.json",
        "reviews/quarantine/x",
        "reviews-old/A01.json",
        "reviews-restoring/A01.json",
        "answer.json",
    ] {
        let path = format!("evaluation/holdout/{name}");
        assert!(git(probe, &["check-ignore", "-q", &path]).0, "{name}");
    }
    let tracked = git(probe, &["ls-files", "evaluation/holdout/reviews*"]);
    assert!(tracked.0 && tracked.1.is_empty());

    let lab = Lab::new();
    let s = lab.store();
    s.create("A01", &lab.blind("A01")).unwrap();
    let repo = lab.temp.0.join("repo");
    fs::create_dir(&repo).unwrap();
    assert!(git(&repo, &["init", "-q"]).0);
    backup(&s, &repo.join("copy")).unwrap();
    assert!(git(&repo, &["add", "-A"]).0);
    assert_eq!(git(&repo, &["ls-files"]).1, "");
}
#[test]
fn timestamps_format_as_utc() {
    assert_eq!(utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(utc(1_798_761_599), "2026-12-31T23:59:59Z");
}
#[test]
fn lock_ends_even_while_a_duplicate_handle_exists() {
    // A child process that is starting can briefly inherit the open file on Linux.
    let lab = Lab::new();
    let s = lab.store();
    fs::create_dir(&s.dir).unwrap();
    let held = s.lock().unwrap();
    let duplicate = held.0.try_clone().unwrap();
    drop(held);
    s.lock().expect("released on drop");
    drop(duplicate);
}
