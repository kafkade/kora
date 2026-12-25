//! Keys, rotation, recovery and device removal (FR-008, FR-010, FR-012,
//! FR-014; contracts/key-lifecycle.md).

use kora_trust_lab::envelope::Kind;
use kora_trust_lab::keys::{
    self, DeviceState, KeyRing, Purpose, RecoveryKey, Registry, RemovalNotice,
};
use kora_trust_lab::{LabError, SecretKey};

const RECORD: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
const ENVELOPE_RECORD: &str = "0B5A2C1E-3D4F-4A6B-8C7D-9E0F1A2B3C4D";
const GOLDEN: &str = include_str!("vectors/golden.txt");

fn golden_field(name: &str) -> String {
    let section = GOLDEN.split("[derive]").nth(1).unwrap();
    let line = section
        .lines()
        .find(|l| l.starts_with(&format!("{name} = ")))
        .unwrap();
    line.split(" = ").nth(1).unwrap().to_owned()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn keys_derivations() {
    let root = SecretKey::from_bytes([0x42; 32]);
    let sync = keys::derive(&root, Purpose::Sync);
    let backup = keys::derive(&root, Purpose::Backup);
    assert_ne!(sync, backup);
    assert_ne!(sync, root);
    assert_eq!(hex(sync.expose()), golden_field("sync"));
    assert_eq!(hex(backup.expose()), golden_field("backup"));
    assert_ne!(
        SecretKey::generate().unwrap(),
        SecretKey::generate().unwrap()
    );
    assert_eq!(format!("{root:?}"), "SecretKey(..)");
}

#[test]
fn keys_rotation_keeps_old_versions_readable() {
    let mut ring = KeyRing::new_root().unwrap();
    assert_eq!(ring.current_version(), 1);
    let old = ring
        .seal(RECORD, Kind::ChangeBatch, b"change under v1")
        .unwrap();
    ring.rotate().unwrap();
    assert_eq!(ring.current_version(), 2);
    assert_eq!(ring.pinned_rk_version(), 2);
    assert_eq!(
        &ring.open(RECORD, Kind::ChangeBatch, &old).unwrap()[..],
        b"change under v1"
    );
    let new = ring
        .seal(RECORD, Kind::ChangeBatch, b"change under v2")
        .unwrap();
    assert_eq!(kora_trust_lab::envelope::rk_version(&new).unwrap(), 2);
    // A device that only holds v1 can't read data written after rotation.
    let mut stale = KeyRing::empty();
    stale.accept_root(1, ring.root(1).unwrap().clone()).unwrap();
    assert_eq!(
        stale.open(RECORD, Kind::ChangeBatch, &new).err(),
        Some(LabError::KeyInvalid)
    );
}

#[test]
fn keys_recovery_envelope() {
    let mut ring = KeyRing::new_root().unwrap();
    let recovery = RecoveryKey::generate();
    let shown = recovery.identity_for_display();
    assert!(
        shown.starts_with("AGE-SECRET-KEY-PQ-1"),
        "post-quantum identity"
    );
    assert!(
        recovery.recipient().starts_with("age1pq1"),
        "post-quantum recipient"
    );
    let recipient = recovery.recipient();
    let envelope = keys::wrap_root(&recipient, ENVELOPE_RECORD, 1, ring.root(1).unwrap()).unwrap();
    // Rotation rewraps with only the recipient: no identity needed.
    ring.rotate().unwrap();
    let rewrapped = keys::wrap_root(&recipient, ENVELOPE_RECORD, 2, ring.root(2).unwrap()).unwrap();
    // A new device with only the recovery key and the records recovers v2.
    let identity = RecoveryKey::parse(&shown).unwrap();
    let (version, root) = keys::unwrap_root(&identity, ENVELOPE_RECORD, 2, &rewrapped).unwrap();
    assert_eq!(version, 2);
    assert_eq!(&root, ring.root(2).unwrap());
    // The older envelope is refused once version 2 is pinned (rollback).
    assert_eq!(
        keys::unwrap_root(&identity, ENVELOPE_RECORD, 2, &envelope).err(),
        Some(LabError::RolledBack)
    );
    assert_eq!(
        keys::unwrap_root(&identity, ENVELOPE_RECORD, 0, &envelope)
            .unwrap()
            .0,
        1
    );
    // The hybrid stanza (a 1,120-byte encapsulation) fits the 2 KiB bucket.
    let padded =
        envelope.len() - kora_trust_lab::envelope::HEADER_LEN - kora_trust_lab::envelope::TAG_LEN;
    println!(
        "recovery envelope: {} bytes, {padded}-byte bucket",
        envelope.len()
    );
    assert_eq!(padded, 2048);
}

#[test]
fn keys_wrong_recovery_key() {
    let ring = KeyRing::new_root().unwrap();
    let recipient = RecoveryKey::generate().recipient();
    let envelope = keys::wrap_root(&recipient, ENVELOPE_RECORD, 1, ring.root(1).unwrap()).unwrap();
    let other = RecoveryKey::generate();
    assert_eq!(
        keys::unwrap_root(&other, ENVELOPE_RECORD, 0, &envelope).err(),
        Some(LabError::RecoveryKeyWrong)
    );
    assert!(RecoveryKey::parse("AGE-SECRET-KEY-PQ-1NOTAKEY").is_err());
    // A classic X25519 identity is not a kora recovery key (plan Revisions 4).
    #[allow(deprecated)]
    let classic = age::x25519::Identity::generate();
    let classic = age::secrecy::ExposeSecret::expose_secret(&classic.to_string()).to_owned();
    assert!(classic.starts_with("AGE-SECRET-KEY-1"));
    assert_eq!(
        RecoveryKey::parse(&classic).err(),
        Some(LabError::KeyInvalid)
    );
    assert!(RecoveryKey::parse("").is_err());
}

#[test]
fn keys_rollback_refused() {
    let mut ring = KeyRing::new_root().unwrap();
    let v1 = ring.root(1).unwrap().clone();
    let registry_v1 = ring
        .seal(RECORD, Kind::DeviceRegistry, b"registry v1")
        .unwrap();
    ring.rotate().unwrap();
    // iCloud serving the older root key, or an older registry, is refused.
    assert_eq!(ring.accept_root(1, v1).err(), Some(LabError::RolledBack));
    assert_eq!(
        ring.open(RECORD, Kind::DeviceRegistry, &registry_v1).err(),
        Some(LabError::RolledBack)
    );
    // Data records under v1 stay readable (FR-010).
    let change_v1 = {
        let mut old = KeyRing::empty();
        old.accept_root(1, ring.root(1).unwrap().clone()).unwrap();
        old.seal(RECORD, Kind::ChangeBatch, b"old change").unwrap()
    };
    assert!(ring.open(RECORD, Kind::ChangeBatch, &change_v1).is_ok());
}

#[test]
fn keys_removal_rotates() {
    let mut ring = KeyRing::new_root().unwrap();
    let recovery = RecoveryKey::generate();
    let mut registry = Registry::default();
    let phone = [1; 16];
    let mac = [2; 16];
    registry.register(phone, "iPhone (synthetic)", 1).unwrap();
    registry.register(mac, "Mac (synthetic)", 2).unwrap();
    let removal = registry
        .remove(
            mac,
            3,
            &mut ring,
            Some(&recovery.recipient()),
            ENVELOPE_RECORD,
        )
        .unwrap();
    assert_eq!(removal.new_rk_version, 2);
    assert_eq!(ring.current_version(), 2);
    assert_eq!(removal.notice, RemovalNotice::AlsoRemoveFromAppleAccount);
    let envelope = removal.envelope.expect("rewritten envelope");
    assert_eq!(
        keys::unwrap_root(&recovery, ENVELOPE_RECORD, 2, &envelope)
            .unwrap()
            .0,
        2
    );
    assert_eq!(registry.device(mac).unwrap().state, DeviceState::Removed);
    assert_eq!(registry.device(mac).unwrap().removed_at_clock, Some(3));
    // Removal is final for that ID.
    assert_eq!(
        registry.register(mac, "Mac (synthetic)", 4).err(),
        Some(LabError::DeviceUnknown)
    );
    assert_eq!(
        registry
            .remove(mac, 5, &mut ring, None, ENVELOPE_RECORD)
            .err(),
        Some(LabError::DeviceUnknown)
    );
    assert_eq!(registry.authorized().len(), 1);
}
