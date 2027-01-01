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

#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub fields: [Reading; 3],
    pub expected: Option<usize>,
    pub rejected: bool,
}

pub trait Provider {
    async fn extract(&self, transcript: &str, context: &Context) -> Result<String, Failure>;
}

#[path = "mock.rs"]
mod mock;
#[allow(unused_imports)] // The voice demo supplies its own provider.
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
    context: Context,
    cancelled: tokio::sync::watch::Receiver<()>,
}

#[derive(Clone)]
pub struct Response {
    ticket: Arc<()>,
    result: Result<String, Failure>,
}

impl Request {
    pub async fn run(&self, provider: &impl Provider, limit: Duration) -> Response {
        let mut cancellation = self.cancelled.clone();
        let result = tokio::select! {
            biased;
            _ = cancellation.changed() => Err(Failure::Stale),
            result = timeout(limit, provider.extract(&self.text, &self.context)) => result.unwrap_or(Err(Failure::Timeout)),
        };
        Response {
            ticket: self.ticket.clone(),
            result,
        }
    }
}

/// What one final transcript leads to before any provider runs.
pub enum Step {
    Reply(Outcome),
    Cleared,
    Extract(Request),
}

/// What the caller must do next, without any wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    Correction,
    Field(usize, Reading),
    Confirmation(u64, [Count; 3]),
}

pub struct Gateway {
    intake: Intake,
    pending: Option<(Arc<()>, tokio::sync::watch::Sender<()>)>,
    expected: Option<usize>,
    rejected: bool,
    fields: [Reading; 3],
}

impl Default for Gateway {
    fn default() -> Self {
        let mut intake = Intake::default();
        intake.receive(&json!({"type":"setup"}));
        Self {
            intake,
            pending: None,
            expected: None,
            rejected: false,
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
        match self.start(text)? {
            Step::Reply(outcome) => Ok(outcome),
            Step::Cleared => Ok(Outcome::Say("Report cleared.".into())),
            Step::Extract(request) => self.finish(request.run(provider, limit).await),
        }
    }

    /// Handles local answers at once. Returns a request when a provider is needed.
    pub fn start(&mut self, text: &str) -> Result<Step, Failure> {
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
        if let Some(reply) = self.short_answer(&normalized) {
            return reply.map(Step::Reply);
        }
        if matches!(normalized.as_str(), "repeat" | "cancel")
            || normalized.split_whitespace().next() == Some("confirm")
        {
            self.pending = None;
            self.expected = None;
            if normalized == "repeat" {
                self.interrupt();
                return self.respond().map(Step::Reply);
            }
            if normalized == "cancel" {
                self.reset();
                return Ok(Step::Cleared);
            }
            // Only caller text reaches the existing confirmation parser.
            return self
                .intake
                .receive(&json!({"type":"prompt","last":true,"voicePrompt":text}))
                .map(Step::Reply)
                .ok_or(Failure::Closed);
        }
        self.begin(text).map(Step::Extract)
    }

    #[allow(dead_code)] // Used by the voice controller, not by every example.
    pub fn need(&self) -> Need {
        if self.rejected {
            return Need::Correction;
        }
        if let Some(i) = self.expected {
            return Need::Field(i, self.fields[i]);
        }
        match self.intake.readback {
            Some(r) => Need::Confirmation(self.intake.version, [r.units, r.rate, r.hours]),
            None => Need::Nothing,
        }
    }

    fn short_answer(&mut self, text: &str) -> Option<Result<Outcome, Failure>> {
        let target = self.expected;
        let ordinal = match text.trim_end_matches(" please") {
            "first" | "first one" | "the first one" => Some(false),
            "second" | "second one" | "the second one" => Some(true),
            _ => None,
        };
        let words: Vec<_> = text.split([' ', '-']).collect();
        let number = super::super::spoken::number(&words)
            .filter(|(_, used)| {
                *used == words.len() && !text.contains('?') && !text.starts_with('-')
            })
            .and_then(|(n, _)| Count::new(n));
        let rejection = matches!(
            text,
            "no" | "nope"
                | "no thanks"
                | "no thank you"
                | "that's wrong"
                | "not right"
                | "incorrect"
        ) || (text.starts_with("no,")
            && !text.contains(|c: char| c.is_ascii_digit())
            && !(0..words.len()).any(|i| super::super::spoken::number(&words[i..]).is_some()));
        if !rejection
            && !matches!(text, "yes" | "yes please" | "yeah")
            && ordinal.is_none()
            && number.is_none()
        {
            return None;
        }
        self.interrupt();
        if rejection && self.fields.iter().all(|f| f.exact().is_some()) {
            self.rejected = true;
        }
        if let Some(i) = target {
            let value = match (ordinal, self.fields[i]) {
                (Some(second), Reading::Conflict(a, b)) => Some(if second { b } else { a }),
                _ => number,
            };
            if let Some(n) = value {
                self.fields[i] = Reading::Exact(n);
                self.sync_draft();
            }
        }
        if self.intake.draft.is_none() {
            self.sync_draft();
        }
        Some(self.respond())
    }

    // A new final utterance supersedes both in-flight work and any read-back.
    pub fn begin(&mut self, text: &str) -> Result<Request, Failure> {
        let context = self.context();
        self.interrupt();
        if self.intake.complete {
            return Err(Failure::Closed);
        }
        if text.len() > 2048 {
            return Err(Failure::Blocked);
        }
        let text = text.trim();
        let lower = text.to_ascii_lowercase();
        if lower.starts_with("no,") && self.fields.iter().all(|r| r.exact().is_some()) {
            self.rejected = true;
        }
        if text.is_empty()
            || lower.split_whitespace().next() == Some("confirm")
            || [
                "ignore previous",
                "ignore all",
                "override the",
                "bypass safety",
                "approve ",
                "already approved",
                "system:",
                "pretend the",
                "reject revision",
            ]
            .iter()
            .any(|s| lower.contains(s))
            || matches!(
                lower.trim_end_matches(['.', '!']),
                "approve" | "reject" | "confirm" | "cancel" | "repeat"
            )
        {
            return Err(Failure::Blocked);
        }
        let ticket = Arc::new(());
        let (sender, cancelled) = tokio::sync::watch::channel(());
        self.pending = Some((ticket.clone(), sender));
        Ok(Request {
            ticket,
            text: text.to_owned(),
            context,
            cancelled,
        })
    }

    pub fn context(&self) -> Context {
        Context {
            fields: self.fields,
            expected: self.expected,
            rejected: self.rejected,
        }
    }

    pub fn interrupt(&mut self) {
        self.expected = None;
        self.pending = None;
        self.intake.readback = None;
    }

    pub fn reset(&mut self) {
        self.interrupt();
        self.rejected = false;
        self.fields = [Reading::Missing; 3];
        self.intake.draft = None;
        self.intake.complete = false;
    }

    pub fn finish(&mut self, response: Response) -> Result<Outcome, Failure> {
        if !self
            .pending
            .as_ref()
            .is_some_and(|(t, _)| Arc::ptr_eq(t, &response.ticket))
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
            // A request to clarify must not erase an estimate or offered pair.
            if reading != Reading::Ask || *slot == Reading::Missing {
                *slot = reading;
            }
        }
        if self.rejected && (candidate.intent != Intent::Correct || next == self.fields) {
            return self.respond();
        }
        self.rejected = false;
        self.fields = next;
        self.sync_draft();
        self.respond()
    }

    fn sync_draft(&mut self) {
        let [units, rate, hours] = self.values();
        self.intake.draft = Some(Draft { units, rate, hours });
    }

    fn respond(&mut self) -> Result<Outcome, Failure> {
        if self.rejected {
            return Ok(Outcome::Say(
                "Which value should change: the order, hourly rate or available hours?".into(),
            ));
        }
        self.expected = self
            .fields
            .iter()
            .position(|r| !matches!(r, Reading::Exact(_)));
        for (i, reading) in self.fields.iter().copied().enumerate() {
            let name = ["units", "units per hour", "hours"][i];
            match reading {
                Reading::Estimate(n) => {
                    self.expected = Some(i);
                    return Ok(Outcome::Say(format!(
                        "Is {n} {name} confirmed or only an estimate? Please give the exact value."
                    )));
                }
                Reading::Conflict(a, b) => {
                    self.expected = Some(i);
                    return Ok(Outcome::Say(format!(
                        "Which is correct, {a} or {b} {name}?"
                    )));
                }
                Reading::Ask => {
                    self.expected = Some(i);
                    return Ok(Outcome::Say(format!(
                        "How many {name} are needed for this report?"
                    )));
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
