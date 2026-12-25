use indexall::{Page, Passage};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A unique test directory, with best-effort removal on drop, including during unwinding.
pub struct TestDir(PathBuf);

impl Deref for TestDir {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for TestDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        // Cleanup is best effort if a panic leaves a child with the directory open.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A directory this call created and nobody else has: never one that was
/// already there, whose content would not be ours to remove.
pub fn dir() -> TestDir {
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("indexall-test-{}-{n}", std::process::id()));
        match std::fs::create_dir(&d) {
            Ok(()) => return TestDir(d),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("{e}"),
        }
    }
}

/// A page whose passages follow each other, one byte apart, as extraction gives them.
pub fn page(url: &str, texts: &[&str]) -> Page {
    let mut at = 0;
    let passages = texts
        .iter()
        .map(|t| {
            let (start, end) = (at, at + t.len() as u64);
            at = end + 1;
            Passage {
                text: t.to_string(),
                start,
                end,
                preformatted: false,
            }
        })
        .collect();
    Page {
        url: url.into(),
        title: format!("Title of {url}"),
        retrieved_at: 1_700_000_000,
        page_sha256: "0123456789abcdef".repeat(4),
        passages,
    }
}
