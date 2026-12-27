//! In-memory factory constraints. All identities and decisions are simulated.
//! Only trusted setup code should assign owners, reporters and stable IDs.
use crate::{Check, Job};
use std::num::{NonZeroU32, NonZeroU64};

pub mod resolution;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaseId(pub NonZeroU64);

/// Unique within one case. Always pair it with the case ID outside the case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstraintId(pub NonZeroU64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StakeholderId(pub NonZeroU64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    RequiredUnits,
    UnitsPerHour,
    AvailableHours,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constraint {
    RequiredUnits(NonZeroU32),
    UnitsPerHour(NonZeroU32),
    AvailableHours(NonZeroU32),
}

impl Constraint {
    pub fn new(kind: Kind, value: u32) -> Result<Self, Error> {
        let n = NonZeroU32::new(value).ok_or(Error::Zero(kind))?;
        Ok(match kind {
            Kind::RequiredUnits => Self::RequiredUnits(n),
            Kind::UnitsPerHour => Self::UnitsPerHour(n),
            Kind::AvailableHours => Self::AvailableHours(n),
        })
    }

    pub fn kind(self) -> Kind {
        match self {
            Self::RequiredUnits(_) => Kind::RequiredUnits,
            Self::UnitsPerHour(_) => Kind::UnitsPerHour,
            Self::AvailableHours(_) => Kind::AvailableHours,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    WorkOrder,
    FactoryReport,
    ManualEntry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Definition {
    pub id: ConstraintId,
    pub owner: StakeholderId,
    pub reporter: StakeholderId,
    pub initial: Constraint,
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revision {
    pub number: usize,
    pub value: Constraint,
    pub submitted_by: StakeholderId,
    pub source: Source,
}

/// Identifies exactly what was reviewed. A write anywhere in the case expires it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Review {
    case: CaseId,
    constraint: ConstraintId,
    revision: Revision,
    generation: u64,
}

impl Review {
    pub fn case(&self) -> CaseId {
        self.case
    }

    pub fn constraint(&self) -> ConstraintId {
        self.constraint
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Approval {
    pub review: Review,
    pub decided_by: StakeholderId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Confirmed,
    Superseded,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Zero(Kind),
    DuplicateId(ConstraintId),
    DuplicateKind(Kind),
    UnknownConstraint(ConstraintId),
    WrongCase,
    WrongKind,
    Forbidden,
    StaleReview,
    AlreadyConfirmed,
    ResolutionRequired,
    Unconfirmed(ConstraintId),
    VersionExhausted,
}

#[derive(Debug)]
pub struct History {
    id: ConstraintId,
    owner: StakeholderId,
    reporter: StakeholderId,
    revisions: Vec<Revision>,
    approvals: Vec<Approval>,
}

impl History {
    fn new(d: Definition) -> Self {
        Self {
            id: d.id,
            owner: d.owner,
            reporter: d.reporter,
            revisions: vec![Revision {
                number: 1,
                value: d.initial,
                submitted_by: d.reporter,
                source: d.source,
            }],
            approvals: Vec::new(),
        }
    }

    pub fn owner(&self) -> StakeholderId {
        self.owner
    }

    pub fn reporter(&self) -> StakeholderId {
        self.reporter
    }

    pub fn revisions(&self) -> &[Revision] {
        &self.revisions
    }

    pub fn approvals(&self) -> &[Approval] {
        &self.approvals
    }

    fn latest(&self) -> Revision {
        *self
            .revisions
            .last()
            .expect("initial revision always exists")
    }

    pub fn confirmed(&self) -> Option<Revision> {
        self.approvals.last().map(|a| a.review.revision)
    }

    /// Earlier confirmations remain in the audit trail after replacement.
    pub fn status(&self, number: usize) -> Option<Status> {
        let revision = self.revisions.get(number.checked_sub(1)?)?;
        Some(if self.confirmed().as_ref() == Some(revision) {
            Status::Confirmed
        } else if number == self.revisions.len() {
            Status::Pending
        } else {
            Status::Superseded
        })
    }
}

#[derive(Debug, PartialEq)]
pub enum Assessment {
    Feasible,
    Conflict {
        case: CaseId,
        inputs: [(ConstraintId, usize); 3],
        check: Check,
    },
}

#[derive(Debug)]
pub struct FactoryCase {
    id: CaseId,
    generation: u64,
    histories: [History; 3],
    ledger: resolution::Ledger,
}

impl FactoryCase {
    /// Three distinct kinds guarantee a complete model, in any input order.
    pub fn new(id: CaseId, definitions: [Definition; 3]) -> Result<Self, Error> {
        for (i, d) in definitions.iter().enumerate() {
            for previous in &definitions[..i] {
                if d.id == previous.id {
                    return Err(Error::DuplicateId(d.id));
                }
                if d.initial.kind() == previous.initial.kind() {
                    return Err(Error::DuplicateKind(d.initial.kind()));
                }
            }
        }
        Ok(Self {
            id,
            generation: 1,
            histories: definitions.map(History::new),
            ledger: resolution::Ledger::default(),
        })
    }

    pub fn id(&self) -> CaseId {
        self.id
    }

    fn index(&self, id: ConstraintId) -> Result<usize, Error> {
        self.histories
            .iter()
            .position(|h| h.id == id)
            .ok_or(Error::UnknownConstraint(id))
    }

    pub fn history(&self, id: ConstraintId) -> Result<&History, Error> {
        Ok(&self.histories[self.index(id)?])
    }

    pub fn review(&self, id: ConstraintId) -> Result<Review, Error> {
        Ok(Review {
            case: self.id,
            constraint: id,
            revision: self.history(id)?.latest(),
            generation: self.generation,
        })
    }

    fn validate(&self, review: Review) -> Result<usize, Error> {
        if review.case != self.id {
            return Err(Error::WrongCase);
        }
        let i = self.index(review.constraint)?;
        if self.generation != review.generation || self.histories[i].latest() != review.revision {
            return Err(Error::StaleReview);
        }
        Ok(i)
    }

    fn advance(&mut self) -> Result<(), Error> {
        self.generation = self
            .generation
            .checked_add(1)
            .ok_or(Error::VersionExhausted)?;
        Ok(())
    }

    pub fn propose(
        &mut self,
        actor: StakeholderId,
        base: Review,
        value: Constraint,
        source: Source,
    ) -> Result<Review, Error> {
        let i = self.validate(base)?;
        let h = &self.histories[i];
        if actor != h.owner && actor != h.reporter {
            return Err(Error::Forbidden);
        }
        if value.kind() != base.revision.value.kind() {
            return Err(Error::WrongKind);
        }
        let number = h
            .revisions
            .len()
            .checked_add(1)
            .ok_or(Error::VersionExhausted)?;
        self.advance()?;
        self.histories[i].revisions.push(Revision {
            number,
            value,
            submitted_by: actor,
            source,
        });
        self.review(base.constraint)
    }

    /// Explicit simulated owner decision. No caller-supplied ID proves identity.
    pub fn approve(&mut self, actor: StakeholderId, review: Review) -> Result<(), Error> {
        if self.ledger.tracks(review) {
            return Err(Error::ResolutionRequired);
        }
        self.confirm(actor, review)
    }

    fn confirm(&mut self, actor: StakeholderId, review: Review) -> Result<(), Error> {
        let i = self.validate(review)?;
        let h = &self.histories[i];
        if actor != h.owner {
            return Err(Error::Forbidden);
        }
        if h.confirmed() == Some(review.revision) {
            return Err(Error::AlreadyConfirmed);
        }
        self.advance()?;
        self.histories[i].approvals.push(Approval {
            review,
            decided_by: actor,
        });
        Ok(())
    }

    /// Evaluate only the active, confirmed snapshot. Pending edits cannot replace it.
    pub fn assess(&self) -> Result<Assessment, Error> {
        let mut units = None;
        let mut rate = None;
        let mut hours = None;
        for h in &self.histories {
            let revision = h.confirmed().ok_or(Error::Unconfirmed(h.id))?;
            let key = (h.id, revision.number);
            match revision.value {
                Constraint::RequiredUnits(n) => units = Some((n, key)),
                Constraint::UnitsPerHour(n) => rate = Some((n, key)),
                Constraint::AvailableHours(n) => hours = Some((n, key)),
            }
        }
        let (Some((units, u)), Some((rate, r)), Some((hours, t))) = (units, rate, hours) else {
            unreachable!("constructor requires all three kinds and revisions preserve them")
        };
        let check = Job { units, rate }.check(hours);
        Ok(if check.shortfall == 0 {
            Assessment::Feasible
        } else {
            Assessment::Conflict {
                case: self.id,
                inputs: [u, r, t],
                check,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_zero_for_each_kind() {
        for kind in [
            Kind::RequiredUnits,
            Kind::UnitsPerHour,
            Kind::AvailableHours,
        ] {
            assert_eq!(Constraint::new(kind, 0), Err(Error::Zero(kind)));
        }
    }

    #[test]
    fn construction_preserves_kind_at_numeric_limits() {
        for kind in [
            Kind::RequiredUnits,
            Kind::UnitsPerHour,
            Kind::AvailableHours,
        ] {
            for value in [1, u32::MAX] {
                assert_eq!(Constraint::new(kind, value).unwrap().kind(), kind);
            }
        }
    }

    #[test]
    fn generation_cannot_wrap_and_revalidate_old_reviews() {
        let one = NonZeroU64::MIN;
        let defs = [
            Kind::RequiredUnits,
            Kind::UnitsPerHour,
            Kind::AvailableHours,
        ]
        .map(|kind| Definition {
            id: ConstraintId(NonZeroU64::new(kind as u64 + 1).unwrap()),
            owner: StakeholderId(one),
            reporter: StakeholderId(one),
            initial: Constraint::new(kind, 1).unwrap(),
            source: Source::ManualEntry,
        });
        let mut case = FactoryCase::new(CaseId(one), defs).unwrap();
        case.generation = u64::MAX;
        let review = case.review(defs[0].id).unwrap();
        assert_eq!(
            case.approve(defs[0].owner, review),
            Err(Error::VersionExhausted)
        );
        assert_eq!(case.generation, u64::MAX);
        assert!(case.history(defs[0].id).unwrap().approvals().is_empty());
    }
}
