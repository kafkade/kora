//! The share payload (D6 A, research R9, contracts/share-contract.md).
//!
//! A pure function of one item's source metadata and the listener's choice
//! for this share. Its output has only the fields of data-model.md `Share`;
//! nothing about other shows, the queue, history, the device or kora can get
//! in, because none of it is an input.

use kora_feed::address::FeedAddress;

use crate::LabError;

/// One item's source metadata and this share's choice.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ShareInput {
    pub show_title: String,
    /// Present when sharing an episode.
    pub episode_title: Option<String>,
    /// The publisher's item `<link>`.
    pub item_link: Option<String>,
    /// The publisher's channel `<link>`.
    pub channel_link: Option<String>,
    /// The feed's address, used only to decide what must never be shared.
    pub feed_address: String,
    /// The listener's choice for this share; off by default.
    pub include_position: bool,
    pub position_ms: Option<u64>,
}

/// data-model.md `Share.show_title`, `Share.episode_title`,
/// `Share.public_link`, `Share.position_text`. `no_public_link` tells the app
/// to say that no public link exists.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Share {
    pub show_title: String,
    pub episode_title: Option<String>,
    pub public_link: Option<String>,
    pub position_text: Option<String>,
    pub no_public_link: bool,
}

impl Share {
    /// The plain-text item for the share sheet. The link, if any, is a
    /// separate URL item, so it reaches the recipient exactly as published.
    pub fn text(&self) -> String {
        let mut text = match &self.episode_title {
            Some(episode) => format!("{episode} — {}", self.show_title),
            None => self.show_title.clone(),
        };
        if let Some(position) = &self.position_text {
            text.push_str(", ");
            text.push_str(position);
        }
        text
    }
}

pub fn build_share(input: &ShareInput) -> Result<Share, LabError> {
    let show_title = input.show_title.trim();
    if show_title.is_empty() {
        return Err(LabError::ShareInvalid);
    }
    let episode_title = input
        .episode_title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    // A feed address that doesn't parse is treated as private: fail closed.
    let feed = FeedAddress::parse(&input.feed_address).ok();
    let candidate = match episode_title {
        Some(_) => input.item_link.as_deref().or(input.channel_link.as_deref()),
        None => input.channel_link.as_deref(),
    };
    let public_link = candidate
        .filter(|link| shareable(link, feed.as_ref()))
        .map(str::to_owned);
    let position_text = input
        .position_ms
        .filter(|_| input.include_position)
        .map(position_text);
    Ok(Share {
        show_title: show_title.to_owned(),
        episode_title: episode_title.map(str::to_owned),
        no_public_link: public_link.is_none(),
        public_link,
        position_text,
    })
}

/// A link is shared only if it is a plain web address that `kora-feed`'s
/// privacy rules don't flag, and isn't the address of a private feed.
fn shareable(link: &str, feed: Option<&FeedAddress>) -> bool {
    let lower = link.trim_start().to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) || link != link.trim() {
        return false;
    }
    let Ok(address) = FeedAddress::parse(link) else {
        return false;
    };
    if address.is_private() {
        return false;
    }
    match feed {
        Some(feed) => !(feed.is_private() && feed.equivalent(&address)),
        None => true,
    }
}

/// "at 12:34", or "at 1:02:03" past an hour.
fn position_text(position_ms: u64) -> String {
    let seconds = position_ms / 1_000;
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("at {hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("at {minutes}:{seconds:02}")
    }
}
