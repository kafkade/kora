//! Title folding, used both to sort shows and to search (research R10).

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_normalizer::properties::CanonicalCombiningClassMapBorrowed;

use crate::model::SEARCH_EPISODE_LIMIT;
use crate::store::{LibraryStore, ShowRecord};
use crate::{EpisodeView, Library, LibraryError};

/// Shows and episodes whose titles match a search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchResults {
    /// Every matching show, by folded title.
    pub shows: Vec<ShowRecord>,
    /// At most 200 matching episodes, by show, then newest first.
    pub episodes: Vec<EpisodeView>,
    /// How many episodes matched in all.
    pub total_episodes: usize,
}

impl<S: LibraryStore> Library<S> {
    /// Find shows and episodes whose folded title contains the folded `text`.
    /// Text that folds to nothing finds nothing.
    pub fn search(&self, text: &str) -> Result<SearchResults, LibraryError> {
        let hits = self.store.search(&fold(text), SEARCH_EPISODE_LIMIT)?;
        Ok(SearchResults {
            shows: hits.shows,
            episodes: hits.episodes.into_iter().map(EpisodeView::from).collect(),
            total_episodes: hits.total_episodes,
        })
    }
}

/// Fold a title for sorting and searching: compatibility decomposition,
/// lowercase, accents (combining marks) removed, whitespace trimmed and
/// collapsed. "Épisode  DEUX" folds to "episode deux". Letters such as "ø"
/// and "ß" have no accent to remove, so they stay as they are.
pub fn fold(text: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfkd().normalize(text);
    let combining = CanonicalCombiningClassMapBorrowed::new();
    let lower: String = decomposed
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|character| combining.get_u8(*character) == 0)
        .collect();
    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}
