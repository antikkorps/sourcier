//! Reading the store's file within a bound, from one handle: the size that
//! is checked is the size of what is read, even if the file is replaced
//! meanwhile.

use super::{FILE, format, v2};
use crate::{Error, Limits, Page, Settings};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

pub(crate) fn io(doing: &'static str) -> impl Fn(std::io::Error) -> Error {
    move |e| Error::Io {
        doing,
        kind: e.kind(),
    }
}

/// The committed file, `None` when nothing was ever committed.
pub(crate) fn open(dir: &Path) -> Result<Option<File>, Error> {
    match File::open(dir.join(FILE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        other => other.map(Some).map_err(io("opening the store")),
    }
}

/// The bytes of a file from where it stands, within the limit.
pub(crate) fn all(file: &File, limits: &Limits) -> Result<Vec<u8>, Error> {
    let over = |bytes: u64| Error::StoreTooLarge {
        limit: limits.store_bytes,
        bytes: bytes as usize,
    };
    let limit = limits.store_bytes as u64;
    let announced = file.metadata().map_err(io("looking at the store"))?.len();
    if announced > limit {
        return Err(over(announced));
    }
    // One byte more than allowed is enough to know the file grew past it.
    let mut bytes = Vec::new();
    let read = file.take(limit.saturating_add(1)).read_to_end(&mut bytes);
    read.map_err(io("reading the store"))?;
    match bytes.len() as u64 > limit {
        true => Err(over(bytes.len() as u64)),
        false => Ok(bytes),
    }
}

/// The committed file's bytes, `None` when nothing was ever committed.
pub(crate) fn read(dir: &Path, limits: &Limits) -> Result<Option<Vec<u8>>, Error> {
    open(dir)?.map(|file| all(&file, limits)).transpose()
}

/// The pages stored in `dir`, after checking the accent rule, if a store
/// exists.
pub(crate) fn load_pages(dir: &Path, settings: &Settings) -> Result<Vec<Page>, Error> {
    let bytes = match read(dir, &settings.limits)? {
        None => return Ok(Vec::new()),
        Some(bytes) => bytes,
    };
    // A file in format 2 is checked against its check value: what a writer
    // builds on is what was written, not what a damaged file says.
    let (pages, accents) = match bytes.starts_with(b"indexall\x02\0\0\0") {
        true => v2::pages(bytes, &settings.limits)?,
        false => format::decode(&bytes, &settings.limits)?,
    };
    if accents != settings.accents {
        return Err(Error::AccentsDiffer);
    }
    Ok(pages)
}
