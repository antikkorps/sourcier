//! Adversarial filesystem cases for the commit protocol.

use super::test_support::{dir, page};
use super::writer::Step;
use super::{FILE, SCRATCH, Writer};
use crate::{Limits, Scan, Settings};
use std::path::Path;

fn writer_with_old(dir: &Path) -> (Writer, Vec<u8>) {
    let mut writer = Writer::open(dir, &Settings::default()).unwrap();
    writer.replace(page("old", "before")).unwrap();
    writer.commit().unwrap();
    let old = std::fs::read(dir.join(FILE)).unwrap();
    writer.replace(page("new", "after")).unwrap();
    (writer, old)
}

fn commit_at_half(writer: &mut Writer, dir: &Path) -> Vec<u8> {
    let mut at_half = None;
    writer
        .commit_until(&mut |step| {
            if step == Step::HalfWritten {
                assert_regular_file(&dir.join(SCRATCH));
                at_half = Some(std::fs::read(dir.join(FILE)).unwrap());
            }
        })
        .unwrap();
    at_half.unwrap()
}

fn assert_regular_file(path: &Path) {
    let metadata = std::fs::symlink_metadata(path).unwrap();
    assert!(metadata.file_type().is_file());
    assert!(!metadata.file_type().is_symlink());
}

fn check_alias(dir: &Path, make_link: impl FnOnce(&Path, &Path)) {
    let (mut writer, old) = writer_with_old(dir);
    make_link(&dir.join(FILE), &dir.join(SCRATCH));
    assert_eq!(commit_at_half(&mut writer, dir), old);
    assert_regular_file(&dir.join(FILE));
    assert_eq!(
        Scan::open(dir, Limits::default()).unwrap().pages().unwrap(),
        [page("old", "before"), page("new", "after")]
    );
}

#[test]
fn a_scratch_alias_cannot_change_the_committed_file_before_rename() {
    let dir = dir();
    check_alias(dir.as_path(), |file, scratch| {
        std::fs::hard_link(file, scratch).unwrap();
    });
}

#[cfg(unix)]
#[test]
fn a_scratch_symlink_cannot_change_the_committed_file_before_rename() {
    let dir = dir();
    check_alias(dir.as_path(), |file, scratch| {
        std::os::unix::fs::symlink(file, scratch).unwrap();
    });
}

#[cfg(unix)]
#[test]
fn a_broken_scratch_symlink_is_replaced_without_creating_its_target() {
    let dir = dir();
    let target = dir.join("missing-target");
    check_alias(dir.as_path(), |_, scratch| {
        std::os::unix::fs::symlink(&target, scratch).unwrap();
    });
    assert_eq!(
        std::fs::symlink_metadata(target).unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn readers_see_only_whole_states_during_commit() {
    let dir = dir();
    let mut writer = Writer::open(dir.as_path(), &Settings::default()).unwrap();
    writer.replace(page("page", "before")).unwrap();
    writer.commit().unwrap();

    writer.replace(page("page", "after")).unwrap();
    std::fs::hard_link(dir.join(FILE), dir.join(SCRATCH)).unwrap();
    let mut seen = Vec::new();
    writer
        .commit_until(&mut |step| {
            let scan = Scan::open(dir.as_path(), Limits::default()).unwrap();
            seen.push((step, scan.pages().unwrap().to_vec()));
        })
        .unwrap();

    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].1, [page("page", "before")]);
    assert_eq!(seen[1].1, [page("page", "before")]);
    assert_eq!(seen[2].1, [page("page", "after")]);
}
