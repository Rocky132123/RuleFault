//! Fixed wording. Amounts come only from validated readings and no text grants permission.
use super::EndReason;
use crate::simulation::intake::gateway::{Failure, Reading};
use std::num::NonZeroU32;

/// Optional first sentence explaining what just happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    Corrected(usize, NonZeroU32),
    Cleared,
    NotCurrent,
    NotAuthorized,
    Unsupported,
    Unclear,
    TooLong,
    Unavailable,
    Silence,
}
impl From<Failure> for Lead {
    fn from(f: Failure) -> Self {
        match f {
            Failure::Blocked => Self::NotAuthorized,
            Failure::Unsupported => Self::Unsupported,
            Failure::Timeout | Failure::Unavailable => Self::Unavailable,
            Failure::Invalid | Failure::Stale | Failure::Closed => Self::Unclear,
        }
    }
}
/// The one thing the caller should do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Greeting,
    Open,
    Field(usize, Reading),
    Correction,
    ReadBack(u64, [NonZeroU32; 3]),
    Recorded,
    Goodbye(EndReason),
}

fn amount(i: usize, n: NonZeroU32) -> String {
    let plural = if n.get() == 1 { "" } else { "s" };
    match i {
        0 => format!("{n} unit{plural}"),
        1 => format!("{n} per hour"),
        _ => format!("{n} hour{plural}"),
    }
}
const QUESTIONS: [&str; 3] = [
    "How many units do you need?",
    "How many units can you make per hour?",
    "How many production hours are available?",
];

pub fn render(lead: Option<Lead>, ask: Ask) -> String {
    let first = lead.map(|lead| match lead {
        Lead::Corrected(i, n) => format!("Okay, {}.", amount(i, n)),
        Lead::Cleared => "I've cleared that report.".into(),
        Lead::NotCurrent => "I can't take that confirmation.".into(),
        Lead::NotAuthorized => {
            "I can't approve or override anything on this call. The assigned owner decides.".into()
        }
        Lead::Unsupported => {
            "I can only record whole units, units per hour and whole hours.".into()
        }
        Lead::Unclear => "Sorry, I didn't get that.".into(),
        Lead::TooLong => "That was too long for me. Please say it in parts.".into(),
        Lead::Unavailable => "Sorry, that took too long. Please say it again.".into(),
        Lead::Silence => "Are you still there?".into(),
    });
    let then = match ask {
        Ask::Greeting => "Hello. How many units do you need, how fast can you make them, and how many hours do you have?".into(),
        Ask::Open => "Tell me the units, the hourly rate and the hours.".into(),
        Ask::Field(i, Reading::Estimate(n)) => {
            format!("Is {} exact, or an estimate? Please give me the exact number.", amount(i, n))
        }
        Ask::Field(i, Reading::Conflict(a, b)) => {
            format!("I heard {a} or {}. Which is right?", amount(i, b))
        }
        Ask::Field(i, Reading::Ask) => format!("I need an exact number. {}", QUESTIONS[i]),
        Ask::Field(i, _) => QUESTIONS[i].into(),
        Ask::Correction => "What should change: the units, the hourly rate or the hours?".into(),
        Ask::ReadBack(n, [u, r, h]) => format!(
            "I have {}, {} and {}. If that's right, say confirm report {n}.",
            amount(0, u),
            amount(1, r),
            amount(2, h)
        ),
        Ask::Recorded => "Thank you, I've recorded your report. Each owner still has to confirm it. Nothing has been approved.".into(),
        Ask::Goodbye(reason) => match reason {
            EndReason::Silence => "I can't hear anyone, so I'll end the call. Nothing was submitted.",
            EndReason::TimeLimit => "We've reached the time limit. Nothing was submitted.",
            _ => "I'm having trouble with this report. Please contact your supervisor. Nothing was submitted.",
        }
        .into(),
    };
    match first {
        Some(first) => format!("{first} {then}"),
        None => then,
    }
}
