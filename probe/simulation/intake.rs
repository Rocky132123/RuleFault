//! One synthetic case per exercise. No caller-controlled routing or decision fields.
use super::{id, number, Channel};
use rulefault::constraints::{
    CaseId, Constraint, ConstraintId, Definition, FactoryCase, Source, StakeholderId,
};
use serde_json::Value;
use std::num::NonZeroU32;

#[path = "gateway.rs"]
pub mod gateway;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Report {
    units: NonZeroU32,
    rate: NonZeroU32,
    hours: NonZeroU32,
}

impl Report {
    pub fn open(self) -> FactoryCase {
        let defs = [
            (1, Constraint::RequiredUnits(self.units)),
            (2, Constraint::UnitsPerHour(self.rate)),
            (3, Constraint::AvailableHours(self.hours)),
        ]
        .map(|(index, initial)| Definition {
            id: ConstraintId(id(index)),
            initial,
            reporter: StakeholderId(id(20)),
            owner: StakeholderId(id(10 + index)),
            source: Source::FactoryReport,
        });
        FactoryCase::new(CaseId(id(1)), defs).expect("fixed distinct IDs and kinds")
    }
}

pub enum Outcome {
    Say(String),
    Reported(Report),
}

/// Scripted decisions outside the transcript, for the offline demonstration only.
pub fn simulate_owners(case: &mut FactoryCase) {
    for i in 1..=3 {
        let key = ConstraintId(id(i));
        case.approve(StakeholderId(id(10 + i)), case.review(key).unwrap())
            .unwrap();
    }
}

type Quantity = Option<NonZeroU32>;

fn missing(words: &[&str]) -> bool {
    matches!(
        words,
        [] | ["unknown" | "unsure" | "uncertain" | "missing" | "?"]
    )
}

// Outer None rejects the utterance. An unresolved quantity can be clarified.
fn quantity(words: &[&str]) -> Option<Quantity> {
    match words {
        _ if missing(words) => Some(None),
        ["maybe" | "about" | "around", n] if number(n).is_some() => Some(None),
        [a, "or", b] if number(a).is_some() && number(b).is_some() => Some(None),
        [n] if n.ends_with('?') && number(&n[..n.len() - 1]).is_some() => Some(None),
        [n] if n.bytes().all(|b| b.is_ascii_digit()) => Some(number(n)),
        [n] if n
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.' || b == b'-') =>
        {
            Some(None)
        }
        [n] => number(n).map(Some),
        _ => None,
    }
}

#[derive(Clone, Copy, Default)]
struct Draft {
    units: Quantity,
    rate: Quantity,
    hours: Quantity,
}

impl Draft {
    // Recognize entire clauses. Reject extra tokens instead of extracting a
    // plausible number from a command or guessing which unit the caller meant.
    fn parse(mut words: &[&str]) -> Option<Self> {
        let mut draft = Self::default();
        if let Some(i) = words.iter().position(|w| *w == "for") {
            let clause = &words[i + 1..];
            if !missing(clause) {
                draft.hours = quantity(clause.strip_suffix(&["hours"])?)?;
            }
            words = &words[..i];
        } else if let Some(value) = words.strip_suffix(&["hours"]) {
            draft.hours = quantity(value)?;
            words = &[];
        }
        if let Some(i) = words.iter().position(|w| *w == "at") {
            let clause = &words[i + 1..];
            if !missing(clause) {
                draft.rate = quantity(clause.strip_suffix(&["units", "per", "hour"])?)?;
            }
            words = &words[..i];
        } else if let Some(value) = words.strip_suffix(&["units", "per", "hour"]) {
            draft.rate = quantity(value)?;
            words = &[];
        }
        if !missing(words) {
            draft.units = quantity(words.strip_suffix(&["units"])?)?;
        }
        Some(draft)
    }

    fn report(self) -> Option<Report> {
        Some(Report {
            units: self.units?,
            rate: self.rate?,
            hours: self.hours?,
        })
    }

    fn question(&self) -> Option<&'static str> {
        if self.units.is_none() {
            Some("How many units are required? Say a number followed by units.")
        } else if self.rate.is_none() {
            Some("What is the rate in units per hour?")
        } else if self.hours.is_none() {
            Some("How many hours are available?")
        } else {
            None
        }
    }

    fn update(&mut self, words: &[&str]) -> Option<()> {
        let (correct, answer) = match words {
            ["correct", rest @ ..] => (true, rest),
            _ => (false, words),
        };
        let (slot, value) = match answer {
            [n @ .., "units", "per", "hour"] => (&mut self.rate, n),
            [n @ .., "units"] => (&mut self.units, n),
            [n @ .., "hours"] => (&mut self.hours, n),
            _ if correct => return None,
            _ if self.units.is_none() => (&mut self.units, answer),
            _ if self.rate.is_none() => (&mut self.rate, answer),
            _ if self.hours.is_none() => (&mut self.hours, answer),
            _ => return None,
        };
        if slot.is_some() && !correct {
            return None;
        }
        *slot = quantity(value)?;
        Some(())
    }
}

#[derive(Default)]
pub struct Intake {
    channel: Channel,
    draft: Option<Draft>,
    readback: Option<Report>,
    version: u64,
    complete: bool,
    needs_correction: bool,
}

impl Intake {
    pub fn receive(&mut self, event: &Value) -> Option<Outcome> {
        if self.complete {
            return None;
        }
        if matches!(event["type"].as_str(), Some("setup" | "error")) {
            self.draft = None;
            self.needs_correction = false;
        }
        let (text, previous) = self.channel.turn(event, &mut self.readback)?;
        let normalized = text.trim_end_matches(['.', '!']).to_ascii_lowercase();
        let words: Vec<_> = normalized.split_whitespace().collect();
        match words.as_slice() {
            ["cancel"] => {
                self.draft = None;
                self.needs_correction = false;
                return Some(Outcome::Say("Report cleared.".into()));
            }
            ["no"] => {
                self.needs_correction = self.draft.and_then(Draft::report).is_some();
                return Some(self.retry());
            }
            ["confirm", fields @ ..] => {
                if let Some(report) = previous {
                    // The original full repeat is safe only on the first read-back.
                    let matches = match fields {
                        ["report", n] => *n == self.version.to_string(),
                        _ => {
                            self.version == 1
                                && Draft::parse(fields).and_then(Draft::report) == Some(report)
                        }
                    };
                    if matches {
                        self.complete = true;
                        return Some(Outcome::Reported(report));
                    }
                }
                return Some(self.retry());
            }
            ["report", fields @ ..] => {
                let Some(draft) = Draft::parse(fields) else {
                    return Some(self.retry());
                };
                self.draft = Some(draft);
                self.needs_correction = false;
            }
            ["repeat"] => (),
            _ => {
                let before = self.draft.and_then(Draft::report);
                if self.draft.as_mut().and_then(|d| d.update(&words)).is_none() {
                    return Some(self.retry());
                }
                if before != self.draft.and_then(Draft::report) {
                    self.needs_correction = false;
                }
            }
        }
        self.read_back()
    }

    fn read_back(&mut self) -> Option<Outcome> {
        if self.needs_correction {
            return Some(self.retry());
        }
        let Some(report) = self.draft.and_then(Draft::report) else {
            return Some(self.retry());
        };
        self.version = self.version.checked_add(1)?;
        self.readback = Some(report);
        let Report { units, rate, hours } = report;
        let mut reply = format!("I heard {units} units at {rate} units per hour for {hours} hours. Say confirm report {}, correct a value, or cancel.",self.version);
        if self.version == 1 {
            reply.push_str(&format!(" You can also say confirm {units} units at {rate} units per hour for {hours} hours."));
        }
        Some(Outcome::Say(reply))
    }

    fn retry(&self) -> Outcome {
        if self.needs_correction {
            return Outcome::Say(
                "Say report to start over, or correct one value. Which value should change?".into(),
            );
        }
        let message = match self.draft {
            None => "Say report followed by units, rate and available hours.",
            Some(draft) => draft
                .question()
                .unwrap_or("Say repeat for a fresh read-back, correct a value, or cancel."),
        };
        Outcome::Say(message.into())
    }
}
