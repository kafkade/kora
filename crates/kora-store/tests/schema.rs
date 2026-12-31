//! Folded titles are stored beside titles (research R4). If folding changes,
//! stored folded titles go stale: this test fails until a migration step clears
//! them, and opening folds them again.

use kora_library::search::fold;

#[test]
fn fold_is_stable() {
    let cases = [
        ("Épisode  DEUX", "episode deux"),
        ("  The\tKORA   Show ", "the kora show"),
        ("Ｆｕｌｌｗｉｄｔｈ", "fullwidth"),
        ("ﬁle ½", "file 1⁄2"),
        ("Ærø Straße ø", "ærø straße ø"),
        ("Ça va? Ünïcödé", "ca va? unicode"),
        ("日本語のポッドキャスト", "日本語のホットキャスト"),
        ("Ǆemal", "dzemal"),
        ("", ""),
    ];
    for (title, folded) in cases {
        assert_eq!(fold(title), folded, "{title:?}");
    }
}

mod step_1 {
    //! Migration step 1's identity rules (spec 006 plan Revision 5; spec 007,
    //! ADR-019): `identity_join` holds each replaced identity and its survivor,
    //! and an episode's show changes only when a show join moves it.

    use rusqlite::{Connection, params};

    const STEP_1: &str = include_str!("../migrations/001_initial_schema.sql");
    const SHOW_A: [u8; 16] = [1; 16];
    const SHOW_B: [u8; 16] = [2; 16];
    const EPISODE: [u8; 16] = [3; 16];

    fn library() -> Connection {
        let db = Connection::open_in_memory().expect("database");
        db.pragma_update(None, "foreign_keys", true)
            .expect("foreign keys");
        db.execute_batch(STEP_1).expect("step 1");
        for show in [SHOW_A, SHOW_B] {
            db.execute(
                "INSERT INTO show (id, title, description, address, refresh_state) \
                 VALUES (?1, 'Show', '', 'https://example.invalid/feed.xml', 0)",
                params![show],
            )
            .expect("show");
        }
        db.execute(
            "INSERT INTO episode (id, show, title, audio, enclosure, normalized_title, \
             in_feed, feed_order) VALUES (?1, ?2, 'Episode', 'https://example.invalid/a.mp3', \
             'https://example.invalid/a.mp3', 'episode', 1, 0)",
            params![EPISODE, SHOW_A],
        )
        .expect("episode");
        db
    }

    fn move_episode(db: &Connection) -> rusqlite::Result<usize> {
        db.execute(
            "UPDATE episode SET show = ?1 WHERE id = ?2",
            params![SHOW_B, EPISODE],
        )
    }

    #[test]
    fn identity_join_has_its_keys() {
        let db = library();
        let columns: Vec<(String, i64)> = db
            .prepare("SELECT name, pk FROM pragma_table_info('identity_join') ORDER BY cid")
            .expect("table info")
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("columns")
            .collect::<Result<_, _>>()
            .expect("columns");
        assert_eq!(
            columns,
            [
                ("replaced".into(), 1),
                ("survivor".into(), 0),
                ("kind".into(), 0)
            ]
        );
        let join = |replaced: &[u8], survivor: &[u8], kind: i64| {
            db.execute(
                "INSERT INTO identity_join (replaced, survivor, kind) VALUES (?1, ?2, ?3)",
                params![replaced, survivor, kind],
            )
        };
        assert!(join(&[9; 16], &SHOW_B, 1).is_ok());
        assert!(
            join(&[9; 16], &SHOW_A, 1).is_err(),
            "replaced is the primary key"
        );
        assert!(join(&[8; 15], &SHOW_B, 1).is_err(), "16-byte replaced");
        assert!(join(&[7; 16], &[1; 17], 1).is_err(), "16-byte survivor");
        assert!(join(&[6; 16], &SHOW_B, 3).is_err(), "kind is 1 or 2");
        assert!(
            join(&[5; 16], &[5; 16], 2).is_err(),
            "never its own survivor"
        );
    }

    #[test]
    fn a_replaced_identity_never_returns() {
        let db = library();
        db.execute(
            "INSERT INTO identity_join (replaced, survivor, kind) VALUES (?1, ?2, 1)",
            params![[9u8; 16], SHOW_B],
        )
        .expect("join");
        let again = db.execute(
            "INSERT INTO show (id, title, description, address, refresh_state) \
             VALUES (?1, 'Show', '', 'https://example.invalid/other.xml', 0)",
            params![[9u8; 16]],
        );
        assert!(again.is_err(), "a replaced identity can't be a show again");
        let episode = db.execute(
            "INSERT INTO episode (id, show, title, audio, enclosure, normalized_title, \
             in_feed, feed_order) VALUES (?1, ?2, 'Episode', 'https://example.invalid/b.mp3', \
             'https://example.invalid/b.mp3', 'episode', 1, 1)",
            params![[9u8; 16], SHOW_B],
        );
        assert!(
            episode.is_err(),
            "a replaced identity can't be an episode again"
        );
    }

    #[test]
    fn an_episode_changes_show_only_in_a_join() {
        let db = library();
        assert!(
            move_episode(&db).is_err(),
            "no join: the episode keeps its show"
        );

        // A show join, in one transaction: record it, move the episodes, then
        // delete the absorbed show.
        let tx = db.unchecked_transaction().expect("transaction");
        tx.execute(
            "INSERT INTO identity_join (replaced, survivor, kind) VALUES (?1, ?2, 1)",
            params![SHOW_A, SHOW_B],
        )
        .expect("join");
        assert_eq!(move_episode(&tx).expect("moved by the join"), 1);
        tx.execute("DELETE FROM show WHERE id = ?1", params![SHOW_A])
            .expect("absorbed");
        tx.commit().expect("commit");

        let show: [u8; 16] = db
            .query_row(
                "SELECT show FROM episode WHERE id = ?1",
                params![EPISODE],
                |r| r.get(0),
            )
            .expect("episode");
        assert_eq!(show, SHOW_B);
        // An episode join (kind 2) records episodes, not shows: it moves none.
        let db = library();
        db.execute(
            "INSERT INTO identity_join (replaced, survivor, kind) VALUES (?1, ?2, 2)",
            params![SHOW_A, SHOW_B],
        )
        .expect("episode join row");
        assert!(
            move_episode(&db).is_err(),
            "only a show join moves an episode"
        );
    }
}

/// Released steps never change: a change to step 1 after this point is a new
/// step (research R4). Step 1 is frozen with spec 006 PR 3, the first build
/// that saves a library.
#[test]
fn released_steps_never_change() {
    assert_eq!(
        kora_store::SET.fingerprints(),
        [(1, 15_488_894_623_296_270_784)]
    );
}
