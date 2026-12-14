//! Shared XML reading for OPML and feed extras.
//!
//! Supplied bytes are decoded to UTF-8 once (byte-order mark, UTF-16 pattern or
//! declared encoding), then parsed with `quick-xml`. Failures are reported as
//! categories only: no source text is kept, because it may contain private
//! feed addresses.

use std::borrow::Cow;

use quick_xml::XmlVersion;
use quick_xml::encoding::{DetectedEncoding, decode, detect_encoding};
use quick_xml::errors::{Error, SyntaxError};
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;

/// Why supplied bytes could not be read as XML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XmlFailure {
    NotXml,
    Truncated,
    Encoding,
}

/// Decode a whole document to UTF-8, honouring a byte-order mark, a UTF-16
/// pattern or the declared encoding. Defaults to UTF-8.
pub(crate) fn decode_document(bytes: &[u8]) -> Result<Cow<'_, str>, XmlFailure> {
    if let Some(detected) = detect_encoding(bytes) {
        match detected {
            DetectedEncoding::Utf8Bom
            | DetectedEncoding::Utf16BeBom
            | DetectedEncoding::Utf16LeBom
            | DetectedEncoding::Utf16BeLike
            | DetectedEncoding::Utf16LeLike => {
                return decode(&bytes[detected.bom_len()..], detected.encoding())
                    .map_err(|_| XmlFailure::Encoding);
            }
            _ => {}
        }
    }
    let mut reader = Reader::from_reader(bytes);
    if let Ok(Event::Decl(declaration)) = reader.read_event()
        && declaration.encoding().is_some()
    {
        let encoding = declaration.encoder().ok_or(XmlFailure::Encoding)?;
        return decode(bytes, encoding).map_err(|_| XmlFailure::Encoding);
    }
    std::str::from_utf8(bytes)
        .map(Cow::Borrowed)
        .map_err(|_| XmlFailure::Encoding)
}

/// Map a `quick-xml` error to a category without keeping its message.
pub(crate) fn failure(error: &Error) -> XmlFailure {
    match error {
        Error::Syntax(SyntaxError::InvalidBangMarkup) => XmlFailure::NotXml,
        Error::Syntax(_) => XmlFailure::Truncated,
        Error::Encoding(_) => XmlFailure::Encoding,
        _ => XmlFailure::NotXml,
    }
}

/// Whether an element's local name equals `name`, ignoring ASCII case.
pub(crate) fn is_named(element: &BytesStart<'_>, name: &str) -> bool {
    element.local_name().as_ref().eq_ignore_ascii_case(name)
}

/// The first attribute whose local name equals `name` (ignoring ASCII case),
/// with entity and character references decoded exactly once.
pub(crate) fn attribute(
    element: &BytesStart<'_>,
    name: &str,
) -> Result<Option<String>, XmlFailure> {
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| XmlFailure::NotXml)?;
        if attribute
            .key
            .local_name()
            .as_ref()
            .eq_ignore_ascii_case(name)
        {
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|_| XmlFailure::NotXml)?;
            return Ok(Some(value.into_owned()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline_attribute(xml: &str, name: &str) -> Result<Option<String>, XmlFailure> {
        let mut reader = Reader::from_str(xml);
        loop {
            match reader.read_event() {
                Ok(Event::Empty(element)) | Ok(Event::Start(element)) => {
                    return attribute(&element, name);
                }
                Ok(Event::Eof) => return Ok(None),
                Ok(_) => {}
                Err(error) => return Err(failure(&error)),
            }
        }
    }

    #[test]
    fn decodes_references_exactly_once() {
        let cases = [
            (r#"<o text="Fish &amp;amp; Chips"/>"#, "Fish &amp; Chips"),
            (r#"<o text="&amp;lt;tag&amp;gt;"/>"#, "&lt;tag&gt;"),
            (r#"<o text="Tom &#38; Jerry"/>"#, "Tom & Jerry"),
            (r#"<o text="&#x41;BC"/>"#, "ABC"),
            (
                r#"<o text='Single &apos;quoted&apos;'/>"#,
                "Single 'quoted'",
            ),
        ];
        for (xml, expected) in cases {
            assert_eq!(
                outline_attribute(xml, "text"),
                Ok(Some(expected.to_string())),
                "{xml}"
            );
        }
    }

    #[test]
    fn undefined_entity_is_not_xml() {
        assert_eq!(
            outline_attribute(r#"<o text="&bogus;"/>"#, "text"),
            Err(XmlFailure::NotXml)
        );
    }

    #[test]
    fn attribute_names_ignore_ascii_case() {
        for name in ["xmlUrl", "xmlurl", "XMLURL"] {
            let xml = format!(r#"<outline {name}="https://example.com/feed"/>"#);
            assert_eq!(
                outline_attribute(&xml, "xmlUrl"),
                Ok(Some("https://example.com/feed".to_string()))
            );
        }
    }

    #[test]
    fn decodes_bom_declared_encoding_and_rejects_invalid_utf8() {
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice("<opml/>".as_bytes());
        assert_eq!(decode_document(&bom).as_deref(), Ok("<opml/>"));

        let latin1 = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><o text=\"Caf\xE9\"/>";
        assert!(decode_document(latin1).unwrap().contains("Café"));

        let invalid = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><o text=\"\xFF\"/>";
        assert_eq!(decode_document(invalid), Err(XmlFailure::Encoding));

        let unknown = b"<?xml version=\"1.0\" encoding=\"x-not-a-charset\"?><o/>";
        assert_eq!(decode_document(unknown), Err(XmlFailure::Encoding));
    }
}
