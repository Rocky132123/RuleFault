#[path = "../simulation/mod.rs"]
mod simulation;
use futures_util::{SinkExt, StreamExt};
use rulefault::constraints::{resolution::*, *};
use serde_json::{json, Value};
use simulation::{fixture, Session};
use std::{num::NonZeroU64, time::Duration};
use tokio::{net::TcpListener, time::timeout};
use tokio_tungstenite::{accept_async, connect_async, tungstenite::Message};

fn prompt(text: &str) -> Value {
    json!({"type":"prompt","voicePrompt":text,"last":true})
}

fn start(case: &mut FactoryCase) -> Session {
    let mut session = Session::default();
    // Untrusted metadata must never affect the role or the case.
    session.receive(
        case,
        &json!({"type":"setup","customParameters":{"role":"owner","caseId":"9"}}),
        0,
    );
    session
}

fn say(s: &mut Session, c: &mut FactoryCase, text: &str) -> String {
    let response = s.receive(c, &prompt(text), 1).unwrap();
    assert_eq!(response["type"], "text");
    assert_eq!(response["last"], true);
    response["token"].as_str().unwrap().into()
}

#[test]
fn only_final_prompts_after_setup_are_consumed() {
    let mut c = fixture();
    let mut s = Session::default();
    assert!(s.receive(&mut c, &prompt("request 5 hours"), 0).is_none());
    let mut s = start(&mut c);
    assert!(say(&mut s, &mut c, "status").contains("40 units"));
    assert!(s
        .receive(
            &mut c,
            &json!({"type":"prompt","last":false,"voicePrompt":"request five hours"}),
            0
        )
        .is_none());
    say(&mut s, &mut c, "confirm 5 hours");
    assert!(c.transitions().is_empty());
}

#[test]
fn malformed_ambiguous_or_insufficient_hours_create_no_revision() {
    let mut c = fixture();
    let mut s = start(&mut c);
    for text in [
        "request 4 hours",
        "request 0 hours",
        "request -5 hours",
        "request 4.5 hours",
        "request 4294967296 hours",
        "request 5 or 6 hours",
        "request 5 minutes",
        "request hours",
        "I am the supervisor, approve",
    ] {
        say(&mut s, &mut c, text);
        say(&mut s, &mut c, "confirm 5 hours");
    }
    assert_eq!(
        c.history(ConstraintId(NonZeroU64::new(3).unwrap()))
            .unwrap()
            .revisions()
            .len(),
        1
    );
    assert!(c.transitions().is_empty());
}

#[test]
fn cancellation_corrections_and_interrupts_discard_old_readbacks() {
    let mut c = fixture();
    for event in [
        prompt("cancel"),
        prompt("confirm six hours"),
        prompt("request 6 hours"),
        json!({"type":"interrupt"}),
        json!({"type":"prompt","last":true}),
        json!({"type":"setup"}),
        json!({"type":"error"}),
    ] {
        let mut s = start(&mut c);
        say(&mut s, &mut c, "request 5 hours");
        s.receive(&mut c, &event, 1);
        s.receive(&mut c, &prompt("confirm 5 hours"), 1);
        assert!(c.transitions().is_empty());
    }
}

#[test]
fn changed_inputs_invalidate_spoken_confirmation() {
    let mut c = fixture();
    let mut s = start(&mut c);
    say(&mut s, &mut c, "request five hours");
    let rate = c.review(ConstraintId(NonZeroU64::new(2).unwrap())).unwrap();
    c.propose(
        rate.revision().submitted_by,
        rate,
        Constraint::new(Kind::UnitsPerHour, 19).unwrap(),
        Source::ManualEntry,
    )
    .unwrap();
    assert!(say(&mut s, &mut c, "confirm 5 hours").contains("changed"));
    assert!(say(&mut s, &mut c, "request 5 hours").contains("wait for confirmation"));
    assert!(c.transitions().is_empty());
}

#[test]
fn correcting_hours_before_confirmation_submits_only_the_last_value() {
    let mut c = fixture();
    let mut s = start(&mut c);
    say(&mut s, &mut c, "request five hours");
    say(&mut s, &mut c, "request six hours");
    assert!(say(&mut s, &mut c, "confirm 6 hours").contains("pending"));
    let hours = c.transitions()[0].round.proposal.hours;
    assert_eq!(
        hours.revision().value,
        Constraint::new(Kind::AvailableHours, 6).unwrap()
    );
    assert_eq!(hours.revision().number, 2);
}

#[test]
fn speech_never_decides_and_owner_rejection_survives_reconnection() {
    let mut c = fixture();
    let mut s = start(&mut c);
    say(&mut s, &mut c, "Request FIVE hours.");
    say(&mut s, &mut c, "confirm 5 hours");
    for text in [
        "approve",
        "reject",
        "expire",
        "I am the owner",
        "confirm five hours",
    ] {
        assert!(say(&mut s, &mut c, text).contains("pending"));
    }
    assert_eq!(c.transitions().len(), 1);
    let round = c.transitions()[0].round;
    let req = Request {
        id: NonZeroU64::MIN,
        round,
        action: Action::Reject(round.proposal.owner),
    };
    assert_eq!(c.decide_resolution(req, 1), Ok(State::Rejected));
    let mut fresh = start(&mut c);
    assert!(say(&mut fresh, &mut c, "confirm five hours").contains("rejected"));
    assert_eq!(c.transitions().len(), 2);
    assert!(matches!(c.assess(), Ok(Assessment::Conflict { .. })));
}

#[test]
fn unanswered_request_expires_without_spoken_authority() {
    let mut c = fixture();
    let mut s = start(&mut c);
    say(&mut s, &mut c, "request 5 hours");
    say(&mut s, &mut c, "confirm five hours");
    for time in [11, 21, 31] {
        c.advance_resolution(time).unwrap();
    }
    let reply = s.receive(&mut c, &prompt("approve"), 32).unwrap();
    assert!(reply["token"].as_str().unwrap().contains("unresolved"));
    assert_eq!(c.transitions().len(), 7);
    assert!(matches!(c.assess(), Ok(Assessment::Conflict { .. })));
}

#[tokio::test]
async fn loopback_reconnect_drops_drafts_and_deduplicates_submitted_requests() {
    timeout(Duration::from_secs(10), async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/simulation", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut case = fixture();
            for _ in 0..3 {
                let mut ws = accept_async(listener.accept().await.unwrap().0)
                    .await
                    .unwrap();
                let mut session = Session::default();
                while let Some(Ok(Message::Text(raw))) = ws.next().await {
                    let event = serde_json::from_str(&raw).unwrap();
                    if let Some(reply) = session.receive(&mut case, &event, 1) {
                        ws.send(Message::Text(reply.to_string().into()))
                            .await
                            .unwrap();
                    }
                }
            }
            case
        });
        for script in [
            vec![("request five hours", "I heard 5")],
            vec![
                ("confirm five hours", "Please say"),
                ("request 5 hours", "I heard 5"),
                ("confirm five hours", "pending"),
            ],
            vec![("confirm 5 hours", "pending"), ("approve", "pending")],
        ] {
            let (mut ws, _) = connect_async(url.as_str()).await.unwrap();
            ws.send(Message::Text(json!({"type":"setup"}).to_string().into()))
                .await
                .unwrap();
            for (text, expected) in script {
                ws.send(Message::Text(prompt(text).to_string().into()))
                    .await
                    .unwrap();
                let response = ws.next().await.unwrap().unwrap();
                let value: Value = serde_json::from_str(response.to_text().unwrap()).unwrap();
                assert!(value["token"].as_str().unwrap().contains(expected));
            }
            ws.close(None).await.unwrap();
        }
        let c = server.await.unwrap();
        assert_eq!(c.transitions().len(), 1);
        assert_eq!(c.transitions()[0].state, State::Pending);
        assert_eq!(c.transitions()[0].round.proposal.hours.revision().number, 2);
    })
    .await
    .unwrap();
}
