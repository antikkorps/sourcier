use super::check::valid;
use super::file::{self, io};
use super::{FILE, LOCK, Page, SCRATCH, format};
use crate::{Error, Settings};
use std::collections::HashMap;
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Write};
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
    /// The live passages and the bytes their file would take, counted as
    /// pages come and go: a limit is refused when a page is given.
    passages: usize,
    bytes: usize,
    // Held, never read: the system frees the lock when the handle closes,
    // the process being killed included.
    _lock: File,
}

/// Where a commit stands, for the tests that stop it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    HalfWritten,
    Flushed,
    Renamed,
}

fn lock(dir: &Path) -> Result<File, Error> {
    // A file of its own, never renamed nor removed: a lock on the file that
    // is replaced would be lost with it.
    let file = File::options()
        .create(true)
        .append(true)
        .open(dir.join(LOCK));
    let file = file.map_err(io("opening the lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(Error::WriterBusy),
        Err(TryLockError::Error(e)) => Err(io("locking the store")(e)),
    }
}

fn create_scratch(dir: &Path) -> Result<File, Error> {
    let path = dir.join(SCRATCH);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(io("clearing the scratch file")(e)),
    }
    // create_new refuses a path left by another filesystem actor instead of
    // following a link to the committed file.
    File::options()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io("creating the scratch file"))
}

impl Writer {
    /// Takes the store for writing, creating it if nothing is there.
    pub fn open(dir: &Path, settings: &Settings) -> Result<Self, Error> {
        // An empty store is a file too: a limit that cannot hold it would let
        // a commit write what no one could open again.
        let limit = settings.limits.store_bytes;
        if format::HEADER > limit {
            return Err(Error::StoreTooLarge {
                limit,
                bytes: format::HEADER,
            });
        }
        fs::create_dir_all(dir).map_err(io("creating the store's directory"))?;
        let dir = fs::canonicalize(dir).map_err(io("resolving the store's directory"))?;
        let _lock = lock(&dir)?;
        // Left by a writer killed before its rename: never part of the store.
        match fs::remove_file(dir.join(SCRATCH)) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(io("clearing the scratch file")(e));
            }
            _ => {}
        }
        let pages = match file::read(&dir, &settings.limits)? {
            None => Vec::new(),
            Some(bytes) => {
                let (pages, accents) = format::decode(&bytes, &settings.limits)?;
                if accents != settings.accents {
                    return Err(Error::AccentsDiffer);
                }
                pages
            }
        };
        let (at, bytes) = (HashMap::new(), format::HEADER);
        let mut writer = Self {
            dir,
            settings: *settings,
            pages: Vec::new(),
            at,
            passages: 0,
            bytes,
            _lock,
        };
        for page in pages {
            let size = format::size(&page).ok_or(Error::Overflow)?;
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
        let size = format::size(&page).ok_or(Error::Overflow)?;
        let old = self.at.get(&page.url).and_then(|&i| self.pages[i].as_ref());
        let (had, took) = old.map_or((0, 0), |p| (p.passages.len(), format::size(p).unwrap_or(0)));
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
        self.remove(&page.url);
        if !page.passages.is_empty() {
            self.put(page, size);
        }
        Ok(())
    }

    /// The URLs of the pages held, in reading order.
    pub fn urls(&self) -> impl Iterator<Item = &str> {
        self.pages.iter().flatten().map(|p| p.url.as_str())
    }

    /// Takes out the page read at `url`, if there is one.
    pub fn remove(&mut self, url: &str) {
        if let Some(page) = self.at.remove(url).and_then(|i| self.pages[i].take()) {
            self.passages -= page.passages.len();
            self.bytes -= format::size(&page).unwrap_or(0);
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
    pub fn commit(&mut self) -> Result<(), Error> {
        self.commit_until(&mut |_| {})
    }

    /// `commit`, saying where it stands at each step.
    pub(crate) fn commit_until(&mut self, reached: &mut dyn FnMut(Step)) -> Result<(), Error> {
        self.close_holes();
        let live: Vec<&Page> = self.pages.iter().flatten().collect();
        let bytes = format::encode(&live, self.settings.accents, self.bytes)?;
        let scratch = self.dir.join(SCRATCH);
        let mut file = create_scratch(&self.dir)?;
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
