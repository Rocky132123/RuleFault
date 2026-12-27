# Codex engineering guide

Read `README.md`, `docs/DEVELOPMENT-PLAN.md` and `docs/CURRENT-STATUS.md` before editing.

- Rust-first. Keep the domain core independent from Twilio and LLM SDKs.
- Do not say Z3, PostgreSQL, Twilio, phone calls or authentication work until implemented and tested.
- Never treat a caller-provided role as verified identity.
- All proposed requirement changes need a trusted, authenticated owner and explicit approval.
- Never auto-relax safety constraints or invent machine capabilities.
- Log event metadata with minimal personal data; do not log raw phone numbers, secrets or private call audio.
- Every implementation PR must update `docs/CURRENT-STATUS.md`, relevant phase log and `CHANGELOG.md` with tested and untested outcomes.
- Use `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Record failures exactly.
- Prioritize the single factory case and a real Conversation Relay call over speculative multi-agent complexity.

## Mandatory parallel documentation policy

Resume from the latest saved milestone on a feature branch. Check Git state and read the existing phase history before choosing work. Preserve previous phase records in chronological order. Add dated follow-ups for corrections or new evidence.

For every feature, modification, bug fix and architectural decision, document the work as it progresses. Start the relevant phase entry with the problem and acceptance test. Update it as decisions are made and tests run. Update `CHANGELOG.md` and `docs/CURRENT-STATUS.md` alongside every milestone in the same change. Do this even without a pull request.

Use `docs/template.md` and beginner-friendly, technically accurate English. Cover all ten items in the phase record.

1. What changed and what behavior to expect.
2. Why the change was needed.
3. How it works, following an example step by step.
4. Files, functions and data structures involved.
5. Programming concepts a beginner needs to understand the implementation.
6. Alternative approaches and their trade-offs.
7. Errors encountered, exact safe diagnostics, fixes and retest outcomes. Redact sensitive data.
8. Actual test results and performance measurements, with commands, environment, units and scope. Distinguish local simulation from live evidence.
9. Known limitations, unresolved issues and pending work.
10. Alignment with the [hackathon judging criteria](https://twilio.devpost.com/), including evidence and remaining gaps.

State when no errors occurred or an item does not apply and explain why. If a needed measurement or test is unavailable, explain the blocker and keep it pending. Never invent results.

**Completion rule** — A phase is complete only when implementation, required testing and documentation are complete. Verify all ten items and all three documentation updates before marking it complete. Keep incomplete phases open when reporting progress.

## Automatic feature branch delivery

For every feature, bug fix or development milestone, complete the following workflow without waiting for separate commit, push or pull request instructions.

1. Check the branch, remote, existing changes and effective Git identity. Work on the feature branch. Use the repository owner's configured Git name and email. Preserve accurate authorship and existing history. Never invent an identity or override attribution.
2. Maintain the documentation above while working. Run formatting, Clippy, the complete test suite and relevant examples. Fix failures and rerun affected checks. Report only observed results, separating local checks from GitHub CI.
3. Review the diff. Stage only relevant files or hunks. Inspect the staged diff and run `git diff --cached --check`. Exclude credentials, private data, generated build output and unrelated work. Preserve other contributors' local changes.
4. Commit with a descriptive Conventional Commit message such as `fix(intake): invalidate stale confirmations after corrections`. Push the feature branch normally to the verified GitHub remote. Never force push or merge into main without explicit approval. Leave automatic merging disabled.
5. Find the open pull request for that branch and target. Update it through the push and refresh the description when needed. Create one if none exists. Verify that the PR is open and its head matches the local commit.
6. Include the branch, full commit hash, actual test results, documentation changes and GitHub links to the branch, commit and PR in every development report. If blocked, name the failed step and any unavailable results or links. Never claim unpublished work was pushed.
