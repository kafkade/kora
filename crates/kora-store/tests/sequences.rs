//! Spec 004's generated sequences over `EncryptedStore`: 1,000 seeds, compared
//! with the model after every action, then after the library is reopened.

mod common;

use kora_library::Library;
use kora_library::conformance::model::observe;
use kora_library::conformance::{run_seed, run_seeds};
use kora_store::EncryptedStore;

use common::{TempFolder, key};

const SEEDS: u64 = 1_000;

#[test]
fn generated_sequences_survive_reopening() {
    run_seeds("generated_sequences_survive_reopening", SEEDS, |seed| {
        let folder = TempFolder::new();
        let store = EncryptedStore::create(folder.path(), &key()).unwrap();
        let (library, snapshot) = run_seed(seed, Library::new(store));
        drop(library);
        let reopened = Library::new(EncryptedStore::open(folder.path(), &key()).unwrap());
        assert_eq!(
            observe(&reopened),
            snapshot,
            "failing seed {seed}: state differs after reopening"
        );
    });
}
