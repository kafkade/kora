//! OPML subscription import and export.
//!
//! Import reads any OPML 1.0 or 2.0 layout and reports what was imported,
//! duplicated or skipped. Reports and errors identify entries by position and
//! title, never by address, because feed addresses can carry credentials.

use std::collections::HashSet;
use std::fmt;

use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

use crate::address::{AddressError, FeedAddress};
use crate::xml::{self, XmlFailure};

const UNTITLED: &str = "Untitled show";

/// A show listed in an OPML file. Not a library record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionEntry {
    /// 1-based index among the file's entry outlines.
    pub position: usize,
    pub title: String,
    pub address: FeedAddress,
}

/// An entry identified without its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRef {
    pub position: usize,
    pub title: String,
}

/// An entry that was not imported, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub entry: EntryRef,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    MissingAddress,
    InvalidAddress(AddressError),
}

/// The outcome of one import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// First occurrence of each feed, in file order.
    pub imported: Vec<SubscriptionEntry>,
    /// Entries whose feed already appeared in the file or among existing shows.
    pub duplicates: Vec<EntryRef>,
    pub skipped: Vec<Skipped>,
}

/// Why nothing was imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpmlError {
    NotXml,
    Truncated,
    NotOpml,
    Encoding,
}

/// Import subscriptions from OPML bytes.
///
/// `existing` must contain every current and previous address of the
/// listener's shows, so a show that has moved is still reported as a
/// duplicate. An unreadable, truncated or non-OPML file is an error and
/// imports nothing; a valid file without shows is an empty success.
pub fn import_opml(bytes: &[u8], existing: &[FeedAddress]) -> Result<ImportReport, OpmlError> {
    let text = xml::decode_document(bytes)?;
    let mut reader = Reader::from_str(&text);
    let mut seen: HashSet<String> = existing
        .iter()
        .map(|address| address.equivalence_key().to_string())
        .collect();
    let mut report = ImportReport::default();
    let mut position = 0;
    let mut depth = 0usize;
    let mut root_closed = false;
    let mut body_seen = false;
    let mut body_depth: Option<usize> = None;

    loop {
        let event = reader.read_event().map_err(|error| xml::failure(&error))?;
        match event {
            Event::Start(ref element) | Event::Empty(ref element) => {
                let is_start = matches!(event, Event::Start(_));
                if depth == 0 {
                    if root_closed {
                        return Err(OpmlError::NotXml);
                    }
                    if !xml::is_named(element, "opml") {
                        return Err(OpmlError::NotOpml);
                    }
                } else if depth == 1 && xml::is_named(element, "body") {
                    body_seen = true;
                    if is_start {
                        body_depth = Some(depth);
                    }
                } else if body_depth.is_some() && xml::is_named(element, "outline") {
                    read_outline(element, &mut position, &mut seen, &mut report)?;
                }
                if is_start {
                    depth += 1;
                } else if depth == 0 {
                    root_closed = true;
                }
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if body_depth == Some(depth) {
                    body_depth = None;
                }
                if depth == 0 {
                    root_closed = true;
                }
            }
            Event::Text(ref text) if depth == 0 => {
                if !AsRef::<str>::as_ref(text).trim().is_empty() {
                    return Err(OpmlError::NotXml);
                }
            }
            Event::CData(_) | Event::GeneralRef(_) if depth == 0 => {
                return Err(OpmlError::NotXml);
            }
            Event::Eof => {
                if depth > 0 {
                    return Err(OpmlError::Truncated);
                }
                if !root_closed {
                    return Err(OpmlError::NotXml);
                }
                if !body_seen {
                    return Err(OpmlError::NotOpml);
                }
                return Ok(report);
            }
            _ => {}
        }
    }
}

fn read_outline(
    element: &BytesStart<'_>,
    position: &mut usize,
    seen: &mut HashSet<String>,
    report: &mut ImportReport,
) -> Result<(), OpmlError> {
    let address = xml::attribute(element, "xmlUrl")?;
    let is_feed = address.is_some()
        || xml::attribute(element, "type")?
            .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("rss"));
    if !is_feed {
        return Ok(());
    }
    *position += 1;
    let title = [
        xml::attribute(element, "text")?,
        xml::attribute(element, "title")?,
    ]
    .into_iter()
    .flatten()
    .map(|title| title.trim().to_string())
    .find(|title| !title.is_empty())
    .unwrap_or_else(|| UNTITLED.to_string());
    let entry = EntryRef {
        position: *position,
        title,
    };

    let address = match address.filter(|address| !address.trim().is_empty()) {
        None => {
            report.skipped.push(Skipped {
                entry,
                reason: SkipReason::MissingAddress,
            });
            return Ok(());
        }
        Some(address) => address,
    };
    match FeedAddress::parse(&address) {
        Err(error) => report.skipped.push(Skipped {
            entry,
            reason: SkipReason::InvalidAddress(error),
        }),
        Ok(address) => {
            if seen.insert(address.equivalence_key().to_string()) {
                report.imported.push(SubscriptionEntry {
                    position: entry.position,
                    title: entry.title,
                    address,
                });
            } else {
                report.duplicates.push(entry);
            }
        }
    }
    Ok(())
}

/// The private entries an export would include, named without addresses so
/// the app can ask the listener before anything is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportPreview {
    pub private: Vec<EntryRef>,
}

/// The listener's choice about private feeds in an export. Leaving them out is
/// the default; including them must be chosen explicitly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PrivateFeeds {
    #[default]
    LeaveOut,
    Include,
}

/// List the entries whose addresses carry a credential.
pub fn preview_export(entries: &[SubscriptionEntry]) -> ExportPreview {
    ExportPreview {
        private: entries
            .iter()
            .filter(|entry| entry.address.is_private())
            .map(|entry| EntryRef {
                position: entry.position,
                title: entry.title.clone(),
            })
            .collect(),
    }
}

/// Write OPML 2.0 with one outline per entry, in order. Private entries are
/// written only with [`PrivateFeeds::Include`].
pub fn export_opml(entries: &[SubscriptionEntry], private: PrivateFeeds) -> String {
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<opml version=\"2.0\">\n",
        "  <head><title>kora subscriptions</title></head>\n",
        "  <body>\n",
    ));
    for entry in entries {
        if entry.address.is_private() && private == PrivateFeeds::LeaveOut {
            continue;
        }
        xml.push_str("    <outline type=\"rss\" text=\"");
        push_attribute_value(&mut xml, &entry.title);
        xml.push_str("\" xmlUrl=\"");
        push_attribute_value(&mut xml, entry.address.expose_canonical());
        xml.push_str("\"/>\n");
    }
    xml.push_str("  </body>\n</opml>\n");
    xml
}

/// Escape an attribute value; control characters become numeric references so
/// newlines and tabs survive attribute-value normalization on import.
fn push_attribute_value(xml: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            '"' => xml.push_str("&quot;"),
            control if u32::from(control) < 0x20 => {
                xml.push_str(&format!("&#{};", u32::from(control)));
            }
            other => xml.push(other),
        }
    }
}

impl From<XmlFailure> for OpmlError {
    fn from(failure: XmlFailure) -> Self {
        match failure {
            XmlFailure::NotXml => OpmlError::NotXml,
            XmlFailure::Truncated => OpmlError::Truncated,
            XmlFailure::Encoding => OpmlError::Encoding,
        }
    }
}

impl fmt::Display for OpmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            OpmlError::NotXml => "the file is not readable XML",
            OpmlError::Truncated => "the file ends before the subscription list is complete",
            OpmlError::NotOpml => "the file is XML but not an OPML subscription list",
            OpmlError::Encoding => "the file's text encoding could not be read",
        })
    }
}

impl std::error::Error for OpmlError {}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkipReason::MissingAddress => f.write_str("it has no feed address"),
            SkipReason::InvalidAddress(error) => write!(f, "{error}"),
        }
    }
}

impl fmt::Display for EntryRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "entry {} \"{}\"", self.position, self.title)
    }
}

impl fmt::Display for Skipped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} was skipped: {}", self.entry, self.reason)
    }
}
