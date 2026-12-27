//! Compiled only by the local example and integration tests.
use relay_probe::{final_prompt, reply};
use rulefault::constraints::{
    resolution::State, Assessment, CaseId, Constraint, ConstraintId, Definition, FactoryCase, Kind,
    Review, Source, StakeholderId,
};
use serde_json::Value;
use std::num::{NonZeroU32, NonZeroU64};

fn id(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

/// Synthetic trusted setup is separate from all incoming messages.
pub fn fixture() -> FactoryCase {
    let defs = [
        (1, Kind::RequiredUnits, 100),
        (2, Kind::UnitsPerHour, 20),
        (3, Kind::AvailableHours, 3),
    ]
    .map(|(index, kind, value)| Definition {
        id: ConstraintId(id(index)),
        initial: Constraint::new(kind, value).unwrap(),
        reporter: StakeholderId(id(20)),
        owner: StakeholderId(id(10 + index)),
        source: Source::FactoryReport,
    });
    let mut case = FactoryCase::new(CaseId(id(1)), defs).unwrap();
    for d in defs {
        case.approve(d.owner, case.review(d.id).unwrap()).unwrap();
    }
    case
}

fn number(word: &str) -> Option<NonZeroU32> {
    let value = match word {
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        s if s.bytes().all(|b| b.is_ascii_digit()) => s.parse().ok()?,
        _ => return None,
    };
    NonZeroU32::new(value)
}

#[derive(Default)]
pub struct Session {
    ready: bool,
    readback: Option<(Review, NonZeroU32)>,
}

const RETRY: &str = "Please say request, a positive whole number, and hours.";
const PENDING: &str = "Request pending owner review. No operational permission was granted.";

impl Session {
    // A new socket gets a fresh Session. Only the synthetic case outlives the socket.
    pub fn receive(&mut self, case: &mut FactoryCase, event: &Value, now: u64) -> Option<Value> {
        match event["type"].as_str() {
            Some("setup") if !self.ready => {
                self.ready = true;
                return None;
            }
            Some("setup" | "error") => {
                *self = Self::default();
                return None;
            }
            Some("interrupt") => {
                self.readback = None;
                return None;
            }
            Some("prompt") if self.ready => (),
            _ => return None,
        }
        if event["last"] == false {
            return None;
        }
        let Some(text) = final_prompt(event) else {
            self.readback = None;
            return Some(reply(RETRY));
        };
        Some(reply(&self.respond(case, text, now)))
    }

    fn respond(&mut self, case: &mut FactoryCase, text: &str, now: u64) -> String {
        let previous = self.readback.take();
        match case.advance_resolution(now) {
            Ok(Some(event)) => {
                return match event.state {
                    State::Pending => PENDING,
                    State::Approved => {
                        "Hours confirmed in the simulation. No operational permission was granted."
                    }
                    State::Rejected => "The owner rejected the request.",
                    State::Unresolved => {
                        "No decision was received. The request remains unresolved."
                    }
                    _ => "The request is closed. A new review is needed.",
                }
                .into()
            }
            Err(_) => return "Case clock unavailable. No request was submitted.".into(),
            Ok(None) => (),
        }
        let Ok(Assessment::Conflict { check, inputs, .. }) = case.assess() else {
            return "No confirmed shortage is available for this exercise.".into();
        };
        if inputs[..2]
            .iter()
            .any(|&(id, version)| case.review(id).map(|r| r.revision().number) != Ok(version))
        {
            return "The order or rate changed. Please wait for confirmation.".into();
        }
        let normalized = text.trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
        let words: Vec<_> = normalized.split_whitespace().collect();
        match words.as_slice() {
            ["status"] => format!(
                "Short by {} units. At least {} hours are needed.",
                check.shortfall, check.minimum_hours
            ),
            ["cancel"] | ["no"] => "Read-back cleared. No request was submitted.".into(),
            [verb, raw, "hours"] => {
                let Some(hours) = number(raw) else {
                    return RETRY.into();
                };
                if *verb == "request" {
                    if hours.get() < check.minimum_hours {
                        return format!(
                            "That would still leave a shortage. At least {} hours are needed.",
                            check.minimum_hours
                        );
                    }
                    let base = case.review(inputs[2].0).expect("assessment includes hours");
                    self.readback = Some((base, hours));
                    return format!("I heard {hours} hours. Say confirm {hours} hours to request owner review, or cancel.");
                }
                if *verb != "confirm" {
                    return RETRY.into();
                }
                let Some((base, expected)) = previous else {
                    return RETRY.into();
                };
                if expected != hours || case.review(base.constraint()) != Ok(base) {
                    return "The request changed. Please start again.".into();
                }
                if now.checked_add(10).is_none() {
                    return "Clock unavailable.".into();
                }
                let Ok(review) = case.propose(
                    StakeholderId(id(20)),
                    base,
                    Constraint::AvailableHours(hours),
                    Source::FactoryReport,
                ) else {
                    return "Unable to record this request.".into();
                };
                match case.submit_resolution(review, now, id(10)) {
                    Ok(_) => PENDING.into(),
                    Err(_) => "Draft recorded. Inputs need review before submission.".into(),
                }
            }
            _ => RETRY.into(),
        }
    }
}
