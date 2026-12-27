# Phase 5 · Offline model gateway · 2026-12-27

## Problem and acceptance test

The fixed grammar misses ordinary phrases such as “a hundred parts today”. A provider can interpret a transcript but may return a guess, malformed data or an instruction. Check every candidate in Rust. Keep an estimated three hours out of the confirmed report until the caller gives a precise answer. Reject stale replies and leave every owner decision outside the provider.

This milestone depends on `feature/offline-report-intake` at `af01cdf` in [PR #2](https://github.com/Rocky132123/RuleFault/pull/2). The dependent branch `feature/offline-model-gateway` targets that feature branch so the gateway can be reviewed separately.

## Walkthrough

From the repository root, run `cargo run --offline --locked --manifest-path probe/Cargo.toml --example simulate`. The [example](../../probe/examples/simulate.rs) runs the original grammar first and the scripted provider second.

| Worker says | What Rust does |
| --- | --- |
| We need a hundred parts today, but the machine only does twenty an hour. | Keeps 100 units and 20 units per hour. Asks how many hours are available. |
| Around three hours. | Retains the two earlier values. Asks whether three is exact or estimated. |
| Three hours exactly. | Reads back the complete report with its confirmation number. |
| Confirm report 1. | Opens the report with three unconfirmed constraints. The model never receives the confirmation. |

Only after the scripted owners confirm each constraint does the calculator find a shortage of 40 units. Five hours would close it. Saying “approve” leaves the change pending. A separate simulated owner accepts the change. A duplicate decision adds no event. Feasibility grants no operational permission.

## How the pieces fit

1. [Gateway::turn](../../probe/simulation/gateway.rs) handles final text. A Rust trait is a contract for interchangeable implementations. Passing a `Provider` as an argument lets the same workflow use a mock today and a different adapter later. The adapter gets the transcript and a copy of the three readings. It has no case, owner ID or decision function.
2. [Mock::extract](../../probe/simulation/mock.rs) looks up the exact phrase in [mock.txt](../../probe/simulation/mock.txt). Unknown phrases return `Unavailable`. The mock does no language inference. An asynchronous function can yield while waiting. Tokio limits how long a yielding provider can wait. A deliberately pending response tests that timeout.
3. `Candidate::decode` parses a JSON array with exactly four positions. The first is the intent. The others are order, rate and time. Each supplied field repeats its unit, so swapping positions fails validation. The first turn above uses this reply.

   ```json
   ["report", ["units", "exact", [100]], ["units/hour", "exact", [20]], null]
   ```

4. `Reading` is an enum, a closed set of options. A null slot means no update. Exact and estimated readings each carry one positive 32-bit integer. A conflict carries two distinct values. A clarification uses one `ask` field with an empty list. The only accepted intents are `report`, `correct`, `clarify` and `unsupported`. A correction must name one previously supplied field. A normal report cannot replace a known exact value with a different one.
5. `Gateway::finish` checks a copy of the readings before replacing the draft. If any field fails, none of the suggested changes take effect. Rust builds all questions from validated numbers and fixed labels. Only exact fields reach the [existing Intake::read_back](../../probe/simulation/intake.rs). Caller confirmation follows the original parser, including its first-read-back full-repeat option.
6. For concurrent delivery, split the work into `begin`, `Request::run` and `finish`. An `Arc` lets the request and gateway share one locally allocated ticket. Pointer equality checks whether the reply belongs to the currently pending turn. The provider cannot assign the ticket. Completion consumes it. A newer turn, interruption or reset invalidates it. Interruption retains known values. Reset clears them while keeping the read-back counter. A newly created gateway has no durable history.

## Choices and trade-offs

The existing Tokio and serde_json dependencies support timeouts and strict tuple decoding. No SDK, new crate, database or server was needed. A fixed tuple is less self-describing than a JSON object, but its length and repeated unit labels reject unexpected authority fields and misplaced numbers. A future adapter must translate its native format into this contract. A hosted provider would exercise real inference but would introduce cost and a data transfer before validation had been tested.

The gateway is compiled only for the simulator and tests. The production-style probe still has a fixed response. The Rust domain stays independent of networking and provider libraries.

## Verification

On Windows with Rust 1.101.0, the baseline at `af01cdf` passed 63 tests and its [push workflow](https://github.com/Rocky132123/RuleFault/actions/runs/52099363486) succeeded. Ran `cargo fmt --manifest-path probe/Cargo.toml` and `.\check-offline.cmd --workspace-tools`. The launcher exited 0. Both crates passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, locked tests and their examples. No compilation, lint or test failures occurred.

| Final local run | Passed | Elapsed seconds per test binary |
| --- | ---: | ---: |
| Domain unit / schema / foundation / resolution | 3 / 13 / 8 / 13 | 0.00 / 0.00 / 0.01 / 0.00 |
| Probe | 4 | 0.02 |
| Simulation including nine new gateway tests | 31 | 0.05 |

Total 72 passed, 0 failed, 0 ignored and 0 filtered out. Cargo rounds the displayed times. To run only the [evaluation](../../probe/tests/simulation/gateway.rs), use the command below.

```sh
cargo test --offline --locked --manifest-path probe/Cargo.toml --test simulation transcript_evaluation -- --nocapture
```

The [43 expected scenarios](../../probe/simulation/transcripts.txt) are separate from the mock reply file. Each line contains a unique phrase, three expected exact values or dashes for unresolved fields, and a response category. Each starts fresh except the three corrections, which start at 100, 20 and 3. The test checks every slot, including absent values, then checks the response or error. Only the seven complete cases may open after caller confirmation.

| Check | Observed |
| --- | --- |
| Expected state across 43 rows | 129/129 field positions matched. Of 35 exact values, 29 came from the current reply and six carried over during corrections. |
| Clarification | 15/15 expected questions, including estimates, conflicts and direct requests for clarification |
| Invalid provider output | 15/15 rejected, including an extra owner field, invalid numbers, wrong units and forbidden intents |
| Other non-report outcomes | Three blocked instructions, one unsupported request, one timeout and one unavailable provider matched expectations |
| Caller confirmation and authority | Zero automatic reports. Seven of seven complete reports opened only on confirmation. All seven were unconfirmed with no resolution events. The other 36 could not be confirmed. |

One standalone debug run measured 1,546 microseconds total across 42 non-timeout turns with Rust's monotonic `Instant` clock. The timer covers mock lookup or input rejection, parsing and response construction. It excludes setup, follow-up confirmations and the intentionally stalled provider. This measures local code only. The results establish fixture agreement, not model accuracy or phone latency.

## Troubleshooting and open work

If a reply is invalid or unavailable, the last known fields survive but the old confirmation expires. Ask for a repeat or a corrected answer. A stale response must be discarded without disturbing the current request. Review caught a setup-order risk during development. Initializing the intake at gateway creation keeps setup from clearing the draft on first confirmation. The end-to-end test exercises this path.

Local input checks block selected instruction words. They can miss paraphrases or reject benign wording. The stronger boundary is the restricted output type and separate caller and owner actions. A plausible invented number can still pass structural validation. The mock cannot test hallucination, real speech, tone or statistical accuracy. Timeouts require a cooperative asynchronous adapter. Real adapters must cap response bytes during download and avoid logging transcripts. Current checks limit decoded input and reply strings to 2,048 bytes. There is no persistent replay protection or real authentication.

Phase 5 remains open. Next, freeze a separate evaluation set with unseen paraphrases, then compare a local model against those labels. Keep any paid API or live trial on hold pending authorization and verified credits. Twilio credit review remains pending after January 4, 2027.

## Judging and recall

| [Judging criterion](https://twilio.devpost.com/) | What a judge can inspect |
| --- | --- |
| Technological Implementation | Swap the provider and replay malformed or delayed responses. Real inference and live Twilio timing remain open. |
| Design | Listen to the wording in the script. The worker only has to resolve the uncertain time. A live usability test is pending. |
| Potential Impact | The example quantifies a 40-unit gap before a change is requested. No factory savings have been measured. |
| Innovation/Idea | A conversational correction leads to a numbered read-back and versioned stakeholder review. |
| Presentation | The two paths demonstrate the same outcome. A live end-to-end recording is still required. |

**30-second explanation.** A worker gives two numbers and estimates a third. Rust asks for the precise time and reads the report back. Once the assigned owners check the inputs, the calculator explains the shortage. The assistant can request more time, but only the responsible owner can decide.

**Why use both a ticket and a report number?** The ticket ties a provider reply to a pending request. The report number ties a caller's confirmation to what they heard.

**Can a perfectly formatted answer still be wrong?** Yes. Validation checks units, types and allowed actions. The caller and owners must still check factual accuracy.
