//! A separate, simple model of the library, written from
//! contracts/library-rules.md's tables and ADR-013's rule table, plus a
//! seeded generator of actions and the feeds they read.
//!
//! The model keeps plain values: a position and a played flag per episode,
//! and Up Next as a list. Matching uses kora-feed's ADR-009 reconciliation and
//! OPML reader, which are kora-feed's contract; everything else is written
//! again here, without the library's code.

use std::collections::HashMap;

use kora_feed::feed::{FeedError, ParsedEpisode, ParsedFeed, parse_feed_bytes};
use kora_feed::identity::{EpisodeKeys, KnownEpisode, reconcile};
use kora_feed::opml::import_opml;
use kora_library::model::{EpisodeId, FailureReason, FeedAddress, LastRefresh, ShowId, Status};
use kora_library::refresh::{RefreshOutcome, RefreshRequest, RequestKind};
use kora_library::store::LibraryStore;
use kora_library::{Added, IdSource, Library, LibraryError};

use super::{Counter, Feed, Item, address, rss};

/// What the library and the model are compared on after every action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub counter: u64,
    pub shows: Vec<ShowSnapshot>,
    pub up_next: Vec<EpisodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowSnapshot {
    pub id: ShowId,
    pub title: String,
    pub description: String,
    pub address: String,
    pub previous: Vec<String>,
    pub podcast_guid: Option<String>,
    pub last_refresh: LastRefresh,
    pub queued: usize,
    pub played: usize,
    pub episodes: Vec<EpisodeSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeSnapshot {
    pub id: EpisodeId,
    pub title: String,
    pub published: Option<i64>,
    pub duration_secs: Option<u64>,
    pub audio: String,
    pub in_feed: bool,
    pub status: Status,
    pub position_ms: u64,
    pub time_left_ms: Option<u64>,
    pub queued: bool,
}

/// Observe a library through its queries only.
pub fn observe<S: LibraryStore>(library: &Library<S>) -> Snapshot {
    let shows = library
        .shows()
        .unwrap()
        .into_iter()
        .map(|record| {
            let show = record.show;
            ShowSnapshot {
                episodes: library
                    .episodes(show.id)
                    .unwrap()
                    .into_iter()
                    .map(|view| EpisodeSnapshot {
                        id: view.episode.id,
                        title: view.episode.title,
                        published: view.episode.published,
                        duration_secs: view.episode.duration_secs,
                        audio: view.episode.audio.expose_canonical().to_string(),
                        in_feed: view.episode.in_feed,
                        status: view.status,
                        position_ms: view.position_ms,
                        time_left_ms: view.time_left_ms,
                        queued: view.queued,
                    })
                    .collect(),
                id: show.id,
                title: show.title,
                description: show.description,
                address: show.address.expose_canonical().to_string(),
                previous: show
                    .previous_addresses
                    .iter()
                    .map(|a| a.expose_canonical().to_string())
                    .collect(),
                podcast_guid: show.podcast_guid,
                last_refresh: show.last_refresh,
                queued: record.queued,
                played: record.played,
            }
        })
        .collect();
    Snapshot {
        counter: library.store().counter().unwrap(),
        shows,
        up_next: library
            .up_next()
            .unwrap()
            .into_iter()
            .map(|view| view.episode.id)
            .collect(),
    }
}

#[derive(Debug, Clone)]
struct ModelShow {
    id: ShowId,
    title: String,
    description: String,
    address: FeedAddress,
    previous: Vec<FeedAddress>,
    podcast_guid: Option<String>,
    last_refresh: LastRefresh,
}

impl ModelShow {
    fn has_or_had(&self, address: &FeedAddress) -> bool {
        self.address.equivalent(address) || self.previous.iter().any(|p| p.equivalent(address))
    }
}

#[derive(Debug, Clone)]
struct ModelEpisode {
    id: EpisodeId,
    show: ShowId,
    title: String,
    published: Option<i64>,
    duration_secs: Option<u64>,
    audio: FeedAddress,
    keys: EpisodeKeys,
    in_feed: bool,
    feed_order: usize,
    position_ms: u64,
    played: bool,
}

type Parsed = Result<(ParsedFeed, Vec<ParsedEpisode>), FeedError>;

/// The model library.
#[derive(Debug, Clone, Default)]
pub struct Model {
    counter: u64,
    shows: Vec<ModelShow>,
    episodes: Vec<ModelEpisode>,
    up_next: Vec<EpisodeId>,
    /// Feeds already parsed, by their bytes: generated feeds repeat often.
    parsed: HashMap<Vec<u8>, Parsed>,
}

fn title_or_untitled(title: &str) -> String {
    if title.trim().is_empty() {
        "Untitled show".to_string()
    } else {
        title.to_string()
    }
}

fn reason(error: FeedError) -> FailureReason {
    match error {
        FeedError::Malformed => FailureReason::Malformed,
        FeedError::Unsupported => FailureReason::Unsupported,
        FeedError::Encoding => FailureReason::Encoding,
    }
}

impl Model {
    pub fn snapshot(&self) -> Snapshot {
        // Generated titles are ASCII, so lowercase and collapsed whitespace is
        // the whole fold.
        let fold = |title: &str| {
            title
                .to_ascii_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut shows: Vec<&ModelShow> = self.shows.iter().collect();
        shows.sort_by(|a, b| fold(&a.title).cmp(&fold(&b.title)).then(a.id.cmp(&b.id)));
        let shows = shows
            .into_iter()
            .map(|show| {
                let mut episodes: Vec<&ModelEpisode> =
                    self.episodes.iter().filter(|e| e.show == show.id).collect();
                episodes.sort_by(|a, b| {
                    let date = match (a.published, b.published) {
                        (Some(x), Some(y)) => y.cmp(&x),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    };
                    date.then(a.feed_order.cmp(&b.feed_order))
                        .then(a.id.cmp(&b.id))
                });
                let queued = |id: EpisodeId| self.up_next.contains(&id);
                ShowSnapshot {
                    id: show.id,
                    title: show.title.clone(),
                    description: show.description.clone(),
                    address: show.address.expose_canonical().to_string(),
                    previous: show
                        .previous
                        .iter()
                        .map(|a| a.expose_canonical().to_string())
                        .collect(),
                    podcast_guid: show.podcast_guid.clone(),
                    last_refresh: show.last_refresh,
                    queued: episodes.iter().filter(|e| queued(e.id)).count(),
                    played: episodes.iter().filter(|e| e.played).count(),
                    episodes: episodes
                        .iter()
                        .map(|e| EpisodeSnapshot {
                            id: e.id,
                            title: e.title.clone(),
                            published: e.published,
                            duration_secs: e.duration_secs,
                            audio: e.audio.expose_canonical().to_string(),
                            in_feed: e.in_feed,
                            status: if e.played {
                                Status::Played
                            } else if e.position_ms > 10_000 {
                                Status::InProgress
                            } else {
                                Status::Unplayed
                            },
                            position_ms: e.position_ms,
                            time_left_ms: e
                                .duration_secs
                                .map(|d| d as i128 * 1_000 - e.position_ms as i128)
                                .filter(|left| *left > 0)
                                .map(|left| left as u64),
                            queued: queued(e.id),
                        })
                        .collect(),
                }
            })
            .collect();
        Snapshot {
            counter: self.counter,
            shows,
            up_next: self.up_next.clone(),
        }
    }

    pub fn show_ids(&self) -> Vec<ShowId> {
        self.shows.iter().map(|s| s.id).collect()
    }

    pub fn episode_ids(&self) -> Vec<EpisodeId> {
        self.episodes.iter().map(|e| e.id).collect()
    }

    pub fn up_next(&self) -> &[EpisodeId] {
        &self.up_next
    }

    fn parse(&mut self, bytes: &[u8]) -> Parsed {
        self.parsed
            .entry(bytes.to_vec())
            .or_insert_with(|| parse_feed_bytes(bytes))
            .clone()
    }

    fn episode(&mut self, id: EpisodeId) -> Result<&mut ModelEpisode, LibraryError> {
        self.episodes
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or(LibraryError::NotFound)
    }

    // Shows (contract § Shows).

    pub fn add_show(
        &mut self,
        address: &FeedAddress,
        feed: &[u8],
        ids: &mut Counter,
    ) -> Result<Added, LibraryError> {
        if let Some(show) = self.shows.iter().find(|s| s.has_or_had(address)) {
            return Ok(Added {
                show: show.id,
                already_present: true,
            });
        }
        let (feed, entries) = self.parse(feed).map_err(LibraryError::Feed)?;
        let id = ShowId::from_bytes(ids.next_id().unwrap());
        for (order, entry) in entries.into_iter().enumerate() {
            self.episodes.push(ModelEpisode {
                id: EpisodeId::from_bytes(ids.next_id().unwrap()),
                show: id,
                title: entry.title.clone(),
                published: entry.published,
                duration_secs: entry.duration_secs,
                audio: entry.enclosure.clone(),
                keys: EpisodeKeys::from_episode(&entry),
                in_feed: true,
                feed_order: order,
                position_ms: 0,
                played: false,
            });
        }
        self.shows.push(ModelShow {
            id,
            title: title_or_untitled(&feed.title),
            description: feed.description,
            address: address.secured(),
            previous: Vec::new(),
            podcast_guid: feed.podcast_guid,
            last_refresh: LastRefresh::Succeeded,
        });
        self.counter += 1;
        Ok(Added {
            show: id,
            already_present: false,
        })
    }

    pub fn remove_show(&mut self, id: ShowId) -> Result<(), LibraryError> {
        if !self.shows.iter().any(|s| s.id == id) {
            return Err(LibraryError::NotFound);
        }
        let gone: Vec<EpisodeId> = self
            .episodes
            .iter()
            .filter(|e| e.show == id)
            .map(|e| e.id)
            .collect();
        self.shows.retain(|s| s.id != id);
        self.episodes.retain(|e| e.show != id);
        self.up_next.retain(|e| !gone.contains(e));
        self.counter += 1;
        Ok(())
    }

    pub fn import(&mut self, opml: &[u8], ids: &mut Counter) -> Result<Vec<ShowId>, LibraryError> {
        let existing: Vec<FeedAddress> = self
            .shows
            .iter()
            .flat_map(|s| std::iter::once(s.address.clone()).chain(s.previous.clone()))
            .collect();
        let report = import_opml(opml, &existing).map_err(LibraryError::Opml)?;
        let mut added = Vec::new();
        for entry in report.imported {
            let id = ShowId::from_bytes(ids.next_id().unwrap());
            self.shows.push(ModelShow {
                id,
                title: title_or_untitled(&entry.title),
                description: String::new(),
                address: entry.address,
                previous: Vec::new(),
                podcast_guid: None,
                last_refresh: LastRefresh::NeverRead,
            });
            self.counter += 1;
            added.push(id);
        }
        Ok(added)
    }

    // Refresh (contract § Refresh).

    pub fn begin_refresh(&self, id: ShowId) -> Result<RefreshRequest, LibraryError> {
        let show = self
            .shows
            .iter()
            .find(|s| s.id == id)
            .ok_or(LibraryError::NotFound)?;
        Ok(RefreshRequest {
            show: id,
            url: show.address.secured(),
            kind: RequestKind::Current,
        })
    }

    fn applies(&self, request: &RefreshRequest) -> Option<usize> {
        let at = self.shows.iter().position(|s| s.id == request.show)?;
        let show = &self.shows[at];
        let applies = match request.kind {
            RequestKind::Current => show.address.equivalent(&request.url),
            RequestKind::Announced => {
                !show.address.equivalent(&request.url)
                    && !self
                        .shows
                        .iter()
                        .any(|other| other.id != show.id && other.has_or_had(&request.url))
            }
        };
        applies.then_some(at)
    }

    pub fn fail_refresh(&mut self, request: &RefreshRequest, why: FailureReason) -> RefreshOutcome {
        let Some(at) = self.applies(request) else {
            return RefreshOutcome::Discarded;
        };
        if request.kind == RequestKind::Current {
            self.shows[at].last_refresh = LastRefresh::Failed(why);
        }
        RefreshOutcome::Failed(why)
    }

    pub fn complete_refresh(
        &mut self,
        request: &RefreshRequest,
        bytes: &[u8],
        ids: &mut Counter,
    ) -> RefreshOutcome {
        let Some(at) = self.applies(request) else {
            return RefreshOutcome::Discarded;
        };
        let (feed, entries) = match self.parse(bytes) {
            Ok(snapshot) => snapshot,
            Err(error) => return self.fail_refresh(request, reason(error)),
        };
        let show_id = request.show;
        let known: Vec<KnownEpisode> = self
            .episodes
            .iter()
            .filter(|e| e.show == show_id)
            .map(|e| KnownEpisode {
                id: e.id,
                keys: e.keys.clone(),
            })
            .collect();
        let mut allocate = || EpisodeId::from_bytes(ids.next_id().unwrap());
        let result = reconcile(&known, (feed.clone(), entries.clone()), &mut allocate);

        let show = &mut self.shows[at];
        show.title = title_or_untitled(&feed.title);
        show.description = feed.description.clone();
        if feed.podcast_guid.is_some() {
            show.podcast_guid = feed.podcast_guid.clone();
        }
        show.last_refresh = LastRefresh::Succeeded;
        match request.kind {
            RequestKind::Current => show.address = show.address.secured(),
            RequestKind::Announced => {
                let old = show.address.clone();
                show.previous.retain(|p| !p.equivalent(&request.url));
                show.previous.push(old);
                show.address = request.url.clone();
            }
        }
        let current = show.address.clone();

        // Each entry's position: the first unused equal entry in the feed.
        let mut used = vec![false; entries.len()];
        let mut place = |parsed: &ParsedEpisode| {
            let at = (0..entries.len())
                .find(|&i| !used[i] && entries[i] == *parsed)
                .unwrap();
            used[at] = true;
            at
        };
        for matched in &result.matched {
            let order = place(&matched.episode);
            let episode = self
                .episodes
                .iter_mut()
                .find(|e| e.id == matched.id)
                .unwrap();
            episode.title = matched.episode.title.clone();
            episode.published = matched.episode.published;
            episode.duration_secs = matched.episode.duration_secs;
            episode.audio = matched.episode.enclosure.clone();
            episode.keys = EpisodeKeys::from_episode(&matched.episode);
            episode.in_feed = true;
            episode.feed_order = order;
        }
        for new in &result.new {
            let order = place(&new.episode);
            self.episodes.push(ModelEpisode {
                id: new.id,
                show: show_id,
                title: new.episode.title.clone(),
                published: new.episode.published,
                duration_secs: new.episode.duration_secs,
                audio: new.episode.enclosure.clone(),
                keys: EpisodeKeys::from_episode(&new.episode),
                in_feed: true,
                feed_order: order,
                position_ms: 0,
                played: false,
            });
        }
        for missing in &result.missing {
            self.episodes
                .iter_mut()
                .find(|e| e.id == *missing)
                .unwrap()
                .in_feed = false;
        }
        let follow_up = match (request.kind, result.announced_address) {
            (RequestKind::Current, Some(announced))
                if !current.equivalent(&announced)
                    && !self
                        .shows
                        .iter()
                        .any(|s| s.id != show_id && s.has_or_had(&announced)) =>
            {
                Some(RefreshRequest {
                    show: show_id,
                    url: announced.secured(),
                    kind: RequestKind::Announced,
                })
            }
            _ => None,
        };
        RefreshOutcome::Updated {
            new_episodes: result.new.len(),
            follow_up,
        }
    }

    // Up Next (contract § Up Next).

    pub fn play_next(&mut self, id: EpisodeId) -> Result<(), LibraryError> {
        self.episode(id)?;
        if self.up_next.first() != Some(&id) {
            self.up_next.retain(|e| *e != id);
            self.up_next.insert(0, id);
            self.counter += 1;
        }
        Ok(())
    }

    pub fn add_to_end(&mut self, id: EpisodeId) -> Result<(), LibraryError> {
        self.episode(id)?;
        if self.up_next.last() != Some(&id) {
            self.up_next.retain(|e| *e != id);
            self.up_next.push(id);
            self.counter += 1;
        }
        Ok(())
    }

    pub fn move_in_up_next(
        &mut self,
        id: EpisodeId,
        before: Option<EpisodeId>,
    ) -> Result<(), LibraryError> {
        self.episode(id)?;
        let Some(at) = self.up_next.iter().position(|e| *e == id) else {
            return Err(LibraryError::NotFound);
        };
        if before == Some(id) {
            return Ok(());
        }
        let mut others = self.up_next.clone();
        others.remove(at);
        let target = match before {
            Some(before) => others
                .iter()
                .position(|e| *e == before)
                .ok_or(LibraryError::NotFound)?,
            None => others.len(),
        };
        if target != at {
            others.insert(target, id);
            self.up_next = others;
            self.counter += 1;
        }
        Ok(())
    }

    pub fn remove_from_up_next(&mut self, id: EpisodeId) -> Result<(), LibraryError> {
        self.episode(id)?;
        if self.up_next.contains(&id) {
            self.up_next.retain(|e| *e != id);
            self.counter += 1;
        }
        Ok(())
    }

    // Played state and progress (contract § Played state and progress).

    fn finish_now(&mut self, id: EpisodeId) {
        let episode = self.episodes.iter_mut().find(|e| e.id == id).unwrap();
        if !episode.played {
            episode.played = true;
            self.counter += 1;
        }
        if self.up_next.contains(&id) {
            self.up_next.retain(|e| *e != id);
            self.counter += 1;
        }
    }

    fn progress_now(&mut self, id: EpisodeId, position: u64) {
        let episode = self.episodes.iter_mut().find(|e| e.id == id).unwrap();
        if position > episode.position_ms {
            episode.position_ms = position;
            self.counter += 1;
        }
    }

    pub fn mark_played(&mut self, id: EpisodeId) -> Result<(), LibraryError> {
        self.episode(id)?;
        self.finish_now(id);
        Ok(())
    }

    pub fn mark_unplayed(&mut self, id: EpisodeId) -> Result<(), LibraryError> {
        let episode = self.episode(id)?;
        let mut ops = 0;
        if episode.played {
            episode.played = false;
            ops += 1;
        }
        if episode.position_ms != 0 {
            episode.position_ms = 0;
            ops += 1;
        }
        self.counter += ops;
        Ok(())
    }

    pub fn progress(&mut self, id: EpisodeId, position: u64) -> Result<(), LibraryError> {
        self.episode(id)?;
        self.progress_now(id, position);
        Ok(())
    }

    pub fn seek(&mut self, id: EpisodeId, position: u64) -> Result<(), LibraryError> {
        let episode = self.episode(id)?;
        if episode.position_ms != position {
            episode.position_ms = position;
            self.counter += 1;
        }
        Ok(())
    }

    pub fn stop(
        &mut self,
        id: EpisodeId,
        position: u64,
        length: Option<u64>,
    ) -> Result<(), LibraryError> {
        self.episode(id)?;
        self.progress_now(id, position);
        // Near the end: at most min(30 s, 5% of the length) left.
        let near_end = match length {
            Some(length) if length > 0 => {
                let left = length.saturating_sub(position);
                left <= 30_000 && left * 20 <= length
            }
            _ => false,
        };
        if near_end {
            self.finish_now(id);
        }
        Ok(())
    }

    pub fn finish(&mut self, id: EpisodeId, position: u64) -> Result<(), LibraryError> {
        self.episode(id)?;
        self.progress_now(id, position);
        self.finish_now(id);
        Ok(())
    }

    pub fn start(&mut self, id: EpisodeId) -> Result<u64, LibraryError> {
        let episode = self.episode(id)?;
        if !episode.played {
            return Ok(episode.position_ms);
        }
        let mut ops = 1;
        if episode.position_ms != 0 {
            episode.position_ms = 0;
            ops += 1;
        }
        episode.played = false;
        self.counter += ops;
        Ok(0)
    }
}

/// SplitMix64: small, seeded and good enough to generate actions.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n`; `n` must be above 0.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    /// True `percent` times in 100.
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<T: Clone>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.below(items.len())].clone())
    }
}

/// A publisher: one feed, served at its home address and at the address it
/// may move to.
#[derive(Debug, Clone)]
pub struct Publisher {
    pub feed: Feed,
    pub home: String,
    pub moved: String,
    addresses: [FeedAddress; 2],
    bytes: Vec<u8>,
}

/// The feeds the generated actions read, and outstanding refresh requests.
#[derive(Debug, Clone)]
pub struct World {
    pub publishers: Vec<Publisher>,
    pub pending: Vec<RefreshRequest>,
    next_item: usize,
}

/// How a generated retrieval ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retrieval {
    /// The bytes the address serves, or a failure if nothing is served there.
    Serve,
    /// Bytes that aren't a feed.
    Garbage,
    Fail(FailureReason),
}

/// A change to one publisher's feed; nothing in the library changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mutation {
    AddItem,
    DropItem,
    EditTitle,
    ChangeAudio,
    ChangeGuid,
    Reorder,
    Retitle,
    /// Announce the publisher's own moved address.
    AnnounceMove,
    /// Announce another publisher's home, which another show may use.
    AnnounceOther(usize),
    /// Announce the address the feed is already at.
    AnnounceHome,
    StopAnnouncing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Mutate(usize, Mutation),
    Add {
        url: String,
        garbage: bool,
    },
    Remove(ShowId),
    /// Begin a refresh and complete it at once.
    Refresh(ShowId, Retrieval),
    /// Begin a refresh and keep the request for later.
    Begin(ShowId),
    /// Complete a kept request, which may no longer apply.
    Complete(usize, Retrieval),
    Import(Vec<u8>),
    PlayNext(EpisodeId),
    AddToEnd(EpisodeId),
    Move(EpisodeId, Option<EpisodeId>),
    Dequeue(EpisodeId),
    MarkPlayed(EpisodeId),
    MarkUnplayed(EpisodeId),
    Progress(EpisodeId, u64),
    Seek(EpisodeId, u64),
    Stop(EpisodeId, u64, Option<u64>),
    Finish(EpisodeId, u64),
    Start(EpisodeId),
}

const MISSING_EPISODE: [u8; 16] = [0xEF; 16];

impl World {
    pub fn new(rng: &mut Rng) -> Self {
        let mut world = World {
            publishers: Vec::new(),
            pending: Vec::new(),
            next_item: 0,
        };
        for k in 0..5 {
            let mut feed = Feed::new(&format!("Show {k}"), Vec::new());
            feed.description = format!("About show {k}");
            if rng.chance(50) {
                feed.podcast_guid = Some(format!("guid-{k}"));
            }
            let home = format!("https://feeds.example.com/p{k}.xml");
            let moved = format!("https://moved.example.org/p{k}.xml");
            world.publishers.push(Publisher {
                feed,
                addresses: [address(&home), address(&moved)],
                home,
                moved,
                bytes: Vec::new(),
            });
            for _ in 0..rng.below(6) {
                let item = world.item(rng, k);
                world.publishers[k].feed.items.push(item);
            }
            world.publishers[k].bytes = rss(&world.publishers[k].feed);
        }
        world
    }

    fn item(&mut self, rng: &mut Rng, publisher: usize) -> Item {
        self.next_item += 1;
        let n = self.next_item;
        Item {
            guid: rng.chance(80).then(|| format!("g{n}")),
            title: format!("Episode {n}"),
            audio: format!("https://cdn.example.com/p{publisher}/e{n}.mp3"),
            // A few share a day, and some are undated.
            published: rng
                .chance(90)
                .then(|| 1_700_000_000 + (rng.below(20) as i64) * 86_400),
            duration_secs: rng.chance(85).then(|| 60 + rng.below(3_600) as u64),
        }
    }

    /// The bytes served at `url`, if any publisher serves it.
    pub fn serve(&self, url: &FeedAddress) -> Option<Vec<u8>> {
        self.publishers
            .iter()
            .find(|p| p.addresses.iter().any(|a| a.equivalent(url)))
            .map(|p| p.bytes.clone())
    }

    pub fn mutate(&mut self, rng: &mut Rng, k: usize, mutation: Mutation) {
        let item = self.item(rng, k);
        let other_home = |world: &World, other: usize| world.publishers[other].home.clone();
        let announce = match mutation {
            Mutation::AnnounceOther(other) => Some(Some(other_home(self, other))),
            Mutation::AnnounceMove => Some(Some(self.publishers[k].moved.clone())),
            Mutation::AnnounceHome => Some(Some(self.publishers[k].home.clone())),
            Mutation::StopAnnouncing => Some(None),
            _ => None,
        };
        let feed = &mut self.publishers[k].feed;
        let len = feed.items.len();
        let at = if len > 0 { rng.below(len) } else { 0 };
        match mutation {
            Mutation::AddItem => feed.items.insert(at, item),
            Mutation::DropItem if len > 0 => {
                feed.items.remove(at);
            }
            Mutation::EditTitle if len > 0 => feed.items[at].title.push_str(" (edited)"),
            Mutation::ChangeAudio if len > 0 => feed.items[at].audio = item.audio,
            Mutation::ChangeGuid if len > 0 => feed.items[at].guid = item.guid,
            Mutation::Reorder => feed.items.reverse(),
            Mutation::Retitle => feed.title.push('!'),
            _ => {}
        }
        if let Some(announce) = announce {
            feed.new_feed_url = announce;
        }
        self.publishers[k].bytes = rss(&self.publishers[k].feed);
    }
}

/// An OPML file listing these (title, address) entries; an entry without an
/// address is written without `xmlUrl`.
pub fn opml(entries: &[(String, Option<String>)]) -> Vec<u8> {
    let mut xml = String::from("<?xml version=\"1.0\"?>\n<opml version=\"2.0\"><body>\n");
    for (title, url) in entries {
        match url {
            Some(url) => xml.push_str(&format!(
                "<outline type=\"rss\" text=\"{title}\" xmlUrl=\"{url}\"/>\n"
            )),
            None => xml.push_str(&format!("<outline type=\"rss\" text=\"{title}\"/>\n")),
        }
    }
    xml.push_str("</body></opml>\n");
    xml.into_bytes()
}

/// Generate the next action from the model's current state.
pub fn generate(rng: &mut Rng, model: &Model, world: &World) -> Action {
    let shows = model.show_ids();
    let episodes = model.episode_ids();
    let show = |rng: &mut Rng| {
        if rng.chance(5) {
            missing_show()
        } else {
            rng.pick(&shows).unwrap_or_else(missing_show)
        }
    };
    let episode = |rng: &mut Rng| {
        if rng.chance(5) {
            EpisodeId::from_bytes(MISSING_EPISODE)
        } else {
            rng.pick(&episodes)
                .unwrap_or(EpisodeId::from_bytes(MISSING_EPISODE))
        }
    };
    let retrieval = |rng: &mut Rng| match rng.below(10) {
        0 => Retrieval::Garbage,
        1 => Retrieval::Fail(FailureReason::HttpStatus(404)),
        2 => Retrieval::Fail(FailureReason::TimedOut),
        _ => Retrieval::Serve,
    };
    let position = |rng: &mut Rng| match rng.below(4) {
        0 => 0,
        1 => 9_000 + rng.below(3_000) as u64,
        _ => rng.below(4_000_000) as u64,
    };
    let publishers = world.publishers.len();
    match rng.below(100) {
        0..=11 => {
            let k = rng.below(publishers);
            let mutation = match rng.below(11) {
                0 | 1 => Mutation::AddItem,
                2 => Mutation::DropItem,
                3 => Mutation::EditTitle,
                4 => Mutation::ChangeAudio,
                5 => Mutation::ChangeGuid,
                6 => Mutation::Reorder,
                7 => Mutation::Retitle,
                8 => Mutation::AnnounceMove,
                9 => Mutation::AnnounceOther(rng.below(publishers)),
                _ => match rng.below(2) {
                    0 => Mutation::AnnounceHome,
                    _ => Mutation::StopAnnouncing,
                },
            };
            Action::Mutate(k, mutation)
        }
        12..=19 => {
            let p = &world.publishers[rng.below(publishers)];
            let url = match rng.below(5) {
                0 => p.home.replacen("https://", "http://", 1),
                1 => p.home.replacen("https://", "feed://", 1),
                2 => p.moved.clone(),
                _ => p.home.clone(),
            };
            Action::Add {
                url,
                garbage: rng.chance(5),
            }
        }
        20..=22 => Action::Remove(show(rng)),
        23..=34 => Action::Refresh(show(rng), retrieval(rng)),
        35..=37 => Action::Begin(show(rng)),
        38..=42 if !world.pending.is_empty() => {
            Action::Complete(rng.below(world.pending.len()), retrieval(rng))
        }
        43..=45 => {
            if rng.chance(5) {
                return Action::Import(b"not an opml file".to_vec());
            }
            let entries = (0..rng.below(5))
                .map(|i| {
                    let title = format!("Imported {}", rng.below(50));
                    let url = match rng.below(6) {
                        0 => None,
                        1 => Some(format!("https://feeds.example.net/unknown{i}.xml")),
                        2 => Some(
                            world.publishers[rng.below(publishers)]
                                .home
                                .replacen("https://", "http://", 1),
                        ),
                        3 => Some(world.publishers[rng.below(publishers)].moved.clone()),
                        _ => Some(world.publishers[rng.below(publishers)].home.clone()),
                    };
                    (title, url)
                })
                .collect::<Vec<_>>();
            Action::Import(opml(&entries))
        }
        46..=53 => Action::PlayNext(episode(rng)),
        54..=60 => Action::AddToEnd(episode(rng)),
        61..=66 => {
            let queued = model.up_next().to_vec();
            let moving = rng.pick(&queued).unwrap_or_else(|| episode(rng));
            let before = match rng.below(4) {
                0 => None,
                1 => Some(episode(rng)),
                _ => rng.pick(&queued),
            };
            Action::Move(moving, before)
        }
        67..=70 => Action::Dequeue(episode(rng)),
        71..=75 => Action::MarkPlayed(episode(rng)),
        76..=79 => Action::MarkUnplayed(episode(rng)),
        80..=85 => Action::Progress(episode(rng), position(rng)),
        86..=89 => Action::Seek(episode(rng), position(rng)),
        90..=94 => {
            let length = match rng.below(4) {
                0 => None,
                1 => Some(0),
                _ => Some(60_000 + rng.below(4_000_000) as u64),
            };
            let near = length
                .filter(|_| rng.chance(50))
                .map(|l| l.saturating_sub(rng.below(40_000) as u64));
            Action::Stop(episode(rng), near.unwrap_or_else(|| position(rng)), length)
        }
        95..=96 => Action::Finish(episode(rng), position(rng)),
        _ => Action::Start(episode(rng)),
    }
}

fn missing_show() -> ShowId {
    ShowId::from_bytes([0xEE; 16])
}
