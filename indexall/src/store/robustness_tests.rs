//! Adversarial filesystem cases for the commit protocol.

use super::test_support::{dir, page};
use super::writer::Step;
use super::{FILE, SCRATCH, Writer};
use crate::{Limits, Scan, Settings};

#[test]
fn a_scratch_alias_cannot_change_the_committed_file_before_rename() {
    let dir = dir();
    let mut writer = Writer::open(&dir, &Settings::default()).unwrap();
    writer.replace(page("old", "before")).unwrap();
    writer.commit().unwrap();
    let old = std::fs::read(dir.join(FILE)).unwrap();

    writer.replace(page("new", "after")).unwrap();
    std::fs::hard_link(dir.join(FILE), dir.join(SCRATCH)).unwrap();

    let mut at_half = None;
    writer
        .commit_until(&mut |step| {
            if step == Step::HalfWritten {
                at_half = Some(std::fs::read(dir.join(FILE)).unwrap());
            }
        })
        .unwrap();

    assert_eq!(at_half.as_deref(), Some(old.as_slice()));
}

#[test]
fn readers_see_only_whole_states_during_commit() {
    let dir = dir();
    let mut writer = Writer::open(&dir, &Settings::default()).unwrap();
    writer.replace(page("page", "before")).unwrap();
    writer.commit().unwrap();

    writer.replace(page("page", "after")).unwrap();
    std::fs::hard_link(dir.join(FILE), dir.join(SCRATCH)).unwrap();
    let mut seen = Vec::new();
    writer
        .commit_until(&mut |step| {
            let scan = Scan::open(&dir, Limits::default()).unwrap();
            seen.push((step, scan.pages().to_vec()));
        })
        .unwrap();

    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].1, [page("page", "before")]);
    assert_eq!(seen[1].1, [page("page", "before")]);
    assert_eq!(seen[2].1, [page("page", "after")]);
}
