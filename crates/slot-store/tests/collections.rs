mod common;

use common::tmp_root;
use slot_store::{
    name_ok, read_collections, write_collection, Collection, Platform, Recent, COLLECTIONS_DIR,
    ORDER_FILE,
};
use std::path::Path;

fn game(platform: Platform, stem: &str) -> Recent {
    Recent {
        platform,
        stem: stem.into(),
    }
}

fn put(root: &Path, name: &str, body: &str) {
    let dir = root.join(COLLECTIONS_DIR);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), body).unwrap();
}

fn order(root: &Path) -> String {
    std::fs::read_to_string(root.join(COLLECTIONS_DIR).join(ORDER_FILE)).unwrap()
}

fn names(root: &Path) -> Vec<String> {
    read_collections(root).into_iter().map(|c| c.name).collect()
}

#[test]
fn order_txt_is_repaired_to_match_the_files() {
    {
        let d = tmp_root();
        put(d.path(), "Puzzlers.txt", "");
        put(d.path(), "Zelda.txt", "");
        put(d.path(), "Arcade.txt", "");
        put(d.path(), ORDER_FILE, "Puzzlers\n");
        assert_eq!(names(d.path()), ["Puzzlers", "Arcade", "Zelda"]);
        assert_eq!(order(d.path()), "Puzzlers\nArcade\nZelda\n");
    }
    {
        let d = tmp_root();
        put(d.path(), "Puzzlers.txt", "");
        put(d.path(), ORDER_FILE, "Gone\nPuzzlers\n");
        assert_eq!(names(d.path()), ["Puzzlers"]);
        assert_eq!(order(d.path()), "Puzzlers\n");
    }
    {
        let d = tmp_root();
        put(d.path(), "puzzlers.txt", "");
        put(d.path(), ORDER_FILE, "Puzzlers\n");
        assert_eq!(names(d.path()), ["puzzlers"]);
    }
}

#[test]
fn hand_edited_collections_keep_every_game() {
    {
        let d = tmp_root();
        put(
            d.path(),
            "Mix.txt",
            "gba/Apotris\r\n\r\n gb/Catrap \ngba/Apotris\nnonsense\n",
        );
        let c = read_collections(d.path());
        assert_eq!(
            c[0].games,
            [game(Platform::Gba, "Apotris"), game(Platform::Gb, "Catrap")]
        );
    }
    {
        let d = tmp_root();
        put(d.path(), "Mix.txt", "\u{feff}gba/Apotris\ngb/Catrap\n");
        let c = read_collections(d.path());
        assert_eq!(
            c[0].games,
            [game(Platform::Gba, "Apotris"), game(Platform::Gb, "Catrap")]
        );
    }
    {
        let d = tmp_root();
        let dir = d.path().join(COLLECTIONS_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Mix.txt"), b"gba/Apotris\ngba/Pok\xe9mon\n").unwrap();
        let c = read_collections(d.path());
        assert_eq!(
            c[0].games,
            [
                game(Platform::Gba, "Apotris"),
                game(Platform::Gba, "Pokémon")
            ]
        );
    }
}

#[test]
fn writing_a_collection_round_trips() {
    let d = tmp_root();
    let c = Collection {
        name: "Dragon Ball".into(),
        games: vec![
            game(Platform::Gba, "Advanced Adventure"),
            game(Platform::Gb, "Z"),
        ],
    };
    write_collection(d.path(), &c).unwrap();
    assert_eq!(read_collections(d.path()), vec![c]);
}

#[test]
fn names_that_cannot_be_files_are_refused() {
    let existing = vec![Collection {
        name: "Puzzlers".into(),
        games: vec![],
    }];
    for bad in [
        "",
        "order",
        "ORDER",
        "a/b",
        "a:b",
        "a\\b",
        "a*",
        "a?",
        "a\"",
        "a<",
        "a>",
        "a|",
        "name.",
        "name ",
        "puzzlers",
        ".hack",
        "x".repeat(252).as_str(),
    ] {
        assert!(!name_ok(bad, &existing), "{bad:?} was allowed");
    }
    assert!(name_ok("Dragon Ball", &existing));
    assert!(name_ok(&"x".repeat(251), &existing));
}
