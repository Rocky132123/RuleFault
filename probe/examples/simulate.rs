//! Offline transcript with a separate simulated owner and synthetic elapsed seconds.
#[path = "../simulation/mod.rs"]
mod simulation;
use rulefault::constraints::resolution::{Action, Request, State};
use rulefault::constraints::Assessment;
use serde_json::json;
use simulation::{
    intake::{simulate_owners, Intake, Outcome},
    Session,
};
use std::num::NonZeroU64;

fn main() {
    let mut intake = Intake::default();
    intake.receive(&json!({"type":"setup"}));
    let mut say = |text: &str| {
        println!("Synthetic caller: {text}");
        intake
            .receive(&json!({"type":"prompt","last":true,"voicePrompt":text}))
            .unwrap()
    };
    for text in [
        "report 100 units at 19 or 20 units per hour for three hours",
        "19 units per hour",
        "correct 20 units per hour",
    ] {
        let Outcome::Say(reply) = say(text) else {
            panic!("premature report")
        };
        println!("Relay: {reply}");
    }
    let Outcome::Reported(report) = say("confirm report 2") else {
        panic!()
    };
    let mut case = report.open();
    assert!(case.assess().is_err());
    simulate_owners(&mut case);
    println!("Three simulated owners separately confirmed the inputs.");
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
