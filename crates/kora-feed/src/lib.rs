//! Pure podcast parsing for kora: callers supply bytes and get typed values,
//! with no network, filesystem, logging or persistence.
//!
//! Parsed types are source metadata. Stable show and episode IDs are allocated
//! by callers (ADR-009); see the crate README for remaining limitations.

pub mod address;
pub mod chapters;
pub mod feed;
pub mod identity;
pub mod opml;
mod xml;
