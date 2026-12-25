use super::SCRATCH;
use super::file::io;
use crate::Error;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::Path;

pub(crate) fn clear(dir: &Path) -> Result<(), Error> {
    match fs::remove_file(dir.join(SCRATCH)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io("clearing the scratch file")(e)),
    }
}

pub(crate) fn create(dir: &Path) -> Result<File, Error> {
    clear(dir)?;
    let path = dir.join(SCRATCH);
    // Removing the old pathname protects the tested aliases. create_new only
    // protects the gap between that removal and creation.
    File::options()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io("creating the scratch file"))
}
