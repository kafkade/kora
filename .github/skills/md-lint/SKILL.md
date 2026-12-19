---
name: md-lint
description: >
  Lint markdown documents using markdownlint rules. This skill should run
  automatically every time you create or edit a markdown file. Invoke explicitly
  when the user asks to "lint markdown", "check markdown", "fix markdown",
  or "validate docs".
---

# Markdown Lint

Lint Markdown files after every create or edit with the same linter, version
and rules as CI. The rules live in one place, `.markdownlint-cli2.jsonc` at the
repository root; don't restate them here or anywhere else.

## When to Run

Run this skill automatically:

- After creating any `.md` file
- After editing any `.md` file
- When the user explicitly asks to lint or validate markdown

## Steps

### 1. Read the configuration

Read `.markdownlint-cli2.jsonc`. Its comments explain each deviation from
markdownlint's defaults and which paths are ignored (generated Spec Kit skills
and the copied preset).

### 2. Run the linter

From the repository root, lint the files you changed:

```sh
npx --no-install markdownlint-cli2@0.24.2 path/to/file.md
```

Run it with no file arguments to lint the whole repository, as CI does. If the
package isn't cached yet, use `npx --yes markdownlint-cli2@0.24.2` instead.
Keep the version in step with the pinned action in `.github/workflows/ci.yml`.
Don't pass `--config`: the root file is found automatically.

### 3. Fix violations

1. Fix each reported violation directly in the same edit pass; don't just
   report it.
2. If a fix would change the meaning or intent of the content, tell the user
   instead of changing it.
3. Don't add inline `markdownlint-disable` comments or change
   `.markdownlint-cli2.jsonc` to silence a finding unless the user agrees.
4. Re-run the linter until it reports 0 issues.
