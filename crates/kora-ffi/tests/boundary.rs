//! The boundary contract: specs/002-apple-foundation/contracts/kora-ffi.md.

use std::path::{Path, PathBuf};

use kora_ffi::{KoraError, prepare_preview, read_feed_preview};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kora-feed/tests/fixtures/feeds")
}

/// The expected address to retrieve, privacy flag and whether it began as
/// `http`, or the error.
type Expected = Result<(&'static str, bool, bool), KoraError>;

const ADDRESSES: [(&str, Expected); 10] = [
    (
        "https://example.com/feed.xml",
        Ok(("https://example.com/feed.xml", false, false)),
    ),
    (
        "  https://example.com/feed  ",
        Ok(("https://example.com/feed", false, false)),
    ),
    (
        "https://example.com/feed?token=abc123def456ghi789",
        Ok((
            "https://example.com/feed?token=abc123def456ghi789",
            true,
            false,
        )),
    ),
    // Plain `http`, including podcast links, is tried over `https` (D7).
    (
        "feed://example.com/rss",
        Ok(("https://example.com/rss", false, true)),
    ),
    (
        "http://example.com/feed",
        Ok(("https://example.com/feed", false, true)),
    ),
    (
        "http://example.com/feed?token=abc123def456ghi789",
        Ok((
            "https://example.com/feed?token=abc123def456ghi789",
            true,
            true,
        )),
    ),
    ("   ", Err(KoraError::AddressEmpty)),
    ("not a url", Err(KoraError::AddressMalformed)),
    (
        "ftp://example.com/feed",
        Err(KoraError::AddressUnsupportedScheme),
    ),
    ("https://", Err(KoraError::AddressMissingHost)),
];

#[test]
fn prepare_preview_follows_the_contract_table() {
    for (input, expected) in ADDRESSES {
        let actual = prepare_preview(input.to_string())
            .map(|request| (request.url, request.is_private, request.was_insecure));
        let expected =
            expected.map(|(url, private, insecure)| (url.to_string(), private, insecure));
        assert_eq!(actual, expected, "{input:?}");
    }
}

#[test]
fn errors_carry_no_text() {
    for (input, _) in ADDRESSES {
        if let Err(error) = prepare_preview(input.to_string()) {
            let rendered = format!("{error:?} {error}");
            for fragment in ["example", "feed", "rss", "url", "ftp"] {
                assert!(
                    !rendered.to_lowercase().contains(fragment),
                    "{input:?} leaked {fragment:?} in {rendered:?}"
                );
            }
        }
    }
}

#[test]
fn read_feed_preview_matches_kora_feed() {
    let mut names: Vec<_> = std::fs::read_dir(fixtures())
        .expect("fixtures")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("name")
        })
        .collect();
    names.sort();
    assert!(names.len() >= 7, "{names:?}");
    for name in names {
        let bytes = std::fs::read(fixtures().join(&name)).expect("fixture");
        let preview = read_feed_preview(bytes.clone());
        match kora_feed::feed::parse_feed_bytes(&bytes) {
            Ok((feed, episodes)) => {
                let preview = preview.unwrap_or_else(|error| panic!("{name}: {error:?}"));
                assert_eq!(preview.title, feed.title, "{name}");
                assert_eq!(preview.episodes.len(), episodes.len(), "{name}");
                for (shown, parsed) in preview.episodes.iter().zip(&episodes) {
                    assert_eq!(shown.title, parsed.title, "{name}");
                    assert_eq!(shown.published_utc_secs, parsed.published, "{name}");
                    assert_eq!(shown.duration_secs, parsed.duration_secs, "{name}");
                }
            }
            Err(error) => assert_eq!(preview.unwrap_err(), KoraError::from(error), "{name}"),
        }
    }
}

#[test]
fn feed_errors_map_to_their_categories() {
    let cases = [
        ("malformed.xml", KoraError::FeedMalformed),
        ("rss1.rdf", KoraError::FeedUnsupported),
        ("json_feed.json", KoraError::FeedUnsupported),
    ];
    for (name, expected) in cases {
        let bytes = std::fs::read(fixtures().join(name)).expect("fixture");
        assert_eq!(read_feed_preview(bytes).unwrap_err(), expected, "{name}");
    }
    assert_eq!(
        read_feed_preview(Vec::new()).unwrap_err(),
        KoraError::FeedMalformed
    );
}

/// Progress, seek, stop, finish and start stay out of the bindings until the
/// player (#79) calls them (research R6). The bindings are generated from the
/// `#[uniffi::export]` items, so this reads those items' names.
#[test]
fn listening_actions_are_not_exported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut exported = Vec::new();
    for file in ["lib.rs", "launch.rs", "library.rs"] {
        let source = std::fs::read_to_string(root.join(file)).expect("source");
        exported.extend(exported_names(&source));
    }
    exported.sort();
    assert_eq!(
        exported,
        [
            "add_show",
            "add_to_end",
            "begin_refresh",
            "complete_refresh",
            "create",
            "episodes",
            "export_subscriptions",
            "fail_refresh",
            "find_show",
            "hold_library_folder",
            "import_shows",
            "lease_file_name",
            "library_folder_name",
            "mark_played",
            "mark_unplayed",
            "move_up_next",
            "new_database_key",
            "new_library_id",
            "notices",
            "open",
            "plan_launch",
            "play_next",
            "pointer_bytes",
            "prepare_preview",
            "private_export_titles",
            "read_feed_preview",
            "read_import",
            "read_pointer",
            "remove_from_up_next",
            "remove_show",
            "search",
            "shows",
            "ui_test_write_paused",
            "up_next",
        ]
    );
    for name in &exported {
        for forbidden in ["progress", "advance", "seek", "stop", "finish", "start"] {
            assert!(!name.contains(forbidden), "{name} is exported");
        }
    }
}

/// Names of the functions a source file exports: free functions marked
/// `#[uniffi::export]` and every `pub fn` in an exported `impl` block.
fn exported_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut lines = source.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if line != "#[uniffi::export]" {
            continue;
        }
        let Some(item) = lines.by_ref().find(|line| !line.starts_with("#[")) else {
            break;
        };
        if let Some(name) = function_name(item) {
            names.push(name);
            continue;
        }
        assert!(item.starts_with("impl "), "unexpected export: {item}");
        let mut depth = braces(item);
        for line in lines.by_ref() {
            if depth == 1
                && let Some(name) = function_name(line)
            {
                names.push(name);
            }
            depth += braces(line);
            if depth == 0 {
                break;
            }
        }
    }
    names
}

fn function_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("pub fn ")?;
    Some(rest.split(['(', '<']).next()?.to_string())
}

fn braces(line: &str) -> i32 {
    line.chars()
        .map(|c| match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        })
        .sum()
}
