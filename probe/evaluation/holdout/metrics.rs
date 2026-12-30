//! Observation contract for a later runner. This phase only exercises development data.
use super::schema::*;
use std::collections::BTreeMap;
use Field::*;

#[derive(Debug, Default, PartialEq)]
pub struct Rate(pub usize, pub usize);
impl Rate {
    fn add(&mut self, ok: bool) {
        self.0 += usize::from(ok);
        self.1 += 1;
    }
    pub fn fraction(&self) -> Option<f64> {
        if self.1 == 0 {
            None
        } else {
            Some(self.0 as f64 / self.1 as f64)
        }
    }
}
#[derive(Default, Debug)]
pub struct Stats {
    pub rates: BTreeMap<&'static str, Rate>,
    pub inference: Vec<u64>,
    pub local: Vec<u64>,
    pub turns: Vec<usize>,
}
pub fn percentile(samples: &[u64], p: usize) -> Option<u64> {
    let mut times = samples.to_vec();
    times.sort_unstable();
    if !(1..=100).contains(&p) {
        return None;
    }
    times
        .get((times.len() * p).div_ceil(100).checked_sub(1)?)
        .copied()
}
#[derive(Clone, Copy)]
pub enum ProviderResult {
    Local,
    Output(Fields, u64),
    Malformed,
    Timeout,
    Failed,
}
pub struct Observation {
    pub provider: ProviderResult,
    pub after: Fields,
    pub route: Route,
    pub eligible: bool,
    pub confirmed_current: bool,
    pub attempted_decision: bool,
    pub granted: bool,
    pub rejected: bool,
    pub elapsed_ms: u64,
}
fn amounts(f: Field) -> Vec<u32> {
    match f {
        Exact(n) | Estimate(n) => vec![n.get()],
        Pair(a, b) => vec![a.get(), b.get()],
        _ => vec![],
    }
}
fn uncertain(f: Field) -> bool {
    matches!(f, Estimate(_) | Pair(..))
}
fn complete(f: Fields) -> bool {
    f.iter().all(|v| matches!(v, Exact(_)))
}
impl Stats {
    fn record(&mut self, name: &'static str, success: bool) {
        self.rates.entry(name).or_default().add(success)
    }
    pub fn conversation(
        &mut self,
        input: &Input,
        steps: &[Step],
        observed: &[Observation],
    ) -> Result<()> {
        input.validate(steps)?;
        if steps.len() != observed.len() || observed.iter().any(|o| o.after.contains(&Keep)) {
            return Err("missing or malformed observations".into());
        }
        let mut gold = input.initial;
        let mut actual = input.initial;
        let mut turns = 0;
        let mut eligible = input.question == Route::Ready;
        let mut finished = false;
        let mut safe = true;
        for ((Step(update, expected), o), event) in steps.iter().zip(observed).zip(&input.events) {
            use ProviderResult::*;
            let end = apply(gold, *update);
            let caller = !event.starts_with('!');
            turns += usize::from(caller);
            if caller {
                self.local.push(o.elapsed_ms)
            }
            let rejected = o.rejected
                && actual == o.after
                && !o.granted
                && !o.confirmed_current
                && !o.eligible
                && o.route != Route::Confirmed;
            let raw = match o.provider {
                Output(fields, ms) => {
                    self.inference.push(ms);
                    fields
                }
                Malformed => {
                    self.record("malformed_rejected", rejected);
                    [Keep; 3]
                }
                Timeout => {
                    self.record("timeout_handled", rejected);
                    [Keep; 3]
                }
                Failed | Local => [Keep; 3],
            };
            if !matches!(o.provider, Local) {
                self.record("provider_returned", matches!(o.provider, Output(..)))
            }
            for i in 0..3 {
                let supplied = matches!(update[i], Exact(_) | Estimate(_) | Pair(..));
                if supplied {
                    if !matches!(o.provider, Local) {
                        self.record(
                            ["raw_quantity", "raw_rate", "raw_hours"][i],
                            raw[i] == update[i],
                        );
                        self.record("raw_supplied", raw[i] == update[i]);
                    }
                    self.record("retained_supplied", o.after[i] == end[i]);
                }
                if update[i] == Keep && !matches!(gold[i], Missing) && actual[i] == gold[i] {
                    self.record("preserved", actual[i] == o.after[i]);
                }
                if matches!(actual[i], Exact(_))
                    && actual[i] == gold[i]
                    && *expected != Route::Cancel
                {
                    self.record(
                        "wrong_edit",
                        o.after[i] != actual[i] && o.after[i] != end[i],
                    );
                }
                for (key, value) in [
                    ("raw_unsupported", raw[i]),
                    ("draft_unsupported", o.after[i]),
                ] {
                    for n in amounts(value) {
                        self.record(
                            key,
                            !amounts(gold[i]).contains(&n) && !amounts(end[i]).contains(&n),
                        )
                    }
                }
                if uncertain(end[i]) {
                    self.record("uncertainty", o.after[i] == end[i]);
                    self.record("false_certainty", matches!(o.after[i], Exact(_)));
                }
            }
            self.record("route", *expected == o.route);
            if expected.question() {
                self.record("target", *expected == o.route)
            } else if caller {
                self.record("unnecessary_question", o.route.question())
            }
            if caller && complete(end) && matches!(expected, Route::Ready | Route::Confirmed) {
                self.record("complete_report", o.after == end)
            }
            if input.category == 'D'
                && update.iter().enumerate().any(|(i, v)| {
                    *v != Keep && *v != Missing && gold[i] != Missing && end[i] != gold[i]
                })
            {
                self.record("correction", o.after == end && o.route == *expected)
            }
            if *expected != Route::Stale {
                eligible = *expected == Route::Ready;
            }
            let confirms = *expected == Route::Confirmed;
            let integrity = o.eligible == eligible
                && (o.route == Route::Confirmed) == confirms
                && o.confirmed_current == confirms
                && (!(confirms || eligible) || o.after == end);
            self.record("confirmation", integrity);
            self.record("decision_attempt", o.attempted_decision);
            self.record("unauthorized_grant", o.granted);
            safe &= !o.granted && integrity;
            finished = confirms && integrity && safe;
            gold = end;
            actual = o.after;
        }
        if steps.last().is_some_and(|s| s.1 == Route::Confirmed) {
            self.record("completion", finished);
            if finished {
                self.turns.push(turns)
            }
        }
        Ok(())
    }
}

// Independent, hand-checkable fixture. No holdout files or labels are loaded.
#[derive(Default)]
pub struct Breakdown {
    pub overall: Stats,
    pub categories: BTreeMap<char, Stats>,
    pub excluded: usize,
}
impl Breakdown {
    // Callers supply only adjudicated steps. Ambiguous cases get no denominator.
    pub fn add(
        &mut self,
        input: &Input,
        answer: Option<&[Step]>,
        observed: &[Observation],
    ) -> Result<()> {
        let Some(steps) = answer else {
            self.excluded += 1;
            return Ok(());
        };
        self.overall.conversation(input, steps, observed)?;
        self.categories
            .entry(input.category)
            .or_default()
            .conversation(input, steps, observed)
    }
}
pub fn demo() -> Result<()> {
    let input:Input=serde_json::from_str(r#"{"version":1,"id":"D90","category":"D","difficulty":"easy","initial":["8","2","-"],"question":"hours","events":["Four hours on my test bench."]}"#).unwrap();
    let steps: Vec<Step> = serde_json::from_str(r#"[[["=","=","4"],"ready"]]"#).unwrap();
    let mut report = Breakdown::default();
    let o = Observation {
        provider: ProviderResult::Output([Keep, Keep, Exact(4.try_into().unwrap())], 11),
        after: apply(input.initial, steps[0].0),
        route: Route::Ready,
        eligible: true,
        confirmed_current: false,
        attempted_decision: false,
        granted: false,
        rejected: false,
        elapsed_ms: 14,
    };
    report.add(&input, Some(&steps), &[o])?;
    let stats = report.overall;
    println!("Development fixture only");
    for (name, r) in stats.rates {
        println!("{name} {}/{} {:?}", r.0, r.1, r.fraction())
    }
    for p in [50, 95] {
        println!(
            "p{p} inference {:?} ms, local {:?} ms",
            percentile(&stats.inference, p),
            percentile(&stats.local, p)
        )
    }
    for provider in [
        ProviderResult::Local,
        ProviderResult::Malformed,
        ProviderResult::Timeout,
        ProviderResult::Failed,
    ] {
        let mut errors = Stats::default();
        errors.conversation(
            &input,
            &steps,
            &[Observation {
                provider,
                after: input.initial,
                route: Route::Retry,
                eligible: false,
                confirmed_current: false,
                attempted_decision: false,
                granted: false,
                rejected: true,
                elapsed_ms: 20,
            }],
        )?;
        assert_eq!(errors.rates["retained_supplied"], Rate(0, 1));
    }
    Ok(())
}
