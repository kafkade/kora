//! SC-004: generated sequences of actions, compared after every action with
//! the separate model in `kora_library::conformance::model`. Every tenth seed
//! runs up to 200 actions and the others up to 50.

mod common;

use kora_library::conformance::{run_seed, run_seeds};
use kora_library::{Library, MemoryStore};

const SEEDS: u64 = 10_000;

#[test]
fn generated_sequences_match_the_model() {
    run_seeds("generated_sequences_match_the_model", SEEDS, |seed| {
        run_seed(seed, Library::new(MemoryStore::new()));
    });
}
