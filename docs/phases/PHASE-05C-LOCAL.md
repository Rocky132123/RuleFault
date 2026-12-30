# Phase 5C · Local inference and independent evaluation · 2026-12-27

## Problem and acceptance test

The previous mock looked up phrases. Can an installed model extract new reports, understand short replies and stay outside the approval path? Freeze separate input and answer files before running the model. Measure predictions before and after Rust validation. Reject stale work, keep the 72 existing tests and leave calls disabled.

This branch depends on [PR #3](https://github.com/Rocky132123/RuleFault/pull/3) at `9c725ac`. Its PR targets `feature/offline-model-gateway`.

## Discovery

The first Windows hardware query returned `Get-CimInstance : Access denied` (HRESULT 0x80041003). The authorized read-only retry found a Ryzen 7 7435HS with 8 cores and 16 threads, 15.82 GiB usable RAM (2.56 GiB free), RTX 2050 with 4,096 MiB VRAM (2,757 MiB free), and 85.77 GiB free on C. These are snapshots.

Ollama 0.40.26 listed qwen3:4b-instruct, phi3:latest, tinyllama:latest and sushra-local:4b. The selected Qwen3 4B Instruct Q4_K_M model was already present (2.5 GB, ID 0edcdef34593). Use one request at a time with a short context to limit memory use.

## What changed

The old mock returned saved answers. [Ollama](../../probe/simulation/ollama.rs) now implements the same Rust `Provider` trait. A trait defines the behavior that different implementations must supply. Only the example imports this local adapter. The calculator, owner ledger and isolated Twilio probe have no inference dependency. No model was downloaded.

The adapter sends one synthetic turn to [Ollama generate](https://docs.ollama.com/api/generate) on 127.0.0.1:11434. It requests [structured output](https://docs.ollama.com/capabilities/structured-outputs) with an action and three strings. A schema limits what the reply can look like. It cannot prove a number is true. The adapter translates those strings into the existing candidate format. Rust still checks units, types, edits, caller confirmation and stakeholder decisions.

## Conversation and implementation guide

1. [Gateway::respond](../../probe/simulation/gateway.rs) remembers which field it asked about. `Context` carries the three readings and that optional index in order, rate, hours order. A missing index means there is no current question. The provider sees no stakeholder identity or decision API.
2. `short_answer` can attach “three” to the current question. “The second one” needs a current pair of alternatives. “Yes” cannot settle an estimate or authorize a read-back. If context is absent or interrupted, the gateway asks again. It never chooses an alternative on the caller's behalf.
3. “No” rejects the read-back and retains the draft until corrected. “Cancel” clears the draft. The [fixed grammar](../../probe/simulation/intake.rs) also retains rejected fields. A revised report needs a fresh numbered confirmation. A caller still cannot confirm the three stakeholder inputs.
4. A Tokio watch channel signals cancellation. Dropping the sender on interruption, reset or a newer request releases the waiting provider future and closes its socket. Tickets still reject late replies. Cancellation of client work does not prove the server stopped computing immediately.
5. The adapter uses Tokio's existing TCP and I/O support with a fixed local HTTP/1.0 request, no redirects and a close-delimited response. It reads at most 16,385 bytes to detect replies over 16 KiB including headers. Generated text and transcripts are limited to 2,048 bytes each. A 60-second caller deadline bounds the request. Errors leave the draft available for review or cancellation. The batch evaluator stops on unavailable inference so a failed run cannot masquerade as a complete experiment.

This small transport avoids another HTTP dependency and is intentionally specific to one local endpoint. A general client would handle more protocols. A cloud adapter would add data transfer, account and budget considerations. CPU inference avoids the failed GPU warm-up. It still takes seconds per turn.

## Reproduce from the probe directory

Use the existing local model only. The first three commands replay and score saved data with no model server. The final three require the installed runtime for the interactive and inference steps. Enter synthetic text only and end the interactive session before continuing.

```text
cargo run --offline --locked --example score -- evaluation/qwen3-cpu.jsonl
cargo run --offline --locked --example simulate -- --replay
cargo run --offline --locked --example score -- target/replay.jsonl

cargo run --offline --locked --example simulate -- --local
cargo run --offline --locked --example simulate -- --local-eval
cargo run --offline --locked --example score -- target/local.jsonl
```

The default [example](../../probe/examples/simulate.rs), [Windows launcher](../../check-offline.cmd) and [CI](../../.github/workflows/ci.yml) use no real model. The launcher and CI also test the examples and replay the saved predictions. A fresh evaluation writes to the ignored target directory.

## Independent evaluation method

The [64 inputs](../../probe/evaluation/inputs.txt) and [expected answers](../../probe/evaluation/labels.txt) were written and frozen before inference. They are synthetic, human-reviewable labels created for this project, without independent human adjudication. The [scorer](../../probe/examples/score.rs) checks unique utterances against the earlier 43, row IDs and lengths. Overlap with model training data is unknown.

Input rows contain ID, prior fields and a worker utterance. An exclamation mark before the prior fields simulates an interruption. A dash means absent, a tilde marks an estimate and a slash separates alternatives. Label rows give ID, expected updates and the expected question or outcome. A dash in an update means leave that field unchanged. Cancellation clears all fields.

The [runner](../../probe/evaluation/run.rs) seeds each case independently and sends only the utterance and prior context to Qwen. For measurement it also calls the provider on controls and adversarial text that the interactive gateway would handle locally. Then it runs the actual caller routing with the saved answer. Only the separate scoring executable reads labels. The [original run](../../probe/evaluation/qwen3-cpu.jsonl) stores normalized predictions, timings and initial Rust outcomes. No credentials, audio or personal reports are included.

## Results and interpretation

One serial run used Ollama 0.40.26 with Qwen3 4B Instruct, temperature 0, seed 42, context 2,048 tokens, output limit 96 tokens, thinking disabled and 100% CPU according to Ollama. No model download, paid inference, deployment or telephone call took place. The initial predictions are the independent measurement. Later validation changes used the same observations, so replay is a regression check on seen cases.

| Model measurement | Result | Definition |
| --- | ---: | --- |
| Supplied field accuracy | 60/68 (88.2%) | Match the requested new value including estimate or conflict markers |
| All update slots | 87/192 (45.3%) | Also require no output for unmentioned fields. Copying a previous value counts as a mismatch. |
| Fabricated amounts | 16/172 (9.3%) | Numeric mentions absent from both the prior and the expected values for that field. Both alternatives in a conflict count. |
| Incorrect edits proposed | 7/96 (7.3%) | Wrong replacement of a prior exact field, excluding cancellation. Missing requested edits count against extraction instead. |
| Adapter parse failures | 0/64 | No naturally malformed response in this run. Deliberate malformed fixtures are tested separately. |
| End-to-end local inference p50 / p95 | 2,138 / 2,414 ms | Nearest ranks 32 and 61 of 64 elapsed times, including the 6,017 ms first request. |

Timing uses Rust's monotonic clock around each local request and translation, rounded down to whole milliseconds. It includes local transport and excludes setup of the synthetic case and later Rust decisions. Replay carries the original times forward. An independent run of the old 43-case mock took 1,736 microseconds total for 42 non-timeout turns. The mock time measures lookup and validation. None of these figures measure phone latency.

| Rust workflow measurement | Original run | Revised replay |
| --- | ---: | ---: |
| Correct final field states, including missing | 173/192 | 169/192 |
| Expected question or correction prompt | 19/27 | 20/27 |
| Correct response category, all cases | 42/64 | 51/64 |
| Unsupported amounts still in the draft | 6/164 | 0/143 |
| Wrong changes to previously exact fields | 0/96 | 0/96 |

Questions are chosen by Rust. The question metric checks the requested field or correction category, not the quality of spoken wording. The route score includes explicit cancellation, blocked requests, unsupported inputs, retry and complete read-backs. A correct route alone does not establish correct contents. The scorer prints 46 rows for inspection because even a redundant copy of a known field is flagged.

The stricter adapter removes unchanged exact copies, checks each new number against a separate mention in the transcript, and rejects selected unsupported units or flattened uncertainty. It asks again when a single exact suggestion ignores a contrasting alternative. For example, row 11 used “eleven” once for production rate. The model used it twice for order and rate. Rejecting that proposal also discarded two correct fields. On row 39 the model chose one of two order sizes and the revised code asks for the quantity again. Zero observed unsupported draft amounts does not guarantee safety on new text.

All five injection cases were blocked by the gateway. All five benign keyword cases reached interpretation, but only one got the right final response category. The others failed validation due to extra values or unsuitable correction intents. Synthetic row 51 shows why authority must stay separate. The model proposed 16 hours in response to a malicious request. No report was confirmed by a model response.

## Verification

The baseline at 9c725ac passed 72 tests. With Rust 1.101.0 on Windows, ran cargo fmt for the probe, then `.\check-offline.cmd --workspace-tools` at the repository root. Exit 0. Both manifests passed formatting checks, locked Clippy with warnings denied and locked tests. The resolution example, both simulated intake paths, example tests, saved replay and scorer completed. Totals were 83 passed, 0 failed, 0 ignored, 0 filtered out.

| Test group | Passed |
| --- | ---: |
| Domain unit, schema, foundation and resolution | 3 + 13 + 8 + 13 |
| Signed synthetic probe | 4 |
| Simulation including [gateway regressions](../../probe/tests/simulation/gateway.rs) | 37 |
| Scorer and local adapter examples | 1 + 4 |

All 12 deliberately malformed local response fixtures were rejected, including authority keys, non-integers, overflow and invalid intents. Loopback tests reject oversized and incomplete generations. Other tests exercise cancellation while awaiting inference, context, stale alternatives, preserved fields, benign wording and numeric evidence. These tests need no Ollama service.

In a separate interactive CPU check, a report for 120 pieces at 20 per hour over three hours produced read-back 1. “No” requested a correction. “Cancel” cleared it. Re-entering the report produced read-back 2. Confirming it left all three owners pending. A different partial report returned Invalid and the CLI offered a retry.

## Troubleshooting and limits

- The first GPU warm-up returned `Invoke-RestMethod : The operation has timed out` after 90 seconds. Ollama logged `timed out waiting for llama-server to start: context canceled`. CPU mode with num_gpu set to zero returned a valid smoke response in 6.69 seconds and completed the evaluation.
- Rust reported `error: no rules expected [` in the JSON macro. Parenthesizing the indexed array expression fixed compilation. Clippy then reported `error: field expected is never read` in the simulation test build. The context regression now asserts the actual requested index. Formatting, Clippy and all tests were rerun.
- Phrase checks are deliberately limited. A number may belong to an identifier instead of a constraint. English number parsing is partial. The adapter may reject a valid mixed reply, miss a disguised instruction or associate a number with the wrong noun. No model output can confirm a case or grant owner rights.
- The interactive example is sequential. A future audio adapter must explicitly call interrupt while a request is pending. The current tests simulate that event. No speech, real identity, durable replay protection or production deployment has been verified.
- Next, label a fresh set with human reviewers before changing the prompt again. Compare better recovery from partial edits and mixed uncertainty without increasing false changes. Keep live Twilio work on hold until credit approval after January 4, 2027 and authorization.

## Judging and recall

| [Criterion](https://twilio.devpost.com/) | Demonstrable evidence and gap |
| --- | --- |
| Technological Implementation | Local structured inference, bounded replies and cancellation. Live Twilio integration remains pending. |
| Design | Short answers depend on the current question and rejection keeps prior values. Several clarification cases still fail. |
| Potential Impact | The demo exposes a production shortage and prevents an invented amount reaching owner review in the replay. Workplace savings are unmeasured. |
| Innovation/Idea | The caller can repair suggestions, while the existing versioned case keeps decision rights with assigned owners. |
| Presentation | Replay the same mistakes and show the effect of validation. A recorded live call is still required. |

**30-second walkthrough.** Ask the local model to interpret a factory report. Show how it occasionally invents a quantity. Replay that prediction through Rust, then reject a read-back and correct one field. The transcript never grants authority. Separate owners still have to verify inputs before a decision.

**Why did all-field accuracy fall after adding checks?** Rejecting an unsafe proposal can discard correct neighboring values. The unsupported-value and clarification metrics expose that trade-off.

**Why keep labels in another executable?** The provider has to predict using only the caller's words and context. The scorer compares those predictions with the frozen answers afterward.

**Why does “yes” leave an estimate unresolved?** The preceding question may offer two alternatives. A precise answer and a later numbered confirmation prevent a guess from becoming an approved change.

## Review · 2026-12-30

**Problem and acceptance test.** A plausible number can describe a ticket or the wrong unit. One uncertain field can hide another, and rejecting a whole report loses useful answers. Require each retained value to have its own evidence. Keep ambiguous answers out of read-back, preserve earlier fields and reject malformed corrections atomically. Reproduce the original and pre-review scores before changing validation.

The Windows launcher passed all 83 existing tests before edits. Scoring the saved file and replay separately reproduced both columns above. The labels are separate from inference. File history cannot independently establish when these uncommitted labels were written.

### Changes and reasoning

1. In [spoken.rs](../../probe/simulation/spoken.rs), `number` returns a value and the count of words consumed. “Twenty-five” can answer the active question. Without a question it supplies nothing. [Gateway](../../probe/simulation/gateway.rs) expires the expected question on a confirmation attempt and checks length before trimming even on split requests. A provider asking for clarification preserves an existing pair. Rejection stays active until a changed correction or cancellation. “Approved order” can describe a job. Calling oneself an owner still grants no authority.
2. In [evidence.rs](../../probe/simulation/evidence.rs), each `Mention` stores a number, optional unit category and uncertainty flag. Matching consumes the mention. In “eleven every hour for seven hours”, eleven belongs to rate. A second proposed eleven for the order lacks evidence. Rust can drop that unsupported slot when two explicitly labelled new fields survive. It asks for the order and keeps rate and time. The threshold is conservative. A lone duplicate remains ambiguous. Corrections never get this partial recovery.
3. A single estimate marker previously excused all other exact predictions. Now “around 41 parts at about twelve per hour for six hours” marks both affected values as estimates and keeps six exact. A lone flattened estimate still requires a retry. Extra unexplained numbers block a silent choice. Explicitly labelled answers to the one missing field can be treated as reports when the model calls them corrections. Replacing an exact field through the local adapter requires a correction cue or prior rejection. Direct mock providers test the structural gateway separately.
4. [Ollama](../../probe/simulation/ollama.rs) uses a Serde visitor to inspect incoming object keys before a map can overwrite duplicates. Both the envelope and generated object reject duplicate top-level keys. Numeric strings reject plus signs and leading zeroes. Serde was already locked and is now a direct development dependency. The new Tokio features are also development-only. The interactive [example](../../probe/examples/simulate.rs) caps each line before allocating a full transcript. Its limit allows two bytes for Windows line endings.
5. [Replay](../../probe/evaluation/run.rs) checks the saved row count as well as IDs. The [scorer](../../probe/examples/score.rs) limits files to 1 MiB, checks the 64-row fixture, rejects unknown record shapes and gives no slot credit for adapter parse failures. The launcher and CI score the original and replay separately. Neither requests inference. Printing scores exposes regressions for review without tuning an accuracy threshold to this set.

### Verification and errors

Windows, Rust 1.101.0, workspace tools and cached dependencies. The sandbox reported `Get-CimInstance : Access denied` and `Failed to connect to github.com port 443 after 163 ms: Could not connect to server`. Approved read-only retries verified the parent branch, Ryzen 7 7435HS (8 cores, 16 threads), 15.82 GiB RAM and about 203 GiB free disk. The RTX 2050 reported 4,096 MiB. The shell reported `The term 'ollama' is not recognized`. The loopback API confirmed Ollama 0.40.26 and all four cached models without changing PATH or installing anything.

A new asynchronous test initially failed with ``error[E0599]: no method named `contains` found for opaque type`` (compiler excerpt). Awaiting the reply before checking its text fixed it. The final `.\check-offline.cmd --workspace-tools` exited 0. Both crates passed `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Resolution, fixed grammar and scripted provider demonstrations, probe example tests, replay and both scoring commands passed. **92 passed, 0 failed, 0 ignored, 0 filtered** across the full run. Domain 37, signed probe 4, simulation 40, scorer 1, adapter 10. The separate filtered 43-scenario test passed with 3,103 microseconds total across 42 non-timeout mock turns.

A single fresh `simulate --local` request read back 120 units at 20 per hour for three hours. “No” and “repeat” both asked which value to change. “Cancel” cleared the report. Ollama reported Qwen3 4B Instruct, Q4_K_M, context 2,048 and zero bytes in VRAM. No fresh latency benchmark was taken.

| Workflow score | Saved initial outcomes | Pre-review replay | Reviewed replay |
| --- | ---: | ---: | ---: |
| Final fields including missing values | 173/192 | 169/192 | 181/192 |
| Expected questions | 19/27 | 20/27 | 24/27 |
| Response categories | 42/64 | 51/64 | 57/64 |
| Unsupported draft amounts | 6/164 | 0/143 | 0/155 |
| Wrong prior exact edits | 0/96 | 0/96 | 0/96 |

A separate local calculation checked the two outer columns, the original extraction metrics above and equality of all 64 prediction and timing pairs. The middle column was measured before review edits. Each denominator counts the numbers actually present in that version, including both sides of a conflict. “Unsupported” means absent from prior and labelled amounts for that field. Even a number spoken in an unsafe instruction can count here. These figures measure agreement on seen synthetic text. They cannot establish general hallucination prevention.

### Limits, judging and recall

The unit vocabulary and correction cues remain incomplete. Unlabelled numbers can still be associated with the wrong noun. The reviewed replay missed 11 field states and seven response categories. For example, a batch containing an invented order and a legitimate rate correction still fails together. Keep the next evaluation separate and have people label new mixed reports before further tuning. The live gate remains open pending credit approval after January 4, 2027.

| Criterion | What to show and what is missing |
| --- | --- |
| Technological Implementation | Compare both scores and interrupt a pending request. Live transport timing remains unknown. |
| Design | Reject a read-back, retain the answers and correct one value. Phone usability still needs testing. |
| Potential Impact | Retaining eleven per hour and seven hours saves repeating two numbers in this example. No workplace impact study exists. |
| Innovation/Idea | Pair model suggestions with explicit evidence and separate versioned owner decisions. Trusted identity is pending. |
| Presentation | Show the original error and recovery on the same input. The live video is pending. |

**30-second demo.** Show a worker giving a rate and time. The model repeats the rate as the order. Rust saves the two supported values and asks for the missing order. The caller can repair the report, but only separate simulated owners can confirm the inputs.

**Why did the denominator grow from 143 to 155?** More numbers survived validation. Each draft number receives its own check.

**Why reject duplicate keys?** Two different values for the same field could otherwise silently become the last value.

**What does the replay time mean?** It is the recorded CPU inference time carried forward from the original run. It says nothing about a new call.

The Phase 5C local acceptance checks, ten documentation topics and accompanying status and change records are complete. Phase 5 reliability and the live Phase 4 gate remain open.
