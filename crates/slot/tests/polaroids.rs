mod common;

use common::{app_playing_in, app_playing_with, tmp_root_with_carts, StubSnapshot};
use slot::app::Phase;
use slot_input::{Action, Btn};
use slot_store::{Core, Platform, StateRing};

#[test]
fn every_save_is_its_own_entry_with_state_and_picture() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.apply(Action::SaveState);
        let entries = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .list()
            .expect("list");
        assert_eq!(entries.len(), 1);
        assert_eq!(
            std::fs::read(&entries[0].state).expect("state"),
            [9u8; 1024]
        );
        assert!(
            !std::fs::read(&entries[0].thumb).expect("thumb").is_empty(),
            "the polaroid has no picture"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.apply(Action::SaveState);
        a.apply(Action::SaveState);
        assert_eq!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .list()
                .expect("list")
                .len(),
            2
        );
    }
}

#[test]
fn loading_takes_the_state_that_was_picked() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let (snapshot, loaded) = StubSnapshot::pair();
        let mut a = app_playing_with(d.path(), "Emerald", snapshot);
        a.apply(Action::SaveState);
        a.apply(Action::Polaroids);
        assert!(matches!(a.phase(), Phase::Polaroids { .. }));
        a.apply(Action::GbaDown(Btn::A));
        assert_eq!(
            loaded.lock().expect("loaded").as_deref(),
            Some(&[9u8; 1024][..])
        );
        assert!(
            matches!(a.phase(), Phase::Playing { .. }),
            "loading must hand the game back"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let ring = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
        ring.push(&[1u8; 16], b"png", "2026-08-09_00-00-01")
            .expect("push");
        ring.push(&[2u8; 16], b"png", "2026-08-09_00-00-02")
            .expect("push");
        let (snapshot, loaded) = StubSnapshot::pair();
        let mut a = app_playing_with(d.path(), "Emerald", snapshot);
        a.apply(Action::Polaroids);
        a.apply(Action::GbaDown(Btn::Right));
        a.apply(Action::GbaDown(Btn::A));
        assert_eq!(
            loaded.lock().expect("loaded").as_deref(),
            Some(&[1u8; 16][..])
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let ring = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
        ring.push(&[1u8; 16], b"png", "2026-08-09_00-00-01")
            .expect("push");
        ring.push(&[2u8; 16], b"png", "2026-08-09_00-00-02")
            .expect("push");
        let (snapshot, loaded) = StubSnapshot::pair();
        let mut a = app_playing_with(d.path(), "Emerald", snapshot);
        a.apply(Action::LoadState);
        assert_eq!(
            loaded.lock().expect("loaded").as_deref(),
            Some(&[2u8; 16][..])
        );
        assert!(matches!(a.phase(), Phase::Playing { .. }));
    }
}
