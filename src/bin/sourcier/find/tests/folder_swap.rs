//! A folder that changes under its reader, after a second outside review.
use super::folder::{folder, kept, read};
use super::*;
use crate::find::walk::load;
use std::{cell::Cell, fs, time::Duration};

#[cfg(unix)]
#[test]
fn a_folder_swapped_for_a_link_is_not_followed() {
    let outside = folder(&[("a.txt", b"A secret well.")]);
    let from = folder(&[("a.txt", b"A well.")]);
    // The folder as it stood when the reading began.
    let home = fs::canonicalize(&from).unwrap();
    assert_eq!(load(&home, "a.txt", 100).unwrap(), b"A well.");
    fs::rename(&from, from.with_extension("old")).unwrap();
    std::os::unix::fs::symlink(&outside, &from).unwrap();
    let gone = load(&home, "a.txt", 100).unwrap_err();
    assert_eq!(gone.to_string(), "it is no longer a file of the folder");
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_opened_is_said_as_such_and_stays() {
    use std::os::unix::fs::PermissionsExt;
    let (from, dir) = (
        folder(&[("a.txt", b"A well."), ("b.txt", b"A well too.")]),
        store(),
    );
    read("well", &from, &dir, "");
    fs::set_permissions(from.join("a.txt"), fs::Permissions::from_mode(0o000)).unwrap();
    let ran = read("well", &from, &dir, "");
    assert!(
        ran.err.starts_with(
            "sourcier: a file was not read: cannot read the input file (Permission denied"
        ),
        "{}",
        ran.err
    );
    assert_eq!(kept(&dir).len(), 2);
}

/// `find` on a folder with a clock of the test's own: what it does when
/// read is what happens between two files.
fn timed(
    from: &Path,
    dir: &Path,
    clock: &dyn Fn() -> Duration,
) -> (Result<(), crate::Failure>, String) {
    let words = format!(
        "find|well|--from-folder|{}|--name|notes|--budget-seconds|5",
        from.display()
    );
    let args = words.split('|').map(Into::into);
    let args = args.chain(["--store".into(), dir.as_os_str().to_owned()]);
    let Ok(Command::Find(f)) = command(args) else {
        panic!()
    };
    let (mut err, settings) = (vec![], crate::find::settings(&f.limits.extract));
    let ran = crate::find::folder::files(&f, from, 7, &settings, clock, &mut err);
    (ran, String::from_utf8(err).unwrap())
}

#[test]
fn a_file_gone_between_the_walk_and_its_reading_leaves_the_store() {
    let (from, dir) = (
        folder(&[("a.txt", b"A well."), ("b.txt", b"A well too.")]),
        store(),
    );
    read("well", &from, &dir, "");
    // The clock is read before each file: the first reading removes `a.txt`.
    let seen = Cell::new(false);
    let clock = || {
        if !seen.replace(true) {
            fs::remove_file(from.join("a.txt")).unwrap();
        }
        Duration::ZERO
    };
    let (ran, err) = timed(&from, &dir, &clock);
    assert!(ran.is_ok());
    assert!(
        err.starts_with("sourcier: a file was not read: it is no longer a file of the folder.\n"),
        "{err}"
    );
    assert_eq!(kept(&dir), ["file:notes/b.txt"]);
}

#[test]
fn a_reading_that_fails_still_says_what_it_met() {
    let (from, dir) = (
        folder(&[("x.pdf", b"%PDF"), ("a.txt", b"A well.")]),
        store(),
    );
    let late = || Duration::from_secs(9);
    let (ran, err) = timed(&from, &dir, &late);
    assert_eq!(ran.unwrap_err().1, "no file of the folder was read");
    assert_eq!(
        err,
        "sourcier: PDF files are not read yet.\n\
         sourcier: read 0 files (1 PDF and 0 other not read, 0 failed, 0 without text); \
         1 left unread: the time budget ran out.\n"
    );
}

#[test]
fn a_name_begins_with_a_letter_or_a_digit() {
    for bad in ["-notes", "_notes", "--notes"] {
        let words = format!("find q --store d --from-folder f --name {bad}");
        let refused = command(words.split(' ').map(Into::into)).err().unwrap();
        assert!(refused.starts_with("--name"), "{bad}: {refused}");
    }
    let words = "find q --store d --from-folder f --name -notes";
    assert_eq!(
        command(words.split(' ').map(Into::into)).err(),
        Some(
            "--name must be 1 to 64 letters, digits, - or _, and begin with a letter or a digit"
                .into()
        )
    );
}
