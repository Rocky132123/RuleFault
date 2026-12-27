use rulefault::constraints::*;
use rulefault::Check;
use std::num::NonZeroU64;

fn id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn hours(n: u32) -> Constraint {
    Constraint::new(Kind::AvailableHours, n).unwrap()
}

fn definitions() -> [Definition; 3] {
    // Intentionally out of order, with different owners.
    [
        (3, hours(3)),
        (1, Constraint::new(Kind::RequiredUnits, 100).unwrap()),
        (2, Constraint::new(Kind::UnitsPerHour, 20).unwrap()),
    ]
    .map(|(n, initial)| Definition {
        id: ConstraintId(id(n)),
        owner: StakeholderId(id(n + 10)),
        reporter: StakeholderId(id(20)),
        source: Source::FactoryReport,
        initial,
    })
}

fn open() -> FactoryCase {
    FactoryCase::new(CaseId(id(99)), definitions()).unwrap()
}

fn confirm_all(case: &mut FactoryCase) {
    for d in definitions() {
        case.approve(d.owner, case.review(d.id).unwrap()).unwrap();
    }
}

fn edit(case: &mut FactoryCase, n: u32) -> Review {
    let d = definitions()[0];
    case.propose(
        d.reporter,
        case.review(d.id).unwrap(),
        hours(n),
        Source::ManualEntry,
    )
    .unwrap()
}

#[test]
fn duplicate_ids_or_dimensions_are_ambiguous() {
    let [a, b, c] = definitions();
    assert_eq!(
        FactoryCase::new(CaseId(id(1)), [a, b, Definition { id: a.id, ..c }]).unwrap_err(),
        Error::DuplicateId(a.id)
    );
    assert_eq!(
        FactoryCase::new(
            CaseId(id(1)),
            [
                a,
                b,
                Definition {
                    initial: hours(1),
                    ..c
                }
            ]
        )
        .unwrap_err(),
        Error::DuplicateKind(Kind::AvailableHours)
    );
}

#[test]
fn unknown_constraint_and_cross_case_decision_fail() {
    let mut case = open();
    let unknown = ConstraintId(id(999));
    assert_eq!(case.review(unknown), Err(Error::UnknownConstraint(unknown)));
    let d = definitions()[0];
    let other = FactoryCase::new(CaseId(id(100)), definitions()).unwrap();
    assert_eq!(
        case.approve(d.owner, other.review(d.id).unwrap()),
        Err(Error::WrongCase)
    );
    assert_eq!(case.history(d.id).unwrap().status(1), Some(Status::Pending));
}

#[test]
fn every_input_needs_explicit_confirmation() {
    let mut case = open();
    for d in definitions() {
        assert_eq!(case.assess(), Err(Error::Unconfirmed(d.id)));
        case.approve(d.owner, case.review(d.id).unwrap()).unwrap();
    }
    assert_eq!(
        case.assess(),
        Ok(Assessment::Conflict {
            case: CaseId(id(99)),
            inputs: [
                (ConstraintId(id(1)), 1),
                (ConstraintId(id(2)), 1),
                (ConstraintId(id(3)), 1)
            ],
            check: Check {
                shortfall: 40,
                minimum_hours: 5
            },
        })
    );
}

#[test]
fn proposed_hours_do_not_change_confirmed_outcome() {
    let mut case = open();
    confirm_all(&mut case);
    let before = case.assess();
    let d = definitions()[0];
    let pending = edit(&mut case, 5);
    assert_eq!(case.assess(), before);
    assert_eq!(
        case.history(d.id).unwrap().status(1),
        Some(Status::Confirmed)
    );
    case.approve(d.owner, pending).unwrap();
    assert_eq!(case.assess(), Ok(Assessment::Feasible));
    assert_eq!(
        case.history(d.id).unwrap().status(1),
        Some(Status::Superseded)
    );
}

#[test]
fn reporter_cannot_approve_and_other_owner_cannot_edit() {
    let mut case = open();
    let [d, other, _] = definitions();
    let base = case.review(d.id).unwrap();
    assert_eq!(
        case.propose(other.owner, base, hours(5), Source::ManualEntry),
        Err(Error::Forbidden)
    );
    for actor in [d.reporter, other.owner] {
        assert_eq!(case.approve(actor, base), Err(Error::Forbidden));
    }
    assert_eq!(case.review(d.id).unwrap(), base);
    let h = case.history(d.id).unwrap();
    assert_eq!((h.owner(), h.reporter()), (d.owner, d.reporter));
    assert_eq!(h.revisions().len(), 1);
    assert!(h.approvals().is_empty());
}

#[test]
fn owner_may_submit_but_must_approve_separately() {
    let mut case = open();
    let d = definitions()[0];
    let base = case.review(d.id).unwrap();
    let proposed = case
        .propose(d.owner, base, hours(6), Source::WorkOrder)
        .unwrap();
    assert_eq!(proposed.revision().submitted_by, d.owner);
    assert_eq!(case.assess(), Err(Error::Unconfirmed(d.id)));
    case.approve(d.owner, proposed).unwrap();
    assert_eq!(
        case.history(d.id).unwrap().confirmed(),
        Some(proposed.revision())
    );
}

#[test]
fn changing_units_of_measure_is_rejected_without_consuming_a_version() {
    let mut case = open();
    let [d, other, _] = definitions();
    let base = case.review(d.id).unwrap();
    assert_eq!(
        case.propose(d.owner, base, other.initial, Source::ManualEntry),
        Err(Error::WrongKind)
    );
    assert_eq!(edit(&mut case, 5).revision().number, 2);
}

#[test]
fn superseded_proposal_cannot_be_approved_or_used_as_edit_base() {
    let mut case = open();
    let d = definitions()[0];
    let old = edit(&mut case, 4);
    let latest = edit(&mut case, 5);
    assert_eq!(case.approve(d.owner, old), Err(Error::StaleReview));
    assert_eq!(
        case.propose(d.reporter, old, hours(7), Source::ManualEntry),
        Err(Error::StaleReview)
    );
    case.approve(d.owner, latest).unwrap();
    assert_eq!(case.history(d.id).unwrap().revisions().len(), 3);
}

#[test]
fn another_input_changing_invalidates_review() {
    let mut case = open();
    let [d, other, _] = definitions();
    let old = case.review(other.id).unwrap();
    let hours_review = edit(&mut case, 5);
    assert_eq!(case.approve(other.owner, old), Err(Error::StaleReview));
    case.approve(other.owner, case.review(other.id).unwrap())
        .unwrap();
    assert_eq!(case.approve(d.owner, hours_review), Err(Error::StaleReview));
}

#[test]
fn repeated_approval_is_never_appended() {
    let mut case = open();
    let d = definitions()[0];
    let review = case.review(d.id).unwrap();
    case.approve(d.owner, review).unwrap();
    assert_eq!(case.approve(d.owner, review), Err(Error::StaleReview));
    assert_eq!(
        case.approve(d.owner, case.review(d.id).unwrap()),
        Err(Error::AlreadyConfirmed)
    );
    assert_eq!(case.history(d.id).unwrap().approvals().len(), 1);
}

#[test]
fn history_preserves_ids_authors_sources_and_decisions() {
    let mut case = open();
    let d = definitions()[0];
    let first = case.review(d.id).unwrap();
    case.approve(d.owner, first).unwrap();
    let second = edit(&mut case, 4);
    let third = edit(&mut case, 5);
    assert_eq!(third.case(), case.id());
    assert_eq!(third.constraint(), d.id);
    case.approve(d.owner, third).unwrap();
    let h = case.history(d.id).unwrap();
    assert_eq!(
        h.revisions(),
        &[first.revision(), second.revision(), third.revision()]
    );
    assert_eq!(
        h.revisions().iter().map(|r| r.number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(first.revision().source, Source::FactoryReport);
    assert_eq!(third.revision().source, Source::ManualEntry);
    assert_eq!(third.revision().submitted_by, d.reporter);
    assert_eq!(
        h.approvals(),
        &[
            Approval {
                review: first,
                decided_by: d.owner
            },
            Approval {
                review: third,
                decided_by: d.owner
            }
        ]
    );
    assert_eq!(h.status(0), None);
    assert_eq!(h.status(2), Some(Status::Superseded));
    assert_eq!(h.status(3), Some(Status::Confirmed));
    assert_eq!(h.status(4), None);
}

#[test]
fn confirmed_rate_correction_can_reveal_a_new_conflict() {
    let mut case = open();
    confirm_all(&mut case);
    let [time, _, rate] = definitions();
    let extended = edit(&mut case, 5);
    case.approve(time.owner, extended).unwrap();
    assert_eq!(case.assess(), Ok(Assessment::Feasible));
    let correction = case
        .propose(
            rate.reporter,
            case.review(rate.id).unwrap(),
            Constraint::new(Kind::UnitsPerHour, 19).unwrap(),
            Source::FactoryReport,
        )
        .unwrap();
    assert_eq!(case.assess(), Ok(Assessment::Feasible));
    case.approve(rate.owner, correction).unwrap();
    assert_eq!(
        case.assess(),
        Ok(Assessment::Conflict {
            case: case.id(),
            inputs: [(ConstraintId(id(1)), 1), (rate.id, 2), (time.id, 2)],
            check: Check {
                shortfall: 5,
                minimum_hours: 6
            },
        })
    );
}

#[test]
fn check_many_small_models_against_direct_capacity() {
    for units in 1..=12 {
        for rate in 1..=5 {
            for time in 1..=6 {
                let mut defs = definitions();
                defs[0].initial = hours(time);
                defs[1].initial = Constraint::new(Kind::RequiredUnits, units).unwrap();
                defs[2].initial = Constraint::new(Kind::UnitsPerHour, rate).unwrap();
                let mut case = FactoryCase::new(CaseId(id(1)), defs).unwrap();
                confirm_all(&mut case);
                match case.assess().unwrap() {
                    Assessment::Feasible => assert!(units <= rate * time),
                    Assessment::Conflict { check, .. } => {
                        assert!(units > rate * time);
                        assert_eq!(check.shortfall, u64::from(units - rate * time));
                        let minimum = (1..=units).find(|h| rate * h >= units).unwrap();
                        assert_eq!(check.minimum_hours, minimum);
                    }
                }
            }
        }
    }
}
