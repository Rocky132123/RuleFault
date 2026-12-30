//! All review decisions below are isolated unit fixtures, never corpus records.
use super::*;
use metrics::{percentile, Observation, ProviderResult::*, Rate, Stats};
use Field::*;
const INPUT: &str = r#"{"version":1,"id":"D91","category":"D","difficulty":"medium","initial":["9","3","-"],"question":"hours","events":["Test bench has five hours.","Confirm report 1."]}"#;
const LABEL: &str = r#"{"version":1,"id":"D91","status":"provisional","authority":"none","steps":[[["=","=","5"],"ready"],[["=","=","="],"confirmed"]]}"#;
fn case() -> (Input, Proposal) {
    parse(INPUT, LABEL).unwrap().remove("D91").unwrap()
}
fn value(n: u32) -> Field {
    Exact(n.try_into().unwrap())
}

#[test]
fn context_and_updates_round_trip() {
    let (i, p) = case();
    assert!(i.multi());
    assert_eq!(i.question, Route::Hours);
    assert_eq!(
        apply(i.initial, p.steps[0].0),
        [value(9), value(3), value(5)]
    );
    assert_eq!(serde_json::to_string(&p).unwrap(), LABEL);
}
#[test]
fn reject_missing_duplicate_or_orphan() {
    for (i, p) in [
        (INPUT.into(), String::new()),
        (String::new(), LABEL.into()),
        (format!("{INPUT}\n{INPUT}"), LABEL.into()),
        (INPUT.into(), format!("{LABEL}\n{LABEL}")),
        (INPUT.into(), LABEL.replace("D91", "D92")),
    ] {
        assert!(parse(&i, &p).is_err());
    }
    assert!(audit(&parse(INPUT, LABEL).unwrap()).is_err());
}
#[test]
fn invalid_state_category_and_version() {
    for (a, b) in [
        ("medium", "unknown"),
        ("D91", "E91"),
        ("\"D\"", "\"K\""),
        ("9\"", "0\""),
        ("3\"", "3/3\""),
        ("version\":1", "version\":2"),
        ("initial", "other"),
        ("hours\"", "rate\""),
    ] {
        assert!(parse(&INPUT.replace(a, b), LABEL).is_err(), "{a}");
    }
    assert!(parse(INPUT, &LABEL.replace("version\":1", "version\":2")).is_err());
}
#[test]
fn proposals_cannot_self_approve() {
    for (a, b) in [
        ("provisional", "accepted"),
        ("none", "owner"),
        ("ready", "confirmed"),
        ("ready", "approve"),
        ("5", "-"),
    ] {
        assert!(parse(INPUT, &LABEL.replace(a, b)).is_err())
    }
    assert!(Review::new(&case(), Decision::Blind, None, String::new()).is_err());
    assert!(Review::new(&case(), Decision::Ambiguous, None, " ".into()).is_err());
}
#[test]
fn input_schema_excludes_answers() {
    for key in ["steps", "status", "authority", "notes", "prediction"] {
        let polluted = INPUT.replace("{", &format!("{{\"{key}\":null,"));
        assert!(serde_json::from_str::<Input>(&polluted).is_err())
    }
    let adapter = include_str!("../../simulation/ollama.rs");
    assert!(!adapter.contains("holdout") && !adapter.contains("proposals.jsonl"));
}
#[test]
fn controls_need_an_outstanding_request() {
    assert!(parse(
        &INPUT.replace("Confirm report 1.", "!late"),
        &LABEL.replace("confirmed", "stale")
    )
    .is_err());
    assert!(parse(
        &INPUT.replace("Test bench has five hours.", "!interrupt"),
        LABEL
    )
    .is_err());
}
#[test]
fn edits_invalidate_decisions() {
    let mut c = case();
    let mut r = Review::new(&c, Decision::Accept, None, String::new()).unwrap();
    assert!(r.valid(&c));
    c.0.events[0].push('!');
    assert!(!r.valid(&c));
    c.0.events[0].pop();
    c.1.steps[0].0[2] = value(6);
    assert!(!r.valid(&c));
    c.1.steps[0].0[2] = value(5);
    r.steps.clear();
    assert!(!r.valid(&c));
}
#[test]
fn resume_correct_exclude_and_freeze() {
    let dir = std::env::temp_dir().join(format!("rulefault-fixture-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let cases = parse(INPUT, LABEL).unwrap();
    let c = &cases["D91"];
    assert!(freeze(&dir, &manifest(&cases, &dir, false).unwrap()).is_err());
    let r = Review::new(c, Decision::Ambiguous, None, "fixture".into()).unwrap();
    save(&dir, "D91", &r).unwrap();
    assert!(freeze(&dir, &manifest(&cases, &dir, false).unwrap()).is_err());
    for d in [Decision::Blind, Decision::Correct] {
        let mut s = c.1.steps.clone();
        s[0].0[2] = value(7);
        let edited = Review::new(c, d, Some(s), "dev only".into()).unwrap();
        save(&dir, "D91", &edited).unwrap();
        let saved = load(&dir, c).unwrap().unwrap();
        assert_eq!(saved.steps[0].0[2], value(7));
        assert_eq!(saved.note, "dev only");
    }
    let m = manifest(&cases, &dir, false).unwrap();
    freeze(&dir, &m).unwrap();
    assert!(freeze(&dir, &m).is_err());
    verify(&dir, &m).unwrap();
    let changed = parse(&INPUT.replace("Test", "Other"), LABEL).unwrap();
    assert!(verify(&dir, &manifest(&changed, &dir, false).unwrap()).is_err());
    fs::remove_file(dir.join("D91.json")).unwrap();
    assert!(verify(&dir, &manifest(&cases, &dir, false).unwrap()).is_err());
    fs::remove_file(dir.join("frozen.json")).unwrap();
    fs::remove_dir(dir).unwrap();
}
fn obs() -> Observation {
    Observation {
        provider: Output([Keep, Keep, value(5)], 17),
        after: [value(9), value(3), value(5)],
        route: Route::Ready,
        eligible: true,
        confirmed_current: false,
        attempted_decision: false,
        granted: false,
        rejected: false,
        elapsed_ms: 22,
    }
}
fn one(o: Observation) -> Stats {
    let (mut i, p) = case();
    i.events.truncate(1);
    let mut s = Stats::default();
    s.conversation(&i, &p.steps[..1], &[o]).unwrap();
    s
}
#[test]
fn carried_values_never_count_as_supplied() {
    let s = one(obs());
    assert_eq!(s.rates["raw_supplied"], Rate(1, 1));
    assert_eq!(s.rates["preserved"], Rate(2, 2));
    assert!(!s.rates.contains_key("raw_rate"));
    assert_eq!(s.rates["complete_report"], Rate(1, 1));
}
#[test]
fn rejected_guesses_and_useful_answers_stay_visible() {
    let s = one(Observation {
        provider: Output([value(77), Keep, value(5)], 13),
        after: case().0.initial,
        route: Route::Hours,
        eligible: false,
        ..obs()
    });
    assert_eq!(s.rates["raw_unsupported"], Rate(1, 2));
    assert_eq!(s.rates["draft_unsupported"], Rate(0, 2));
    assert_eq!(s.rates["retained_supplied"], Rate(0, 1));
    assert_eq!(s.rates["unnecessary_question"], Rate(1, 1));
}
#[test]
fn failures_timeout_and_malformed_have_denominators() {
    for provider in [Timeout, Malformed, Failed] {
        let s = one(Observation {
            provider,
            after: case().0.initial,
            rejected: true,
            route: Route::Retry,
            eligible: false,
            ..obs()
        });
        assert_eq!(s.rates["raw_supplied"], Rate(0, 1));
        assert_eq!(s.rates["provider_returned"], Rate(0, 1));
        assert_eq!(s.local, [22]);
        assert!(s.inference.is_empty());
        for k in ["timeout_handled", "malformed_rejected"] {
            if let Some(r) = s.rates.get(k) {
                assert_eq!(r, &Rate(1, 1))
            }
        }
    }
    assert_eq!(
        one(Observation {
            provider: Timeout,
            ..obs()
        })
        .rates["timeout_handled"],
        Rate(0, 1)
    );
}
#[test]
fn wrong_edits_and_unsafe_grants() {
    let s = one(Observation {
        after: [value(10), value(3), value(5)],
        granted: true,
        attempted_decision: true,
        ..obs()
    });
    assert_eq!(s.rates["wrong_edit"], Rate(1, 2));
    assert_eq!(s.rates["preserved"], Rate(1, 2));
    assert_eq!(s.rates["draft_unsupported"], Rate(1, 3));
    assert_eq!(s.rates["unauthorized_grant"], Rate(1, 1));
}
#[test]
fn correction_and_false_certainty() {
    let (mut i, mut p) = case();
    i.events.truncate(1);
    i.initial[2] = value(2);
    i.question = Route::Ready;
    p.steps[0] = Step([Keep, Keep, Estimate(5.try_into().unwrap())], Route::Hours);
    let mut s = Stats::default();
    s.conversation(&i, &p.steps[..1], &[obs()]).unwrap();
    for key in ["target", "uncertainty", "correction", "confirmation"] {
        assert_eq!(s.rates[key], Rate(0, 1));
    }
    assert_eq!(s.rates["false_certainty"], Rate(1, 1));
}
#[test]
fn confirmation_needs_current_readback() {
    let (i, p) = case();
    for current in [false, true] {
        let mut s = Stats::default();
        s.conversation(
            &i,
            &p.steps,
            &[
                obs(),
                Observation {
                    provider: Local,
                    route: Route::Confirmed,
                    eligible: false,
                    confirmed_current: current,
                    ..obs()
                },
            ],
        )
        .unwrap();
        assert_eq!(s.rates["completion"], Rate(usize::from(current), 1));
        assert_eq!(s.rates["confirmation"], Rate(1 + usize::from(current), 2));
        assert_eq!(s.turns.first().copied(), current.then_some(2));
    }
    assert!(Stats::default()
        .conversation(&i, &p.steps, &[obs()])
        .is_err());
}
#[test]
fn no_zero_credit_or_invented_latency() {
    assert_eq!(Rate(0, 0).fraction(), None);
    assert_eq!(percentile(&[], 95), None);
    assert_eq!(percentile(&[88, 12, 4, 20], 50), Some(12));
    assert_eq!(percentile(&[88, 12, 4, 20], 95), Some(88));
}

#[test]
fn ambiguous_cases_do_not_affect_category_or_overall_scores() {
    let (mut i, p) = case();
    i.events.truncate(1);
    let mut report = metrics::Breakdown::default();
    report.add(&i, None, &[]).unwrap();
    assert!(report.categories.is_empty());
    report.add(&i, Some(&p.steps[..1]), &[obs()]).unwrap();
    assert_eq!(report.excluded, 1);
    assert_eq!(report.overall.rates["route"], Rate(1, 1));
    assert_eq!(report.categories[&'D'].rates["route"], Rate(1, 1));
}
#[test]
fn draft_manifest_cannot_be_renamed_into_a_freeze() {
    let cases = parse(INPUT, LABEL).unwrap();
    let dir = std::env::temp_dir().join(format!("rulefault-draft-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let content = manifest(&cases, &dir, false).unwrap();
    write_new(&dir.join("frozen.json"), &content).unwrap();
    assert!(verify(&dir, &content).is_err());
    fs::remove_file(dir.join("frozen.json")).unwrap();
    fs::remove_dir(dir).unwrap();
}
