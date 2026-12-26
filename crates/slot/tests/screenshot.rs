mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::App;
use slot_input::Action;
use slot_store::{Platform, ShotDir};

#[test]
fn two_shots_in_one_second_are_two_files() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.shot_taken(4, 2, vec![0x80; 4 * 2 * 4]);
    a.shot_taken(4, 2, vec![0x40; 4 * 2 * 4]);
    a.flush_shots();
    let shots = ShotDir::new(d.path(), Platform::Gba, "Emerald")
        .list()
        .expect("list");
    assert_eq!(shots.len(), 2);
    assert_ne!(shots[0].stamp, shots[1].stamp);
    assert!(shots.iter().all(|s| s.stamp.len() == 23), "{shots:?}");
}

fn press(a: &mut App, btn: slot_input::Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn open_viewer(a: &mut App) {
    a.apply(Action::QuickMenu);
    for _ in 0..6 {
        if a.in_game_menu() == Some(slot_ui::QuickRow::Screenshots) {
            break;
        }
        press(a, slot_input::Btn::Down);
    }
    assert_eq!(a.in_game_menu(), Some(slot_ui::QuickRow::Screenshots));
    press(a, slot_input::Btn::A);
    assert!(a.shot_viewer().is_some(), "the viewer did not open");
    wait_listed(a);
}

fn wait_listed(a: &mut App) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while a.shot_viewer().is_some_and(|v| v.is_empty()) {
        assert!(std::time::Instant::now() < until, "the list never arrived");
        std::thread::sleep(std::time::Duration::from_millis(2));
        a.tick_ms(a.now() + 1);
    }
}

fn shots(n: usize) -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    for i in 0..n {
        a.shot_taken(4, 2, vec![i as u8; 32]);
    }
    a.flush_shots();
    (d, a)
}

fn index(a: &App) -> Option<usize> {
    a.shot_viewer().map(|v| v.index)
}

#[test]
fn settling_saves_also_writes_a_queued_shot() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.shot_taken(720, 480, vec![0x80; 720 * 480 * 4]);
    a.settle_saves();
    assert_eq!(
        ShotDir::new(d.path(), Platform::Gba, "Emerald")
            .list()
            .unwrap()
            .len(),
        1,
        "power off would drop the shot still in the queue"
    );
}

fn tick_at(a: &mut App, at: &[usize]) {
    for &i in at {
        while index(a).unwrap() < i {
            press(a, slot_input::Btn::Right);
        }
        press(a, slot_input::Btn::A);
    }
}

#[test]
fn deleting_the_ticked_shots_removes_them_all() {
    let (d, mut a) = shots(5);
    open_viewer(&mut a);
    let before: Vec<String> = a
        .shot_viewer()
        .unwrap()
        .entries
        .iter()
        .map(|e| e.stamp.clone())
        .collect();
    press(&mut a, slot_input::Btn::Select);
    tick_at(&mut a, &[0, 2, 3]);
    press(&mut a, slot_input::Btn::Y);
    assert!(a.delete_prompt());
    assert_eq!(a.shots_to_delete(), 3);
    press(&mut a, slot_input::Btn::X);
    a.flush_shots();
    let mut kept = vec![before[1].clone(), before[4].clone()];
    kept.sort();
    let mut left: Vec<String> = ShotDir::new(d.path(), Platform::Gba, "Emerald")
        .list()
        .unwrap()
        .into_iter()
        .map(|s| s.stamp)
        .collect();
    left.sort();
    assert_eq!(left, kept, "the wrong screenshots were deleted");
    assert_eq!(a.shot_viewer().map(|v| v.entries.len()), Some(2));
    assert!(a.shot_viewer().is_some_and(|v| !v.selecting()));
}
