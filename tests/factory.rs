use rulefault::*;
use std::num::NonZeroU32;
fn n(x: u32) -> NonZeroU32 {
    NonZeroU32::new(x).unwrap()
}
fn job() -> Job {
    Job {
        units: n(100),
        rate: n(20),
    }
}
fn blocked() -> Case {
    Case::open(job(), n(3))
}

#[test]
fn shortage() {
    assert_eq!(
        job().check(n(3)),
        Check {
            shortfall: 40,
            minimum_hours: 5
        }
    );
}
#[test]
fn round_up() {
    assert_eq!(
        Job {
            units: n(101),
            ..job()
        }
        .check(n(5))
        .minimum_hours,
        6
    );
}
#[test]
fn exact_fit() {
    assert_eq!(Case::open(job(), n(5)).state(), State::Feasible);
}
#[test]
fn wide_product() {
    assert_eq!(job().check(n(u32::MAX)).shortfall, 0);
}
#[test]
fn still_impossible() {
    let mut c = blocked();
    assert_eq!(c.propose(n(4)), Err(Failure::Infeasible(job().check(n(4)))));
    assert_eq!(c.state(), State::Blocked);
}
#[test]
fn no_self_approval() {
    let mut c = blocked();
    assert_eq!(c.propose(n(5)), Ok(Role::Supervisor));
    assert_eq!(c.decide(Role::Worker, true), Err(Failure::Forbidden));
    assert_eq!(c.state(), State::Pending(n(5)));
}
#[test]
fn decline_then_retry() {
    let mut c = blocked();
    c.propose(n(5)).unwrap();
    c.decide(Role::Supervisor, false).unwrap();
    assert_eq!(c.state(), State::Blocked);
    c.propose(n(6)).unwrap();
    c.decide(Role::Supervisor, true).unwrap();
    assert_eq!(c.state(), State::Approved(n(6)));
    assert_eq!(c.decide(Role::Supervisor, true), Err(Failure::WrongState));
}
#[test]
fn no_shortcut() {
    assert_eq!(
        blocked().decide(Role::Supervisor, true),
        Err(Failure::WrongState)
    );
}
