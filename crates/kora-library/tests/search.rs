//! Search (FR-032, research R10): folded substrings of show and episode
//! titles, at most 200 episodes with the total.

mod common;

use kora_library::{Library, MemoryStore};

use common::{Counter, Feed, Item, address, rss};

fn titles(results: &kora_library::search::SearchResults) -> (Vec<String>, Vec<String>) {
    (
        results
            .shows
            .iter()
            .map(|record| record.show.title.clone())
            .collect(),
        results
            .episodes
            .iter()
            .map(|view| view.episode.title.clone())
            .collect(),
    )
}

fn add(
    library: &Library<MemoryStore>,
    slug: &str,
    title: &str,
    episodes: &[&str],
    ids: &mut Counter,
) {
    let items = episodes
        .iter()
        .enumerate()
        .map(|(n, title)| {
            Item::new(
                &format!("{slug}-{n}"),
                title,
                &format!("https://cdn.example.com/{slug}/{n}.mp3"),
                Some(1_700_000_000 - n as i64 * 86_400),
            )
        })
        .collect();
    let url = format!("https://feeds.example.com/{slug}.xml");
    library
        .add_show(&address(&url), &rss(&Feed::new(title, items)), ids)
        .unwrap();
}

#[test]
fn search_folds_case_and_accents() {
    let library = Library::new(MemoryStore::new());
    let mut ids = Counter::new(0);
    add(
        &library,
        "fr",
        "Le Café des Épisodes",
        &["Épisode  DEUX", "Épisode un", "Ｆｕｌｌ ｗｉｄｔｈ"],
        &mut ids,
    );
    add(
        &library,
        "no",
        "Smørrebrød Radio",
        &["Straße notes"],
        &mut ids,
    );
    add(
        &library,
        "en",
        "Weekly",
        &["The episode about cafes"],
        &mut ids,
    );

    for (text, shows, episodes) in [
        ("episode deux", vec![], vec!["Épisode  DEUX"]),
        (
            "ÉPISODE",
            vec!["Le Café des Épisodes"],
            vec!["Épisode  DEUX", "Épisode un", "The episode about cafes"],
        ),
        (
            "  cafe  ",
            vec!["Le Café des Épisodes"],
            vec!["The episode about cafes"],
        ),
        ("full width", vec![], vec!["Ｆｕｌｌ ｗｉｄｔｈ"]),
        ("smørrebrød", vec!["Smørrebrød Radio"], vec![]),
        // ø and ß have no accent to remove, so they match only themselves.
        ("smorrebrod", vec![], vec![]),
        ("strasse", vec![], vec![]),
        ("WEEKLY", vec!["Weekly"], vec![]),
    ] {
        let results = library.search(text).unwrap();
        assert_eq!(
            titles(&results),
            (
                shows.iter().map(|s| s.to_string()).collect(),
                episodes.iter().map(|s| s.to_string()).collect()
            ),
            "{text:?}"
        );
        assert_eq!(results.total_episodes, episodes.len(), "{text:?}");
    }

    // Text of only spaces or symbols is not an error.
    for text in ["", "   ", "!!!", "\u{301}", "\t\n"] {
        let results = library.search(text).unwrap();
        assert!(
            results.shows.is_empty() && results.episodes.is_empty(),
            "{text:?}"
        );
    }

    // At most 200 episodes are listed, with the total; shows are separate.
    let many: Vec<String> = (0..250).map(|n| format!("Talk {n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    add(&library, "talk", "Talk Show", &many, &mut ids);
    let results = library.search("talk").unwrap();
    assert_eq!(results.shows.len(), 1);
    assert_eq!(results.episodes.len(), 200);
    assert_eq!(results.total_episodes, 250);
    assert_eq!(results.episodes[0].episode.title, "Talk 0", "newest first");
}
