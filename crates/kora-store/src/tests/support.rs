//! Test support shared by the unit tests in `src/tests/` and the integration
//! tests in `tests/`: temporary folders, a made-up key, made-up shows and
//! episodes carrying scan markers, and snapshots to compare. Everything here is
//! made up; nothing points at a real library, feed or key.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use kafkade_crypt::DatabaseKey;
use kafkade_store::LibraryPaths;
use kora_feed::chapters::Chapter;
use kora_library::change::{Batch, Change, Op};
use kora_library::model::{
    Episode, EpisodeId, EpisodeKeys, FailureReason, FeedAddress, LastRefresh, QueueEntry, Show,
    ShowId,
};
use kora_library::store::{EpisodeRecord, LibraryStore, ShowRecord};
use kora_store::{DATABASE, EncryptedStore};

/// The made-up content marker every title, address and text carries, so a scan
/// finds any of it left readable (contracts/shared-checks.md § Made-up data).
pub const MARKER: &str = "KORAMARKER006";

/// The made-up database key: 32 bytes no real key would be.
pub const KEY: [u8; 32] = {
    let mut key = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        key[i] = (i as u8).wrapping_mul(37).wrapping_add(11) ^ 0xa5;
        i += 1;
    }
    key
};

/// Another made-up key, for a wrong-key case.
pub const OTHER_KEY: [u8; 32] = [0x3c; 32];

/// The made-up library id.
pub const LIBRARY_ID: [u8; 16] = *b"kora-made-up-id!";

pub fn key() -> DatabaseKey {
    DatabaseKey::from_bytes(&KEY)
}

pub fn other_key() -> DatabaseKey {
    DatabaseKey::from_bytes(&OTHER_KEY)
}

/// A new, empty folder in the system's temporary folder, removed with what it
/// holds when dropped.
pub struct TempFolder(PathBuf);

impl TempFolder {
    pub fn new() -> TempFolder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "kora-store-test-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("make a temporary folder");
        TempFolder(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A new library in a new temporary folder.
pub fn new_library() -> (TempFolder, EncryptedStore) {
    let folder = TempFolder::new();
    let store = EncryptedStore::create(folder.path(), &key()).expect("create a library");
    (folder, store)
}

/// The library's lease's file name, from kafkade-store's names.
pub fn lease_name() -> String {
    LibraryPaths::new(Path::new(DATABASE))
        .expect("the database's name")
        .lease()
        .file_name()
        .expect("a file name")
        .to_string_lossy()
        .into_owned()
}

/// `files(folder)`, leaving out the library's lease's file while it is empty:
/// the one file taking the lease may create (spec 008 FR-008, SC-002). A lease
/// file holding any byte stays in, so a comparison sees it.
pub fn files_but_lease(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = files(folder);
    if files.get(&lease_name()).is_some_and(Vec::is_empty) {
        files.remove(&lease_name());
    }
    files
}

/// `names(folder)`, leaving out the library's lease's file while it is empty.
pub fn names_but_lease(folder: &Path) -> Vec<String> {
    let kept = files_but_lease(folder);
    names(folder)
        .into_iter()
        .filter(|name| kept.contains_key(name))
        .collect()
}

/// Every file directly in `folder`, by name, with its bytes.
pub fn files(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let Ok(entries) = fs::read_dir(folder) else {
        return files;
    };
    for entry in entries {
        let entry = entry.expect("list the folder");
        let name = entry.file_name().to_string_lossy().into_owned();
        let bytes = if entry.file_type().expect("a file type").is_dir() {
            b"<folder>".to_vec()
        } else {
            fs::read(entry.path()).expect("read a file")
        };
        files.insert(name, bytes);
    }
    files
}

pub fn names(folder: &Path) -> Vec<String> {
    files(folder).into_keys().collect()
}

pub fn database(folder: &Path) -> PathBuf {
    folder.join(DATABASE)
}

pub fn address(text: &str) -> FeedAddress {
    FeedAddress::parse(text).unwrap_or_else(|error| panic!("a made-up address: {error}"))
}

pub fn show_id(n: u8) -> ShowId {
    ShowId::from_bytes([n; 16])
}

pub fn episode_id(n: u8) -> EpisodeId {
    EpisodeId::from_bytes([n; 16])
}

/// Show `n`, at a made-up address carrying the marker.
pub fn show(n: u8) -> Show {
    Show {
        id: show_id(n),
        title: format!("{MARKER}SHOWTITLE{n:03}"),
        description: format!("{MARKER}SHOWDESC{n:03}"),
        address: address(&format!("https://feeds.example.com/{MARKER}FEED{n:03}.xml")),
        previous_addresses: Vec::new(),
        podcast_guid: Some(format!("{MARKER}GUID{n:03}")),
        last_refresh: LastRefresh::Succeeded,
    }
}

/// A private show: its address carries a made-up credential.
pub fn private_show(n: u8) -> Show {
    Show {
        address: address(&format!(
            "https://listener:{MARKER}SECRET@private.example.com/{MARKER}TOKEN{n:03}/rss"
        )),
        last_refresh: LastRefresh::Failed(FailureReason::HttpStatus(401)),
        ..show(n)
    }
}

/// Episode `n` of show `show`, with two chapters.
pub fn episode(n: u8, show: u8) -> Episode {
    let audio = address(&format!("https://cdn.example.com/{MARKER}AUDIO{n:03}.mp3"));
    Episode {
        id: episode_id(n),
        show: show_id(show),
        title: format!("{MARKER}EPISODE{n:03}"),
        published: Some(1_700_000_000 + i64::from(n)),
        duration_secs: Some(1_800),
        chapters: vec![
            Chapter {
                title: format!("{MARKER}CHAPTER{n:03}A"),
                start_ms: 0,
                end_ms: Some(60_000),
                url: Some(format!("https://example.com/{MARKER}CHAPTERURL{n:03}")),
            },
            Chapter {
                title: format!("{MARKER}CHAPTER{n:03}B"),
                start_ms: 60_000,
                end_ms: None,
                url: None,
            },
        ],
        keys: EpisodeKeys {
            publisher_id: Some(format!("{MARKER}PUBLISHER{n:03}")),
            enclosure: audio.clone(),
            normalized_title: format!("{MARKER}episode{n:03}").to_lowercase(),
            published_day: Some(19_675),
        },
        audio,
        in_feed: true,
        feed_order: u32::from(n),
    }
}

pub fn changes(first: u64, ops: Vec<Op>) -> Vec<Change> {
    ops.into_iter()
        .zip(first..)
        .map(|(op, counter)| Change { counter, op })
        .collect()
}

/// Show 1 (private) and show 2, with episodes 1 to 3 of show 1 and 4 of show 2:
/// episode 1 queued and played, episode 2 half heard. Counters 1 to 5.
pub fn seed_batch() -> Batch {
    Batch {
        changes: changes(
            1,
            vec![
                Op::Subscribe { show: show_id(1) },
                Op::Subscribe { show: show_id(2) },
                Op::QueueInsert {
                    episode: episode_id(1),
                    index: "V".into(),
                },
                Op::MarkPlayed {
                    episode: episode_id(1),
                },
                Op::Advance {
                    episode: episode_id(2),
                    position_ms: 300_000,
                },
            ],
        ),
        write_shows: vec![private_show(1), show(2)],
        write_episodes: vec![episode(1, 1), episode(2, 1), episode(3, 1), episode(4, 2)],
        ..Batch::default()
    }
}

/// Everything a store holds, in a stable order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    pub shows: Vec<ShowRecord>,
    pub episodes: Vec<Vec<EpisodeRecord>>,
    pub queue: Vec<QueueEntry>,
    pub counter: u64,
}

pub fn contents(store: &impl LibraryStore) -> Contents {
    let mut shows = store.shows().expect("shows");
    shows.sort_by_key(|record| record.show.id);
    let episodes = shows
        .iter()
        .map(|record| {
            let mut episodes = store.episodes(record.show.id).expect("episodes");
            episodes.sort_by_key(|record| record.episode.id);
            episodes
        })
        .collect();
    Contents {
        shows,
        episodes,
        queue: store.queue().expect("queue"),
        counter: store.counter().expect("counter"),
    }
}
