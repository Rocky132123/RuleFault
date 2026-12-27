use rulefault::constraints::resolution::*;
use rulefault::constraints::*;
use std::num::NonZeroU64;

fn n(v: u64) -> NonZeroU64 {
    NonZeroU64::new(v).unwrap()
}

fn baseline() -> FactoryCase {
    let defs = [
        (Kind::RequiredUnits, 100, 1),
        (Kind::UnitsPerHour, 20, 2),
        (Kind::AvailableHours, 3, 3),
    ]
    .map(|(kind, value, id)| Definition {
        id: ConstraintId(n(id)),
        initial: Constraint::new(kind, value).unwrap(),
        owner: StakeholderId(n(id + 10)),
        reporter: StakeholderId(n(20)),
        source: Source::FactoryReport,
    });
    let mut case = FactoryCase::new(CaseId(n(7)), defs).unwrap();
    for d in defs {
        case.approve(d.owner, case.review(d.id).unwrap()).unwrap();
    }
    case
}

fn edit(c: &mut FactoryCase, value: u32) -> Review {
    c.propose(
        StakeholderId(n(20)),
        c.review(ConstraintId(n(3))).unwrap(),
        Constraint::new(Kind::AvailableHours, value).unwrap(),
        Source::FactoryReport,
    )
    .unwrap()
}

fn open() -> (FactoryCase, Round) {
    let mut case = baseline();
    let review = edit(&mut case, 5);
    let round = case.submit_resolution(review, 10, n(5)).unwrap();
    (case, round)
}

fn request(round: Round, id: u64, action: Action) -> Request {
    Request {
        round,
        id: n(id),
        action,
    }
}

#[test]
fn approval_confirms_once_and_replay_returns_original_outcome() {
    let (mut c, r) = open();
    assert_eq!(
        r.proposal.baseline,
        [
            (ConstraintId(n(1)), 1),
            (ConstraintId(n(2)), 1),
            (ConstraintId(n(3)), 1)
        ]
    );
    assert_eq!(r.proposal.hours.revision().number, 2);
    assert!(matches!(c.assess(), Ok(Assessment::Conflict { .. })));
    let req = request(r, 1, Action::Approve(r.proposal.owner));
    assert_eq!(c.decide_resolution(req, 14), Ok(State::Approved));
    assert_eq!(c.decide_resolution(req, 30), Ok(State::Approved));
    assert_eq!(
        c.decide_resolution(Request { id: n(2), ..req }, 30),
        Err(ResolutionError::Closed)
    );
    assert_eq!(c.transitions().len(), 2);
    assert_eq!(
        c.transitions()[1],
        Event {
            at: 14,
            round: r,
            state: State::Approved,
            cause: Cause::Request {
                request: req,
                outcome: State::Approved
            }
        }
    );
    assert_eq!(
        c.history(r.proposal.hours.constraint())
            .unwrap()
            .approvals()
            .len(),
        2
    );
    assert_eq!(c.assess(), Ok(Assessment::Feasible));
}

#[test]
fn rejection_is_final_for_revision_including_through_phase_two_api() {
    let (mut c, r) = open();
    let p = r.proposal;
    let reject = request(r, 1, Action::Reject(p.owner));
    assert_eq!(c.decide_resolution(reject, 12), Ok(State::Rejected));
    assert_eq!(c.decide_resolution(reject, 13), Ok(State::Rejected));
    assert_eq!(
        c.decide_resolution(request(r, 1, Action::Approve(p.owner)), 13),
        Err(ResolutionError::KeyReuse)
    );
    assert_eq!(
        c.decide_resolution(request(r, 2, Action::Approve(p.owner)), 13),
        Err(ResolutionError::Closed)
    );
    assert_eq!(c.approve(p.owner, p.hours), Err(Error::ResolutionRequired));
    assert_eq!(
        c.submit_resolution(p.hours, 13, n(5)),
        Err(ResolutionError::AlreadySubmitted)
    );
    assert!(matches!(c.assess(), Ok(Assessment::Conflict { .. })));
    let revised = edit(&mut c, 6);
    let next = c.submit_resolution(revised, 14, n(5)).unwrap();
    assert_eq!(c.decide_resolution(reject, 20), Ok(State::Rejected));
    assert_eq!(c.transitions().last().unwrap().round, next);
    assert_eq!(c.transitions().len(), 3);
}

#[test]
fn unrelated_rate_edit_invalidates_approval_even_before_confirmation() {
    let (mut c, r) = open();
    let rate = c.review(ConstraintId(n(2))).unwrap();
    c.propose(
        rate.revision().submitted_by,
        rate,
        Constraint::new(Kind::UnitsPerHour, 19).unwrap(),
        Source::ManualEntry,
    )
    .unwrap();
    assert_eq!(
        c.decide_resolution(request(r, 1, Action::Approve(r.proposal.owner)), 12),
        Err(ResolutionError::Constraint(Error::StaleReview))
    );
    let refreshed = c.review(r.proposal.hours.constraint()).unwrap();
    assert_eq!(
        c.approve(r.proposal.owner, refreshed),
        Err(Error::ResolutionRequired)
    );
    c.sync_resolution(13).unwrap();
    c.sync_resolution(14).unwrap();
    assert_eq!(c.transitions().len(), 2);
    assert_eq!(c.transitions()[1].state, State::Superseded);
}

#[test]
fn replacement_cannot_receive_old_decision() {
    let (mut c, r) = open();
    let revised = edit(&mut c, 6);
    let next = c.submit_resolution(revised, 12, n(5)).unwrap();
    assert_eq!(c.transitions()[1].cause, Cause::InputsChanged);
    assert_eq!(
        c.decide_resolution(request(r, 5, Action::Reject(r.proposal.owner)), 13),
        Err(ResolutionError::StaleRound)
    );
    assert_eq!(
        c.decide_resolution(request(next, 6, Action::Approve(next.proposal.owner)), 14),
        Ok(State::Approved)
    );
}

#[test]
fn reporter_and_other_owner_cannot_decide_or_forge_owner() {
    let (mut c, r) = open();
    for actor in [StakeholderId(n(20)), StakeholderId(n(11))] {
        for action in [Action::Approve(actor), Action::Reject(actor)] {
            assert_eq!(
                c.decide_resolution(request(r, 1, action), 11),
                Err(ResolutionError::Constraint(Error::Forbidden))
            );
        }
        let mut forged = r;
        forged.proposal.owner = actor;
        assert_eq!(
            c.decide_resolution(request(forged, 1, Action::Approve(actor)), 11),
            Err(ResolutionError::StaleRound)
        );
    }
    assert_eq!(c.transitions().len(), 1);
    assert_eq!(
        c.approve(r.proposal.owner, r.proposal.hours),
        Err(Error::ResolutionRequired)
    );
}

#[test]
fn exact_deadline_belongs_to_expiry_and_old_round_stays_closed() {
    let (mut c, r) = open();
    let approve = request(r, 2, Action::Approve(r.proposal.owner));
    let expire = request(r, 1, Action::Expire);
    assert_eq!(
        c.decide_resolution(expire, 14),
        Err(ResolutionError::TooEarly)
    );
    assert_eq!(
        c.decide_resolution(approve, 15),
        Err(ResolutionError::TooLate)
    );
    assert_eq!(c.decide_resolution(expire, 15), Ok(State::Pending));
    assert_eq!(
        c.decide_resolution(approve, 16),
        Err(ResolutionError::StaleRound)
    );
    let next = c.transitions().last().unwrap().round;
    assert_eq!(next.deadline, 20);
    assert_eq!(next.proposal, r.proposal);
    assert_eq!(
        c.decide_resolution(request(next, 3, approve.action), 16),
        Ok(State::Approved)
    );
    assert_eq!(c.decide_resolution(expire, 18), Ok(State::Pending));
    assert_eq!(c.transitions().len(), 4);
    assert_eq!(c.transitions()[3].state, State::Approved);
}

#[test]
fn bounded_escalation_never_auto_approves() {
    let (mut c, first) = open();
    for level in 0..=MAX_ESCALATIONS {
        let r = c.transitions().last().unwrap().round;
        assert_eq!(r.level, level);
        assert_eq!(r.proposal, first.proposal);
        let req = request(r, u64::from(level) + 1, Action::Expire);
        let outcome = if level == MAX_ESCALATIONS {
            State::Unresolved
        } else {
            State::Pending
        };
        assert_eq!(c.decide_resolution(req, r.deadline), Ok(outcome));
        assert_eq!(c.decide_resolution(req, r.deadline + 1), Ok(outcome));
    }
    let events = c.transitions();
    assert_eq!(
        events.iter().map(|e| e.state).collect::<Vec<_>>(),
        [
            State::Pending,
            State::Expired,
            State::Pending,
            State::Expired,
            State::Pending,
            State::Expired,
            State::Unresolved
        ]
    );
    let last = events.last().unwrap().round;
    assert_eq!(
        c.decide_resolution(request(last, 77, Action::Expire), 50),
        Err(ResolutionError::Closed)
    );
    assert!(matches!(c.assess(), Ok(Assessment::Conflict { .. })));
}

#[test]
fn bad_clock_and_deadline_overflow_leave_no_partial_effect() {
    let (mut c, r) = open();
    let req = request(r, 1, Action::Expire);
    assert_eq!(
        c.decide_resolution(req, 9),
        Err(ResolutionError::ClockReversed)
    );
    assert_eq!(
        c.decide_resolution(req, u64::MAX),
        Err(ResolutionError::DeadlineOverflow)
    );
    assert_eq!(c.transitions().len(), 1);
    assert_eq!(c.decide_resolution(req, 15), Ok(State::Pending));
}

#[test]
fn requires_a_feasible_hours_change_for_a_confirmed_conflict() {
    let mut c = baseline();
    let units = c.review(ConstraintId(n(1))).unwrap();
    assert_eq!(
        c.submit_resolution(units, 1, n(10)),
        Err(ResolutionError::NotPendingHours)
    );
    let short = edit(&mut c, 4);
    assert_eq!(
        c.submit_resolution(short, 1, n(10)),
        Err(ResolutionError::InsufficientHours)
    );
    let exact = edit(&mut c, 5);
    assert_eq!(
        c.submit_resolution(exact, u64::MAX, n(10)),
        Err(ResolutionError::DeadlineOverflow)
    );
    c.approve(StakeholderId(n(13)), exact).unwrap();
    let extra = edit(&mut c, 6);
    assert_eq!(
        c.submit_resolution(extra, 2, n(10)),
        Err(ResolutionError::NoConflict)
    );
    assert!(c.transitions().is_empty());
}

#[test]
fn clock_poll_is_idempotent_and_does_not_skip_reminders() {
    let (mut c, r) = open();
    assert_eq!(c.advance_resolution(14).unwrap().unwrap().round, r);
    for (now, level) in [(17, 1), (22, 2)] {
        let next = c.advance_resolution(now).unwrap().unwrap();
        assert_eq!(next.round.level, level);
        assert_eq!(next.round.deadline, now + 5);
        assert_eq!(next.cause, Cause::Escalated);
        assert_eq!(c.advance_resolution(now), Ok(Some(next)));
    }
    let end = c.advance_resolution(27).unwrap().unwrap();
    assert_eq!(end.state, State::Unresolved);
    assert_eq!(c.advance_resolution(100), Ok(Some(end)));
    assert_eq!(c.transitions().len(), 7);
    assert_eq!(
        c.transitions()
            .iter()
            .filter(|e| e.cause == Cause::Timer)
            .count(),
        3
    );
}

#[test]
fn late_answer_cannot_be_backdated() {
    let (mut c, r) = open();
    let req = request(r, 1, Action::Approve(r.proposal.owner));
    assert_eq!(c.decide_resolution(req, 15), Err(ResolutionError::TooLate));
    assert_eq!(
        c.decide_resolution(req, 14),
        Err(ResolutionError::ClockReversed)
    );
    assert_eq!(c.advance_resolution(15).unwrap().unwrap().round.level, 1);
}

#[test]
fn stale_inputs_win_over_timeout_and_fresh_proposals_wait_for_rate_confirmation() {
    let (mut c, _) = open();
    let rate = ConstraintId(n(2));
    c.propose(
        StakeholderId(n(20)),
        c.review(rate).unwrap(),
        Constraint::new(Kind::UnitsPerHour, 19).unwrap(),
        Source::FactoryReport,
    )
    .unwrap();
    assert_eq!(
        c.advance_resolution(15).unwrap().unwrap().state,
        State::Superseded
    );
    let revision = edit(&mut c, 5);
    assert_eq!(
        c.submit_resolution(revision, 16, n(5)),
        Err(ResolutionError::PendingInput(rate))
    );
    c.approve(StakeholderId(n(12)), c.review(rate).unwrap())
        .unwrap();
    let fresh = c.review(revision.constraint()).unwrap();
    assert_eq!(
        c.submit_resolution(fresh, 16, n(5)),
        Err(ResolutionError::InsufficientHours)
    );
    assert_eq!(c.transitions().len(), 2);
}

#[test]
fn polling_empty_or_approved_case_produces_no_extra_events() {
    let mut case = baseline();
    assert_eq!(case.advance_resolution(1), Ok(None));
    let (mut c, r) = open();
    let req = request(r, 1, Action::Approve(r.proposal.owner));
    c.decide_resolution(req, 12).unwrap();
    let end = c.advance_resolution(100).unwrap().unwrap();
    assert_eq!(end.state, State::Approved);
    assert_eq!(c.decide_resolution(req, 11), Ok(State::Approved));
    assert_eq!(c.transitions().len(), 2);
}
