//! The time rule (docs/SPEC.md): what a search will read of the lists,
//! known from the dictionary's rows alone, and refused over the caller's
//! limit before a list is read.

use super::open::{Indexed, Word};
use crate::Error;

/// A clause's rows, or nothing when the store does not hold one of its
/// words: the clause then matches nothing, and none of its lists is read.
pub(super) type Rows = Option<Vec<Word>>;

impl Indexed {
    fn rows(&self, clause: &[String]) -> Result<Rows, Error> {
        clause.iter().map(|word| self.find(word)).collect()
    }

    /// The rows of every clause, once the search is known to be within the
    /// work allowed; or nothing when no passage can match, every clause
    /// being asked and the store not holding one: no list is read then.
    pub(super) fn allowed(
        &self,
        clauses: &[Vec<String>],
        all: bool,
    ) -> Result<Option<Vec<Rows>>, Error> {
        let found = clauses.iter().map(|clause| self.rows(clause));
        let found = found.collect::<Result<Vec<Rows>, Error>>()?;
        if all && found.iter().any(Option::is_none) {
            return Ok(None);
        }
        let cost = |rows: &Vec<Word>| {
            let places = rows.len() > 1;
            let each = rows.iter().map(|word| word.work(places));
            each.fold(0_u64, u64::saturating_add)
        };
        let costs = found.iter().flatten().map(cost);
        let work = costs.fold(0_u64, u64::saturating_add);
        match work > self.limits.work as u64 {
            true => Err(Error::TooMuchWork {
                limit: self.limits.work,
                work: usize::try_from(work).unwrap_or(usize::MAX),
            }),
            false => Ok(Some(found)),
        }
    }
}
