mod common;

use common::tmp_root;
use slot_store::{read_slot_state, write_slot_state, Platform, Recent, SlotState};

fn favorite(platform: Platform, stem: &str) -> Recent {
    Recent {
        platform,
        stem: stem.into(),
    }
}

fn clocked() -> SlotState {
    SlotState {
        clock_set: true,
        ..SlotState::default()
    }
}

#[test]
fn favorites_survive_a_restart_and_a_garbled_line() {
    {
        let d = tmp_root();
        let mut s = clocked();
        s.toggle_favorite(Platform::Gba, "Pokemon - Emerald Version (USA, Europe)");
        s.toggle_favorite(Platform::Gbc, "Tetris DX");
        write_slot_state(d.path(), &s).unwrap();
        assert_eq!(read_slot_state(d.path()), s);
    }
    {
        let d = tmp_root();
        let mut s = clocked();
        s.toggle_favorite(Platform::Gba, "Emerald");
        write_slot_state(d.path(), &s).unwrap();
        let path = d.path().join("Config/favorites.txt");
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str("n64/Mario\ngba/\nnothing\ngba/Emerald\n");
        std::fs::write(&path, text).unwrap();
        assert_eq!(
            read_slot_state(d.path()).favorites,
            [favorite(Platform::Gba, "Emerald")]
        );
    }
}
