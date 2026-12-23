//! Primitive and golden format vectors (FR-004, research R2).
//!
//! Sources are in tests/vectors/README.md. Regenerate the golden file only for
//! a deliberate format change: `KORA_WRITE_GOLDEN=1 cargo test -p
//! kora-trust-lab --test vectors vectors_golden`.

use std::collections::BTreeMap;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use kora_trust_lab::envelope::{self, Kind};
use kora_trust_lab::keys::{self, Purpose};
use kora_trust_lab::{LabError, SecretKey};
use sha2::Sha256;

const RFC: &str = include_str!("vectors/rfc.txt");
const GOLDEN: &str = include_str!("vectors/golden.txt");
const WYCHEPROOF_CHACHA: &str = include_str!("vectors/chacha20_poly1305_test.json");
const WYCHEPROOF_XCHACHA: &str = include_str!("vectors/xchacha20_poly1305_test.json");

fn hex(text: &str) -> Vec<u8> {
    assert!(text.len().is_multiple_of(2), "odd hex length");
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `[name]` sections of `field = value` lines.
fn sections(text: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut all = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            all.insert(name.to_owned(), BTreeMap::new());
            current = Some(name.to_owned());
        } else {
            let (field, value) = line.split_once('=').expect("field = value");
            let section = all.get_mut(current.as_ref().expect("section")).unwrap();
            section.insert(field.trim().to_owned(), value.trim().to_owned());
        }
    }
    all
}

fn aead_case<A: KeyInit + Aead>(
    case: &BTreeMap<String, String>,
    nonce: &chacha20poly1305::aead::Nonce<A>,
) {
    let cipher = A::new_from_slice(&hex(&case["key"])).unwrap();
    let aad = hex(&case["aad"]);
    let plaintext = hex(&case["plaintext"]);
    let mut expected = hex(&case["ciphertext"]);
    expected.extend(hex(&case["tag"]));
    let sealed = cipher
        .encrypt(
            nonce,
            Payload {
                msg: &plaintext,
                aad: &aad,
            },
        )
        .unwrap();
    assert_eq!(sealed, expected);
    assert_eq!(
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: &sealed,
                    aad: &aad
                }
            )
            .unwrap(),
        plaintext
    );
}

#[test]
fn vectors_rfc8439_chacha20_poly1305() {
    let case = &sections(RFC)["rfc8439-2.8.2"];
    aead_case::<ChaCha20Poly1305>(case, &Nonce::try_from(&hex(&case["nonce"])[..]).unwrap());
}

#[test]
fn vectors_xchacha20_poly1305_draft() {
    let case = &sections(RFC)["xchacha-draft-03-A.3.1"];
    aead_case::<XChaCha20Poly1305>(case, &XNonce::try_from(&hex(&case["nonce"])[..]).unwrap());
}

#[test]
fn vectors_rfc5869_hkdf_sha256() {
    let all = sections(RFC);
    for name in ["rfc5869-case-1", "rfc5869-case-2", "rfc5869-case-3"] {
        let case = &all[name];
        let salt = hex(&case["salt"]);
        let expected = hex(&case["okm"]);
        let mut okm = vec![0; expected.len()];
        Hkdf::<Sha256>::new((!salt.is_empty()).then_some(&salt[..]), &hex(&case["ikm"]))
            .expand(&hex(&case["info"]), &mut okm)
            .unwrap();
        assert_eq!(okm, expected, "{name}");
    }
}

/// One Wycheproof test, read from the JSON with plain string search: the
/// files are regular, and a JSON parser would add a dependency.
struct Wycheproof {
    id: String,
    key_bits: usize,
    iv_bits: usize,
    fields: BTreeMap<&'static str, String>,
}

fn string_field(object: &str, name: &str) -> Option<String> {
    let start = object.find(&format!("\"{name}\""))?;
    let rest = &object[start + name.len() + 2..];
    let open = rest.find('"')? + 1;
    let close = rest[open..].find('"')?;
    Some(rest[open..open + close].to_owned())
}

fn number_field(object: &str, name: &str) -> Option<usize> {
    let start = object.find(&format!("\"{name}\""))?;
    let rest = &object[start + name.len() + 2..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit())?;
    rest[..end].parse().ok()
}

fn wycheproof(json: &str) -> Vec<Wycheproof> {
    let mut tests = Vec::new();
    for group in json.split("\"ivSize\"").skip(1) {
        let group = format!("\"ivSize\"{group}");
        let iv_bits = number_field(&group, "ivSize").unwrap();
        let key_bits = number_field(&group, "keySize").unwrap();
        for test in group.split("\"tcId\"").skip(1) {
            let test = format!("\"tcId\"{test}");
            let mut fields = BTreeMap::new();
            for name in ["key", "iv", "aad", "msg", "ct", "tag", "result"] {
                fields.insert(name, string_field(&test, name).unwrap());
            }
            let id = number_field(&test, "tcId").unwrap().to_string();
            tests.push(Wycheproof {
                id,
                key_bits,
                iv_bits,
                fields,
            });
        }
    }
    tests
}

fn run_wycheproof<A: KeyInit + Aead>(json: &str, expected_count: usize, nonce_len: usize) {
    let tests = wycheproof(json);
    assert_eq!(tests.len(), expected_count, "test count");
    let mut checked = 0;
    for test in &tests {
        let f = &test.fields;
        let valid = f["result"] != "invalid";
        if test.key_bits != 256 || test.iv_bits != nonce_len * 8 {
            // The API can't take these sizes; Wycheproof marks them invalid.
            assert!(!valid, "tcId {}", test.id);
            continue;
        }
        let cipher = A::new_from_slice(&hex(&f["key"])).unwrap();
        let nonce = chacha20poly1305::aead::Nonce::<A>::try_from(&hex(&f["iv"])[..]).unwrap();
        let aad = hex(&f["aad"]);
        let mut sealed = hex(&f["ct"]);
        sealed.extend(hex(&f["tag"]));
        let opened = cipher.decrypt(
            &nonce,
            Payload {
                msg: &sealed,
                aad: &aad,
            },
        );
        if valid {
            assert_eq!(opened.unwrap(), hex(&f["msg"]), "tcId {}", test.id);
            let resealed = cipher
                .encrypt(
                    &nonce,
                    Payload {
                        msg: &hex(&f["msg"]),
                        aad: &aad,
                    },
                )
                .unwrap();
            assert_eq!(resealed, sealed, "tcId {}", test.id);
        } else {
            assert!(opened.is_err(), "tcId {} must be rejected", test.id);
        }
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn vectors_wycheproof_chacha20_poly1305() {
    run_wycheproof::<ChaCha20Poly1305>(WYCHEPROOF_CHACHA, 325, 12);
}

#[test]
fn vectors_wycheproof_xchacha20_poly1305() {
    run_wycheproof::<XChaCha20Poly1305>(WYCHEPROOF_XCHACHA, 315, 24);
}

// Golden vectors for kora's own construction.

const RECORD: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";

fn golden_key() -> SecretKey {
    SecretKey::from_bytes(std::array::from_fn(|i| i as u8))
}

fn golden_nonce() -> [u8; 24] {
    std::array::from_fn(|i| 0xA0 + i as u8)
}

/// What the golden file must contain, computed by the current code.
fn golden_now() -> String {
    let key = golden_key();
    let mut out = String::from(
        "# kora golden format vectors (spec 003). Generated by tests/vectors.rs;\n\
         # a change here is a format change and needs a new format version.\n",
    );
    let root = SecretKey::from_bytes([0x42; 32]);
    out += &format!(
        "\n[derive]\nroot = {}\nsync = {}\nbackup = {}\n",
        to_hex(root.expose()),
        to_hex(keys::derive(&root, Purpose::Sync).expose()),
        to_hex(keys::derive(&root, Purpose::Backup).expose()),
    );
    for (name, content, kind) in [
        ("seal-empty", &b""[..], Kind::ChangeBatch),
        (
            "seal-change",
            &b"Seek episode=01 position_ms=754000"[..],
            Kind::ChangeBatch,
        ),
        ("seal-bucket-2k", &[0x5A; 1021][..], Kind::Snapshot),
    ] {
        let payload =
            envelope::seal_with_nonce(&key, 7, RECORD, kind, content, golden_nonce()).unwrap();
        out += &format!(
            "\n[{name}]\nkey = {}\nrk_version = 7\nrecord_name = {RECORD}\nkind = {}\nnonce = {}\ncontent = {}\npayload = {}\n",
            to_hex(key.expose()),
            kind as u8,
            to_hex(&golden_nonce()),
            to_hex(content),
            to_hex(&payload),
        );
    }
    out
}

fn kind(value: &str) -> Kind {
    match value {
        "1" => Kind::ChangeBatch,
        "2" => Kind::Snapshot,
        "3" => Kind::DeviceRegistry,
        "4" => Kind::RecoveryEnvelope,
        "5" => Kind::TombstoneBatch,
        other => panic!("kind {other}"),
    }
}

#[test]
fn vectors_golden_format() {
    let now = golden_now();
    if std::env::var_os("KORA_WRITE_GOLDEN").is_some() {
        let invalid = GOLDEN
            .split_once("\n# Invalid vectors")
            .map(|(_, rest)| rest)
            .unwrap_or("");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/golden.txt");
        std::fs::write(path, format!("{now}\n# Invalid vectors{invalid}")).unwrap();
        return;
    }
    let (valid, _) = GOLDEN
        .split_once("\n# Invalid vectors")
        .expect("invalid section");
    assert_eq!(valid.trim_end(), now.trim_end(), "golden vectors changed");
    // And every stored payload opens to its content.
    for (name, case) in sections(GOLDEN)
        .iter()
        .filter(|(n, _)| n.starts_with("seal-"))
    {
        let key = SecretKey::from_slice(&hex(&case["key"])).unwrap();
        let opened = envelope::open(
            &key,
            7,
            &case["record_name"],
            kind(&case["kind"]),
            &hex(&case["payload"]),
        );
        assert_eq!(opened.unwrap().to_vec(), hex(&case["content"]), "{name}");
    }
}

#[test]
fn vectors_golden_invalid_are_rejected() {
    let all = sections(GOLDEN);
    let base = &all["seal-change"];
    let payload = hex(&base["payload"]);
    let invalid: Vec<_> = all
        .iter()
        .filter(|(n, _)| n.starts_with("invalid-"))
        .collect();
    assert_eq!(invalid.len(), 6, "invalid vectors");
    for (name, case) in invalid {
        let bytes = match case.get("payload") {
            Some(text) => hex(text),
            None => payload.clone(),
        };
        let record = case
            .get("record_name")
            .map(String::as_str)
            .unwrap_or(RECORD);
        let pinned: u32 = case.get("pinned").map(|p| p.parse().unwrap()).unwrap_or(7);
        let result = envelope::open(&golden_key(), pinned, record, kind(&base["kind"]), &bytes);
        let expected = match case["expect"].as_str() {
            "RecordInvalid" => LabError::RecordInvalid,
            "UnknownFormat" => LabError::UnknownFormat,
            "RolledBack" => LabError::RolledBack,
            other => panic!("{other}"),
        };
        assert_eq!(result.map(|_| ()), Err(expected), "{name}");
    }
}
