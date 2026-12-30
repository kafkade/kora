//! kora's migration set, `kora-library` (data-model.md § Database schema). Its
//! step number is kora's data version. A library is created at the set's last
//! step, and opening migrates a library part way through it (research R47).

use kafkade_store::{Migration, MigrationSet};

/// Step 1's SQL. A released step never changes; a change is a new step
/// (research R4).
pub(crate) const INITIAL_SCHEMA: &str = include_str!("../migrations/001_initial_schema.sql");

static STEPS: &[Migration] = &[Migration {
    step: 1,
    name: "initial_schema",
    sql: INITIAL_SCHEMA,
}];

/// The set every kora library belongs to. Its name marks the file and never
/// changes.
pub static SET: MigrationSet = MigrationSet::new("kora-library", STEPS);
