//! Which files a folder holds, and their bytes: nothing outside the folder
//! is opened, whatever its links say and whatever changes while it is read.
use crate::Failure;
use sourcier::PageKind;
use std::{
    ffi::OsStr,
    fs::{self, File, FileType, Metadata},
    io::{ErrorKind, Read},
    path::Path,
};

/// Directory entries one walk may see, read or not.
const ENTRIES: usize = 100_000;

/// What a walk found: the files to read by their place under the folder,
/// and what is not read.
#[derive(Default)]
pub struct Found {
    pub files: Vec<(String, PageKind)>,
    pub pdf: usize,
    pub other: usize,
    /// Sub-folders that could not be listed: with one, the walk is not
    /// whole and proves no file gone.
    pub closed: usize,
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

    /// One directory: its sub-directories go to `later`. One that cannot
    /// be listed is counted, unless it is the folder itself.
    fn directory(
        &mut self,
        root: &Path,
        under: &str,
        later: &mut Vec<String>,
    ) -> Result<(), Failure> {
        let unreadable = |e| Failure(1, format!("cannot read the folder ({e})"));
        let entries = match fs::read_dir(root.join(under)) {
            Ok(entries) => entries,
            Err(e) if under.is_empty() => return Err(unreadable(e)),
            Err(_) => {
                self.closed += 1;
                return Ok(());
            }
        };
        for entry in entries {
            let entry = entry.map_err(unreadable)?;
            let kind = entry.file_type().map_err(unreadable)?;
            self.entry(under, &entry.file_name(), kind, later)?;
        }
        Ok(())
    }

    /// One name of a directory. A link is never followed, and a name
    /// starting with a dot is left alone.
    fn entry(
        &mut self,
        under: &str,
        name: &OsStr,
        kind: FileType,
        later: &mut Vec<String>,
    ) -> Result<(), Failure> {
        self.seen += 1;
        if self.seen > ENTRIES {
            let why = format!("the folder holds more than {ENTRIES} entries");
            return Err(Failure(3, why));
        }
        match name.to_str() {
            Some(name) if name.starts_with('.') => {}
            Some(name) if kind.is_dir() => later.push(format!("{under}{name}/")),
            Some(name) if kind.is_file() => self.file(format!("{under}{name}")),
            _ => self.other += 1,
        }
        Ok(())
    }
}

/// Every file under `root`, in the order of their places byte by byte:
/// the same folder gives the same store.
pub fn walk(root: &Path) -> Result<Found, Failure> {
    let (mut found, mut later) = (Found::default(), vec![String::new()]);
    while let Some(under) = later.pop() {
        found.directory(root, &under, &mut later)?;
    }
    found.files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

#[cfg(unix)]
fn same(open: &Metadata, there: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    open.is_file() && (open.dev(), open.ino()) == (there.dev(), there.ino())
}

// Without an identity to compare, only the kind is checked: weaker, and
// said in the output document.
#[cfg(not(unix))]
fn same(open: &Metadata, there: &Metadata) -> bool {
    open.is_file() && there.is_file()
}

/// Why a file the walk found gave no bytes.
#[derive(Debug, PartialEq)]
pub enum Miss {
    /// Nothing, a link or something else stands where the file was.
    Gone,
    Unread(String),
}

impl std::fmt::Display for Miss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Miss::Gone => f.write_str("it is no longer a file of the folder"),
            Miss::Unread(why) => write!(f, "cannot read the input file ({why})"),
        }
    }
}

/// The bytes of the file at `place`, up to one past `limit`. `home` is the
/// folder's real path, taken once when the reading began. The walk saw a
/// regular file there; a folder being rewritten may hold a link by now, or
/// be one. So what was opened must be the file that stands, under `home`,
/// where the opened path really leads.
pub fn load(home: &Path, place: &str, limit: usize) -> Result<Vec<u8>, Miss> {
    let path = home.join(place);
    if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(Miss::Gone);
    }
    let file = File::open(&path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => Miss::Gone,
        _ => Miss::Unread(e.to_string()),
    })?;
    let real = fs::canonicalize(&path).map_err(|_| Miss::Gone)?;
    let stands = match (file.metadata(), fs::symlink_metadata(&real)) {
        (Ok(open), Ok(there)) => same(&open, &there),
        _ => false,
    };
    if !real.starts_with(home) || !stands {
        return Err(Miss::Gone);
    }
    let mut bytes = Vec::new();
    let mut limited = file.take((limit as u64).saturating_add(1));
    let read = limited.read_to_end(&mut bytes);
    read.map_err(|e| Miss::Unread(e.to_string()))?;
    Ok(bytes)
}
