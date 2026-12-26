mod common;

use common::{app_playing_in, app_playing_with, tmp_root_with_carts, CoreSnapshot};
use slot_input::Action;
use slot_store::{Core, Platform, StateRing};

#[test]
fn undoing_a_save_removes_it_and_restores_the_evicted_entry() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    for i in 0..10 {
        r.push(&[i as u8; 64], b"png", &format!("2026-08-09_00-00-{i:02}"))
            .unwrap();
    }
    let mut a = app_playing_in(d.path(), "Emerald");
    a.apply_at(Action::SaveState, 1_000);
    assert_eq!(r.list().unwrap().len(), 10);
    assert!(r
        .list()
        .unwrap()
        .iter()
        .all(|e| e.stamp != "2026-08-09_00-00-00"));

    a.undo(2_000);
    let l = r.list().unwrap();
    assert_eq!(l.len(), 10);
    assert!(
        l.iter().any(|e| e.stamp == "2026-08-09_00-00-00"),
        "the evicted oldest entry was not restored"
    );
}

#[test]
fn a_save_behind_the_newest_stamp_survives_a_full_ring() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    for i in 0..10 {
        r.push(&[i as u8; 64], b"png", &format!("2099-01-01_00-00-{i:02}"))
            .unwrap();
    }
    let mut a = app_playing_in(d.path(), "Emerald");
    a.apply_at(Action::SaveState, 1_000);
    let l = r.list().unwrap();
    assert_eq!(l.len(), 10);
    assert_eq!(
        l[0].stamp, "2099-01-01_00-00-10",
        "the new save was not stamped after the newest one"
    );
    assert!(
        l.iter().all(|e| e.stamp != "2099-01-01_00-00-00"),
        "the oldest entry was kept instead of making room"
    );
}

#[test]
fn undoing_a_load_or_reset_restores_the_game() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let core = CoreSnapshot::new();
        let mut a = app_playing_with(d.path(), "Emerald", core.boxed());
        core.run_frame();
        a.apply_at(Action::SaveState, 500);
        for _ in 0..120 {
            core.run_frame();
        }
        let before = core.bytes();
        a.apply_at(Action::LoadState, 1_000);
        assert_ne!(core.bytes(), before, "the load never moved the core");
        a.undo(2_000);
        assert_eq!(core.bytes(), before);
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let core = CoreSnapshot::new();
        let mut a = app_playing_with(d.path(), "Emerald", core.boxed());
        let start = core.bytes();
        for _ in 0..120 {
            core.run_frame();
        }
        let before = core.bytes();
        a.apply_at(Action::Reset, 1_000);
        assert_eq!(core.bytes(), start);
        assert_eq!(a.undo_label(), Some("undo reset"));
        a.undo(2_000);
        assert_eq!(core.bytes(), before);
    }
}

#[test]
fn a_reset_is_refused_while_linked() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let core = CoreSnapshot::new();
    let mut a = app_playing_with(d.path(), "Emerald", core.boxed());
    core.run_frame();
    let before = core.bytes();
    a.begin_link(0);
    a.apply_at(Action::Reset, 1_000);
    assert_eq!(core.bytes(), before);
    assert!(!a.undo_available(1_000));
}

#[test]
fn ejecting_the_cart_takes_its_undo_with_it() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.apply_at(Action::SaveState, 1_000);
    a.apply_at(Action::Eject, 1_100);
    assert!(!a.undo_available(1_200));
}
