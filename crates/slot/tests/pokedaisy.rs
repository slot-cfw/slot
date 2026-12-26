#![cfg(feature = "pokedaisy")]

use slot_store::{Core, Platform};

#[test]
fn pokedaisy_is_offered_only_to_its_games_beside_the_seated_core() {
    {
        for code in ["BPEE", "BPRE", "BPGE", "AXVE", "AXPE"] {
            assert_eq!(
                Core::pair_for(Platform::Gba, code, Core::Mgba),
                [Core::Mgba, Core::Pokedaisy],
                "{code}"
            );
        }
        for code in ["AMKE", "", "BPE"] {
            assert_eq!(
                Core::pair_for(Platform::Gba, code, Core::Mgba),
                [Core::Mgba, Core::Gpsp],
                "{code:?}"
            );
        }
    }
    {
        assert_eq!(
            Core::pair_for(Platform::Gba, "BPEE", Core::Gpsp),
            [Core::Gpsp, Core::Pokedaisy]
        );
    }
    {
        for (platform, title) in [
            (Platform::Gb, "POKEMON RED"),
            (Platform::Gb, "POKEMON BLU"),
            (Platform::Gb, "POKEMON YEL"),
            (Platform::Gbc, "POKEMON YEL"),
            (Platform::Gbc, "POKEMON_GLD"),
            (Platform::Gbc, "POKEMON_SLV"),
            (Platform::Gbc, "PM_CRYSTAL"),
        ] {
            for seat in [Core::Gambatte, Core::Mgba] {
                assert_eq!(
                    Core::pair_for(platform, title, seat),
                    [seat, Core::Pokedaisy],
                    "{title}"
                );
            }
        }
        for title in ["TETRIS", "", "POKEMON TRA", "BPEE"] {
            assert_eq!(
                Core::pair_for(Platform::Gb, title, Core::Gambatte),
                [Core::Mgba, Core::Gambatte],
                "{title:?}"
            );
        }
        assert_eq!(
            Core::pair_for(Platform::Gbav, "BPEE", Core::Mgba),
            [Core::Mgba, Core::Gpsp]
        );
    }
}
