//! Several folders in one store, each under the name its reader gave.
use super::folder::{folder, kept};
use super::*;
use std::fs;

fn read(query: &str, from: &Path, name: &str, dir: &Path) -> Ran {
    let from = from.to_str().unwrap();
    let words = format!("find|{query}|--from-folder|{from}|--name|{name}|--time|7");
    find(&words, dir, None)
}

#[test]
fn two_folders_live_in_one_store_and_a_question_reaches_both() {
    let notes = folder(&[("durand.md", b"The supplier of Durand is a processor.")]);
    let law = folder(&[(
        "article-28.txt",
        b"A processor acts on the controller's instructions.",
    )]);
    let dir = store();
    read("processor", &notes, "notes", &dir);
    let ran = read("processor", &law, "law", &dir);
    assert_eq!(
        kept(&dir),
        ["file:notes/durand.md", "file:law/article-28.txt"]
    );
    assert!(ran.out.contains(r#""hits":2}"#), "{}", ran.out);
}

#[test]
fn a_reading_under_a_name_touches_no_other_name() {
    let notes = folder(&[("a.txt", b"A well."), ("b.txt", b"A well too.")]);
    let law = folder(&[("a.txt", b"A law on wells.")]);
    let dir = store();
    read("well", &notes, "notes", &dir);
    read("well", &law, "law", &dir);
    // A name that begins like another is another: `law` is not `laws`.
    read("well", &law, "laws", &dir);
    fs::remove_file(notes.join("b.txt")).unwrap();
    read("well", &notes, "notes", &dir);
    fs::remove_file(law.join("a.txt")).unwrap();
    let emptied = read("well", &law, "law", &dir);
    assert_eq!(emptied.code, 0, "{}", emptied.why);
    assert_eq!(kept(&dir), ["file:laws/a.txt", "file:notes/a.txt"]);
}

#[test]
fn a_folder_is_read_under_a_name_made_of_plain_signs() {
    let parsed = |words: &str| command(words.split(' ').map(Into::into)).err();
    let name = Some(
        "--name must be 1 to 64 letters, digits, - or _, and begin with a letter or a digit"
            .to_owned(),
    );
    assert_eq!(
        parsed("find q --store d --from-folder f"),
        Some("--from-folder requires --name".into())
    );
    assert_eq!(
        parsed("find q --store d --name n"),
        Some("--name is only valid with --from-folder".into())
    );
    for bad in ["a/b", "..", "a b", "é", &"n".repeat(65), "a:b"] {
        let words = format!("find q --store d --from-folder f --name {bad}");
        let args = words.split(' ').filter(|w| !w.is_empty()).map(Into::into);
        // A name with a space is two words here: it fails as an operand.
        if !bad.contains(' ') {
            assert_eq!(command(args).err(), name, "{bad}");
        }
    }
    assert!(parsed("find q --store d --from-folder f --name My-notes_2").is_none());
}
