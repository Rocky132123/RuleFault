//! Offline transcript with a separate simulated owner and synthetic elapsed seconds.
#[path = "../simulation/mod.rs"]
mod simulation;
use rulefault::constraints::resolution::{Action, Request, State};
use rulefault::constraints::Assessment;
use serde_json::json;
use simulation::{fixture, Session};
use std::num::NonZeroU64;

fn main() {
    let mut case = fixture();
    let mut session = Session::default();
    session.receive(&mut case, &json!({"type":"setup"}), 0);
    for (time, text) in [
        "status",
        "request four hours",
        "request five hours",
        "confirm 5 hours",
        "approve",
    ]
    .into_iter()
    .enumerate()
    {
        let event = json!({"type":"prompt","last":true,"voicePrompt":text});
        let response = session.receive(&mut case, &event, time as u64).unwrap();
        println!("Synthetic caller: {text}\nRelay: {}", response["token"]);
    }
    assert_eq!(case.transitions().len(), 1);
    assert!(matches!(case.assess(), Ok(Assessment::Conflict { .. })));
    let round = case.transitions()[0].round;
    let decision = Request {
        id: NonZeroU64::MIN,
        round,
        action: Action::Approve(round.proposal.owner),
    };
    assert_eq!(case.decide_resolution(decision, 5), Ok(State::Approved));
    assert_eq!(case.decide_resolution(decision, 6), Ok(State::Approved));
    assert_eq!(case.transitions().len(), 2);
    assert_eq!(case.assess(), Ok(Assessment::Feasible));
    println!("Separate simulated owner confirmed the hours. Retry recorded no extra transition. Capacity only, no permission to operate.");
}
