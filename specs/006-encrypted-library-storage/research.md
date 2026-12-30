# Research: Encrypted library storage on kafkade-core

**Spec**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Date**: 2026-12-29

Sources: this branch at `d5060be`; `main` at `77c15b2` (spec 004 PR 1:
`kora-library`, its store trait and conformance suite); `004-podcast-library` at
`1e135e8` (spec 004 PR 2, open as #121: the `Library` object and `KoraKit`);
kafkade-core at `v0.2.2` plus one documentation commit (`a155e2e`), read for its
code, [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md),
[design](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md) and
[conventions](https://github.com/kafkade/kafkade-core/blob/main/docs/conventions.md);
and rook's specs 008 and 009, read for how another pilot adopted the same releases.
Nothing was copied from rook or kafkade-core's tests; decisions below are kora's.

Each item records what was found, the decision and the alternatives. Items marked
**Open** need the maintainer; they are repeated in the plan's
[open questions](plan.md#open-questions).

## R1: Where the encrypted store lives

- **Found**: `kora-library` must do no I/O, and `scripts/check-boundaries.py`
  rejects file, network and process access in its sources and in `kora-ffi`'s
  (ADR-017: "The guard is relaxed only for the encrypted store"). The
  conformance suite is an integration test inside `kora-library`
  (`tests/store_conformance.rs`), generic over `LibraryStore`, with helpers in
  `tests/common/`, so another crate can't call it today. kafkade-store does all
  file work itself: `create` and `open` take a path, and the migration runner
  takes a connection.
- **Decision**: A new active crate, **`kora-store`** (`publish = false`,
  AGPL-3.0-only), holds `EncryptedStore`, kora's schema, the launch decisions
  (R6) and the library pointer's format. Direct dependencies:
  - `kafkade-crypt` and `kafkade-store` (with `sqlcipher`), from the `v0.2.2` tag;
  - `kora-library` (the trait, the batch, `change::apply`, `search::fold`) and
    `kora-feed` (`Chapter`, `FeedAddress`);
  - `rusqlite` 0.44 with `bundled-sqlcipher`, as the trust lab already locks;
  - dev only: `kafkade-testkit` from the same tag, `kora-library` with a new
    `conformance` feature, and `rusqlite`'s `hooks` feature for the
    interruption checks' ticks.

  `kora-store`'s sources still reach no file, network or process themselves:
  every file operation is kafkade-store's. The guard adds `crates/kora-store/src`
  to its no-I/O list, excluding only the `cfg(test)` folder `src/tests/`, which
  holds the conformance run, the shared checks and the damaged libraries the
  refusal tests build. `kora-ffi` gains `kora-store`
  and keeps its no-I/O rule: it passes a folder path through.
- **The suite**: `kora-library` gains an opt-in `conformance` feature that moves
  the suite's seven guarantee functions, its macro and its helpers, and the
  generated sequences' generator and model, from `tests/` into a public
  `conformance` module, unchanged. `kora-library`'s own
  test invokes it for `MemoryStore` and the wrapper as today; `kora-store`'s
  tests invoke it for `EncryptedStore`. Like `fault-injection`, the feature is
  enabled only as a dev-dependency, which the guard and the Release check
  enforce.
- **Alternatives**: Putting the store in `kora-library` (breaks ADR-017's no-I/O
  rule for the rules crate); in `kora-ffi` (ties storage to UniFFI, and its tests
  would need the Apple build); including the suite's file with `#[path]` (it
  depends on `tests/common`, and two copies could drift); a dev-dependency cycle
  from `kora-library` to `kora-store` (Cargo builds two copies of
  `kora-library`, whose types don't match).

## R2: Taking kafkade-core v0.2.2

- **Found**: kafkade-core's crates are `publish = false` and apps take them from
  a release tag; its conventions give the exact lines, ask for `Cargo.lock` and
  `Package.resolved` to be committed, the same version for Rust and Swift, every
  `kafkade-*` crate from the same place, and `kafkade-testkit` as a
  dev-dependency only. kora's `deny.toml` already allows exactly
  `https://github.com/kafkade/kafkade-core` with `required-git-spec = "tag"`, with
  a comment that "kafkade-core's planned version check must exist before kora
  depends on it". The version check exists (kafkade-core spec 001, every 3 hours
  and after each release), but `cargo deny` can't match advisories to Git crates.
- **Decision**: Workspace `Cargo.toml` gains `[workspace.dependencies]` for
  `kafkade-crypt`, `kafkade-store` and `kafkade-testkit`, each
  `{ git = "https://github.com/kafkade/kafkade-core", tag = "v0.2.2", version = "0.2.2" }`.
  `Cargo.lock` records the tag's commit. `deny.toml` keeps its sources and gets
  its comment updated. `KafkadeKit` is added to `KoraKit`'s `Package.swift` as
  `.package(url: "https://github.com/kafkade/kafkade-core", exact: "0.2.2")`
  (R9), so `apple/KoraKit/Package.resolved` is an ordinary tracked file and no
  exception for the generated Xcode project is needed.
- **Decided (Q7, 2026-12-29, maintainer; see plan.md § Open questions)**: the maintainer confirms that kafkade-core's private version
  check lists kora before the dependency merges, as `deny.toml` requires.
- **Alternatives**: crates.io (not published); a path to a checkout (conventions:
  never merged); a branch (conventions: tags only).

## R3: SQLCipher and its crypto provider

- **Found**: kafkade-store refuses, before touching a file, any SQLite that isn't
  SQLCipher ≥ 4.21.0, can't be keyed, uses another provider than the app names,
  or can't keep temporary storage in memory (L1–L3, L19, L20). `libsqlite3-sys`
  0.41 (already locked) builds bundled SQLCipher 4.21.0 on CommonCrypto for Apple
  targets and links the system `libcrypto` elsewhere. kora's own precedent
  (ADR-011, spec 003 research R1 and R11): no OpenSSL in the apps; Linux host
  tests link the system OpenSSL, which the `ubuntu-24.04` Validate job has.
  `deny.toml` already allows `sqlcipher-src` (blessing, WTFPL) and `foldhash`
  (Zlib) for the trust lab. rook instead vendors OpenSSL on non-Apple targets.
- **Decision**: `rusqlite = { version = "0.44", features = ["bundled-sqlcipher"] }`
  for every target, as the trust lab does. `kora-store` names its provider by
  target: `Provider::CommonCrypto` where `target_vendor = "apple"`,
  `Provider::OpenSsl` elsewhere, which only Linux tests use. Connections keep
  SQLite's default rollback journal (`DELETE`) with `synchronous = FULL`; kora
  never touches `temp_store` (FR-016).
- **Evidence**: `scripts/apple.py`'s Release check fails if an app binary
  contains OpenSSL (`OPENSSL_` symbols or its version text), and a `kora-store`
  test on macOS asserts the provider kafkade-store accepted is CommonCrypto. The
  licence comments for `sqlcipher-src` and `foldhash` in `deny.toml` name
  `kora-store` too; SQLCipher's notice joins the distribution notices of #88.
- **Alternatives**: vendored OpenSSL on Linux, as rook does (a second crypto
  library in the lock, for tests only, which ADR-011 rejected); running Rust tests
  only on macOS (drops the Linux job).

## R4: kora's schema and the seven guarantees

> **Revision 1 (proposed)**: the commit semantics are restated to match `MemoryStore` exactly in [R14](#r14-commit-parity-with-memorystore-f2).

- **Found**: The runner applies numbered SQL steps, each in one transaction,
  marks the file in `application_id` with the set's name and keeps the step in
  `user_version`; it refuses another set (`AnotherSet`), an unmarked non-empty
  file and a newer step (`Ahead`). Steps may not contain `PRAGMA`, `BEGIN` and
  similar. `MemoryStore` checks a whole batch, then applies it under one write
  lock; any panic while committing closes it.
- **Decision**: One migration set, `kora-library`, whose step 1 creates the
  tables in [data-model.md](data-model.md). Its step number is kora's data
  version. `EncryptedStore` holds one connection behind a `Mutex`:
  1. **All or nothing**: `commit` runs one `IMMEDIATE` transaction; any error
     rolls it back.
  2. **Readable at once**: one connection, so a commit is visible to the next
     query.
  3. **Counters only rise**: checked against the stored counter inside the
     transaction.
  4. **Whole references**: foreign keys (`ON DELETE RESTRICT` from episodes to
     shows, `CASCADE` from listening and queue rows to episodes), plus the same
     batch checks `MemoryStore` makes (deleted rows exist; no row both written
     and deleted; an episode never changes show; each operation's show or
     episode exists afterwards).
  5. **Unique feeds**: a `feed_key` table with the equivalence key as its
     primary key and one row per distinct key per show, so one show may hold
     equivalent current and previous addresses but two shows can't.
  6. **Closed failure**: any SQLite error other than a constraint, or a panic
     while the mutex is held, closes the store; every later call returns
     `Unavailable`.
  7. **No text in errors**: `StoreError` is unchanged.

  A constraint failure or failed check is `Rejected` and leaves the store open,
  as the suite requires. Changes are applied with `kora_library::change::apply`,
  the function every store must use, and the store writes the episode's
  listening and queue rows back as `MemoryStore` does, including the empty queue
  entry an operation creates.
- **Not stored now**: the operation log and the unsubscribe marker that spec 004's
  data model planned for Stage 2. `LibraryStore` has no query for them,
  `MemoryStore` keeps neither, and only sync (#83) reads them; #83 adds them with
  its own migration step. Spec 004's data model gets a revision saying so.
- **Search**: folded titles are stored beside titles, made with
  `kora_library::search::fold` when a row is written. A future change to folding
  adds a migration step that clears them, and opening fills any missing ones in
  Rust in one transaction; a test with fixed titles fails if folding output
  changes, so the step isn't forgotten.
- **Step 1 frozen when**: the first build that saves merges (PR 3). Until then no
  library exists anywhere, so step 1 may still change with #105. A fingerprint
  test (`MigrationSet::fingerprints`) then guards it.
- **Alternatives**: one serialized blob per show (every change rewrites a show);
  a `refinery`-style library (kafkade-core decided every app uses its runner);
  storing the operation log now (unused, and its shape belongs to #83).

## R5: Keys across Rust and Swift

> **Revision 1 (proposed)**: zeroizing on every path and copies per attempt in [R17](#r17-one-interface-and-a-deterministic-planner-f5-f6-c4-c5-f12).

- **Found**: kafkade-crypt makes `LibraryId` (16 random bytes) and `DatabaseKey`
  (32, zeroized on drop). `KafkadeKeychain` is Swift only: `KeychainItem.databaseKey`
  names the item `database.<library_id>`, `.afterFirstUnlock` maps to
  `AfterFirstUnlockThisDeviceOnly`, items never sync, and `save` without
  `replacing` returns `alreadyExists` rather than overwrite. Reads report `found`,
  `missing`, `notAvailableNow`, `cancelled`, `authenticationFailed`,
  `noLongerUsable` or `failed(status)`. kafkade-core's design: "Swift only moves
  bytes and talks to Apple; every decision stays in Rust." UniFFI passes
  `Vec<u8>` through a `RustBuffer` that it frees without zeroing, and Swift's
  `Data` can't be zeroed reliably.
- **Decision**:
  - Rust makes the id and key (`kafkade_crypt::LibraryId::generate`,
    `DatabaseKey::generate`) and returns them once, in a `NewLibrary` record, so
    Swift can save the key. Rust never stores a key; Swift never makes one.
  - Swift saves with `replacing: false`, `availability: .afterFirstUnlock`
    (ADR-014), `faceID: .none` (D2 A). `alreadyExists` is a refusal, never an
    overwrite.
  - To open, Swift reads the item and passes the bytes straight to Rust, which
    checks the length, copies them into a `DatabaseKey` and zeroizes its
    `Vec`. Swift drops its `Data` at once and holds no key in any property.
  - No key, key-derived value or id-with-key pair appears in an error, log,
    `Debug` or Swift description; `kafkade-testkit`'s secrecy check covers every
    error text the tests can produce (C2).
- **Limit, reported upstream (P2)**: the `RustBuffer` and `Data` copies of a key
  aren't zeroed. Every Swift-and-UniFFI app has the same gap.
- **Alternatives**: Rust calling the Keychain through `security-framework`
  (kora's own key storage code, against FR-001); Swift making the key with
  `SecRandomCopyBytes` (kora's own key generation, against FR-001).

## R6: Finding the library at launch, and when to create one

> **Revision 1 (proposed)**: discovery now fails closed, creation is serialized across processes, and Q1's "no database" is defined, in [R13](#r13-fail-closed-discovery-and-serialized-creation-d1-d2-b2-b4).

- **Found**: Item names hold the library id, and `KafkadeKeychain` can't list
  items, so an app must know its id before it can ask for a key. kafkade-store's
  `create` needs an existing folder and refuses if any library file is there
  (L16); it builds the database under a temporary name, puts it in place in one
  step, then writes the key check, so a stop leaves no database or a complete one
  whose key check needs repair. The format: "A missing key never means a new
  library". rook keeps a selector file written last.
- **Decision**: A small plain **library pointer** file, outside the library
  folder, names the library and says whether creating it finished. It holds only
  the random id, no content and no key, and isn't excluded from device backups,
  so a restored device can tell it once had a library. Rust parses and writes
  its bytes and decides every step from what Swift found; Swift reads and writes
  the file, the folder and the Keychain. First launch, in order:
  1. Rust makes the id and key; Swift writes the pointer as `creating`.
  2. Swift saves the key item.
  3. Swift creates `libraries/<id>/`, applies protection and backup exclusion,
     and reads both back (R7).
  4. Rust creates the library and runs the migration set.
  5. Swift rewrites the pointer as `created`.

  Each later launch gives Rust the pointer, whether the library's database
  exists, and the key item's read result, and Rust returns open, create,
  continue an unfinished creation, or a refusal
  ([contracts/launch.md](contracts/launch.md)). A pointer marked `created` whose
  database and key item are both gone (a restored or new device) starts a new
  library with a new id and tells the listener why. Every other missing piece is
  a refusal.
- **Decided (Q1, 2026-12-29, maintainer: safest against leakage)**: Continuing an unfinished creation (pointer `creating`, no
  database) reuses that creation's own key item if step 2 saved it. FR-004 reads
  "never while either exists". The plan proposes that a key item made by the same
  unfinished creation doesn't count, because its database never existed and no
  data was ever encrypted with it; otherwise a stop between steps 2 and 4 leaves
  kora refusing forever, against Story 2's scenario 3.
- **Alternatives**: the id in the folder name only (a deleted folder would look
  like a first launch, so kora would create beside a surviving key); the pointer
  in `UserDefaults` (`apple.py` forbids it, and preferences must hold no library
  state); the pointer in a Keychain item (not in the vault format's item list,
  and not restored to a new device, so restores couldn't be explained); writing
  the pointer last, as rook does (a stop before it leaves an orphan key item kora
  can never find).

## R7: The library folder, protection and the app switcher

> **Revision 1 (proposed)**: `FolderProtection` is defined, read-only first and failing closed, and the presentation sites are named, in [R18](#r18-folder-protection-and-the-cover-c3-c6).

- **Found**: `KafkadeProtection.FileProtector` applies a class to a folder and
  everything in it (new files inherit it on iOS), excludes the folder from device
  backups and reads both back; on macOS `protect` returns `notSupported` and
  `inspect` reports no class. The iOS Simulator reports no class, so kafkade-core
  hasn't checked classes on a device yet. `coverWhenInactive` covers content
  whenever the scene isn't active. ADR-014 chose
  `completeUntilFirstUserAuthentication`, pending a device measurement (#81).
- **Decision**: The folder is
  `Application Support/kora/libraries/<library_id hex>/`, holding `library.db`,
  its journal and `library.db.kchk`; the pointer is
  `Application Support/kora/library-pointer`. At every launch, before reading the
  key, Swift applies `completeUntilFirstUserAuthentication` and backup exclusion
  again and reads both back; any entry without exclusion, or on iOS without that
  class, refuses to open with its own reason. On the Mac the class is reported as
  not supported, which counts as required; exclusion is still checked. On iPhone
  the root view and every sheet use `coverWhenInactive` with a plain kora cover;
  the Mac keeps window restoration off (spec 004) and gets no cover, so an
  inactive window still shows its content.
- **Device measurement**: locked playback doesn't exist yet (#79), so on the
  maintainer's iPhone the measurement is that the class reads back on the device
  and that the library opens after a restart and one unlock
  ([quickstart](quickstart.md)). Opening while locked, before and after the first
  unlock, is measured once #79 can wake kora then. A result against ADR-014
  reopens it.
- **Alternatives**: `complete` (no saving while locked, which locked playback
  will need); covering on the Mac too (hides a visible window whenever another
  app is active).

## R8: The shared checks and their cost

> **Revision 1 (proposed)**: outcome oracles, kora-owned stop points, stop counting, scan scope and the Debug fixture are revised in [R15](#r15-interruption-oracles-stop-points-and-counting-f3-c1-f13-b5) and [R16](#r16-scan-scope-diagnostics-and-the-debug-fixture-f4-e3-f8).

- **Found**: `kafkade-testkit` runs an operation in a child process and stops it
  at named points and at seeded ticks from SQLite's progress handler, which only
  code holding the connection can install; it then scans for markers and secrets
  and runs the test's check. 32 seeded runs per test by default
  (`KAFKADE_TESTKIT_RUNS`). Points inside `create`, `open` and the runner are
  kafkade-store's own tests. `kafkade-scan` scans an app container. kora's
  `scripts/trust_scan.py` already scans the simulator container for the UI tests'
  sentinels after `apple.py test`.
- **Decision**:
  - **Rust (every PR, Linux and macOS)**: a `cfg(test)` module
    `crates/kora-store/src/tests/shared_checks.rs`, which can reach the
    connection. C1 and C2: a scripted session with a marker in every title,
    description, address, chapter and search, then `scan::Scan` over the folder
    and its temporary folder with the made-up key and id as secrets, and
    `secrecy::check` over every error and `Debug` text. C3 and C4: one
    `Interruption` each for create, open with repair, add a show, refresh, an
    import-sized batch, each kind of listener operation, and remove; points
    before and after each commit, ticks on the connection, a witness on the
    database, and a check that reopening gives open, needs repair or a listed
    refusal with the state before or after the change.
  - **SC-002**: each test's summary counts its stops; the evidence run sets
    `KAFKADE_TESTKIT_RUNS=128` to pass 1,000 in total on macOS and on Linux. CI
    keeps the default, about 300 stops a run.
  - **Apps**: after the UI tests, `apple.py test` runs `kafkade-scan` (installed
    from the `v0.2.2` tag, like XcodeGen, pinned by tag and lock) over the
    simulator container with the UI tests' sentinels and the made-up test key
    (Q6), and keeps `trust_scan.py` for spec 004's sentinels.
- **Decided (Q6, 2026-12-29, maintainer; see plan.md § Open questions)**: to scan the container for the key, the UI tests need a key they
  know. Proposed: the Debug-only UI test support gives kora a made-up id and key
  and its own Keychain service, and erases that service's item and the test
  folder at launch; the Release check proves none of it ships. The alternative is
  to cover C2's key scan in Rust only.
- **Alternatives**: interruption tests from Swift (can't stop a real process
  inside Rust at a tick); 1,000 stops on every CI run (minutes on every PR for
  no new coverage).

## R9: The apps

> **Revision 1 (proposed)**: the UniFFI `Library` gets an explicit backend, and memory stores stay out of shipped builds, in [R19](#r19-backends-release-checks-and-evidence-gates-c2-f11-f9-b1-f10).

- **Found**: `LibraryService` creates `Library.inMemory()`; `LibraryModel` shows
  `failure` on every screen; `SavedNotice.swift` holds spec 004's notice.
  `KoraKit` links `kora_ffi` statically; SQLCipher on CommonCrypto then needs
  `Security` and `CoreFoundation` at link time. `KeychainItem` requires an access
  group, which must be in the app's entitlements; on the Mac the data-protection
  Keychain needs a signed app. `apple.py` forbids `UserDefaults`, `SQLite` and
  other stores in app sources, and checks Release builds for test-only code.
- **Decision**:
  - `kora-ffi`: `Library.open(...)` and `Library.create(...)` constructors, a
    `new_library()` function, `plan_launch(...)` and pointer helpers
    ([contracts/library-boundary.md](contracts/library-boundary.md)).
    `Library.in_memory()` stays only until PR 3, then is removed, so no code path
    can turn a refusal into an empty library.
  - `KoraKit`: a `LibraryVault` that runs [launch](contracts/launch.md) with
    `SystemKeychain` and `FileProtector`; `LibraryModel` gains a `startup` state:
    opening, waiting for first unlock, refused with a reason, or open with
    notices. `KoraKit`'s tests use `KafkadeTestSupport`'s Keychain double and real
    SQLCipher in a temporary folder.
  - Entitlements: both apps get
    `keychain-access-groups = $(AppIdentifierPrefix)$(KORA_BUNDLE_ID)`, repeated
    in an Info.plist key `KoraKeychainAccessGroup` that `LibraryVault` reads; a
    missing group is a refusal, never a fallback.
  - Spec 004's notice is replaced (PR 3) by FR-005's: the library lives only on
    this device until backups exist. No Face ID (D2 A).
- **Decided (Q4, 2026-12-29, maintainer; see plan.md § Open questions)**: On the Mac, a Keychain access group needs a signed app with a
  team. CI builds the Mac app unsigned and runs no Mac UI tests, so the Mac
  saving path is proved by `KoraKit` host tests (double) and the manual checks on
  a team-signed build.
- **Alternatives**: keeping `in_memory()` as a fallback for previews (a path from
  failure to an empty library); `KafkadeKit` in `apple/project.yml` (puts
  `Package.resolved` in the ignored Xcode project).

## R10: Refusals and messages

> **Revision 1 (proposed)**: the order of opening and the limits on byte-identical refusals are in [R13](#r13-fail-closed-discovery-and-serialized-creation-d1-d2-b2-b4) and [R20](#r20-refusal-preflight-and-messages-f1-b3); exact upstream types in [R17](#r17-one-interface-and-a-deterministic-planner-f5-f6-c4-c5-f12).

- **Found**: kafkade-store's `OpenError` covers L1–L18 and its
  `UnsafeEngine::TemporaryFiles` L19–L20; `StoreError` covers the runner. Spec D3
  A allows only "Try again" and "Get help". rook found that busy contention after
  the first read surfaces as a runner error with `SQLITE_BUSY`, and that a journal
  is repaired before the runner can check the library.
- **Decision**: Rust maps every result to a `Refusal` category
  ([contracts/refusals.md](contracts/refusals.md)); Swift owns the wording, one
  message per category, with no path, key, id or content. `Busy` is retried once
  after a second before it is shown. A journal repair (L13) and a key-check
  repair (L10) open the library with a notice; the key check is repaired only
  after the runner accepts the library.
- **Decided (Q5, 2026-12-29, maintainer; see plan.md § Open questions)**: what "Get help" shows: an in-app page that says the library is
  still on the device and not to delete kora, linking to kora's wiki at
  `https://kora.kafkade.com` (to be built in kafkade/app-sites). No network request
  unless the listener follows the link.

## R11: Ordering and the #105 gate

> **Revision 1 (proposed)**: merge, evidence and distribution are recorded separately in [R19](#r19-backends-release-checks-and-evidence-gates-c2-f11-f9-b1-f10).

- **Found**: This branch was cut before spec 004 PR 1 merged and before PR 2
  (#121). FR-017: no build that saves may ship before #105 closes with its ADR
  accepted. No Apple distribution path exists (R-12).
- **Decision**: Before PR 1, `main` (with #121 merged) is merged into this branch
  by the maintainer. PRs 1 and 2 add the store and the plumbing without any app
  saving; PR 3, which switches the apps to the encrypted library and removes
  spec 004's notice, merges only after #105 closes. No feature flag: the gate is
  the merge order, which the plan's delivery table and PR 3's checklist state.
- **Decided (Q2, 2026-12-29, maintainer; see plan.md § Open questions)**: confirm this gate rather than a build-time switch.
- **Decided (Q3, 2026-12-29, maintainer; see plan.md § Open questions)**: the vault format is version 0, "for test data only", and the
  threat model asks for kafkade-core's Phase 4 outside review "before kora holds
  real data". PR 3's builds hold whatever the maintainer adds. Confirm that alpha
  saving builds are for the maintainer's own testing until Phase 4, or set
  another rule.

## R12: Pilot report entries (FR-018)

- **Decision**: `pilot-report.md` in this folder collects each case kafkade-core
  didn't cover, as rook did; the maintainer posts it to kafkade-core#25 or asks an
  agent to. Entries known at planning:
  - **P1**: No way to find a library's id at launch or to tell a restored device;
    kora adds its own pointer (R6). Shared guidance or a helper would keep apps
    alike.
  - **P2**: Keys cross Swift and Rust in `RustBuffer` and `Data`, which aren't
    zeroed (R5).
  - **P3**: `KafkadeKeychain` can't list items, so an orphaned key item from an
    abandoned creation can't be found (R6).
  - **P4**: A journal is repaired before the runner can say whether it accepts
    the library (rook's case 5, seen again).
  - **P5**: Busy after the read-only check surfaces as a runner error (rook's
    case 6, seen again).
  - **P6**: `KafkadeProtection` reports nothing on the Mac but backup exclusion;
    whether macOS needs anything more isn't stated.
  - **P7**: How an app reads its access group at runtime isn't in the
    conventions (rook's R9, seen again).
  - **P8**: kafkade-store's `rusqlite` uses default features (rook's case 1); in
    kora the trust lab already locks them, so no new allowance was needed.

## Revision 1 (proposed 2026-12-29 after independent review; not yet accepted)

R13 to R20 answer the independent review of 2026-12-29 (finding IDs in each
heading). They replace the parts of R4 to R12 that the notes above point to;
everything else in R1 to R12 stands. Q1 to Q8 and D1 to D4 are unchanged.

## R13: Fail-closed discovery and serialized creation (D1, D2, B2, B4)

- **Found**: Row 1 of the first launch table created a library whenever the
  pointer was missing, without looking for surviving library files; row 10
  looked only at one database and key. Writing the pointer in one step stops a
  torn file, not two processes: two Mac processes could both decide "create
  first", save two keys and make two libraries, the last pointer winning.
  `KafkadeKeychain` can't list items, so a key item whose pointer and folder are
  both gone can't be seen. kafkade-store's `create` builds an encrypted scratch
  database named `library.db.creating-<random>` (with its `-journal`) before
  putting `library.db` in place, writes `library.db.kchk` after it, and removes
  scratch leftovers itself. A device-only key item comes back with an encrypted
  backup restored to the same device, but not to another device.
- **Decision (D2)**: every launch takes an exclusive advisory lock
  (`flock(LOCK_EX)`) on the empty file `Application Support/kora/launch.lock`
  before it gathers any fact, and holds it until the step it decided is
  finished: the pointer is published as `created`, the library is open, or a
  refusal is shown. All facts are read under the lock. A lock not granted within
  five seconds is `Busy`. The system releases it when a process dies, so a stop
  never leaves it held. The pointer marked `creating` is synced to disk (write
  beside, sync the file, rename, sync the folder) before the key item is saved.
- **Decision (D1)**: discovery fails closed. Facts include the names in
  `libraries/` and in the library's folder, not only one database's presence, and
  any value that can't be read is its own fact, never "absent":
  - **Create first** only when the pointer is missing **and** `libraries/` is
    missing or empty. A missing pointer beside anything in `libraries/` is
    refused (`LibraryWithoutPointer`).
  - With a pointer, `libraries/` may hold only that library's folder; anything
    else is refused (`UnexpectedFiles`).
  - **Start again** (pointer `created`) only when the library's folder is
    missing or completely empty, its key item is definitely `missing`, and
    `libraries/` holds nothing else. The empty folder of the old id is removed
    under the lock before the new pointer is written; nothing else is deleted.
  - A folder that has any of `library.db`, `library.db-journal`,
    `library.db-wal`, `library.db-shm` or `library.db.kchk`, or a name kora
    doesn't know, is evidence of a library: it is opened or refused, never
    replaced.
- **Decision (B2)**: for Q1, "no database" means the library's folder holds no
  `library.db`, no journal, `-wal` or `-shm` for it and no `library.db.kchk`;
  only kafkade-store's scratch files (`library.db.creating-*` and their
  `-journal`) may be there, because they were never the published library and
  `create` removes them. Any key check or journal without a database means a
  database was published and later lost: refused (`LibraryMissing`). Under that
  definition the unfinished creation finishes with the key item it saved, for
  the same id; kora never makes a second key beside a found one.
- **Decision (B4)**: the pointer is non-secret but correlatable metadata: it
  shows that kora had a library on this device, its random id and whether
  creating finished, and it is in device backups on purpose. The threat model
  says so. A **new-device** restore has the pointer only: kora starts again with
  the notice. A **same-device** encrypted restore also brings back the key item
  but not the folder: refused as `LibraryMissing` (spec edge case "key item
  exists but folder doesn't"); the listener's escape, until #85, is deleting
  kora, which removes the pointer with the app's container. Restores are
  checked on real backups, recorded apart from the Debug simulation.
- **Limit (P3)**: a key item whose pointer and folder are both gone (for
  example after deleting kora) can't be found; kora creates a new id beside it.
  That key protects nothing, because no library file is left.
- **Alternatives**: a pointer written last (orphans); a Keychain marker item
  (not in the vault format); in-process locking only (doesn't cover two copies of
  kora on the Mac).

## R14: Commit parity with `MemoryStore` (F2)

- **Found**: `MemoryStore` (`crates/kora-library/src/memory.rs` on `main`)
  accepts `Unsubscribe` without its show, requires `Subscribe`'s show to exist
  after the batch, applies only episode operations to listening and queue
  registers, sets the counter for every change, and checks feed uniqueness
  against the shows that exist after the whole batch. R4's commit text rejected
  changes whose show no longer exists, and inserting feed keys show by show
  could refuse a valid reassignment depending on write order.
- **Decision**: `EncryptedStore::commit` follows `MemoryStore`'s check and apply
  order exactly ([data-model.md § Commit](data-model.md#commit)):
  `Subscribe` needs its show after the batch; `Unsubscribe` needs nothing and
  changes only `library.counter`; episode operations need their episode after
  the batch and update its rows through `change::apply`. Feed keys of every
  deleted and every written show are removed first, then all written shows' keys
  are inserted, so a primary-key conflict means two shows share a key in the
  final state. Tests: a mixed batch with `Unsubscribe` and its show's deletion,
  and a reassignment of an address between two shows in both write orders.

## R15: Interruption oracles, stop points and counting (F3, C1, F13, B5)

- **Found**: kafkade-store's own stop points compile only in its unit tests
  (`create.rs` and `files.rs`, `cfg(test)`), so they never fire in kora's
  builds. Ticks reach only connections kora holds. The shared C3 check accepts
  an expected refusal, but SC-002 demands intact, recoverable data.
  `Summary.ticks` counts reachable ticks; the stops run are `points + runs`.
- **Decision**:
  - **Kora-owned points**, `cfg(test)` only, named `kora:before-create`,
    `kora:after-create`, `kora:after-migrate`, `kora:before-open`,
    `kora:after-open`, `kora:before-commit` and `kora:after-commit`, plus the
    first-launch steps simulated in Rust (`kora:pointer-creating`,
    `kora:key-saved`, `kora:folder-made`, `kora:pointer-created`). Ticks come
    from SQLite's progress handler on the connection kora holds: migration,
    folded-title fill and commits. Steps inside `create`, `open` and the runner
    are kafkade-store's own tests' (its `create.rs` and `open.rs` `interrupted`
    modules); kora cites them and doesn't claim them.
  - **Oracles per operation**: for every change to an existing library (add,
    refresh, import-sized batch, each listener operation, remove), reopening
    must open, with or without a repair notice, and hold exactly the state
    before or after; a refusal or a missing library fails the run. For first
    creation, a stop before publication must lead to "continue creating" with
    no second library (testkit's `may_be_empty`), and after it to an empty,
    migrated library. For opening with a journal to repair, the state before.
  - **Counting**: only runs over changes to an existing library qualify for
    SC-002. Each qualifying test's `Summary` gives `points + runs`; at least
    1,000 per platform, totalled separately for macOS and Linux.
  - **Cost (B5)**: ordinary CI keeps 32 seeded runs per test and reports the
    measured stops and wall time in PR 1. The evidence run is a named command,
    `KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes`,
    run once per platform for the record, not in every CI leg.

## R16: Scan scope, diagnostics and the Debug fixture (F4, E3, F8)

- **Found**: the scanner searches each secret's raw, hexadecimal, base64 and
  decimal forms, so treating the library id as a secret fails on its own folder
  name and pointer. `secrecy::check` searches only the secrets it is given, so
  content and paths in errors go unseen unless they are given too. The Debug
  fixture planned for Q6 was erased at every launch, which would destroy what
  relaunch tests inspect.
- **Decision (F4)**: scans use the database key as the only secret, with content
  markers; nothing is excluded from the scan. The library id is checked apart:
  the pointer must equal its exact format and the folder names must be exactly
  the expected ones, and every diagnostic text is checked for the id.
- **Decision (E3)**: diagnostics tests run over every error, `Debug`,
  `Display`, nested source and UI message the tests produce, in Rust and Swift,
  with the key, the id, content sentinels (a title, a private address with its
  credential, a search, a chapter title) and the test's folder path as
  secrets (each at least 16 bytes). Upstream and Foundation errors are reduced to
  categories at once and never kept, logged or passed on.
- **Decision (F8)**: the Debug fixture (Q6) lives in its own namespace, the
  folder `Application Support/kora-uitest/` and the Keychain service
  `kora.library.uitest`, and is reset only when a test's setup launches kora with
  `--kora-ui-test-reset`; relaunches keep it. The reset refuses unless both the
  path and the service are the test ones. PR 2's container scan is plumbing over
  an in-memory session; from PR 3 the scan is accepted only after
  `apple.py` has seen a non-empty `library.db` in the fixture's folder.

## R17: One interface and a deterministic planner (F5, F6, C4, C5, F12)

- **Decision**: [contracts/library-boundary.md](contracts/library-boundary.md)
  is the one authoritative Rust ↔ Swift interface; launch and data-model use its
  names.
  - **Staged discovery (C5)**: Swift reads the pointer's bytes and Rust's
    `read_pointer` returns `PointerRead`; only then does Swift gather the
    folder, protection and key facts for that id. Every fact has explicit
    unreadable values, and `plan_launch` refuses any combination its table
    doesn't list.
  - **Deterministic (F5)**: `plan_launch` is pure. It never makes ids or keys;
    the step says what to make, and Swift calls `new_library_id()` or
    `new_database_key()` only then. Both can fail; failure is the refusal
    `NoRandomness`. `Open` carries `mark_created`, so marking the pointer is
    Rust's decision. One constructor form: `Library.create(folder, key)` and
    `Library.open(folder, key)`. The `NewLibrary` record is withdrawn.
  - **Notices (F6)**: store notices (`OpenNotices.journal_repaired`,
    `OpenNotices.key_check_repaired`) come from `Library.notices()`; the startup
    notice (`StartupNotice.started_again`) is written into the pointer when
    starting again and cleared only after the listener dismisses it, so a stop
    before it is seen can't lose it.
  - **Keys (C4)**: inbound key bytes are wrapped in a zeroizing owner before
    the length is checked, on every path including errors; Swift keeps key
    `Data` only for the one call, never in state or across retries. Each attempt
    makes one `RustBuffer` and one `Data` copy, unzeroed (P2).
  - **Exact upstream types (F12)**: `create` returns `kafkade_store::Library`
    (no notices); `open` returns `Opened { key_check, repaired }`;
    `repair_key_check` returning `Ok(())` sets `key_check_repaired`, and an error
    sets nothing and is retried next launch. Runner errors are matched by
    variant; for `StepFailed` and `Database`, only the SQLite extended code is
    read (`SQLITE_BUSY` is `Busy`, others `Failed`) and the error is dropped.
    The one `Busy` retry is `LibraryVault`'s, tested there.
  - **Unlock wording (C5)**: iPhone "Unlock your iPhone to open your library";
    Mac "kora can't read its key yet. Try again after you sign in."

## R18: Folder protection and the cover (C3, C6)

- **Found**: `FileProtector.inspect` returns an empty map when the folder can't
  be read; the Simulator reports no class; macOS reports no class and
  `protect` returns `notSupported`. `libraryPresentations()` exists on the
  spec 004 branch (`apple/Shared/LibraryView.swift:289` on
  `004-podcast-library`, used by `apple/Kora/KoraApp.swift:16` and
  `apple/KoraMac/KoraMacApp.swift:35`), so the seam the review asked for is
  there; it presents two sheets (`LibraryView.swift:189`, refresh failures;
  `:256`, add a show) and two alerts (`LibraryView.swift:264`, removing a named
  show; `AddShowView.swift:68`).
- **Decision (C3)**: `FolderProtection` in `KoraKit` has two calls. `check`
  is read-only: it needs the folder's own entry in the inspection (an empty or
  rootless map is `unreadable`), every entry excluded from backups, and, on an
  iOS device, every entry `completeUntilFirstUserAuthentication`. On the iOS
  Simulator, an unreported class is accepted and recorded as "class unreported",
  never as device evidence; on the Mac the class isn't reported and exclusion is
  still required. `apply` runs only on a step that opens or creates: protect and
  exclude, `failed` refuses with `NotProtected`, then `check` again must say
  `held`.
- **Decision (C6)**: the cover is applied to the iPhone root and, through one
  `KoraSheet` wrapper, to every sheet; alerts that name library content are
  dismissed when the scene stops being active. `apple.py`'s source check
  rejects a raw `.sheet(` or `.fullScreenCover(` in `apple/Shared` outside the
  wrapper, so later presentations inherit the cover.

## R19: Backends, Release checks and evidence gates (C2, F11, F9, B1, F10)

- **Decision (C2)**: `kora-ffi`'s `Library` holds `Store`, an enum with
  `Encrypted(EncryptedStore)` and `Memory(MemoryStore)`, implementing
  `LibraryStore` by delegation; existing `memory_store()` test helpers move to the
  enum. In PR 3, the exported `in_memory()` is removed and `Memory` compiles only
  with a new `kora-ffi` feature, `memory-backend`, which only `kora-ffi`'s tests
  enable and `apple.py` never does, Debug or Release.
- **Decision (F11)**: Release checks look at what is linked, not only at
  strings: `cargo tree -e normal` for each Apple target and variant must show no
  `openssl-sys`, `openssl-src` or `kafkade-testkit`, and no `memory-backend`;
  `KoraKit/Package.swift` must give `KafkadeTestSupport` only to test targets;
  both final apps must lack OpenSSL, `KeychainDouble`, `kafkade_testkit` and
  `MemoryStore` symbols; the provider test proves CommonCrypto at runtime.
  Debug presence controls stay only for deliberate Debug hooks (the UI test
  support, the fault sentinel); the string scanners get positive fixtures in
  `scripts/test_apple.py` instead.
- **Decision (F9)**: app evidence waits for what it needs: import for spec 004
  PR 3, Up Next and played state for spec 004 PR 4, positions for the player
  (#79), since spec 004's Debug position hook changes only what is shown. Rust's
  reopening tests prove positions meanwhile. Manual 2 gains the Mac restart.
- **Decision (B1)**: three records, kept apart: **merge** (PR 3 after #105),
  **evidence** (each item Pass or Blocked; the signed Mac path stays Blocked
  until the team ID exists), and **distribution** (none exists, R-12; until
  kafkade-core's Phase 4, saving builds run only on the maintainer's devices
  with the maintainer's own test data, which the maintainer confirms on PR 3's
  checklist).
- **Decision (F10)**: FR-005's notice is unconditional. The export sentence is
  added by whichever of spec 004 PR 3 and spec 006 PR 3 merges second, with its
  test; spec 004's revision says so.

## R20: Refusal preflight and messages (F1, B3)

- **Decision (F1)**: opening classifies before it writes:
  1. facts read under the lock, read-only, including `FolderProtection.check`;
  2. a refusal step stops here, having written nothing in the library's folder
     or the Keychain;
  3. `open` with `Repair::Refuse`, then `MigrationSet::progress` read-only:
     `Ahead`, another set or an unmarked file is refused, nothing written;
  4. only then `FolderProtection.apply` if not held, the migration, and the
     key-check repair;
  5. if step 3 found `NeedsRepair`, `open` again with
     `Repair::AllowIfKeyCheckMatches` (the L13 rollback), then step 3's check.
  The one case v0.2.2 can't classify without writing is a library that needs
  journal repair **and** turns out newer or not kora's: SQLite's rollback (which
  loses no committed data) happens before kora can read its header. It is
  refused after the rollback, tested, stated in FR-008 and SC-003 as the
  exception (proposed spec change), and reported upstream (P9). A failure while
  the pointer says `creating` is a resumable creation, not a refusal of an
  existing library.
- **Decision (B3)**: each `Refusal` category has one message; vault-format rows
  are grouped only where the listener can do the same thing
  ([refusals](contracts/refusals.md)). Get help is always offered; Try again only
  where trying again can change the result; nothing else, ever (D3 A). Get help
  doesn't claim the library is present or unchanged; it says kora hasn't deleted
  or replaced anything while trying to open it.

## R12 addendum: pilot report entries from Revision 1

- **P9**: A library that needs journal repair can't be classified (newer, other
  set) before SQLite's rollback; an API reporting `user_version` and
  `application_id` from the journal's original page 1 would avoid it (with P4).
- **P10**: `create` returns no notice structure, and runner errors carry raw
  `rusqlite::Error`s; a category-only error type would keep apps from handling
  raw SQLite text.
- **P11**: Nothing shared says how to serialize discovery and creation across
  processes; kora uses its own lock file.
- **P12**: `FileProtector.inspect` returns `[:]` for an unreadable folder, which
  looks like an empty one; the Simulator reports no class.
- **P13**: The scanner treats every secret in all encodings, so a library id
  that appears in file names can't be a secret; guidance on ids would help.

## Revision 1, round 2 (proposed 2026-12-29; not yet accepted)

R21 to R27 answer the second review round. Each finding was checked against the
cited source and stands. They narrow R13 to R20 where they say so; Q1 to Q8 and
D1 to D4 are unchanged.

## R21: Classify, then maintain; what each failure may change (round 2, items 1 and 2)

- **Found**: R20 let `Open` migrate, repair the key check, fill folded titles and
  apply protection before it could return `NotProtected`, and
  `FileProtector.protect` sets entries one by one, so it can fail part way
  (kafkade-core `swift/Sources/KafkadeProtection/FileProtector.swift:18–30`).
  `open` with `Repair::Refuse` returns a writable connection after its
  read-only probe (`crates/kafkade-store/src/open.rs:40–70, 141–153`); a WAL-mode
  database creates and checkpoints `-wal` and `-shm` files around such a
  connection.
- **Decision**: opening has two phases.
  - **Classify (writes nothing)**: the facts, then `open` with `Repair::Refuse`,
    then `PRAGMA journal_mode` and `MigrationSet::progress` on that connection,
    which only read. kora's libraries are always in SQLite's rollback-journal
    mode (kafkade-store creates them so and kora never changes it), so any
    `library.db-wal` or `library.db-shm` is refused before opening
    (`UnexpectedFiles`), and a `wal` journal mode found after opening is refused
    at once (`NotKoraLibrary`) and the connection closed without a write. Only a
    `NeedsRepair` result leads to the repair open, the one stated exception (P9).
    Every refusal decided in this phase is a no-write refusal (FR-008, SC-003).
  - **Maintain (an accepted library; may write)**: the migration (each step all
    or nothing), the key-check repair (kafkade-store replaces it in one step),
    the folded-title fill (one transaction), then `FolderProtection.check` and,
    only if not held, `apply` and `check` again. A failure here isn't a refusal
    of an unopenable library: the library closes with its category, and
    [refusals.md § After maintenance began](contracts/refusals.md#after-maintenance-began)
    says what may have changed (completed migration steps stay, a failed step is
    rolled back; the key check is old, new, or beside a `.kchk.tmp-` leftover;
    the fill is complete or absent; protection may be applied to some entries,
    only toward the required class and exclusion). None deletes or replaces
    library data.
- **Unverified (P14)**: whether a WAL-mode vault with no sidecar files is left
  byte-identical after the classify phase's open and close. kora never makes one,
  so it can only arrive from outside. `incoming_wal_vault_is_refused_unchanged`
  decides it; if the bytes change, that case joins FR-008's exception (proposed
  spec change 5) and P14 asks kafkade-core for a read-only classification API.
- **Tests**: a `FolderProtection` fake failing part way; a test migration set
  whose second step fails; a key-check repair that fails; a fault in the fill;
  each checks the state the contract lists.

## R22: Proof of a local, unfinished creation (round 2, item 3)

- **Found**: the pointer is in device backups, so a backup taken mid-creation
  restores `creating` with, on the same device, its key item; with no folder,
  R13's row 20 would create an empty library with that key. Encrypted scratch
  files (`library.db.creating-*`) prove a key was used
  (`crates/kafkade-store/src/create.rs:38–54`).
- **Decision**: a **creation marker**, the empty file `kora-creating` inside the
  library's folder (excluded from backups), written and synced after the folder
  is protected and **before** the key item is saved, and removed only after the
  pointer says `created`. Q1's continuing with a saved key now needs the
  `creating` pointer, the same id, the marker, and no database, journal or key
  check: proof that this device began the creation and never finished it. A
  `creating` pointer without the marker means it came from a backup: with a key
  item, refused (`LibraryMissing`); with none, start again (nothing exists to
  replace). Scratch files without a key item are refused (`KeyMissing`).
  This narrows Q1's conditions; it doesn't change the decision.

## R23: kafkade-store's key-check leftovers (round 2, item 4)

- **Found**: kafkade-store writes `library.db.kchk.tmp-<16 hex>` before renaming
  it over the key check, in `create` and in `repair_key_check`, and removes
  leftovers only on its next key-check write
  (`crates/kafkade-store/src/files.rs:156–163, 193–218`; `open.rs:195–216`).
- **Decision**: that exact pattern is a known name. Beside a database it is a
  recovery leftover: the library opens, and the next key-check write removes it.
  Without a database it is evidence a library was published: refused
  (`LibraryMissing`). kafkade-store has no stop point kora can reach between the
  write and the rename, so the test makes the leftover with the exact name pattern
  beside a real library, and P14 asks for a public list of a library's files
  (rook's case 4, again).

## R24: Owning the library while it is open (round 2, item 5)

- **Found**: the launch lock was released after opening, and kafkade-store's
  connection is an ordinary read-write one (`open.rs:141–153`), so a second copy
  of kora on the Mac could open the library while the first sits idle, contrary
  to the spec's edge case.
- **Decision**: the lock becomes the **library lock**: taken before the first
  fact is read and held for as long as the process has the library, released
  only when the library is closed or the process ends. A second copy waits up to
  5 seconds and then shows `Busy`, with Try again. Tests run a second process
  against an idle first one, against one in a write, and after the first dies.

## R25: Batches that write a show twice (round 2, item 6)

- **Found**: `MemoryStore` keeps the last write per show id when it checks
  feed uniqueness and applies writes in order, so the last wins
  (`crates/kora-library/src/memory.rs:254–273, 304–307` on `main`).
- **Decision**: `EncryptedStore::commit` first reduces `write_shows` and
  `write_episodes` to the last write per id, then checks and writes those.
  Parity test: show A written twice, its first address then claimed by show B.

## R26: The guard, tests and memory path across PRs (round 2, items 7 and 8)

- **Found**: the guard compares exact dependency maps
  (`scripts/check-boundaries.py:81–85` on `main`), so `kora-ffi` gaining
  `kora-store` in PR 2 needs the allow-list change in the same PR. `kora-ffi`'s
  integration tests call `Library::in_memory()` and `memory_store()`
  (`crates/kora-ffi/tests/library.rs:28, 180–193`), CI runs the workspace with
  and without features (`.github/workflows/ci.yml:82–85`), and `KoraKit`'s tests
  build `LibraryService()` (`LibraryServiceTests.swift:9–33`).
- **Decision**: PR 2's boundary task updates `kora-ffi`'s allow-list with a
  regression test. In PR 3, the `kora-ffi` tests move to the encrypted backend
  in temporary folders (they run in both Cargo runs); only the tests that need
  `MemoryStore`'s fault move to `tests/memory_backend.rs` behind `memory-backend`
  (all-features run only), and closed failure for the encrypted store stays in
  `kora-store`'s conformance run. `KoraKit`'s tests use an isolated encrypted
  fixture (temporary folder, the Keychain double). PR 3 proves both workspace
  runs pass and that neither final app, Debug or Release, links `MemoryStore`
  (final binaries, which are dead-stripped, not the static library).

## R27: App interruption evidence (round 2, item 9; F9)

- **Found**: the app scenario needed import, which spec 004 PR 3 may not have
  merged; a kill during a network wait proves nothing about a write; and
  `apple.py` scans only after all UI tests (`scripts/apple.py:592–617`).
- **Decision**: refresh evidence and import evidence are separate; import's is
  gated on spec 004 PR 3. A **write rendezvous**, Debug only: `kora-store`'s
  `write-rendezvous` feature, enabled only through `kora-ffi`'s
  `fault-injection` (Debug builds), pauses a commit inside its transaction, after
  its first write, when the batch has a show titled `KORA-UITEST-PAUSE`; the
  always-present export `ui_test_write_paused()` (constant `false` without the
  feature) lets the UI test support show a Debug label. `apple.py` then runs, in
  order: the UI test that starts the refresh, waits for the label and terminates
  kora; the check for a non-empty `library.db` and the container scan; and the
  UI test that relaunches without reset and finds the change complete or absent.
  The Release check proves the rendezvous code is absent.

## R12 addendum, round 2

- **P14**: no read-only way to classify a library (journal mode, set, step)
  before a writable connection, and no public list of a library's files and
  temporary names (`.creating-`, `.kchk.tmp-`).

## Revision 1, round 3 (proposed 2026-12-29; not yet accepted)

R28 to R33 answer the third review round; each finding was checked against its
source and stands.

## R28: The scratch database and Q1 (round 3, item 1)

- **Found**: kafkade-store's `create` writes an encrypted, empty scratch
  database (`library.db.creating-<16 hex>`, page 1 only) with the key and syncs
  it before publishing (`crates/kafkade-store/src/create.rs:40, 60–76`), so after
  that point "nothing was ever encrypted with that key" isn't literally true.
  The same `create` removes every `library.db.creating-*` file, its journal
  included, before it makes a new one (`create.rs:38`; `files.rs:174–189`).
- **Decision**: keep Q1's reuse, the maintainer's choice to leave no unused
  secret and never make a second key. The key may have encrypted only that
  unpublished scratch database, which holds no library content; it is discarded
  before the retry by `create`'s own leftover removal. A published database, a
  key check or a journal still refuses. `scratch_is_discarded_before_retry`
  proves it with a real scratch database made with the same key. FR-004's wording
  is refined to say so: proposed spec change 6, for the maintainer's approval.

## R29: Failure phases at the boundary (round 3, item 2)

- **Decision**: a failure carries its phase from Rust to Swift: **refused**
  (decided before any write; byte-identical), **creation failed** (a create step
  stopped: the pointer, folder, marker, key item, scratch or database may exist,
  and the next launch resumes by [launch](contracts/launch.md) rows 16 and 19–24),
  and **maintenance failed** (an accepted library; the changes
  [refusals](contracts/refusals.md#after-maintenance-began) lists). Rust's
  `OpenFailure` has the three variants, each with a category; Swift-side create
  steps (pointer, folder, marker, key save) report creation failed. Each phase
  has its own message framing, and tests assert the state before and after for
  each.
- **L10, one outcome**: a key-check repair that fails is a maintenance failure:
  the library closes and nothing more is written. Opening without a matching key
  check would leave any later interrupted write unrepairable, because
  kafkade-store repairs a journal only when the key check matches
  (`open.rs:41–50`). The next launch tries the repair again.

## R30: `kora-ffi`'s tests without the memory constructor (round 3, item 3)

- **Found**: `with_id_source` builds a `MemoryStore`
  (`crates/kora-ffi/src/library.rs:261–271` on `main`), and
  `preview_allocates_nothing` and `missing_randomness_changes_nothing` use it
  (`tests/library.rs:31–38, 167–168`); `a_fault_while_committing_closes_the_library`
  uses `in_memory()` and `memory_store()` (`:177–193`).
- **Decision**: two Rust-only constructors, never exported through UniFFI:
  `Library::open_with_ids(folder, key, ids)` over the encrypted store, in every
  build, for the ID-allocation tests; and `Library::memory_with_ids(ids)`, only
  with `memory-backend`, for the fault test. Each Cargo configuration's tests are
  named in [library-boundary.md](contracts/library-boundary.md).

## R31: The app rendezvous, armed once (round 3, items 4 and 5)

- **Decision**: the rendezvous pauses only when armed, once: the UI test
  fixture's launch argument `--kora-ui-test-arm-pause` arms it for the next commit
  writing the show titled `KORA-UITEST-PAUSE`, after the baseline was set up in an
  earlier launch, and it disarms when it fires. The ordered tests sit in their own
  class, skipped by the ordinary UI run (`-skip-testing`). `apple.py` runs them in
  order and, before scanning, requires that the app's process has exited and that
  the fixture's folder holds a non-empty `library.db` and its
  `library.db-journal`. The relaunch test compares every field a refresh can
  change, show by show and episode by episode, with the fixture's known state
  before and after the refresh.
- **Export**: `ui_test_write_paused()` returns `Result<bool, KoraError>`, as
  `apple.py`'s export check requires of every export (`scripts/apple.py:166–190`);
  so do `read_pointer`, `pointer_bytes` and `plan_launch`, which the contract had
  as non-throwing. Swift treats an error as "not paused".

## R32: First creation, stop by stop (round 3, item 6)

- **Decision**: the creation check stops at each boundary of the protocol in
  order and asserts the next step and the final counts (one library in
  `libraries/`, one key item for the pointer's id, none for any other):

  | Stop after | Next launch's step | Final |
  | --- | --- | --- |
  | nothing (before the pointer) | create first (row 4) | 1 library, 1 key item |
  | pointer `creating` | start again (row 24), new id | 1, 1 |
  | folder made and protected | start again (row 24), old empty folder removed | 1, 1 |
  | marker written | continue, make key (row 20) | 1, 1 |
  | key item saved | continue with it (row 19) | 1, 1, the same key |
  | scratch made (real scratch, placed) | continue with it (row 19); scratch removed | 1, 1, the same key |
  | `create` returned | open, mark created (row 16) | 1, 1 |
  | migrated | open, mark created (row 16) | 1, 1 |
  | pointer `created` | open, remove marker (row 11) | 1, 1 |
  | marker removed | open (row 11) | 1, 1 |

  kafkade-store's internal steps between scratch and key check are its own
  tests'.

## R33: Evidence details (round 3, important items)

- **WAL without sidecars**: the test also lists the folder at a `cfg(test)` point
  between each classify step and fails on any sidecar that appears, even
  briefly; P14 records the transient sidecars separately from the final bytes.
- **SC-001**: Manual 2 confirms networking is still off on each device before the
  first launch after the restart; each sub-case (imported shows, queue, played
  state, positions) keeps its own Blocked status until its gate opens.
- **SC-002**: each qualifying test prints `kora-shared-checks: <test> points=<n>
  runs=<n>` from its `Summary`, and the evidence command passes
  `-- --show-output`; the totals are summed from that output.

## Revision 1, round 4 (proposed 2026-12-29; not yet accepted)

R34 to R39 answer the fourth review round; each finding was checked against its
source and stands.

## R34: A matching key check before any write (round 4, item 1)

> **Round 5**: the repair's own `KeyCheckNewer` and `KeyCheckFine` results are settled in [R41](#r41-the-key-check-repairs-own-results-round-5-item-1).

- **Found**: maintenance migrated before it repaired a missing or wrong key
  check, so a stop during migration could leave a journal kafkade-store won't
  roll back, because it repairs a journal only when the key check matches
  (`crates/kafkade-store/src/open.rs:41–50`); a newer key check
  (`KeyCheckState::Unsupported`, `open.rs:90–95`) was let into writable use.
- **Decision**: after classification, the first maintenance step establishes a
  matching key check: `Matches` continues; `NeedsRepair` is repaired first, and a
  failed repair closes the library (`maintenance_failed`) before any other write.
  A **newer key check is refused** (`NewerKora`, nothing written): kafkade-store
  leaves it alone and can't repair a journal without a matching one, so any
  write would risk a library that can't be recovered after a stop; kora has no
  read-only library screens to offer instead, and a newer key check means a newer
  kora has had this library, as `NewerKora` says. Only then come migration,
  folded-title fill and listener writes. Tests: a stop during migration after a
  key-check repair, which reopens with the journal rolled back; a library with a
  newer key check, refused byte for byte.

## R35: Resuming a creation is its own mode (round 4, item 2)

- **Found**: between kafkade-store's `create` publishing the database and kora's
  migration, the database is unmarked and empty, which the runner reports as
  `Progress::Empty` (`runner.rs:78–91`; `create.rs:46–56`); rows 11 and 16 both
  opened with the same call, so a blank database behind a `created` pointer would
  have been migrated as if it were new.
- **Decision**: `Library.open(folder, key, mode)`, with `mode` `ordinary` or
  `resume_creation`. `plan_launch` gives `resume_creation` only for a `creating`
  pointer whose folder holds the creation marker (row 16, which now requires it);
  a `creating` pointer with a database and no marker is refused
  (`UnexpectedFiles`). `Progress::Empty` is accepted only in `resume_creation` or
  by `Library.create`; in an ordinary open it is refused as a new category,
  `IncompleteLibrary`, with nothing written. Tests: the stop just after
  publication resumes; the same blank database behind a `created` pointer is
  refused.

## R36: What a failing step itself may leave (round 4, item 3)

> **Round 5**: also the failing step's own cleanup of leftovers; see [R43](#r43-cleanup-by-the-failing-step-round-5-item-2).

- **Found**: kafkade-store publishes a new database by hard link and then removes
  the scratch name and syncs the folder, and replaces a key check by rename and
  then syncs the folder; either can fail after the new file is in place
  (`files.rs:193–218, 224–236`). `create` then writes the key check and opens the
  library, each of which can also fail after publication (`create.rs:46–56`).
- **Decision**: each failure contract lists the failing step's own possible side
  effects, not only those of earlier steps. A failed `create` may leave: nothing
  new; a published `library.db` with or without its scratch name; the database
  with a key check; or a complete, unmigrated library. A failed
  `repair_key_check` may leave the old key check, the new one, or a
  `.kchk.tmp-` leftover. Retries never infer state from the previous error: every
  retry, Try again included, starts launch again and re-reads the disk under the
  lock. Tests construct each post-failure state and check the next launch's
  step, before and after publication separately.

## R37: The conformance suite in every `kora-library` run (round 4)

- **Found**: `kora-library`'s own suite runs in every configuration today
  (`crates/kora-library/tests/store_conformance.rs:516`); moving it behind an
  opt-in feature would drop it from `--no-default-features` runs.
- **Decision**: `kora-library`'s integration tests enable the feature through a
  dev-dependency on the crate itself
  (`kora-library = { path = ".", features = ["conformance"] }`), which Cargo
  supports, so every run keeps the same tests; the guard's allow-list records
  that self dev-dependency. T007 compares the test list of both runs before and
  after the move. If Cargo or the guard can't take it, the fallback is to compile
  the module unconditionally, `#[doc(hidden)]`, since it does no I/O, and the
  plan gets a revision.

## R38: What the WAL test can claim (round 4)

- **Decision**: a listing between classify steps can't see a sidecar created and
  removed inside one kafkade-store call. The test claims only what its
  checkpoints and the final byte comparison show; transient files inside a call
  stay unverified and are recorded in P14.

## R39: Finishing an open, and the app's interrupted write (round 4)

> **Round 5**: "open finalization" is replaced by [R40](#r40-no-listener-writes-before-a-durable-created-pointer-round-5-item-4), and the rendezvous's page write by [R44](#r44-proving-the-apps-interrupted-write-round-5).

- **Open finalization**: after a successful `resume_creation` open, a failure to
  write or sync the pointer as `created` doesn't fail startup: the library stays
  open, and the next launch finds row 16 again and resumes (its migration is
  then already done). A failure to remove the creation marker is likewise
  retried at the next launch (row 11). Swift tests cover both.
- **Rendezvous**: a journal file alone doesn't prove an interrupted write. In
  rendezvous builds only, the paused commit first makes SQLite write changed
  pages to the database file (a one-page cache for that transaction), so the
  journal must be rolled back at the next open. The relaunch then requires the
  `journal_repaired` notice and exactly the state before the change. Import gets
  its own trigger: an OPML fixture whose show is titled `KORA-UITEST-PAUSE`,
  gated on spec 004 PR 3.

## Revision 1, round 5 (proposed 2026-12-29; not yet accepted)

R40 to R44 answer the fifth and final review round; each finding was checked
against its source and stands.

## R40: No listener writes before a durable `created` pointer (round 5, item 4)

- **Found**: R39 let the library stay open, writable, if rewriting the pointer
  as `created` failed. With the pointer still `creating` and the marker in place,
  a later loss of the database and its sidecars, with the marker and key item
  surviving, would match row 19 and create an empty library with the same key.
- **Decision**: a library is handed to the app, for listener writes, only after
  the pointer is durably `created`: written beside, synced, renamed, and the
  folder synced. A failure before the rename closes the library
  (`creation_failed` after `Library.create`, `maintenance_failed` after a
  `resume_creation` open), and the next launch resumes by row 16. After the
  rename, a failed folder sync is retried; if it keeps failing, the library
  closes the same way and the marker stays. The marker is removed only after the
  durable `created` pointer, which makes row 19 impossible; a failure to remove
  it doesn't fail startup and is retried at the next launch (row 11). Tests stop
  or fail before the rename and between the rename and the folder sync.

## R41: The key-check repair's own results (round 5, item 1)

- **Found**: `repair_key_check` rereads the key check; it returns `KeyCheckNewer`
  when that is a newer version and `KeyCheckFine` when it already matches
  (`crates/kafkade-store/src/open.rs:201–215`). The contracts treated both as
  ignorable.
- **Decision**: `KeyCheckNewer` closes the library as `maintenance_failed`,
  category `NewerKora`, before any migration or listener write, as L11 does at
  classification. `KeyCheckFine` means a matching key check exists: maintenance
  continues, with no notice. Test: `key_check_newer_during_repair`.

## R42: A blank library behind a hot journal (round 5, item 5)

- **Found**: in an ordinary open, a blank library with a matching key check and
  a hot journal from an interrupted first migration is rolled back before
  `progress` can report `Empty`, then refused `IncompleteLibrary`, whose message
  promised no change.
- **Decision**: that outcome joins the rollback exception (FR-008 and SC-003,
  proposed spec change 1, widened). `OpenFailure.rolled_back` marks every refusal
  that follows a rollback, and its message says the rollback happened instead of
  "nothing was changed". The same fixture is tested in both modes:
  `resume_creation` rolls back and resumes; `ordinary` refuses after the
  rollback.

## R43: Cleanup by the failing step (round 5, item 2)

- **Found**: `create` removes earlier `library.db.creating-*` scratch files and
  the key-check write removes earlier `library.db.kchk.tmp-*` files before
  writing (`create.rs:38–43`; `files.rs:174–201`); the cleanup can remove some or
  all of them and then fail, or succeed and the write then fail.
- **Decision**: the failure contracts permit the partial or complete removal of
  the recognized leftovers each step clears, besides what it may publish. These
  names never decide whether a library exists, except scratch without a key item
  (row 21) or without the marker (row 22); removing scratch can turn row 21 into
  row 20, which makes a key only because the old key item is already gone, so no
  second key appears beside an existing one. Test: a failure after cleanup with
  leftovers already present, in `failure_phases`.

## R44: Proving the app's interrupted write (round 5)

- **Decision**: in rendezvous builds the paused commit finalizes its statements
  and calls rusqlite's `Connection::cache_flush()` (rusqlite 0.44,
  `lib.rs:1059–1062`), so its changed pages reach the database file before the
  pause. `apple.py` hashes `library.db` after the baseline and requires a
  different hash, with a non-empty journal and the process gone, before it scans
  and relaunches. The oracle stays the `journal_repaired` notice and exactly the
  state before the change.

## R12 addendum, round 5

- **P15**: no shared way to resume an interrupted creation: after `create`
  publishes, an unmigrated library is indistinguishable from a blank one, so kora
  keeps its own pointer state, creation marker and open mode.
