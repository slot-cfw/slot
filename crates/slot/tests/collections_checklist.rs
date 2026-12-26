mod common;

use std::path::Path;

use common::{tmp_root_with_carts, write_gb_cart};
use slot::app::App;
use slot_input::{Btn, FAVORITE_HOLD_MS};
use slot_store::{write_slot_state, Platform, Recent, SlotState};
use tempfile::TempDir;

fn game(platform: Platform, stem: &str) -> Recent {
    Recent {
        platform,
        stem: stem.into(),
    }
}

fn put(root: &Path, name: &str, body: &str) {
    let dir = root.join("Collections");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), body).unwrap();
}

fn read(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join("Collections").join(name)).unwrap()
}

fn bare() -> TempDir {
    let d = tmp_root_with_carts(&["Apotris", "Drill Dozer", "Fusion"]);
    write_gb_cart(&d, "Catrap", "CATRAP");
    d
}

fn card() -> TempDir {
    let d = bare();
    put(d.path(), "Puzzlers.txt", "gba/Apotris\ngb/Catrap\n");
    put(d.path(), "Dozers.txt", "gba/Drill Dozer\n");
    put(d.path(), "order.txt", "Puzzlers\nDozers\n");
    d
}

fn boot_with(root: &Path, state: SlotState) -> App {
    write_slot_state(
        root,
        &SlotState {
            clock_set: true,
            ..state
        },
    )
    .expect("write slot.state");
    App::boot(root)
}

fn one_favorite() -> SlotState {
    SlotState {
        favorites: vec![game(Platform::Gba, "Drill Dozer")],
        ..SlotState::default()
    }
}

fn press(a: &mut App, btn: Btn) {
    common::through(a, btn);
}

fn go_to(a: &mut App, shelf: &str) {
    for _ in 0..12 {
        if a.shelf_platform_name() == Some(shelf) {
            return;
        }
        press(a, Btn::R1);
    }
    panic!("never reached the {shelf} shelf");
}

fn on_cart(a: &mut App, shelf: &str, stem: &str) {
    go_to(a, shelf);
    for _ in 0..4 {
        if a.selected_stem() == Some(stem) {
            return;
        }
        press(a, Btn::Right);
    }
    assert_eq!(a.selected_stem(), Some(stem));
}

fn hold(a: &mut App, btn: Btn) {
    common::hold(a, btn, FAVORITE_HOLD_MS);
}

fn to_choice(a: &mut App, name: &str) {
    for _ in 0..6 {
        if a.picked_choice() == Some(name) {
            return;
        }
        press(a, Btn::Right);
    }
    panic!("no {name} choice: {:?}", a.choice_names());
}

fn to_keyboard(a: &mut App) {
    on_cart(a, "Game Boy Advance", "Fusion");
    hold(a, Btn::Y);
    to_choice(a, "New Collection");
    press(a, Btn::A);
}

fn find(a: &App, want: &str) -> Option<(usize, usize)> {
    let kb = a.keyboard().expect("no keyboard");
    kb.rows().iter().enumerate().find_map(|(r, row)| {
        row.iter()
            .position(|cap| kb.label(*cap) == want)
            .map(|c| (r, c))
    })
}

fn key(a: &mut App, want: &str) {
    if find(a, want).is_none() {
        let flip = if a.keyboard().unwrap().symbols() {
            "abc"
        } else {
            "#+="
        };
        key(a, flip);
    }
    let (r, c) = find(a, want).unwrap_or_else(|| panic!("no {want} key"));
    for _ in 0..12 {
        if a.keyboard().unwrap().row() == r {
            break;
        }
        press(a, Btn::Down);
    }
    for _ in 0..12 {
        if a.keyboard().unwrap().col() == c {
            break;
        }
        press(a, Btn::Right);
    }
    press(a, Btn::A);
}

fn type_text(a: &mut App, text: &str) {
    for ch in text.chars() {
        match ch {
            ' ' => key(a, "Space"),
            _ => key(a, &ch.to_string()),
        }
    }
    assert!(a.keyboard().unwrap().text().ends_with(text));
}

#[test]
fn a_new_collection_name_never_overwrites_a_file_or_breaks_the_card() {
    {
        let d = card();
        let mut a = boot_with(d.path(), one_favorite());
        to_keyboard(&mut a);
        type_text(&mut a, "dozers");
        press(&mut a, Btn::Start);
        let kb = a.keyboard().unwrap();
        assert!(kb.alert());
        assert_eq!(
            kb.subtitle(),
            Some("Name already exists, use a different name")
        );
        assert_eq!(read(d.path(), "order.txt"), "Puzzlers\nDozers\n");
    }
    {
        for bad in ["", "order", ".hidden", "trail.", "a:b"] {
            let d = card();
            let mut a = boot_with(d.path(), one_favorite());
            to_keyboard(&mut a);
            if !bad.is_empty() {
                type_text(&mut a, bad);
            }
            press(&mut a, Btn::Start);
            let kb = a
                .keyboard()
                .unwrap_or_else(|| panic!("{bad:?} closed the keyboard"));
            assert_eq!(
                kb.subtitle(),
                Some("Name not allowed, use a different name"),
                "{bad:?}"
            );
            assert_eq!(kb.text(), bad);
            assert_eq!(read(d.path(), "order.txt"), "Puzzlers\nDozers\n", "{bad:?}");
        }
    }
    {
        let d = card();
        let mut a = boot_with(d.path(), one_favorite());
        to_keyboard(&mut a);
        type_text(&mut a, " racing ");
        press(&mut a, Btn::Start);
        assert!(a.keyboard().is_none());
        assert_eq!(read(d.path(), "racing.txt"), "gba/Fusion\n");
        assert_eq!(read(d.path(), "order.txt"), "Puzzlers\nDozers\nracing\n");
    }
}
