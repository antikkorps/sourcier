//! Bytes of the file at a place, without a cursor to share: two searches on
//! one opened store do not step on each other.

use crate::Error;
use crate::store::file::io;
use std::borrow::Cow;
use std::fs::File;

#[cfg(unix)]
fn read_at(file: &File, bytes: &mut [u8], at: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, bytes, at)
}

#[cfg(windows)]
fn read_at(file: &File, bytes: &mut [u8], at: u64) -> std::io::Result<()> {
    let mut done = 0;
    while done < bytes.len() {
        let from = at + done as u64;
        match std::os::windows::fs::FileExt::seek_read(file, &mut bytes[done..], from)? {
            0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            n => done += n,
        }
    }
    Ok(())
}

/// Elsewhere a file has one cursor: reads take turns on it.
#[cfg(not(any(unix, windows)))]
fn read_at(mut file: &File, bytes: &mut [u8], at: u64) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(bytes)
}

/// Where the bytes are: a file read piece by piece, or all of it in memory
/// for who reads everything anyway.
pub(crate) enum Bytes {
    File(File),
    Memory(Vec<u8>),
}

impl Bytes {
    /// `len` bytes from `at`. The caller has checked both against the
    /// file's size.
    pub(crate) fn read(&self, at: u64, len: usize) -> Result<Cow<'_, [u8]>, Error> {
        match self {
            Bytes::Memory(all) => Ok(Cow::Borrowed(&all[at as usize..at as usize + len])),
            Bytes::File(file) => {
                let mut bytes = vec![0; len];
                read_at(file, &mut bytes, at).map_err(io("reading the store"))?;
                Ok(Cow::Owned(bytes))
            }
        }
    }
}
