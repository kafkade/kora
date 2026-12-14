//! Podcast chapter support: build chapter lists from feed markers and
//! navigate them during playback.

/// A chapter marker in a podcast episode.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Chapter {
    pub title: String,
    pub start_ms: u64,
    #[cfg_attr(feature = "serde", serde(default))]
    pub end_ms: Option<u64>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub url: Option<String>,
}

/// Attribute values of one Podlove Simple Chapters marker, already decoded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RawChapter {
    pub start: Option<String>,
    pub title: Option<String>,
    pub href: Option<String>,
}

/// Build an episode's chapter list: markers without a valid start or a title
/// are ignored, the rest are sorted by start, only the first marker for a
/// repeated start is kept, markers at or after a known duration are dropped,
/// and each end is the next chapter's start.
pub(crate) fn build_chapters(raw: Vec<RawChapter>, duration_ms: Option<u64>) -> Vec<Chapter> {
    let mut chapters: Vec<Chapter> = raw
        .into_iter()
        .filter_map(|marker| {
            let start_ms = parse_timestamp(marker.start.as_deref()?.trim())?;
            Some(Chapter {
                title: marker.title?,
                start_ms,
                end_ms: None,
                url: marker.href,
            })
        })
        .filter(|chapter| duration_ms.is_none_or(|duration| chapter.start_ms < duration))
        .collect();
    chapters.sort_by_key(|chapter| chapter.start_ms);
    chapters.dedup_by_key(|chapter| chapter.start_ms);
    for index in 1..chapters.len() {
        chapters[index - 1].end_ms = Some(chapters[index].start_ms);
    }
    chapters
}

/// Parse a timestamp like "HH:MM:SS", "MM:SS", or "HH:MM:SS.mmm" into milliseconds.
pub fn parse_timestamp(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [minutes, seconds] => ("0", *minutes, *seconds),
        [hours, minutes, seconds] => (*hours, *minutes, *seconds),
        _ => return None,
    };
    let hours = parse_digits(hours)?;
    let minutes = parse_digits(minutes)?;
    hours
        .checked_mul(3_600_000)?
        .checked_add(minutes.checked_mul(60_000)?)?
        .checked_add(parse_seconds(seconds)?)
}

fn parse_digits(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn parse_seconds(s: &str) -> Option<u64> {
    let (whole, fraction) = s.split_once('.').unwrap_or((s, ""));
    if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let millis = if fraction.is_empty() {
        0
    } else {
        // All ASCII digits, so slicing by byte is safe.
        let digits = &fraction[..fraction.len().min(3)];
        parse_digits(digits)? * 10u64.pow(3 - digits.len() as u32)
    };
    parse_digits(whole)?.checked_mul(1000)?.checked_add(millis)
}

/// Find the current chapter index for a given playback position.
pub fn current_chapter_index(chapters: &[Chapter], position_ms: u64) -> Option<usize> {
    if chapters.is_empty() {
        return None;
    }
    // Find the last chapter whose start_ms <= position
    let mut result = None;
    for (i, ch) in chapters.iter().enumerate() {
        if ch.start_ms <= position_ms {
            result = Some(i);
        } else {
            break;
        }
    }
    result
}

/// Format a chapter display string: "Ch 2/5: Introduction"
pub fn format_chapter_display(chapters: &[Chapter], position_ms: u64) -> Option<String> {
    let idx = current_chapter_index(chapters, position_ms)?;
    let ch = &chapters[idx];
    Some(format!("Ch {}/{}: {}", idx + 1, chapters.len(), ch.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_timestamp_mmss() {
        assert_eq!(parse_timestamp("01:30"), Some(90_000));
        assert_eq!(parse_timestamp("00:00"), Some(0));
        assert_eq!(parse_timestamp("10:05"), Some(605_000));
    }

    #[test]
    fn parse_timestamp_hhmmss() {
        assert_eq!(parse_timestamp("00:01:30"), Some(90_000));
        assert_eq!(parse_timestamp("01:00:00"), Some(3_600_000));
        assert_eq!(parse_timestamp("02:30:15"), Some(9_015_000));
    }

    #[test]
    fn parse_timestamp_with_millis() {
        assert_eq!(parse_timestamp("00:00:01.5"), Some(1_500));
        assert_eq!(parse_timestamp("00:00:01.25"), Some(1_250));
        assert_eq!(parse_timestamp("00:00:01.125"), Some(1_125));
        assert_eq!(parse_timestamp("00:00:01.1259"), Some(1_125));
    }

    #[test]
    fn parse_timestamp_invalid() {
        for input in [
            "",
            "abc",
            "1",
            "1:2:3:4",
            "aa:bb",
            "-1:00",
            "00:00:01.é5",
            "00:00:01.éé",
            "00:00:01.x",
            "99999999999999999999:00:00",
            "18446744073709551615:00:00",
        ] {
            assert_eq!(parse_timestamp(input), None, "{input:?}");
        }
    }

    #[test]
    fn build_chapters_sorts_dedups_and_drops_past_duration() {
        let raw = |start: &str, title: &str| RawChapter {
            start: Some(start.into()),
            title: Some(title.into()),
            href: None,
        };
        let chapters = build_chapters(
            vec![
                raw("00:05:00", "Middle"),
                raw("00:00:00", "First"),
                raw("00:00:00", "Duplicate"),
                raw("00:10:00", "At end"),
                raw("bad", "Invalid"),
                RawChapter {
                    start: Some("00:01:00".into()),
                    title: None,
                    href: None,
                },
            ],
            Some(600_000),
        );
        let summary: Vec<_> = chapters
            .iter()
            .map(|c| (c.title.as_str(), c.start_ms, c.end_ms))
            .collect();
        assert_eq!(
            summary,
            [("First", 0, Some(300_000)), ("Middle", 300_000, None)]
        );
    }

    #[test]
    fn current_chapter_index_works() {
        let chapters = vec![
            Chapter {
                title: "A".into(),
                start_ms: 0,
                end_ms: Some(60_000),
                url: None,
            },
            Chapter {
                title: "B".into(),
                start_ms: 60_000,
                end_ms: Some(120_000),
                url: None,
            },
            Chapter {
                title: "C".into(),
                start_ms: 120_000,
                end_ms: None,
                url: None,
            },
        ];
        assert_eq!(current_chapter_index(&chapters, 0), Some(0));
        assert_eq!(current_chapter_index(&chapters, 30_000), Some(0));
        assert_eq!(current_chapter_index(&chapters, 60_000), Some(1));
        assert_eq!(current_chapter_index(&chapters, 90_000), Some(1));
        assert_eq!(current_chapter_index(&chapters, 120_000), Some(2));
        assert_eq!(current_chapter_index(&chapters, 999_999), Some(2));
    }

    #[test]
    fn current_chapter_index_empty() {
        assert_eq!(current_chapter_index(&[], 0), None);
    }

    #[test]
    fn format_chapter_display_works() {
        let chapters = vec![
            Chapter {
                title: "Intro".into(),
                start_ms: 0,
                end_ms: Some(60_000),
                url: None,
            },
            Chapter {
                title: "Main".into(),
                start_ms: 60_000,
                end_ms: None,
                url: None,
            },
        ];
        assert_eq!(
            format_chapter_display(&chapters, 30_000),
            Some("Ch 1/2: Intro".to_string())
        );
        assert_eq!(
            format_chapter_display(&chapters, 90_000),
            Some("Ch 2/2: Main".to_string())
        );
        assert_eq!(format_chapter_display(&[], 0), None);
    }
}
