//! Parse supplied RSS/Atom bytes without HTTP, files, or listening state.

use anyhow::{Context, Result};

use crate::chapters::{Chapter, parse_psc_chapters};

/// Source metadata, not a persisted subscription.
#[derive(Debug, Clone)]
pub struct ParsedFeed {
    pub url: String,
    pub title: String,
    pub description: String,
}

/// Source metadata, not an episode identity or persisted listening state.
#[derive(Debug, Clone)]
pub struct ParsedEpisode {
    pub title: String,
    pub audio_url: String,
    pub duration_secs: Option<u64>,
    pub published: Option<String>,
    pub chapters: Vec<Chapter>,
}

/// Parse RSS/Atom metadata and audio enclosures from caller-supplied bytes.
pub fn parse_feed_bytes(url: &str, bytes: &[u8]) -> Result<(ParsedFeed, Vec<ParsedEpisode>)> {
    let feed = feed_rs::parser::parse(bytes).context("Failed to parse RSS/Atom feed")?;
    let podcast_feed = ParsedFeed {
        url: url.to_string(),
        title: feed
            .title
            .map(|t| t.content)
            .unwrap_or_else(|| "Untitled Podcast".to_string()),
        description: feed.description.map(|d| d.content).unwrap_or_default(),
    };
    let raw_xml = String::from_utf8_lossy(bytes);
    let item_chapters = extract_all_item_chapters(&raw_xml);
    let episodes = feed
        .entries
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let enclosure = entry.media.iter().find_map(|media| {
                media.content.iter().find_map(|content| {
                    let mime = content.content_type.as_ref()?.essence().to_string();
                    if mime.starts_with("audio/") {
                        content.url.as_ref().map(|u| u.to_string())
                    } else {
                        None
                    }
                })
            });
            let audio_url = enclosure.or_else(|| {
                entry.links.iter().find_map(|link| {
                    let mt = link.media_type.as_deref().unwrap_or("");
                    if mt.starts_with("audio/") {
                        Some(link.href.clone())
                    } else {
                        None
                    }
                })
            })?;
            Some(ParsedEpisode {
                title: entry
                    .title
                    .as_ref()
                    .map(|t| t.content.clone())
                    .unwrap_or_else(|| "Untitled Episode".to_string()),
                audio_url,
                duration_secs: entry.media.iter().find_map(|media| {
                    media
                        .content
                        .iter()
                        .find_map(|c| c.duration.map(|d| d.as_secs()))
                }),
                published: entry
                    .published
                    .as_ref()
                    .map(|dt| dt.timestamp().strftime("%a, %-d %b %Y %T %z").to_string()),
                chapters: item_chapters.get(idx).cloned().unwrap_or_default(),
            })
        })
        .collect();
    Ok((podcast_feed, episodes))
}

fn extract_all_item_chapters(xml: &str) -> Vec<Vec<Chapter>> {
    let mut result = Vec::new();
    let mut search_from = 0;
    while let Some(start) = xml[search_from..].find("<item") {
        let abs_start = search_from + start;
        let item_rest = &xml[abs_start..];
        let end = match item_rest.find("</item>") {
            Some(pos) => pos + "</item>".len(),
            None => break,
        };
        result.push(parse_psc_chapters(&item_rest[..end]));
        search_from = abs_start + end;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_metadata_and_filters_non_audio_without_losing_chapters() {
        let rss = r#"<rss version="2.0" xmlns:psc="http://podlove.org/simple-chapters">
<channel><title>Test Podcast</title><description>Source description</description>
<item><title>Video</title>
<enclosure url="https://example.com/video.mp4" type="video/mp4" length="1"/>
</item>
<item><title>Audio</title>
<pubDate>Tue, 2 Jan 2024 01:30:00 +0200</pubDate>
<enclosure url="https://example.com/audio.mp3" type="audio/mpeg" length="2"/>
<psc:chapters>
<psc:chapter start="00:00:00" title="Intro"/>
<psc:chapter start="00:05:30" title="Main" href="https://example.com/topic"/>
</psc:chapters>
</item>
<item><title>Second</title>
<enclosure url="https://example.com/second.mp3" type="audio/mpeg" length="3"/>
</item></channel></rss>"#;
        let (feed, episodes) =
            parse_feed_bytes("https://example.com/feed.rss", rss.as_bytes()).unwrap();
        assert_eq!(feed.title, "Test Podcast");
        assert_eq!(feed.description, "Source description");
        assert_eq!(feed.url, "https://example.com/feed.rss");
        assert_eq!(episodes.len(), 2);
        assert_eq!(episodes[0].title, "Audio");
        assert_eq!(episodes[0].audio_url, "https://example.com/audio.mp3");
        assert_eq!(
            episodes[0].published.as_deref(),
            Some("Mon, 1 Jan 2024 23:30:00 +0000")
        );
        assert_eq!(episodes[0].chapters.len(), 2);
        assert_eq!(episodes[0].chapters[1].start_ms, 330_000);
        assert_eq!(
            episodes[0].chapters[1].url.as_deref(),
            Some("https://example.com/topic")
        );
        assert!(episodes[1].chapters.is_empty());
    }

    #[test]
    fn malformed_feed_is_an_error() {
        assert!(parse_feed_bytes("https://example.com/feed", b"not a feed").is_err());
    }
}
