mod common;

use kora_feed::address::FeedAddress;
use kora_feed::opml::{PrivateFeeds, SubscriptionEntry, export_opml, import_opml, preview_export};

fn entry(position: usize, title: &str, address: &str) -> SubscriptionEntry {
    SubscriptionEntry {
        position,
        title: title.to_string(),
        address: FeedAddress::parse(address).unwrap(),
    }
}

const PRIVATE_A: &str = "https://members.example.com/feeds/AbCd1234EfGh5678/rss";
const PRIVATE_B: &str = "https://listener:secret@premium.example.org/podcast.xml";

fn library() -> Vec<SubscriptionEntry> {
    vec![
        entry(1, "Public Show", "https://feeds.example.com/public.xml"),
        entry(2, "Members Only", PRIVATE_A),
        entry(3, "Another Public", "https://shows.example.net/rss"),
        entry(4, "Premium Feed", PRIVATE_B),
    ]
}

mod round_trip {
    use super::*;

    #[test]
    fn titles_and_addresses_survive_export_and_import() {
        let entries = vec![
            entry(
                1,
                "Tom & Jerry's <Show>",
                "https://one.example.com/feed?a=1&b=2",
            ),
            entry(2, "Quote \"Unquote\"", "https://two.example.com/feed"),
            entry(3, "Line\nbreak and\ttab", "https://three.example.com/feed"),
            entry(4, "Café ☕", PRIVATE_A),
        ];
        let xml = export_opml(&entries, PrivateFeeds::Include);
        let report = import_opml(xml.as_bytes(), &[]).unwrap();
        assert_eq!(report.imported, entries);
    }

    #[test]
    fn empty_export_imports_as_empty() {
        let xml = export_opml(&[], PrivateFeeds::default());
        let report = import_opml(xml.as_bytes(), &[]).unwrap();
        assert!(report.imported.is_empty() && report.skipped.is_empty());
    }
}

mod private_choice {
    use super::*;

    #[test]
    fn preview_names_private_shows_without_addresses() {
        let preview = preview_export(&library());
        let named: Vec<_> = preview
            .private
            .iter()
            .map(|e| (e.position, e.title.as_str()))
            .collect();
        assert_eq!(named, [(2, "Members Only"), (4, "Premium Feed")]);
        common::assert_no_address(&format!("{preview:?}"), &[PRIVATE_A, PRIVATE_B]);
    }

    #[test]
    fn default_choice_leaves_private_feeds_out() {
        assert_eq!(PrivateFeeds::default(), PrivateFeeds::LeaveOut);
        let xml = export_opml(&library(), PrivateFeeds::default());
        common::assert_no_address(&xml, &[PRIVATE_A, PRIVATE_B]);
        let titles: Vec<_> = import_opml(xml.as_bytes(), &[])
            .unwrap()
            .imported
            .into_iter()
            .map(|e| e.title)
            .collect();
        assert_eq!(titles, ["Public Show", "Another Public"]);
    }

    #[test]
    fn including_private_feeds_is_explicit() {
        let xml = export_opml(&library(), PrivateFeeds::Include);
        assert!(xml.contains(PRIVATE_A));
        assert_eq!(
            import_opml(xml.as_bytes(), &[]).unwrap().imported,
            library()
        );
    }
}

mod format {
    use super::*;

    #[test]
    fn output_matches_the_contract() {
        let entries = [
            entry(
                1,
                "Alpha & <Beta>",
                "https://alpha.example.com/feed?a=1&b=2",
            ),
            entry(2, "Tab\there", "https://beta.example.org/rss"),
        ];
        assert_eq!(
            export_opml(&entries, PrivateFeeds::default()),
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
                "<opml version=\"2.0\">\n",
                "  <head><title>kora subscriptions</title></head>\n",
                "  <body>\n",
                "    <outline type=\"rss\" text=\"Alpha &amp; &lt;Beta&gt;\" xmlUrl=\"https://alpha.example.com/feed?a=1&amp;b=2\"/>\n",
                "    <outline type=\"rss\" text=\"Tab&#9;here\" xmlUrl=\"https://beta.example.org/rss\"/>\n",
                "  </body>\n",
                "</opml>\n",
            )
        );
    }
}
