# Phase 5D.1B · Human review safety and recovery · 2027-01-01

**Problem and acceptance test.** One hundred human decisions will define the answer key for the independent evaluation. The [first review tool](PHASE-05D-INDEPENDENT-EVALUATION.md#3-manual-review) could replace a decision without saying so. Accept this milestone when a second save is refused, an intentional revision keeps the old decision, an interrupted or damaged record is reported and recoverable, and a backup can be verified. Test only on temporary synthetic data. The dataset, prompt, model adapter and numeric validation must not change.

## 1. What changed

| Before | Now |
| --- | --- |
| Repeating `accept`, `blind`, `correct` or `ambiguous` replaced the record | The command is refused and the record stays |
| A changed checksum or scenario made a saved decision look pending | Damaged and stale records are named and cannot be overwritten by a first save |
| One unreadable file stopped every command, including `show` for another case | `show`, `progress`, `history`, `validate` and `recover` still run |
| No history, reason, time or lock | Each decision has a history entry, revisions need a reason and writers take a lock |
| Only `reviews/` was ignored by Git | `reviews*/` is ignored, so a folder set aside during recovery stays private |

New commands are `progress`, `validate`, `history`, `revise`, `recover`, `backup`, `verify-backup`, `restore`, `safety-demo` and `help`. Earlier commands keep their names. Three details differ. `show`, `proposed` and `saved` now print only JSON, without the two status lines. Errors print as plain text. Use `revise` to change a decision.

## 2. Why it matters

The reviewer's answers are the standard that later scores are measured against. A lost answer could be replaced by a later one influenced by the suggestion, and nobody would know. A record silently returned to pending would waste the reviewer's work or invite an accidental replacement.

## 3. How it works

Suppose A01 has a blind decision and the reviewer later finds a misread quantity.

```powershell
.\review.cmd revise A01
.\review.cmd revise A01 <fingerprint> correct probe/evaluation/holdout/answer.json "misread the quantity"
.\review.cmd history A01
```

1. The first command prints the current decision and the first 12 characters of its fingerprint. It changes nothing.
2. The second command supplies that fingerprint. If another window changed A01 in the meantime, the fingerprint no longer matches and the command stops.
3. The tool takes the lock, checks that the dataset is not frozen and checks A01's existing files.
4. It writes a new history entry containing the whole new record, the previous fingerprint, the reason and the system time.
5. It replaces `A01.json`. The original blind decision remains in history entry 1.

An assisted decision can never be revised to blind, even through an ambiguous step in between. A reason needs at least two words and ten characters. That rejects empty placeholders. It cannot judge whether the reason is good.

### When something goes wrong

Run `.\review.cmd validate`. It changes no decision and exits with an error if anything needs attention.

| Report | Meaning | Action |
| --- | --- | --- |
| Interrupted | History has a decision that never became current | `recover ID`, then `recover ID --apply` |
| Leftover | An unfinished temporary file remains | Same |
| Corrupt | The current record is unreadable or fails its checksum | Same. Without history, use a backup |
| Diverged | The current record is valid but history never saw it | Inspect with `saved ID` first. Applying recovery sets it aside and publishes the history version |
| Stale | The scenario or dataset changed after the decision | Review again with `revise ID` |
| History | A history entry is missing or edited | Use a backup |
| Unexpected | An unrecognized file is in the folder | Inspect it and move it yourself |

`recover ID` only previews. With `--apply` it moves problem files into `reviews/quarantine/` and deletes nothing.

### Backup and restoration

```powershell
.\review.cmd backup D:\private\review-copy
.\review.cmd verify-backup D:\private\review-copy
```

Choose a folder that does not exist yet, preferably on another drive. The tool refuses an existing folder and refuses to back up damaged storage. Restoration works only when the `reviews` folder is absent, so the tool has no command that replaces current decisions from a backup. To restore over existing work, the owner first renames `probe/evaluation/holdout/reviews` to `reviews-old`, runs `.\review.cmd restore D:\private\review-copy`, then runs `validate`. Keep `reviews-old` until the result has been checked. If a restore stops partway, it leaves `reviews-restoring`. Inspect that folder and move it before trying again.

## 4. Code guide

| File | Responsibility |
| --- | --- |
| [store.rs](../../probe/evaluation/holdout/store.rs) | `Review` is the unchanged record. `Slot` describes what one file contains. `Entry` is a history item. `Store` provides `create`, `revise`, `recover`, `problems` and `progress` |
| [backup.rs](../../probe/evaluation/holdout/backup.rs) | `Manifest` lists each copied file and its SHA-256. `backup`, `verify_backup` and `restore` |
| [fixture.rs](../../probe/evaluation/holdout/fixture.rs) | 100 placeholder dialogues and a temporary folder that removes itself |
| [demo.rs](../../probe/evaluation/holdout/demo.rs) | Synthetic walkthrough and timings |
| [safety_tests.rs](../../probe/evaluation/holdout/safety_tests.rs) | 28 tests. The earlier [tests.rs](../../probe/evaluation/holdout/tests.rs) is unmodified |
| [review.rs](../../probe/examples/review.rs) | Command parsing and output |

Private files live in `reviews/`. `A01.json` is current, `history/A01/000001.json` onward is the chain, `quarantine/` holds damaged files and `.lock` coordinates writers. Each history entry holds the format version, scenario ID, sequence, action, UTC time as Unix seconds, dataset fingerprint, previous entry and record fingerprints, reason, full record and its own checksum. Records saved by the earlier tool remain valid. Their first revision copies the old record into history marked `import`, with the time of import rather than an invented decision time.

The launcher and CI now run `validate` and `safety-demo`. `validate` also compares the dataset with the published v1 fingerprint.

## 5. Concepts

- **Ownership and borrowing.** `Store` borrows the scenarios with `&'a Cases`, so it can read them without copying and the compiler prevents it from outliving them. The function that takes the lock owns a `Lock` value. When it goes out of scope Rust calls `Drop`, which unlocks the file.
- **Result and `?`.** Every file operation can fail. `Result` makes that visible, and `?` returns the error to the caller before any later step runs.
- **Serialization.** Serde turns a Rust struct into JSON, and back again on reading. Unknown keys and invalid values are refused.
- **Atomic replacement.** The tool writes `A01.tmp`, flushes it to disk, then renames it over `A01.json`. A reader sees the old file or the new one, not half of each.
- **Write-ahead history.** Two files cannot be replaced in one atomic step. Writing history first means a crash leaves enough information to finish.
- **Race condition.** Two windows both see A01 as empty and both save. Without coordination the last one wins. The lock makes check and write one protected step.
- **Checksum.** SHA-256 produces a fingerprint that changes when content changes. Anyone able to edit the files can also recompute it, so it detects accidents rather than proving authorship.
- **Audit history.** Each entry refers to the previous entry, so an edit or gap in the middle breaks the chain.
- **Dataset versioning.** A decision applies to the exact text reviewed. New text needs a new review and a frozen set needs a new version.
- **Evaluation leakage.** Seeing a suggested answer can influence a reviewer. Using test answers to tune a system inflates its score. Both are forms of leakage.
- **Annotation provenance.** Blind, accepted, corrected and ambiguous say how an answer was reached. They must survive later edits.

## 6. Alternatives and trade-offs

| Choice | Alternative | Reason and cost |
| --- | --- | --- |
| JSON files and a write-ahead entry | SQLite transactions | Readable, no new dependency. Needs explicit recovery code |
| Operating system file lock | A marker file created by the tool | The system releases the lock after a crash. It restrains only programs that use it, including no older copy of this tool |
| Refuse when locked | Wait | The reviewer gets an immediate answer and retries |
| Fingerprint on revision | A `--force` flag | Shows that the supplied decision is still current. Needs two commands |
| Keep record format v1 | Add fields to each record | Existing files and manifest fingerprints stay valid. Metadata is stored separately |
| Restore only into an empty place | Overwrite with a flag | No destructive command exists. The owner renames a folder by hand |
| `.gitignore` inside each backup | Refuse folders inside a repository | Works in any enclosing repository. `git add -f` can still override it |

## 7. Errors and fixes

The defects were found by reading the code before changing it.

- `fs::rename` replaced an existing target, so `save` overwrote decisions. `Store` now checks under a lock.
- `load` returned no record for a checksum or source mismatch. The record appeared pending and could be replaced. `inspect` now returns distinct states.
- Recovery by renaming the folder would have exposed private files because the ignore rule matched only `reviews/`. The rule is now `reviews*/`.

- The first commit, e8abdd9, passed on Windows and [failed on Linux CI](https://github.com/Rocky132123/RuleFault/actions/runs/53164556063). The log needed a login, so commit 0dc7880 made CI publish the names of failing tests. The next run reported `called Result::unwrap() on an Err value: "another review command is running. Nothing changed, try again"` (backticks removed) in two tests that save repeatedly. The lock was released only by closing the file. On Linux a child process that is starting briefly holds a copy of every open file, and a parallel test starts Git. That copy kept the lock alive. `Lock` now unlocks explicitly when dropped. A new test holds a duplicate handle, failed before the fix and passes after it.

The first Windows run showed no compiler, Clippy or test failure. Because that alone says little about the tests, three safeguards were temporarily disabled and then restored.

| Disabled safeguard | New tests that failed |
| --- | ---: |
| File lock | 2 |
| Refusal to overwrite | 3 |
| Assisted decision cannot become blind | 1 |

## 8. Tests and measurements

Windows, Rust 1.101.0. The baseline at 804b9b2 passed 109 tests. After the change `.\check-offline.cmd --workspace-tools` exited 0. Both crates passed `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`. **137 passed, 0 failed, 0 ignored, 0 filtered**. Domain 37, signed probe 4, simulation 40, original examples 11, earlier review tests 17 and new safety tests 28. The demonstrations, saved replay and both scores also ran, with 181/192 final fields on reviewed replay as before.

The tests cover first save, refused duplicates, revision, missing reasons, preserved history, interrupted writes, damaged JSON, wrong checksums, changed scenarios and datasets, missing and unknown files, invalid IDs, provenance, exclusions, backup, incomplete backup, eight competing threads, frozen data, progress totals, earlier records and Git exclusion. An interruption is simulated by stopping between the two writes or leaving a partial temporary file. No power loss was tested.

The dataset fingerprint was `3864fd3c9dc38fa08b98953319ea0a4c02e06572aafc12c962e51ace735882ca` before and after. Real human decisions remained 0, pending 100, unfrozen. No inference was run.

`.\review.cmd safety-demo` measured these times in the final launcher run on the development laptop with an unoptimized debug build. The fixture has 100 decisions and two or three history entries per scenario. Each sample uses Rust's monotonic clock. p50 and p95 use nearest rank.

| Operation | Samples | p50 ms | p95 ms |
| --- | ---: | ---: | ---: |
| Save one decision | 100 | 10.4 | 11.8 |
| Revise one decision | 100 | 11.9 | 12.8 |
| Validate all | 20 | 143.4 | 168.9 |
| Generate manifest | 20 | 46.7 | 55.8 |
| Calculate progress | 20 | 36.6 | 43.8 |
| Back up and verify | 5 | 988.9 | 1,029.3 |
| Verify a backup | 20 | 70.4 | 82.2 |

These are small local file operations with a warm cache. They exclude process startup and say nothing about model inference, phone latency or production load. With five samples, p95 is simply the slowest run.

## 9. Limits and next steps

- The tool cannot tell who typed a command or whether the reviewer saw a proposal first. A blind label is the reviewer's statement. Blind to blind revision is allowed for fixing a transcription error before comparison. After comparison use `correct`.
- The time comes from the local clock, which can be wrong or changed.
- Someone with file access can rewrite the whole chain and its checksums. Keep a verified backup elsewhere.
- Backups are not encrypted. Choose a private location.
- Locks were tested with threads on Windows and in Linux CI. Network drives, synchronized folders and separate machines were not tested.
- On Windows an open file held by another program can block a rename. The command reports an error, and `recover` can finish the save.
- Human review of all 100 cases is still pending. Inference, freezing and live calls were not started.

Next, resume the blind review with A01 to A05 and back up after each session.

## 10. Hackathon judging and recall

| [Criterion](https://twilio.devpost.com/) | What judges can verify and what remains open |
| --- | --- |
| Technological Implementation | Run `safety-demo` to see refused overwrites and recovery. Independent model results are pending |
| Design | Errors say that nothing changed and name the next command. No usability study has been done |
| Potential Impact | A trustworthy answer key supports honest claims about factory calls. No workplace savings are measured |
| Innovation/Idea | The same rule guards reviews and factory decisions, a new answer never erases the earlier one |
| Presentation | The demo needs no account, model or network. A live call still awaits credits |

**30-second explanation.** Our test answers come from a person, so losing one would damage the evaluation. The tool now refuses to overwrite an answer. To change one, you look at it, give its fingerprint and explain why. The old answer stays in history. If the computer stops halfway, the tool notices and can finish.

**Why write history before the current record?** A crash between the two leaves the complete new decision on disk. In the other order the current record could change with no trace of why.

**Why is checking for a file before saving not enough?** Another process can save between the check and the write. The lock covers both.

**What does the fingerprint in `revise` prevent?** A lost update. Someone working from an old view cannot replace a newer decision they have not seen.

**Does a valid checksum prove a person made the decision?** No. It shows that the content matches the recorded fingerprint. It says nothing about who wrote it.

**Why can an assisted decision not become blind?** The reviewer has already seen the suggestion. Changing the label would misstate how independent the answer was.

## Completion check

- [x] Implementation meets the stated acceptance conditions.
- [x] Required tests and measurements are complete and recorded.
- [x] All ten topics are covered.
- [x] The phase log, changelog and current status agree.
