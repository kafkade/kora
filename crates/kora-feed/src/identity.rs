//! Show and episode identity, and reconciliation of a refreshed feed with
//! stored episodes (ADR-009).
//!
//! IDs are opaque and allocated by the caller (the library), never derived
//! from source data. Matching runs in tiers over what is still unmatched:
//! publisher ID, then enclosure address, then normalized title plus UTC
//! publication date. A tier matches only one-to-one candidates, so ambiguous
//! episodes become new rather than being merged silently. Nothing is deleted:
//! stored episodes absent from the snapshot are reported as missing.

use std::collections::HashMap;
use std::hash::Hash;

use crate::address::FeedAddress;
use crate::feed::{ParsedEpisode, ParsedFeed};

const SECONDS_PER_DAY: i64 = 86_400;

/// An opaque show identifier allocated by the library. This crate doesn't
/// match shows: the caller identifies the show being refreshed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShowId([u8; 16]);

/// An opaque episode identifier allocated by the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EpisodeId([u8; 16]);

impl ShowId {
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        ShowId(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

impl EpisodeId {
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        EpisodeId(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

/// The source keys recorded for an episode at its last refresh. The library
/// stores them with the episode's ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeKeys {
    /// Tier 1: the publisher's `<guid>` or Atom `<id>`.
    pub publisher_id: Option<String>,
    /// Tier 2: compared by address equivalence.
    pub enclosure: FeedAddress,
    /// Tier 3, with `published_day`: trimmed, whitespace collapsed, lowercase.
    pub normalized_title: String,
    /// Tier 3: days since the Unix epoch, in UTC.
    pub published_day: Option<i64>,
}

impl EpisodeKeys {
    pub fn from_episode(episode: &ParsedEpisode) -> Self {
        EpisodeKeys {
            publisher_id: episode.publisher_id.clone(),
            enclosure: episode.enclosure.clone(),
            normalized_title: normalize_title(&episode.title),
            published_day: episode
                .published
                .map(|seconds| seconds.div_euclid(SECONDS_PER_DAY)),
        }
    }
}

/// A stored episode as input to reconciliation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownEpisode {
    pub id: EpisodeId,
    pub keys: EpisodeKeys,
}

/// Which tier matched an entry to a stored episode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchTier {
    PublisherId,
    Enclosure,
    TitleAndDate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedEpisode {
    pub id: EpisodeId,
    /// The refreshed metadata; record its keys with `EpisodeKeys::from_episode`.
    pub episode: ParsedEpisode,
    pub tier: MatchTier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEpisode {
    pub id: EpisodeId,
    pub episode: ParsedEpisode,
}

/// The outcome of one refresh. Every stored episode and every snapshot entry
/// appears in exactly one bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    /// In snapshot order.
    pub matched: Vec<MatchedEpisode>,
    /// In snapshot order, with IDs from the caller's allocator.
    pub new: Vec<NewEpisode>,
    /// Stored episodes absent from the snapshot, in input order. Not deleted.
    pub missing: Vec<EpisodeId>,
    /// From `itunes:new-feed-url`, for the library to record.
    pub announced_address: Option<FeedAddress>,
}

/// Match a refreshed snapshot of one show against its stored episodes.
pub fn reconcile(
    known: &[KnownEpisode],
    snapshot: (ParsedFeed, Vec<ParsedEpisode>),
    allocate: &mut dyn FnMut() -> EpisodeId,
) -> Reconciliation {
    let (feed, entries) = snapshot;
    let entry_keys: Vec<EpisodeKeys> = entries.iter().map(EpisodeKeys::from_episode).collect();
    let known_keys: Vec<&EpisodeKeys> = known.iter().map(|episode| &episode.keys).collect();
    let (entry_match, known_matched) =
        match_tiers(&entry_keys.iter().collect::<Vec<_>>(), &known_keys);

    let mut result = Reconciliation {
        matched: Vec::new(),
        new: Vec::new(),
        missing: Vec::new(),
        announced_address: feed.announced_address,
    };
    for (episode, matched) in entries.into_iter().zip(entry_match) {
        match matched {
            Some((index, tier)) => result.matched.push(MatchedEpisode {
                id: known[index].id,
                episode,
                tier,
            }),
            None => result.new.push(NewEpisode {
                id: allocate(),
                episode,
            }),
        }
    }
    result.missing = known
        .iter()
        .zip(known_matched)
        .filter(|(_, matched)| !matched)
        .map(|(episode, _)| episode.id)
        .collect();
    result
}

/// Match two lists of episodes' keys by ADR-009's tiers in order: publisher
/// ID, then enclosure address, then normalized title plus UTC publication day.
/// For each `left` entry, the `right` index and tier it matched; and which
/// `right` entries matched. Shared by `reconcile` and `match_known`.
fn match_tiers(
    left: &[&EpisodeKeys],
    right: &[&EpisodeKeys],
) -> (Vec<Option<(usize, MatchTier)>>, Vec<bool>) {
    let mut left_match = vec![None; left.len()];
    let mut right_matched = vec![false; right.len()];
    match_tier(
        MatchTier::PublisherId,
        left,
        right,
        &mut left_match,
        &mut right_matched,
        |keys| keys.publisher_id.clone(),
    );
    match_tier(
        MatchTier::Enclosure,
        left,
        right,
        &mut left_match,
        &mut right_matched,
        |keys| Some(keys.enclosure.equivalence_key().to_string()),
    );
    match_tier(
        MatchTier::TitleAndDate,
        left,
        right,
        &mut left_match,
        &mut right_matched,
        |keys| {
            keys.published_day
                .map(|day| (keys.normalized_title.clone(), day))
        },
    );
    (left_match, right_matched)
}

/// Match still-unmatched entries on both sides that share a key, but only
/// where exactly one entry on each side has that key.
fn match_tier<K: Hash + Eq>(
    tier: MatchTier,
    left: &[&EpisodeKeys],
    right: &[&EpisodeKeys],
    left_match: &mut [Option<(usize, MatchTier)>],
    right_matched: &mut [bool],
    key: impl Fn(&EpisodeKeys) -> Option<K>,
) {
    let mut left_by_key: HashMap<K, Vec<usize>> = HashMap::new();
    for (index, keys) in left.iter().enumerate() {
        if left_match[index].is_none()
            && let Some(key) = key(keys)
        {
            left_by_key.entry(key).or_default().push(index);
        }
    }
    let mut right_by_key: HashMap<K, Vec<usize>> = HashMap::new();
    for (index, keys) in right.iter().enumerate() {
        if !right_matched[index]
            && let Some(key) = key(keys)
        {
            right_by_key.entry(key).or_default().push(index);
        }
    }
    for (key, entries) in left_by_key {
        if let ([entry], Some([stored])) = (
            entries.as_slice(),
            right_by_key.get(&key).map(Vec::as_slice),
        ) {
            left_match[*entry] = Some((*stored, tier));
            right_matched[*stored] = true;
        }
    }
}

/// Match one device's stored episodes of a show against another device's
/// (spec 007, ADR-019), by the same tiers `reconcile` uses: each identity is
/// paired at most once, and a key shared by more than one candidate on either
/// side matches nothing at that tier. Pairs `(left, right)`, in `left`'s order.
pub fn match_known(left: &[KnownEpisode], right: &[KnownEpisode]) -> Vec<(EpisodeId, EpisodeId)> {
    let left_keys: Vec<&EpisodeKeys> = left.iter().map(|episode| &episode.keys).collect();
    let right_keys: Vec<&EpisodeKeys> = right.iter().map(|episode| &episode.keys).collect();
    let (left_match, _) = match_tiers(&left_keys, &right_keys);
    left.iter()
        .zip(left_match)
        .filter_map(|(episode, matched)| matched.map(|(index, _)| (episode.id, right[index].id)))
        .collect()
}

/// Trim, collapse internal whitespace and lowercase (Unicode-aware).
fn normalize_title(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_normalized() {
        for (title, expected) in [
            ("  Moved   FILE  ", "moved file"),
            ("Épisode\tUn\nDeux", "épisode un deux"),
            ("", ""),
        ] {
            assert_eq!(normalize_title(title), expected, "{title:?}");
        }
    }
}
