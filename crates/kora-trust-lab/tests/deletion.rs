//! Deletion rules (FR-020, contracts/deletion-matrix.md "Rules").

use std::fs;

use kora_trust_lab::SecretKey;
use kora_trust_lab::merge::{Op, Replica};
use kora_trust_lab::vault::{self, Vault};

mod common;
use common::tempfile_dir;

const SHOW: [u8; 16] = [0x10; 16];
const EP1: [u8; 16] = [0x21; 16];
const EP2: [u8; 16] = [0x22; 16];

#[test]
fn deletion_local_wipe_never_claims_cloud() {
    let dir = tempfile_dir();
    let path = dir.path().join("vault.db");
    Vault::create(&path, &SecretKey::from_bytes([1; 32]))
        .unwrap()
        .close()
        .unwrap();
    let report = vault::wipe(&path).unwrap();
    assert!(report.local_removed);
    assert!(
        !report.cloud_deleted,
        "a local wipe reported a cloud deletion"
    );
    // Restartable: wiping again succeeds and still claims nothing remote.
    assert_eq!(vault::wipe(&path).unwrap(), report);
}

#[test]
fn deletion_marker_blocks_reupload() {
    let (mut a, mut b) = (Replica::new([1; 16]), Replica::new([2; 16]));
    b.make(Op::Subscribe { show: SHOW });
    let marker = a.make(Op::CloudDeleted);
    assert!(b.may_upload(false));
    b.apply(&marker);
    assert!(
        !b.may_upload(false),
        "a device that saw the marker would upload again"
    );
    assert!(
        b.may_upload(true),
        "the listener's explicit choice is honoured"
    );
}

#[test]
fn deletion_offline_device_does_not_resurrect() {
    let (mut a, mut b) = (Replica::new([1; 16]), Replica::new([2; 16]));
    a.make(Op::Subscribe { show: SHOW });
    a.make(Op::QueueInsert {
        episode: EP1,
        index: "m".into(),
    });
    a.make(Op::QueueInsert {
        episode: EP2,
        index: "n".into(),
    });
    for change in a.log() {
        b.apply(&change);
    }
    // B goes offline and keeps editing the things A then deletes.
    b.make(Op::QueueMove {
        episode: EP1,
        index: "c".into(),
    });
    a.make(Op::Unsubscribe { show: SHOW });
    a.make(Op::QueueRemove { episode: EP1 });
    // B returns: its old edits arrive at A, A's deletions arrive at B.
    for change in b.log() {
        a.apply(&change);
    }
    for change in a.log() {
        b.apply(&change);
    }
    for replica in [&a, &b] {
        assert!(replica.state().subscriptions.is_empty());
        assert_eq!(replica.state().queue, vec![EP2]);
    }
}

#[test]
fn deletion_audio_mapping_removed() {
    let dir = tempfile_dir();
    let audio = dir.path().join("audio");
    fs::create_dir(&audio).unwrap();
    let vault = Vault::create(
        &dir.path().join("vault.db"),
        &SecretKey::from_bytes([1; 32]),
    )
    .unwrap();
    for (name, episode) in [("a1f0.m4a", EP1), ("b2e1.m4a", EP2)] {
        fs::write(audio.join(name), b"synthetic audio").unwrap();
        vault.add_audio(name, episode).unwrap();
    }
    // A name that can't be removed as a file (a non-empty directory) fails,
    // is listed, and keeps its mapping.
    fs::create_dir_all(audio.join("stuck.m4a/inner")).unwrap();
    vault.add_audio("stuck.m4a", EP2).unwrap();
    let result = vault
        .delete_audio(
            &audio,
            &["a1f0.m4a".into(), "b2e1.m4a".into(), "stuck.m4a".into()],
        )
        .unwrap();
    assert_eq!(result.removed, 2);
    assert_eq!(result.failed, vec!["stuck.m4a".to_owned()]);
    assert!(!audio.join("a1f0.m4a").exists());
    assert_eq!(vault.audio_entries().unwrap(), vec!["stuck.m4a".to_owned()]);
    // Restartable: retrying after the obstacle is gone finishes the job.
    fs::remove_dir_all(audio.join("stuck.m4a")).unwrap();
    fs::write(audio.join("stuck.m4a"), b"synthetic audio").unwrap();
    let retry = vault.delete_audio(&audio, &["stuck.m4a".into()]).unwrap();
    assert_eq!((retry.removed, retry.failed.len()), (1, 0));
    assert!(vault.audio_entries().unwrap().is_empty());
}
