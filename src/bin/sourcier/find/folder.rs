//! The reading of a folder of the machine, before the question: its files
//! in the order of their paths, handed to the store, committed together.
//! Nothing here asks the network, and no path of the machine is kept: a
//! file's address is its place under the folder.
use super::walk::{Found, Miss, load, walk};
use super::{Find, read::hand_over, store};
use crate::Failure;
use indexall::{Settings, Writer};
use sourcier::{PageKind, extract_with_kind};
use std::{collections::BTreeSet, fs, io::Write, path::Path, time::Duration};

#[derive(Default)]
struct Count {
    read: usize,
    failed: usize,
    without_text: usize,
}

/// Why a reading stopped before the folder's last file.
enum Stop {
    Files,
    Time,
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

    /// One file into the store. A file that fails, or that the store
    /// refuses, stays as the store had it, like a page that only failed;
    /// one that is no longer there is not kept from leaving. Either is
    /// said without its name.
    fn one(&mut self, place: &str, kind: PageKind) -> Result<(), Failure> {
        let (limits, address) = (
            self.f.limits.extract,
            format!("file:{}/{place}", self.f.name),
        );
        let bytes = load(self.folder, place, limits.page);
        if bytes != Err(Miss::Gone) {
            self.addresses.insert(address.clone());
        }
        let doc = bytes.map_err(|miss| miss.to_string()).and_then(|bytes| {
            let doc = extract_with_kind(&bytes, &address, self.time, limits, kind, None);
            doc.map_err(|e| Failure::from(e).1)
        });
        let kept = match doc {
            Ok(doc) => match hand_over(&mut self.writer, &doc) {
                Ok(()) => Ok(doc.passages.is_empty()),
                Err(Failure(3, why)) => Err(why),
                Err(other) => return Err(other),
            },
            Err(why) => Err(why),
        };
        self.count(kept);
        Ok(())
    }

    fn count(&mut self, kept: Result<bool, String>) {
        match kept {
            Ok(empty) => {
                if empty {
                    let _ = writeln!(self.err, "sourcier: a file holds no text.");
                }
                self.count.without_text += usize::from(empty);
                self.count.read += 1;
            }
            Err(why) => {
                let _ = writeln!(self.err, "sourcier: a file was not read: {why}.");
                self.count.failed += 1;
            }
        }
    }

    /// The files in their order, until the bound on files or on time.
    fn all(
        &mut self,
        found: &Found,
        elapsed: &dyn Fn() -> Duration,
    ) -> Result<Option<Stop>, Failure> {
        let bound = if self.f.bounded {
            self.f.pages
        } else {
            usize::MAX
        };
        for (i, (place, kind)) in found.files.iter().enumerate() {
            if i >= bound {
                return Ok(Some(Stop::Files));
            }
            if elapsed() > self.f.budget {
                return Ok(Some(Stop::Time));
            }
            self.one(place, *kind)?;
        }
        Ok(None)
    }
}

/// The store's files under this name are the folder's: what the walk did
/// not find leaves. How many did.
fn forget(writer: &mut Writer, name: &str, found: &BTreeSet<String>) -> usize {
    let ours = format!("file:{name}/");
    let gone = |url: &&str| url.starts_with(&ours) && !found.contains(*url);
    let gone: Vec<String> = writer.urls().filter(gone).map(str::to_owned).collect();
    // These are the store's own addresses: it kept them, it takes them out.
    for url in &gone {
        writer.remove(url).expect("an address the store holds");
    }
    gone.len()
}

fn summary(err: &mut impl Write, found: &Found, count: &Count, stop: Option<Stop>) {
    for _ in 0..found.closed {
        let _ = writeln!(err, "sourcier: a sub-folder was not read.");
    }
    if found.pdf > 0 {
        let _ = writeln!(err, "sourcier: PDF files are not read yet.");
    }
    let tried = count.read + count.failed;
    let left = found.files.len() - tried;
    let left = match stop {
        None => "none left".to_owned(),
        Some(Stop::Files) => format!("{left} left unread: the file limit was reached"),
        Some(Stop::Time) => format!("{left} left unread: the time budget ran out"),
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
    elapsed: &dyn Fn() -> Duration,
    err: &mut impl Write,
) -> Result<(), Failure> {
    // The store is taken first: a busy one costs no reading.
    let writer = Writer::open(&f.store, settings).map_err(store)?;
    // The folder's real path, once: what it becomes later is not followed.
    let home = fs::canonicalize(folder);
    let home = home.map_err(|e| Failure(1, format!("cannot read the folder ({e})")))?;
    let found = walk(&home)?;
    let mut r = Reading::new(f, &home, time, writer, err);
    let stop = r.all(&found, elapsed)?;
    // Only a whole walk, read to its end, proves a file is gone.
    let whole = stop.is_none() && found.closed == 0;
    let gone = match whole {
        true => forget(&mut r.writer, &f.name, &r.addresses),
        false => 0,
    };
    summary(r.err, &found, &r.count, stop);
    if r.count.read + gone == 0 {
        return Err(Failure(3, "no file of the folder was read".into()));
    }
    r.writer.commit().map_err(store)
}
