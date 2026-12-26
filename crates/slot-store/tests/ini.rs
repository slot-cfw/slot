use slot_store::ini;
use tempfile::tempdir;

const FILE: &str = "System/example.ini";

fn root_with(text: Option<&str>) -> tempfile::TempDir {
    let d = tempdir().unwrap();
    std::fs::create_dir(d.path().join("System")).unwrap();
    if let Some(text) = text {
        std::fs::write(d.path().join(FILE), text).unwrap();
    }
    d
}

const UNSAYABLE: [&str; 7] = [
    " Tetris",
    "Tetris ",
    "Cheats = On",
    "#1 Racer",
    ";Notes",
    "[Section]",
    "",
];

#[test]
fn a_key_that_would_not_read_back_is_refused() {
    {
        for key in UNSAYABLE {
            let d = root_with(Some("Emerald = actual\n"));
            let e = ini::write(d.path(), FILE, key, "stretch")
                .expect_err(&format!("{key:?} was written anyway"));
            assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput, "{key:?}");
            assert_eq!(
                std::fs::read_to_string(d.path().join(FILE)).unwrap(),
                "Emerald = actual\n",
                "{key:?} changed the file"
            );
        }
    }
    {
        let d = root_with(None);
        ini::write(d.path(), FILE, "Cheats = On", "stretch")
            .expect_err("the ambiguous line was written");
        ini::write(d.path(), FILE, "Cheats", "actual").unwrap();
        assert_eq!(
            std::fs::read_to_string(d.path().join(FILE)).unwrap(),
            "Cheats = actual\n"
        );
    }
    {
        for (key, value) in [
            ("[Hack] Game", Some("x")),
            ("a=b", Some("x")),
            (" A", None),
            ("A", Some("x\ny")),
        ] {
            let err = ini::set("", key, value).unwrap_err();
            assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput, "{key:?}");
        }
    }
}

#[test]
fn an_edit_changes_only_its_own_line() {
    {
        let text = "# keep me\n\nA = 1\nB = 2\nA = 3\nnot an entry\n";
        assert_eq!(
            ini::set(text, "A", Some("9")).unwrap(),
            "# keep me\n\nA = 9\nB = 2\nnot an entry\n"
        );
        assert_eq!(
            ini::set(text, "C", Some("4")).unwrap(),
            "# keep me\n\nA = 1\nB = 2\nA = 3\nnot an entry\nC = 4\n"
        );
        assert_eq!(
            ini::set(text, "A", None).unwrap(),
            "# keep me\n\nB = 2\nnot an entry\n"
        );
        assert_eq!(ini::set("", "A", None).unwrap(), "");
    }
    {
        let d = root_with(Some(concat!(
            "# Emerald = what I had before\n",
            "; Emerald = and before that\n",
            "[Emerald]\n",
            "= Emerald\n",
            "Emerald = actual\n",
            "Emeralds = actual\n",
        )));
        ini::write(d.path(), FILE, "Emerald", "stretch").unwrap();
        let text = std::fs::read_to_string(d.path().join(FILE)).unwrap();
        for kept in [
            "# Emerald = what I had before",
            "; Emerald = and before that",
            "[Emerald]",
            "= Emerald",
            "Emeralds = actual",
        ] {
            assert!(text.contains(kept), "{kept:?} was disturbed: {text:?}");
        }
        assert!(text.contains("Emerald = stretch"));
        assert!(!text.contains("Emerald = actual"));
    }
}

#[test]
fn a_file_that_will_not_read_as_text_is_left_alone_rather_than_replaced() {
    let d = root_with(None);
    let mut latin1 = b"Pok\xe9mon = actual\nEmerald = actual\n".to_vec();
    latin1.extend_from_slice(b"Metroid Fusion = stretch\n");
    std::fs::write(d.path().join(FILE), &latin1).unwrap();

    let e = ini::write(d.path(), FILE, "Emerald", "stretch")
        .expect_err("the unreadable file was overwritten");
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
    assert_eq!(
        std::fs::read(d.path().join(FILE)).unwrap(),
        latin1,
        "the rest of the card's choices were destroyed"
    );
}
