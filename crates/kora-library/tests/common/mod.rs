//! Helpers shared by integration tests: deterministic IDs, synthetic feeds
//! and kora-feed's fixtures.
#![allow(dead_code)]

pub mod failing_store;
pub mod model;

use std::path::{Path, PathBuf};

use kora_library::IdSource;
use kora_library::model::FeedAddress;

/// A deterministic ID source counting up from `start + 1`, recording what it
/// gave out.
#[derive(Debug, Clone)]
pub struct Counter {
    next: u128,
    pub issued: Vec<[u8; 16]>,
    /// Give no more IDs once this many were given.
    pub limit: Option<usize>,
}

impl Counter {
    pub fn new(start: u128) -> Self {
        Counter {
            next: start,
            issued: Vec::new(),
            limit: None,
        }
    }
}

impl IdSource for Counter {
    fn next_id(&mut self) -> Option<[u8; 16]> {
        if self.limit.is_some_and(|limit| self.issued.len() >= limit) {
            return None;
        }
        self.next += 1;
        let id = self.next.to_be_bytes();
        self.issued.push(id);
        Some(id)
    }
}

pub fn address(input: &str) -> FeedAddress {
    FeedAddress::parse(input).unwrap_or_else(|error| panic!("{input:?}: {error}"))
}

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kora-feed/tests/fixtures")
}

pub fn fixture(relative: &str) -> Vec<u8> {
    let path = fixtures().join(relative);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// One synthetic episode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub guid: Option<String>,
    pub title: String,
    pub audio: String,
    /// UTC seconds.
    pub published: Option<i64>,
    pub duration_secs: Option<u64>,
}

/// One synthetic RSS 2.0 feed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Feed {
    pub title: String,
    pub description: String,
    pub podcast_guid: Option<String>,
    pub new_feed_url: Option<String>,
    pub items: Vec<Item>,
}

impl Item {
    pub fn new(guid: &str, title: &str, audio: &str, published: Option<i64>) -> Self {
        Item {
            guid: Some(guid.to_string()),
            title: title.to_string(),
            audio: audio.to_string(),
            published,
            duration_secs: None,
        }
    }
}

impl Feed {
    pub fn new(title: &str, items: Vec<Item>) -> Self {
        Feed {
            title: title.to_string(),
            items,
            ..Feed::default()
        }
    }
}

/// The feed as RSS 2.0 bytes.
pub fn rss(feed: &Feed) -> Vec<u8> {
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" ",
        "xmlns:podcast=\"https://podcastindex.org/namespace/1.0\">\n<channel>\n",
    ));
    xml.push_str(&format!("<title>{}</title>\n", escape(&feed.title)));
    xml.push_str(&format!(
        "<description>{}</description>\n",
        escape(&feed.description)
    ));
    if let Some(guid) = &feed.podcast_guid {
        xml.push_str(&format!("<podcast:guid>{}</podcast:guid>\n", escape(guid)));
    }
    if let Some(url) = &feed.new_feed_url {
        xml.push_str(&format!(
            "<itunes:new-feed-url>{}</itunes:new-feed-url>\n",
            escape(url)
        ));
    }
    for item in &feed.items {
        xml.push_str("<item>\n");
        xml.push_str(&format!("<title>{}</title>\n", escape(&item.title)));
        if let Some(guid) = &item.guid {
            xml.push_str(&format!(
                "<guid isPermaLink=\"false\">{}</guid>\n",
                escape(guid)
            ));
        }
        if let Some(published) = item.published {
            xml.push_str(&format!("<pubDate>{}</pubDate>\n", rfc2822(published)));
        }
        if let Some(duration) = item.duration_secs {
            xml.push_str(&format!("<itunes:duration>{duration}</itunes:duration>\n"));
        }
        xml.push_str(&format!(
            "<enclosure url=\"{}\" type=\"audio/mpeg\" length=\"1\"/>\n</item>\n",
            escape(&item.audio)
        ));
    }
    xml.push_str("</channel>\n</rss>\n");
    xml.into_bytes()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// UTC seconds as an RFC 2822 date.
fn rfc2822(seconds: i64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} +0000",
        DAYS[days.rem_euclid(7) as usize],
        day,
        MONTHS[(month - 1) as usize],
        year,
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}
