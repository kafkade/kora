//! No error or launch value that crosses to Swift carries a key, library id,
//! path or content in its `Debug` or `Display` text (spec 006 FR-012).

use kora_ffi::KoraError;
use kora_ffi::launch::{
    FolderEntries, KeyFact, LaunchFacts, LibrariesEntries, OpenFailure, PointerKind, PointerRead,
    Protection, Refusal, plan_launch,
};

const ID: [u8; 16] = [0xc3; 16];
const KEY: [u8; 32] = [0x5e; 32];
const PATH: &str = "/private/var/kora-sentinel-path/libraries";
const CONTENT: &str = "KORA-SENTINEL show title";

const REFUSALS: [Refusal; 23] = [
    Refusal::UnsafeDatabaseCode,
    Refusal::LibraryMissing,
    Refusal::NotEncrypted,
    Refusal::WrongKey,
    Refusal::Damaged,
    Refusal::WrongKeyOrDamaged,
    Refusal::NeedsRepair,
    Refusal::Busy,
    Refusal::AlreadyExists,
    Refusal::CantWrite,
    Refusal::Failed,
    Refusal::PointerUnreadable,
    Refusal::NewerKora,
    Refusal::LibraryWithoutPointer,
    Refusal::UnexpectedFiles,
    Refusal::NotProtected,
    Refusal::KeyUnreadable,
    Refusal::KeyMissing,
    Refusal::NotKoraLibrary,
    Refusal::KeyExists,
    Refusal::KeyNotSaved,
    Refusal::NoRandomness,
    Refusal::NoAccessGroup,
];

const KORA_ERRORS: [KoraError; 15] = [
    KoraError::AddressEmpty,
    KoraError::AddressMalformed,
    KoraError::AddressUnsupportedScheme,
    KoraError::AddressMissingHost,
    KoraError::FeedMalformed,
    KoraError::FeedEncoding,
    KoraError::FeedUnsupported,
    KoraError::NotFound,
    KoraError::LibraryUnavailable,
    KoraError::RandomnessUnavailable,
    KoraError::OpmlNotXml,
    KoraError::OpmlTruncated,
    KoraError::OpmlNotOpml,
    KoraError::OpmlEncoding,
    KoraError::OpmlTooLarge,
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Fails if `text` holds any sentinel, in any of the forms it could take.
fn assert_clean(text: &str) {
    let lower = text.to_lowercase();
    let forbidden = [
        hex(&ID),
        hex(&KEY),
        format!("{:?}", &ID[..4]),
        format!("{:?}", &KEY[..4]),
        "195, 195".to_string(),
        "94, 94".to_string(),
        "kora-sentinel".to_string(),
        "/private".to_string(),
    ];
    for fragment in &forbidden {
        assert!(
            !lower.contains(fragment.as_str()),
            "{text:?} holds {fragment:?}"
        );
    }
}

#[test]
fn errors_carry_no_text() {
    for error in KORA_ERRORS {
        assert_clean(&format!("{error:?} {error}"));
    }
    for category in REFUSALS {
        for failure in [
            OpenFailure::Refused {
                category,
                rolled_back: false,
            },
            OpenFailure::Refused {
                category,
                rolled_back: true,
            },
            OpenFailure::CreationFailed { category },
            OpenFailure::MaintenanceFailed { category },
        ] {
            assert_clean(&format!("{failure:?} {failure} {category:?}"));
        }
    }
}

#[test]
fn launch_values_carry_no_ids_or_names() {
    let names = vec![hex(&ID), CONTENT.to_string(), PATH.to_string()];
    let facts = LaunchFacts {
        pointer: PointerRead {
            kind: PointerKind::Created,
            library_id: Some(ID.to_vec()),
            started_again: true,
        },
        libraries_entries: LibrariesEntries::Names {
            names: names.clone(),
        },
        folder_entries: FolderEntries::Names { names },
        protection: Protection::Held,
        key: KeyFact::Found,
    };
    let step = plan_launch(facts.clone()).expect("plan");
    assert_clean(&format!("{facts:?} {step:?}"));
}

#[test]
fn a_failed_open_reports_no_path() {
    let missing = std::env::temp_dir().join("kora-sentinel-path-missing");
    let failure =
        kora_ffi::library::Library::open(missing.to_string_lossy().into_owned(), KEY.to_vec())
            .map(drop)
            .unwrap_err();
    assert_clean(&format!("{failure:?} {failure}"));
}
