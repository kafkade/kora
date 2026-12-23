//! Sentinel search over a directory tree (contracts/trust-lab.md `scan`).
//!
//! Finds synthetic sentinel values in file contents (as UTF-8 bytes and as
//! UTF-16 in either byte order) and in file names. A finding names the file,
//! which sentinel and how it was encoded, never the bytes around it.
//! `scripts/trust_scan.py` applies the same rules to an exported container.

use std::fs;
use std::path::{Path, PathBuf};

use crate::LabError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    FileName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: PathBuf,
    /// Index into the sentinel list, so the value itself is never repeated.
    pub sentinel: usize,
    pub encoding: Encoding,
}

/// One sentinel per line; blank lines and `#` comments are skipped.
pub fn parse_sentinels(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// Scans every regular file under `root`, without following symbolic links.
pub fn scan_tree(root: &Path, sentinels: &[String]) -> Result<Vec<Finding>, LabError> {
    if !fs::symlink_metadata(root)?.is_dir() {
        return Err(LabError::Io);
    }
    let patterns: Vec<[(Encoding, Vec<u8>); 3]> = sentinels
        .iter()
        .map(|s| {
            [
                (Encoding::Utf8, s.as_bytes().to_vec()),
                (
                    Encoding::Utf16Le,
                    s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
                ),
                (
                    Encoding::Utf16Be,
                    s.encode_utf16().flat_map(u16::to_be_bytes).collect(),
                ),
            ]
        })
        .collect();
    let mut findings = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let mut entries: Vec<_> = fs::read_dir(&dir)?.collect::<Result<_, _>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            for (index, sentinel) in sentinels.iter().enumerate() {
                if name.contains(sentinel.as_str()) {
                    findings.push(Finding {
                        path: path.clone(),
                        sentinel: index,
                        encoding: Encoding::FileName,
                    });
                }
            }
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                let bytes = fs::read(&path)?;
                for (index, encodings) in patterns.iter().enumerate() {
                    for (encoding, pattern) in encodings {
                        if contains(&bytes, pattern) {
                            findings.push(Finding {
                                path: path.clone(),
                                sentinel: index,
                                encoding: *encoding,
                            });
                        }
                    }
                }
            }
        }
    }
    Ok(findings)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}
