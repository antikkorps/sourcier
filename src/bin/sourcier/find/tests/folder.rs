use super::*;
use std::fs;

/// A folder of this test alone, with these files written in it.
pub(super) fn folder(files: &[(&str, &[u8])]) -> PathBuf {
    let dir = store();
    for (name, bytes) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    dir
}

/// `find` on a folder: the network is never there to be asked.
pub(super) fn read(query: &str, from: &Path, dir: &Path, more: &str) -> Ran {
    let from = from.to_str().unwrap();
    let words = format!("find|{query}|--from-folder|{from}|--name|notes|--time|7{more}");
    find(&words, dir, None)
}

pub(super) fn kept(dir: &Path) -> Vec<String> {
    let scan = Scan::open(dir, Settings::default().limits).unwrap();
    scan.pages()
        .unwrap()
        .iter()
        .map(|p| p.url.clone())
        .collect()
}

const NOTES: [(&str, &[u8]); 7] = [
    ("b.txt", b"The well of Brask is dry."),
    ("a.md", b"# Wells\n\nThe well of Varnelle is deep."),
    (
        "sub/c.html",
        b"<title>C</title><p>A well is counted yearly.</p>",
    ),
    ("sub/deeper/d.htm", b"<p>No well here.</p>"),
    ("x.pdf", b"%PDF-1.7"),
    (".hidden.txt", b"A hidden well."),
    ("picture.bin", b"\x00\x01"),
];

#[test]
fn the_files_of_a_folder_are_read_in_path_order_each_by_its_kind() {
    let (from, dir) = (folder(&NOTES), store());
    let ran = read("well", &from, &dir, "");
    assert_eq!(ran.code, 0, "{}", ran.why);
    assert_eq!(
        kept(&dir),
        [
            "file:notes/a.md",
            "file:notes/b.txt",
            "file:notes/sub/c.html",
            "file:notes/sub/deeper/d.htm"
        ]
    );
    assert_eq!(
        ran.err,
        "sourcier: PDF files are not read yet.\n\
         sourcier: read 4 files (1 PDF and 1 other not read, 0 failed, 0 without text); none left.\n"
    );
    assert!(
        ran.out
            .contains(r#""url":"file:notes/a.md","title":"","retrieved_at":7,"#)
    );
    // Markdown is literal text: its passages are those of a text file.
    assert!(
        ran.out.contains(
            r#""start":8,"end":37,"preformatted":true,"text":"The well of Varnelle is deep.""#
        ),
        "{}",
        ran.out
    );
    assert!(
        ran.out
            .contains(r#""url":"file:notes/sub/c.html","title":"C","#)
    );
    // Nothing of the machine: the folder's own path is nowhere.
    let own = from.to_str().unwrap();
    assert!(!ran.out.contains(own) && !ran.err.contains(own));
    assert!(
        !fs::read(dir.join("passages.bin"))
            .unwrap()
            .windows(own.len())
            .any(|w| w == own.as_bytes())
    );
}

#[test]
fn a_second_reading_of_an_unchanged_folder_changes_no_byte() {
    let (from, dir) = (folder(&NOTES), store());
    read("well", &from, &dir, "");
    let first = fs::read(dir.join("passages.bin")).unwrap();
    let again = read("well", &from, &dir, "");
    assert_eq!(again.code, 0);
    assert_eq!(fs::read(dir.join("passages.bin")).unwrap(), first);
}

#[test]
fn a_file_that_is_gone_leaves_the_store_and_a_site_page_stays() {
    let (from, dir) = (folder(&NOTES), store());
    find(READ, &dir, Some(&mut site()));
    let before = kept(&dir);
    read("well", &from, &dir, "");
    fs::remove_file(from.join("b.txt")).unwrap();
    fs::write(from.join("a.md"), "The well of Varnelle was filled.").unwrap();
    let ran = read("filled", &from, &dir, "");
    let mut expected = before.clone();
    expected.extend(
        [
            "file:notes/a.md",
            "file:notes/sub/c.html",
            "file:notes/sub/deeper/d.htm",
        ]
        .map(String::from),
    );
    assert_eq!(kept(&dir), expected);
    assert!(ran.out.contains(r#""hits":1}"#), "{}", ran.out);
}

#[test]
fn the_bound_on_files_stops_the_reading_and_then_nothing_is_taken_out() {
    let (from, dir) = (folder(&NOTES), store());
    read("well", &from, &dir, "");
    fs::remove_file(from.join("sub/c.html")).unwrap();
    let ran = read("well", &from, &dir, "|--pages|2");
    assert!(
        ran.err
            .ends_with("0 without text); 1 left unread: the file limit was reached.\n"),
        "{}",
        ran.err
    );
    // The file that is gone was not proved gone: the walk did not finish.
    assert_eq!(kept(&dir).len(), 4);
}

#[test]
fn a_file_that_cannot_be_read_as_text_is_said_and_the_others_are_read() {
    let files: [(&str, &[u8]); 3] = [
        ("a.txt", b"caf\xe9"),
        ("b.txt", b"A well."),
        ("c.txt", b"   "),
    ];
    let (from, dir) = (folder(&files), store());
    let ran = read("well", &from, &dir, "");
    assert_eq!(kept(&dir), ["file:notes/b.txt"]);
    assert_eq!(
        ran.err,
        "sourcier: a file was not read: invalid UTF-8 byte sequence.\n\
         sourcier: a file holds no text.\n\
         sourcier: read 2 files (0 PDF and 0 other not read, 1 failed, 1 without text); none left.\n"
    );
}

#[cfg(unix)]
#[test]
fn a_link_is_not_followed_out_of_the_folder() {
    let outside = folder(&[("secret.txt", b"A secret well.")]);
    let from = folder(&[("a.txt", b"A well.")]);
    std::os::unix::fs::symlink(outside.join("secret.txt"), from.join("link.txt")).unwrap();
    std::os::unix::fs::symlink(&outside, from.join("dir")).unwrap();
    let dir = store();
    read("well", &from, &dir, "");
    assert_eq!(kept(&dir), ["file:notes/a.txt"]);
}

#[test]
fn what_cannot_be_a_reading_is_refused() {
    let (from, dir) = (folder(&[("x.pdf", b"%PDF")]), store());
    let none = read("well", &from, &dir, "");
    assert_eq!(
        (none.code, none.why.as_str()),
        (3, "no file of the folder was read")
    );
    assert!(!dir.join("passages.bin").exists());
    let missing = read("well", &from.join("nowhere"), &dir, "");
    assert_eq!(missing.code, 1);
    assert!(
        missing.why.starts_with("cannot read the folder ("),
        "{}",
        missing.why
    );
    let both = super::command(
        "find q --store d --from https://a.test/ --from-folder f --name n"
            .split(' ')
            .map(Into::into),
    );
    assert_eq!(
        both.err(),
        Some("--from and --from-folder cannot be given together".into())
    );
}
