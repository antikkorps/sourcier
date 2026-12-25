use super::LOCK;
use super::file::io;
use crate::Error;
use std::fs::{File, TryLockError};
use std::path::Path;

/// The exclusive lock of one store writer.
pub(crate) struct StoreLock(File);

impl Drop for StoreLock {
    fn drop(&mut self) {
        // Closing alone can leave a lock held by a child's inherited descriptor.
        let _ = self.0.unlock();
    }
}

pub(crate) fn acquire(dir: &Path) -> Result<StoreLock, Error> {
    // A file of its own, never renamed nor removed: a lock on the file that
    // is replaced would be lost with it.
    let file = File::options()
        .create(true)
        .append(true)
        .open(dir.join(LOCK));
    let file = file.map_err(io("opening the lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(StoreLock(file)),
        Err(TryLockError::WouldBlock) => Err(Error::WriterBusy),
        Err(TryLockError::Error(e)) => Err(io("locking the store")(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::dir;
    use super::acquire;

    #[test]
    fn dropping_a_lock_releases_it_with_a_cloned_descriptor() {
        let dir = dir();
        let lock = acquire(dir.as_path()).unwrap();
        let duplicate = lock.0.try_clone().unwrap();
        drop(lock);
        let reopened = acquire(dir.as_path()).unwrap();
        drop(reopened);
        drop(duplicate);
    }
}
