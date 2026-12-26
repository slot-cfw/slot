mod common;

use std::path::Path;

use common::{tmp_root_with_carts, write_gb_cart};
use slot::app::{App, Phase};
use slot_input::Btn;
use slot_store::{read_slot_state, write_slot_state, Platform, Recent, SlotState};
use tempfile::TempDir;

fn card() -> TempDir {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_gb_cart(&d, "Tetris", "TETRIS");
    d
}

fn favorite(platform: Platform, stem: &str) -> Recent {
    Recent {
        platform,
        stem: stem.into(),
    }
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

fn press(a: &mut App, btn: Btn) {
    common::through(a, btn);
}

fn go_to(a: &mut App, shelf: &str) {
    for _ in 0..8 {
        if a.shelf_platform_name() == Some(shelf) {
            return;
        }
        press(a, Btn::R1);
    }
    panic!("never reached the {shelf} shelf");
}

fn names(a: &mut App) -> Vec<String> {
    let mut names = Vec::new();
    for _ in 0..4 {
        press(a, Btn::R1);
        names.extend(a.shelf_platform_name().map(str::to_string));
    }
    names
}

#[test]
fn hearting_and_unhearting_save_the_right_cart() {
    {
        let d = card();
        let mut a = boot_with(d.path(), SlotState::default());
        assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
        let stem = a.selected_stem().unwrap().to_string();
        press(&mut a, Btn::Y);
        assert_eq!(
            read_slot_state(d.path()).favorites,
            [favorite(Platform::Gba, &stem)]
        );
        assert_eq!(a.toast(), None);
        assert_eq!(
            a.selected_stem(),
            Some(stem.as_str()),
            "hearting moved the shelf"
        );
    }
    {
        let d = card();
        let mut a = boot_with(
            d.path(),
            SlotState {
                favorites: vec![
                    favorite(Platform::Gba, "Emerald"),
                    favorite(Platform::Gb, "Tetris"),
                ],
                ..SlotState::default()
            },
        );
        go_to(&mut a, "Favorites");
        assert_eq!(a.selected_stem(), Some("Emerald"));
        press(&mut a, Btn::Y);
        assert_eq!(a.toast(), None);
        assert_eq!(a.shelf_platform_name(), Some("Favorites"));
        assert_eq!(a.selected_stem(), Some("Tetris"));
        assert_eq!(
            read_slot_state(d.path()).favorites,
            [favorite(Platform::Gb, "Tetris")]
        );
    }
    {
        let d = card();
        let mut a = boot_with(
            d.path(),
            SlotState {
                favorites: vec![favorite(Platform::Gb, "Tetris")],
                ..SlotState::default()
            },
        );
        go_to(&mut a, "Favorites");
        press(&mut a, Btn::Y);
        assert_ne!(a.shelf_platform_name(), Some("Favorites"));
        assert!(read_slot_state(d.path()).favorites.is_empty());
        assert!(!names(&mut a).iter().any(|n| n == "Favorites"));
    }
}
