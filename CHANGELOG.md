# Changelog

<!-- markdownlint-configure-file {"MD024": {"siblings_only": true}} -->

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Native iPhone and Mac apps, as development builds with no distribution yet.
  They open to an honest empty library, with no account, permission prompt or
  network use at launch. Preview a show from its `https` feed address: its
  title and episodes with dates and durations, a specific message for each
  failure, and nothing saved. iPhone on iOS 17 or later; Mac on macOS 14 or
  later with Apple Silicon (spec 002, ADR-010).
- A tested, panic-safe boundary between the shared Rust core and the apps, and
  Apple build and test checks that gate every change in CI.
- A library on iPhone and Mac: add a show from its preview, without retrieving
  it again, and browse its description and episodes, newest first, each with
  its state in words. An address already in the library, or one a show used
  before, opens that show instead of adding it twice (spec 004).
- Remove a show, after a confirmation that says what is lost: its episodes, Up
  Next entries, played state and positions (spec 004).
- Refresh one show or every show, only when you ask: new episodes appear,
  existing ones keep their identity and state, and episodes the feed dropped
  stay, marked "No longer in the feed". Refreshing every show reads at most four
  feeds at once, shows its progress, can be stopped, and lists the shows that
  couldn't be refreshed with their reasons and a retry. A show follows its
  feed's announced new address once that address works (spec 004).
- Import subscriptions from an OPML or XML file. kora first shows what it will
  add, what is already in your library and what it can't import, with the
  reason, and changes nothing until you confirm; then it reads the new shows'
  feeds, at most four at once. Files over 10 MiB are refused. Export your
  subscriptions as `kora subscriptions.opml`: if any show's address is private,
  kora warns that anyone who has the file could use it and leaves those shows
  out unless you include them. On iPhone from the **+** and **…** menus, on Mac
  also from the File menu, and from the notice on Library (spec 004).
- Up Next, a queue you build by hand: Play Next and Add to End from an
  episode's menu or a swipe, reorder by dragging, with Move Up and Move Down
  (also for VoiceOver), or on Mac with ⌥⌘↑ and ⌥⌘↓, and remove. Up Next is the
  second tab on iPhone and the first item in the Mac's sidebar, and the Mac has
  an Episode menu. Nothing plays yet: "Play Next" only changes the queue
  (spec 004).
- Mark an episode played, which takes it out of Up Next, or unplayed, which
  starts it again from the beginning. An episode in progress shows where it
  stopped and the time left, when its length is known (spec 004).
- Search your library by show and episode title, ignoring capitals and
  accents, without the network: at the top of Library on iPhone, in the toolbar
  on Mac. Results are grouped into shows and episodes, with the same actions as
  the library, and the search text isn't kept (spec 004).
- Your library is saved on the device, encrypted with a key kept in this
  device's Keychain, and is there the next time kora opens; a change is saved
  completely or not at all. A notice on Library says the library is kept only
  on this iPhone or Mac until backups exist, and suggests exporting your
  subscriptions to keep a copy. If kora can't open its library safely, it says
  why and offers only Get help and, where it can help, Try again: it never
  erases or replaces a library. If kora stopped while saving, it finishes the
  repair safely and tells you. Builds that save are for the maintainer's own
  devices and test data only, until the shared vault format's outside review.
  The first saved format: vault format version 0, kora data version 1. No sync,
  backups or erasing yet (spec 006, ADR-018).
- On iPhone, the app switcher shows kora's name instead of your library while
  kora isn't in use, over every sheet too, and the confirmation to remove a
  show, which names it, closes (spec 006).
- A written threat model for kora's privacy promise: what is protected, from
  whom, and where protection stops, including what sharing reveals (spec 003).
  The design behind it is proven in a development-only prototype; the apps
  don't store, encrypt or sync a library yet.

### Changed

- A plain `http` feed address, including `feed://` and similar links, is now
  tried over `https` instead of refused; kora never retrieves a feed over
  `http`. If the secure address can't be reached, kora says the server may not
  offer a secure connection (spec 004, D7).

<!-- Maintainer: change the date below to the day this pull request merges, if it isn't 2026-12-26. -->
- kora is now licensed AGPL-3.0-only, from 2026-12-26, following kafkade's
  [licensing decision](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md):
  anyone who distributes a changed version must offer its source. The kora
  name, mark and icon are covered by the new [names policy](TRADEMARKS.md), and
  material from elsewhere, such as the Wycheproof test vectors, keeps its own
  terms ([THIRD_PARTY.md](THIRD_PARTY.md)). The v0.2.0 release stays available
  under MIT OR Apache-2.0. Outside code isn't accepted yet.
- Reframe kora as an iPhone/macOS-first podcast app with encrypted iCloud sync
  as an alpha requirement, not an implemented feature.
- Add the product/alpha contract and ADRs 006-008; isolate the terminal player
  under `legacy/cli` and retain only provisional pure parsers in the active workspace.
- Disable legacy publishing and align CI, planning and contributor guidance.
- Adopt the listening-fold identity: paper on deep teal, holding the family ember.
  Add brand guidelines, generated assets and a self-contained preview; Apple-app
  integration remains pending.
- Shared parser (no app yet): OPML subscription import reads any layout and
  nesting, decodes entities once, honours declared encodings, reports duplicate
  and skipped shows, and rejects unreadable or non-OPML files instead of
  importing nothing. Export writes OPML 2.0 that re-imports exactly and leaves
  private feeds out unless that is explicitly chosen. Feed addresses are
  validated, canonicalized and never printed in full.
- Shared parser (no app yet): feeds must be RSS 2.0 or Atom; episodes carry the
  publisher's ID, UTC publication time and their own chapters, sorted and
  checked against the duration, for both RSS and Atom. A feed's announced move
  and podcast GUID are read.
- Shared parser (no app yet): stable, caller-allocated show and episode IDs and
  conservative refresh matching that never duplicates or deletes episodes
  (ADR-009).
- Planned encryption design (not built): kora will use the shared kafkade
  vault format (ADR-016). The sync key stays on the listener's devices unless
  they turn on iCloud Keychain; a second device joins with a 30-character
  recovery code or a QR code from a device already set up. Backups use age
  with a passphrase, encryption can't be turned off, and OPML is the only
  unencrypted export.
- The kora mark, and the iPhone and Mac development apps' icon, gain a tinted
  page turning behind the fold; the fold and ember move left to make room,
  with their shapes unchanged.
- kora uses kafkade-core v0.4.0. While kora has its library open it holds the
  library's shared lease, so another kafkade tool waits for it, and a second
  copy of kora reports that the library is busy, as before. A library this
  build has opened can't be opened by earlier builds (spec 008).
- On iPhone, the "Remove [show]?" confirmation stays open when you switch to
  another app, still hidden behind kora's name in the app switcher, instead of
  closing (spec 008).

## Archived unreleased terminal work

The following work predates the Apple pivot and is dormant, not an Apple alpha
feature list or a published CLI release.

### Added

- Shuffle mode: press `z` to toggle shuffle (Fisher-Yates), shuffled order respected by next/prev
- Repeat modes: press `r` to cycle Off → All → One
- Shuffle and repeat state displayed in TUI status bar and persisted in session
- Favorites: press `f` to star/unstar tracks, ★ indicator in playlist and track info
- Favorites persisted in `favorites.toml`
- Sleep timer: press `Shift+S` to cycle presets (15/30/45/60/90 minutes), countdown shown in status bar
- Sleep timer fades volume over the last 30 seconds before stopping playback
- Interactive EQ view: press `e` to toggle, `h`/`l` to select band, `j`/`k` to adjust gain ±1dB
- Visual EQ display with vertical bars per band, selected band highlighted
- Preset cycling within EQ view, display shows "Custom" when gains are manually adjusted
- Custom EQ presets definable in `config.toml`
- Spectrum visualizer: press `v` to toggle 32-bar frequency display, `V` for full-screen mode
- Visualizer uses FFT with Hanning window, log-frequency binning, and smoothing for natural motion
- Gapless playback: next track pre-decoded at 80% progress, seamless ring buffer transition with no audible gap
- Gapless works across same-format tracks; falls back gracefully on sample rate or channel mismatch
- Playback speed control: press `]`/`[` to adjust ±0.25x (range 0.25x–3.0x), speed shown in status bar
- ReplayGain volume normalization: reads tags from ID3v2, Vorbis Comments, and MP4 files
- ReplayGain applies track gain by default, album gain as option, configurable via `replaygain` in `config.toml`
- ReplayGain info displayed in TUI status bar when active
- Audio output device selection: `--list-devices` to list, `--device <NAME>` to select, press `d` to cycle in TUI
- Default audio device configurable via `audio_device` in `config.toml`
- Graceful fallback to default device when configured device is disconnected
- Synced lyrics display: press `y` to toggle, auto-scrolling with current line highlighted
- Lyrics loaded from `.lrc` sidecar files or embedded tags (ID3v2 USLT, Vorbis LYRICS)
- AAC and ALAC (M4A) format support via symphonia
- Helpful error message when attempting to play WMA files (requires ffmpeg)
- OPML import/export: `--import-opml <FILE>` and `--export-opml <FILE>` for podcast subscription portability
- Podcast subscription management in TUI: press `P` to open podcast view
- Add podcast feeds by URL, remove subscriptions, refresh feeds from within the TUI
- Podcast episode browser with played/unplayed indicators, duration, and publish dates
- Podcast episode downloads: press `D` in podcast view to download, `C` to clean up played episodes
- Configurable download directory, auto-delete played episodes, and storage limit in `config.toml`
- Downloaded episodes play from local files instead of streaming
- Podcast chapter support: Podlove Simple Chapters (PSC) parsed from RSS feeds
- Current chapter displayed in status bar (e.g., "Ch 2/5: Interview")
- IPC remote control: control a running kora instance via Unix socket from another terminal
- CLI subcommands: `kora play`, `kora pause`, `kora toggle`, `kora stop`, `kora next`, `kora prev`, `kora volume <DB>`, `kora status`
- `kora status` returns JSON with current state, track, position, volume, and queue info
- MPRIS / media key integration via souvlaki (Linux D-Bus, macOS MediaRemote, Windows SMTC)
- Hardware media keys (play/pause/next/prev) control kora from keyboard or Bluetooth headphones
- Now-playing metadata displayed in system media widgets (Control Center, playerctl, etc.)
- Shell completions: `kora completions bash|zsh|fish|powershell` generates shell-specific completions
- Headless/daemon mode: `kora --daemon` runs without TUI, controlled entirely via IPC subcommands

### Changed

- Crate published as `kora-player` on crates.io (binary is still `kora`). Install with `cargo install kora-player`

## [0.2.0] - 2026-04-26

### Added

- Audio pipeline: symphonia decode → rtrb ring buffer → CPAL output
- Local file playback: MP3, FLAC, OGG Vorbis, Opus, WAV
- CLI with clap: `kora <file>` plays audio
- Multi-file queue: play directories and multiple files in sequence
- Volume control via `--volume` CLI flag
- Ctrl+C handling for clean shutdown
- CI pipeline: GitHub Actions for Linux, macOS, Windows
- Project documentation: ROADMAP.md, ADR-001 through ADR-005
- Dual MIT + Apache 2.0 licensing
- Graceful handling of corrupt and truncated audio files (skip bad frames, continue playback)
- Decode performance reporting in log output (realtime multiplier)
- TUI with track info, progress bar, and transport status (Playing/Paused/Stopped)
- Keyboard controls: Space (play/pause), n/p (next/prev), +/- (volume), s (stop), q (quit)
- Playlist panel showing queue with current track highlighted
- 10-band graphic equalizer with 11 presets (Flat, Rock, Pop, Jazz, Classical, Electronic, Hip Hop, Acoustic, Bass Boost, Treble Boost, Vocal)
- `--eq-preset` CLI flag and `--list-eq-presets` to show available presets
- Low-shelf filter at 31Hz and high-shelf at highest band for natural EQ response
- Live volume adjustment: +/- keys take effect on currently playing audio immediately
- Session persistence: auto-save on quit and every 30 seconds, restore on next launch (starts paused)
- `--no-restore` CLI flag to skip session restore and start fresh
- Configuration file: `config.toml` with defaults for volume, music directory, theme, EQ preset, and buffer size
- `config.toml.example` shipped in repo with all options documented
- CLI flags override config values for the session
- Nord color theme with distinct colors for playback state, playlist, progress bar, and help bar
- HTTP/HTTPS URL playback: `kora https://example.com/stream.mp3` streams and plays audio
- Internet radio search via Radio Browser API: `kora --radio "lofi hip hop"` finds and plays stations
- Custom radio stations via `stations.toml` configuration file
- `stations.toml.example` shipped in repo with sample stations
- Basic podcast playback: `kora --podcast <RSS_URL>` fetches feed, lists episodes, and plays the most recent
- Podcast state persistence: episode positions saved in `podcasts.toml`
- 10 built-in color themes: Nord, Catppuccin Mocha, Gruvbox, Tokyo Night, Rosé Pine, Dracula, Solarized Dark, One Dark, Kanagawa, Matte Black
- Press `t` to cycle themes during playback, theme name shown in status bar
- `--theme` CLI flag and `--list-themes` to show available themes
- File browser overlay: press `o` to browse directories, select audio files to queue and play

### Fixed

- Audio playback crash caused by unsafe ring buffer Consumer handling in CPAL callback
- Pause/resume: playback now pauses and resumes in place without re-decoding the track
