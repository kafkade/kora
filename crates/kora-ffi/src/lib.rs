//! The boundary between kora's shared Rust core and the Apple apps.
//!
//! Every export returns `Result`, so the generated Swift can throw: UniFFI only
//! turns a Rust panic into a Swift error for throwing calls (ADR-010). Exports
//! hold no state between calls, and a silent panic hook keeps panic text, which
//! may quote input, out of standard error.

use std::sync::Once;

use kora_feed::address::{AddressError, FeedAddress};
use kora_feed::feed::{FeedError, parse_feed_bytes};

uniffi::setup_scaffolding!();

/// Called first by every export.
fn enter() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| std::panic::set_hook(Box::new(|_| {})));
}

/// Why an operation failed. Variants carry no text, so no address or feed
/// content can reach Swift through an error (data-model.md `KoraError`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Error)]
pub enum KoraError {
    AddressEmpty,
    AddressMalformed,
    AddressUnsupportedScheme,
    AddressMissingHost,
    /// The preview accepts only `https` addresses.
    AddressNotHttps,
    FeedMalformed,
    FeedEncoding,
    FeedUnsupported,
}

impl std::fmt::Display for KoraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            KoraError::AddressEmpty => "no address was entered",
            KoraError::AddressMalformed => "the address is not a valid web address",
            KoraError::AddressUnsupportedScheme => "the address does not use a web scheme",
            KoraError::AddressMissingHost => "the address has no host",
            KoraError::AddressNotHttps => "the address does not use https",
            KoraError::FeedMalformed => "the document is damaged or incomplete",
            KoraError::FeedEncoding => "the document's text encoding cannot be read",
            KoraError::FeedUnsupported => "the document is not an RSS 2.0 or Atom feed",
        })
    }
}

impl std::error::Error for KoraError {}

impl From<AddressError> for KoraError {
    fn from(error: AddressError) -> Self {
        match error {
            AddressError::Empty => KoraError::AddressEmpty,
            AddressError::Malformed => KoraError::AddressMalformed,
            AddressError::UnsupportedScheme => KoraError::AddressUnsupportedScheme,
            AddressError::MissingHost => KoraError::AddressMissingHost,
        }
    }
}

impl From<FeedError> for KoraError {
    fn from(error: FeedError) -> Self {
        match error {
            FeedError::Malformed => KoraError::FeedMalformed,
            FeedError::Encoding => KoraError::FeedEncoding,
            FeedError::Unsupported => KoraError::FeedUnsupported,
        }
    }
}

/// A checked address to retrieve for a preview. `url` may carry a credential:
/// Swift wraps it at once in a redacting type (data-model.md `PreviewRequest`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PreviewRequest {
    pub url: String,
    pub is_private: bool,
}

/// Show-level preview fields (data-model.md `FeedPreview`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FeedPreview {
    pub title: String,
    pub episodes: Vec<EpisodePreview>,
}

/// Episode preview fields (data-model.md `EpisodePreview`). No enclosure
/// address, which may carry a credential, and no kora identity (ADR-009).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EpisodePreview {
    pub title: String,
    pub published_utc_secs: Option<i64>,
    pub duration_secs: Option<u64>,
}

/// Check an entered address for a preview: `kora-feed`'s rules, plus `https`
/// only (contracts/kora-ffi.md).
#[uniffi::export]
pub fn prepare_preview(address: String) -> Result<PreviewRequest, KoraError> {
    enter();
    let address = FeedAddress::parse(&address)?;
    let url = address.expose_canonical();
    if !url.starts_with("https://") {
        return Err(KoraError::AddressNotHttps);
    }
    Ok(PreviewRequest {
        url: url.to_string(),
        is_private: address.is_private(),
    })
}

/// Read RSS 2.0 or Atom bytes into preview fields.
#[uniffi::export]
pub fn read_feed_preview(bytes: Vec<u8>) -> Result<FeedPreview, KoraError> {
    enter();
    #[cfg(feature = "fault-injection")]
    if bytes == b"kora:fault-injection:panic" {
        panic!("fault injection");
    }
    let (feed, episodes) = parse_feed_bytes(&bytes)?;
    Ok(FeedPreview {
        title: feed.title,
        episodes: episodes
            .into_iter()
            .map(|episode| EpisodePreview {
                title: episode.title,
                published_utc_secs: episode.published,
                duration_secs: episode.duration_secs,
            })
            .collect(),
    })
}
