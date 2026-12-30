//! Refresh (research R7): the caller asks what to retrieve, retrieves it, and
//! hands the bytes back with the same request. The library checks that the
//! request still applies before changing anything.

use std::collections::HashMap;

use kora_feed::feed::{FeedError, ParsedEpisode, ParsedFeed, parse_feed_bytes};
use kora_feed::identity::{KnownEpisode, reconcile};

use crate::model::{Episode, EpisodeId, FailureReason, FeedAddress, LastRefresh, Show, ShowId};
use crate::store::LibraryStore;
use crate::{IdSource, Ids, Library, LibraryError, Plan, new_episode, show_title};

/// What a refresh request retrieves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RequestKind {
    /// The show's current address.
    Current,
    /// A follow-up for the address the show's feed announced.
    Announced,
}

/// What to retrieve for one show. `url` is always the `https` form and can be
/// a credential: never log it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshRequest {
    pub show: ShowId,
    pub url: FeedAddress,
    pub kind: RequestKind,
}

/// What a completed or failed refresh did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshOutcome {
    /// The feed was read and the show updated.
    Updated {
        new_episodes: usize,
        /// A follow-up for a newly announced address, at most one per refresh.
        follow_up: Option<RefreshRequest>,
    },
    /// The feed couldn't be retrieved or read. For a current address the
    /// reason was recorded; for an announced one nothing changed.
    Failed(FailureReason),
    /// The request no longer applies; nothing changed.
    Discarded,
}

impl From<FeedError> for FailureReason {
    fn from(error: FeedError) -> Self {
        match error {
            FeedError::Malformed => FailureReason::Malformed,
            FeedError::Unsupported => FailureReason::Unsupported,
            FeedError::Encoding => FailureReason::Encoding,
        }
    }
}

impl<S: LibraryStore> Library<S> {
    /// The request that refreshes a show from its current address.
    pub fn begin_refresh(&self, show: ShowId) -> Result<RefreshRequest, LibraryError> {
        let show = self.show(show)?;
        Ok(RefreshRequest {
            show: show.id,
            url: show.address.secured(),
            kind: RequestKind::Current,
        })
    }

    /// Hand back the bytes retrieved for `request`. A readable feed matches
    /// episodes by ADR-009, updates published fields only and adds unmatched
    /// entries unplayed; listening state and Up Next never change.
    pub fn complete_refresh(
        &self,
        request: &RefreshRequest,
        feed: &[u8],
        ids: &mut dyn IdSource,
    ) -> Result<RefreshOutcome, LibraryError> {
        self.change(|store, plan| {
            let Some(show) = still_applies(store, request)? else {
                return Ok(RefreshOutcome::Discarded);
            };
            match parse_feed_bytes(feed) {
                Ok(snapshot) => update(store, plan, request, show, snapshot, ids),
                Err(error) => Ok(record_failure(plan, request, &show, error.into())),
            }
        })
    }

    /// Report that retrieving `request` failed. Only a current address's
    /// failure is recorded, and nothing else changes.
    pub fn fail_refresh(
        &self,
        request: &RefreshRequest,
        reason: FailureReason,
    ) -> Result<RefreshOutcome, LibraryError> {
        self.change(|store, plan| {
            Ok(match still_applies(store, request)? {
                Some(show) => record_failure(plan, request, &show, reason),
                None => RefreshOutcome::Discarded,
            })
        })
    }
}

/// The show, if the request still applies: it exists and, for `Current`, still
/// has that address, or, for `Announced`, hasn't moved there and no other show
/// uses it.
fn still_applies(
    store: &impl LibraryStore,
    request: &RefreshRequest,
) -> Result<Option<Show>, LibraryError> {
    let Some(show) = store.show(request.show)? else {
        return Ok(None);
    };
    let applies = match request.kind {
        RequestKind::Current => show.address.equivalent(&request.url),
        RequestKind::Announced => {
            !show.address.equivalent(&request.url) && unused_by_others(store, &show, &request.url)?
        }
    };
    Ok(applies.then_some(show))
}

fn unused_by_others(
    store: &impl LibraryStore,
    show: &Show,
    address: &FeedAddress,
) -> Result<bool, LibraryError> {
    Ok(store
        .show_by_address(address)?
        .is_none_or(|owner| owner.id == show.id))
}

fn record_failure(
    plan: &mut Plan,
    request: &RefreshRequest,
    show: &Show,
    reason: FailureReason,
) -> RefreshOutcome {
    let failed = LastRefresh::Failed(reason);
    if request.kind == RequestKind::Current && show.last_refresh != failed {
        plan.batch.write_shows.push(Show {
            last_refresh: failed,
            ..show.clone()
        });
    }
    RefreshOutcome::Failed(reason)
}

fn update(
    store: &impl LibraryStore,
    plan: &mut Plan,
    request: &RefreshRequest,
    show: Show,
    (feed, entries): (ParsedFeed, Vec<ParsedEpisode>),
    ids: &mut dyn IdSource,
) -> Result<RefreshOutcome, LibraryError> {
    let stored = store.episodes(show.id)?;
    let known: Vec<KnownEpisode> = stored
        .iter()
        .map(|record| KnownEpisode {
            id: record.episode.id,
            keys: record.episode.keys.clone(),
        })
        .collect();

    let mut updated = Show {
        title: show_title(&feed.title),
        description: feed.description.clone(),
        podcast_guid: feed.podcast_guid.clone().or(show.podcast_guid.clone()),
        last_refresh: LastRefresh::Succeeded,
        ..show.clone()
    };
    match request.kind {
        // An `http` address is replaced by its `https` form once that was read.
        RequestKind::Current => updated.address = show.address.secured(),
        RequestKind::Announced => {
            updated
                .previous_addresses
                .retain(|previous| !previous.equivalent(&request.url));
            updated.previous_addresses.push(show.address.clone());
            updated.address = request.url.clone();
        }
    }

    let mut ids = Ids::new(ids);
    let mut failure = None;
    let mut allocate = || match ids.episode(store) {
        Ok(id) => id,
        Err(error) => {
            failure.get_or_insert(error);
            EpisodeId::from_bytes([0; 16])
        }
    };
    let reconciliation = reconcile(&known, (feed, entries.clone()), &mut allocate);
    if let Some(error) = failure {
        return Err(error);
    }

    // `matched` and `new` are each in feed order; walk the feed to recover
    // each entry's position.
    let by_id: HashMap<EpisodeId, &Episode> = stored
        .iter()
        .map(|record| (record.episode.id, &record.episode))
        .collect();
    let new_episodes = reconciliation.new.len();
    let mut matched = reconciliation.matched.into_iter().peekable();
    let mut new = reconciliation.new.into_iter();
    for (order, entry) in entries.iter().enumerate() {
        let next = if matched.peek().is_some_and(|m| m.episode == *entry) {
            matched.next().map(|m| (m.id, m.episode))
        } else {
            new.next().map(|n| (n.id, n.episode))
        };
        let Some((id, parsed)) = next else { break };
        let episode = new_episode(id, show.id, parsed, order);
        if by_id.get(&id) != Some(&&episode) {
            plan.batch.write_episodes.push(episode);
        }
    }
    for id in reconciliation.missing {
        if let Some(stored) = by_id.get(&id).filter(|episode| episode.in_feed) {
            plan.batch.write_episodes.push(Episode {
                in_feed: false,
                ..(*stored).clone()
            });
        }
    }
    if updated != show {
        plan.batch.write_shows.push(updated.clone());
    }

    let follow_up = match (request.kind, reconciliation.announced_address) {
        (RequestKind::Current, Some(announced))
            if !updated.address.equivalent(&announced)
                && unused_by_others(store, &updated, &announced)? =>
        {
            Some(RefreshRequest {
                show: show.id,
                url: announced.secured(),
                kind: RequestKind::Announced,
            })
        }
        _ => None,
    };
    Ok(RefreshOutcome::Updated {
        new_episodes,
        follow_up,
    })
}
