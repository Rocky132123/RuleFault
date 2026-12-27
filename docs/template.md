# Phase [number] · [feature or decision] · [date]

Start with the problem and acceptance test. Fill in this record during the work in plain English. Keep earlier entries intact and date follow-ups.

## 1. What changed
Describe the previous behavior, expected outcome and acceptance test.

## 2. Why it matters
Who encountered the problem? What would happen without the change?

## 3. How it works
Walk through one example input, each decision and the resulting output.

## 4. Code guide
Link the files. Name the functions and data structures and explain their responsibilities.

## 5. Programming concepts
Define unfamiliar terms using the example above.

## 6. Alternatives and trade-offs
Compare the options and explain the choice and its cost.

## 7. Errors and fixes
Record exact diagnostics with sensitive data removed, the cause if known, the fix and the retest. Say if no errors occurred.

## 8. Tests and performance
Record commands, environment, expected and observed outcomes, test counts and failures. Give measurement method, sample size, units and results. Separate simulated results from live measurements. Explain missing evidence.

## 9. Limitations and next steps
List open issues, pending checks and the next concrete action.

## 10. Hackathon judging criteria
Connect the change to the [published criteria](https://twilio.devpost.com/). Explain what judges can verify and what remains unproven. Include a 30-second explanation and a recall question.

## Completion check
- [ ] Implementation meets the stated acceptance conditions.
- [ ] Required tests and measurements are complete and recorded.
- [ ] All ten topics are covered, with reasons for any inapplicable items.
- [ ] The phase log, `CHANGELOG.md` and `docs/CURRENT-STATUS.md` agree.

Keep the phase open until every check passes.

## Delivery check for each milestone
- [ ] Verify the configured Git identity and review staged changes for scope and sensitive data.
- [ ] Make a descriptive Conventional Commit and push the feature branch without waiting for a separate request.
- [ ] Create or update the PR and verify its head commit. Leave it unmerged.
- [ ] Report the branch, full commit hash, test results, documentation changes and GitHub branch, commit and PR links. Identify any blocked steps.
