//! The reading of a folder of the machine, before the question: its files
//! in the order of their paths, handed to the store, committed together.
//! Nothing here asks the network, and no path of the machine is kept: a
//! file's address is its place under the folder.
use super::{Find, read::hand_over, store};
use crate::Failure;
use indexall::{Settings, Writer};
use sourcier::{PageKind, extract_with_kind};
use std::{collections::BTreeSet, fs, io::Write, path::Path};

/// Directory entries one walk may see, read or not.
const ENTRIES: usize = 100_000;

/// What a walk found: the files to read by their place under the folder,
/// and what is not read.
#[derive(Default)]
struct Found {
    files: Vec<(String, PageKind)>,
    pdf: usize,
    other: usize,
    seen: usize,
}

impl Found {
    /// A regular file, by its extension alone.
    fn file(&mut self, place: String) {
        let extension = place.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        match extension.as_deref() {
            Some("txt" | "md") => self.files.push((place, PageKind::Text)),
            Some("html" | "htm") => self.files.push((place, PageKind::Html)),
            Some("pdf") => self.pdf += 1,
            _ => self.other += 1,
        }
    }

    /// One directory: its sub-directories go to `later`. A link is never
    /// followed, so nothing outside the folder is opened; a name starting
    /// with a dot is left alone.
    fn directory(
        &mut self,
        root: &Path,
        under: &str,
        later: &mut Vec<String>,
    ) -> Result<(), Failure> {
        let unreadable = |e| Failure(1, format!("cannot read the folder ({e})"));
        for entry in fs::read_dir(root.join(under)).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            self.seen += 1;
            if self.seen > ENTRIES {
                let why = format!("the folder holds more than {ENTRIES} entries");
                return Err(Failure(3, why));
            }
            let (name, kind) = (entry.file_name(), entry.file_type().map_err(unreadable)?);
            match name.to_str() {
                Some(name) if name.starts_with('.') => {}
                Some(name) if kind.is_dir() => later.push(format!("{under}{name}/")),
                Some(name) if kind.is_file() => self.file(format!("{under}{name}")),
                _ => self.other += 1,
            }
        }
        Ok(())
    }
}

/// Every file under `root`, in the order of their places byte by byte:
/// the same folder gives the same store.
fn walk(root: &Path) -> Result<Found, Failure> {
    let (mut found, mut later) = (Found::default(), vec![String::new()]);
    while let Some(under) = later.pop() {
        found.directory(root, &under, &mut later)?;
    }
    found.files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

#[derive(Default)]
struct Count {
    read: usize,
    failed: usize,
    without_text: usize,
}

/// One reading of a folder: where its files go and what became of them.
struct Reading<'a, E: Write> {
    f: &'a Find,
    folder: &'a Path,
    time: i64,
    writer: Writer,
    err: &'a mut E,
    count: Count,
    addresses: BTreeSet<String>,
}

impl<'a, E: Write> Reading<'a, E> {
    fn new(f: &'a Find, folder: &'a Path, time: i64, writer: Writer, err: &'a mut E) -> Self {
        let (count, addresses) = (Count::default(), BTreeSet::new());
        Self {
            f,
            folder,
            time,
            writer,
            err,
            count,
            addresses,
        }
    }

    /// One file into the store. A file that fails stays as the store had
    /// it, like a page that only failed, and is said without its name.
    fn one(&mut self, place: &str, kind: PageKind) -> Result<(), Failure> {
        let (limits, address) = (self.f.limits.extract, format!("file:{place}"));
        let read = crate::read(&self.folder.join(place), limits.page).map_err(|e| e.1);
        let doc = read.and_then(|bytes| {
            let doc = extract_with_kind(&bytes, &address, self.time, limits, kind, None);
            doc.map_err(|e| Failure::from(e).1)
        });
        self.addresses.insert(address);
        match doc {
            Ok(doc) => {
                if doc.passages.is_empty() {
                    let _ = writeln!(self.err, "sourcier: a file holds no text.");
                    self.count.without_text += 1;
                }
                self.count.read += 1;
                hand_over(&mut self.writer, &doc)
            }
            Err(why) => {
                let _ = writeln!(self.err, "sourcier: a file was not read: {why}.");
                self.count.failed += 1;
                Ok(())
            }
        }
    }
}

/// The store's files are the folder's: what the walk did not find leaves.
fn forget(writer: &mut Writer, found: &BTreeSet<String>) {
    let gone = |url: &&str| url.starts_with("file:") && !found.contains(*url);
    let gone: Vec<String> = writer.urls().filter(gone).map(str::to_owned).collect();
    gone.iter().for_each(|url| writer.remove(url));
}

fn summary(err: &mut impl Write, found: &Found, count: &Count, left: usize) {
    for _ in 0..found.pdf {
        let _ = writeln!(
            err,
            "sourcier: a PDF was not read: reading PDFs comes later."
        );
    }
    let left = match left {
        0 => "none left".to_owned(),
        n => format!("{n} left unread"),
    };
    let _ = writeln!(
        err,
        "sourcier: read {} files ({} PDF and {} other not read, {} failed, {} without text); {left}.",
        count.read, found.pdf, found.other, count.failed, count.without_text
    );
}

pub fn files(
    f: &Find,
    folder: &Path,
    time: i64,
    settings: &Settings,
    err: &mut impl Write,
) -> Result<(), Failure> {
    // The store is taken first: a busy one costs no reading.
    let writer = Writer::open(&f.store, settings).map_err(store)?;
    let found = walk(folder)?;
    let mut r = Reading::new(f, folder, time, writer, err);
    for (place, kind) in found.files.iter().take(f.pages) {
        r.one(place, *kind)?;
    }
    if r.count.read == 0 {
        return Err(Failure(3, "no file of the folder was read".into()));
    }
    let left = found.files.len().saturating_sub(f.pages);
    if left == 0 {
        // Only a whole walk proves a file is gone.
        forget(&mut r.writer, &r.addresses);
    }
    r.writer.commit().map_err(store)?;
    summary(r.err, &found, &r.count, left);
    Ok(())
}
