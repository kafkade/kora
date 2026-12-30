//! The boundary between kora's shared Rust core and the Apple apps.
//!
//! Every export returns `Result`, so the generated Swift can throw: UniFFI only
//! turns a Rust panic into a Swift error for throwing calls (ADR-010). The free
//! functions hold no state between calls; the one stateful export, the
//! [`library::Library`] object, plans each change before committing it, so a
//! fault can't leave half a change behind (ADR-017). [`launch`] decides how the
//! encrypted library is found, made and opened (spec 006, ADR-018). A silent panic hook keeps
//! panic text, which may quote input, out of standard error.

pub mod launch;
pub mod library;

use std::sync::Once;

use kora_feed::address::{AddressError, FeedAddress};
use kora_feed::feed::{FeedError, parse_feed_bytes};
use kora_feed::opml::OpmlError;
use kora_library::LibraryError;

uniffi::setup_scaffolding!();

/// Called first by every export.
pub(crate) fn enter() {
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
    FeedMalformed,
    FeedEncoding,
    FeedUnsupported,
    /// The show or episode isn't in the library.
    NotFound,
    /// The library can't be trusted after a fault; reopen kora.
    LibraryUnavailable,
    /// No new ID could be made; nothing changed.
    RandomnessUnavailable,
    OpmlNotXml,
    OpmlTruncated,
    OpmlNotOpml,
    OpmlEncoding,
    /// The OPML file is over 10 MiB.
    OpmlTooLarge,
}

impl std::fmt::Display for KoraError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            KoraError::AddressEmpty => "no address was entered",
            KoraError::AddressMalformed => "the address is not a valid web address",
            KoraError::AddressUnsupportedScheme => "the address does not use a web scheme",
            KoraError::AddressMissingHost => "the address has no host",
            KoraError::FeedMalformed => "the document is damaged or incomplete",
            KoraError::FeedEncoding => "the document's text encoding cannot be read",
            KoraError::FeedUnsupported => "the document is not an RSS 2.0 or Atom feed",
            KoraError::NotFound => "it is not in the library",
            KoraError::LibraryUnavailable => "the library can't be used after a fault",
            KoraError::RandomnessUnavailable => "no new identity could be made",
            KoraError::OpmlNotXml => "the file is not XML",
            KoraError::OpmlTruncated => "the file is incomplete",
            KoraError::OpmlNotOpml => "the file is not an OPML document",
            KoraError::OpmlEncoding => "the file's text encoding cannot be read",
            KoraError::OpmlTooLarge => "the file is too large",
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

impl From<OpmlError> for KoraError {
    fn from(error: OpmlError) -> Self {
        match error {
            OpmlError::NotXml => KoraError::OpmlNotXml,
            OpmlError::Truncated => KoraError::OpmlTruncated,
            OpmlError::NotOpml => KoraError::OpmlNotOpml,
            OpmlError::Encoding => KoraError::OpmlEncoding,
        }
    }
}

impl From<LibraryError> for KoraError {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::NotFound => KoraError::NotFound,
            // A refused batch is a library bug: nothing was applied, but the
            // rules can't be trusted any more.
            LibraryError::Unavailable | LibraryError::Rejected => KoraError::LibraryUnavailable,
            // A random ID already in use is as good as none.
            LibraryError::IdsUnavailable | LibraryError::IdInUse => {
                KoraError::RandomnessUnavailable
            }
            LibraryError::Feed(error) => error.into(),
            LibraryError::Opml(error) => error.into(),
        }
    }
}

/// A checked address to retrieve for a preview. `url` is always `https` and may
/// carry a credential: Swift wraps it at once in a redacting type (data-model.md
/// `PreviewRequest`). `was_insecure` says the entered address used `http`, so a
/// failure can say the server may not offer a secure connection (spec 004 D7).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PreviewRequest {
    pub url: String,
    pub is_private: bool,
    pub was_insecure: bool,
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

/// Check an entered address for a preview with `kora-feed`'s rules. A plain
/// `http` address, including one from a `feed://` or similar link, is retrieved
/// as its `https` form, never over `http` (spec 004 D7, research R8).
#[uniffi::export]
pub fn prepare_preview(address: String) -> Result<PreviewRequest, KoraError> {
    enter();
    let address = FeedAddress::parse(&address)?;
    let secured = address.secured();
    Ok(PreviewRequest {
        url: secured.expose_canonical().to_string(),
        is_private: secured.is_private(),
        was_insecure: !address.expose_canonical().starts_with("https://"),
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
