//! Sync record envelope (FR-021, contracts/sync-record.md "Record").

use kora_trust_lab::envelope::{self, HEADER_LEN, Kind, MAX_BUCKET, MIN_BUCKET, TAG_LEN};
use kora_trust_lab::{LabError, SecretKey};

const NAME: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
const OTHER: &str = "0b5a2c1e-3d4f-4a6b-8c7d-9e0f1a2b3c4d";

fn key() -> SecretKey {
    SecretKey::from_bytes([7; 32])
}

fn seal(content: &[u8]) -> Vec<u8> {
    envelope::seal(&key(), 3, NAME, Kind::ChangeBatch, content).unwrap()
}

fn open(payload: &[u8]) -> Result<Vec<u8>, LabError> {
    envelope::open(&key(), 3, NAME, Kind::ChangeBatch, payload).map(|plain| plain.to_vec())
}

#[test]
fn envelope_round_trip() {
    for content in [&b""[..], b"one change", &[0xFF; 5000]] {
        assert_eq!(open(&seal(content)).unwrap(), content);
    }
}

#[test]
fn envelope_layout_and_header() {
    let payload = seal(b"x");
    assert_eq!(payload[0], envelope::FORMAT);
    assert_eq!(&payload[1..5], &3_u32.to_be_bytes());
    assert_eq!(envelope::rk_version(&payload).unwrap(), 3);
    assert_eq!(payload.len(), HEADER_LEN + MIN_BUCKET + TAG_LEN);
}

#[test]
fn envelope_padding_buckets() {
    let cases = [
        (0, MIN_BUCKET),
        (MIN_BUCKET - 4, MIN_BUCKET),
        (MIN_BUCKET - 3, 2 * MIN_BUCKET),
        (4096 - 4, 4096),
        (4096 - 3, 8192),
        (MAX_BUCKET - 4, MAX_BUCKET),
    ];
    for (len, bucket) in cases {
        assert_eq!(envelope::bucket_for(len), Ok(bucket), "{len}");
        let payload = seal(&vec![1; len]);
        assert_eq!(payload.len(), HEADER_LEN + bucket + TAG_LEN, "{len}");
        assert_eq!(open(&payload).unwrap().len(), len);
    }
}

#[test]
fn envelope_too_large_is_rejected() {
    assert_eq!(
        envelope::bucket_for(MAX_BUCKET - 3),
        Err(LabError::RecordTooLarge)
    );
    let result = envelope::seal(&key(), 1, NAME, Kind::Snapshot, &vec![0; MAX_BUCKET]);
    assert_eq!(result, Err(LabError::RecordTooLarge));
}

#[test]
fn envelope_tampering_is_rejected() {
    let payload = seal(b"progress");
    let regions = [
        ("format", 0),
        ("rk_version", 2),
        ("nonce", 10),
        ("ciphertext", HEADER_LEN + 3),
        ("tag", payload.len() - 1),
    ];
    for (name, index) in regions {
        let mut tampered = payload.clone();
        tampered[index] ^= 0x01;
        assert!(open(&tampered).is_err(), "{name}");
    }
}

#[test]
fn envelope_swapped_record_is_rejected() {
    let payload = seal(b"queue");
    let other_name = envelope::open(&key(), 3, OTHER, Kind::ChangeBatch, &payload);
    let other_kind = envelope::open(&key(), 3, NAME, Kind::Snapshot, &payload);
    let wrong_key = envelope::open(
        &SecretKey::from_bytes([8; 32]),
        3,
        NAME,
        Kind::ChangeBatch,
        &payload,
    );
    for result in [
        other_name.map(|_| ()),
        other_kind.map(|_| ()),
        wrong_key.map(|_| ()),
    ] {
        assert_eq!(result, Err(LabError::RecordInvalid));
    }
}

#[test]
fn envelope_truncation_is_rejected() {
    let payload = seal(b"played");
    for len in [0, 1, 4, HEADER_LEN, HEADER_LEN + TAG_LEN, payload.len() - 1] {
        assert!(open(&payload[..len]).is_err(), "{len}");
    }
}

#[test]
fn envelope_unknown_format_is_rejected() {
    let mut payload = seal(b"x");
    payload[0] = 2;
    assert_eq!(open(&payload), Err(LabError::UnknownFormat));
}

#[test]
fn envelope_rollback_is_rejected() {
    let old = envelope::seal(&key(), 2, NAME, Kind::ChangeBatch, b"x").unwrap();
    let result = envelope::open(&key(), 3, NAME, Kind::ChangeBatch, &old);
    assert_eq!(result.map(|_| ()), Err(LabError::RolledBack));
    let current = envelope::open(&key(), 2, NAME, Kind::ChangeBatch, &old);
    assert!(current.is_ok());
}

#[test]
fn envelope_invalid_record_name_is_rejected() {
    for name in [
        "",
        "not-a-uuid",
        "6F9619FF8B86D011B42D00C04FC964FF0000",
        "6F9619FF-8B86-D011-B42D-00C04FC964FG",
    ] {
        let result = envelope::seal(&key(), 1, name, Kind::ChangeBatch, b"x");
        assert_eq!(result, Err(LabError::RecordNameInvalid), "{name}");
    }
}

#[test]
fn envelope_length_outside_bucket_is_rejected() {
    // A correctly authenticated plaintext whose length field claims more than
    // its bucket holds, or nonzero padding, must still be refused.
    let nonce = [9; 24];
    for plaintext in [
        {
            let mut p = vec![0; MIN_BUCKET];
            p[..4].copy_from_slice(&(MIN_BUCKET as u32).to_be_bytes());
            p
        },
        {
            let mut p = vec![0; MIN_BUCKET];
            p[MIN_BUCKET - 1] = 1;
            p
        },
        vec![0; MIN_BUCKET + 1],
    ] {
        let payload =
            envelope::seal_raw_for_vectors(&key(), 3, NAME, Kind::ChangeBatch, &plaintext, nonce);
        assert_eq!(open(&payload), Err(LabError::RecordInvalid));
    }
}

#[test]
fn envelope_nonces_are_random() {
    let a = seal(b"same");
    let b = seal(b"same");
    assert_ne!(a[5..HEADER_LEN], b[5..HEADER_LEN]);
}
