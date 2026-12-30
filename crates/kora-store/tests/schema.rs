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
