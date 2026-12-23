//! The share contract (FR-025 to FR-027, contracts/share-contract.md).

use kora_trust_lab::LabError;
use kora_trust_lab::share::{ShareInput, build_share};

const PUBLIC_FEED: &str = "https://feeds.example.org/show.xml";
const PRIVATE_FEED: &str = "https://members.example.org/feed.xml?token=KORA-SENTINEL-TOKEN-91ac";
const ITEM: &str = "https://example.org/episodes/42";
const CHANNEL: &str = "https://example.org/show";

fn episode(feed: &str, item: Option<&str>, channel: Option<&str>) -> ShareInput {
    ShareInput {
        show_title: "Synthetic Show".into(),
        episode_title: Some("Episode 42".into()),
        item_link: item.map(Into::into),
        channel_link: channel.map(Into::into),
        feed_address: feed.into(),
        include_position: false,
        position_ms: Some(754_000),
    }
}

#[test]
fn share_contract_cases() {
    let show = ShareInput {
        episode_title: None,
        ..episode(PUBLIC_FEED, Some(ITEM), Some(CHANNEL))
    };
    let flagged = "https://example.org/listen?auth=0123456789abcdef0123456789abcdef";
    // (case, input, expected episode title, expected link, no public link)
    type Case<'a> = (&'a str, ShareInput, Option<&'a str>, Option<&'a str>, bool);
    let cases: Vec<Case> = vec![
        (
            "public episode with item link",
            episode(PUBLIC_FEED, Some(ITEM), Some(CHANNEL)),
            Some("Episode 42"),
            Some(ITEM),
            false,
        ),
        (
            "public episode without item link",
            episode(PUBLIC_FEED, None, Some(CHANNEL)),
            Some("Episode 42"),
            Some(CHANNEL),
            false,
        ),
        ("show", show, None, Some(CHANNEL), false),
        (
            "private feed, public website link",
            episode(PRIVATE_FEED, None, Some(CHANNEL)),
            Some("Episode 42"),
            Some(CHANNEL),
            false,
        ),
        (
            "private feed, no public link",
            episode(PRIVATE_FEED, None, None),
            Some("Episode 42"),
            None,
            true,
        ),
        (
            "private feed whose only link is the feed",
            episode(PRIVATE_FEED, Some(PRIVATE_FEED), None),
            Some("Episode 42"),
            None,
            true,
        ),
        (
            "link flagged private",
            episode(PUBLIC_FEED, Some(flagged), None),
            Some("Episode 42"),
            None,
            true,
        ),
        (
            "non-web link",
            episode(PUBLIC_FEED, Some("javascript:alert(1)"), None),
            Some("Episode 42"),
            None,
            true,
        ),
    ];
    for (name, input, episode_title, link, no_link) in cases {
        let share = build_share(&input).unwrap();
        assert_eq!(share.show_title, "Synthetic Show", "{name}");
        assert_eq!(share.episode_title.as_deref(), episode_title, "{name}");
        assert_eq!(share.public_link.as_deref(), link, "{name}");
        assert_eq!(share.no_public_link, no_link, "{name}");
        assert_eq!(
            share.position_text, None,
            "{name}: position is off by default"
        );
    }
}

#[test]
fn share_position_only_when_chosen() {
    let mut input = episode(PUBLIC_FEED, Some(ITEM), None);
    input.include_position = true;
    let share = build_share(&input).unwrap();
    assert_eq!(share.position_text.as_deref(), Some("at 12:34"));
    assert_eq!(
        share.public_link.as_deref(),
        Some(ITEM),
        "the link is never edited"
    );
    assert!(share.text().contains("at 12:34"));
    input.position_ms = Some(3_723_000);
    assert_eq!(
        build_share(&input).unwrap().position_text.as_deref(),
        Some("at 1:02:03")
    );
    input.position_ms = None;
    assert_eq!(build_share(&input).unwrap().position_text, None);
}

#[test]
fn share_never_includes_private_or_tracking() {
    let redirect = "https://analytics.example.net/r/abc/example.org/ep42?utm_source=publisher";
    let inputs = [
        episode(PUBLIC_FEED, Some(ITEM), Some(CHANNEL)),
        episode(PRIVATE_FEED, None, Some(CHANNEL)),
        episode(PRIVATE_FEED, Some(PRIVATE_FEED), None),
        episode(PUBLIC_FEED, Some(redirect), None),
        ShareInput {
            include_position: true,
            ..episode(PRIVATE_FEED, None, None)
        },
    ];
    for input in inputs {
        let share = build_share(&input).unwrap();
        let text = share.text();
        let url = share.public_link.clone().unwrap_or_default();
        for rendered in [&text, &url] {
            assert!(!rendered.contains("KORA-SENTINEL"), "{rendered}");
            assert!(!rendered.contains("members.example.org"), "{rendered}");
            assert!(!rendered.to_lowercase().contains("kora"), "{rendered}");
        }
        assert!(!text.contains("http"), "the text carries no link: {text}");
        // The publisher's link is shared byte for byte; kora adds nothing.
        if let Some(link) = &share.public_link {
            assert!([ITEM, CHANNEL, redirect].contains(&link.as_str()), "{link}");
        }
    }
}

#[test]
fn share_is_independent() {
    let first = episode(PUBLIC_FEED, Some(ITEM), None);
    let second = ShareInput {
        episode_title: Some("Episode 7".into()),
        ..episode(PUBLIC_FEED, None, Some(CHANNEL))
    };
    let alone = build_share(&second).unwrap();
    let _ = build_share(&first).unwrap();
    assert_eq!(build_share(&second).unwrap(), alone);
}

#[test]
fn share_requires_a_show_title() {
    let input = ShareInput {
        show_title: "  ".into(),
        ..episode(PUBLIC_FEED, Some(ITEM), None)
    };
    assert_eq!(build_share(&input).err(), Some(LabError::ShareInvalid));
}
