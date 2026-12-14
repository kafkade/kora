//! Panic safety: every parser returns a value or an error for any input,
//! including truncated prefixes of every fixture.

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
        // Every prefix of small fixtures; about 2,000 evenly spaced prefixes
        // (always including the whole file) of large ones, to keep CI fast.
        let step = (bytes.len() / 2_000).max(1);
        let ends = (0..bytes.len()).step_by(step).chain([bytes.len()]);
        for end in ends {
            let prefix = &bytes[..end];
            if is_opml {
                let _ = import_opml(prefix, &[]);
            } else {
                let _ = parse_feed_bytes(prefix);
            }
        }
    }
}
