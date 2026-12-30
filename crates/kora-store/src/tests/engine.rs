//! FR-016 and FR-001: SQLite keeps temporary storage in memory on kora's
//! connection, as kafkade-store sets it, and the apps' provider is CommonCrypto.

use crate::tests::support::new_library;

#[test]
fn temporary_storage_stays_in_memory() {
    let (_folder, store) = new_library();
    let setting: i64 = store
        .with_connection(|conn| conn.query_row("PRAGMA temp_store", [], |row| row.get(0)))
        .unwrap()
        .unwrap();
    assert_eq!(setting, 2, "MEMORY");
}

#[cfg(target_vendor = "apple")]
#[test]
fn provider_is_commoncrypto() {
    let (_folder, store) = new_library();
    let provider: String = store
        .with_connection(|conn| conn.query_row("PRAGMA cipher_provider", [], |row| row.get(0)))
        .unwrap()
        .unwrap();
    assert_eq!(provider, "commoncrypto");
}
