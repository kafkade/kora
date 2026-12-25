//! The UniFFI surface fails with text-free errors (ADR-010).

use kora_trust_lab::LabError;
use kora_trust_lab::exports::{LabVault, vault_state};
use kora_trust_lab::vault::VaultState;

mod common;
use common::tempfile_dir;

#[test]
fn exports_errors_carry_no_key_bytes() {
    let dir = tempfile_dir();
    let path = dir.path().join("vault.db").display().to_string();
    let key = vec![0xAB; 32];
    let missing = LabVault::open(path.clone(), key.clone()).err().unwrap();
    assert_eq!(missing, LabError::VaultAbsent);
    let short = LabVault::create(path.clone(), vec![0xAB; 31])
        .err()
        .unwrap();
    assert_eq!(short, LabError::KeyInvalid);
    for error in [missing, short] {
        let shown = format!("{error} {error:?}").to_lowercase();
        assert!(!shown.contains("abab"), "{shown}");
        assert!(!shown.contains("171"), "{shown}");
    }
    let vault = LabVault::create(path.clone(), key.clone()).unwrap();
    vault.close().unwrap();
    assert_eq!(vault.close().err(), Some(LabError::VaultUnavailable));
    assert_eq!(
        vault_state(path.clone(), Some(vec![0xCD; 32])).unwrap(),
        VaultState::Unavailable
    );
    assert_eq!(vault_state(path, None).unwrap(), VaultState::Locked);
}

#[test]
fn exports_key_operations_round_trip() {
    use kora_trust_lab::envelope::Kind;
    use kora_trust_lab::exports::{
        LabKeyRing, LabRegistry, create_recovery_key, generate_device_id, unwrap_root_key,
    };
    const RECORD: &str = "0B5A2C1E-3D4F-4A6B-8C7D-9E0F1A2B3C4D";
    let ring = LabKeyRing::new_root().unwrap();
    let sealed = ring
        .seal(RECORD.into(), Kind::Snapshot, b"snapshot".to_vec())
        .unwrap();
    let recovery = create_recovery_key().unwrap();
    let registry = LabRegistry::new();
    let mac = generate_device_id().unwrap();
    registry
        .register(mac.clone(), "Mac (synthetic)".into(), 1)
        .unwrap();
    let removal = registry
        .remove(
            mac,
            2,
            ring.clone(),
            Some(recovery.recipient.clone()),
            RECORD.into(),
        )
        .unwrap();
    assert_eq!(removal.new_rk_version, 2);
    let recovered = unwrap_root_key(
        recovery.identity,
        RECORD.into(),
        2,
        removal.envelope.unwrap(),
    )
    .unwrap();
    assert_eq!(recovered.key, ring.root_key(2).unwrap());
    let fresh = LabKeyRing::empty();
    fresh.accept_root(1, ring.root_key(1).unwrap()).unwrap();
    assert_eq!(
        fresh.open(RECORD.into(), Kind::Snapshot, sealed).unwrap(),
        b"snapshot"
    );
    assert_eq!(
        unwrap_root_key("AGE-SECRET-KEY-PQ-1X".into(), RECORD.into(), 0, vec![1; 64]).err(),
        Some(LabError::KeyInvalid)
    );
}
