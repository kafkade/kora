# CI on a self-hosted Mac (temporary)

When GitHub's hosted macOS runners are short of capacity, the macOS jobs of
`.github/workflows/ci.yml` can run on the maintainer's own Mac instead. It's a switch, not a second CI: the
jobs, their names, and the `CI Pass` gate stay the same, so branch protection
(`kafkade/github-infra`) needs no change. Turn it off again once hosted runners recover.

| Job | Hosted runner | On the self-hosted Mac |
|---|---|---|
| Validate (macos-26) | `macos-26` | fmt, tests, clippy, and build |
| Apple apps | `macos-26` (Xcode 26.6) | `scripts/apple.py test` with the Mac's Xcode |

## How the switch works

- The repository variable `MACOS_RUNNER` holds the runner's labels as a JSON list. When it's
  unset, the macOS jobs run on GitHub's images as before.
- The `Choose the macOS runner` job (required by `CI Pass`) decides once per run and logs its choice as a notice. Only pushes to `main` and pull requests from this repository's own branches go to the self-hosted Mac.
- **A fork's pull request always runs on GitHub's runners**, because the repository is public
  and a self-hosted runner runs a pull request's code on the maintainer's Mac, as the
  maintainer's user.
- On the self-hosted Mac, `DEVELOPER_DIR` is `MACOS_RUNNER_DEVELOPER_DIR` (or the default
  `/Applications/Xcode.app`), and `KORA_CI_XCODE` is left empty, so `scripts/apple.py` requires
  Xcode 26.0 or later instead of exactly 26.6. Its tests already use their own `kora tests`
  simulator.
- Before the Apple job builds, `scripts/wait-for-xcodebuild.sh` waits up to 30 minutes for other `xcodebuild test`
  runs on the Mac to finish. Concurrent UI test runs share testmanagerd and the desktop, and
  fail each other.
- The Rust build cache (`Swatinem/rust-cache`) is skipped on the self-hosted Mac. It would
  prune the runner's cargo registry and upload builds made with the Mac's Xcode for GitHub's
  runners to restore. Builds there start from scratch each run.

## Set up the runner

1. **Require approval for every outside contributor's workflow runs** while the runner is
   registered (a second guard behind the fork check above):

   ```bash
   gh api -X PUT repos/kafkade/kora/actions/permissions/fork-pr-contributor-approval \
     -f approval_policy=all_external_contributors
   ```

2. **Download and register the runner** in a folder of its own (one per repository: a
   personal account can't share a runner between repositories). On GitHub, open *Settings →
   Actions → Runners → New self-hosted runner*, choose *macOS* and *ARM64*, and follow the
   *Download* commands into `~/actions-runner-kora`. Then configure it with a `kora-mac`
   label (the `self-hosted`, `macOS`, and `ARM64` labels are added automatically). The page
   shows a registration token, or get one with
   `gh api -X POST repos/kafkade/kora/actions/runners/registration-token -q .token`:

   ```bash
   cd ~/actions-runner-kora
   ./config.sh --url https://github.com/kafkade/kora --token <token> \
     --name kora-mac --labels kora-mac --work _work --unattended
   ```

   `config.sh` records the current `PATH` in `.path`; the jobs need Homebrew (`/opt/homebrew/bin`), rustup, and `python3` on it. Check with
   `cat ~/actions-runner-kora/.path`.

3. **Keep CI out of your own Rust setup.** Give the runner its own cargo and rustup homes in
   its `.env` file, so jobs install toolchains and download crates there instead of in
   `~/.cargo` and `~/.rustup`:

   ```bash
   cat >> ~/actions-runner-kora/.env <<'ENV'
   CARGO_HOME=/Users/<you>/actions-runner-kora/_rust/cargo
   RUSTUP_HOME=/Users/<you>/actions-runner-kora/_rust/rustup
   ENV
   ```

   Use absolute paths (`.env` doesn't expand `~` or `$HOME`). The first job downloads a
   toolchain into them.

4. **Let UI tests run without prompts** (once per Mac):

   ```bash
   sudo automationmodetool enable-automationmode-without-authentication
   ```

5. **Start the runner in your logged-in session.** UI tests need a desktop session, so run it
   interactively in a Terminal window with `./run.sh`, or as a launch agent that runs while
   you're logged in:

   ```bash
   ./svc.sh install && ./svc.sh start
   ```

6. **Switch the jobs to the runner:**

   ```bash
   gh variable set MACOS_RUNNER -R kafkade/kora --body '["self-hosted", "macOS", "ARM64", "kora-mac"]'
   ```

7. **Re-run waiting checks.** Jobs already queued for a hosted runner stay queued: cancel the
   run and start a new one (push a commit, or close and reopen the pull request), so the
   runner is chosen again.

## While it runs

- UI tests move the pointer and type into the app: leave the Mac alone, awake, and unlocked
  while they run (`caffeinate -dims` in another Terminal window keeps it awake).
- One runner runs one job at a time, so the macOS jobs run one after another. Runners of other
  repositories on the same Mac run in parallel with it; the wait step above keeps their UI test
  runs apart.
- GitHub's runner is pinned to Xcode 26.6; the self-hosted Mac runs the Xcode it has. A
  failure that only happens on one of them is worth noting in the pull request.
- Builds stay in `~/actions-runner-kora/_work` and toolchains in
  `~/actions-runner-kora/_rust`; delete them to reclaim the space.

## Turn it off

```bash
gh variable delete MACOS_RUNNER -R kafkade/kora
gh variable delete MACOS_RUNNER_DEVELOPER_DIR -R kafkade/kora   # if set
cd ~/actions-runner-kora && ./svc.sh stop && ./svc.sh uninstall   # if installed as a service
./config.sh remove --token "$(gh api -X POST repos/kafkade/kora/actions/runners/remove-token -q .token)"
gh api -X PUT repos/kafkade/kora/actions/permissions/fork-pr-contributor-approval \
  -f approval_policy=first_time_contributors
```

New runs use GitHub's runners as soon as `MACOS_RUNNER` is gone.
