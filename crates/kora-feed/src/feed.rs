//! Read supplied RSS 2.0 or Atom bytes without HTTP, files, or listening state.
//!
//! `feed-rs` reads metadata and enclosures. A second, namespace-aware pass
//! reads what `feed-rs` doesn't expose: Podlove Simple Chapters and
//! `itunes:duration` for each entry (`feed-rs` drops an item's iTunes data when
//! it has no iTunes title, description or content), and the channel's
//! `itunes:new-feed-url` and `podcast:guid`.

use std::fmt;

use feed_rs::model::{Entry, FeedType};
use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

use crate::address::FeedAddress;
use crate::chapters::{Chapter, RawChapter, build_chapters, parse_timestamp};
use crate::xml::{self, XmlFailure};

const PSC: &str = "http://podlove.org/simple-chapters";
const ITUNES: &str = "http://www.itunes.com/dtds/podcast-1.0.dtd";
const PODCAST: &str = "https://podcastindex.org/namespace/1.0";
const ATOM: &str = "http://www.w3.org/2005/Atom";

/// Show-level source metadata, not a persisted subscription.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFeed {
    pub title: String,
    pub description: String,
    /// The channel's `podcast:guid`, if present.
    pub podcast_guid: Option<String>,
    /// The address announced by `itunes:new-feed-url`, if present and valid.
    pub announced_address: Option<FeedAddress>,
}

/// Episode source metadata, not an episode identity or listening state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedEpisode {
    pub title: String,
    /// The audio enclosure.
    pub enclosure: FeedAddress,
    pub duration_secs: Option<u64>,
    /// Publication time in UTC seconds; Atom entries without `published`
    /// use `updated`.
    pub published: Option<i64>,
    /// The RSS `<guid>` or Atom `<id>`, trimmed; `None` when absent or empty.
    pub publisher_id: Option<String>,
    pub chapters: Vec<Chapter>,
}

/// Why a feed could not be read. Never contains source text or addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedError {
    Malformed,
    /// A readable feed that is not RSS 2.0 or Atom (for example RSS 1.0,
    /// RSS 0.9x or JSON Feed).
    Unsupported,
    Encoding,
}

/// Parse RSS 2.0 or Atom bytes into show metadata and audio episodes.
pub fn parse_feed_bytes(bytes: &[u8]) -> Result<(ParsedFeed, Vec<ParsedEpisode>), FeedError> {
    let parser = feed_rs::parser::Builder::new()
        .id_generator(|_, _, _| String::new())
        .build();
    let feed = parser
        .parse(bytes)
        .map_err(|_| match xml::decode_document(bytes) {
            Err(XmlFailure::Encoding) => FeedError::Encoding,
            _ => FeedError::Malformed,
        })?;
    if !matches!(feed.feed_type, FeedType::RSS2 | FeedType::Atom) {
        return Err(FeedError::Unsupported);
    }

    let extras = xml::decode_document(bytes)
        .ok()
        .and_then(|text| side_pass(&text))
        .unwrap_or_default();
    let entry_extras = pair_entry_extras(feed.entries.len(), extras.entries);

    let parsed_feed = ParsedFeed {
        title: feed
            .title
            .map(|t| t.content)
            .unwrap_or_else(|| "Untitled Podcast".to_string()),
        description: feed.description.map(|d| d.content).unwrap_or_default(),
        podcast_guid: extras.podcast_guid,
        announced_address: extras
            .new_feed_url
            .and_then(|address| FeedAddress::parse(&address).ok()),
    };
    let episodes = feed
        .entries
        .iter()
        .zip(entry_extras)
        .filter_map(|(entry, extras)| episode(entry, extras))
        .collect();
    Ok((parsed_feed, episodes))
}

fn episode(entry: &Entry, extras: EntryExtras) -> Option<ParsedEpisode> {
    let enclosure = audio_enclosure(entry)?;
    let duration_secs = entry
        .media
        .iter()
        .find_map(|media| {
            media
                .duration
                .or_else(|| media.content.iter().find_map(|c| c.duration))
        })
        .map(|duration| duration.as_secs())
        .or(extras.duration_secs);
    let duration_ms = duration_secs.and_then(|secs| secs.checked_mul(1000));
    Some(ParsedEpisode {
        title: entry
            .title
            .as_ref()
            .map(|t| t.content.clone())
            .unwrap_or_else(|| "Untitled Episode".to_string()),
        enclosure,
        duration_secs,
        published: entry
            .published
            .as_ref()
            .or(entry.updated.as_ref())
            .map(|time| time.timestamp().as_second()),
        publisher_id: Some(entry.id.trim().to_string()).filter(|id| !id.is_empty()),
        chapters: build_chapters(extras.chapters, duration_ms),
    })
}

fn audio_enclosure(entry: &Entry) -> Option<FeedAddress> {
    let media = entry
        .media
        .iter()
        .flat_map(|media| &media.content)
        .find_map(|content| {
            let mime = content.content_type.as_ref()?.essence().to_string();
            if mime.starts_with("audio/") {
                content.url.as_ref().map(|url| url.to_string())
            } else {
                None
            }
        });
    let address = media.or_else(|| {
        entry.links.iter().find_map(|link| {
            let media_type = link.media_type.as_deref().unwrap_or("");
            media_type.starts_with("audio/").then(|| link.href.clone())
        })
    })?;
    FeedAddress::parse(&address).ok()
}

/// What the namespace-aware pass found for one entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EntryExtras {
    chapters: Vec<RawChapter>,
    duration_secs: Option<u64>,
}

/// What the namespace-aware pass found.
#[derive(Debug, Default)]
struct Extras {
    entries: Vec<EntryExtras>,
    new_feed_url: Option<String>,
    podcast_guid: Option<String>,
}

/// Pair side-pass data with entries by document order. If the counts differ
/// the pairing can't be trusted, so no entry gets chapters or a side-pass
/// duration.
pub(crate) fn pair_entry_extras(entry_count: usize, found: Vec<EntryExtras>) -> Vec<EntryExtras> {
    if found.len() == entry_count {
        found
    } else {
        vec![EntryExtras::default(); entry_count]
    }
}

/// `itunes:duration` as plain seconds, `MM:SS` or `HH:MM:SS`.
fn parse_itunes_duration(text: &str) -> Option<u64> {
    let text = text.trim();
    if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
        return text.parse().ok();
    }
    parse_timestamp(text).map(|millis| millis / 1000)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Capture {
    NewFeedUrl,
    PodcastGuid,
    EntryDuration,
}

/// Read per-entry chapters and durations and the channel extras. Returns
/// `None` if the document can't be read, so the caller drops this data rather
/// than guessing.
fn side_pass(text: &str) -> Option<Extras> {
    let mut reader = NsReader::from_str(text);
    let mut extras = Extras::default();
    let mut depth = 0usize;
    // Depth of the element whose children are entries, and of the open entry.
    let mut container_depth: Option<usize> = None;
    let mut entry_depth: Option<usize> = None;
    let mut capture: Option<(Capture, usize, String)> = None;

    loop {
        let (namespace, event) = reader.read_resolved_event().ok()?;
        let namespace = match namespace {
            ResolveResult::Bound(namespace) => Some(namespace.0.to_string()),
            _ => None,
        };
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                let is_start = matches!(event, Event::Start(_));
                let local_name = element.local_name();
                let name = local_name.as_ref();
                let ns = namespace.as_deref();
                let in_container = container_depth.is_some_and(|d| d + 1 == depth);
                let in_entry = entry_depth.is_some_and(|d| d + 1 == depth);
                if depth == 0 {
                    if name == "feed" && ns == Some(ATOM) {
                        container_depth = Some(0);
                    }
                } else if depth == 1 && name == "channel" && ns.is_none() {
                    container_depth = Some(1);
                } else if in_container && is_entry(name, ns) {
                    extras.entries.push(EntryExtras::default());
                    if is_start {
                        entry_depth = Some(depth);
                    }
                } else if entry_depth.is_some() && name == "chapter" && ns == Some(PSC) {
                    if let Some(entry) = extras.entries.last_mut() {
                        entry.chapters.push(raw_chapter(element)?);
                    }
                } else if is_start {
                    capture = match (ns, name) {
                        (Some(ITUNES), "duration") if in_entry => {
                            Some((Capture::EntryDuration, depth, String::new()))
                        }
                        (Some(ITUNES), "new-feed-url") if in_container => {
                            Some((Capture::NewFeedUrl, depth, String::new()))
                        }
                        (Some(PODCAST), "guid") if in_container => {
                            Some((Capture::PodcastGuid, depth, String::new()))
                        }
                        _ => capture,
                    };
                }
                if is_start {
                    depth += 1;
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if let Some((field, _, value)) = capture.take_if(|(_, at, _)| *at == depth) {
                    let value = Some(value.trim().to_string()).filter(|v| !v.is_empty());
                    match field {
                        Capture::NewFeedUrl => {
                            extras.new_feed_url = extras.new_feed_url.take().or(value);
                        }
                        Capture::PodcastGuid => {
                            extras.podcast_guid = extras.podcast_guid.take().or(value);
                        }
                        Capture::EntryDuration => {
                            if let Some(entry) = extras.entries.last_mut() {
                                entry.duration_secs =
                                    value.as_deref().and_then(parse_itunes_duration);
                            }
                        }
                    }
                }
                if entry_depth == Some(depth) {
                    entry_depth = None;
                }
            }
            Event::Text(ref text) => {
                if let Some((_, _, value)) = capture.as_mut() {
                    value.push_str(&text.xml_content(XmlVersion::Implicit1_0));
                }
            }
            Event::CData(ref data) => {
                if let Some((_, _, value)) = capture.as_mut() {
                    value.push_str(&data.xml_content(XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(ref reference) => {
                if let Some((_, _, value)) = capture.as_mut() {
                    if let Ok(Some(character)) = reference.resolve_char_ref() {
                        value.push(character);
                    } else {
                        value.push_str(resolve_predefined_entity(reference.as_ref())?);
                    }
                }
            }
            Event::Eof => return Some(extras),
            _ => {}
        }
    }
}

fn is_entry(name: &str, namespace: Option<&str>) -> bool {
    (name == "item" && namespace.is_none()) || (name == "entry" && namespace == Some(ATOM))
}

fn raw_chapter(element: &BytesStart<'_>) -> Option<RawChapter> {
    Some(RawChapter {
        start: xml::attribute(element, "start").ok()?,
        title: xml::attribute(element, "title").ok()?,
        href: xml::attribute(element, "href").ok()?,
    })
}

impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            FeedError::Malformed => "the feed could not be read",
            FeedError::Unsupported => "only RSS 2.0 and Atom feeds are supported",
            FeedError::Encoding => "the feed's text encoding could not be read",
        })
    }
}

impl std::error::Error for FeedError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_chapter() -> EntryExtras {
        EntryExtras {
            chapters: vec![RawChapter {
                start: Some("00:00:00".into()),
                title: Some("Intro".into()),
                href: None,
            }],
            duration_secs: Some(60),
        }
    }

    #[test]
    fn mismatched_entry_counts_drop_all_side_pass_data() {
        let empty = EntryExtras::default();
        assert_eq!(
            pair_entry_extras(2, vec![with_chapter(), empty.clone()]),
            vec![with_chapter(), empty.clone()]
        );
        assert_eq!(
            pair_entry_extras(2, vec![with_chapter()]),
            vec![empty.clone(), empty.clone()]
        );
        assert_eq!(
            pair_entry_extras(1, vec![with_chapter(), with_chapter()]),
            vec![empty]
        );
    }

    #[test]
    fn itunes_durations() {
        for (text, expected) in [
            ("600", Some(600)),
            (" 1800 ", Some(1800)),
            ("10:00", Some(600)),
            ("01:02:03", Some(3723)),
            ("", None),
            ("ten minutes", None),
        ] {
            assert_eq!(parse_itunes_duration(text), expected, "{text:?}");
        }
    }
}
