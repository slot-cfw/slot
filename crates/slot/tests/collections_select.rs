mod common;

use std::path::Path;

use common::{tmp_root_with_carts, write_gb_cart};
use slot::app::App;
use slot::editing::Edit;
use slot_input::{Btn, SELECT_HOLD_MS};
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

fn card() -> TempDir {
    let d = tmp_root_with_carts(&["Apotris", "Drill Dozer", "Fusion"]);
    write_gb_cart(&d, "Catrap", "CATRAP");
    put(d.path(), "Puzzlers.txt", "gba/Apotris\ngb/Catrap\n");
    put(d.path(), "Empty.txt", "");
    put(d.path(), "order.txt", "Puzzlers\nEmpty\n");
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

fn select_hold(a: &mut App) {
    common::hold(a, Btn::Select, SELECT_HOLD_MS);
    if let Some(Edit::Selecting { checked, .. }) = a.edit() {
        if !checked.is_empty() {
            press(a, Btn::A);
        }
    }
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

fn check_on(a: &mut App, shelf: &str, stem: &str) {
    go_to(a, shelf);
    for _ in 0..4 {
        if a.selected_stem() == Some(stem) {
            break;
        }
        press(a, Btn::Right);
    }
    assert_eq!(a.selected_stem(), Some(stem));
    press(a, Btn::A);
}

#[test]
fn three_ticked_with_one_already_in_adds_two() {
    let d = card();
    let mut a = boot_with(d.path(), one_favorite());
    select_hold(&mut a);
    check_on(&mut a, "Game Boy Advance", "Apotris");
    check_on(&mut a, "Game Boy Advance", "Drill Dozer");
    check_on(&mut a, "Game Boy Advance", "Fusion");
    press(&mut a, Btn::Start);
    to_choice(&mut a, "Puzzlers");
    press(&mut a, Btn::A);
    assert_eq!(
        read(d.path(), "Puzzlers.txt"),
        "gba/Apotris\ngb/Catrap\ngba/Drill Dozer\ngba/Fusion\n"
    );
    assert_eq!(a.collection_said().unwrap().1, "Added 2 to Puzzlers");
}
