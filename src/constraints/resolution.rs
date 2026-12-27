//! CommonGround's in-memory simulation. Neither IDs nor the clock are authenticated.
//! Approval confirms revised hours only. It never authorizes production.
use super::{Assessment, Constraint, ConstraintId, Error, FactoryCase, Review, StakeholderId};
use std::num::NonZeroU64;

/// Two reminders, always to the same owner. No automatic delegation.
pub const MAX_ESCALATIONS: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proposal {
    pub hours: Review,
    /// Confirmed demand, rate and original hours, in that order.
    pub baseline: [(ConstraintId, usize); 3],
    pub owner: StakeholderId,
    pub window_secs: NonZeroU64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Round {
    pub proposal: Proposal,
    pub level: u8,
    pub deadline: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Approve(StakeholderId),
    Reject(StakeholderId),
    /// Driven by the application clock, never by a stakeholder's stated time.
    Expire,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub id: NonZeroU64,
    pub round: Round,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Pending,
    Approved,
    Rejected,
    Expired,
    Unresolved,
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Submitted,
    Request { request: Request, outcome: State },
    Escalated,
    LimitReached,
    InputsChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub at: u64,
    pub round: Round,
    pub state: State,
    pub cause: Cause,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolutionError {
    Constraint(Error),
    NoConflict,
    InsufficientHours,
    NotPendingHours,
    AlreadySubmitted,
    StaleRound,
    Closed,
    KeyReuse,
    ClockReversed,
    DeadlineOverflow,
    TooEarly,
    TooLate,
}

impl From<Error> for ResolutionError {
    fn from(value: Error) -> Self {
        Self::Constraint(value)
    }
}

#[derive(Debug, Default)]
pub(super) struct Ledger {
    events: Vec<Event>,
}

impl Ledger {
    // A fresh review of the same revision must never bypass its resolution.
    pub(super) fn tracks(&self, review: Review) -> bool {
        self.events.iter().any(|e| {
            let bound = e.round.proposal.hours;
            bound.constraint() == review.constraint()
                && bound.revision().number == review.revision().number
        })
    }

    fn check_time(&self, now: u64) -> Result<(), ResolutionError> {
        if self.events.last().is_some_and(|e| now < e.at) {
            return Err(ResolutionError::ClockReversed);
        }
        Ok(())
    }

    fn append(&mut self, round: Round, at: u64, state: State, cause: Cause) {
        self.events.push(Event {
            at,
            round,
            state,
            cause,
        });
    }
}

impl FactoryCase {
    pub fn transitions(&self) -> &[Event] {
        &self.ledger.events
    }

    /// The same user who reported the revision is its simulated submitter.
    pub fn submit_resolution(
        &mut self,
        hours: Review,
        now: u64,
        window_secs: NonZeroU64,
    ) -> Result<Round, ResolutionError> {
        self.ledger.check_time(now)?;
        let i = self.validate(hours)?;
        if self.ledger.tracks(hours) {
            return Err(ResolutionError::AlreadySubmitted);
        }
        let Constraint::AvailableHours(value) = hours.revision().value else {
            return Err(ResolutionError::NotPendingHours);
        };
        let history = &self.histories[i];
        if history.confirmed() == Some(hours.revision()) {
            return Err(ResolutionError::NotPendingHours);
        }
        let Assessment::Conflict { inputs, check, .. } = self.assess()? else {
            return Err(ResolutionError::NoConflict);
        };
        if value.get() < check.minimum_hours {
            return Err(ResolutionError::InsufficientHours);
        }
        let deadline = now
            .checked_add(window_secs.get())
            .ok_or(ResolutionError::DeadlineOverflow)?;
        let proposal = Proposal {
            hours,
            baseline: inputs,
            owner: history.owner(),
            window_secs,
        };
        let round = Round {
            proposal,
            level: 0,
            deadline,
        };
        self.sync_resolution(now)?;
        self.ledger
            .append(round, now, State::Pending, Cause::Submitted);
        Ok(round)
    }

    /// Record when a stale pending review was observed, never backdate it.
    pub fn sync_resolution(&mut self, now: u64) -> Result<(), ResolutionError> {
        self.ledger.check_time(now)?;
        if let Some(last) = self.transitions().last().copied() {
            if last.state == State::Pending && self.validate(last.round.proposal.hours).is_err() {
                self.ledger
                    .append(last.round, now, State::Superseded, Cause::InputsChanged);
            }
        }
        Ok(())
    }

    /// Replaying a committed request returns its original outcome, including
    /// after later transitions. The observation time is separate from its identity.
    pub fn decide_resolution(
        &mut self,
        request: Request,
        now: u64,
    ) -> Result<State, ResolutionError> {
        let events = self.transitions();
        for event in events {
            if let Cause::Request {
                request: previous,
                outcome,
            } = event.cause
            {
                if previous.id == request.id {
                    if previous != request {
                        return Err(ResolutionError::KeyReuse);
                    }
                    return Ok(outcome);
                }
            }
        }
        self.ledger.check_time(now)?;
        let round = request.round;
        let last = events.last().ok_or(ResolutionError::Closed)?;
        if last.round != round {
            return Err(ResolutionError::StaleRound);
        }
        if last.state != State::Pending {
            return Err(ResolutionError::Closed);
        }
        self.validate(round.proposal.hours)?;
        let receipt = |outcome| Cause::Request { request, outcome };
        match request.action {
            Action::Approve(actor) | Action::Reject(actor) => {
                if actor != round.proposal.owner {
                    return Err(Error::Forbidden.into());
                }
                if now >= round.deadline {
                    return Err(ResolutionError::TooLate);
                }
                let state = if matches!(request.action, Action::Approve(_)) {
                    self.confirm(actor, round.proposal.hours)?;
                    State::Approved
                } else {
                    State::Rejected
                };
                self.ledger.append(round, now, state, receipt(state));
                Ok(state)
            }
            Action::Expire => {
                if now < round.deadline {
                    return Err(ResolutionError::TooEarly);
                }
                let next = if round.level < MAX_ESCALATIONS {
                    let deadline = now
                        .checked_add(round.proposal.window_secs.get())
                        .ok_or(ResolutionError::DeadlineOverflow)?;
                    Some(Round {
                        level: round.level + 1,
                        deadline,
                        ..round
                    })
                } else {
                    None
                };
                let outcome = if next.is_some() {
                    State::Pending
                } else {
                    State::Unresolved
                };
                self.ledger
                    .append(round, now, State::Expired, receipt(outcome));
                if let Some(next) = next {
                    self.ledger
                        .append(next, now, State::Pending, Cause::Escalated);
                } else {
                    self.ledger
                        .append(round, now, State::Unresolved, Cause::LimitReached);
                }
                Ok(outcome)
            }
        }
    }
}
