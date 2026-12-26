mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::read_guide_spot;
use slot_ui::QuickRow;

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn with_guide(lines: usize) -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let dir = d.path().join("Guides/GBA");
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = (0..lines).map(|i| format!("line {i}\n")).collect();
    std::fs::write(dir.join("Emerald.txt"), text).unwrap();
    let a = app_playing_in(d.path(), "Emerald");
    (d, a)
}

fn to_row(a: &mut App, row: QuickRow) {
    a.apply(Action::QuickMenu);
    for _ in 0..10 {
        if a.in_game_menu() == Some(row) {
            return;
        }
        press(a, Btn::Down);
    }
    panic!("{row:?} never came up, at {:?}", a.in_game_menu());
}

#[test]
fn leaving_the_guide_any_way_keeps_the_spot() {
    {
        let (d, mut a) = with_guide(500);
        a.apply(Action::Guide);
        let zoom = a.guide().unwrap().spot().zoom;
        press(&mut a, Btn::R1);
        press(&mut a, Btn::A);
        let left = a.guide().unwrap().spot();
        assert_eq!(left.zoom, zoom + 1);
        press(&mut a, Btn::Y);
        let path = d.path().join("Guides/GBA/Emerald.txt");
        assert_eq!(read_guide_spot(d.path(), &path), Some(left));
        a.apply(Action::Guide);
        assert_eq!(a.guide().unwrap().spot(), left);
    }
    {
        let (d, mut a) = with_guide(500);
        a.apply(Action::Guide);
        press(&mut a, Btn::R1);
        let left = a.guide().unwrap().spot();
        a.apply(Action::LidClose);
        assert!(a.guide().is_none());
        let path = d.path().join("Guides/GBA/Emerald.txt");
        assert_eq!(read_guide_spot(d.path(), &path), Some(left));
    }
    {
        let (d, mut a) = with_guide(500);
        a.apply(Action::Guide);
        press(&mut a, Btn::R1);
        let left = a.guide().unwrap().spot();
        a.apply(Action::PowerHold);
        assert!(a.powering_off());
        let path = d.path().join("Guides/GBA/Emerald.txt");
        assert_eq!(read_guide_spot(d.path(), &path), Some(left));
    }
}

#[test]
fn locking_android_in_the_in_game_menu_saves_and_leaves_it_open() {
    let (d, mut a) = with_guide(200);
    a.set_on_android(true);
    to_row(&mut a, QuickRow::Guide);
    a.apply(Action::LidClose);
    assert!(
        slot_store::StateRing::new(
            d.path(),
            slot_store::Platform::Gba,
            slot_store::Core::Mgba,
            "Emerald"
        )
        .read_resume()
        .unwrap()
        .is_some(),
        "locking in the menu did not make the game durable"
    );
    a.apply(Action::LidOpen);
    assert_eq!(a.in_game_menu(), Some(QuickRow::Guide));
    assert!(matches!(a.phase(), Phase::Playing { .. }));
}
