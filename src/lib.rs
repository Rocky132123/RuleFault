//! RuleFault checks a single constant-rate production line.
pub mod constraints;

use std::num::NonZeroU32 as Positive;

#[derive(Clone, Copy, Debug)]
pub struct Job {
    pub units: Positive,
    pub rate: Positive,
}

#[derive(Debug, PartialEq)]
pub struct Check {
    pub shortfall: u64,
    pub minimum_hours: u32,
}

impl Job {
    pub fn check(self, hours: Positive) -> Check {
        let capacity = u64::from(self.rate.get()) * u64::from(hours.get());
        Check {
            shortfall: u64::from(self.units.get()).saturating_sub(capacity),
            minimum_hours: self.units.get().div_ceil(self.rate.get()),
        }
    }
}

// CommonGround receives a role from a trusted caller. Authentication is external.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Role {
    Worker,
    Supervisor,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum State {
    Feasible,
    Blocked,
    Pending(Positive),
    Approved(Positive),
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    WrongState,
    Forbidden,
    Infeasible(Check),
}

pub struct Case {
    job: Job,
    state: State,
}

impl Case {
    pub fn open(job: Job, hours: Positive) -> Self {
        let state = if job.check(hours).shortfall == 0 {
            State::Feasible
        } else {
            State::Blocked
        };
        Self { job, state }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn propose(&mut self, hours: Positive) -> Result<Role, Failure> {
        if self.state != State::Blocked {
            return Err(Failure::WrongState);
        }
        let check = self.job.check(hours);
        if check.shortfall > 0 {
            return Err(Failure::Infeasible(check));
        }
        self.state = State::Pending(hours);
        Ok(Role::Supervisor)
    }

    pub fn decide(&mut self, actor: Role, accept: bool) -> Result<(), Failure> {
        if actor != Role::Supervisor {
            return Err(Failure::Forbidden);
        }
        let State::Pending(hours) = self.state else {
            return Err(Failure::WrongState);
        };
        let check = self.job.check(hours);
        if check.shortfall > 0 {
            return Err(Failure::Infeasible(check));
        }
        self.state = if accept {
            State::Approved(hours)
        } else {
            State::Blocked
        };
        Ok(())
    }
}
