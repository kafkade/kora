//! Encrypted vault semantics (FR-005 to FR-007, data-model.md `Vault`).

use std::fs;
use std::path::{Path, PathBuf};

use kora_trust_lab::scan::{parse_sentinels, scan_tree};
use kora_trust_lab::vault::{self, Vault, VaultState, check_cipher};
use kora_trust_lab::{LabError, SecretKey};
use sha2::{Digest, Sha256};

mod common;
use common::{TempDir, tempfile_dir};

const SENTINELS: &str = include_str!("../../../specs/003-trust-design/sentinels.txt");

fn key() -> SecretKey {
    SecretKey::from_bytes([0x11; 32])
}

fn setup() -> (TempDir, PathBuf) {
    let dir = tempfile_dir();
    let path = dir.path().join("vault.db");
    (dir, path)
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn digest(dir: &Path) -> Vec<(String, Vec<u8>)> {
    listing(dir)
        .into_iter()
        .map(|name| {
            let bytes = fs::read(dir.join(&name)).unwrap();
            (name, Sha256::digest(&bytes).to_vec())
        })
        .collect()
}

fn created(path: &Path) {
    let mut vault = Vault::create(path, &key()).unwrap();
    vault
        .write_sentinel_session(&parse_sentinels(SENTINELS))
        .unwrap();
    vault.close().unwrap();
}

#[test]
fn vault_create_is_explicit() {
    let (dir, path) = setup();
    assert_eq!(
        Vault::open(&path, &key()).err(),
        Some(LabError::VaultAbsent)
    );
    assert_eq!(vault::state(&path, Some(&key())), VaultState::Absent);
    assert!(listing(dir.path()).is_empty(), "open created a file");
    created(&path);
    assert_eq!(
        Vault::create(&path, &key()).err(),
        Some(LabError::VaultExists)
    );
    let vault = Vault::open(&path, &key()).unwrap();
    assert_eq!(vault.format_version().unwrap(), vault::FORMAT_VERSION);
    assert_eq!(vault::state(&path, Some(&key())), VaultState::Open);
}

#[test]
fn vault_missing_or_wrong_key_never_creates() {
    let (dir, path) = setup();
    created(&path);
    let before = digest(dir.path());
    assert_eq!(vault::state(&path, None), VaultState::Locked);
    let wrong = SecretKey::from_bytes([0x22; 32]);
    assert_eq!(
        Vault::open(&path, &wrong).err(),
        Some(LabError::VaultUnavailable)
    );
    assert_eq!(vault::state(&path, Some(&wrong)), VaultState::Unavailable);
    assert_eq!(
        Vault::create(&path, &wrong).err(),
        Some(LabError::VaultExists)
    );
    assert_eq!(
        digest(dir.path()),
        before,
        "ciphertext or file list changed"
    );
}

#[test]
fn vault_refuses_plain_sqlite() {
    let (dir, path) = setup();
    created(&path);
    // Replace the vault with a plain SQLite database (no key) at the same path,
    // keeping the key check: opening must refuse it, not read or encrypt it.
    fs::remove_file(&path).unwrap();
    let plain = rusqlite::Connection::open(&path).unwrap();
    plain
        .execute_batch("CREATE TABLE t(x); INSERT INTO t VALUES ('plaintext');")
        .unwrap();
    drop(plain);
    let before = digest(dir.path());
    assert_eq!(
        Vault::open(&path, &key()).err(),
        Some(LabError::VaultDamaged)
    );
    assert_eq!(digest(dir.path()), before);
}

#[test]
fn vault_refuses_unless_sqlcipher_is_active() {
    let expected = if cfg!(target_vendor = "apple") {
        "commoncrypto"
    } else {
        "openssl"
    };
    assert_eq!(
        check_cipher(Some("4.22.0 community"), Some(expected)),
        Ok(())
    );
    for (version, provider) in [
        (None, Some(expected)),
        (Some(""), Some(expected)),
        (Some("4.22.0 community"), None),
        (Some("4.22.0 community"), Some("libtomcrypt")),
    ] {
        assert_eq!(
            check_cipher(version, provider),
            Err(LabError::VaultNotEncrypted),
            "{version:?} {provider:?}"
        );
    }
}

#[test]
fn vault_damaged_is_preserved() {
    type Damage = fn(&Path);
    let cases: [(&str, Damage); 4] = [
        ("truncated mid-page", |p| {
            let bytes = fs::read(p).unwrap();
            fs::write(p, &bytes[..bytes.len() - 1000]).unwrap();
        }),
        ("truncated to one page", |p| {
            let bytes = fs::read(p).unwrap();
            fs::write(p, &bytes[..4096]).unwrap();
        }),
        ("flipped page bytes", |p| {
            let mut bytes = fs::read(p).unwrap();
            let index = bytes.len() - 2048;
            bytes[index] ^= 0xFF;
            fs::write(p, bytes).unwrap();
        }),
        ("flipped header", |p| {
            let mut bytes = fs::read(p).unwrap();
            bytes[100] ^= 0xFF;
            fs::write(p, bytes).unwrap();
        }),
    ];
    for (name, damage) in cases {
        let (dir, path) = setup();
        created(&path);
        damage(&path);
        let before = digest(dir.path());
        assert_eq!(
            Vault::open(&path, &key()).err(),
            Some(LabError::VaultDamaged),
            "{name}"
        );
        assert_eq!(
            vault::state(&path, Some(&key())),
            VaultState::Damaged,
            "{name}"
        );
        assert_eq!(
            Vault::create(&path, &key()).err(),
            Some(LabError::VaultExists),
            "{name}"
        );
        assert_eq!(
            digest(dir.path()),
            before,
            "{name}: damaged vault was modified"
        );
    }
}

#[test]
fn vault_no_temp_files() {
    let (dir, path) = setup();
    let mut vault = Vault::create(&path, &key()).unwrap();
    assert_eq!(vault.temp_store().unwrap(), 2, "temp_store must be MEMORY");
    vault.write_bulk(5_000).unwrap();
    vault.sort_everything().unwrap();
    vault.abandoned_transaction().unwrap();
    let allowed = [
        "vault.db",
        "vault.db-shm",
        "vault.db-wal",
        "vault.db.keycheck",
    ];
    for name in listing(dir.path()) {
        assert!(allowed.contains(&name.as_str()), "unexpected file {name}");
    }
    vault.close().unwrap();
    assert_eq!(listing(dir.path()), ["vault.db", "vault.db.keycheck"]);
}

#[test]
fn vault_files_hold_no_sentinel() {
    let (dir, path) = setup();
    let sentinels = parse_sentinels(SENTINELS);
    // A closed vault, then one left mid-transaction as a crash would leave it.
    created(&path);
    let vault = Vault::open(&path, &key()).unwrap();
    vault.simulate_crash(&sentinels).unwrap();
    assert!(
        listing(dir.path()).iter().any(|n| n.ends_with("-wal")),
        "crash left no WAL"
    );
    assert_eq!(scan_tree(dir.path(), &sentinels).unwrap(), vec![]);
    // The crash rolled back; the committed session is intact.
    let vault = Vault::open(&path, &key()).unwrap();
    assert_eq!(vault.sentinel_rows().unwrap(), sentinels.len());
    drop(vault);
    assert_eq!(scan_tree(dir.path(), &sentinels).unwrap(), vec![]);
    // Control: the same scan does see a sentinel in a plain SQLite file.
    let control = tempfile_dir();
    let plain = rusqlite::Connection::open(control.path().join("plain.db")).unwrap();
    plain.execute("CREATE TABLE t(x)", []).unwrap();
    plain
        .execute("INSERT INTO t VALUES (?1)", [&sentinels[0]])
        .unwrap();
    drop(plain);
    assert_eq!(scan_tree(control.path(), &sentinels).unwrap().len(), 1);
}

#[test]
fn vault_unknown_format_fails_closed() {
    let (dir, path) = setup();
    let vault = Vault::create(&path, &key()).unwrap();
    vault
        .set_format_version_for_tests(vault::FORMAT_VERSION + 1)
        .unwrap();
    vault.close().unwrap();
    let before = digest(dir.path());
    assert_eq!(
        Vault::open(&path, &key()).err(),
        Some(LabError::UnknownFormat)
    );
    assert_eq!(digest(dir.path()), before);
}

#[test]
fn vault_wipe_removes_only_local_files() {
    let (dir, path) = setup();
    created(&path);
    let report = vault::wipe(&path).unwrap();
    assert!(report.local_removed && !report.cloud_deleted);
    assert!(listing(dir.path()).is_empty());
    assert_eq!(vault::state(&path, Some(&key())), VaultState::Absent);
}
