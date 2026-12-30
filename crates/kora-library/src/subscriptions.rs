//! OPML import and export, through `kora-feed`'s reader and writer.

use kora_feed::opml::{
    EntryRef, PrivateFeeds, Skipped, SubscriptionEntry, export_opml, import_opml,
};

use crate::change::Op;
use crate::model::{FeedAddress, LastRefresh, Show, ShowId};
use crate::store::LibraryStore;
use crate::{IdSource, Ids, Library, LibraryError, show_title};

/// What importing a file would do. Built from the file's bytes, never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportSummary {
    /// Shows that would be added, in file order.
    pub new: Vec<EntryRef>,
    /// Entries already in the library, or repeated in the file.
    pub already_present: Vec<EntryRef>,
    /// Entries that can't be imported, with the reason.
    pub skipped: Vec<Skipped>,
}

impl<S: LibraryStore> Library<S> {
    /// Summarize an OPML file without changing anything.
    pub fn import_summary(&self, opml: &[u8]) -> Result<ImportSummary, LibraryError> {
        let report = import_opml(opml, &self.addresses()?).map_err(LibraryError::Opml)?;
        Ok(ImportSummary {
            new: report
                .imported
                .into_iter()
                .map(|entry| EntryRef {
                    position: entry.position,
                    title: entry.title,
                })
                .collect(),
            already_present: report.duplicates,
            skipped: report.skipped,
        })
    }

    /// Add a show for each new entry, in file order, titled from the file and
    /// never read. Existing shows are untouched. Returns the added shows' IDs,
    /// in file order.
    pub fn import(&self, opml: &[u8], ids: &mut dyn IdSource) -> Result<Vec<ShowId>, LibraryError> {
        self.change(|store, plan| {
            let existing = addresses(store)?;
            let report = import_opml(opml, &existing).map_err(LibraryError::Opml)?;
            let mut ids = Ids::new(ids);
            let mut added = Vec::with_capacity(report.imported.len());
            for entry in report.imported {
                let id = ids.show(store)?;
                plan.batch.write_shows.push(Show {
                    id,
                    title: show_title(&entry.title),
                    description: String::new(),
                    address: entry.address,
                    previous_addresses: Vec::new(),
                    podcast_guid: None,
                    last_refresh: LastRefresh::NeverRead,
                });
                plan.op(Op::Subscribe { show: id });
                added.push(id);
            }
            Ok(added)
        })
    }

    /// Titles of the shows whose addresses carry a credential, by title, so
    /// the listener can choose before exporting.
    pub fn private_export_titles(&self) -> Result<Vec<String>, LibraryError> {
        Ok(self
            .shows()?
            .into_iter()
            .filter(|record| record.show.address.is_private())
            .map(|record| record.show.title)
            .collect())
    }

    /// OPML with every show by title, with its current title and address.
    /// Private shows are written only with [`PrivateFeeds::Include`].
    pub fn export(&self, private: PrivateFeeds) -> Result<String, LibraryError> {
        let entries: Vec<SubscriptionEntry> = self
            .shows()?
            .into_iter()
            .enumerate()
            .map(|(offset, record)| SubscriptionEntry {
                position: offset + 1,
                title: record.show.title,
                address: record.show.address,
            })
            .collect();
        Ok(export_opml(&entries, private))
    }

    fn addresses(&self) -> Result<Vec<FeedAddress>, LibraryError> {
        addresses(&self.store)
    }
}

/// Every current and previous address in the library.
fn addresses(store: &impl LibraryStore) -> Result<Vec<FeedAddress>, LibraryError> {
    Ok(store
        .shows()?
        .into_iter()
        .flat_map(|record| {
            std::iter::once(record.show.address).chain(record.show.previous_addresses)
        })
        .collect())
}
