//! OPML import and export (contracts/library-rules.md § Shows), through
//! kora-feed's reader and writer.

mod common;

use std::collections::BTreeSet;

use kora_feed::opml::{PrivateFeeds, SkipReason};
use kora_library::model::{LastRefresh, ShowId};
use kora_library::refresh::RefreshOutcome;
use kora_library::{Library, LibraryError, MemoryStore};

use common::failing_store::FailingStore;
use common::model::opml;
use common::{Counter, Feed, address, fixture, fixtures, rss};

type Lib = Library<FailingStore<MemoryStore>>;

fn new_library() -> Lib {
    Library::new(FailingStore::new(MemoryStore::new()))
}

fn entry(title: &str, url: &str) -> (String, Option<String>) {
    (title.to_string(), Some(url.to_string()))
}

/// (title, address) of every show, by title.
fn listed(library: &Lib) -> Vec<(String, String)> {
    library
        .shows()
        .unwrap()
        .into_iter()
        .map(|record| {
            (
                record.show.title,
                record.show.address.expose_canonical().to_string(),
            )
        })
        .collect()
}

#[test]
fn import_adds_new_shows_only() {
    let library = new_library();
    let mut ids = Counter::new(0);
    let existing = library
        .add_show(
            &address("https://feeds.example.com/kept.xml"),
            &rss(&Feed::new("Kept", Vec::new())),
            &mut ids,
        )
        .unwrap()
        .show;
    let file = opml(&[
        entry("Kept, renamed", "http://feeds.example.com/kept.xml"),
        entry("Beta", "http://feeds.example.com/beta.xml"),
        entry("Alpha", "https://feeds.example.com/alpha.xml"),
        entry("Beta again", "https://feeds.example.com/beta.xml/"),
        ("Nowhere".to_string(), None),
        entry("", "https://feeds.example.com/untitled.xml"),
    ]);

    let summary = library.import_summary(&file).unwrap();
    let titles = |entries: &[kora_feed::opml::EntryRef]| {
        entries
            .iter()
            .map(|entry| (entry.position, entry.title.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        titles(&summary.new),
        [
            (2, "Beta".to_string()),
            (3, "Alpha".to_string()),
            (6, "Untitled show".to_string())
        ]
    );
    assert_eq!(
        titles(&summary.already_present),
        [
            (1, "Kept, renamed".to_string()),
            (4, "Beta again".to_string())
        ]
    );
    assert_eq!(summary.skipped.len(), 1);
    assert_eq!(summary.skipped[0].entry.position, 5);
    assert_eq!(summary.skipped[0].reason, SkipReason::MissingAddress);
    assert_eq!(
        library.shows().unwrap().len(),
        1,
        "a summary changes nothing"
    );

    let mut more = Counter::new(100);
    let added = library.import(&file, &mut more).unwrap();
    assert_eq!(
        added,
        more.issued
            .iter()
            .map(|id| ShowId::from_bytes(*id))
            .collect::<Vec<_>>(),
        "added in file order"
    );
    let shows: Vec<_> = added.iter().map(|id| library.show(*id).unwrap()).collect();
    let summary: Vec<_> = shows
        .iter()
        .map(|show| {
            (
                show.title.as_str(),
                show.address.expose_canonical(),
                show.last_refresh,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                "Beta",
                "http://feeds.example.com/beta.xml",
                LastRefresh::NeverRead
            ),
            (
                "Alpha",
                "https://feeds.example.com/alpha.xml",
                LastRefresh::NeverRead
            ),
            (
                "Untitled show",
                "https://feeds.example.com/untitled.xml",
                LastRefresh::NeverRead
            ),
        ]
    );
    let kept = library.show(existing).unwrap();
    assert_eq!(
        (kept.title.as_str(), kept.last_refresh),
        ("Kept", LastRefresh::Succeeded)
    );

    let commits = library.store().commits();
    assert_eq!(library.import(&file, &mut more), Ok(Vec::new()));
    assert_eq!(
        library.store().commits(),
        commits,
        "importing again adds nothing"
    );
}

#[test]
fn bad_opml_changes_nothing() {
    let library = new_library();
    let mut ids = Counter::new(0);
    library
        .import(
            &opml(&[entry("One", "https://feeds.example.com/one.xml")]),
            &mut ids,
        )
        .unwrap();
    let before = listed(&library);
    let commits = library.store().commits();
    let mut names: Vec<String> = std::fs::read_dir(fixtures().join("opml/invalid"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let bytes = fixture(&format!("opml/invalid/{name}"));
        assert!(
            matches!(library.import_summary(&bytes), Err(LibraryError::Opml(_))),
            "{name}"
        );
        assert!(
            matches!(library.import(&bytes, &mut ids), Err(LibraryError::Opml(_))),
            "{name}"
        );
    }
    assert_eq!(listed(&library), before);
    assert_eq!(library.store().commits(), commits);
}

#[test]
fn export_uses_current_titles_and_addresses() {
    let library = new_library();
    let mut ids = Counter::new(0);
    let added = library
        .import(
            &opml(&[
                entry("Zeta (from file)", "http://feeds.example.com/zeta.xml"),
                entry("Old name", "https://feeds.example.com/moving.xml"),
            ]),
            &mut ids,
        )
        .unwrap();
    // The first refresh reads its feed; the second moves to a new address.
    let request = library.begin_refresh(added[0]).unwrap();
    library
        .complete_refresh(&request, &rss(&Feed::new("Zeta", Vec::new())), &mut ids)
        .unwrap();
    let mut moving = Feed::new("Moved", Vec::new());
    moving.new_feed_url = Some("https://new.example.org/moved.xml".into());
    let request = library.begin_refresh(added[1]).unwrap();
    let RefreshOutcome::Updated {
        follow_up: Some(follow_up),
        ..
    } = library
        .complete_refresh(&request, &rss(&moving), &mut ids)
        .unwrap()
    else {
        panic!("expected a follow-up");
    };
    library
        .complete_refresh(&follow_up, &rss(&Feed::new("Moved", Vec::new())), &mut ids)
        .unwrap();

    let exported = library.export(PrivateFeeds::LeaveOut).unwrap();
    for gone in ["Zeta (from file)", "Old name", "moving.xml", "http://"] {
        assert!(!exported.contains(gone), "{gone} in {exported}");
    }
    let fresh = new_library();
    fresh
        .import(exported.as_bytes(), &mut Counter::new(0))
        .unwrap();
    assert_eq!(
        listed(&fresh),
        [
            (
                "Moved".to_string(),
                "https://new.example.org/moved.xml".to_string()
            ),
            (
                "Zeta".to_string(),
                "https://feeds.example.com/zeta.xml".to_string()
            ),
        ],
        "by title, with current titles and addresses"
    );
}

#[test]
fn private_shows_are_left_out_by_default() {
    let library = new_library();
    let secret = "https://feeds.example.com/AbCd1234EfGh5678/private.xml";
    library
        .import(
            &opml(&[
                entry("Public", "https://feeds.example.com/public.xml"),
                entry("Private", secret),
            ]),
            &mut Counter::new(0),
        )
        .unwrap();
    assert_eq!(library.private_export_titles().unwrap(), ["Private"]);
    let default = library.export(PrivateFeeds::default()).unwrap();
    assert!(default.contains("Public"));
    assert!(!default.contains("Private") && !default.contains("AbCd1234EfGh5678"));
    let included = library.export(PrivateFeeds::Include).unwrap();
    assert!(included.contains("Private") && included.contains(secret));
}

#[test]
fn pocket_casts_round_trip() {
    let file = fixture("opml/pocket_casts.opml");
    let library = new_library();
    let summary = library.import_summary(&file).unwrap();
    assert_eq!(
        (
            summary.new.len(),
            summary.already_present.len(),
            summary.skipped.len()
        ),
        (172, 0, 0)
    );
    assert_eq!(
        library.import(&file, &mut Counter::new(0)).unwrap().len(),
        172
    );

    let exported = library.export(PrivateFeeds::Include).unwrap();
    let again = new_library();
    assert_eq!(
        again
            .import(exported.as_bytes(), &mut Counter::new(0))
            .unwrap()
            .len(),
        172
    );
    let set = |library: &Lib| listed(library).into_iter().collect::<BTreeSet<_>>();
    assert_eq!(set(&again), set(&library));
    assert_eq!(again.export(PrivateFeeds::Include).unwrap(), exported);
}
