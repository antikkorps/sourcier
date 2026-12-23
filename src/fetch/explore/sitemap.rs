use super::{gate::Guard, *};
use url::Url;

impl<T: ExploreTransport> Explorer<'_, T> {
    pub(super) fn sitemaps(&mut self) {
        let Some(m) = self.o.sitemaps else { return };
        self.s.mapping = true;
        while !self.expired() {
            let Some(u) = self.s.maps.pop_front() else {
                break;
            };
            self.s.report.maps += 1;
            self.t.begin_page(self.s.deadline);
            match self.map(u, m) {
                Ok(list) => {
                    self.s.report.entries_skipped += list.omitted;
                    for raw in list.locations {
                        if list.index {
                            self.s.add_map(&raw, &self.o)
                        } else {
                            self.enqueue(&raw, 1)
                        }
                    }
                }
                Err(_) => self.s.report.maps_skipped += 1,
            }
        }
        self.s.report.maps_skipped += self.s.maps.len();
        self.s.maps.clear();
        self.s.mapping = false;
    }
    fn map(&mut self, u: Url, m: SitemapLimits) -> Result<xml::List, FetchError<T::Error>> {
        let policy::Retrieved { response: r, .. } = policy::read(
            u.clone(),
            &self.o.fetch,
            self.t,
            &mut Guard(&mut self.s, &self.o),
            &mut self.files,
            Some(m.bytes),
        )?;
        headers::sitemap(&r, m.bytes).map_err(|e| policy::fail(u.as_str(), e))?;
        xml::parse(&r.body, m.entries).ok_or_else(|| {
            policy::fail(
                u.as_str(),
                Refusal::Exploration(Restriction::InvalidSitemap),
            )
        })
    }
}
