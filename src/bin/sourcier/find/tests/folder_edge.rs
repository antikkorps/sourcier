//! What a folder can do to its reader: files swapped, refused, unreadable,
//! gone, or too many for the time given.
use super::folder::{folder, kept, read};
use super::*;
use crate::find::walk::load;
use std::{fs, time::Duration};

#[cfg(unix)]
#[test]
fn what_is_no_longer_a_file_of_the_folder_is_not_opened() {
    use std::os::unix::fs::symlink;
    let outside = folder(&[("secret.txt", b"A secret well.")]);
    let from = folder(&[("a.txt", b"A well."), ("sub/b.txt", b"A well.")]);
    assert_eq!(load(&from, "a.txt", 100).unwrap(), b"A well.");
    // Swapped after the walk saw a file:notes/ for a link, then its folder too.
    fs::remove_file(from.join("a.txt")).unwrap();
    symlink(outside.join("secret.txt"), from.join("a.txt")).unwrap();
    fs::remove_dir_all(from.join("sub")).unwrap();
    symlink(&outside, from.join("sub")).unwrap();
    fs::write(outside.join("b.txt"), "Another secret.").unwrap();
    let gone = Err("it is no longer a file of the folder".to_owned());
    assert_eq!(load(&from, "a.txt", 100), gone);
    assert_eq!(load(&from, "sub/b.txt", 100), gone);
    assert_eq!(load(&from, "nowhere.txt", 100), gone);
}

#[test]
fn a_file_the_store_refuses_is_one_file_not_read() {
    let title = format!("<title>{}</title><p>A well.</p>", "t".repeat(70_000));
    let files: [(&str, &[u8]); 3] = [
        ("a.txt", b"A well."),
        ("b.html", title.as_bytes()),
        ("z.txt", b"A well too."),
    ];
    let (from, dir) = (folder(&files), store());
    let ran = read("well", &from, &dir, "");
    assert_eq!(ran.code, 0, "{}", ran.why);
    assert_eq!(kept(&dir), ["file:notes/a.txt", "file:notes/z.txt"]);
    assert!(
        ran.err
            .starts_with("sourcier: a file was not read: the title is 70000 bytes long"),
        "{}",
        ran.err
    );
    assert!(
        ran.err
            .contains("read 2 files (0 PDF and 0 other not read, 1 failed, 0 without")
    );
}

#[test]
fn a_file_that_fails_stays_as_the_store_had_it() {
    let (from, dir) = (
        folder(&[("a.txt", b"A well."), ("b.txt", b"A well too.")]),
        store(),
    );
    read("well", &from, &dir, "");
    fs::write(from.join("a.txt"), b"caf\xe9").unwrap();
    let ran = read("well", &from, &dir, "");
    assert_eq!(kept(&dir), ["file:notes/a.txt", "file:notes/b.txt"]);
    assert!(ran.out.contains(r#""text":"A well.""#), "{}", ran.out);
}

#[cfg(unix)]
#[test]
fn a_sub_folder_that_cannot_be_read_is_said_and_proves_nothing_gone() {
    use std::os::unix::fs::PermissionsExt;
    let files: [(&str, &[u8]); 3] = [
        ("a.txt", b"A well."),
        ("b.txt", b"A well."),
        ("sub/c.txt", b"A well."),
    ];
    let (from, dir) = (folder(&files), store());
    read("well", &from, &dir, "");
    fs::remove_file(from.join("b.txt")).unwrap();
    let closed =
        |mode| fs::set_permissions(from.join("sub"), fs::Permissions::from_mode(mode)).unwrap();
    closed(0o000);
    let ran = read("well", &from, &dir, "");
    closed(0o755);
    assert_eq!(ran.code, 0, "{}", ran.why);
    assert!(
        ran.err
            .starts_with("sourcier: a sub-folder was not read.\n"),
        "{}",
        ran.err
    );
    // The walk was not whole: neither file is proved gone.
    assert_eq!(kept(&dir).len(), 3);
}

#[test]
fn an_emptied_folder_empties_its_part_of_the_store() {
    let (from, dir) = (folder(&[("a.txt", b"A well.")]), store());
    find(READ, &dir, Some(&mut site()));
    let sites = kept(&dir);
    read("well", &from, &dir, "");
    fs::remove_file(from.join("a.txt")).unwrap();
    let ran = read("founded", &from, &dir, "");
    assert_eq!(ran.code, 0, "{}", ran.why);
    assert_eq!(kept(&dir), sites);
    assert!(ran.err.contains("read 0 files"), "{}", ran.err);
}

#[test]
fn a_whole_reading_gives_the_same_store_whatever_came_before() {
    let files: [(&str, &[u8]); 3] = [
        ("a.txt", b"A well."),
        ("b.txt", b"A well."),
        ("c.txt", b"A well."),
    ];
    let (from, dir) = (folder(&files), store());
    read("well", &from, &dir, "");
    let whole = fs::read(dir.join("passages.bin")).unwrap();
    read("well", &from, &dir, "|--pages|1");
    assert_ne!(fs::read(dir.join("passages.bin")).unwrap(), whole);
    read("well", &from, &dir, "");
    assert_eq!(fs::read(dir.join("passages.bin")).unwrap(), whole);
}

#[test]
fn every_file_is_read_unless_a_bound_is_given() {
    let names: Vec<String> = (10..35).map(|i| format!("{i}.txt")).collect();
    let files: Vec<(&str, &[u8])> = names
        .iter()
        .map(|n| (n.as_str(), &b"A well."[..]))
        .collect();
    let (from, dir) = (folder(&files), store());
    let ran = read("well", &from, &dir, "");
    assert_eq!(kept(&dir).len(), 25);
    assert!(ran.err.ends_with("none left.\n"), "{}", ran.err);
}

#[test]
fn the_time_budget_stops_the_reading_between_two_files() {
    let files: [(&str, &[u8]); 3] = [
        ("a.txt", b"A well."),
        ("b.txt", b"A well."),
        ("c.txt", b"A well."),
    ];
    let (from, dir) = (folder(&files), store());
    let words = format!(
        "find|well|--from-folder|{}|--name|notes|--budget-seconds|5",
        from.display()
    );
    let args = words.split('|').map(Into::into);
    let args = args.chain(["--store".into(), dir.as_os_str().to_owned()]);
    let Ok(Command::Find(f)) = command(args) else {
        panic!()
    };
    // A clock that jumps four seconds each time it is read.
    let ticks = std::cell::Cell::new(0);
    let clock = || {
        ticks.set(ticks.get() + 4);
        Duration::from_secs(ticks.get())
    };
    let mut err = vec![];
    let settings = crate::find::settings(&f.limits.extract);
    crate::find::folder::files(&f, &from, 7, &settings, &clock, &mut err).unwrap();
    let err = String::from_utf8(err).unwrap();
    assert!(
        err.ends_with("2 left unread: the time budget ran out.\n"),
        "{err}"
    );
    assert_eq!(kept(&dir), ["file:notes/a.txt"]);
}
