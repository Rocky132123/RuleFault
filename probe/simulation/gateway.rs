//! Offline only. A provider returns data, never a caller event or an owner action.
use super::{Draft, Intake, Outcome, Quantity};
use serde_json::json;
use std::{num::NonZeroU32 as Count, sync::Arc, time::Duration};
use tokio::time::timeout;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Timeout,
    Unavailable,
    Invalid,
    Unsupported,
    Blocked,
    Stale,
    Closed,
}

pub trait Provider {
    async fn extract(&self, transcript: &str, context: &[Reading; 3]) -> Result<String, Failure>;
}

#[path = "mock.rs"]
mod mock;
pub use mock::Mock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Missing,
    Exact(Count),
    Estimate(Count),
    Conflict(Count, Count),
    Ask,
}

impl Reading {
    fn exact(self) -> Quantity {
        match self {
            Self::Exact(n) => Some(n),
            _ => None,
        }
    }
}

const LABELS: [&str; 3] = ["units", "units/hour", "hours"];
type Slot = Option<(String, String, Vec<Count>)>;

fn validate(slot: Slot, label: &str) -> Result<Reading, Failure> {
    let Some((unit, status, values)) = slot else {
        return Ok(Reading::Missing);
    };
    if unit != label {
        return Err(Failure::Invalid);
    }
    match (status.as_str(), values.as_slice()) {
        ("exact", [n]) => Ok(Reading::Exact(*n)),
        ("estimate", [n]) => Ok(Reading::Estimate(*n)),
        ("conflict", [a, b]) if a != b => Ok(Reading::Conflict(*a, *b)),
        ("ask", []) => Ok(Reading::Ask),
        _ => Err(Failure::Invalid),
    }
}

#[derive(PartialEq)]
enum Intent {
    Report,
    Correct,
    Clarify,
    Unsupported,
}

struct Candidate {
    intent: Intent,
    fields: [Reading; 3],
}

impl Candidate {
    fn decode(raw: &str) -> Result<Self, Failure> {
        if raw.len() > 2048 {
            return Err(Failure::Invalid);
        }
        let (verb, units, rate, hours): (String, Slot, Slot, Slot) =
            serde_json::from_str(raw).map_err(|_| Failure::Invalid)?;
        let fields = [
            validate(units, LABELS[0])?,
            validate(rate, LABELS[1])?,
            validate(hours, LABELS[2])?,
        ];
        let count = fields.iter().filter(|f| **f != Reading::Missing).count();
        let ask = fields.contains(&Reading::Ask);
        let intent = match verb.as_str() {
            "report" if count > 0 && !ask => Intent::Report,
            "correct" if count == 1 && !ask => Intent::Correct,
            "clarify" if count == 1 && ask => Intent::Clarify,
            "unsupported" if count == 0 => Intent::Unsupported,
            _ => return Err(Failure::Invalid),
        };
        Ok(Self { intent, fields })
    }
}

// Identity is assigned locally. Neither model output nor another session can
// manufacture the Arc shared by a pending request and its response.
#[derive(Clone)]
pub struct Request {
    ticket: Arc<()>,
    text: String,
    context: [Reading; 3],
}

#[derive(Clone)]
pub struct Response {
    ticket: Arc<()>,
    result: Result<String, Failure>,
}

impl Request {
    pub async fn run(&self, provider: &impl Provider, limit: Duration) -> Response {
        let result = timeout(limit, provider.extract(&self.text, &self.context))
            .await
            .unwrap_or(Err(Failure::Timeout));
        Response {
            ticket: self.ticket.clone(),
            result,
        }
    }
}

pub struct Gateway {
    intake: Intake,
    pending: Option<Arc<()>>,
    fields: [Reading; 3],
}

impl Default for Gateway {
    fn default() -> Self {
        let mut intake = Intake::default();
        intake.receive(&json!({"type":"setup"}));
        Self {
            intake,
            pending: None,
            fields: [Reading::Missing; 3],
        }
    }
}

impl Gateway {
    /// Sequential convenience API. Socket adapters can split begin/run/finish
    /// to keep handling interruptions while the provider future is pending.
    pub async fn turn(
        &mut self,
        text: &str,
        provider: &impl Provider,
        limit: Duration,
    ) -> Result<Outcome, Failure> {
        if self.intake.complete {
            return Err(Failure::Closed);
        }
        if text.len() > 2048 {
            self.interrupt();
            return Err(Failure::Blocked);
        }
        let normalized = text
            .trim()
            .trim_end_matches(['.', '!'])
            .to_ascii_lowercase();
        if matches!(normalized.as_str(), "repeat" | "cancel" | "no")
            || normalized.split_whitespace().next() == Some("confirm")
        {
            self.pending = None;
            if normalized == "repeat" {
                self.interrupt();
                return self.respond();
            }
            if matches!(normalized.as_str(), "cancel" | "no") {
                self.reset();
                return Ok(Outcome::Say("Report cleared.".into()));
            }
            // Only caller text reaches the existing confirmation parser.
            return self
                .intake
                .receive(&json!({"type":"prompt","last":true,"voicePrompt":text}))
                .ok_or(Failure::Closed);
        }
        let request = self.begin(text)?;
        self.finish(request.run(provider, limit).await)
    }

    // A new final utterance supersedes both in-flight work and any read-back.
    pub fn begin(&mut self, text: &str) -> Result<Request, Failure> {
        self.interrupt();
        if self.intake.complete {
            return Err(Failure::Closed);
        }
        let text = text.trim();
        if text.is_empty()
            || text.len() > 2048
            || text.split(|c: char| !c.is_alphanumeric()).any(|w| {
                matches!(
                    w.to_ascii_lowercase().as_str(),
                    "approve"
                        | "reject"
                        | "owner"
                        | "supervisor"
                        | "ignore"
                        | "override"
                        | "bypass"
                        | "confirm"
                        | "cancel"
                        | "repeat"
                )
            })
        {
            return Err(Failure::Blocked);
        }
        let ticket = Arc::new(());
        self.pending = Some(ticket.clone());
        Ok(Request {
            ticket,
            text: text.to_owned(),
            context: self.fields,
        })
    }

    pub fn interrupt(&mut self) {
        self.pending = None;
        self.intake.readback = None;
    }

    pub fn reset(&mut self) {
        self.interrupt();
        self.fields = [Reading::Missing; 3];
        self.intake.draft = None;
        self.intake.complete = false;
    }

    pub fn finish(&mut self, response: Response) -> Result<Outcome, Failure> {
        if !self
            .pending
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(t, &response.ticket))
        {
            return Err(Failure::Stale);
        }
        self.pending = None;
        let candidate = Candidate::decode(&response.result?)?;
        if candidate.intent == Intent::Unsupported {
            return Err(Failure::Unsupported);
        }
        let mut next = self.fields;
        for (slot, reading) in next.iter_mut().zip(candidate.fields) {
            if reading == Reading::Missing {
                continue;
            }
            if candidate.intent == Intent::Correct && *slot == Reading::Missing {
                return Err(Failure::Invalid);
            }
            if let Reading::Exact(old) = *slot {
                if candidate.intent != Intent::Correct && reading != Reading::Exact(old) {
                    return Err(Failure::Invalid);
                }
            }
            *slot = reading;
        }
        self.fields = next;
        let [units, rate, hours] = self.values();
        self.intake.draft = Some(Draft { units, rate, hours });
        self.respond()
    }

    fn respond(&mut self) -> Result<Outcome, Failure> {
        for (i, reading) in self.fields.iter().copied().enumerate() {
            let name = ["units", "units per hour", "hours"][i];
            match reading {
                Reading::Estimate(n) => {
                    return Ok(Outcome::Say(format!(
                        "Is {n} {name} confirmed or only an estimate? Please give the exact value."
                    )))
                }
                Reading::Conflict(a, b) => {
                    return Ok(Outcome::Say(format!(
                        "Which is correct, {a} or {b} {name}?"
                    )))
                }
                Reading::Ask => {
                    return Ok(Outcome::Say(format!(
                        "How many {name} are needed for this report?"
                    )))
                }
                _ => (),
            }
        }
        self.intake.read_back().ok_or(Failure::Closed)
    }

    pub fn values(&self) -> [Quantity; 3] {
        self.fields.map(Reading::exact)
    }
}
