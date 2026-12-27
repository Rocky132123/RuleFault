//! Run with cargo run --example resolution. Synthetic inputs and clock only.
use rulefault::constraints::resolution::*;
use rulefault::constraints::*;
use std::num::NonZeroU64;

fn n(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn demo(action: Action) {
    let owner = StakeholderId(n(10));
    let reporter = StakeholderId(n(20));
    let defs = [
        (1, Kind::RequiredUnits, 100),
        (2, Kind::UnitsPerHour, 20),
        (3, Kind::AvailableHours, 3),
    ]
    .map(|(id, kind, value)| Definition {
        id: ConstraintId(n(id)),
        owner,
        reporter,
        initial: Constraint::new(kind, value).unwrap(),
        source: Source::FactoryReport,
    });
    let mut case = FactoryCase::new(CaseId(n(1)), defs).unwrap();
    for def in defs {
        case.approve(owner, case.review(def.id).unwrap()).unwrap();
    }
    let hours = case
        .propose(
            reporter,
            case.review(defs[2].id).unwrap(),
            Constraint::new(Kind::AvailableHours, 5).unwrap(),
            Source::ManualEntry,
        )
        .unwrap();
    let mut round = case.submit_resolution(hours, 0, n(10)).unwrap();
    loop {
        let req = Request {
            id: n(u64::from(round.level) + 1),
            round,
            action,
        };
        let now = if action == Action::Expire {
            round.deadline
        } else {
            1
        };
        let result = case.decide_resolution(req, now).unwrap();
        let count = case.transitions().len();
        assert_eq!(case.decide_resolution(req, now + 1), Ok(result));
        assert_eq!(case.transitions().len(), count);
        if result != State::Pending {
            break;
        }
        round = case.transitions().last().unwrap().round;
    }
    for event in case.transitions() {
        println!(
            "t={}s round={} {:?}",
            event.at, event.round.level, event.state
        );
    }
    let assessment = case.assess().unwrap();
    assert_eq!(
        assessment == Assessment::Feasible,
        matches!(action, Action::Approve(_))
    );
    println!("Capacity only: {assessment:?}\n");
}

fn main() {
    println!("Simulated decisions only. No permission to operate equipment.");
    let owner = StakeholderId(n(10));
    for action in [
        Action::Approve(owner),
        Action::Reject(owner),
        Action::Expire,
    ] {
        demo(action);
    }
}
