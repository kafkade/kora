//! The boundary contract: specs/002-apple-foundation/contracts/kora-ffi.md.

use std::path::{Path, PathBuf};

use kora_ffi::{KoraError, prepare_preview, read_feed_preview};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kora-feed/tests/fixtures/feeds")
}

/// The expected canonical address and privacy flag, or the error.
type Expected = Result<(&'static str, bool), KoraError>;

const ADDRESSES: [(&str, Expected); 9] = [
    (
        "https://example.com/feed.xml",
        Ok(("https://example.com/feed.xml", false)),
    ),
    (
        "  https://example.com/feed  ",
        Ok(("https://example.com/feed", false)),
    ),
    (
        "https://example.com/feed?token=abc123def456ghi789",
        Ok(("https://example.com/feed?token=abc123def456ghi789", true)),
    ),
    ("feed://example.com/rss", Err(KoraError::AddressNotHttps)),
    ("http://example.com/feed", Err(KoraError::AddressNotHttps)),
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
        let actual =
            prepare_preview(input.to_string()).map(|request| (request.url, request.is_private));
        let expected = expected.map(|(url, private)| (url.to_string(), private));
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
