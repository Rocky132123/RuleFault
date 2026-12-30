//! Offline transcript with a separate simulated owner and synthetic elapsed seconds.
#[path = "../evaluation/run.rs"]
mod evaluation;
#[path = "../simulation/ollama.rs"]
mod ollama;
#[path = "../simulation/mod.rs"]
mod simulation;
use rulefault::constraints::resolution::{Action, Request, State};
use rulefault::constraints::Assessment;
use serde_json::json;
use simulation::{
    intake::{
        gateway::{Gateway, Mock},
        simulate_owners, Intake, Outcome, Report,
    },
    Session,
};
use std::num::NonZeroU64;

#[tokio::main]
async fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--local-eval") => return evaluation::evaluate(false).await,
        Some("--replay") => return evaluation::evaluate(true).await,
        Some("--local") => {
            let mut gateway = Gateway::default();
            println!(
                "Synthetic reports only. Say cancel to clear a report. No owner decisions here."
            );
            use std::io::{BufRead, Read};
            let mut input = std::io::stdin().lock();
            loop {
                let mut text = String::new();
                let Ok(1..) = input.by_ref().take(2051).read_line(&mut text) else {
                    break;
                };
                if text.len() > 2050 {
                    println!("Input too long. Session ended.");
                    break;
                }
                let text = text.trim_end_matches(['\r', '\n']);
                match gateway.turn(text,&ollama::Ollama,std::time::Duration::from_secs(60)).await {
                    Ok(Outcome::Say(reply))=>println!("{reply}"),
                    Ok(Outcome::Reported(report))=>{
                        assert!(report.open().assess().is_err());
                        println!("Read-back received. All three owner confirmations remain pending.");
                        break;
                    }
                    Err(reason)=>println!("{reason:?}. No change applied. Say repeat to review prior inputs or cancel to clear them."),
                }
            }
            return;
        }
        _ => (),
    }
    println!("Fixed grammar");
    resolve(grammar_report());
    println!("Scripted model provider");
    resolve(model_report().await);
}

fn grammar_report() -> Report {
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
    report
}

async fn model_report() -> Report {
    let mut gateway = Gateway::default();
    let limit = std::time::Duration::from_secs(1);
    for text in [
        "We need a hundred parts today, but the machine only does twenty an hour.",
        "Around three hours.",
        "Three hours exactly.",
    ] {
        println!("Synthetic caller: {text}");
        let Outcome::Say(reply) = gateway.turn(text, &Mock, limit).await.unwrap() else {
            panic!("premature report")
        };
        println!("Relay: {reply}");
    }
    println!("Synthetic caller: confirm report 1");
    let Outcome::Reported(report) = gateway
        .turn("confirm report 1", &Mock, limit)
        .await
        .unwrap()
    else {
        panic!()
    };
    report
}

fn resolve(report: Report) {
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
