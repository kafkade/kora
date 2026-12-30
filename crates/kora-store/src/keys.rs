//! Library ids and database keys from kafkade-crypt, the app id and the
//! crypto provider (research R5, R17). kora makes no key itself and keeps none.

use kafkade_crypt::{AppId, DatabaseKey, LibraryId, Zeroizing};
use kafkade_store::Provider;

use crate::Refusal;

/// The app id every kora key check is bound to.
const APP: &str = "kora";

/// SQLCipher's crypto provider: CommonCrypto in the apps, the system OpenSSL
/// only for tests on Linux (research R3).
#[cfg(target_vendor = "apple")]
pub(crate) const PROVIDER: Provider = Provider::CommonCrypto;
#[cfg(not(target_vendor = "apple"))]
pub(crate) const PROVIDER: Provider = Provider::OpenSsl;

/// The length of a database key, in bytes (data-model.md
/// `Database key item.length`).
pub const KEY_LENGTH: usize = 32;

pub(crate) fn app() -> Result<AppId, Refusal> {
    AppId::new(APP).map_err(|_| Refusal::Failed)
}

/// A new library id from the system's random source.
pub fn new_library_id() -> Result<[u8; 16], Refusal> {
    LibraryId::generate()
        .map(|id| *id.as_bytes())
        .map_err(|_| Refusal::NoRandomness)
}

/// A new database key from the system's random source, wiped when dropped.
pub fn new_database_key() -> Result<DatabaseKey, Refusal> {
    DatabaseKey::generate().map_err(|_| Refusal::NoRandomness)
}

/// A key read from the device, as bytes. They are owned by memory that is
/// wiped when this returns, whatever their length; anything but 32 bytes is
/// `KeyUnreadable`.
pub fn database_key(bytes: Vec<u8>) -> Result<DatabaseKey, Refusal> {
    let bytes = Zeroizing::new(bytes);
    let key: &[u8; KEY_LENGTH] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| Refusal::KeyUnreadable)?;
    Ok(DatabaseKey::from_bytes(key))
}
