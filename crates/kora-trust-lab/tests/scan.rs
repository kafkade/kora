//! Sentinel scan (contracts/trust-lab.md `scan`).

use std::fs;
use std::path::Path;

use kora_trust_lab::scan::{Encoding, parse_sentinels, scan_tree};

mod common;
use common::tempfile_dir;

const SENTINEL: &str = "KORA-SENTINEL-SHOW-7f3a9c";

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| {
            if big_endian {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            }
        })
        .collect()
}

fn scan(root: &Path) -> Vec<(String, Encoding)> {
    scan_tree(root, &[SENTINEL.to_owned()])
        .unwrap()
        .into_iter()
        .map(|finding| {
            let name = finding
                .path
                .strip_prefix(root)
                .unwrap()
                .display()
                .to_string();
            (name, finding.encoding)
        })
        .collect()
}

#[test]
fn scan_finds_each_encoding_and_location() {
    let mut large = vec![0xA5_u8; 70_000];
    large.extend_from_slice(SENTINEL.as_bytes());
    large.extend_from_slice(&[0x5A; 1_000]);
    let cases: Vec<(&str, Vec<u8>, Encoding)> = vec![
        ("plain.bin", SENTINEL.as_bytes().to_vec(), Encoding::Utf8),
        ("large.bin", large, Encoding::Utf8),
        ("le.bin", utf16(SENTINEL, false), Encoding::Utf16Le),
        ("be.bin", utf16(SENTINEL, true), Encoding::Utf16Be),
        (
            "nested/deeper/file.db-wal",
            SENTINEL.as_bytes().to_vec(),
            Encoding::Utf8,
        ),
    ];
    for (name, bytes, encoding) in cases {
        let dir = tempfile_dir();
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        assert_eq!(
            scan(dir.path()),
            vec![(name.to_owned(), encoding)],
            "{name}"
        );
    }
}

#[test]
fn scan_finds_sentinel_in_a_file_name() {
    let dir = tempfile_dir();
    fs::write(dir.path().join(format!("{SENTINEL}.tmp")), b"clean").unwrap();
    let found = scan(dir.path());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1, Encoding::FileName);
}

#[test]
fn scan_clean_tree_reports_nothing() {
    let dir = tempfile_dir();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    fs::write(dir.path().join("a/b/vault.db"), [0_u8; 4096]).unwrap();
    fs::write(
        dir.path().join("a/notes"),
        "KORA-SENTINEL-SHOW-0000 is a different value",
    )
    .unwrap();
    assert!(scan(dir.path()).is_empty());
}

#[test]
fn scan_findings_never_echo_file_contents() {
    let dir = tempfile_dir();
    fs::write(
        dir.path().join("f"),
        format!("NEIGHBOUR-SECRET{SENTINEL}NEIGHBOUR-SECRET"),
    )
    .unwrap();
    let findings = scan_tree(dir.path(), &[SENTINEL.to_owned()]).unwrap();
    let shown = format!("{findings:?}");
    assert!(!shown.contains("NEIGHBOUR"), "{shown}");
    assert!(!shown.contains(SENTINEL), "{shown}");
}

#[test]
fn scan_missing_directory_is_an_error() {
    let dir = tempfile_dir();
    assert!(scan_tree(&dir.path().join("absent"), &[SENTINEL.to_owned()]).is_err());
}

#[test]
fn scan_sentinel_file_skips_comments_and_blanks() {
    let parsed = parse_sentinels("# comment\n\nKORA-A\n  KORA-B  \n");
    assert_eq!(parsed, vec!["KORA-A".to_owned(), "KORA-B".to_owned()]);
    let shipped = include_str!("../../../specs/003-trust-design/sentinels.txt");
    assert_eq!(parse_sentinels(shipped).len(), 5);
}
