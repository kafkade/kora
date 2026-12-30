//! The library pointer's exact format (data-model.md `Library pointer`): it
//! round-trips with and without its notice line, anything malformed is
//! unreadable, and a higher version is a newer kora's.

use kora_store::{PointerKind, PointerRead, PointerState, pointer_bytes, read_pointer};

const ID: [u8; 16] = [
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
];
const HEX: &str = "00112233445566778899aabbccddeeff";

fn read(text: &str) -> PointerRead {
    read_pointer(Some(text.as_bytes()))
}

#[test]
fn exact_format_round_trips() {
    for (state, kind, word) in [
        (PointerState::Creating, PointerKind::Creating, "creating"),
        (PointerState::Created, PointerKind::Created, "created"),
    ] {
        for notice in [false, true] {
            let bytes = pointer_bytes(&ID, state, notice);
            let mut expected = format!("kora-library-pointer 1\n{HEX}\n{word}\n");
            if notice {
                expected.push_str("notice started-again\n");
            }
            assert_eq!(String::from_utf8(bytes.clone()).unwrap(), expected);
            assert_eq!(
                read_pointer(Some(&bytes)),
                PointerRead {
                    kind,
                    library_id: Some(ID),
                    started_again: notice,
                }
            );
        }
    }
}

#[test]
fn no_pointer_is_none() {
    let none = read_pointer(None);
    assert_eq!(none.kind, PointerKind::None);
    assert_eq!(none.library_id, None);
}

#[test]
fn every_malformed_form_is_unreadable() {
    let good = format!("kora-library-pointer 1\n{HEX}\ncreated\n");
    let cases = [
        String::new(),
        "\n".into(),
        good.trim_end().into(),
        good.replace('\n', "\r\n"),
        format!("{good}\n"),
        format!("{good}notice started-again\nnotice started-again\n"),
        format!("{good}notice other\n"),
        format!("{good}extra\n"),
        good.replace("kora-library-pointer", "kora-library-pointers"),
        good.replace("kora-library-pointer", "KORA-LIBRARY-POINTER"),
        good.replace("kora-library-pointer 1", "kora-library-pointer  1"),
        good.replace("kora-library-pointer 1", "kora-library-pointer"),
        good.replace("kora-library-pointer 1", "kora-library-pointer 0"),
        good.replace("kora-library-pointer 1", "kora-library-pointer 01"),
        good.replace("kora-library-pointer 1", "kora-library-pointer +1"),
        good.replace("kora-library-pointer 1", "kora-library-pointer 1 "),
        good.replace(HEX, &HEX.to_uppercase()),
        good.replace(HEX, &HEX[..30]),
        good.replace(HEX, &format!("{HEX}00")),
        good.replace(HEX, &HEX.replace('a', "g")),
        good.replace("created", "Created"),
        good.replace("created", "deleted"),
        good.replace("created\n", "created \n"),
        format!("kora-library-pointer 1\n{HEX}\n"),
        "kora-library-pointer 1\n\ncreated\n".to_string(),
    ];
    for case in cases {
        let read = read(&case);
        assert_eq!(read.kind, PointerKind::Unreadable, "{case:?}");
        assert_eq!(read.library_id, None);
    }
    assert_eq!(
        read_pointer(Some(&[0xff, 0xfe, b'\n'])).kind,
        PointerKind::Unreadable
    );
}

#[test]
fn a_higher_version_is_newer() {
    for case in [
        "kora-library-pointer 2\n".to_string(),
        format!("kora-library-pointer 2\n{HEX}\nsomething new\n"),
        "kora-library-pointer 99999999999999999999\nanything\n".into(),
    ] {
        let read = read(&case);
        assert_eq!(read.kind, PointerKind::Newer, "{case:?}");
        assert_eq!(read.library_id, None);
    }
}
