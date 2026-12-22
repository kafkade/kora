//! The lab's UniFFI surface, used only by the `apple/TrustLab` harness.
//!
//! Every export returns `Result` (ADR-010). Errors are `LabError` variants
//! without text. Key bytes cross the boundary as arguments; only the key
//! generation exports return them, for the Swift Keychain adapter to store.

use std::path::PathBuf;
use std::sync::Mutex;

use std::sync::Arc;

use crate::envelope::Kind;
use crate::keys::{self, KeyRing, RecoveryKey, Registry, RemovalNotice};
use crate::scan::{self, Encoding};
use crate::vault::{self, AudioDeletion, Vault, VaultState, WipeReport};
use crate::{LabError, SecretKey, enter};

fn key(bytes: &[u8]) -> Result<SecretKey, LabError> {
    SecretKey::from_slice(bytes)
}

/// The vault's state for an optional key, without modifying anything.
#[uniffi::export]
pub fn vault_state(path: String, key_bytes: Option<Vec<u8>>) -> Result<VaultState, LabError> {
    enter();
    let key = key_bytes.as_deref().map(key).transpose()?;
    Ok(vault::state(&PathBuf::from(path), key.as_ref()))
}

/// Removes this device's vault files; never touches cloud data.
#[uniffi::export]
pub fn vault_wipe(path: String) -> Result<WipeReport, LabError> {
    enter();
    vault::wipe(&PathBuf::from(path))
}

/// One sentinel found by a scan: which file, which sentinel and how encoded.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ScanFinding {
    pub path: String,
    pub sentinel_index: u32,
    pub encoding: Encoding,
}

/// Scans a directory tree for sentinel values (SC-002, SC-006).
#[uniffi::export]
pub fn scan_directory(path: String, sentinels: Vec<String>) -> Result<Vec<ScanFinding>, LabError> {
    enter();
    let findings = scan::scan_tree(&PathBuf::from(path), &sentinels)?;
    Ok(findings
        .into_iter()
        .map(|finding| ScanFinding {
            path: finding.path.display().to_string(),
            sentinel_index: finding.sentinel as u32,
            encoding: finding.encoding,
        })
        .collect())
}

/// Parses a sentinels file's text.
#[uniffi::export]
pub fn parse_sentinels(text: String) -> Result<Vec<String>, LabError> {
    enter();
    Ok(scan::parse_sentinels(&text))
}

/// An open vault. `simulate_crash` consumes it; later calls then fail.
#[derive(uniffi::Object)]
pub struct LabVault {
    inner: Mutex<Option<Vault>>,
}

impl LabVault {
    fn with<T>(&self, f: impl FnOnce(&mut Vault) -> Result<T, LabError>) -> Result<T, LabError> {
        let mut guard = self.inner.lock().map_err(|_| LabError::Io)?;
        let vault = guard.as_mut().ok_or(LabError::VaultUnavailable)?;
        f(vault)
    }
}

#[uniffi::export]
impl LabVault {
    /// Creates a vault; refuses if one exists.
    #[uniffi::constructor]
    pub fn create(path: String, key_bytes: Vec<u8>) -> Result<Arc<Self>, LabError> {
        enter();
        let vault = Vault::create(&PathBuf::from(path), &key(&key_bytes)?)?;
        Ok(Arc::new(LabVault {
            inner: Mutex::new(Some(vault)),
        }))
    }

    /// Opens an existing vault; never creates one.
    #[uniffi::constructor]
    pub fn open(path: String, key_bytes: Vec<u8>) -> Result<Arc<Self>, LabError> {
        enter();
        let vault = Vault::open(&PathBuf::from(path), &key(&key_bytes)?)?;
        Ok(Arc::new(LabVault {
            inner: Mutex::new(Some(vault)),
        }))
    }

    pub fn write_sentinel_session(&self, sentinels: Vec<String>) -> Result<(), LabError> {
        enter();
        self.with(|vault| vault.write_sentinel_session(&sentinels))
    }

    pub fn sentinel_rows(&self) -> Result<u64, LabError> {
        enter();
        self.with(|vault| vault.sentinel_rows().map(|rows| rows as u64))
    }

    /// Leaves the vault mid-transaction; the harness then exits the process.
    pub fn simulate_crash(&self, sentinels: Vec<String>) -> Result<(), LabError> {
        enter();
        let vault = self
            .inner
            .lock()
            .map_err(|_| LabError::Io)?
            .take()
            .ok_or(LabError::VaultUnavailable)?;
        vault.simulate_crash(&sentinels)
    }

    pub fn set_memory_security(&self, on: bool) -> Result<(), LabError> {
        enter();
        self.with(|vault| vault.set_memory_security(on))
    }

    /// Commits `rows` filler rows, for the timing experiment.
    pub fn write_bulk(&self, rows: u32) -> Result<(), LabError> {
        enter();
        self.with(|vault| vault.write_bulk(rows as usize))
    }

    /// Runs a large sorted query; returns the row count.
    pub fn sort_everything(&self) -> Result<u64, LabError> {
        enter();
        self.with(|vault| vault.sort_everything().map(|rows| rows as u64))
    }

    /// Records one locked-playback save (FR-009).
    pub fn record_tick(&self, at_ms: i64) -> Result<(), LabError> {
        enter();
        self.with(|vault| vault.record_tick(at_ms))
    }

    pub fn add_audio(&self, file_name: String, episode_id: Vec<u8>) -> Result<(), LabError> {
        enter();
        let episode = device_id(&episode_id).map_err(|_| LabError::Io)?;
        self.with(|vault| vault.add_audio(&file_name, episode))
    }

    /// Deletes downloaded audio and its mapping entries (deletion matrix).
    pub fn delete_audio(
        &self,
        directory: String,
        file_names: Vec<String>,
    ) -> Result<AudioDeletion, LabError> {
        enter();
        self.with(|vault| vault.delete_audio(&PathBuf::from(&directory), &file_names))
    }

    pub fn close(&self) -> Result<(), LabError> {
        enter();
        let vault = self
            .inner
            .lock()
            .map_err(|_| LabError::Io)?
            .take()
            .ok_or(LabError::VaultUnavailable)?;
        vault.close()
    }
}

fn device_id(bytes: &[u8]) -> Result<[u8; 16], LabError> {
    bytes.try_into().map_err(|_| LabError::DeviceUnknown)
}

/// A new random 256-bit key (a device-local key or a root key), for the
/// Swift Keychain adapter to store. Never written to a file by Rust.
#[uniffi::export]
pub fn generate_key() -> Result<Vec<u8>, LabError> {
    enter();
    Ok(SecretKey::generate()?.expose().to_vec())
}

/// A new random 128-bit device ID.
#[uniffi::export]
pub fn generate_device_id() -> Result<Vec<u8>, LabError> {
    enter();
    Ok(crate::random_id()?.to_vec())
}

/// A recovery key: `identity` is shown to the listener once and never stored;
/// `recipient` is kept, only inside encrypted records.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RecoveryKeyPair {
    pub identity: String,
    pub recipient: String,
}

#[uniffi::export]
pub fn create_recovery_key() -> Result<RecoveryKeyPair, LabError> {
    enter();
    let key = RecoveryKey::generate();
    Ok(RecoveryKeyPair {
        identity: key.identity_for_display(),
        recipient: key.recipient(),
    })
}

/// Wraps a root key to the recovery recipient, as a kind 4 record payload.
#[uniffi::export]
pub fn wrap_root_key(
    recipient: String,
    record_name: String,
    version: u32,
    root: Vec<u8>,
) -> Result<Vec<u8>, LabError> {
    enter();
    keys::wrap_root(&recipient, &record_name, version, &key(&root)?)
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RecoveredRoot {
    pub version: u32,
    pub key: Vec<u8>,
}

/// Recovers a root key with the listener's recovery key.
#[uniffi::export]
pub fn unwrap_root_key(
    identity: String,
    record_name: String,
    pinned_version: u32,
    payload: Vec<u8>,
) -> Result<RecoveredRoot, LabError> {
    enter();
    let recovery = RecoveryKey::parse(&identity)?;
    let (version, root) = keys::unwrap_root(&recovery, &record_name, pinned_version, &payload)?;
    Ok(RecoveredRoot {
        version,
        key: root.expose().to_vec(),
    })
}

/// The root keys this device holds, with its rollback pin.
#[derive(uniffi::Object)]
pub struct LabKeyRing {
    inner: Mutex<KeyRing>,
}

impl LabKeyRing {
    fn with<T>(&self, f: impl FnOnce(&mut KeyRing) -> Result<T, LabError>) -> Result<T, LabError> {
        f(&mut *self.inner.lock().map_err(|_| LabError::Io)?)
    }
}

#[uniffi::export]
impl LabKeyRing {
    /// A ring with no keys, filled from the Keychain with `accept_root`.
    #[uniffi::constructor]
    pub fn empty() -> Arc<Self> {
        enter();
        Arc::new(LabKeyRing {
            inner: Mutex::new(KeyRing::empty()),
        })
    }

    /// A new hierarchy with root key version 1 (enabling sync).
    #[uniffi::constructor]
    pub fn new_root() -> Result<Arc<Self>, LabError> {
        enter();
        Ok(Arc::new(LabKeyRing {
            inner: Mutex::new(KeyRing::new_root()?),
        }))
    }

    pub fn accept_root(&self, version: u32, root: Vec<u8>) -> Result<(), LabError> {
        enter();
        let root = key(&root)?;
        self.with(|ring| ring.accept_root(version, root))
    }

    pub fn rotate(&self) -> Result<u32, LabError> {
        enter();
        self.with(KeyRing::rotate)
    }

    pub fn current_version(&self) -> Result<u32, LabError> {
        enter();
        self.with(|ring| Ok(ring.current_version()))
    }

    pub fn pinned_version(&self) -> Result<u32, LabError> {
        enter();
        self.with(|ring| Ok(ring.pinned_rk_version()))
    }

    /// A root key's bytes, for the Keychain adapter to store after rotation.
    pub fn root_key(&self, version: u32) -> Result<Vec<u8>, LabError> {
        enter();
        self.with(|ring| {
            ring.root(version)
                .map(|root| root.expose().to_vec())
                .ok_or(LabError::KeyInvalid)
        })
    }

    pub fn seal(
        &self,
        record_name: String,
        kind: Kind,
        content: Vec<u8>,
    ) -> Result<Vec<u8>, LabError> {
        enter();
        self.with(|ring| ring.seal(&record_name, kind, &content))
    }

    pub fn open(
        &self,
        record_name: String,
        kind: Kind,
        payload: Vec<u8>,
    ) -> Result<Vec<u8>, LabError> {
        enter();
        self.with(|ring| {
            ring.open(&record_name, kind, &payload)
                .map(|plain| plain.to_vec())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RemovalResult {
    pub new_rk_version: u32,
    pub envelope: Option<Vec<u8>>,
    pub notice: RemovalNotice,
}

/// The authorized devices.
#[derive(uniffi::Object)]
pub struct LabRegistry {
    inner: Mutex<Registry>,
}

#[uniffi::export]
impl LabRegistry {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        enter();
        Arc::new(LabRegistry {
            inner: Mutex::new(Registry::default()),
        })
    }

    pub fn register(&self, device_id: Vec<u8>, name: String, clock: u64) -> Result<(), LabError> {
        enter();
        let id = device_id_bytes(&device_id)?;
        self.inner
            .lock()
            .map_err(|_| LabError::Io)?
            .register(id, &name, clock)
    }

    /// Removes a device, rotating the root key in `ring` (FR-012).
    pub fn remove(
        &self,
        device_id: Vec<u8>,
        clock: u64,
        ring: Arc<LabKeyRing>,
        recovery_recipient: Option<String>,
        envelope_record: String,
    ) -> Result<RemovalResult, LabError> {
        enter();
        let id = device_id_bytes(&device_id)?;
        let mut registry = self.inner.lock().map_err(|_| LabError::Io)?;
        ring.with(|ring| {
            let removal = registry.remove(
                id,
                clock,
                ring,
                recovery_recipient.as_deref(),
                &envelope_record,
            )?;
            Ok(RemovalResult {
                new_rk_version: removal.new_rk_version,
                envelope: removal.envelope,
                notice: removal.notice,
            })
        })
    }

    pub fn authorized_count(&self) -> Result<u32, LabError> {
        enter();
        Ok(self
            .inner
            .lock()
            .map_err(|_| LabError::Io)?
            .authorized()
            .len() as u32)
    }
}

fn device_id_bytes(bytes: &[u8]) -> Result<[u8; 16], LabError> {
    device_id(bytes)
}

/// What the share sheet receives: `text` as a plain-text item and, if
/// present, `share.public_link` as one URL item (contracts/share-contract.md).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SharePayload {
    pub share: crate::share::Share,
    pub text: String,
}

#[uniffi::export]
pub fn build_share_payload(input: crate::share::ShareInput) -> Result<SharePayload, LabError> {
    enter();
    let share = crate::share::build_share(&input)?;
    let text = share.text();
    Ok(SharePayload { share, text })
}
