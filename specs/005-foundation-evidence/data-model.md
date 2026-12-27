# Data model: Foundation evidence

No persisted data. These are the records the evidence work produces, in
[evidence.md](evidence.md) and then on #75.

## Acceptance item

One of #75's five checkboxes.

| Field | Meaning | Rule |
| --- | --- | --- |
| Number | 1–5, in #75's order | All five present (FR-001) |
| Statement | The checkbox text, unchanged | Copied from #75 |
| Checks | Commands or procedures, each with its result | At least one per item |
| Result | Passed, Failed or Blocked | Passed only if every check passed; Blocked if any check needs maintainer access and the rest passed |
| Commit | The commit the checks ran against | A commit on `main` for the posted version (research R1) |

**States**: Pending → Passed, Failed or Blocked. Blocked → Passed once the
maintainer records the credentialed run. Failed → Pending after a fix.

## Check

| Field | Meaning | Rule |
| --- | --- | --- |
| Command | Exact command, or a numbered manual procedure | Rerunnable as written |
| Result | Passed, Failed, or `Blocked: <reason>` | Never Passed without a run |
| Detail | Counts or a short excerpt (tests run, files linted) | No secret values, private feeds or tokens |

## Drift finding

A disagreement found by the FR-003 cross-check.

| Field | Meaning | Rule |
| --- | --- | --- |
| Pair | The two sources that disagree | One of the FR-003 pairs, or document versus tracker or infrastructure |
| Finding | What disagrees, quoted briefly | Specific enough to locate |
| Outcome | Fixed (file) or Decision (question for the maintainer) | Wording → Fixed; scope → Decision (FR-004) |

## Relationships

- Acceptance item 1 draws on the drift findings for its document pairs.
- Acceptance item 5 draws on the infrastructure checks and the D1 change.
- The evidence record holds five acceptance items and the drift table; it
  supersedes the "Local reframe validation" and "Independent-review
  follow-up" comments on #75.
