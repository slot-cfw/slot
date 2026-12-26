mod common;

use common::{boot, tmp_root_with_carts};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::{read_slot_state, write_slot_state, Platform, SlotState};

fn seated(cart: &str) -> SlotState {
    SlotState {
        cart: Some(cart.into()),
        clock_set: true,
        ..Default::default()
    }
}

#[test]
fn a_cart_that_is_gone_takes_its_shelf_out_of_the_slot_with_it() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            cart: Some("Deleted".into()),
            cart_platform: Some(Platform::Gbc),
            clock_set: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut a = App::boot(d.path());
    a.apply(Action::MuteToggle);
    a.flush_state();
    let s = read_slot_state(d.path());
    assert_eq!(s.cart, None);
    assert_eq!(
        s.cart_platform, None,
        "the card names a shelf beside a line that names no cart"
    );
}

#[test]
fn a_cart_that_fails_to_load_leaves_the_slot_empty() {
    let d = tmp_root_with_carts(&["Emerald"]);
    write_slot_state(d.path(), &seated("Emerald")).unwrap();
    let mut a = App::boot(d.path());
    a.on_core_failed();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(matches!(a.phase(), Phase::Shelf));
    assert_eq!(read_slot_state(d.path()).cart, None);
}

fn two_tetrises() -> tempfile::TempDir {
    let d = tmp_root_with_carts(&["Tetris", "Emerald"]);
    common::write_gb_cart(&d, "Tetris", "TETRIS");
    d
}

fn resumed(d: &tempfile::TempDir, platform: Option<Platform>) -> App {
    write_slot_state(
        d.path(),
        &SlotState {
            cart: Some("Tetris".into()),
            cart_platform: platform,
            clock_set: true,
            ..Default::default()
        },
    )
    .unwrap();
    App::boot(d.path())
}

#[test]
fn the_card_decides_which_tetris_comes_back() {
    {
        let d = two_tetrises();
        for platform in [Platform::Gb, Platform::Gba] {
            let a = resumed(&d, Some(platform));
            let cart = a.seated_cart().expect("nothing seated");
            assert_eq!(
                cart.platform, platform,
                "the card named {platform:?} and a {:?} cart came back",
                cart.platform
            );
            assert!(
                cart.rom.ends_with(format!(
                    "{}/Tetris.{}",
                    platform.dir_name(),
                    platform.extensions()[0]
                )),
                "the rom the slot is holding is {:?}",
                cart.rom
            );
        }
    }
    {
        let d = two_tetrises();
        let a = resumed(&d, None);
        assert_eq!(
            a.seated_cart().expect("nothing seated").platform,
            Platform::Gba
        );
    }
    {
        let d = two_tetrises();
        let a = resumed(&d, Some(Platform::Gbc));
        assert!(
            matches!(a.phase(), Phase::Shelf),
            "a Colour Tetris that is not on the card seated something: {:?}",
            a.phase()
        );
    }
}

#[test]
fn seating_a_cart_records_the_shelf_it_came_off() {
    let d = two_tetrises();
    let mut a = boot(d.path());
    common::through(&mut a, Btn::R1);
    assert_eq!(
        a.selected_stem(),
        Some("Tetris"),
        "the shoulder did not ring to the Game Boy shelf"
    );
    a.apply(Action::Insert);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    let s = read_slot_state(d.path());
    assert_eq!(
        (s.cart.as_deref(), s.cart_platform),
        (Some("Tetris"), Some(Platform::Gb)),
        "the card does not say which Tetris is in the slot"
    );

    let again = App::boot(d.path());
    assert_eq!(
        again.seated_cart().expect("nothing seated").platform,
        Platform::Gb
    );
}

#[test]
fn boot_backs_up_and_renames_old_save_states() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let dir = d.path().join("States/GBA/mgba/Emerald");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("2026-08-09_00-00-01.state"), b"one").unwrap();
    std::fs::write(dir.join("2026-08-09_00-00-01.png"), b"png").unwrap();
    let _a = App::boot(d.path());
    assert_eq!(
        std::fs::read(dir.join("0_2026-08-09_00-00-01.state")).unwrap(),
        b"one"
    );
    assert!(dir.join("0_2026-08-09_00-00-01.png").is_file());
    assert!(!dir.join("2026-08-09_00-00-01.state").exists());
    assert_eq!(
        std::fs::read(
            d.path()
                .join("Backup/States/GBA/mgba/Emerald/2026-08-09_00-00-01.state")
        )
        .unwrap(),
        b"one"
    );
}
