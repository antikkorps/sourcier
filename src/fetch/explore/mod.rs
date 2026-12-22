//! Streaming exploration with bounded state.
use super::*;
use std::{collections::BTreeMap, time::Duration};
/// Monotonic time in one clock domain, including time spent inside transport calls.
pub trait ExploreTransport: Transport {
    /// Time since this transport's clock origin.
    fn elapsed(&self) -> Duration;
    /// Reset per-fetch resources and cap all operations at this absolute deadline.
    fn begin_page(&mut self, deadline: Duration);
    /// Wait for an absolute instant or return an error on page timeout.
    fn wait_until(&mut self, target: Duration) -> Result<(), Self::Error>;
}
#[derive(Clone, Debug)]
pub enum Scope {
    Seeds,
    Hosts(Vec<String>),
    Anywhere,
}
#[derive(Clone, Copy, Debug)]
pub struct SitemapLimits {
    pub files: usize,
    pub bytes: usize,
    pub entries: usize,
}
#[derive(Clone, Debug)]
pub struct ExploreOptions {
    pub fetch: FetchLimits,
    pub scope: Scope,
    pub pages: usize,
    pub per_host: usize,
    pub pending: usize,
    pub depth: usize,
    pub budget: Duration,
    pub delay: Duration,
    pub ceiling: Duration,
    pub follow_marked: bool,
    pub sitemaps: Option<SitemapLimits>,
}
impl ExploreOptions {
    pub fn new(fetch: FetchLimits, pages: usize, budget: Duration) -> Self {
        Self {
            fetch,
            scope: Scope::Seeds,
            pages,
            per_host: usize::MAX,
            pending: pages.saturating_mul(10),
            depth: usize::MAX,
            budget,
            delay: Duration::from_secs(1),
            ceiling: Duration::from_secs(60),
            follow_marked: false,
            sitemaps: None,
        }
    }
}
#[derive(Debug, Default, PartialEq, Eq)]
pub enum End {
    #[default]
    Exhausted,
    Pages,
    Time,
    Caller,
}
#[derive(Debug, Default)]
pub struct Report {
    pub end: End,
    pub attempts: usize,
    pub documents: usize,
    pub failures: usize,
    pub duplicates: usize,
    pub pending: usize,
    pub overflow: usize,
    pub excluded: usize,
    pub too_deep: usize,
    pub discarded: usize,
    pub host_limit: usize,
    pub stopped: BTreeMap<String, Stop>,
    pub maps: usize,
    pub maps_skipped: usize,
    pub entries_skipped: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Malformed,
    Overflow,
    OverCeiling,
    Status(u16),
}
#[derive(Debug)]
pub enum Event<E> {
    Page(Document),
    Duplicate { url: String, first: String },
    Failure(FetchError<E>),
}
pub struct Candidate {
    key: String,
    host: String,
    overlong: bool,
    pub id: usize,
    pub url: String,
    pub depth: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restriction {
    Scope,
    HostLimit,
    Stopped(Stop),
    Visited,
    Deadline,
    InvalidSitemap,
}
mod driver;
mod gate;
pub use driver::*;
mod queue;
mod sitemap;
mod xml;
