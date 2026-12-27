# Phase 3 · CommonGround resolution decisions · 2026-12-27

## Problem and acceptance test

A line can make 20 units per hour. In three hours it can deliver 60 of 100 units. A reporter suggests five hours. That fixes the arithmetic. Who can confirm the change, and what happens if an old answer arrives twice?

Run `cargo run --locked --example resolution` from the project root. [The demo](../../examples/resolution.rs) creates a fresh simulated case for each outcome. It checks every retry against the first response and counts the events to catch duplicates.

## Follow a proposal

1. The three confirmed inputs are at revision 1. `FactoryCase::propose` records five hours as time revision 2. The active plan still has three hours.
2. `submit_resolution` requires a confirmed shortage and an unconfirmed hours revision that meets the minimum. It copies the three baseline IDs and revision numbers, the proposed review, the hours owner and the time window. The review includes the case ID and case generation. A later write to any input invalidates that review.
3. Round 0 starts at second 0. With a ten-second window, only the assigned owner can decide before second 10. Approval confirms the revised hours once. Rejection keeps the prior hours. Both close this proposal.
4. At exactly second 10, owner decisions are too late. The application can submit `Expire`. CommonGround records expiry and opens a reminder round for the same owner. The next window starts when expiry is processed. After two reminders, expiry closes the proposal as `Unresolved`. The engine sends no notifications and never transfers decision rights.
5. To try again after a terminal outcome, submit a new revision. The old decision stays in the log. Phase 2 still describes rejected hours as unconfirmed. Consult the resolution history for the reason.

A feasible result only compares quantities. Neither the calculation nor the simulated decision grants permission to run equipment, change a shift or bypass safety review.

## Rust design and tradeoffs

- [The resolution module](../../src/constraints/resolution.rs) extends [FactoryCase](../../src/constraints.rs). The case owns one private ledger. This keeps decisions and input changes under the same exclusive `&mut self` borrow. Callers cannot create competing ledgers for that object. The ordinary confirmation method refuses any revision already submitted for resolution, even after rejection.
- `Action`, `State` and `Cause` are enums. Each defines a closed list of choices. A `match` gives approval, rejection and clock expiry different rules. `Result` returns a reason when an operation fails. The `?` operator stops early on error.
- `Round` is a copy of what the decision maker saw. Equality checks the entire round, including deadline and owner. Changing a copied owner or sending an answer from an earlier reminder fails the comparison.
- A `Vec<Event>` stores transitions in order. A shared slice lets another component read them without editing them. Each event records time, round, state and cause. Successful requests store the original outcome, so replaying an expiry can return its original result even after the new round closes.
- Request IDs are nonzero and scoped to a case. Reuse with a different action, actor or round returns `KeyReuse`. An identical committed request returns its receipt before checking current time or state. Failed validation consumes no ID and creates no transition. A retry receipt describes the earlier request. Read the latest event for current state.
- The ledger scans its history for duplicates. Cost grows linearly with the event count. For one in-memory case this avoids keeping a second index consistent. A durable service needs transactional writes and unique request keys across processes.

## Edge cases

| Situation | Result |
| --- | --- |
| Four hours proposed | Insufficient hours. No resolution opens. |
| Reporter or another owner decides | Forbidden. No decision is appended. |
| A new rate arrives during review | Immediate stale-review rejection. Call `sync_resolution` to record when supersession was observed. A replacement submission also does this. |
| A timer fires before the deadline | Too early. Retry at the deadline with the same ID. |
| Time precedes the last transition or deadline addition overflows | The command fails before writing. |
| A new request tries to reopen a closed round | Closed. The older constraint API also blocks direct confirmation of the tracked revision. |

## Verified results

On Windows with Rust 1.101.0, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` exited with code 0. All 33 tests passed, zero failed and zero ignored. This includes 3 unit tests, 13 schema tests, 8 unchanged foundation tests and [9 resolution tests](../../tests/resolution.rs).

The executable demo exited successfully. Its simulated clock produced the following results.

| Path | Observed events | Confirmed arithmetic |
| --- | --- | --- |
| Owner accepts | Pending at 0, approved at 1 | Feasible |
| Owner refuses | Pending at 0, rejected at 1 | Short by 40 |
| No response | Expired at 10, 20 and 30, unresolved at 30 | Short by 40 |

## Offline follow-up · 2026-12-27

The application can call `advance_resolution(now)` with elapsed seconds. It returns an optional latest event. An empty case returns `None`. An input change takes priority over timeout, so a stale proposal closes without sending reminders. A due timer records one expiry and either opens a full reminder window or ends unresolved. Repeating the poll at the same time cannot add events. There is no background thread or external notification.

The ledger remembers the latest poll or transition time and any late owner decision. A rejected late approval cannot be resubmitted with an earlier timestamp. Replaying an already committed request still returns its historical receipt. A pending correction to demand or rate blocks new proposals until confirmed. For example, changing the rate from 20 to 19 makes five hours insufficient for 100 units.

With network access disabled for Cargo, formatting and Clippy passed. All 37 tests passed (3 unit, 13 schema, 8 foundation and 13 resolution). Four additional tests cover empty and terminal cases, timer retries, stale data and clock rollback. The executable simulation again ended approved, rejected and unresolved in its three scenarios.

## Limits and next step

The application supplies time and simulated IDs. There is no scheduler, identity verification, persistence or external operational approval. A real adapter must supply a trusted clock and authenticated identity, restrict timer access and record failed attempts separately. The phase covers one proposed time change at a time. Keep voice separate until a live relay round trip and speech timing have been demonstrated.

## 30-second explanation for judges

A worker suggests a change. The engine checks the numbers and asks the assigned owner to decide on that exact version. Duplicate answers count once. Silence leads to two reminders and then an unresolved case. The event history explains which outcome occurred.

**Recall question** — Why include the round number when the proposed hours stay the same? A late answer to an expired request must never become a decision on a new reminder.
