use super::check::valid;
use super::file::{self, io};
use super::lock::{self, StoreLock};
use super::scratch;
use super::{FILE, Page, SCRATCH, v2};
use crate::{Error, Settings};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The one writer of a store. What it is given is kept in memory until
/// `commit`; dropping it before leaves the store as it was.
pub struct Writer {
    /// Absolute, resolved once: the store a writer locked is the one it
    /// writes to, wherever the process goes afterwards.
    dir: PathBuf,
    settings: Settings,
    /// In reading order; a page replaced or removed leaves a hole, so that
    /// neither costs a pass over the others. Holes are closed before they
    /// outnumber the pages.
    pages: Vec<Option<Page>>,
    /// Where each live page is. Only looked up, never walked.
    at: HashMap<String, usize>,
    /// The live passages and the bytes their file takes before its lists,
    /// counted as pages come and go: a limit they pass is refused when a
    /// page is given, the file's whole size at commit.
    passages: usize,
    bytes: usize,
    // Held for the writer's lifetime; StoreLock releases it explicitly.
    _lock: StoreLock,
}

/// Where a commit stands, for the tests that stop it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    HalfWritten,
    Flushed,
    Renamed,
}

impl Writer {
    /// Takes the store for writing, creating it if nothing is there.
    ///
    /// A writer is given the accent rule with the limits, where a reader
    /// is given limits only: the first commit of a store fixes its rule,
    /// so a writer must say which, and a store that exists under the other
    /// rule is refused (`Error::AccentsDiffer`), not rewritten. A reader
    /// has no rule to choose: it takes the store's.
    pub fn open(dir: &Path, settings: &Settings) -> Result<Self, Error> {
        // An empty store is a file too: a limit that cannot hold it would let
        // a commit write what no one could open again.
        settings.limits.usable()?;
        if v2::HEAD > settings.limits.store_bytes {
            return Err(Error::StoreTooLarge {
                limit: settings.limits.store_bytes,
                bytes: v2::HEAD,
            });
        }
        fs::create_dir_all(dir).map_err(io("creating the store's directory"))?;
        let dir = fs::canonicalize(dir).map_err(io("resolving the store's directory"))?;
        let _lock = lock::acquire(&dir)?;
        // Left by a writer killed before its rename: never part of the store.
        scratch::clear(&dir)?;
        let pages = file::load_pages(&dir, settings)?;
        let mut writer = Self {
            dir,
            settings: *settings,
            pages: Vec::new(),
            at: HashMap::new(),
            passages: 0,
            bytes: v2::HEAD,
            _lock,
        };
        for page in pages {
            let size = v2::size(&page).ok_or(Error::Overflow)?;
            writer.put(page, size);
        }
        Ok(writer)
    }

    fn put(&mut self, page: Page, size: usize) {
        self.passages += page.passages.len();
        self.bytes += size;
        self.at.insert(page.url.clone(), self.pages.len());
        self.pages.push(Some(page));
    }

    /// Puts a page last, in place of what was kept under the same URL. A
    /// page with no passage is taken out. Refused, with nothing changed,
    /// when the store would pass a limit.
    pub fn replace(&mut self, page: Page) -> Result<(), Error> {
        let limits = self.settings.limits;
        valid(&page, &limits)?;
        let size = v2::size(&page).ok_or(Error::Overflow)?;
        let old = self.at.get(&page.url).and_then(|&i| self.pages[i].as_ref());
        let (had, took) = old.map_or((0, 0), |p| (p.passages.len(), v2::size(p).unwrap_or(0)));
        let kept = if page.passages.is_empty() { 0 } else { size };
        let passages = self.passages - had + page.passages.len();
        let bytes = (self.bytes - took)
            .checked_add(kept)
            .ok_or(Error::Overflow)?;
        if passages > limits.passages {
            return Err(Error::TooManyPassages {
                limit: limits.passages,
                passages,
            });
        }
        if bytes > limits.store_bytes {
            return Err(Error::StoreTooLarge {
                limit: limits.store_bytes,
                bytes,
            });
        }
        self.take_out(&page.url);
        if !page.passages.is_empty() {
            self.put(page, size);
        }
        Ok(())
    }

    /// The URLs of the pages held, in reading order.
    pub fn urls(&self) -> impl Iterator<Item = &str> {
        self.pages.iter().flatten().map(|p| p.url.as_str())
    }

    /// Takes out the page read at `url`, if there is one. An address the
    /// store could not keep is refused as it is when a page is given: a
    /// removal is bounded like every other call.
    pub fn remove(&mut self, url: &str) -> Result<(), Error> {
        if url.len() > self.settings.limits.url_bytes {
            return Err(Error::UrlTooLong {
                limit: self.settings.limits.url_bytes,
                bytes: url.len(),
            });
        }
        if url.is_empty() {
            return Err(Error::InvalidPage("its URL is empty"));
        }
        self.take_out(url);
        Ok(())
    }

    fn take_out(&mut self, url: &str) {
        if let Some(page) = self.at.remove(url).and_then(|i| self.pages[i].take()) {
            self.passages -= page.passages.len();
            self.bytes -= v2::size(&page).unwrap_or(0);
        }
        if self.pages.len() > 2 * self.at.len() + 16 {
            self.close_holes();
        }
    }

    /// Keeps the live pages only, in their order, and finds them again.
    fn close_holes(&mut self) {
        self.pages.retain(Option::is_some);
        self.at.clear();
        for (i, page) in self.pages.iter().flatten().enumerate() {
            self.at.insert(page.url.clone(), i);
        }
    }

    /// Makes what was given the store's state, whole: written beside the
    /// old file, flushed to the disk, then renamed over it. The rename is
    /// the commit; before it the old state stands, after it the new one.
    /// If an old scratch file cannot be cleared, returns `Error::Io` before
    /// publishing the new state.
    pub fn commit(&mut self) -> Result<(), Error> {
        self.commit_until(&mut |_| {})
    }

    /// `commit`, saying where it stands at each step.
    pub(crate) fn commit_until(&mut self, reached: &mut dyn FnMut(Step)) -> Result<(), Error> {
        self.close_holes();
        let live: Vec<&Page> = self.pages.iter().flatten().collect();
        let bytes = v2::encode(&live, self.settings.accents)?;
        // The lists' size is known once they are built: over the limit,
        // nothing is written and the store stays as it was.
        if bytes.len() > self.settings.limits.store_bytes {
            return Err(Error::StoreTooLarge {
                limit: self.settings.limits.store_bytes,
                bytes: bytes.len(),
            });
        }
        let scratch = self.dir.join(SCRATCH);
        let mut file = scratch::create(&self.dir)?;
        let (first, rest) = bytes.split_at(bytes.len() / 2);
        file.write_all(first)
            .map_err(io("writing the scratch file"))?;
        reached(Step::HalfWritten);
        file.write_all(rest)
            .map_err(io("writing the scratch file"))?;
        file.sync_all().map_err(io("flushing the scratch file"))?;
        drop(file);
        reached(Step::Flushed);
        fs::rename(&scratch, self.dir.join(FILE)).map_err(io("publishing the store"))?;
        reached(Step::Renamed);
        Ok(())
    }

    /// The slots kept and the pages alive, for the test of their bound.
    #[cfg(test)]
    pub(crate) fn slots(&self) -> (usize, usize) {
        (self.pages.len(), self.at.len())
    }
}
