//! Table B of contracts/launch.md: what `EncryptedStore::create` and
//! `EncryptedStore::open` do with what `kafkade_store::inspect` found at the
//! library's path (research R46, R51). Pure functions over the report; they
//! read only the fields data-model.md "Inspection, as kora reads it" lists.

use kafkade_store::{
    Database, Inspection, JournalFormat, KeyCheckState, MigrationSet, OpenError, RepairReason,
    Standing,
};

use crate::Refusal;

/// What `open` does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenDecision {
    /// B11: roll the journal back, then inspect again.
    RollBack,
    /// B16: open and maintain; `migrate` for a library part way through the set.
    Accept {
        migrate: bool,
    },
    Refuse(Refusal),
}

/// B2 to B4: create only where none of the library's files is (vault format;
/// FR-004). Leftovers don't count.
pub(crate) fn decide_create(found: &Inspection) -> Result<(), Refusal> {
    if found.present.log || found.present.log_index {
        return Err(Refusal::NotKoraLibrary);
    }
    if !found.present.any_library_file() && found.database == Database::Absent {
        Ok(())
    } else {
        Err(Refusal::AlreadyExists)
    }
}

/// B2 and B5 to B16, in order: the first matching row decides.
pub(crate) fn decide_open(found: &Inspection, set: &MigrationSet) -> OpenDecision {
    use OpenDecision::Refuse;
    if found.present.log || found.present.log_index {
        return Refuse(Refusal::NotKoraLibrary);
    }
    match found.database {
        Database::Absent => Refuse(Refusal::LibraryMissing),
        Database::NotAFile => Refuse(Refusal::UnexpectedFiles),
        Database::NotEncrypted => Refuse(Refusal::NotEncrypted),
        Database::DoesntOpen(error) => Refuse(match error {
            OpenError::ProbablyWrongKey => Refusal::WrongKey,
            OpenError::ProbablyDamaged => Refusal::Damaged,
            OpenError::WrongKeyOrDamaged => Refusal::WrongKeyOrDamaged,
            _ => Refusal::Failed,
        }),
        Database::NeedsRepair(RepairReason::LogIndex) => Refuse(Refusal::NotKoraLibrary),
        Database::NeedsRepair(RepairReason::RollbackJournal) => {
            if found.key_check == Some(KeyCheckState::Matches) {
                OpenDecision::RollBack
            } else {
                Refuse(Refusal::NeedsRepair)
            }
        }
        Database::Readable(header) => {
            if header.journal == JournalFormat::WriteAhead {
                return Refuse(Refusal::NotKoraLibrary);
            }
            let migrate = match header.standing(set) {
                Ok(Standing::Complete { .. }) => false,
                Ok(Standing::PartWay { .. }) => true,
                Ok(Standing::Newer { .. }) => return Refuse(Refusal::NewerKora),
                Ok(
                    Standing::NotStarted
                    | Standing::AnotherSet
                    | Standing::UnmarkedNotEmpty
                    | Standing::UnmarkedNumbered { .. },
                ) => return Refuse(Refusal::NotKoraLibrary),
                Ok(_) | Err(_) => return Refuse(Refusal::Failed),
            };
            if found.key_check == Some(KeyCheckState::Unsupported) {
                Refuse(Refusal::NewerKora)
            } else {
                OpenDecision::Accept { migrate }
            }
        }
        _ => Refuse(Refusal::Failed),
    }
}

/// After B11's rollback, the second inspection decides from B12 to B16; one
/// that isn't readable is `Failed`.
pub(crate) fn decide_after_rollback(found: &Inspection, set: &MigrationSet) -> OpenDecision {
    if !matches!(found.database, Database::Readable(_)) {
        return OpenDecision::Refuse(Refusal::Failed);
    }
    decide_open(found, set)
}
