//! Trust-design prototype for spec 003. It never ships: only the development
//! harness `apple/TrustLab` links it, and the boundary guard keeps every other
//! package from depending on it (FR-023).
//!
//! Every UniFFI export returns `Result`, as in `kora-ffi` (ADR-010), and no
//! error carries text, so no key, title or address can reach Swift or a log.

use std::sync::Once;

use zeroize::{Zeroize, ZeroizeOnDrop};

pub mod envelope;
pub mod exports;
pub mod keys;
pub mod merge;
pub mod scan;
pub mod share;
pub mod vault;

uniffi::setup_scaffolding!("kora_trust_lab");

/// Why a lab operation failed. Variants carry no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Error)]
pub enum LabError {
    /// No vault exists at the path; open never creates one.
    VaultAbsent,
    /// A vault already exists at the path; create never replaces one.
    VaultExists,
    /// The key is missing or wrong; the ciphertext is untouched.
    VaultUnavailable,
    /// The vault failed an integrity check; it is preserved, read-only.
    VaultDamaged,
    /// SQLCipher isn't active with the expected crypto provider.
    VaultNotEncrypted,
    /// A format version this build doesn't know.
    UnknownFormat,
    /// A record failed authentication or its layout is invalid.
    RecordInvalid,
    /// A record or envelope older than this device's pinned version.
    RolledBack,
    /// Content over the largest padding bucket; split it at change boundaries.
    RecordTooLarge,
    /// A record name that isn't a UUID string.
    RecordNameInvalid,
    /// A key of the wrong length or kind.
    KeyInvalid,
    /// The recovery key doesn't open the envelope.
    RecoveryKeyWrong,
    /// The device isn't in the registry, or was removed.
    DeviceUnknown,
    /// A file operation failed.
    Io,
    /// The OS random source failed.
    Random,
    /// A share input without a show title.
    ShareInvalid,
}

impl std::fmt::Display for LabError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

impl std::error::Error for LabError {}

impl From<std::io::Error> for LabError {
    fn from(_: std::io::Error) -> Self {
        LabError::Io
    }
}

/// Silences panic output, which may quote input; UniFFI turns the panic into
/// a Swift error (ADR-010). Called by every export.
pub(crate) fn enter() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| std::panic::set_hook(Box::new(|_| {})));
}

/// Fills `bytes` from the OS random source.
pub fn random_bytes(bytes: &mut [u8]) -> Result<(), LabError> {
    getrandom::fill(bytes).map_err(|_| LabError::Random)
}

/// A random 128-bit identifier, never derived from data (data-model.md
/// `Vault.vault_id`, `Vault.device_id`, `Device.device_id`, `Change.id`).
pub fn random_id() -> Result<[u8; 16], LabError> {
    let mut id = [0; 16];
    random_bytes(&mut id)?;
    Ok(id)
}

/// A 256-bit secret key, wiped when dropped. Its `Debug` never shows bytes.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct SecretKey([u8; 32]);

impl SecretKey {
    pub fn generate() -> Result<Self, LabError> {
        let mut key = SecretKey([0; 32]);
        random_bytes(&mut key.0)?;
        Ok(key)
    }

    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        SecretKey(bytes)
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, LabError> {
        let array: [u8; 32] = bytes.try_into().map_err(|_| LabError::KeyInvalid)?;
        Ok(SecretKey(array))
    }

    pub fn expose(&self) -> &[u8; 32] {
        &self.0
    }
}

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretKey(..)")
    }
}
