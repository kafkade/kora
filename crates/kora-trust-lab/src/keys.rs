//! Keys, rotation and recovery (D1 C, research R3 and R4,
//! contracts/key-lifecycle.md).

use std::collections::BTreeMap;
use std::str::FromStr;

use age::secrecy::ExposeSecret;
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::envelope::{self, Kind};
use crate::{LabError, SecretKey};

/// What a key derived from the root key is for (data-model.md `SyncKey`,
/// `BackupKey`). Derived keys are never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Purpose {
    Sync,
    Backup,
}

impl Purpose {
    pub fn info(self) -> &'static [u8] {
        match self {
            Purpose::Sync => b"kora/sync/v1",
            Purpose::Backup => b"kora/backup/v1",
        }
    }
}

/// `HKDF-SHA256(root, salt = none, info = purpose)`, 32 bytes.
pub fn derive(root: &SecretKey, purpose: Purpose) -> SecretKey {
    let mut okm = [0; 32];
    Hkdf::<Sha256>::new(None, root.expose())
        .expand(purpose.info(), &mut okm)
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    let key = SecretKey::from_bytes(okm);
    zeroize::Zeroize::zeroize(&mut okm);
    key
}

/// Record kinds that carry key state. An older version of these is a
/// rollback; data records sealed under an older root key stay readable
/// (FR-010).
fn pinned_kind(kind: Kind) -> bool {
    matches!(kind, Kind::DeviceRegistry | Kind::RecoveryEnvelope)
}

/// The versioned root keys this device holds (data-model.md `RootKey.version`)
/// and its rollback pin (`Vault.pinned_rk_version`).
#[derive(Debug, Default)]
pub struct KeyRing {
    roots: BTreeMap<u32, SecretKey>,
    current: u32,
    pinned: u32,
}

impl KeyRing {
    pub fn empty() -> Self {
        KeyRing::default()
    }

    /// A new hierarchy with root key version 1.
    pub fn new_root() -> Result<Self, LabError> {
        let mut ring = KeyRing::empty();
        ring.accept_root(1, SecretKey::generate()?)?;
        Ok(ring)
    }

    pub fn current_version(&self) -> u32 {
        self.current
    }

    pub fn pinned_rk_version(&self) -> u32 {
        self.pinned
    }

    pub fn root(&self, version: u32) -> Option<&SecretKey> {
        self.roots.get(&version)
    }

    /// Adds a root key received from iCloud Keychain or a recovery envelope.
    /// A version below the pin is a rollback and is refused.
    pub fn accept_root(&mut self, version: u32, key: SecretKey) -> Result<(), LabError> {
        if version == 0 || version < self.pinned {
            return Err(LabError::RolledBack);
        }
        self.roots.insert(version, key);
        if version > self.current {
            self.current = version;
            self.pinned = version;
        }
        Ok(())
    }

    /// Generates root key version `current + 1` and pins it. Older versions
    /// are kept, so earlier records stay readable.
    pub fn rotate(&mut self) -> Result<u32, LabError> {
        let next = self.current.checked_add(1).ok_or(LabError::KeyInvalid)?;
        self.accept_root(next, SecretKey::generate()?)?;
        Ok(next)
    }

    /// Seals under the current root key's sync key.
    pub fn seal(&self, record_name: &str, kind: Kind, content: &[u8]) -> Result<Vec<u8>, LabError> {
        let root = self.root(self.current).ok_or(LabError::KeyInvalid)?;
        envelope::seal(
            &derive(root, Purpose::Sync),
            self.current,
            record_name,
            kind,
            content,
        )
    }

    /// Opens a record under the root key version it names.
    pub fn open(
        &self,
        record_name: &str,
        kind: Kind,
        payload: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, LabError> {
        let version = envelope::rk_version(payload)?;
        let pinned = if pinned_kind(kind) { self.pinned } else { 0 };
        if version < pinned {
            return Err(LabError::RolledBack);
        }
        let root = self.root(version).ok_or(LabError::KeyInvalid)?;
        envelope::open(
            &derive(root, Purpose::Sync),
            pinned,
            record_name,
            kind,
            payload,
        )
    }
}

/// The optional recovery key: an age X25519 identity (research R3). The
/// listener sees it once; kora keeps only its recipient.
///
/// age 0.13 deprecates X25519 in favour of its post-quantum hybrid
/// (`age::pq`, ML-KEM-768 + X25519). The plan chose X25519; the switch is
/// proposed in the plan's Revisions, so the deprecation is allowed here only.
#[allow(deprecated)]
pub struct RecoveryKey(age::x25519::Identity);

#[allow(deprecated)]
impl RecoveryKey {
    pub fn generate() -> Self {
        RecoveryKey(age::x25519::Identity::generate())
    }

    pub fn parse(text: &str) -> Result<Self, LabError> {
        age::x25519::Identity::from_str(text.trim())
            .map(RecoveryKey)
            .map_err(|_| LabError::KeyInvalid)
    }

    /// The secret, as the `AGE-SECRET-KEY-1…` string shown to the listener once.
    pub fn identity_for_display(&self) -> String {
        self.0.to_string().expose_secret().to_owned()
    }

    /// The public half (data-model.md `RecoveryRecipient`).
    pub fn recipient(&self) -> String {
        self.0.to_public().to_string()
    }
}

/// The outer key of a recovery envelope record. A device that lost
/// everything has no root key, so this layer is keyed from the recipient,
/// which the recovery identity can recompute. The recipient is stored only
/// inside encrypted records, so Apple can't open this layer either.
fn recovery_record_key(recipient: &str) -> SecretKey {
    let mut okm = [0; 32];
    Hkdf::<Sha256>::new(None, recipient.as_bytes())
        .expand(b"kora/recovery-record/v1", &mut okm)
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    let key = SecretKey::from_bytes(okm);
    zeroize::Zeroize::zeroize(&mut okm);
    key
}

/// Wraps `root` (version `version`) to the recovery recipient, as a kind 4
/// record payload (data-model.md `RecoveryEnvelope`).
#[allow(deprecated)] // X25519 recipient; see `RecoveryKey`.
pub fn wrap_root(
    recipient: &str,
    record_name: &str,
    version: u32,
    root: &SecretKey,
) -> Result<Vec<u8>, LabError> {
    let parsed = age::x25519::Recipient::from_str(recipient).map_err(|_| LabError::KeyInvalid)?;
    let mut plaintext = Zeroizing::new(Vec::with_capacity(36));
    plaintext.extend_from_slice(&version.to_be_bytes());
    plaintext.extend_from_slice(root.expose());
    let wrapped = age::encrypt(&parsed, &plaintext).map_err(|_| LabError::KeyInvalid)?;
    envelope::seal(
        &recovery_record_key(recipient),
        version,
        record_name,
        Kind::RecoveryEnvelope,
        &wrapped,
    )
}

/// Recovers the root key from a recovery envelope. An envelope below
/// `pinned_version` is a rollback.
pub fn unwrap_root(
    recovery: &RecoveryKey,
    record_name: &str,
    pinned_version: u32,
    payload: &[u8],
) -> Result<(u32, SecretKey), LabError> {
    let outer = recovery_record_key(&recovery.recipient());
    let wrapped = envelope::open(
        &outer,
        pinned_version,
        record_name,
        Kind::RecoveryEnvelope,
        payload,
    )
    .map_err(|error| {
        if error == LabError::RecordInvalid {
            LabError::RecoveryKeyWrong
        } else {
            error
        }
    })?;
    let plaintext = Zeroizing::new(
        age::decrypt(&recovery.0, &wrapped).map_err(|_| LabError::RecoveryKeyWrong)?,
    );
    if plaintext.len() != 36 {
        return Err(LabError::RecordInvalid);
    }
    let version = u32::from_be_bytes(plaintext[..4].try_into().expect("four bytes"));
    if version != envelope::rk_version(payload)? {
        return Err(LabError::RecordInvalid);
    }
    Ok((version, SecretKey::from_slice(&plaintext[4..])?))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DeviceState {
    Authorized,
    /// Final for that device ID.
    Removed,
}

/// data-model.md `Device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub device_id: [u8; 16],
    /// Listener-visible label; stored only inside encrypted records.
    pub name: String,
    pub state: DeviceState,
    pub added_at_clock: u64,
    pub removed_at_clock: Option<u64>,
    pub last_applied_clock: u64,
}

/// What kora must tell the listener when a device is removed (FR-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RemovalNotice {
    /// The removed device keeps what it already had, and is excluded from new
    /// data only once it also leaves the listener's iCloud Keychain: removed
    /// from the Apple account, or signed out of iCloud.
    AlsoRemoveFromAppleAccount,
}

#[derive(Debug)]
pub struct Removal {
    pub new_rk_version: u32,
    /// The recovery envelope rewritten for the new root key, if a recovery
    /// key exists.
    pub envelope: Option<Vec<u8>>,
    pub notice: RemovalNotice,
}

/// The authorized devices (device registry record, kind 3).
#[derive(Debug, Default)]
pub struct Registry {
    devices: BTreeMap<[u8; 16], Device>,
}

impl Registry {
    pub fn register(
        &mut self,
        device_id: [u8; 16],
        name: &str,
        clock: u64,
    ) -> Result<(), LabError> {
        match self.devices.get(&device_id) {
            Some(device) if device.state == DeviceState::Removed => Err(LabError::DeviceUnknown),
            Some(_) => Ok(()),
            None => {
                self.devices.insert(
                    device_id,
                    Device {
                        device_id,
                        name: name.to_owned(),
                        state: DeviceState::Authorized,
                        added_at_clock: clock,
                        removed_at_clock: None,
                        last_applied_clock: 0,
                    },
                );
                Ok(())
            }
        }
    }

    /// Marks the device removed, rotates the root key and rewrites the
    /// recovery envelope (contracts/key-lifecycle.md "Remove a device").
    pub fn remove(
        &mut self,
        device_id: [u8; 16],
        clock: u64,
        ring: &mut KeyRing,
        recovery_recipient: Option<&str>,
        envelope_record: &str,
    ) -> Result<Removal, LabError> {
        let device = self
            .devices
            .get_mut(&device_id)
            .filter(|device| device.state == DeviceState::Authorized)
            .ok_or(LabError::DeviceUnknown)?;
        device.state = DeviceState::Removed;
        device.removed_at_clock = Some(clock);
        let new_rk_version = ring.rotate()?;
        let envelope = recovery_recipient
            .map(|recipient| {
                wrap_root(
                    recipient,
                    envelope_record,
                    new_rk_version,
                    ring.root(new_rk_version).expect("just rotated"),
                )
            })
            .transpose()?;
        Ok(Removal {
            new_rk_version,
            envelope,
            notice: RemovalNotice::AlsoRemoveFromAppleAccount,
        })
    }

    pub fn device(&self, device_id: [u8; 16]) -> Option<&Device> {
        self.devices.get(&device_id)
    }

    pub fn authorized(&self) -> Vec<&Device> {
        self.devices
            .values()
            .filter(|d| d.state == DeviceState::Authorized)
            .collect()
    }

    /// Records the highest clock a device has applied (tombstone horizon).
    pub fn acknowledge(&mut self, device_id: [u8; 16], clock: u64) -> Result<(), LabError> {
        let device = self
            .devices
            .get_mut(&device_id)
            .ok_or(LabError::DeviceUnknown)?;
        device.last_applied_clock = device.last_applied_clock.max(clock);
        Ok(())
    }

    /// The highest clock every authorized device has applied
    /// (data-model.md `Vault.horizon`).
    pub fn horizon(&self) -> u64 {
        self.authorized()
            .iter()
            .map(|d| d.last_applied_clock)
            .min()
            .unwrap_or(0)
    }
}
