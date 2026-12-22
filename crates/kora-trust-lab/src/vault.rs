//! The prototype encrypted vault (research R1, data-model.md `Vault`).
//!
//! SQLCipher through `rusqlite`, keyed with a raw 256-bit key. It fails
//! closed:
//!
//! - **Never creates on open.** [`Vault::create`] is the only way to make a
//!   vault, and it refuses if one exists.
//! - **Refuses unless encryption is active.** Plain SQLite ignores
//!   `PRAGMA key`, so every connection checks `cipher_version` and the
//!   expected `cipher_provider` before reading.
//! - **Never modifies a vault it can't open.** The checks run on a read-only
//!   connection; a read-write one is opened only after they pass.
//!
//! SQLCipher reports a wrong key and a damaged first page with the same error,
//! so a small key-check file (`<vault>.keycheck`) tells them apart: an AEAD
//! tag under a key derived from the vault key, never a usable key (FR-008).
//! With the right key, any decryption or integrity failure means `damaged`.

use std::fs;
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rusqlite::{Connection, ErrorCode, OpenFlags, params};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::{LabError, SecretKey, random_bytes, random_id};

/// The prototype format (data-model.md `Vault.format_version`).
pub const FORMAT_VERSION: i64 = 1;

const EXPECTED_PROVIDER: &str = if cfg!(target_vendor = "apple") {
    "commoncrypto"
} else {
    "openssl"
};
const KEYCHECK_FORMAT: u8 = 1;
const KEYCHECK_INFO: &[u8] = b"kora/vault-check/v1";
const KEYCHECK_MESSAGE: &[u8] = b"kora vault key check";

/// The vault's state machine (data-model.md `Vault`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum VaultState {
    /// No vault file exists.
    Absent,
    Open,
    /// A vault exists and no key was supplied.
    Locked,
    /// The key is missing or wrong; the ciphertext is untouched.
    Unavailable,
    /// Integrity failure; preserved, read-only.
    Damaged,
}

/// What a local wipe did. It never deletes cloud data (deletion matrix).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct WipeReport {
    pub local_removed: bool,
    pub cloud_deleted: bool,
}

/// Checks that SQLCipher is active with the expected crypto provider.
pub fn check_cipher(version: Option<&str>, provider: Option<&str>) -> Result<(), LabError> {
    match (version, provider) {
        (Some(version), Some(provider))
            if !version.trim().is_empty() && provider == EXPECTED_PROVIDER =>
        {
            Ok(())
        }
        _ => Err(LabError::VaultNotEncrypted),
    }
}

/// The vault's state for `key`, without modifying anything.
pub fn state(path: &Path, key: Option<&SecretKey>) -> VaultState {
    if !path.exists() {
        return VaultState::Absent;
    }
    let Some(key) = key else {
        return VaultState::Locked;
    };
    match probe(path, key) {
        Ok(()) => VaultState::Open,
        Err(LabError::VaultDamaged | LabError::VaultNotEncrypted) => VaultState::Damaged,
        Err(_) => VaultState::Unavailable,
    }
}

/// Removes this device's vault files. Cloud data is untouched, and the report
/// says so (deletion matrix: a local wipe never claims cloud deletion).
pub fn wipe(path: &Path) -> Result<WipeReport, LabError> {
    for file in related_files(path) {
        match fs::remove_file(&file) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(LabError::Io),
        }
    }
    Ok(WipeReport {
        local_removed: true,
        cloud_deleted: false,
    })
}

fn related_files(path: &Path) -> Vec<PathBuf> {
    ["", "-wal", "-shm", "-journal", ".keycheck"]
        .iter()
        .map(|suffix| sibling(path, suffix))
        .collect()
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

pub struct Vault {
    conn: Connection,
}

impl Vault {
    /// Creates a new vault. Refuses if a vault or its key check exists.
    pub fn create(path: &Path, key: &SecretKey) -> Result<Vault, LabError> {
        if path.exists() || sibling(path, ".keycheck").exists() {
            return Err(LabError::VaultExists);
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE;
        let conn = keyed(path, key, flags)?;
        configure(&conn)?;
        let vault_id = random_id()?;
        let device_id = random_id()?;
        conn.execute_batch(
            "CREATE TABLE meta(name TEXT PRIMARY KEY, value BLOB NOT NULL) WITHOUT ROWID;
             CREATE TABLE session(id INTEGER PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE bulk(id INTEGER PRIMARY KEY, a BLOB NOT NULL, b TEXT NOT NULL);
             CREATE TABLE audio(file_name TEXT PRIMARY KEY, episode_id BLOB NOT NULL) WITHOUT ROWID;
             CREATE TABLE ticks(id INTEGER PRIMARY KEY, at_ms INTEGER NOT NULL, saved INTEGER NOT NULL);",
        )
        .map_err(io)?;
        let meta: [(&str, rusqlite::types::Value); 8] = [
            ("format_version", FORMAT_VERSION.into()),
            ("vault_id", vault_id.to_vec().into()),
            ("device_id", device_id.to_vec().into()),
            ("clock", 0_i64.into()),
            ("rk_version", 0_i64.into()),
            ("pinned_rk_version", 0_i64.into()),
            ("pinned_envelope_version", 0_i64.into()),
            ("horizon", 0_i64.into()),
        ];
        for (name, value) in meta {
            conn.execute(
                "INSERT INTO meta(name, value) VALUES (?1, ?2)",
                params![name, value],
            )
            .map_err(io)?;
        }
        write_keycheck(path, key)?;
        Ok(Vault { conn })
    }

    /// Opens an existing vault. Never creates one, never modifies one that
    /// fails a check.
    pub fn open(path: &Path, key: &SecretKey) -> Result<Vault, LabError> {
        probe(path, key)?;
        let conn = keyed(path, key, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        configure(&conn)?;
        Ok(Vault { conn })
    }

    pub fn close(self) -> Result<(), LabError> {
        self.conn.close().map_err(|_| LabError::Io)
    }

    pub fn format_version(&self) -> Result<i64, LabError> {
        meta_i64(&self.conn, "format_version")
    }

    pub fn meta_i64(&self, name: &str) -> Result<i64, LabError> {
        meta_i64(&self.conn, name)
    }

    pub fn set_meta_i64(&self, name: &str, value: i64) -> Result<(), LabError> {
        let changed = self
            .conn
            .execute(
                "UPDATE meta SET value = ?2 WHERE name = ?1",
                params![name, value],
            )
            .map_err(io)?;
        if changed == 1 {
            Ok(())
        } else {
            Err(LabError::Io)
        }
    }

    #[doc(hidden)]
    pub fn set_format_version_for_tests(&self, version: i64) -> Result<(), LabError> {
        self.set_meta_i64("format_version", version)
    }

    /// `PRAGMA temp_store`: 2 means MEMORY, so no temporary files.
    pub fn temp_store(&self) -> Result<i64, LabError> {
        self.conn
            .pragma_query_value(None, "temp_store", |row| row.get(0))
            .map_err(io)
    }

    /// Turns SQLCipher's memory wiping on or off, for the timing experiment.
    pub fn set_memory_security(&self, on: bool) -> Result<(), LabError> {
        let value = if on { "ON" } else { "OFF" };
        self.conn
            .execute_batch(&format!("PRAGMA cipher_memory_security = {value};"))
            .map_err(io)
    }

    /// Stores every sentinel in one committed transaction (SC-002).
    pub fn write_sentinel_session(&mut self, sentinels: &[String]) -> Result<(), LabError> {
        let tx = self.conn.transaction().map_err(io)?;
        for sentinel in sentinels {
            tx.execute("INSERT INTO session(value) VALUES (?1)", [sentinel])
                .map_err(io)?;
        }
        tx.commit().map_err(io)
    }

    pub fn sentinel_rows(&self) -> Result<usize, LabError> {
        let count: i64 = self
            .conn
            .query_row("SELECT count(*) FROM session", [], |row| row.get(0))
            .map_err(io)?;
        usize::try_from(count).map_err(|_| LabError::Io)
    }

    /// Writes sentinels and enough data to spill into the WAL, then abandons
    /// the connection mid-transaction without rolling back or closing, as a
    /// crash would. The harness exits the process right after.
    pub fn simulate_crash(self, sentinels: &[String]) -> Result<(), LabError> {
        let conn = self.conn;
        conn.execute_batch("BEGIN IMMEDIATE").map_err(io)?;
        for sentinel in sentinels {
            conn.execute("INSERT INTO session(value) VALUES (?1)", [sentinel])
                .map_err(io)?;
        }
        insert_bulk(
            &conn,
            4_000,
            sentinels.first().map(String::as_str).unwrap_or(""),
        )?;
        std::mem::forget(conn);
        Ok(())
    }

    /// Inserts `rows` rows of filler, committed.
    pub fn write_bulk(&mut self, rows: usize) -> Result<(), LabError> {
        let tx = self.conn.transaction().map_err(io)?;
        insert_bulk(&tx, rows, "")?;
        tx.commit().map_err(io)
    }

    /// A query whose sort exceeds the page cache, which would use a temporary
    /// file if temporary storage weren't in memory.
    pub fn sort_everything(&self) -> Result<usize, LabError> {
        let mut statement = self
            .conn
            .prepare("SELECT a, b FROM bulk ORDER BY b DESC, a")
            .map_err(io)?;
        let rows = statement.query_map([], |_| Ok(())).map_err(io)?;
        Ok(rows.count())
    }

    /// A transaction with a statement journal, rolled back.
    pub fn abandoned_transaction(&mut self) -> Result<(), LabError> {
        let tx = self.conn.transaction().map_err(io)?;
        tx.execute("UPDATE bulk SET b = b || 'x'", []).map_err(io)?;
        let _ = tx.execute("INSERT INTO bulk(id, a, b) SELECT id, a, b FROM bulk", []);
        tx.rollback().map_err(io)
    }

    /// Records one locked-playback save (FR-009).
    pub fn record_tick(&self, at_ms: i64) -> Result<(), LabError> {
        self.conn
            .execute("INSERT INTO ticks(at_ms, saved) VALUES (?1, 1)", [at_ms])
            .map_err(io)?;
        Ok(())
    }

    /// Maps an opaque audio file name to its episode (ADR-008: the mapping
    /// lives only in the vault).
    pub fn add_audio(&self, file_name: &str, episode_id: [u8; 16]) -> Result<(), LabError> {
        self.conn
            .execute(
                "INSERT INTO audio(file_name, episode_id) VALUES (?1, ?2)",
                params![file_name, episode_id.to_vec()],
            )
            .map_err(io)?;
        Ok(())
    }

    pub fn audio_entries(&self) -> Result<Vec<String>, LabError> {
        let mut statement = self
            .conn
            .prepare("SELECT file_name FROM audio ORDER BY file_name")
            .map_err(io)?;
        let names = statement.query_map([], |row| row.get(0)).map_err(io)?;
        names.collect::<Result<_, _>>().map_err(io)
    }

    /// Deletes downloaded audio files and their mapping entries. A file
    /// already gone counts as removed; one that can't be removed keeps its
    /// mapping and is listed, so the deletion can be retried.
    pub fn delete_audio(
        &self,
        directory: &Path,
        file_names: &[String],
    ) -> Result<AudioDeletion, LabError> {
        let mut result = AudioDeletion {
            removed: 0,
            failed: Vec::new(),
        };
        for name in file_names {
            if name.contains(['/', '\\']) || name == ".." || name == "." {
                result.failed.push(name.clone());
                continue;
            }
            match fs::remove_file(directory.join(name)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    result.failed.push(name.clone());
                    continue;
                }
            }
            self.conn
                .execute("DELETE FROM audio WHERE file_name = ?1", [name])
                .map_err(io)?;
            result.removed += 1;
        }
        Ok(result)
    }
}

/// What a downloaded-audio deletion did (deletion matrix).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AudioDeletion {
    pub removed: u32,
    pub failed: Vec<String>,
}

fn insert_bulk(conn: &Connection, rows: usize, marker: &str) -> Result<(), LabError> {
    let mut statement = conn
        .prepare("INSERT INTO bulk(a, b) VALUES (?1, ?2)")
        .map_err(io)?;
    for row in 0..rows {
        let blob = vec![(row % 251) as u8; 200];
        statement
            .execute(params![blob, format!("{marker}{row:08}")])
            .map_err(io)?;
    }
    Ok(())
}

/// All of open's checks, on a read-only connection. A read-only connection
/// to a WAL database creates empty `-wal` and `-shm` files it can't remove;
/// those it created are removed afterwards, so a failed open leaves the
/// directory as it was.
fn probe(path: &Path, key: &SecretKey) -> Result<(), LabError> {
    let side = [sibling(path, "-wal"), sibling(path, "-shm")];
    let existed: Vec<bool> = side.iter().map(|file| file.exists()).collect();
    let result = probe_checks(path, key);
    let wal_empty = fs::metadata(&side[0]).map(|m| m.len() == 0).unwrap_or(true);
    if wal_empty {
        for (file, existed) in side.iter().zip(existed) {
            if !existed {
                let _ = fs::remove_file(file);
            }
        }
    }
    result
}

fn probe_checks(path: &Path, key: &SecretKey) -> Result<(), LabError> {
    if !path.exists() {
        return Err(LabError::VaultAbsent);
    }
    let verified = match fs::read(sibling(path, ".keycheck")) {
        Ok(bytes) => {
            verify_keycheck(key, &bytes)?;
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => return Err(LabError::Io),
    };
    let unreadable = if verified {
        LabError::VaultDamaged
    } else {
        LabError::VaultUnavailable
    };
    let conn = keyed(path, key, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
        row.get::<_, i64>(0)
    })
    .map_err(|error| {
        if is_unreadable(&error) {
            unreadable
        } else {
            LabError::VaultDamaged
        }
    })?;
    let mut statement = conn
        .prepare("PRAGMA cipher_integrity_check")
        .map_err(|_| LabError::VaultDamaged)?;
    let failures = statement
        .query_map([], |_| Ok(()))
        .map_err(|_| LabError::VaultDamaged)?
        .count();
    drop(statement);
    if failures > 0 {
        return Err(LabError::VaultDamaged);
    }
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|_| LabError::VaultDamaged)?;
    if check != "ok" {
        return Err(LabError::VaultDamaged);
    }
    let version = meta_i64(&conn, "format_version").map_err(|_| LabError::VaultDamaged)?;
    if version != FORMAT_VERSION {
        return Err(LabError::UnknownFormat);
    }
    conn.close().map_err(|_| LabError::Io)
}

/// Opens a connection, applies the key and confirms SQLCipher is active.
fn keyed(path: &Path, key: &SecretKey, flags: OpenFlags) -> Result<Connection, LabError> {
    let conn = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(
        |error| {
            if error.sqlite_error_code() == Some(ErrorCode::CannotOpen) {
                LabError::VaultAbsent
            } else {
                LabError::Io
            }
        },
    )?;
    let hex: Zeroizing<String> =
        Zeroizing::new(key.expose().iter().map(|b| format!("{b:02x}")).collect());
    let statement = Zeroizing::new(format!("PRAGMA key = \"x'{}'\";", hex.as_str()));
    conn.execute_batch(&statement)
        .map_err(|_| LabError::VaultNotEncrypted)?;
    let version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .ok();
    let provider: Option<String> = conn
        .query_row("PRAGMA cipher_provider", [], |row| row.get(0))
        .ok();
    check_cipher(version.as_deref(), provider.as_deref())?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<(), LabError> {
    conn.execute_batch("PRAGMA temp_store = MEMORY; PRAGMA cipher_memory_security = ON;")
        .map_err(io)?;
    let mode: String = conn
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(io)?;
    if mode != "wal" {
        return Err(LabError::Io);
    }
    Ok(())
}

fn meta_i64(conn: &Connection, name: &str) -> Result<i64, LabError> {
    conn.query_row("SELECT value FROM meta WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .map_err(io)
}

fn is_unreadable(error: &rusqlite::Error) -> bool {
    matches!(error.sqlite_error_code(), Some(ErrorCode::NotADatabase))
}

fn io(_: rusqlite::Error) -> LabError {
    LabError::Io
}

fn keycheck_cipher(key: &SecretKey) -> XChaCha20Poly1305 {
    let mut derived = Zeroizing::new([0; 32]);
    Hkdf::<Sha256>::new(None, key.expose())
        .expand(KEYCHECK_INFO, derived.as_mut())
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    XChaCha20Poly1305::new((&*derived).into())
}

fn write_keycheck(path: &Path, key: &SecretKey) -> Result<(), LabError> {
    let mut nonce = [0; 24];
    random_bytes(&mut nonce)?;
    let sealed = keycheck_cipher(key)
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: KEYCHECK_MESSAGE,
                aad: KEYCHECK_INFO,
            },
        )
        .map_err(|_| LabError::Io)?;
    let mut bytes = vec![KEYCHECK_FORMAT];
    bytes.extend_from_slice(&nonce);
    bytes.extend_from_slice(&sealed);
    fs::write(sibling(path, ".keycheck"), bytes)?;
    Ok(())
}

fn verify_keycheck(key: &SecretKey, bytes: &[u8]) -> Result<(), LabError> {
    if bytes.len() < 25 || bytes[0] != KEYCHECK_FORMAT {
        return Err(LabError::VaultUnavailable);
    }
    let nonce: [u8; 24] = bytes[1..25].try_into().expect("nonce length");
    let opened = keycheck_cipher(key)
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &bytes[25..],
                aad: KEYCHECK_INFO,
            },
        )
        .map_err(|_| LabError::VaultUnavailable)?;
    if opened == KEYCHECK_MESSAGE {
        Ok(())
    } else {
        Err(LabError::VaultUnavailable)
    }
}
