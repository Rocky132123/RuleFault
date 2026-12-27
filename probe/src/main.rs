//! One-turn synthetic speech probe. No domain API, transcription storage or approvals.
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode, Uri},
    response::Response,
    routing::get,
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha1::Sha1;
use std::{
    env,
    time::{Duration, Instant},
};
use tokio::{net::TcpListener, time::timeout};

type Signature = Hmac<Sha1>;
const REPLY: &str =
    r#"{"type":"text","token":"Test received. No production change was made.","last":true}"#;

fn verifier(token: &[u8], url: &str) -> Signature {
    let mut mac = Signature::new_from_slice(token).expect("HMAC accepts any key length");
    mac.update(url.as_bytes());
    mac
}

async fn upgrade(
    State(mac): State<Signature>,
    uri: Uri,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    let signature = headers
        .get("x-twilio-signature")
        .and_then(|s| STANDARD.decode(s).ok())
        .ok_or(StatusCode::FORBIDDEN)?;
    if uri.query().is_some() || mac.verify_slice(&signature).is_err() {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(ws
        .max_message_size(65536)
        .max_frame_size(65536)
        .on_upgrade(|socket| async move {
            if timeout(Duration::from_secs(90), session(socket))
                .await
                .is_err()
            {
                eprintln!("probe_timeout");
            }
        }))
}

#[derive(Default)]
struct Turn {
    ready: bool,
    started: bool,
    stopped: Option<Instant>,
    sent: Option<Instant>,
    sampled: bool,
}

#[derive(Debug, PartialEq)]
enum Action {
    Ignore,
    Reply,
    Sample(Duration, Duration),
    Invalid,
}

impl Turn {
    fn receive(&mut self, event: &Value, now: Instant) -> Action {
        let kind = event["type"].as_str();
        if kind == Some("setup") && !self.ready {
            self.ready = true;
            return Action::Ignore;
        }
        if !self.ready || kind == Some("error") || kind == Some("setup") {
            return Action::Invalid;
        }
        if self.sampled {
            return Action::Ignore;
        }
        match (kind, event["name"].as_str(), event["value"].as_str()) {
            (Some("info"), Some("clientSpeaking"), Some("on")) => {
                if self.sent.is_some() {
                    return Action::Invalid;
                }
                self.started = true;
                self.stopped = None;
            }
            (Some("info"), Some("clientSpeaking"), Some("off")) if self.started => {
                self.stopped.get_or_insert(now);
                self.started = false;
            }
            (Some("prompt"), _, _)
                if event["last"] == true
                    && self.sent.is_none()
                    && event["voicePrompt"]
                        .as_str()
                        .is_some_and(|p| !p.trim().is_empty()) =>
            {
                self.sent = Some(now);
                return Action::Reply;
            }
            (Some("info"), Some("agentSpeaking"), Some("on")) => {
                if let Some(prompt) = self.sent {
                    self.sampled = true;
                    if let Some(stop) = self.stopped {
                        return Action::Sample(now - stop, now - prompt);
                    }
                    return Action::Invalid;
                }
            }
            _ => {}
        }
        Action::Ignore
    }
}

async fn session(mut socket: WebSocket) {
    let mut turn = Turn::default();
    while let Some(Ok(frame)) = socket.recv().await {
        let Message::Text(text) = frame else { continue };
        let now = Instant::now();
        let Ok(event) = serde_json::from_str(&text) else {
            break;
        };
        match turn.receive(&event, now) {
            Action::Ignore => (),
            Action::Reply => {
                if socket.send(Message::Text(REPLY.into())).await.is_err() {
                    break;
                }
            }
            Action::Sample(gap, reply) => println!(
                "speaker_gap_ms={} final_prompt_to_agent_ms={}",
                gap.as_millis(),
                reply.as_millis()
            ),
            Action::Invalid => break,
        }
    }
    if !turn.sampled || turn.stopped.is_none() {
        eprintln!("incomplete_sample");
    }
}

fn app(mac: Signature) -> Router {
    Router::new().route("/relay", get(upgrade)).with_state(mac)
}

#[tokio::main]
async fn main() {
    let token = env::var("TWILIO_AUTH_TOKEN").expect("missing TWILIO_AUTH_TOKEN");
    assert!(!token.trim().is_empty(), "empty token");
    let host = env::var("RELAY_HOST").expect("missing RELAY_HOST");
    assert!(
        !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)),
        "expected a public DNS name"
    );
    let mac = verifier(token.as_bytes(), &format!("wss://{host}/relay"));
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();
    axum::serve(listener, app(mac)).await.unwrap();
}

#[cfg(test)]
mod tests;
