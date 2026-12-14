//! Panic safety: every parser returns a value or an error for any input,
//! including every truncated prefix of every fixture.

use std::path::{Path, PathBuf};

use kora_feed::feed::parse_feed_bytes;
use kora_feed::opml::import_opml;

fn fixtures(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            fixtures(&path, found);
        } else if path
            .extension()
            .is_some_and(|ext| ext != "md" && ext != "txt" && ext != "expected")
            || path.file_name().is_some_and(|name| name == "plain.txt")
        {
            found.push(path);
        }
    }
}

#[test]
fn truncated_prefixes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut found = Vec::new();
    fixtures(&root, &mut found);
    assert!(
        found.len() >= 30,
        "expected the fixture set, found {}",
        found.len()
    );
    for path in found {
        let bytes = std::fs::read(&path).unwrap();
        let is_opml = path.components().any(|c| c.as_os_str() == "opml");
        for end in 0..=bytes.len() {
            let prefix = &bytes[..end];
            if is_opml {
                let _ = import_opml(prefix, &[]);
            } else {
                let _ = parse_feed_bytes(prefix);
            }
        }
    }
}
