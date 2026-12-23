//! The sync record envelope (FR-021, contracts/sync-record.md "Record").
//!
//! `payload = format (1 byte) ‖ rk_version (u32, big-endian) ‖ nonce (24 bytes)
//! ‖ ciphertext ‖ tag`, sealed with XChaCha20-Poly1305 under a random nonce.
//! The associated data is `recordName ‖ kind ‖ format ‖ rk_version`, so a
//! payload can't be moved to another record or kind, or relabelled with
//! another key version. `recordName` must be a 36-character UUID string, which
//! keeps that concatenation unambiguous. The plaintext is `length (u32) ‖
//! content ‖ zero padding`, padded to a power-of-two bucket from 1 KiB to
//! 512 KiB, so Apple sees only the bucket (research R8).

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::{LabError, SecretKey, random_bytes};

/// The only envelope format this build reads and writes.
pub const FORMAT: u8 = 1;
pub const NONCE_LEN: usize = 24;
pub const HEADER_LEN: usize = 1 + 4 + NONCE_LEN;
pub const TAG_LEN: usize = 16;
pub const MIN_BUCKET: usize = 1024;
pub const MAX_BUCKET: usize = 512 * 1024;
const LENGTH_LEN: usize = 4;

/// The CloudKit record's `kind` field (contracts/sync-record.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
#[repr(u8)]
pub enum Kind {
    ChangeBatch = 1,
    Snapshot = 2,
    DeviceRegistry = 3,
    RecoveryEnvelope = 4,
    TombstoneBatch = 5,
}

/// The padded plaintext size for `len` bytes of content.
pub fn bucket_for(len: usize) -> Result<usize, LabError> {
    let needed = len
        .checked_add(LENGTH_LEN)
        .ok_or(LabError::RecordTooLarge)?;
    let bucket = needed.next_power_of_two().max(MIN_BUCKET);
    if bucket > MAX_BUCKET {
        return Err(LabError::RecordTooLarge);
    }
    Ok(bucket)
}

/// Seals `content` under `key` with a fresh random nonce.
pub fn seal(
    key: &SecretKey,
    rk_version: u32,
    record_name: &str,
    kind: Kind,
    content: &[u8],
) -> Result<Vec<u8>, LabError> {
    let mut nonce = [0; NONCE_LEN];
    random_bytes(&mut nonce)?;
    seal_with_nonce(key, rk_version, record_name, kind, content, nonce)
}

/// [`seal`] with a caller-chosen nonce. Only the golden format vectors use it;
/// reusing a nonce under one key breaks confidentiality, so it is not exported
/// over UniFFI.
#[doc(hidden)]
pub fn seal_with_nonce(
    key: &SecretKey,
    rk_version: u32,
    record_name: &str,
    kind: Kind,
    content: &[u8],
    nonce: [u8; NONCE_LEN],
) -> Result<Vec<u8>, LabError> {
    check_record_name(record_name)?;
    let bucket = bucket_for(content.len())?;
    let mut plaintext = Zeroizing::new(vec![0; bucket]);
    let length = u32::try_from(content.len()).map_err(|_| LabError::RecordTooLarge)?;
    plaintext[..LENGTH_LEN].copy_from_slice(&length.to_be_bytes());
    plaintext[LENGTH_LEN..LENGTH_LEN + content.len()].copy_from_slice(content);
    Ok(seal_raw(
        key,
        rk_version,
        record_name,
        kind,
        &plaintext,
        nonce,
    ))
}

/// Seals an arbitrary plaintext without padding it, so tests can check that
/// `open` refuses authenticated plaintexts with a bad length or padding.
#[doc(hidden)]
pub fn seal_raw_for_vectors(
    key: &SecretKey,
    rk_version: u32,
    record_name: &str,
    kind: Kind,
    plaintext: &[u8],
    nonce: [u8; NONCE_LEN],
) -> Vec<u8> {
    seal_raw(key, rk_version, record_name, kind, plaintext, nonce)
}

fn seal_raw(
    key: &SecretKey,
    rk_version: u32,
    record_name: &str,
    kind: Kind,
    plaintext: &[u8],
    nonce: [u8; NONCE_LEN],
) -> Vec<u8> {
    let header = header(rk_version, &nonce);
    let aad = associated_data(record_name, kind, rk_version);
    let cipher = XChaCha20Poly1305::new(key.expose().into());
    let sealed = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .expect("XChaCha20-Poly1305 accepts any message up to 2^38 bytes");
    let mut payload = Vec::with_capacity(HEADER_LEN + sealed.len());
    payload.extend_from_slice(&header);
    payload.extend_from_slice(&sealed);
    payload
}

/// The key version a payload claims, so the caller can pick the key.
pub fn rk_version(payload: &[u8]) -> Result<u32, LabError> {
    if payload.len() < HEADER_LEN + TAG_LEN {
        return Err(LabError::RecordInvalid);
    }
    if payload[0] != FORMAT {
        return Err(LabError::UnknownFormat);
    }
    Ok(u32::from_be_bytes(
        payload[1..5].try_into().expect("four bytes"),
    ))
}

/// Opens a payload, refusing anything below `pinned_rk_version` (rollback).
pub fn open(
    key: &SecretKey,
    pinned_rk_version: u32,
    record_name: &str,
    kind: Kind,
    payload: &[u8],
) -> Result<Zeroizing<Vec<u8>>, LabError> {
    check_record_name(record_name)?;
    let version = rk_version(payload)?;
    if version < pinned_rk_version {
        return Err(LabError::RolledBack);
    }
    let nonce: [u8; NONCE_LEN] = payload[5..HEADER_LEN].try_into().expect("nonce length");
    let aad = associated_data(record_name, kind, version);
    let cipher = XChaCha20Poly1305::new(key.expose().into());
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &payload[HEADER_LEN..],
                    aad: &aad,
                },
            )
            .map_err(|_| LabError::RecordInvalid)?,
    );
    let bucket = plaintext.len();
    if !bucket.is_power_of_two() || !(MIN_BUCKET..=MAX_BUCKET).contains(&bucket) {
        return Err(LabError::RecordInvalid);
    }
    let length =
        u32::from_be_bytes(plaintext[..LENGTH_LEN].try_into().expect("four bytes")) as usize;
    let end = LENGTH_LEN
        .checked_add(length)
        .filter(|end| *end <= bucket)
        .ok_or(LabError::RecordInvalid)?;
    if plaintext[end..].iter().any(|byte| *byte != 0) {
        return Err(LabError::RecordInvalid);
    }
    Ok(Zeroizing::new(plaintext[LENGTH_LEN..end].to_vec()))
}

fn header(rk_version: u32, nonce: &[u8; NONCE_LEN]) -> [u8; HEADER_LEN] {
    let mut header = [0; HEADER_LEN];
    header[0] = FORMAT;
    header[1..5].copy_from_slice(&rk_version.to_be_bytes());
    header[5..].copy_from_slice(nonce);
    header
}

fn associated_data(record_name: &str, kind: Kind, rk_version: u32) -> Vec<u8> {
    let mut aad = Vec::with_capacity(record_name.len() + 6);
    aad.extend_from_slice(record_name.as_bytes());
    aad.push(kind as u8);
    aad.push(FORMAT);
    aad.extend_from_slice(&rk_version.to_be_bytes());
    aad
}

/// A UUID string: 8-4-4-4-12 hexadecimal digits, either case.
fn check_record_name(name: &str) -> Result<(), LabError> {
    let bytes = name.as_bytes();
    let valid = bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        });
    if valid {
        Ok(())
    } else {
        Err(LabError::RecordNameInvalid)
    }
}
