//! Offline voice conversation controller. Events and the current time go in, effects come out.
//! It performs no audio, network or clock access and holds no authority over a factory case.
use crate::simulation::intake::{
    gateway::{Failure, Gateway, Need, Provider, Reading, Request, Response, Step},
    Outcome, Report,
};
use std::{
    collections::BTreeMap,
    num::{NonZeroU32, NonZeroU64},
    time::Duration,
};

pub mod relay;
pub mod rules;
pub mod speech;
use speech::{Ask, Lead};

pub const MAX_TRANSCRIPT: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(pub NonZeroU64);

/// Simulated milliseconds. The caller of `handle` supplies the time.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub silence_ms: u64,
    pub provider_ms: u64,
    pub playback_ms: u64,
    pub call_ms: u64,
    /// Silent periods that get another prompt. The next one ends the call.
    pub silent_prompts: u32,
    /// Consecutive turns without a usable answer before the call ends.
    pub failed_turns: u32,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            silence_ms: 8_000,
            provider_ms: 8_000,
            playback_ms: 30_000,
            call_ms: 600_000,
            silent_prompts: 2,
            failed_turns: 3,
        }
    }
}

/// Simulated internal events. These are not Twilio messages. See `relay` for that mapping.
#[derive(Clone)]
pub enum Event {
    Started,
    SpeechStarted,
    SpeechEnded,
    /// `utterance` is numbered by the transport and increases with each new utterance.
    Partial {
        utterance: u64,
        text: String,
    },
    Final {
        utterance: u64,
        text: String,
    },
    Interrupted,
    Provider(Reply),
    PlaybackCompleted(u64),
    /// Time passed. Fires any overdue silence, provider or call limit.
    Tick,
    Disconnected,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Initializing,
    Listening,
    Processing,
    Speaking,
    AwaitingClarification,
    AwaitingConfirmation,
    Interrupted,
    Disconnected,
    Completed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    Confirmed,
    CallerEnded,
    Disconnected,
    Silence,
    Unresolved,
    TimeLimit,
}
/// Why an event changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ignored {
    NotStarted,
    Closed,
    Duplicate,
    OutOfOrder,
    Malformed,
    Superseded,
    OtherSession,
}

/// Instructions for whatever drives the session.
pub enum Effect {
    Say {
        playback: u64,
        lead: Option<Lead>,
        ask: Ask,
        text: String,
    },
    /// Discard this response if it is queued or playing.
    StopPlayback(u64),
    Extract(Work),
    /// Caller confirmation only. Every stakeholder still has to confirm separately.
    Confirmed(Report),
    Ended(EndReason),
    Ignored(Ignored),
}

/// One provider request, tied to the session, turn and draft that caused it.
pub struct Work {
    session: SessionId,
    turn: u64,
    revision: u64,
    request: Request,
}
#[derive(Clone)]
pub struct Reply {
    session: SessionId,
    turn: u64,
    revision: u64,
    response: Response,
}
impl Reply {
    pub fn session(&self) -> SessionId {
        self.session
    }
}
impl Work {
    pub async fn run(&self, provider: &impl Provider, limit: Duration) -> Reply {
        Reply {
            session: self.session,
            turn: self.turn,
            revision: self.revision,
            response: self.request.run(provider, limit).await,
        }
    }
}

/// Diagnostics without transcript text or reported amounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub session: SessionId,
    pub state: State,
    pub turn: u64,
    pub revision: u64,
    pub pending_turn: Option<u64>,
    pub expected: Option<usize>,
    /// Read-back number that a caller could confirm right now.
    pub confirmable: Option<u64>,
    pub silences: u32,
    pub failures: u32,
    pub interruptions: u32,
    pub ignored: BTreeMap<Ignored, u32>,
}

pub struct Voice {
    id: SessionId,
    policy: Policy,
    gateway: Gateway,
    started: bool,
    ended: Option<EndReason>,
    interrupted: bool,
    now: u64,
    deadline: u64,
    call_deadline: u64,
    turn: u64,
    revision: u64,
    last_final: Option<u64>,
    partial: Option<(u64, String)>,
    pending: Option<u64>,
    playing: Option<u64>,
    playbacks: u64,
    silences: u32,
    failures: u32,
    interruptions: u32,
    ignored: BTreeMap<Ignored, u32>,
}

impl Voice {
    pub fn new(id: SessionId, policy: Policy) -> Self {
        Self {
            id,
            policy,
            gateway: Gateway::default(),
            started: false,
            ended: None,
            interrupted: false,
            now: 0,
            deadline: u64::MAX,
            call_deadline: u64::MAX,
            turn: 0,
            revision: 0,
            last_final: None,
            partial: None,
            pending: None,
            playing: None,
            playbacks: 0,
            silences: 0,
            failures: 0,
            interruptions: 0,
            ignored: BTreeMap::new(),
        }
    }

    /// Derived from the facts below, so it can never disagree with them.
    pub fn state(&self) -> State {
        match (self.ended, self.gateway.need()) {
            (Some(EndReason::Disconnected), _) => State::Disconnected,
            (Some(_), _) => State::Completed,
            _ if !self.started => State::Initializing,
            _ if self.interrupted => State::Interrupted,
            _ if self.pending.is_some() => State::Processing,
            _ if self.playing.is_some() => State::Speaking,
            (_, Need::Nothing) => State::Listening,
            (_, Need::Confirmation(..)) => State::AwaitingConfirmation,
            (_, Need::Correction | Need::Field(..)) => State::AwaitingClarification,
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let state = self.state();
        Snapshot {
            session: self.id,
            state,
            turn: self.turn,
            revision: self.revision,
            pending_turn: self.pending,
            expected: self.gateway.context().expected,
            confirmable: match self.gateway.need() {
                Need::Confirmation(n, _) if state == State::AwaitingConfirmation => Some(n),
                _ => None,
            },
            silences: self.silences,
            failures: self.failures,
            interruptions: self.interruptions,
            ignored: self.ignored.clone(),
        }
    }
    /// Validated draft amounts in units, rate, hours order.
    pub fn draft(&self) -> [Option<NonZeroU32>; 3] {
        self.gateway.values()
    }
    /// When the driver should next send `Tick`.
    pub fn next_deadline(&self) -> Option<u64> {
        (self.started && self.ended.is_none()).then(|| self.deadline.min(self.call_deadline))
    }

    pub fn handle(&mut self, now: u64, event: Event) -> Vec<Effect> {
        let mut out = vec![];
        self.now = self.now.max(now);
        if self.ended.is_none() && self.started {
            // Overdue limits come first, so a late reply cannot beat its own timeout.
            self.expire(&mut out);
        }
        if self.ended.is_some() {
            if !matches!(event, Event::Tick) {
                self.ignore(Ignored::Closed, &mut out);
            }
            return out;
        }
        match event {
            Event::Disconnected => self.end(EndReason::Disconnected, &mut out),
            Event::Ended => self.end(EndReason::CallerEnded, &mut out),
            Event::Started if !self.started => {
                self.started = true;
                self.call_deadline = self.now.saturating_add(self.policy.call_ms);
                self.say(None, Ask::Greeting, &mut out);
            }
            Event::Started => self.ignore(Ignored::Duplicate, &mut out),
            _ if !self.started => self.ignore(Ignored::NotStarted, &mut out),
            Event::Tick => (),
            Event::SpeechStarted | Event::SpeechEnded => self.caller_active(),
            Event::Partial { utterance, text } => self.partial(utterance, text, &mut out),
            Event::Final { utterance, text } => self.final_text(utterance, &text, &mut out),
            Event::Interrupted if self.interrupted => self.ignore(Ignored::Duplicate, &mut out),
            Event::Interrupted => {
                self.interruptions += 1;
                self.stop(&mut out);
                self.interrupted = true;
                self.wait(self.policy.silence_ms);
            }
            Event::Provider(reply) => self.provider(reply, &mut out),
            Event::PlaybackCompleted(id) if self.playing == Some(id) => {
                self.playing = None;
                self.wait(self.policy.silence_ms);
            }
            Event::PlaybackCompleted(_) => self.ignore(Ignored::Superseded, &mut out),
        }
        out
    }

    /// Display only. A partial can delay the silence timer and nothing else.
    fn partial(&mut self, utterance: u64, text: String, out: &mut Vec<Effect>) {
        if self.last_final.is_some_and(|last| utterance <= last)
            || self.partial.as_ref().is_some_and(|(n, _)| utterance < *n)
        {
            return self.ignore(Ignored::OutOfOrder, out);
        }
        if text.trim().is_empty() || text.len() > MAX_TRANSCRIPT {
            return self.ignore(Ignored::Malformed, out);
        }
        let heard = Some((utterance, text));
        if self.partial == heard {
            return self.ignore(Ignored::Duplicate, out);
        }
        self.partial = heard;
        self.caller_active();
    }

    fn final_text(&mut self, utterance: u64, text: &str, out: &mut Vec<Effect>) {
        match self.last_final {
            Some(last) if utterance == last => return self.ignore(Ignored::Duplicate, out),
            Some(last) if utterance < last => return self.ignore(Ignored::OutOfOrder, out),
            _ => self.last_final = Some(utterance),
        }
        self.partial = None;
        if text.trim().is_empty() {
            return self.ignore(Ignored::Malformed, out);
        }
        self.turn += 1;
        self.silences = 0;
        // Speech over a response is a barge-in even if no interruption event arrived.
        if self.playing.is_some() {
            self.interruptions += 1;
            self.stop(out);
        }
        self.interrupted = false;
        self.pending = None;
        let before = self.gateway.context().fields;
        if text.len() > MAX_TRANSCRIPT {
            return self.fail(Lead::TooLong, out);
        }
        match self.gateway.start(text) {
            Ok(Step::Extract(request)) => {
                self.pending = Some(self.turn);
                self.wait(self.policy.provider_ms);
                out.push(Effect::Extract(Work {
                    session: self.id,
                    turn: self.turn,
                    revision: self.revision,
                    request,
                }));
            }
            Ok(Step::Reply(Outcome::Reported(report))) => {
                self.say(None, Ask::Recorded, out);
                out.push(Effect::Confirmed(report));
                self.end(EndReason::Confirmed, out);
            }
            Ok(Step::Reply(Outcome::Say(_))) => {
                // Only a refused confirmation leaves nothing to ask.
                let refused = self.gateway.need() == Need::Nothing;
                if !refused {
                    self.failures = 0;
                }
                self.answer(before, refused.then_some(Lead::NotCurrent), out);
            }
            Ok(Step::Cleared) => {
                self.failures = 0;
                self.track(before);
                self.say(Some(Lead::Cleared), Ask::Open, out);
            }
            Err(failure) => self.fail(Lead::from(failure), out),
        }
    }

    fn provider(&mut self, reply: Reply, out: &mut Vec<Effect>) {
        if reply.session != self.id {
            return self.ignore(Ignored::OtherSession, out);
        }
        if self.pending != Some(reply.turn) || self.revision != reply.revision {
            return self.ignore(Ignored::Superseded, out);
        }
        let before = self.gateway.context().fields;
        match self.gateway.finish(reply.response) {
            // The gateway's own ticket is the final check.
            Err(Failure::Stale) => self.ignore(Ignored::Superseded, out),
            Ok(_) => {
                self.pending = None;
                self.failures = 0;
                self.answer(before, None, out);
            }
            Err(failure) => self.fail(Lead::from(failure), out),
        }
    }

    fn expire(&mut self, out: &mut Vec<Effect>) {
        if self.now >= self.call_deadline {
            self.stop(out);
            return self.goodbye(EndReason::TimeLimit, out);
        }
        if self.now < self.deadline {
            return;
        }
        if self.pending.is_some() {
            return self.fail(Lead::Unavailable, out);
        }
        self.silences += 1;
        self.stop(out);
        if self.silences > self.policy.silent_prompts {
            return self.goodbye(EndReason::Silence, out);
        }
        let empty = self
            .gateway
            .context()
            .fields
            .iter()
            .all(|f| *f == Reading::Missing);
        if empty {
            self.say(Some(Lead::Silence), Ask::Open, out);
        } else {
            let before = self.gateway.context().fields;
            self.answer(before, Some(Lead::Silence), out);
        }
    }

    /// Speaks the next question or read-back. Issues a fresh one if the last was revoked.
    fn answer(&mut self, before: [Reading; 3], lead: Option<Lead>, out: &mut Vec<Effect>) {
        self.track(before);
        let corrected = before
            .iter()
            .zip(self.gateway.context().fields)
            .enumerate()
            .find_map(|(i, pair)| match pair {
                (Reading::Exact(a), Reading::Exact(b)) if *a != b => Some(Lead::Corrected(i, b)),
                _ => None,
            });
        if self.gateway.need() == Need::Nothing {
            // A local command. It cannot reach a provider or confirm anything.
            let _ = self.gateway.start("repeat");
        }
        let ask = match self.gateway.need() {
            Need::Nothing => Ask::Open,
            Need::Correction => Ask::Correction,
            Need::Field(i, reading) => Ask::Field(i, reading),
            Need::Confirmation(n, values) => Ask::ReadBack(n, values),
        };
        self.say(lead.or(corrected), ask, out);
    }
    fn fail(&mut self, lead: Lead, out: &mut Vec<Effect>) {
        self.pending = None;
        self.gateway.interrupt();
        self.failures += 1;
        if self.failures >= self.policy.failed_turns {
            return self.goodbye(EndReason::Unresolved, out);
        }
        let before = self.gateway.context().fields;
        self.answer(before, Some(lead), out);
    }
    fn say(&mut self, lead: Option<Lead>, ask: Ask, out: &mut Vec<Effect>) {
        self.playbacks += 1;
        self.playing = Some(self.playbacks);
        self.interrupted = false;
        self.wait(self.policy.playback_ms);
        out.push(Effect::Say {
            playback: self.playbacks,
            lead,
            ask,
            text: speech::render(lead, ask),
        });
    }
    /// Revokes pending work, the current question and any read-back. Keeps validated amounts.
    fn stop(&mut self, out: &mut Vec<Effect>) {
        if let Some(id) = self.playing.take() {
            out.push(Effect::StopPlayback(id));
        }
        self.pending = None;
        self.gateway.interrupt();
    }
    fn goodbye(&mut self, reason: EndReason, out: &mut Vec<Effect>) {
        self.say(None, Ask::Goodbye(reason), out);
        self.end(reason, out);
    }
    fn end(&mut self, reason: EndReason, out: &mut Vec<Effect>) {
        self.gateway.reset();
        self.partial = None;
        self.pending = None;
        self.playing = None;
        self.ended = Some(reason);
        out.push(Effect::Ended(reason));
    }
    fn ignore(&mut self, why: Ignored, out: &mut Vec<Effect>) {
        *self.ignored.entry(why).or_default() += 1;
        out.push(Effect::Ignored(why));
    }
    fn track(&mut self, before: [Reading; 3]) {
        if before != self.gateway.context().fields {
            self.revision += 1;
        }
    }
    fn wait(&mut self, ms: u64) {
        self.deadline = self.now.saturating_add(ms);
    }
    fn caller_active(&mut self) {
        if self.pending.is_none() && self.playing.is_none() {
            self.wait(self.policy.silence_ms);
        }
    }
}

/// Keeps concurrent calls apart and forgets each one when it ends.
pub struct Switchboard {
    policy: Policy,
    next: u64,
    limit: usize,
    calls: BTreeMap<SessionId, Voice>,
}
impl Switchboard {
    pub fn new(policy: Policy, limit: usize) -> Self {
        Self {
            policy,
            next: 0,
            limit,
            calls: BTreeMap::new(),
        }
    }
    /// Returns `None` when full. Identifiers are never reused.
    pub fn open(&mut self, now: u64) -> Option<(SessionId, Vec<Effect>)> {
        if self.calls.len() >= self.limit {
            return None;
        }
        self.next = self.next.checked_add(1)?;
        let id = SessionId(NonZeroU64::new(self.next)?);
        self.calls.insert(id, Voice::new(id, self.policy));
        Some((id, self.handle(id, now, Event::Started)))
    }
    pub fn handle(&mut self, id: SessionId, now: u64, event: Event) -> Vec<Effect> {
        let Some(call) = self.calls.get_mut(&id) else {
            return vec![Effect::Ignored(Ignored::Closed)];
        };
        let out = call.handle(now, event);
        if call.ended.is_some() {
            self.calls.remove(&id);
        }
        out
    }
    /// Replies find their own session. The caller does not choose one.
    pub fn deliver(&mut self, now: u64, reply: Reply) -> Vec<Effect> {
        self.handle(reply.session, now, Event::Provider(reply))
    }
    pub fn get(&self, id: SessionId) -> Option<&Voice> {
        self.calls.get(&id)
    }
    pub fn len(&self) -> usize {
        self.calls.len()
    }
}
