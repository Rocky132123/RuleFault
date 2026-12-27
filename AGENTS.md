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
