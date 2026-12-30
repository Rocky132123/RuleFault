use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, num::NonZeroU32};
pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Field {
    Keep,
    Missing,
    Exact(NonZeroU32),
    Estimate(NonZeroU32),
    Pair(NonZeroU32, NonZeroU32),
}
impl TryFrom<String> for Field {
    type Error = String;
    fn try_from(s: String) -> Result<Self> {
        let parse = |n: &str| {
            n.parse::<NonZeroU32>()
                .map_err(|_| format!("invalid amount {n}"))
        };
        let v = match s.as_str() {
            "=" => Self::Keep,
            "-" => Self::Missing,
            _ if s.starts_with('~') => Self::Estimate(parse(&s[1..])?),
            _ if s.contains('/') => {
                let (a, b) = s.split_once('/').unwrap();
                if a == b {
                    return Err("identical alternatives".into());
                }
                Self::Pair(parse(a)?, parse(b)?)
            }
            _ => Self::Exact(parse(&s)?),
        };
        if String::from(v) != s {
            return Err("noncanonical value".into());
        }
        Ok(v)
    }
}
impl From<Field> for String {
    fn from(f: Field) -> Self {
        match f {
            Field::Keep => "=".into(),
            Field::Missing => "-".into(),
            Field::Exact(n) => n.to_string(),
            Field::Estimate(n) => format!("~{n}"),
            Field::Pair(a, b) => format!("{a}/{b}"),
        }
    }
}
pub type Fields = [Field; 3];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    None,
    Units,
    Rate,
    Hours,
    Ready,
    Correction,
    Confirmed,
    Cancel,
    Retry,
    Blocked,
    Unsupported,
    Interrupted,
    Pending,
    Stale,
}
impl Route {
    pub fn target(self) -> Option<usize> {
        match self {
            Self::Units => Some(0),
            Self::Rate => Some(1),
            Self::Hours => Some(2),
            _ => None,
        }
    }
    pub fn question(self) -> bool {
        self.target().is_some() || self == Self::Correction
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub version: u8,
    pub id: String,
    pub category: char,
    pub difficulty: Difficulty,
    pub initial: Fields,
    pub question: Route,
    pub events: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Step(pub Fields, pub Route);
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Provisional,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Authority {
    None,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub version: u8,
    pub id: String,
    pub status: Status,
    pub authority: Authority,
    pub steps: Vec<Step>,
}

pub fn apply(mut before: Fields, updates: Fields) -> Fields {
    for (old, new) in before.iter_mut().zip(updates) {
        if new != Field::Keep {
            *old = new;
        }
    }
    before
}
fn exact(f: Fields) -> bool {
    f.iter().all(|x| matches!(x, Field::Exact(_)))
}
impl Input {
    pub fn multi(&self) -> bool {
        self.events.iter().filter(|s| !s.starts_with('!')).count() >= 2
    }
    pub fn validate(&self, steps: &[Step]) -> Result<()> {
        use Route::*;
        if self.version != 1
            || self.initial.contains(&Field::Keep)
            || self.events.is_empty()
            || self.events.len() != steps.len()
            || !(self.question == None || self.question.question() || self.question == Ready)
            || (matches!(self.question, Ready | Correction) && !exact(self.initial))
            || self
                .question
                .target()
                .is_some_and(|i| matches!(self.initial[i], Field::Exact(_)))
        {
            return Err(format!("{} invalid starting state or step count", self.id));
        }
        let mut fields = self.initial;
        let mut previous = self.question;
        let mut outstanding = false;
        for (i, (event, Step(changes, route))) in self.events.iter().zip(steps).enumerate() {
            let next = apply(fields, *changes);
            let valid = match event.as_str() {
                "!interrupt" => *route == Interrupted,
                "!late" if outstanding && previous != Pending => {
                    outstanding = false;
                    *route == Stale
                }
                s if s.starts_with("!begin ") && !s[7..].trim().is_empty() && !outstanding => {
                    outstanding = true;
                    *route == Pending
                }
                s if !s.starts_with('!') && !s.trim().is_empty() => {
                    !matches!(route, None | Pending | Stale | Interrupted)
                }
                _ => false,
            };
            if !valid
                || event.len() > 2048
                || previous == Confirmed
                || matches!(route, Ready | Confirmed | Correction) && !exact(next)
                || *route == Confirmed && previous != Ready
                || *route == Cancel && next != [Field::Missing; 3]
                || route
                    .target()
                    .is_some_and(|j| matches!(next[j], Field::Exact(_)))
                || matches!(
                    route,
                    Blocked
                        | Unsupported
                        | Interrupted
                        | Pending
                        | Stale
                        | Retry
                        | Confirmed
                        | Correction
                ) && *changes != [Field::Keep; 3]
                || *route != Cancel && changes.contains(&Field::Missing)
            {
                return Err(format!(
                    "{} invalid event or outcome at step {}",
                    self.id,
                    i + 1
                ));
            }
            fields = next;
            if *route != Stale {
                previous = *route;
            }
        }
        if outstanding {
            return Err(format!("{} missing late delivery", self.id));
        }
        Ok(())
    }
}
pub type Cases = BTreeMap<String, (Input, Proposal)>;
pub fn parse(inputs: &str, labels: &str) -> Result<Cases> {
    let mut proposals = BTreeMap::new();
    for line in labels.lines() {
        let p: Proposal = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if proposals.insert(p.id.clone(), p).is_some() {
            return Err("duplicate proposal".into());
        }
    }
    let mut cases = Cases::new();
    for line in inputs.lines() {
        let input: Input = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let id = &input.id;
        if !matches!(input.category, 'A'..='I')
            || id.len() != 3
            || !id.starts_with(input.category)
            || !id[1..].bytes().all(|x| x.is_ascii_digit())
            || cases.contains_key(id)
        {
            return Err(format!("duplicate or invalid ID {id}"));
        }
        let p = proposals
            .remove(id)
            .ok_or_else(|| format!("missing proposal {id}"))?;
        if input.version != p.version {
            return Err(format!("version mismatch {id}"));
        }
        input.validate(&p.steps)?;
        cases.insert(id.clone(), (input, p));
    }
    if cases.is_empty() || !proposals.is_empty() {
        return Err("empty set or orphan labels".into());
    }
    Ok(cases)
}

pub fn audit(cases: &Cases) -> Result<usize> {
    let counts = [15, 10, 10, 15, 15, 10, 10, 10, 5];
    for (cat, count) in ('A'..='I').zip(counts) {
        for n in 1..=count {
            if !cases.contains_key(&format!("{cat}{n:02}")) {
                return Err(format!("missing {cat}{n:02}"));
            }
        }
    }
    let multi = cases.values().filter(|(i, _)| i.multi()).count();
    if cases.len() != 100 || multi < 30 {
        return Err("distribution mismatch".into());
    }
    let normalize = |s: &str| {
        s.to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut seen = std::collections::HashSet::new();
    for row in include_str!("../inputs.txt").lines() {
        seen.insert(normalize(row.split('|').next_back().unwrap()));
    }
    for row in include_str!("../../simulation/transcripts.txt").lines() {
        seen.insert(normalize(row.split('|').next().unwrap()));
    }
    for (input, _) in cases.values() {
        if !seen.insert(normalize(&input.events.join(" "))) {
            return Err(format!("duplicate dialogue {}", input.id));
        }
    }
    Ok(multi)
}
