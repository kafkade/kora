//! Up Next positions as fractional index strings (ADR-013), so inserting or
//! moving one entry changes only that entry's index.
//!
//! Indexes are strings of base-62 digits in ASCII order. None ends in the
//! smallest digit, so there is always room before any index.

use crate::change::Op;
use crate::model::{EpisodeId, QueueEntry};
use crate::store::LibraryStore;
use crate::{EpisodeView, Library, LibraryError, Plan, record};

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// An index strictly between `before` and `after`. `None` stands for the start
/// or the end of the queue. `before` must sort strictly before `after`.
pub fn between(before: Option<&str>, after: Option<&str>) -> String {
    match (before, after) {
        (Some(before), None) => step_up(before.as_bytes()),
        (None, Some(after)) => step_down(after.as_bytes()),
        (before, after) => midpoint(before.unwrap_or("").as_bytes(), after.map(str::as_bytes)),
    }
}

/// The shortest step after `a`: its first digit that can rise, raised by one.
/// Repeated additions at the end grow by one digit about every 30.
fn step_up(a: &[u8]) -> String {
    match a.iter().position(|byte| digit(*byte) + 1 < DIGITS.len()) {
        Some(at) => with_digit(&a[..at], digit(a[at]) + 1),
        None => midpoint(a, None),
    }
}

/// The shortest step before `b`: its first digit that can fall without
/// ending in the smallest digit, lowered by one.
fn step_down(b: &[u8]) -> String {
    match b.iter().position(|byte| digit(*byte) >= 2) {
        Some(at) => with_digit(&b[..at], digit(b[at]) - 1),
        None => midpoint(&[], Some(b)),
    }
}

fn with_digit(prefix: &[u8], value: usize) -> String {
    let mut result = String::from_utf8_lossy(prefix).into_owned();
    result.push(char::from(DIGITS[value]));
    result
}

fn digit(byte: u8) -> usize {
    DIGITS.iter().position(|digit| *digit == byte).unwrap_or(0)
}

fn midpoint(a: &[u8], b: Option<&[u8]>) -> String {
    if let Some(b) = b {
        let shared = (0..b.len())
            .take_while(|&n| a.get(n).copied().unwrap_or(DIGITS[0]) == b[n])
            .count();
        if shared > 0 {
            let mut prefix = String::from_utf8_lossy(&b[..shared]).into_owned();
            prefix.push_str(&midpoint(
                a.get(shared..).unwrap_or(&[]),
                Some(&b[shared..]),
            ));
            return prefix;
        }
    }
    let low = a.first().map_or(0, |byte| digit(*byte));
    let high = b.map_or(DIGITS.len(), |b| {
        b.first().map_or(DIGITS.len(), |byte| digit(*byte))
    });
    if high - low > 1 {
        return char::from(DIGITS[(low + high).div_ceil(2)]).to_string();
    }
    if let Some(b) = b
        && b.len() > 1
    {
        return char::from(b[0]).to_string();
    }
    let mut result = char::from(DIGITS[low]).to_string();
    result.push_str(&midpoint(a.get(1..).unwrap_or(&[]), None));
    result
}

impl<S: LibraryStore> Library<S> {
    /// Up Next, in order.
    pub fn up_next(&self) -> Result<Vec<EpisodeView>, LibraryError> {
        self.store
            .queue()?
            .into_iter()
            .map(|entry| Ok(record(&self.store, entry.episode)?.into()))
            .collect()
    }

    /// Put the episode first, moving it if it's already queued.
    pub fn play_next(&self, episode: EpisodeId) -> Result<(), LibraryError> {
        self.queue_change(episode, |queue, plan, queued| {
            if queue.first().is_some_and(|first| first.episode == episode) {
                return Ok(());
            }
            let index = between(None, queue.first().map(QueueEntry::index));
            place(plan, episode, index, queued);
            Ok(())
        })
    }

    /// Put the episode last, moving it if it's already queued.
    pub fn add_to_end(&self, episode: EpisodeId) -> Result<(), LibraryError> {
        self.queue_change(episode, |queue, plan, queued| {
            if queue.last().is_some_and(|last| last.episode == episode) {
                return Ok(());
            }
            let index = between(queue.last().map(QueueEntry::index), None);
            place(plan, episode, index, queued);
            Ok(())
        })
    }

    /// Move a queued episode before another queued one, or to the end when
    /// `before` is `None`. Only the moved entry's index changes.
    pub fn move_in_up_next(
        &self,
        episode: EpisodeId,
        before: Option<EpisodeId>,
    ) -> Result<(), LibraryError> {
        self.queue_change(episode, |queue, plan, queued| {
            if !queued {
                return Err(LibraryError::NotFound);
            }
            let at = queue.iter().position(|entry| entry.episode == episode);
            let others: Vec<&QueueEntry> = queue
                .iter()
                .filter(|entry| entry.episode != episode)
                .collect();
            let target = match before {
                Some(before) if before == episode => return Ok(()),
                Some(before) => others
                    .iter()
                    .position(|entry| entry.episode == before)
                    .ok_or(LibraryError::NotFound)?,
                None => others.len(),
            };
            if at == Some(target) {
                return Ok(());
            }
            let index = between(
                target.checked_sub(1).map(|i| others[i].index()),
                others.get(target).map(|entry| entry.index()),
            );
            plan.op(Op::QueueMove { episode, index });
            Ok(())
        })
    }

    /// Take the episode out of Up Next. Played state and position stay.
    pub fn remove_from_up_next(&self, episode: EpisodeId) -> Result<(), LibraryError> {
        self.queue_change(episode, |_, plan, queued| {
            if queued {
                plan.op(Op::QueueRemove { episode });
            }
            Ok(())
        })
    }

    /// Plan a queue change from the current queue and whether `episode`,
    /// which must exist, is in it.
    fn queue_change(
        &self,
        episode: EpisodeId,
        plan: impl FnOnce(&[QueueEntry], &mut Plan, bool) -> Result<(), LibraryError>,
    ) -> Result<(), LibraryError> {
        self.change(|store, planned| {
            let queued = record(store, episode)?.is_queued();
            plan(&store.queue()?, planned, queued)
        })
    }
}

fn place(plan: &mut Plan, episode: EpisodeId, index: String, queued: bool) {
    if queued {
        plan.op(Op::QueueMove { episode, index });
    } else {
        plan.op(Op::QueueInsert { episode, index });
    }
}

#[cfg(test)]
mod tests {
    use super::between;

    #[test]
    fn indexes_sort_between_their_neighbours() {
        let mut queue = vec![between(None, None)];
        for step in 0..500 {
            let at = (step * 7919) % (queue.len() + 1);
            let before = at.checked_sub(1).map(|i| queue[i].as_str());
            let after = queue.get(at).map(String::as_str);
            let index = between(before, after);
            assert!(
                before.is_none_or(|before| before < index.as_str()),
                "{before:?} {index}"
            );
            assert!(
                after.is_none_or(|after| index.as_str() < after),
                "{index} {after:?}"
            );
            assert!(!index.ends_with('0'), "{index}");
            queue.insert(at, index);
        }
    }

    #[test]
    fn repeated_inserts_at_either_end_stay_short() {
        let mut first = between(None, None);
        let mut last = first.clone();
        for _ in 0..200 {
            first = between(None, Some(&first));
            last = between(Some(&last), None);
        }
        assert!(first.len() <= 10 && last.len() <= 10, "{first} {last}");
    }
}
