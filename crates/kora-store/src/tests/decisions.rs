//! Spec 008 FR-012 (research R10): table B's readable-header rows, B12 to B16,
//! over headers built with kafkade-store's test support, through both ways in:
//! a first inspection (`decide_open`) and the header a rollback restored
//! (`decide_header`, B11 then B12 to B16 in one open, FR-009).

use kafkade_store::{
    Database, Header, Inspection, JournalFormat, KeyCheckState, MigrationSet, Present,
};

use crate::Refusal;
use crate::inspection::{OpenDecision, decide_header, decide_open};
use crate::keys::{PROVIDER, app};
use crate::schema::SET;
use crate::tests::support::{key, new_library};
use crate::tests::{paths, set_with_second_step};

/// kora's mark, read from a real library's header: kafkade-store keeps how it
/// derives it to itself.
fn kora_mark() -> u32 {
    let (folder, store) = new_library();
    drop(store);
    let found = kafkade_store::inspect(
        paths(folder.path()).database(),
        &key(),
        &app().unwrap(),
        PROVIDER,
    )
    .unwrap();
    match found.database {
        Database::Readable(header) => header.application_id,
        other => panic!("a new library is readable: {other:?}"),
    }
}

/// The decision for `header` through both ways in, which must agree.
fn decided(header: Header, key_check: KeyCheckState, set: &MigrationSet) -> OpenDecision {
    let after_rollback = decide_header(&header, Some(key_check), set);
    let present = Present::new(true, false, false, false, true, false, false, false);
    let inspection = Inspection::new(present, Some(key_check), Database::Readable(header));
    assert_eq!(decide_open(&inspection, set), after_rollback, "{header:?}");
    after_rollback
}

#[test]
fn readable_header_rows() {
    let mark = kora_mark();
    let last = SET.last_step();
    let rollback = JournalFormat::Rollback;
    let matches = KeyCheckState::Matches;
    let refuse = OpenDecision::Refuse;
    let two_steps = set_with_second_step("CREATE TABLE second (id INTEGER PRIMARY KEY);");

    let cases = [
        (
            "complete",
            Header::new(mark, last, rollback, true),
            matches,
            &SET,
            OpenDecision::Accept { migrate: false },
        ),
        (
            "part way",
            Header::new(mark, 1, rollback, true),
            matches,
            &two_steps,
            OpenDecision::Accept { migrate: true },
        ),
        (
            "newer",
            Header::new(mark, last + 1, rollback, true),
            matches,
            &SET,
            refuse(Refusal::NewerKora),
        ),
        (
            "another set",
            Header::new(mark ^ 1, last, rollback, true),
            matches,
            &SET,
            refuse(Refusal::NotKoraLibrary),
        ),
        (
            "unmarked, not empty",
            Header::new(0, 0, rollback, true),
            matches,
            &SET,
            refuse(Refusal::NotKoraLibrary),
        ),
        (
            "not started",
            Header::new(0, 0, rollback, false),
            matches,
            &SET,
            refuse(Refusal::NotKoraLibrary),
        ),
        (
            "write-ahead log",
            Header::new(mark, last, JournalFormat::WriteAhead, true),
            matches,
            &SET,
            refuse(Refusal::NotKoraLibrary),
        ),
        (
            "newer key check",
            Header::new(mark, last, rollback, true),
            KeyCheckState::Unsupported,
            &SET,
            refuse(Refusal::NewerKora),
        ),
    ];
    for (name, header, key_check, set, expected) in cases {
        assert_eq!(decided(header, key_check, set), expected, "{name}");
    }
}
