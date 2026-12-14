mod common;

use std::path::Path;

use kora_feed::chapters::Chapter;
use kora_feed::feed::{FeedError, ParsedEpisode, ParsedFeed, parse_feed_bytes};

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/feeds")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn parse(name: &str) -> (ParsedFeed, Vec<ParsedEpisode>) {
    parse_feed_bytes(&fixture(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn chapters(chapters: &[Chapter]) -> Vec<(&str, u64, Option<u64>)> {
    chapters
        .iter()
        .map(|c| (c.title.as_str(), c.start_ms, c.end_ms))
        .collect()
}

mod episodes {
    use super::*;

    #[test]
    fn rss_lists_audio_episodes_with_metadata() {
        let (feed, episodes) = parse("rss_mixed.xml");
        assert_eq!(feed.title, "Mixed Example Show");
        assert_eq!(feed.description, "A synthetic show");
        assert_eq!(
            feed.podcast_guid.as_deref(),
            Some("917393e3-1b1e-5cef-ace4-edaa54e1f810")
        );
        assert_eq!(
            feed.announced_address
                .as_ref()
                .map(|a| a.expose_canonical()),
            Some("https://new.example.com/feed.xml?format=rss&v=2")
        );

        let summary: Vec<_> = episodes
            .iter()
            .map(|e| {
                (
                    e.title.as_str(),
                    e.publisher_id.as_deref(),
                    e.published,
                    e.duration_secs,
                    e.enclosure.expose_canonical(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "Episode Two",
                    Some("ep-2"),
                    Some(1_704_151_800),
                    Some(1_800),
                    "https://cdn.example.com/ep2.mp3?source=feed&x=1",
                ),
                (
                    "Episode One",
                    None,
                    Some(1_704_103_200),
                    None,
                    "https://cdn.example.com/ep1.mp3"
                ),
            ]
        );
    }

    #[test]
    fn atom_entries_use_their_ids_and_dates() {
        let (feed, episodes) = parse("atom_chapters.xml");
        assert_eq!(feed.title, "Atom Example");
        assert_eq!(feed.podcast_guid, None);
        assert!(feed.announced_address.is_none());
        let summary: Vec<_> = episodes
            .iter()
            .map(|e| (e.title.as_str(), e.publisher_id.as_deref(), e.published))
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "First Entry",
                    Some("urn:example:entry-1"),
                    Some(1_704_844_800)
                ),
                (
                    "Second Entry",
                    Some("urn:example:entry-2"),
                    Some(1_705_752_000)
                ),
            ]
        );
    }

    #[test]
    fn large_feed_parses_completely() {
        let mut xml =
            String::from(r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Big</title>"#);
        for index in 0..3_000 {
            xml.push_str(&format!(
                r#"<item><title>Episode {index}</title><guid>g{index}</guid><enclosure url="https://cdn.example.com/{index}.mp3" type="audio/mpeg" length="1"/></item>"#
            ));
        }
        xml.push_str("</channel></rss>");
        let (_, episodes) = parse_feed_bytes(xml.as_bytes()).unwrap();
        assert_eq!(episodes.len(), 3_000);
        assert_eq!(episodes[2_999].publisher_id.as_deref(), Some("g2999"));
    }
}

mod chapters {
    use super::*;

    #[test]
    fn chapters_belong_to_their_own_episode() {
        let (_, episodes) = parse("rss_mixed.xml");
        assert_eq!(
            chapters(&episodes[0].chapters),
            [("Intro", 0, Some(330_000)), ("Main & More", 330_000, None)]
        );
        assert_eq!(
            episodes[0].chapters[1].url.as_deref(),
            Some("https://example.com/topic")
        );
        assert!(episodes[1].chapters.is_empty());

        let (_, atom) = parse("atom_chapters.xml");
        assert_eq!(
            chapters(&atom[0].chapters),
            [("Opening", 0, Some(600_000)), ("Closing", 600_000, None)]
        );
        assert_eq!(chapters(&atom[1].chapters), [("Only", 0, None)]);
    }

    #[test]
    fn chapters_are_sorted_before_end_times_are_derived() {
        let (_, episodes) = parse("chapters_unordered.xml");
        assert_eq!(
            chapters(&episodes[0].chapters),
            [
                ("A", 0, Some(300_000)),
                ("B", 300_000, Some(600_000)),
                ("C", 600_000, None)
            ]
        );
    }

    #[test]
    fn repeated_starts_and_chapters_past_the_duration_are_dropped() {
        let (_, episodes) = parse("chapters_edge.xml");
        assert_eq!(
            chapters(&episodes[0].chapters),
            [("First", 0, Some(300_000)), ("Middle", 300_000, None)]
        );
    }
}

mod malformed {
    use super::*;

    #[test]
    fn malformed_feed_is_an_error_without_the_address() {
        let error = parse_feed_bytes(&fixture("malformed.xml")).unwrap_err();
        assert_eq!(error, FeedError::Malformed);
        common::assert_no_address(
            &format!("{error:?} {error}"),
            &["https://private.example.com/AbCd1234EfGh5678/ep.mp3"],
        );
        assert_eq!(
            parse_feed_bytes(b"not a feed").unwrap_err(),
            FeedError::Malformed
        );
    }
}

mod unsupported {
    use super::*;

    #[test]
    fn formats_other_than_rss2_and_atom_are_unsupported() {
        for name in ["rss1.rdf", "json_feed.json"] {
            assert_eq!(
                parse_feed_bytes(&fixture(name)).unwrap_err(),
                FeedError::Unsupported,
                "{name}"
            );
        }
    }
}
