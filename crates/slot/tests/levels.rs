mod common;

use common::{app_playing_with_volume, tmp_root_with_carts};
use slot_input::Action;

#[test]
fn the_mute_chord_restores_the_level_it_found() {
    {
        for start in [0u8, 5, 60, 100] {
            let d = tmp_root_with_carts(&["Emerald"]);
            let mut a = app_playing_with_volume(d.path(), start);
            a.apply_at(Action::VolumeUp, 0);
            a.apply_at(Action::VolumeDown, 40);
            a.apply_at(Action::MuteToggle, 60);
            assert!(a.muted(), "not muted from {start}");
            a.apply_at(Action::MuteToggle, 2_000);
            assert_eq!(a.volume(), start, "unmuted to the wrong level from {start}");
        }
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_with_volume(d.path(), 70);
        a.apply_at(Action::MuteToggle, 0);
        a.apply_at(Action::VolumeDown, 1_000);
        a.apply_at(Action::VolumeUp, 1_060);
        a.apply_at(Action::MuteToggle, 1_060);
        assert!(!a.muted(), "the unmute chord muted it again");
        assert_eq!(a.volume(), 70);
    }
}
