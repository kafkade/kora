mod common;

use std::path::Path;

use kora_feed::address::{AddressError, FeedAddress};
use kora_feed::opml::{ImportReport, OpmlError, SkipReason, import_opml};

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/opml")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn import(name: &str) -> ImportReport {
    import_opml(&fixture(name), &[]).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn imported(report: &ImportReport) -> Vec<(usize, &str, &str)> {
    report
        .imported
        .iter()
        .map(|entry| {
            (
                entry.position,
                entry.title.as_str(),
                entry.address.expose_canonical(),
            )
        })
        .collect()
}

mod layout {
    use super::*;

    const THREE_SHOWS: [(usize, &str, &str); 3] = [
        (1, "Alpha Hour", "https://alpha.example.com/feed.xml"),
        (2, "Beta Talks", "https://beta.example.org/rss"),
        (3, "Gamma Notes", "https://gamma.example.net/podcast"),
    ];

    #[test]
    fn layout_does_not_change_the_result() {
        let conventional = import("conventional.opml");
        assert_eq!(imported(&conventional), THREE_SHOWS);
        for name in ["single_line.opml", "multiline_attributes.opml"] {
            let report = import(name);
            assert_eq!(report, conventional, "{name}");
        }
    }

    #[test]
    fn nested_folders_import_every_show_and_no_folder() {
        assert_eq!(
            imported(&import("nested.opml")),
            [
                (1, "Daily Brief", "https://news.example.com/daily.xml"),
                (
                    2,
                    "Continental Weekly",
                    "https://news.example.com/europe.xml"
                ),
                (3, "Top Level Show", "https://shows.example.org/top"),
            ]
        );
    }

    #[test]
    fn episode_outlines_inside_shows_are_not_imported() {
        let report = import("overcast_shaped.opml");
        assert_eq!(
            imported(&report),
            [
                (1, "Example Garden Show", "https://garden.example.com/feed"),
                (2, "Example History Hour", "https://history.example.org/rss"),
            ]
        );
        assert!(report.duplicates.is_empty() && report.skipped.is_empty());
    }

    #[test]
    fn large_export_imports_every_show() {
        let mut xml = String::from(r#"<?xml version="1.0"?><opml version="2.0"><body>"#);
        for index in 0..5_000 {
            xml.push_str(&format!(
                r#"<outline type="rss" text="Show {index}" xmlUrl="https://feeds.example.com/{index}/rss"/>"#
            ));
        }
        xml.push_str("</body></opml>");
        let report = import_opml(xml.as_bytes(), &[]).unwrap();
        assert_eq!(report.imported.len(), 5_000);
        assert_eq!(report.imported[4_999].position, 5_000);
        assert_eq!(report.imported[4_999].title, "Show 4999");
    }
}

mod entities {
    use super::*;

    #[test]
    fn titles_and_addresses_decode_exactly_once() {
        assert_eq!(
            imported(&import("entities.opml")),
            [
                (
                    1,
                    "Tom & Jerry's <Show>",
                    "https://one.example.com/feed?a=1&b=2"
                ),
                (2, "Café ☕ Chats", "https://two.example.com/feed"),
                (
                    3,
                    "Literal &lt;not a tag&gt;",
                    "https://three.example.com/feed"
                ),
                (4, "Quote \"Unquote\"", "https://four.example.com/feed"),
            ]
        );
    }

    #[test]
    fn byte_order_mark_and_declared_encoding_are_honoured() {
        assert_eq!(import("bom.opml").imported[0].title, "Bom Show é");
        assert_eq!(import("latin1.opml").imported[0].title, "Café Résumé");
    }

    #[test]
    fn text_is_preferred_over_title() {
        let report = import("text_title_differ.opml");
        let titles: Vec<_> = report.imported.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Shown Name", "Only Title"]);
    }
}

mod invalid_input {
    use super::*;

    #[test]
    fn unreadable_files_are_errors_not_empty_imports() {
        let cases = [
            ("invalid/plain.txt", OpmlError::NotXml),
            ("invalid/data.json", OpmlError::NotXml),
            ("invalid/page.html", OpmlError::NotOpml),
            ("invalid/wrong_root.xml", OpmlError::NotOpml),
            ("invalid/truncated.opml", OpmlError::Truncated),
            ("invalid/undecodable.opml", OpmlError::Encoding),
        ];
        for (name, expected) in cases {
            assert_eq!(import_opml(&fixture(name), &[]), Err(expected), "{name}");
        }
        assert_eq!(import_opml(b"", &[]), Err(OpmlError::NotXml));
    }

    #[test]
    fn opml_without_a_body_is_not_opml() {
        let xml = br#"<?xml version="1.0"?><opml version="2.0"><head/></opml>"#;
        assert_eq!(import_opml(xml, &[]), Err(OpmlError::NotOpml));
    }

    #[test]
    fn valid_file_without_shows_is_an_empty_success() {
        assert_eq!(import("empty_valid.opml"), ImportReport::default());
    }
}

mod report {
    use super::*;

    #[test]
    fn skipped_entries_have_position_title_and_reason() {
        let report = import("skipped.opml");
        assert_eq!(
            imported(&report),
            [
                (1, "Good Show", "https://good.example.com/feed"),
                (5, "Untitled show", "https://untitled.example.org/feed"),
            ]
        );
        let skipped: Vec<_> = report
            .skipped
            .iter()
            .map(|s| (s.entry.position, s.entry.title.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            [
                (2, "No Address", SkipReason::MissingAddress),
                (
                    3,
                    "Local File",
                    SkipReason::InvalidAddress(AddressError::UnsupportedScheme)
                ),
                (4, "Blank Address", SkipReason::MissingAddress),
            ]
        );
        assert!(report.duplicates.is_empty());
    }
}

mod duplicates {
    use super::*;

    #[test]
    fn duplicates_within_the_file_and_against_existing_shows() {
        let existing: Vec<FeedAddress> = [
            "https://existing.example.org/rss",
            // A moved show: its current and previous addresses are both supplied.
            "https://new-home.example.net/feed",
            "https://old-home.example.net/feed",
        ]
        .iter()
        .map(|a| FeedAddress::parse(a).unwrap())
        .collect();
        let report = import_opml(&fixture("duplicates.opml"), &existing).unwrap();
        assert_eq!(
            imported(&report),
            [
                (1, "Same Show", "https://dup.example.com/show/feed"),
                (8, "Different Show", "https://other.example.com/feed"),
            ]
        );
        let duplicates: Vec<_> = report.duplicates.iter().map(|d| d.position).collect();
        assert_eq!(duplicates, [2, 3, 4, 5, 6, 7]);
        assert!(report.skipped.is_empty());
    }
}

#[test]
fn no_address_in_errors() {
    let addresses = [
        "https://good.example.com/feed",
        "file:///Users/someone/feed.xml",
        "https://untitled.example.org/feed",
        "https://dup.example.com/show/feed",
        "https://existing.example.org/rss",
        "https://cut.example.com/feed",
        "https://bad.example.com/feed",
        "https://json.example.com/feed",
    ];
    for name in ["skipped.opml", "duplicates.opml"] {
        let existing = [FeedAddress::parse("https://existing.example.org/rss").unwrap()];
        let report = import_opml(&fixture(name), &existing).unwrap();
        common::assert_no_address(&format!("{report:?}"), &addresses);
        for skipped in &report.skipped {
            common::assert_no_address(&format!("{skipped:?} {skipped}"), &addresses);
        }
        for duplicate in &report.duplicates {
            common::assert_no_address(&format!("{duplicate:?} {duplicate}"), &addresses);
        }
    }
    for name in [
        "invalid/plain.txt",
        "invalid/data.json",
        "invalid/truncated.opml",
        "invalid/undecodable.opml",
    ] {
        let error = import_opml(&fixture(name), &[]).unwrap_err();
        common::assert_no_address(&format!("{error:?} {error}"), &addresses);
    }
}

#[test]
#[ignore = "awaiting maintainer-sanitized fixture"]
fn pocket_casts_export() {
    let expected = String::from_utf8(fixture("pocket_casts.expected")).unwrap();
    let mut counts = expected
        .split_whitespace()
        .map(|n| n.parse::<usize>().unwrap());
    let (imported, duplicates, skipped) = (
        counts.next().unwrap(),
        counts.next().unwrap(),
        counts.next().unwrap(),
    );
    let report = import("pocket_casts.opml");
    assert_eq!(
        (
            report.imported.len(),
            report.duplicates.len(),
            report.skipped.len()
        ),
        (imported, duplicates, skipped)
    );
}
