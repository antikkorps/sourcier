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
/// Hosts eligible before resolution on every hop.
pub enum Scope {
    /// Only admitted seed hosts.
    Seeds,
    /// Explicit host names without scheme or port.
    Hosts(Vec<String>),
    /// All hosts subject to stage 2.
    Anywhere,
}
#[derive(Clone, Copy, Debug)]
/// Separate positive bounds for opt-in sitemap discovery.
pub struct SitemapLimits {
    /// Maximum files including indexes and failed attempts.
    pub files: usize,
    /// Raw bytes per file.
    pub bytes: usize,
    /// Locations considered per file.
    pub entries: usize,
}
#[derive(Clone, Debug)]
/// Run-wide limits and optional discovery policies.
pub struct ExploreOptions {
    /// Existing single-page policy.
    pub fetch: FetchLimits,
    /// Allowed hosts.
    pub scope: Scope,
    /// Total candidate attempts including failures.
    pub pages: usize,
    /// Attempts per host, charged once per page chain.
    pub per_host: usize,
    /// Simultaneous candidates, at least the page budget.
    pub pending: usize,
    /// Maximum link distance from a seed.
    pub depth: usize,
    /// Whole run including waits and caller pauses.
    pub budget: Duration,
    /// Minimum interval between requests to one host.
    pub delay: Duration,
    /// Larger robots delays retire the host.
    pub ceiling: Duration,
    /// Also follow nofollow, ugc and sponsored links.
    pub follow_marked: bool,
    /// Optional sitemap discovery, disabled by default.
    pub sitemaps: Option<SitemapLimits>,
}
impl ExploreOptions {
    /// Use seed hosts, one second spacing and ten pending slots per page.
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
/// Why exploration ended.
pub enum End {
    #[default]
    /// No eligible candidates remain.
    Exhausted,
    /// More candidates remain than the page budget permits.
    Pages,
    /// The deadline passed or the required wait cannot fit.
    Time,
    /// The caller stopped with eligible candidates remaining.
    Caller,
}
#[derive(Debug, Default)]
/// Aggregate counts without documents or response bodies.
pub struct Report {
    /// Run termination reason.
    pub end: End,
    /// Candidates started, including any interrupted by time.
    pub attempts: usize,
    /// First occurrences delivered.
    pub documents: usize,
    /// Failed page attempts reported.
    pub failures: usize,
    /// Repeated byte digests.
    pub duplicates: usize,
    /// Unique candidates still queued.
    pub pending: usize,
    /// Occurrences that could not fit in the queue.
    pub overflow: usize,
    /// Excluded discoveries or queued entries on retired hosts.
    pub excluded: usize,
    /// URL occurrences rejected at admission for a disabled scheme.
    pub scheme: usize,
    /// URL occurrences rejected at admission for a disabled port.
    pub port: usize,
    /// Malformed, credential-bearing or overlong URL occurrences at admission.
    pub invalid_url: usize,
    /// Discoveries beyond the depth limit.
    pub too_deep: usize,
    /// Entries removed by the caller.
    pub discarded: usize,
    /// Candidates pruned by per-host quotas.
    pub host_limit: usize,
    /// Hosts retired for this run and the cause.
    pub stopped: BTreeMap<String, Stop>,
    /// Sitemap files attempted.
    pub maps: usize,
    /// Skipped or rejected sitemap files and declarations.
    pub maps_skipped: usize,
    /// Excess locations in valid files.
    pub entries_skipped: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Cause of host retirement.
pub enum Stop {
    /// Invalid delay syntax.
    Malformed,
    /// Delay exceeds the duration representation.
    Overflow,
    /// Delay exceeds the caller ceiling.
    OverCeiling,
    /// HTTP 429 or 503.
    Status(u16),
}
#[derive(Debug)]
/// One page attempt, with ownership transferred to the caller.
pub enum Event<E> {
    /// First successful occurrence of these bytes.
    Page(Document),
    /// Final URL and the first final URL with the same bytes.
    Duplicate { url: String, first: String },
    /// Local refusal or transport failure.
    Failure(FetchError<E>),
}
/// A pending choice. IDs are local to an exploration.
pub struct Candidate {
    key: String,
    host: String,
    /// Stable selection ID.
    pub id: usize,
    /// Canonical candidate address.
    pub url: String,
    /// Link distance from a starting URL.
    pub depth: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Additional refusal during exploration.
pub enum Restriction {
    /// Outside the selected hosts.
    Scope,
    /// Host quota spent.
    HostLimit,
    /// Host retired.
    Stopped(Stop),
    /// Already attempted in this exploration.
    Visited,
    /// No time left for a compliant request.
    Deadline,
    /// Unsupported sitemap syntax.
    InvalidSitemap,
}
mod driver;
mod gate;
pub use driver::*;
mod queue;
mod sitemap;
mod xml;
