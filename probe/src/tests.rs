use super::*;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Error, Message as Frame},
};

const START: &str = r#"{"type":"info","name":"clientSpeaking","value":"on"}"#;
const END: &str = r#"{"type":"info","name":"clientSpeaking","value":"off"}"#;
const PROMPT: &str = r#"{"type":"prompt","last":true,"voicePrompt":"test"}"#;
const AGENT: &str = r#"{"type":"info","name":"agentSpeaking","value":"on"}"#;

#[test]
fn measures_one_gap_and_ignores_duplicates() {
    let mut t = Turn::default();
    let now = Instant::now();
    let mut emit = |raw: &str, ms| {
        t.receive(
            &serde_json::from_str(raw).unwrap(),
            now + Duration::from_millis(ms),
        )
    };
    assert_eq!(emit(r#"{"type":"setup"}"#, 0), Action::Ignore);
    assert_eq!(emit(START, 1), Action::Ignore);
    assert_eq!(emit(END, 12), Action::Ignore);
    assert_eq!(emit(END, 15), Action::Ignore);
    assert_eq!(
        emit(r#"{"type":"prompt","last":false,"voicePrompt":"a"}"#, 16),
        Action::Ignore
    );
    assert_eq!(emit(PROMPT, 22), Action::Reply);
    assert_eq!(emit(PROMPT, 25), Action::Ignore);
    assert_eq!(
        emit(AGENT, 52),
        Action::Sample(Duration::from_millis(40), Duration::from_millis(30))
    );
    assert_eq!(emit(AGENT, 55), Action::Ignore);
}

#[test]
fn interrupt_invalidates_a_timing_trial_before_playback() {
    let mut turn = Turn::default();
    let now = Instant::now();
    for raw in [r#"{"type":"setup"}"#, START, END, PROMPT] {
        turn.receive(&serde_json::from_str(raw).unwrap(), now);
    }
    assert_eq!(
        turn.receive(&json!({"type":"interrupt"}), now),
        Action::Invalid
    );
    assert!(!turn.sampled);
}

#[test]
fn missing_speech_events_cannot_generate_a_measurement() {
    let mut t = Turn::default();
    let now = Instant::now();
    assert_eq!(
        t.receive(&json!({"type":"prompt","last":true}), now),
        Action::Invalid
    );
    t.receive(&json!({"type":"setup"}), now);
    t.receive(&serde_json::from_str(PROMPT).unwrap(), now);
    assert_eq!(
        t.receive(&serde_json::from_str(AGENT).unwrap(), now),
        Action::Invalid
    );
}

#[tokio::test]
async fn synthetic_loopback_handshake_and_reply() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local = format!("ws://{}/relay", listener.local_addr().unwrap());
    let mac = verifier(b"synthetic", "wss://example.org/relay");
    let signature = STANDARD.encode(mac.clone().finalize().into_bytes());
    let server = tokio::spawn(async move { axum::serve(listener, app(mac)).await.unwrap() });
    for bad in [None, Some("aW52YWxpZA==")] {
        let mut req = local.as_str().into_client_request().unwrap();
        if let Some(v) = bad {
            req.headers_mut()
                .insert("x-twilio-signature", v.parse().unwrap());
        }
        assert!(
            matches!(connect_async(req).await, Err(Error::Http(r)) if r.status()==StatusCode::FORBIDDEN)
        );
    }
    let mut req = local.as_str().into_client_request().unwrap();
    req.headers_mut()
        .insert("x-twilio-signature", signature.parse().unwrap());
    let (mut client, _) = connect_async(req).await.unwrap();
    for msg in [r#"{"type":"setup"}"#, START, END, PROMPT] {
        client.send(Frame::Text(msg.into())).await.unwrap();
    }
    let response = timeout(Duration::from_secs(2), client.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(response.to_text().unwrap()).unwrap(),
        json!({"type":"text","token":REPLY,"last":true})
    );
    client.send(Frame::Text(AGENT.into())).await.unwrap();
    client.close(None).await.unwrap();
    assert!(timeout(Duration::from_secs(2), client.next()).await.is_ok());
    server.abort();
}
