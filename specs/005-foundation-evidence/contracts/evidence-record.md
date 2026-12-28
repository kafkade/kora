# Contract: the evidence record on #75

The comment the maintainer reads to decide on #75. It is drafted in
[evidence.md](../evidence.md) and posted only with the maintainer's
authorization (FR-012).

## Shape

```markdown
<!-- kora-foundation-evidence -->
## Foundation evidence (spec 005)

Commit: `<sha>` on `main` · CI: <link to the CI Pass run for that commit>

This supersedes the earlier validation comments, which describe
uncommitted work. It records evidence for #75, not Apple-app or encryption
readiness.

| # | Acceptance item | Result |
| --- | --- | --- |
| 1 | <checkbox text> | Passed / Failed / Blocked |
| … | … | … |

### 1. <checkbox text>

| Check | Result |
| --- | --- |
| `<exact command>` or numbered procedure | Passed (detail) |

… one section per item …

### Drift found and fixed

| Pair | Finding | Outcome |
| --- | --- | --- |

### For the maintainer

- Blocked checks, each with the exact command to run and the result that
  satisfies it.
- Decisions taken: D1 A, D2 A, D3 A (B as fallback), from spec 005.
```

## Rules

- The marker comment `<!-- kora-foundation-evidence -->` lets a later run find
  and edit the same comment instead of adding another.
- Every row names an exact command or a numbered procedure; no "verified
  manually" without the steps.
- No secret values, `.env` content, private feed addresses or tokens. Secrets
  appear by name only.
- Results use Passed, Failed or `Blocked: <reason>`; nothing else.
- Commands use the repository's current configuration (for example
  markdownlint without `--config`); retired commands from earlier comments
  aren't repeated.
