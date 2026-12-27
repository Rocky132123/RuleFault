# Phase 2 · Factory constraints · 2026-12-27

## Why keep a history?

An order needs 100 units. A worker reports 20 units per hour and three available hours. Someone later changes the time to five hours. Before trusting that change, we need to know who reported it, which version the owner saw and whether the owner confirmed it.

The acceptance test is simple. A proposal alone must leave the original 40-unit shortage visible. Only a fresh decision from the assigned owner can activate five hours. We must still be able to read the original report afterward.

## Follow case 99 through the code

1. In [the integration tests](../../tests/constraints.rs), `open` supplies three definitions to `FactoryCase::new`. IDs 1, 2 and 3 mean demand, rate and time in this example. The code reads the type of each value, so array order and ID numbers have no mathematical meaning.
2. Each input starts at revision 1, pending. Calling `assess` returns `Unconfirmed` with the first missing ID. Confirm each input by reading a fresh `review` and calling `approve` as its simulated owner.
3. The existing `Job::check` in [lib.rs](../../src/lib.rs) multiplies 20 by 3 to get 60. Subtracting 60 from 100 leaves 40. Dividing 100 by 20 and rounding up gives five whole hours. The conflict includes the case ID and three (constraint ID, revision number) pairs in demand, rate, time order.
4. Reporter 20 proposes five hours. The time history now contains revision 1 (three hours, confirmed) and revision 2 (five hours, pending). The calculator still uses three hours. Reporter 20 cannot approve this edit because owner 13 holds that right.
5. Owner 13 confirms revision 2. The first revision is superseded and its approval remains readable. Capacity is exactly 100. The assessment is now `Feasible`.
6. Suppose the rate owner then confirms a correction to 19 per hour. Capacity drops to 95. The reported shortage is five and minimum time is six hours. The conflict points to revisions 1, 2 and 2. Confirming that an input is accurate does not authorize a production plan or change the deadline.

## How Rust represents the rules

[constraints.rs](../../src/constraints.rs) contains the domain model. The module declaration in `src/lib.rs` makes it available to other Rust code. The original CLI and its role simulation remain separate.

- A **struct** groups related data. A small wrapper struct gives each ID its own type. Rust will reject a case ID passed where a stakeholder ID is expected. The caller supplies stable nonzero IDs. Use the case ID together with the constraint ID to identify a rule.
- An **enum** lists alternatives. A `Constraint` carries both a kind and a positive integer. For example, `AvailableHours` and `UnitsPerHour` have different meanings even if both contain 5. `NonZeroU32` rules out zero and unsigned integers rule out negatives. Raw text must be parsed before reaching this API.
- A fixed array holds exactly three histories. Checking each pair for duplicate IDs or kinds guarantees one of each input. Looking up a rule takes at most three comparisons. A database or search index would add complexity for this small model.
- A **vector** is a growable list. Each history has one for revisions and another for approvals. Only the module can append. A shared slice such as `&[Revision]` lets callers read stored entries. Editing a copied value cannot change the stored record. `&mut self` gives a method exclusive access during a write.
- Each revision records its source category, submitter, value and sequence number. A separate approval records the exact review and decision maker. `status` derives pending, confirmed or superseded from those lists. `Option` represents a value that might be absent, such as a revision that never existed.
- A **Result** distinguishes a successful answer from an error. A shortage is a successful calculation with a structured conflict. Missing confirmation is an error because the calculation lacks an accepted input.

## Decisions, failures and recovery

The owner and designated reporter can propose. Only the owner can confirm. Owners can propose their own changes but must still confirm explicitly. Trusted setup assigns these IDs. The program compares numbers supplied by the caller. Anyone who can impersonate an ID could impersonate its owner. No real identity check takes place.

Every successful write increases a case-wide counter. A review captures this counter, the case, the rule and the exact revision. Even a change to another rule can affect a decision, so it invalidates outstanding reviews. Previously confirmed values remain active until replaced. This conservative choice can require extra reviews. It prevents silently accepting an old screen after another write.

| Error | How to respond |
| --- | --- |
| `Zero`, `DuplicateId`, `DuplicateKind`, `WrongKind` | Correct the input or select the matching rule. A time change cannot redefine the rate. |
| `WrongCase`, `UnknownConstraint` | Check both identifiers before loading the right record. |
| `Forbidden` | Route the request to the assigned stakeholder. Never substitute a more powerful caller ID. |
| `StaleReview` | Show the updated case and request a fresh decision. Never retry approval automatically. |
| `AlreadyConfirmed` | Keep the existing approval. An exact replay of an old review instead fails the counter check. |
| `Unconfirmed` | Ask the owner to check the missing input. Never guess a default. |
| `VersionExhausted` | Stop writing. Checked addition prevents a counter wrapping back to an old value. |

Validation happens before writes. Failed operations leave the stored histories and counters unchanged. The calculator multiplies in 64 bits so even two maximum 32-bit inputs fit. It never adjusts constraints automatically.

## Verification on Windows with Rust 1.101.0

- Before editing, `cargo test --quiet` passed all eight foundation tests.
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` both exited with code 0.
- `cargo test` passed 24 tests with zero failures and zero ignored. Three unit tests check value construction and counter overflow. Thirteen integration tests exercise the new public API. All eight original tests in `tests/factory.rs` remain unchanged.
- One integration test checks 360 combinations of demand, rate and hours. It finds the first sufficient whole hour by counting up, independently checking the calculator's division. Expected error cases above are tested as normal results.

## Limits and next milestone

This is one constant-rate line. It cannot evaluate skills, downtime, safety constraints or multiple machines. IDs must be unique across cases by caller convention. History grows in memory and disappears at exit. Source categories are reported metadata with no external verification. There is no durable storage, concurrent transaction protocol, authentication, solver, voice or model integration.

Phase 3 should link a resolution request to the reviewed revisions, model refusal, expiry and escalation, and handle retries without duplicating decisions. Review the identity boundary before enabling real approvals.

## 30-second explanation for judges

A worker reports a 40-unit shortage. We can show the exact numbers that caused it, who submitted them and which versions were confirmed. A five-hour proposal stays pending until its simulated owner checks it. If another number changes during review, the old decision is rejected and the owner must look again.

**Recall question** — Why keep approvals in a separate list? So a later decision can change which value is active while preserving the original report and every earlier approval.
