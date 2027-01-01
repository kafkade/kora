//! The `Library` object: specs/004-podcast-library/contracts/library-boundary.md,
//! and spec 006's encrypted constructors (contracts/library-boundary.md). Every
//! test runs over the encrypted store in a temporary folder; the one test that
//! needs the in-memory store's fault is in `memory_backend.rs`.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kora_ffi::launch::{OpenFailure, Refusal};
use kora_ffi::library::{
    EpisodeStatus, LastRefresh, Library, RefreshFailure, RefreshKind, RefreshOutcome,
};
use kora_ffi::{KoraError, prepare_preview, read_feed_preview};

use common::{KEY, TempFolder, snapshot, snapshot_but_lease};

const ADDRESS: &str = "https://example.com/feed.xml";

fn feeds() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kora-feed/tests/fixtures/feeds")
}

fn refresh_pair(name: &str) -> (Vec<u8>, Vec<u8>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../kora-feed/tests/fixtures/refresh");
    let read = |file: &str| std::fs::read(root.join(name).join(file)).expect("fixture");
    (read("before.xml"), read("after.xml"))
}

fn mixed() -> Vec<u8> {
    std::fs::read(feeds().join("rss_mixed.xml")).expect("fixture")
}

/// A new encrypted library in its own temporary folder, removed after the
/// library closes.
struct Opened {
    library: Arc<Library>,
    _folder: TempFolder,
}

impl std::ops::Deref for Opened {
    type Target = Library;

    fn deref(&self) -> &Library {
        &self.library
    }
}

fn library() -> Opened {
    let folder = TempFolder::new();
    let library = Library::create(folder.string(), KEY.to_vec()).expect("create");
    Opened {
        library,
        _folder: folder,
    }
}

/// A new encrypted library in a new temporary folder, closed again, so tests
/// can open it with their own id source.
fn made() -> TempFolder {
    let folder = TempFolder::new();
    drop(Library::create(folder.string(), KEY.to_vec()).expect("create"));
    folder
}

#[test]
fn preview_allocates_nothing() {
    static DRAWN: AtomicUsize = AtomicUsize::new(0);
    fn counting() -> Option<[u8; 16]> {
        let n = DRAWN.fetch_add(1, Ordering::SeqCst) as u8;
        Some([n.wrapping_add(1); 16])
    }
    let folder = made();
    let library = Library::open_with_ids(&folder.string(), KEY.to_vec(), counting).expect("open");
    let request = prepare_preview(ADDRESS.to_string()).expect("request");
    let preview = read_feed_preview(mixed()).expect("preview");
    assert_eq!(preview.episodes.len(), 2);
    assert!(!request.was_insecure);
    assert_eq!(DRAWN.load(Ordering::SeqCst), 0);
    assert!(library.shows().expect("shows").is_empty());

    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    assert!(!added.already_present);
    // One show and its two episodes.
    assert_eq!(DRAWN.load(Ordering::SeqCst), 3);
}

#[test]
fn add_list_and_remove() {
    let library = library();
    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    assert!(!added.already_present);
    assert_eq!(added.show.len(), 16);

    let shows = library.shows().expect("shows");
    assert_eq!(shows.len(), 1);
    let show = &shows[0];
    assert_eq!(show.id, added.show);
    assert_eq!(show.title, "Mixed Example Show");
    assert_eq!(show.last_refresh, LastRefresh::Succeeded);
    assert!(!show.was_insecure);
    assert_eq!((show.queued_episodes, show.played_episodes), (0, 0));
    assert_eq!(show.latest_episode_utc_secs, Some(1_704_151_800));

    let episodes = library.episodes(added.show.clone()).expect("episodes");
    let titles: Vec<_> = episodes
        .iter()
        .map(|episode| episode.title.as_str())
        .collect();
    assert_eq!(titles, ["Episode Two", "Episode One"]);
    for episode in &episodes {
        assert_eq!(episode.id.len(), 16);
        assert_eq!(episode.show, added.show);
        assert_eq!(episode.show_title, "Mixed Example Show");
        assert_eq!(episode.status, EpisodeStatus::Unplayed);
        assert_eq!(episode.position_ms, 0);
        assert!(!episode.in_up_next);
        assert!(episode.in_feed);
    }
    assert_eq!(episodes[0].duration_secs, Some(1_800));
    assert_eq!(episodes[0].time_left_ms, Some(1_800_000));

    assert_eq!(
        library.find_show(ADDRESS.to_string()).expect("find"),
        Some(added.show.clone())
    );
    library.remove_show(added.show.clone()).expect("remove");
    assert!(library.shows().expect("shows").is_empty());
    assert_eq!(library.find_show(ADDRESS.to_string()).expect("find"), None);
    assert_eq!(
        library.episodes(added.show.clone()).unwrap_err(),
        KoraError::NotFound
    );
    assert_eq!(
        library.remove_show(added.show).unwrap_err(),
        KoraError::NotFound
    );
}

#[test]
fn equivalent_address_is_already_present() {
    let library = library();
    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    for address in [
        "http://example.com/feed.xml",
        "feed://example.com/feed.xml/",
    ] {
        assert_eq!(
            library.find_show(address.to_string()).expect("find"),
            Some(added.show.clone()),
            "{address}"
        );
        let again = library
            .add_show(address.to_string(), Vec::new())
            .expect("add");
        assert!(again.already_present, "{address}");
        assert_eq!(again.show, added.show);
    }
    assert_eq!(library.shows().expect("shows").len(), 1);
}

#[test]
fn ids_of_the_wrong_length_are_not_found() {
    let library = library();
    library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    for id in [Vec::new(), vec![0; 15], vec![0; 17], vec![0; 16]] {
        assert_eq!(
            library.episodes(id.clone()).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(
            library.remove_show(id.clone()).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(library.begin_refresh(id).unwrap_err(), KoraError::NotFound);
    }
    assert_eq!(library.shows().expect("shows").len(), 1);
}

#[test]
fn bad_input_changes_nothing() {
    let library = library();
    assert_eq!(
        library
            .add_show("not a url".to_string(), mixed())
            .unwrap_err(),
        KoraError::AddressMalformed
    );
    assert_eq!(
        library
            .add_show(ADDRESS.to_string(), b"not a feed".to_vec())
            .unwrap_err(),
        KoraError::FeedMalformed
    );
    assert_eq!(
        library.find_show(String::new()).unwrap_err(),
        KoraError::AddressEmpty
    );
    assert!(library.shows().expect("shows").is_empty());
}

#[test]
fn missing_randomness_changes_nothing() {
    let folder = made();
    let library = Library::open_with_ids(&folder.string(), KEY.to_vec(), || None).expect("open");
    assert_eq!(
        library.add_show(ADDRESS.to_string(), mixed()).unwrap_err(),
        KoraError::RandomnessUnavailable
    );
    assert!(library.shows().expect("shows").is_empty());
}

#[test]
fn refresh_keeps_identity_and_reports_new_episodes() {
    let (before, after) = refresh_pair("changed_enclosure");
    let library = library();
    let added = library.add_show(ADDRESS.to_string(), before).expect("add");
    let ids = |library: &Library| -> Vec<Vec<u8>> {
        let mut ids: Vec<_> = library
            .episodes(added.show.clone())
            .expect("episodes")
            .into_iter()
            .map(|episode| episode.id)
            .collect();
        ids.sort();
        ids
    };
    let first = ids(&library);

    let request = library.begin_refresh(added.show.clone()).expect("request");
    assert_eq!(request.show, added.show);
    assert_eq!(request.url, ADDRESS);
    assert!(!request.is_private);
    assert_eq!(request.kind, RefreshKind::Current);
    let outcome = library.complete_refresh(request, after).expect("refresh");
    assert_eq!(
        outcome,
        RefreshOutcome::Updated {
            new_episodes: 0,
            follow_up: None
        }
    );
    assert_eq!(ids(&library), first);
}

#[test]
fn refresh_failures_record_only_the_reason() {
    let library = library();
    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    let episodes = library.episodes(added.show.clone()).expect("episodes");

    let request = library.begin_refresh(added.show.clone()).expect("request");
    library
        .fail_refresh(request.clone(), RefreshFailure::HttpStatus { status: 503 })
        .expect("fail");
    let show = &library.shows().expect("shows")[0];
    assert_eq!(
        show.last_refresh,
        LastRefresh::Failed {
            reason: RefreshFailure::HttpStatus { status: 503 }
        }
    );
    assert_eq!(
        library.episodes(added.show.clone()).expect("episodes"),
        episodes
    );

    // An unreadable feed is a failure too, recorded the same way.
    let outcome = library
        .complete_refresh(request.clone(), b"not xml".to_vec())
        .expect("refresh");
    assert_eq!(
        outcome,
        RefreshOutcome::Failed {
            reason: RefreshFailure::Malformed
        }
    );
    assert_eq!(
        library.episodes(added.show.clone()).expect("episodes"),
        episodes
    );

    // A retry succeeds and clears the reason.
    let outcome = library.complete_refresh(request, mixed()).expect("refresh");
    assert!(matches!(outcome, RefreshOutcome::Updated { .. }));
    assert_eq!(
        library.shows().expect("shows")[0].last_refresh,
        LastRefresh::Succeeded
    );
}

#[test]
fn late_refresh_of_a_removed_show_is_discarded() {
    let library = library();
    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    let request = library.begin_refresh(added.show.clone()).expect("request");
    library.remove_show(added.show).expect("remove");
    assert_eq!(
        library
            .complete_refresh(request.clone(), mixed())
            .expect("refresh"),
        RefreshOutcome::Discarded
    );
    library
        .fail_refresh(request, RefreshFailure::Offline)
        .expect("fail");
    assert!(library.shows().expect("shows").is_empty());
}

#[test]
fn announced_address_gives_one_follow_up() {
    let feed = |announce: Option<&str>| {
        let link = announce
            .map(|url| format!("<itunes:new-feed-url>{url}</itunes:new-feed-url>"))
            .unwrap_or_default();
        format!(
            r#"<?xml version="1.0"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><title>Moving Show</title>{link}
<item><title>One</title><guid>one</guid>
<enclosure url="https://example.com/one.mp3" type="audio/mpeg" length="1"/></item>
</channel></rss>"#
        )
        .into_bytes()
    };
    let library = library();
    let added = library
        .add_show("http://old.example.com/feed".to_string(), feed(None))
        .expect("add");
    let request = library.begin_refresh(added.show.clone()).expect("request");
    // Always retrieved securely (D7).
    assert_eq!(request.url, "https://old.example.com/feed");
    let outcome = library
        .complete_refresh(request, feed(Some("http://new.example.com/feed")))
        .expect("refresh");
    let RefreshOutcome::Updated {
        follow_up: Some(follow_up),
        ..
    } = outcome
    else {
        panic!("expected a follow-up, got {outcome:?}");
    };
    assert_eq!(follow_up.kind, RefreshKind::Announced);
    assert_eq!(follow_up.url, "https://new.example.com/feed");
    let outcome = library
        .complete_refresh(follow_up, feed(Some("https://third.example.com/feed")))
        .expect("follow-up");
    // A second announcement waits for the next refresh.
    assert_eq!(
        outcome,
        RefreshOutcome::Updated {
            new_episodes: 0,
            follow_up: None
        }
    );
    assert_eq!(
        library
            .find_show("https://old.example.com/feed".to_string())
            .expect("find"),
        Some(added.show.clone())
    );
    assert_eq!(
        library.begin_refresh(added.show).expect("request").url,
        "https://new.example.com/feed"
    );
}

#[test]
fn private_addresses_are_marked() {
    let library = library();
    let added = library
        .add_show(
            "https://example.com/feed?token=abc123def456ghi789".to_string(),
            mixed(),
        )
        .expect("add");
    assert!(
        library
            .begin_refresh(added.show)
            .expect("request")
            .is_private
    );
}

#[test]
fn errors_carry_no_text() {
    let errors = [
        KoraError::NotFound,
        KoraError::LibraryUnavailable,
        KoraError::RandomnessUnavailable,
        KoraError::OpmlNotXml,
        KoraError::OpmlTruncated,
        KoraError::OpmlNotOpml,
        KoraError::OpmlEncoding,
        KoraError::OpmlTooLarge,
    ];
    for error in errors {
        let rendered = format!("{error:?} {error}").to_lowercase();
        for fragment in ["example", "http", "token", "show title"] {
            assert!(!rendered.contains(fragment), "{rendered:?}");
        }
    }
}

#[test]
fn encrypted_library_keeps_its_shows() {
    let folder = TempFolder::new();
    let library = Library::create(folder.string(), KEY.to_vec()).expect("create");
    assert_eq!(library.notices().expect("notices"), Default::default());
    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    drop(library);

    let reopened = Library::open(folder.string(), KEY.to_vec()).expect("open");
    let shows = reopened.shows().expect("shows");
    assert_eq!(shows.len(), 1);
    assert_eq!(shows[0].id, added.show);
    assert_eq!(reopened.episodes(added.show).expect("episodes").len(), 2);
}

#[test]
fn each_open_failure_phase() {
    // Refused: the wrong key, nothing changed.
    let folder = made();
    let before = snapshot(folder.path());
    assert!(matches!(
        Library::open(folder.string(), [0x11; 32].to_vec()).map(drop),
        Err(OpenFailure::Refused {
            category: Refusal::WrongKey | Refusal::WrongKeyOrDamaged,
            rolled_back: false,
        })
    ));
    assert_eq!(snapshot(folder.path()), before);

    // Creation failed: library files are already there.
    assert_eq!(
        Library::create(folder.string(), KEY.to_vec()).map(drop),
        Err(OpenFailure::CreationFailed {
            category: Refusal::AlreadyExists
        })
    );
    assert_eq!(snapshot(folder.path()), before);

    // Refused: no library at the path.
    let empty = TempFolder::new();
    assert_eq!(
        Library::open(empty.string(), KEY.to_vec()).map(drop),
        Err(OpenFailure::Refused {
            category: Refusal::LibraryMissing,
            rolled_back: false,
        })
    );
    assert!(snapshot_but_lease(empty.path()).is_empty());
}

#[test]
fn a_wrong_length_key_is_unreadable() {
    let folder = made();
    let before = snapshot(folder.path());
    for key in [Vec::new(), vec![0x6b; 31], vec![0x6b; 33]] {
        assert_eq!(
            Library::open(folder.string(), key.clone()).map(drop),
            Err(OpenFailure::Refused {
                category: Refusal::KeyUnreadable,
                rolled_back: false,
            })
        );
        let fresh = TempFolder::new();
        assert_eq!(
            Library::create(fresh.string(), key).map(drop),
            Err(OpenFailure::CreationFailed {
                category: Refusal::KeyUnreadable
            })
        );
        assert!(snapshot(fresh.path()).is_empty());
    }
    assert_eq!(snapshot(folder.path()), before);
}

fn opml(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../kora-feed/tests/fixtures/opml")
        .join(name);
    std::fs::read(path).expect("fixture")
}

#[test]
fn import_summary_changes_nothing_then_import_adds() {
    use kora_ffi::library::SkipReason;
    let library = library();
    let summary = library.read_import(opml("skipped.opml")).expect("summary");
    let new: Vec<_> = summary
        .new
        .iter()
        .map(|e| (e.position, e.title.as_str()))
        .collect();
    assert_eq!(new[0], (1, "Good Show"));
    assert!(
        summary
            .skipped
            .iter()
            .any(|s| s.reason == SkipReason::MissingAddress)
    );
    assert!(
        summary
            .skipped
            .iter()
            .any(|s| s.reason == SkipReason::AddressUnsupportedScheme)
    );
    assert!(
        library.shows().expect("shows").is_empty(),
        "reading changed nothing"
    );

    let added = library.import_shows(opml("skipped.opml")).expect("import");
    assert_eq!(added.len(), summary.new.len());
    assert!(added.iter().all(|id| id.len() == 16));
    let shows = library.shows().expect("shows");
    assert_eq!(shows.len(), added.len());
    assert!(
        shows
            .iter()
            .all(|show| show.last_refresh == LastRefresh::NeverRead)
    );

    // Importing again: everything is already present, nothing is added.
    let again = library.read_import(opml("skipped.opml")).expect("summary");
    assert!(again.new.is_empty());
    assert_eq!(again.already_present.len(), added.len());
    assert!(
        library
            .import_shows(opml("skipped.opml"))
            .expect("import")
            .is_empty()
    );
}

#[test]
fn export_round_trips_and_leaves_private_shows_out_by_default() {
    let library = library();
    let added = library
        .import_shows(opml("pocket_casts.opml"))
        .expect("import");
    assert_eq!(added.len(), 172);
    library
        .add_show(
            "https://example.com/feed?token=abc123def456ghi789".to_string(),
            mixed(),
        )
        .expect("add a private show");
    assert_eq!(
        library.private_export_titles().expect("titles"),
        ["Mixed Example Show"]
    );
    let public = library.export_subscriptions(false).expect("export");
    assert!(!public.contains("abc123def456ghi789"));
    let everything = library.export_subscriptions(true).expect("export");
    assert!(everything.contains("abc123def456ghi789"));

    // The export imports into a new library as the same 173 shows.
    let other = self::library();
    assert_eq!(
        other
            .import_shows(everything.into_bytes())
            .expect("import")
            .len(),
        173
    );
}

#[test]
fn oversized_opml_is_refused_and_changes_nothing() {
    use kora_ffi::library::MAX_OPML_BYTES;
    let library = library();
    let mut bytes = opml("skipped.opml");
    bytes.resize(MAX_OPML_BYTES + 1, b' ');
    assert_eq!(
        library.read_import(bytes.clone()).unwrap_err(),
        KoraError::OpmlTooLarge
    );
    assert_eq!(
        library.import_shows(bytes).unwrap_err(),
        KoraError::OpmlTooLarge
    );
    assert!(library.shows().expect("shows").is_empty());
    let mut at_limit = opml("skipped.opml");
    at_limit.resize(MAX_OPML_BYTES, b' ');
    assert!(library.read_import(at_limit).is_ok());
}

#[test]
fn bad_opml_is_its_category() {
    let library = library();
    assert_eq!(
        library
            .read_import(b"not xml at all <".to_vec())
            .unwrap_err(),
        KoraError::OpmlNotXml
    );
    assert!(library.shows().expect("shows").is_empty());
}

/// The episodes of a newly added `rss_mixed.xml`: "Episode Two", then
/// "Episode One".
fn two_episodes(library: &Library) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let added = library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    let episodes = library.episodes(added.show.clone()).expect("episodes");
    (added.show, episodes[0].id.clone(), episodes[1].id.clone())
}

fn queue(library: &Library) -> Vec<Vec<u8>> {
    library
        .up_next()
        .expect("up next")
        .into_iter()
        .map(|item| item.id)
        .collect()
}

#[test]
fn up_next_actions_follow_the_queue_rules() {
    let library = library();
    let (show, two, one) = two_episodes(&library);
    assert!(queue(&library).is_empty());

    library.add_to_end(one.clone()).expect("add to end");
    library.play_next(two.clone()).expect("play next");
    assert_eq!(queue(&library), [two.clone(), one.clone()]);
    let items = library.up_next().expect("up next");
    assert!(items.iter().all(|item| item.in_up_next));
    assert_eq!(items[0].show, show);
    assert_eq!(items[0].show_title, "Mixed Example Show");
    assert_eq!(items[0].title, "Episode Two");

    library
        .move_up_next(two.clone(), None)
        .expect("move to end");
    assert_eq!(queue(&library), [one.clone(), two.clone()]);
    library
        .move_up_next(two.clone(), Some(one.clone()))
        .expect("move before");
    assert_eq!(queue(&library), [two.clone(), one.clone()]);
    // Adding a queued episode again moves it; it is never queued twice.
    library.add_to_end(two.clone()).expect("add to end");
    assert_eq!(queue(&library), [one.clone(), two.clone()]);
    assert_eq!(library.shows().expect("shows")[0].queued_episodes, 2);

    library.remove_from_up_next(one.clone()).expect("remove");
    assert_eq!(queue(&library), std::slice::from_ref(&two));
    // Removing what isn't queued changes nothing.
    library.remove_from_up_next(one.clone()).expect("remove");
    // Moving what isn't queued, or before what isn't queued, isn't found.
    assert_eq!(
        library.move_up_next(one.clone(), None).unwrap_err(),
        KoraError::NotFound
    );
    assert_eq!(
        library
            .move_up_next(two.clone(), Some(one.clone()))
            .unwrap_err(),
        KoraError::NotFound
    );
    assert_eq!(queue(&library), [two]);
}

#[test]
fn played_actions_leave_up_next_and_start_again() {
    let library = library();
    let (show, two, one) = two_episodes(&library);
    library.add_to_end(two.clone()).expect("queue");
    library.add_to_end(one.clone()).expect("queue");

    library.mark_played(two.clone()).expect("played");
    assert_eq!(queue(&library), std::slice::from_ref(&one));
    let episodes = library.episodes(show.clone()).expect("episodes");
    assert_eq!(episodes[0].status, EpisodeStatus::Played);
    assert!(!episodes[0].in_up_next);
    assert_eq!(library.shows().expect("shows")[0].played_episodes, 1);

    library.mark_unplayed(two.clone()).expect("unplayed");
    let episodes = library.episodes(show).expect("episodes");
    assert_eq!(episodes[0].status, EpisodeStatus::Unplayed);
    assert_eq!(episodes[0].position_ms, 0);
    // Marking unplayed doesn't queue it again.
    assert_eq!(queue(&library), [one]);
}

#[test]
fn queue_and_played_actions_need_a_known_episode() {
    let library = library();
    two_episodes(&library);
    for id in [Vec::new(), vec![0; 15], vec![0; 16]] {
        assert_eq!(
            library.play_next(id.clone()).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(
            library.add_to_end(id.clone()).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(
            library.move_up_next(id.clone(), None).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(
            library.remove_from_up_next(id.clone()).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(
            library.mark_played(id.clone()).unwrap_err(),
            KoraError::NotFound
        );
        assert_eq!(library.mark_unplayed(id).unwrap_err(), KoraError::NotFound);
    }
    assert!(queue(&library).is_empty());
}

#[test]
fn removing_a_show_empties_its_up_next_entries() {
    let library = library();
    let (show, two, _) = two_episodes(&library);
    library.play_next(two).expect("queue");
    library.remove_show(show).expect("remove");
    assert!(queue(&library).is_empty());
}

#[test]
fn search_folds_case_and_accents_and_groups_results() {
    let library = library();
    let (show, two, _) = two_episodes(&library);

    let results = library.search("  mIxEd  ".to_string()).expect("search");
    assert_eq!(results.shows.len(), 1);
    assert_eq!(results.shows[0].id, show);
    assert!(results.episodes.is_empty());
    assert_eq!(results.total_episodes, 0);

    let results = library.search("ÉPISODE two".to_string()).expect("search");
    assert!(results.shows.is_empty());
    assert_eq!(results.total_episodes, 1);
    assert_eq!(results.episodes.len(), 1);
    assert_eq!(results.episodes[0].id, two);
    assert_eq!(results.episodes[0].show_title, "Mixed Example Show");

    for nothing in ["", "   ", "nothing like this"] {
        let results = library.search(nothing.to_string()).expect("search");
        assert!(results.shows.is_empty(), "{nothing:?}");
        assert!(results.episodes.is_empty(), "{nothing:?}");
        assert_eq!(results.total_episodes, 0, "{nothing:?}");
    }
}
