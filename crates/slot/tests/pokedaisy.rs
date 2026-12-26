#![cfg(feature = "pokedaisy")]

mod common;

use common::{boot, tmp_root_with_carts, StubSnapshot};
use slot::app::{BottomSource, Phase};
use slot_store::{Core, Platform};

#[cfg(feature = "nds")]
fn playing(core: Core) -> (tempfile::TempDir, slot::app::App) {
    playing_on(core, (1024, 768), true)
}

fn playing_on(
    core: Core,
    panel: (u32, u32),
    two_panels: bool,
) -> (tempfile::TempDir, slot::app::App) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = boot(d.path());
    a.set_two_panels(two_panels);
    a.set_panel(panel);
    a.set_snapshot(StubSnapshot::boxed());
    a.apply(slot_input::Action::Insert);
    a.set_core(core);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(
        matches!(a.phase(), Phase::Playing { .. }),
        "{:?}",
        a.phase()
    );
    (d, a)
}

#[cfg(feature = "nds")]
#[test]
fn the_companion_has_the_bottom_screen_only_on_pokedaisy() {
    let (_d, a) = playing(Core::Pokedaisy);
    assert_eq!(a.bottom_source(), BottomSource::Companion);
    let (_d, a) = playing(Core::Mgba);
    assert_eq!(a.bottom_source(), BottomSource::Black);
}

#[cfg(feature = "nds")]
#[test]
fn the_volume_shows_over_the_game_on_two_screens() {
    use slot::screen::Screen;
    use slot_gfx::Draw;
    for core in [Core::Pokedaisy, Core::Mgba] {
        let (_d, mut a) = playing(core);
        a.set_game_ready(true);
        a.update(1.0);
        let drawn = |a: &slot::app::App, screen| {
            let mut out = Vec::new();
            a.draw_screen(screen, &mut out);
            out
        };
        let before = drawn(&a, Screen::Top);
        assert!(matches!(before[..], [Draw::Game]), "{core:?}");
        a.apply(slot_input::Action::VolumeUp);
        a.update(1.0 / 60.0);
        let top = drawn(&a, Screen::Top);
        assert!(matches!(top[0], Draw::Game), "{core:?}");
        assert!(top.len() > 1, "{core:?} drew no volume");
        assert!(drawn(&a, Screen::Bottom).is_empty(), "{core:?}");
    }
}

#[cfg(feature = "nds")]
#[test]
fn a_border_flashes_on_the_screen_that_takes_the_buttons() {
    use slot::screen::Screen;
    let (_d, mut a) = playing(Core::Pokedaisy);
    a.set_game_ready(true);
    a.update(1.0);
    let glow = |a: &slot::app::App| [Screen::Top, Screen::Bottom].map(|s| a.focus_glow(s));
    let top = |a: &slot::app::App| {
        let mut out = Vec::new();
        a.draw_screen(Screen::Top, &mut out);
        out.len()
    };
    a.set_companion_focused(false);
    assert_eq!(glow(&a), [0.0, 0.0]);
    a.set_companion_focused(true);
    assert_eq!(glow(&a), [0.0, 1.0]);
    assert_eq!(top(&a), 1);
    a.update(0.4);
    a.set_companion_focused(true);
    let fading = a.focus_glow(Screen::Bottom);
    assert!(fading > 0.0 && fading < 1.0, "{fading}");
    a.update(0.4);
    assert_eq!(glow(&a), [0.0, 0.0]);
    a.set_companion_focused(false);
    assert_eq!(glow(&a), [1.0, 0.0]);
    assert_eq!(top(&a), 5);
    a.update(0.8);
    assert_eq!(top(&a), 1);
}

#[cfg(feature = "nds")]
#[test]
fn no_border_flashes_on_one_screen() {
    use slot::screen::Screen;
    let (_d, mut a) = playing_on(Core::Pokedaisy, (720, 480), false);
    a.set_companion_focused(false);
    a.set_companion_focused(true);
    assert_eq!(
        [Screen::Top, Screen::Bottom].map(|s| a.focus_glow(s)),
        [0.0; 2]
    );
}

#[cfg(feature = "nds")]
#[test]
fn the_wide_picture_fills_the_top_screen() {
    let (_d, mut a) = playing(Core::Pokedaisy);
    a.set_companion_picture(Some((256, 192)));
    let wide = a.game_layout();
    assert_eq!(
        wide,
        slot_gfx::game_layout((1024, 768), (256, 192), slot_gfx::Sizing::Panel)
    );
    a.set_companion_picture(Some((512, 384)));
    assert_eq!(a.game_layout(), wide);
}

#[cfg(feature = "nds")]
#[test]
fn the_screen_is_full_before_the_first_picture() {
    let (_d, mut a) = playing(Core::Pokedaisy);
    a.set_companion_picture(None);
    assert_eq!(
        a.game_layout(),
        slot_gfx::game_layout((1024, 768), (256, 192), slot_gfx::Sizing::Panel)
    );
    assert_eq!(a.placeholder_bezel(), None);
    assert_eq!(a.screen_shader(), slot_store::Shader::Off);
    let (_d, a) = playing(Core::Mgba);
    assert!(a.placeholder_bezel().is_some());
}

#[test]
fn only_the_supported_pokemon_games_offer_pokedaisy() {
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

#[test]
fn only_the_game_boy_pokemon_games_offer_pokedaisy() {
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

#[test]
fn pokedaisy_takes_the_mgba_options_on_game_boy() {
    for platform in [Platform::Gb, Platform::Gbc] {
        assert_eq!(
            slot::core::colour_option(Core::Pokedaisy, platform, true),
            slot::core::colour_option(Core::Mgba, platform, true)
        );
    }
    assert_eq!(
        slot::core::colour_option(Core::Pokedaisy, Platform::Gba, true),
        Some(("armgba_color_correction", "enabled"))
    );
}

#[test]
fn a_game_already_on_gpsp_keeps_it_beside_pokedaisy() {
    assert_eq!(
        Core::pair_for(Platform::Gba, "BPEE", Core::Gpsp),
        [Core::Gpsp, Core::Pokedaisy]
    );
}

#[test]
fn on_one_screen_the_game_looks_like_any_other() {
    let (_d, mut a) = playing_on(Core::Pokedaisy, (960, 640), false);
    let (_d, plain) = playing_on(Core::Mgba, (960, 640), false);
    for size in [None, Some((240, 160))] {
        a.set_companion_picture(size);
        assert_eq!(a.game_layout(), plain.game_layout(), "{size:?}");
        assert_eq!(a.screen_shader(), plain.screen_shader(), "{size:?}");
    }
    assert_eq!(a.bottom_source(), BottomSource::Black);
}

#[test]
fn on_one_screen_the_companion_fills_it_without_the_lcd_look() {
    let (_d, mut a) = playing_on(Core::Pokedaisy, (960, 640), false);
    a.set_companion_picture(Some((480, 320)));
    assert_eq!(
        a.game_layout(),
        slot_gfx::game_layout((960, 640), (480, 320), slot_gfx::Sizing::Panel)
    );
    assert_eq!(a.screen_shader(), slot_store::Shader::Off);
    let (_d, mut a) = playing_on(Core::Mgba, (960, 640), false);
    let shader = a.screen_shader();
    a.set_companion_picture(Some((480, 320)));
    assert_eq!(a.screen_shader(), shader);
}

#[test]
fn the_shortcuts_page_has_the_pokedaisy_rows_and_warns_about_them() {
    use slot_store::{CarouselKeys, Controls, Device, GameButton, Shortcut, ShortcutKeys};
    use slot_ui::QuickRow;
    let (_d, a) = playing_on(Core::Pokedaisy, (960, 640), false);
    let hidden = a.hidden_rows();
    let rows = [
        QuickRow::ScPokedaisyMenu,
        QuickRow::ScPokedaisyQuick,
        QuickRow::ScPokedaisyHud,
    ];
    for row in rows {
        assert!(!hidden.contains(&row), "{row:?}");
        assert_eq!(a.clash(row), None, "{row:?}");
    }
    let plain = slot_store::Binding::plain;
    let mut keys = ShortcutKeys::default();
    keys.set(Shortcut::PokedaisyMenu, plain(Device::R2));
    let clash = |c: &Controls, k: &ShortcutKeys, row| {
        slot::input::Table::new(c, k, &CarouselKeys::default()).clash(row)
    };
    let mut c = Controls::default();
    assert_eq!(
        clash(&c, &keys, QuickRow::ScPokedaisyMenu),
        Some(QuickRow::ScFastForward)
    );
    keys.set(Shortcut::PokedaisyMenu, plain(Device::Lc));
    assert_eq!(clash(&c, &keys, QuickRow::ScPokedaisyMenu), None);
    c.set_game(GameButton::A, plain(Device::Lc));
    assert_eq!(
        clash(&c, &keys, QuickRow::ScPokedaisyMenu),
        Some(QuickRow::GameA)
    );
}
