//! What a hit shows, read for the hits given and for nothing else.

use super::open::Indexed;
use crate::store::{Counted, Found, Source};
use crate::{Error, Hit};

impl Indexed {
    pub(crate) fn counted(&self, hits: &[Hit]) -> Result<Vec<Counted>, Error> {
        let counted = |hit: &Hit| {
            let number = hit.passage as u32;
            let (page, passage) = self.passage(number)?;
            let row = self.source(page)?;
            let page = Source {
                url: row.url,
                title: row.title,
                retrieved_at: row.retrieved_at,
                page_sha256: row.page_sha256,
            };
            let also = self.same(number)?.1.max(1) as usize - 1;
            let found = Found {
                page,
                passage,
                score: hit.score,
            };
            Ok(Counted { found, also })
        };
        hits.iter().map(counted).collect()
    }
}
