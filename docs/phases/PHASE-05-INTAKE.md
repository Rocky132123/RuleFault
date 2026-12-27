# Phase 5 · Offline factory report intake · 2026-12-27

The [Phase 4 simulation](PHASE-04-OFFLINE.md) began with three confirmed values. Can a worker supply them from a transcript, correct a mistake and still leave every input pending owner review?

## Walkthrough

Run `cargo run --offline --locked --manifest-path probe/Cargo.toml --example simulate` from the repository root with cached dependencies.

1. The [example](../../probe/examples/simulate.rs) sends setup and a final prompt saying “report 100 units at 20 units per hour for three hours”.
2. [Intake::receive](../../probe/simulation/intake.rs) reads back all three values. A replacement report replaces the whole draft. “Confirm 100 units at 20 units per hour for 3 hours” matches numerically and finishes this intake once.
3. The example calls `Report::open`. All three revisions have source `FactoryReport`. The simulation assigns case 1, reporter 20 and owners 11 through 13 independently of message metadata. Assessment still fails until the script supplies three separate owner decisions.
4. The existing relay session reports a shortage of 40 units. Four hours falls short. Five hours reaches owner review after a separate confirmation. Saying “approve” leaves the request pending. The scripted owner decides once and a retry adds no event.

## Input boundaries

The [shared channel](../../probe/simulation/mod.rs) ignores partial prompts and consumes the draft on each final turn. An interrupt, cancellation, malformed final prompt, mismatch or session reset invalidates it. Repeat the complete report to recover. No fields carry over from an earlier attempt.

The parser accepts positive 32-bit decimal integers or English words one through twelve in the exact phrase shown above. This makes unit checks reproducible but excludes ordinary paraphrases. Extra instructions, unknown units, fractions and alternatives such as “20 or 30” fail. The tests cover specific injected strings. They provide no evidence about a model's behavior.

## Verification

On Windows with Rust 1.101.0, the [49-test baseline](OFFLINE-RESULTS-2026-12-27.md) passed again. The initial filtered PowerShell invocation exited 1 despite passing test summaries. Running the launcher directly returned 0. After implementation, `.\check-offline.cmd --workspace-tools` exited 0. Both crates passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Both examples completed successfully.

| Suite | Passed | Failed | Ignored |
| --- | ---: | ---: | ---: |
| Domain | 37 | 0 | 0 |
| Probe | 4 | 0 | 0 |
| Simulation | 13 | 0 | 0 |

Five new [integration tests](../../probe/tests/simulation.rs) check transcript authority and replay, replacement values, mismatches in each field, malformed or injected messages and session boundaries. Changing the report to 81 units at 10 per hour for six hours produced a shortage of 21 and a minimum of nine hours.

## Limits and next step

This is one synthetic case in memory. Intake and resolution use separate scripted sessions. There is no cross-session deduplication of reports, authentication, model call or live speech test. Next, ask for a specific missing field and repeat the complete read-back before accepting a correction. The [live probe](PHASE-04-RELAY-PROBE.md) remains isolated pending credit approval after January 4, 2027.

## Judge walkthrough

A worker repeats the order, speed and time to catch transcription mistakes. The assigned owners check those numbers. RuleFault shows the shortfall and CommonGround routes the proposed fix for a separate decision.

**Recall question** — Why can the worker confirm the read-back but still get no assessment? The repeat checks what was heard. Each input still needs its owner's confirmation.

## Follow-up · 2026-12-27 · Design and evidence

**Status** — Phase 5 is open. The offline example passes its acceptance test when only a matching repeat produces a report, the three inputs stay unconfirmed until separate owner decisions, and a correction changes the calculation. A misheard rate can change the minimum time, so the caller needs a chance to correct it before anyone reviews the numbers.

### Programming guide

- In [intake.rs](../../probe/simulation/intake.rs), the Rust struct `Report` groups three named values. Each is a `NonZeroU32`, an integer from 1 through 4,294,967,295. `Report::parse` uses pattern matching to check the word order and unit labels before converting the numbers.
- `Intake` stores an `Option<Report>`. This means the session has either one draft or none. [Channel::turn](../../probe/simulation/mod.rs) uses `take()` to remove the draft as it hands it to the next final turn. A failed repeat cannot reuse that draft later.
- An enum lists possible outcomes. `Outcome::Say` carries a reply and `Outcome::Reported` carries the matched values. `Report::open` converts those values to three definitions for [FactoryCase](../../src/constraints.rs). Only the separate demo helper `simulate_owners` supplies the initial scripted decisions.

### Alternatives and trade-offs

Keeping the fixed inputs would make the demo shorter but hide transcription mistakes. Asking for just one correction would reduce repetition but requires tracking which earlier fields are still valid. Repeating the full report keeps that rule simple. A language model could accept more phrasing, but would require independent validation and tests for ambiguous output.

### Performance and troubleshooting

In one post-change Windows run, Cargo reported 0.02 seconds for the four probe tests and 0.02 seconds for the 13 simulation tests. These are elapsed times for whole test binaries, including local socket tests. They cannot establish parser speed or call latency. The earlier filtered command's exit code remains unexplained. The direct runner provided an independent exit code and complete test output.

### Evidence for the [Twilio judging criteria](https://twilio.devpost.com/)

| Criterion | Evidence and remaining gap |
| --- | --- |
| Technological Implementation | Synthetic messages reach a typed case and a decision workflow. Model integration, provider timing and live interruptions remain unverified. |
| Design | Tests exercise corrections and interrupted read-backs. A caller still needs to try the wording over a phone. |
| Potential Impact | The example quantifies a worker's shortage. No factory has measured time saved. |
| Innovation/Idea | The example links the reported quantities to versioned owner review. It does not establish originality relative to other entries. |
| Presentation | The script gives judges a reproducible walkthrough. A recorded end-to-end call remains pending. |

The project now records decisions and evidence during each milestone using the [phase template](../template.md). A shared checklist makes omissions visible earlier than a retrospective write-up. This documentation change affects no runtime code.

## Targeted clarification · 2026-12-27

**Problem and acceptance test.** Repeating an entire order to fix one uncertain rate introduces another opportunity to mishear the order or time. Given “report 100 units at 19 or 20 units per hour for three hours”, ask only for the rate. Keep 100 and three through interruptions. After a correction, reject earlier confirmations even if the values change back. A matched report must still require three independent stakeholder decisions.

### What changed and how to try it

Run the [updated simulation](../../probe/examples/simulate.rs) with the command in the original walkthrough. This follow-up replaces the earlier full-report retry rule.

1. The example above produces “What is the rate in units per hour?” Answer “19 units per hour”. The simulator reads back all three fields as report 1.
2. Say “correct 20 units per hour”. Only the rate changes. The simulator reads back report 2. Say “confirm report 2”. An exact repeat of all values is also accepted on the first read-back only.
3. An interruption or incorrect confirmation consumes the chance to confirm. Say “repeat” to hear a new numbered read-back. During clarification, “repeat” asks the next unresolved question. Cancellation, connection errors and setup resets clear the fields. A new valid “report” starts over.
4. The case opens with three pending inputs. The example separately simulates the three owner decisions before calculating the 40-unit shortage. The later five-hour request still requires a separate decision.

### Code guide and design choices

In [intake.rs](../../probe/simulation/intake.rs), `Draft::parse` checks whole clauses. `quantity` distinguishes a rejected phrase from an unresolved number and a known positive number. Rust's nested `Option` represents these three possibilities. For example, “maybe 20” leaves a gap while “20 and approve” fails parsing. A missing clause can be omitted or replaced with “unknown”. Supplied numbers in a report need unit labels.

`Draft::question` checks order, rate and hours in that order. A bare number answers the first gap. A labeled answer can fill a different gap. `Draft::update` requires “correct” and a unit label to change a known value. An uncertain correction reopens only that question. The draft holds caller answers, which have no power to change confirmed stakeholder records.

`Intake::receive` keeps the draft separate from the one-use read-back consumed by [Channel::turn](../../probe/simulation/mod.rs). A counter gives each complete read-back a new number. Checked addition prevents wraparound. Comparing values alone could accept an old confirmation after a change from three to four hours and back to three. Numbering costs an extra spoken identifier but distinguishes those versions. Keeping the whole draft through a disconnect would require reliable session identity, so only an interruption preserves it.

### Review, limits and judging

Review found that “at unknown” previously discarded the useful parts of a new report because the rate label was absent. The `missing` helper now accepts an explicit gap without guessing the units of a supplied number. The [regression suite](../../probe/tests/simulation.rs) checks both behaviors for each field.

The grammar recognizes fixed phrases, including “maybe”, “about”, “around” and two numbers separated by “or”. It cannot infer uncertainty from tone. A bare answer assumes ordered delivery. Read-back numbers are local to one intake object and provide no identity or cross-session replay protection. Next, evaluate more transcript variations offline before enabling any model adapter. Live calls and authentication remain pending.

For the [judging criteria](https://twilio.devpost.com/), the tests demonstrate technical implementation and the demo shows recovery from a misheard value by design. The potential benefit for a worker is fewer repeated numbers. The distinctive feature is separating speech repair from versioned owner decisions. These are presentation examples, with no measured workplace benefit or live call evidence yet.

**30-second walkthrough** — A worker knows the order and time but gives two possible rates. The assistant asks just for the rate. When the worker corrects it, the old confirmation expires. Each owner still checks the final numbers before the system explains the shortage.

**Recall question** — What survives an interruption? The known quantities survive. The right to confirm the interrupted read-back expires.

### Clarification verification

On Windows with Rust 1.101.0, ran `cargo fmt --manifest-path probe/Cargo.toml` and `.\check-offline.cmd --workspace-tools`. Both crates passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Both examples passed. The first run passed 62 tests. After the whole-clause fix the runner exited 0 with 63 passed, 0 failed, 0 ignored and 0 filtered out. No compiler, lint or test errors occurred.

| Final local run | Passed | Cargo elapsed seconds per test binary |
| --- | ---: | ---: |
| Domain unit / schema / foundation / resolution | 3 / 13 / 8 / 13 | 0.00 each |
| Probe | 4 | 0.02 |
| Simulation | 22 | 0.02 |

These are rounded durations from one run, including loopback tests. They do not measure speech or provider latency. Nine new tests cover all eight field-presence combinations, 45 uncertainty and numeric cases, placeholders, interruptions, stale replies, corrections, authority, resets and malformed events. The offline clarification milestone passed. Phase 5 remains open.

The initial remote branch check reported `Failed to connect to github.com port 443 after 362 ms: Could not connect to server`. Retrying with approved network access verified the remote main branch.

## Delivery workflow · 2026-12-27

**Problem and acceptance test.** A tested change can remain local if publication waits for another prompt. For this documentation milestone, verify that [PR #2](https://github.com/Rocky132123/RuleFault/pull/2) points to the reviewed commit on `feature/offline-report-intake` and remains open.

The [engineering guide](../../AGENTS.md#automatic-feature-branch-delivery) and [template](../template.md) now direct Codex to test, document and publish each milestone. Staging selects the changes for a commit. The commit hash identifies the saved snapshot and its history. A normal push updates the remote branch and its existing PR. The final delivery report can then link to that exact commit.

This approach lets Codex check authorship and exclude unrelated edits before publishing. A Git hook could run outside a Codex session but would require installation and could publish unrelated local work. These instructions apply to sessions that read them. They add no background service, Rust functions or data structures. For judging, the linked evidence helps reviewers reproduce the technical demonstration. It adds no new voice capability.

**Verification.** On Windows, `.\check-offline.cmd --workspace-tools` exited 0. Both crates passed formatting, Clippy, locked tests and both examples. All 63 tests passed with zero failed or ignored. In this run Cargo reported 0.00 seconds for each domain test binary, 0.01 seconds for the probe and 0.02 seconds for simulation. No test errors occurred. These durations measure local tests only. Phase 5 remains open for model integration.

## Offline model gateway · 2026-12-27

The [gateway study](PHASE-05-GATEWAY.md) builds on this intake. Its acceptance test is a natural-language report followed by an estimate, a precise answer and a caller confirmation. No model response may confirm a report or act on an owner's behalf.
