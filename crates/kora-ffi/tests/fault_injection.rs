//! Research R3: with `fault-injection`, a sentinel input panics inside a real
//! export; without it, the same bytes are ordinary malformed input.

#[cfg(not(feature = "fault-injection"))]
use kora_ffi::KoraError;
use kora_ffi::read_feed_preview;

const SENTINEL: &[u8] = b"kora:fault-injection:panic";

fn fixture() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../kora-feed/tests/fixtures/feeds/rss_mixed.xml"
    ))
    .expect("fixture")
}

#[cfg(feature = "fault-injection")]
#[test]
fn sentinel_panics_and_the_next_call_succeeds() {
    for _ in 0..3 {
        let outcome = std::panic::catch_unwind(|| read_feed_preview(SENTINEL.to_vec()));
        assert!(
            outcome.is_err(),
            "the sentinel must panic with fault-injection"
        );
        assert_eq!(
            read_feed_preview(fixture())
                .expect("next call")
                .episodes
                .len(),
            2
        );
    }
}

#[cfg(not(feature = "fault-injection"))]
#[test]
fn sentinel_is_ordinary_input_without_the_feature() {
    assert_eq!(
        read_feed_preview(SENTINEL.to_vec()).unwrap_err(),
        KoraError::FeedMalformed
    );
    assert_eq!(
        read_feed_preview(fixture())
            .expect("fixture")
            .episodes
            .len(),
        2
    );
}
