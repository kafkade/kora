//! Legacy subscription adapter to the shared OPML parser.

pub use kora_feed::opml::{OpmlEntry, import_opml};

use super::podcast::PodcastFeed;

pub fn export_opml(feeds: &[PodcastFeed]) -> String {
    let entries: Vec<_> = feeds
        .iter()
        .map(|feed| OpmlEntry {
            title: feed.title.clone(),
            url: feed.url.clone(),
        })
        .collect();
    kora_feed::opml::export_opml(&entries)
}
