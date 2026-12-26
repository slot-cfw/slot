mod common;

use std::path::Path;

use common::{tmp_root_with_carts, write_gb_cart};
use slot::app::App;
use slot_input::Btn;
use slot_store::{read_slot_state, write_slot_state, Platform, Recent, ShelfMode, SlotState};
use slot_ui::Toast;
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

fn bare_card() -> TempDir {
    let d = tmp_root_with_carts(&["Apotris", "Drill Dozer"]);
    write_gb_cart(&d, "Catrap", "CATRAP");
    d
}

fn card() -> TempDir {
    let d = bare_card();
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

fn name(a: &App) -> Option<String> {
    a.shelf_platform_name().map(str::to_string)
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

#[test]
fn a_missing_rom_is_hidden_and_its_line_kept() {
    let d = card();
    put(
        d.path(),
        "Puzzlers.txt",
        "gba/Apotris\ngba/Gone\ngb/Catrap\n",
    );
    let mut a = boot_with(d.path(), one_favorite());
    go_to(&mut a, "Favorites");
    press(&mut a, Btn::R2);
    assert_eq!(a.shelf_stems(), ["Apotris", "Catrap"]);
    assert_eq!(read(d.path(), "Puzzlers.txt").lines().count(), 3);
}

fn collections_mode(state: SlotState) -> SlotState {
    SlotState {
        shelf_mode: ShelfMode::Collections,
        ..state
    }
}

fn on_puzzlers(d: &TempDir) -> App {
    let mut a = boot_with(d.path(), one_favorite());
    go_to(&mut a, "Favorites");
    press(&mut a, Btn::R2);
    assert_eq!(a.shelf_platform_name(), Some("Puzzlers"));
    a
}

fn hold_y(a: &mut App) {
    common::hold(a, Btn::Y, slot_input::FAVORITE_HOLD_MS);
}

#[test]
fn remove_takes_out_only_that_game_and_keep_takes_out_none() {
    {
        let d = card();
        let mut a = on_puzzlers(&d);
        hold_y(&mut a);
        press(&mut a, Btn::A);
        assert!(a.edit().is_none());
        assert_eq!(read(d.path(), "Puzzlers.txt"), "gb/Catrap\n");
        assert_eq!(a.toast(), Some(Toast::Collection));
        assert_eq!(a.collection_said().unwrap().1, "Removed from Puzzlers");
        assert_eq!(a.shelf_platform_name(), Some("Puzzlers"));
        assert_eq!(a.shelf_stems(), ["Catrap"]);
        assert_eq!(a.selected_stem(), Some("Catrap"));
        assert_eq!(
            read_slot_state(d.path()).favorites,
            [game(Platform::Gba, "Drill Dozer")]
        );
    }
    {
        let d = card();
        let mut a = on_puzzlers(&d);
        press(&mut a, Btn::Right);
        assert_eq!(a.selected_stem(), Some("Catrap"));
        hold_y(&mut a);
        press(&mut a, Btn::A);
        assert_eq!(read(d.path(), "Puzzlers.txt"), "gba/Apotris\n");
        assert_eq!(a.selected_stem(), Some("Apotris"));
    }
    {
        let d = card();
        let mut a = on_puzzlers(&d);
        hold_y(&mut a);
        press(&mut a, Btn::B);
        assert!(a.edit().is_none());
        assert_eq!(read(d.path(), "Puzzlers.txt"), "gba/Apotris\ngb/Catrap\n");
        assert_eq!(a.selected_stem(), Some("Apotris"));
    }
}

#[test]
fn removing_the_last_game_deletes_only_that_collection_and_lands_on_a_shelf() {
    {
        let d = card();
        let mut a = on_puzzlers(&d);
        press(&mut a, Btn::R2);
        assert_eq!(a.shelf_platform_name(), Some("Dozers"));
        hold_y(&mut a);
        assert_eq!(a.removing(), Some(("Dozers", true)));
        press(&mut a, Btn::A);
        assert!(!d.path().join("Collections/Dozers.txt").exists());
        assert_eq!(read(d.path(), "order.txt"), "Puzzlers\n");
        assert_eq!(a.collection_names(), ["Puzzlers"]);
        assert_eq!(a.collection_said().unwrap().1, "Removed from Dozers");
        let mut seen = Vec::new();
        for _ in 0..4 {
            press(&mut a, Btn::R2);
            seen.extend(name(&a));
        }
        assert!(!seen.iter().any(|n| n == "Dozers"), "{seen:?}");
    }
    {
        let d = card();
        let mut a = boot_with(d.path(), SlotState::default());
        go_to(&mut a, "Puzzlers");
        press(&mut a, Btn::R2);
        assert_eq!(a.shelf_platform_name(), Some("Dozers"));
        hold_y(&mut a);
        press(&mut a, Btn::A);
        assert_eq!(a.shelf_platform_name(), Some("Puzzlers"));
    }
    {
        let d = bare_card();
        put(d.path(), "Dozers.txt", "gba/Drill Dozer\n");
        let mut a = boot_with(d.path(), SlotState::default());
        go_to(&mut a, "Dozers");
        hold_y(&mut a);
        press(&mut a, Btn::A);
        let shelf = a.shelf_platform_name().map(str::to_string);
        assert!(
            matches!(shelf.as_deref(), Some("Game Boy" | "Game Boy Advance")),
            "{shelf:?}"
        );
    }
    {
        let d = card();
        let mut a = boot_with(d.path(), collections_mode(one_favorite()));
        go_to(&mut a, "Dozers");
        hold_y(&mut a);
        press(&mut a, Btn::A);
        assert_eq!(a.shelf_platform_name(), Some("Favorites"));
    }
}

fn mixed() -> TempDir {
    let d = tmp_root_with_carts(&["Apotris", "Drill Dozer", "Fusion", "Boktai"]);
    write_gb_cart(&d, "Catrap", "CATRAP");
    put(
        d.path(),
        "Mixed.txt",
        "gba/Apotris\ngba/Drill Dozer\ngba/Fusion\ngba/Boktai\ngb/Catrap\n",
    );
    d
}

fn on_mixed(d: &TempDir) -> App {
    let mut a = boot_with(d.path(), SlotState::default());
    go_to(&mut a, "Mixed");
    assert_eq!(a.selected_stem(), Some("Apotris"));
    a
}

fn settle(a: &mut App, ms: u64) {
    for _ in 0..ms / 10 {
        a.update(0.010);
    }
}

fn hold_dir(a: &mut App, btn: Btn, ms: u64) {
    a.apply(slot_input::Action::GbaDown(btn));
    settle(a, ms);
    a.apply(slot_input::Action::GbaUp(btn));
}

const MIXED: [&str; 5] = ["Apotris", "Drill Dozer", "Fusion", "Boktai", "Catrap"];

#[test]
fn moving_a_game_saves_on_a_and_restores_on_b() {
    {
        let d = mixed();
        let mut a = on_mixed(&d);
        press(&mut a, Btn::X);
        hold_dir(&mut a, Btn::Right, 20);
        settle(&mut a, 1000);
        assert_eq!(
            read(d.path(), "Mixed.txt"),
            "gba/Apotris\ngba/Drill Dozer\ngba/Fusion\ngba/Boktai\ngb/Catrap\n"
        );
        press(&mut a, Btn::A);
        assert!(a.edit().is_none());
        assert_eq!(
            read(d.path(), "Mixed.txt"),
            "gba/Drill Dozer\ngba/Apotris\ngba/Fusion\ngba/Boktai\ngb/Catrap\n"
        );
    }
    {
        let d = mixed();
        let mut a = on_mixed(&d);
        press(&mut a, Btn::X);
        hold_dir(&mut a, Btn::Right, 20);
        settle(&mut a, 1000);
        press(&mut a, Btn::B);
        assert!(a.edit().is_none());
        assert_eq!(a.shelf_stems(), MIXED);
        assert_eq!(a.selected_stem(), Some("Apotris"));
        assert_eq!(
            read(d.path(), "Mixed.txt"),
            "gba/Apotris\ngba/Drill Dozer\ngba/Fusion\ngba/Boktai\ngb/Catrap\n"
        );
    }
}

fn four() -> TempDir {
    let d = bare_card();
    put(d.path(), "Racing.txt", "gba/Drill Dozer\n");
    put(d.path(), "Empty.txt", "");
    put(d.path(), "Puzzlers.txt", "gba/Apotris\ngb/Catrap\n");
    put(d.path(), "Dozers.txt", "gba/Drill Dozer\n");
    put(d.path(), "order.txt", "Racing\nEmpty\nPuzzlers\nDozers\n");
    d
}

fn flip_to(a: &mut App, shelf: &str) {
    go_to(a, "Favorites");
    for _ in 0..6 {
        if a.shelf_platform_name() == Some(shelf) {
            return;
        }
        press(a, Btn::R2);
    }
    panic!("never flipped to {shelf}");
}

fn hold_x(a: &mut App) {
    common::hold(a, Btn::X, slot_input::FAVORITE_HOLD_MS);
}

#[test]
fn moving_a_collection_keeps_every_name_and_b_restores() {
    {
        let d = four();
        let mut a = boot_with(d.path(), one_favorite());
        flip_to(&mut a, "Puzzlers");
        hold_x(&mut a);
        hold_dir(&mut a, Btn::Right, 20);
        settle(&mut a, 1000);
        press(&mut a, Btn::A);
        assert!(a.edit().is_none());
        assert_eq!(
            read(d.path(), "order.txt"),
            "Racing\nEmpty\nDozers\nPuzzlers\n"
        );
        assert_eq!(a.shelf_platform_name(), Some("Puzzlers"));
        assert_eq!(a.shelf_stems(), ["Apotris", "Catrap"]);
    }
    {
        let d = four();
        let mut a = boot_with(d.path(), one_favorite());
        flip_to(&mut a, "Racing");
        hold_x(&mut a);
        hold_dir(&mut a, Btn::Left, 20);
        settle(&mut a, 1000);
        press(&mut a, Btn::A);
        assert_eq!(
            read(d.path(), "order.txt"),
            "Dozers\nPuzzlers\nRacing\nEmpty\n"
        );
    }
    {
        let d = four();
        let mut a = boot_with(d.path(), one_favorite());
        flip_to(&mut a, "Puzzlers");
        hold_x(&mut a);
        hold_dir(&mut a, Btn::Right, 20);
        settle(&mut a, 1000);
        press(&mut a, Btn::B);
        assert!(a.edit().is_none());
        assert_eq!(
            read(d.path(), "order.txt"),
            "Racing\nEmpty\nPuzzlers\nDozers\n"
        );
        assert_eq!(a.shelf_platform_name(), Some("Puzzlers"));
    }
}
