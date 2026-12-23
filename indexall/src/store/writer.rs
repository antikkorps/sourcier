use super::{FILE, LOCK, Page, SCRATCH, format};
use crate::{Error, Settings};
use std::collections::HashMap;
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

fn io(doing: &'static str) -> impl Fn(std::io::Error) -> Error {
    move |e| Error::Io {
        doing,
        kind: e.kind(),
    }
}

/// The one writer of a store. What it is given is kept in memory until
/// `commit`; dropping it before leaves the store as it was.
pub struct Writer {
    dir: PathBuf,
    settings: Settings,
    /// In reading order; a page replaced or removed leaves a hole until
    /// the next commit, so that neither costs a pass over the others.
    pages: Vec<Option<Page>>,
    /// Where each live page is. Only looked up, never walked.
    at: HashMap<String, usize>,
    /// The live passages, counted as pages come and go.
    passages: usize,
    // Held, never read: the system frees the lock when the handle closes,
    // the process being killed included.
    _lock: File,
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

fn valid(page: &Page, settings: &Settings) -> Result<(), Error> {
    let limits = settings.limits;
    if page.url.is_empty() {
        return Err(Error::InvalidPage("its URL is empty"));
    }
    if page.url.len() > limits.url_bytes {
        return Err(Error::UrlTooLong {
            limit: limits.url_bytes,
            bytes: page.url.len(),
        });
    }
    if page.title.len() > limits.title_bytes {
        return Err(Error::TitleTooLong {
            limit: limits.title_bytes,
            bytes: page.title.len(),
        });
    }
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if page.page_sha256.len() != 64 || !page.page_sha256.bytes().all(hex) {
        return Err(Error::InvalidPage(
            "its digest is not 64 lower-case hexadecimal digits",
        ));
    }
    let mut after = 0;
    for (i, p) in page.passages.iter().enumerate() {
        if p.text.len() > limits.passage_bytes {
            return Err(Error::PassageTooLong {
                limit: limits.passage_bytes,
                bytes: p.text.len(),
                passage: i,
            });
        }
        if p.text.is_empty()
            || p.start < after
            || p.end.checked_sub(p.start) != Some(p.text.len() as u64)
        {
            return Err(Error::InvalidPage(
                "a passage is empty, out of order, or not as long as its offsets say",
            ));
        }
        after = p.end;
    }
    Ok(())
}

impl Writer {
    /// Takes the store for writing, creating it if nothing is there.
    pub fn open(dir: &Path, settings: &Settings) -> Result<Self, Error> {
        fs::create_dir_all(dir).map_err(io("creating the store's directory"))?;
        let _lock = lock(dir)?;
        // Left by a writer killed before its rename: never part of the store.
        match fs::remove_file(dir.join(SCRATCH)) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(io("clearing the scratch file")(e));
            }
            _ => {}
        }
        let pages = match fs::read(dir.join(FILE)) {
            Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(io("reading the store")(e)),
            Ok(bytes) => {
                let (pages, accents) = format::decode(&bytes, &settings.limits)?;
                if accents != settings.accents {
                    return Err(Error::AccentsDiffer);
                }
                pages
            }
        };
        let mut writer = Self {
            dir: dir.into(),
            settings: *settings,
            pages: Vec::new(),
            at: HashMap::new(),
            passages: 0,
            _lock,
        };
        pages.into_iter().for_each(|page| writer.put(page));
        Ok(writer)
    }

    fn put(&mut self, page: Page) {
        self.passages += page.passages.len();
        self.at.insert(page.url.clone(), self.pages.len());
        self.pages.push(Some(page));
    }

    /// Puts a page last, in place of what was kept under the same URL. A
    /// page with no passage is taken out.
    pub fn replace(&mut self, page: Page) -> Result<(), Error> {
        valid(&page, &self.settings)?;
        let old = self.at.get(&page.url).and_then(|&i| self.pages[i].as_ref());
        let passages = self.passages - old.map_or(0, |p| p.passages.len()) + page.passages.len();
        let limit = self.settings.limits.passages;
        if passages > limit {
            return Err(Error::TooManyPassages { limit, passages });
        }
        self.remove(&page.url);
        if !page.passages.is_empty() {
            self.put(page);
        }
        Ok(())
    }

    /// Takes out the page read at `url`, if there is one.
    pub fn remove(&mut self, url: &str) {
        if let Some(page) = self.at.remove(url).and_then(|i| self.pages[i].take()) {
            self.passages -= page.passages.len();
        }
    }

    /// Makes what was given the store's state, whole: written beside the
    /// old file, flushed to the disk, then renamed over it. The rename is
    /// the commit; before it the old state stands, after it the new one.
    pub fn commit(&mut self) -> Result<(), Error> {
        let live: Vec<&Page> = self.pages.iter().flatten().collect();
        let bytes = format::encode(&live, self.settings.accents, &self.settings.limits)?;
        let scratch = self.dir.join(SCRATCH);
        let mut file = File::create(&scratch).map_err(io("creating the scratch file"))?;
        file.write_all(&bytes)
            .map_err(io("writing the scratch file"))?;
        file.sync_all().map_err(io("flushing the scratch file"))?;
        drop(file);
        fs::rename(&scratch, self.dir.join(FILE)).map_err(io("publishing the store"))
    }
}
