use slot_input::RawEvent::{Down, Up};
use slot_input::{
    Action::*, Btn, Btn::*, Chord, Context, Gestures, Mod, MENU_HOLD_MS, POWER_HOLD_MS,
    SELECT_CHORD_MS, SELECT_HOLD_MS, SELECT_TAP_MS, VOLUME_REPEAT_DELAY_MS,
};

fn today() -> Vec<(Chord, slot_input::Action)> {
    let select = |button| Chord {
        modifier: Some(Mod::Select),
        button,
    };
    let plain = |button| Chord {
        modifier: None,
        button,
    };
    vec![
        (select(R1), SaveState),
        (select(L1), LoadState),
        (select(Btn::Up), BrightnessUp),
        (select(Btn::Down), BrightnessDown),
        (select(Btn::Left), BlueLightDown),
        (select(Btn::Right), BlueLightUp),
        (select(Y), ColourCorrectionToggle),
        (select(L2), PalettePrev),
        (select(R2), PaletteNext),
        (plain(R2), FfStart),
        (plain(L2), RewindStart),
    ]
}

fn gestures() -> Gestures {
    let mut g = Gestures::new();
    g.set_shortcuts(today());
    g.set_playing(true);
    g
}

fn menu_display() -> Gestures {
    let mut g = gestures();
    let mut shortcuts = today();
    for (button, action) in [
        (Btn::Up, BrightnessUp),
        (Btn::Down, BrightnessDown),
        (Btn::Left, BlueLightDown),
        (Btn::Right, BlueLightUp),
    ] {
        shortcuts.retain(|(_, a)| *a != action);
        shortcuts.push((
            Chord {
                modifier: Some(Mod::Menu),
                button,
            },
            action,
        ));
    }
    g.set_shortcuts(shortcuts);
    g
}

#[test]
fn select_goes_to_the_game_or_the_chord_never_both() {
    {
        let mut g = gestures();
        assert!(g.feed(Down(Select), 0).is_empty());
        assert_eq!(g.feed(Down(R1), 50), vec![SaveState]);
        assert!(
            g.feed(Up(R1), 60).is_empty(),
            "the chord key reached the game"
        );
        assert!(
            g.feed(Up(Select), 70).is_empty(),
            "the chord's SELECT reached the game"
        );
    }
    {
        let mut g = gestures();
        assert!(g.feed(Down(Select), 0).is_empty());
        assert!(g.tick(SELECT_CHORD_MS - 1).is_empty());
        assert_eq!(g.tick(SELECT_CHORD_MS), vec![GbaDown(Select)]);
        assert!(g.tick(SELECT_CHORD_MS + 100).is_empty());
        assert_eq!(g.feed(Up(Select), 2_000), vec![GbaUp(Select)]);
    }
    {
        let mut g = gestures();
        assert!(g.feed(Down(Select), 0).is_empty());
        assert_eq!(
            g.feed(Down(Start), 100),
            vec![GbaDown(Select), GbaDown(Start)]
        );
        assert_eq!(g.feed(Up(Start), 200), vec![GbaUp(Start)]);
        assert!(
            g.tick(SELECT_CHORD_MS).is_empty(),
            "SELECT was pressed twice"
        );
        assert_eq!(g.feed(Up(Select), 900), vec![GbaUp(Select)]);
    }
    {
        let mut g = gestures();
        g.feed(Down(Select), 0);
        assert_eq!(g.feed(Down(Btn::Up), 100), vec![BrightnessUp]);
        g.feed(Up(Btn::Up), 150);
        assert_eq!(
            g.feed(Down(Btn::Up), SELECT_CHORD_MS + 500),
            vec![BrightnessUp],
            "the second nudge of the brightness reached the game as a direction"
        );
    }
}

#[test]
fn a_select_press_inside_the_tap_window_hands_back_the_release_it_interrupted() {
    let mut g = gestures();
    let mut log = Vec::new();
    log.extend(g.feed(Down(Select), 0));
    log.extend(g.feed(Up(Select), 20));
    log.extend(g.feed(Down(Select), 20 + SELECT_TAP_MS - 1));
    log.extend(g.feed(Down(Btn::Up), 100));
    log.extend(g.feed(Up(Btn::Up), 140));
    log.extend(g.feed(Up(Select), 200));
    for t in 200..2_000 {
        log.extend(g.tick(t));
    }
    let downs = log.iter().filter(|a| **a == GbaDown(Select)).count();
    let ups = log.iter().filter(|a| **a == GbaUp(Select)).count();
    assert_eq!(
        (downs, ups),
        (1, 1),
        "the core was handed {downs} SELECT press(es) and {ups} release(s): {log:?}"
    );
    assert_eq!(
        log.iter()
            .rfind(|a| matches!(a, GbaDown(Select) | GbaUp(Select))),
        Some(&GbaUp(Select)),
        "the pad was left holding SELECT: {log:?}"
    );
    assert!(
        log.contains(&BrightnessUp),
        "the chord off the second press stopped working: {log:?}"
    );
}

#[test]
fn menu_tap_double_tap_and_hold_are_told_apart() {
    {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        g.feed(Up(Menu), 100);
        assert_eq!(g.feed(Down(Menu), 300), vec![Polaroids]);
    }
    {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        assert!(g.tick(MENU_HOLD_MS - 1).is_empty());
        assert_eq!(g.tick(MENU_HOLD_MS), vec![Eject]);
    }
    {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        assert_eq!(g.tick(MENU_HOLD_MS), vec![Eject]);
        assert!(g.feed(Up(Menu), MENU_HOLD_MS + 50).is_empty());
    }
    {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        g.feed(Up(Menu), MENU_HOLD_MS - 200);
        assert!(g.tick(3000).is_empty());
    }
}

#[test]
fn fast_forward_latch_and_rewind_never_stick() {
    {
        let mut g = gestures();
        g.feed(Down(R2), 0);
        g.feed(Up(R2), 50);
        g.feed(Down(R2), 100);
        assert!(g.feed(Up(R2), 150).is_empty());
        g.feed(Down(R2), 5000);
        assert_eq!(g.feed(Up(R2), 5050), vec![FfStop]);
    }
    {
        let mut g = gestures();
        assert_eq!(g.feed(Down(L2), 0), vec![RewindStart]);
        assert!(
            g.feed(Down(R2), 50).is_empty(),
            "the rewind let a fast forward start under it"
        );
        assert!(g.feed(Up(R2), 100).is_empty());
        assert_eq!(g.feed(Up(L2), 150), vec![RewindStop]);
        assert_eq!(g.feed(Down(R2), 200), vec![FfStart]);
        assert!(!g.ff_latched(), "a single press latched fast forward");
        assert_eq!(
            g.feed(Up(R2), 400),
            vec![FfStop],
            "the finger came off R2 and the speed stayed"
        );
    }
    {
        let mut g = gestures();
        g.feed(Down(R2), 0);
        g.feed(Up(R2), 50);
        g.feed(Down(R2), 100);
        g.feed(Up(R2), 150);
        assert_eq!(g.feed(Down(L2), 200), vec![FfStop, RewindStart]);
    }
}

fn with_toggle() -> Gestures {
    let mut g = gestures();
    let mut shortcuts = today();
    shortcuts.push((
        Chord {
            modifier: None,
            button: R1,
        },
        FfToggle,
    ));
    g.set_shortcuts(shortcuts);
    g
}

#[test]
fn the_fast_forward_toggle_and_button_stop_each_other() {
    {
        let mut g = with_toggle();
        g.feed(Down(R1), 0);
        g.feed(Up(R1), 50);
        assert!(g.feed(Down(R2), 5000).is_empty());
        assert_eq!(g.feed(Up(R2), 5050), vec![FfStop]);
        assert_eq!(
            g.feed(Down(R1), 6000),
            vec![FfStart],
            "the toggle lost its place"
        );
    }
    {
        let mut g = with_toggle();
        assert_eq!(g.feed(Down(R2), 0), vec![FfStart]);
        assert_eq!(g.feed(Down(R1), 100), vec![FfStop]);
        assert!(g.feed(Up(R1), 150).is_empty());
        assert!(
            g.feed(Up(R2), 200).is_empty(),
            "letting go of R2 reached the game"
        );
    }
    {
        let mut g = with_toggle();
        g.feed(Down(R1), 0);
        g.feed(Up(R1), 50);
        assert_eq!(g.feed(Down(L2), 200), vec![FfStop, RewindStart]);
    }
    {
        let mut g = with_toggle();
        g.feed(Down(L2), 0);
        assert!(g.feed(Down(R1), 50).is_empty());
        assert!(g.feed(Up(R1), 100).is_empty());
        assert_eq!(g.feed(Up(L2), 150), vec![RewindStop]);
        assert!(!g.ff_latched());
    }
}

#[test]
fn power_locks_below_the_threshold_and_holds_once_past_it() {
    {
        let mut g = gestures();
        g.feed(Down(Btn::Power), 0);
        assert!(g.tick(POWER_HOLD_MS - 1).is_empty());
        assert_eq!(g.tick(POWER_HOLD_MS), vec![PowerHold]);
        assert!(g.tick(4000).is_empty(), "the hold fires once, not per tick");
        assert_eq!(g.feed(Up(Btn::Power), 4500), vec![PowerOff]);
    }
    {
        let mut g = gestures();
        g.feed(Down(Btn::Power), 0);
        assert!(g.tick(POWER_HOLD_MS - 1).is_empty());
        assert_eq!(g.feed(Up(Btn::Power), POWER_HOLD_MS - 1), vec![PowerTap]);
    }
}

#[test]
fn a_select_tap_too_short_to_be_polled_is_held_on_to() {
    let mut g = gestures();
    assert!(g.feed(Down(Select), 0).is_empty());
    assert_eq!(g.feed(Up(Select), 20), vec![GbaDown(Select)]);
    assert!(g.tick(20 + SELECT_TAP_MS - 1).is_empty());
    assert_eq!(g.tick(20 + SELECT_TAP_MS), vec![GbaUp(Select)]);
    assert!(
        g.tick(5_000).is_empty(),
        "the release was handed over twice"
    );
}

#[test]
fn a_chord_with_menu_never_ejects_or_counts_as_a_tap() {
    {
        let mut g = gestures();
        g.feed(Down(Select), 0);
        assert_eq!(g.feed(Down(Menu), 50), vec![GameMenu]);
        assert!(
            g.tick(50 + MENU_HOLD_MS + 1).is_empty(),
            "holding the menu open ejected the cart"
        );
    }
    {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        assert_eq!(g.feed(Up(Menu), 100), vec![QuickMenu]);
        g.feed(Down(Select), 150);
        assert_eq!(g.feed(Down(Menu), 200), vec![GameMenu]);
        assert!(g.feed(Up(Menu), 250).is_empty());
        assert!(g.feed(Up(Select), 260).is_empty());
        assert!(
            g.feed(Down(Menu), 400).is_empty(),
            "the tap before the chord was still standing as half of a double tap"
        );
        assert_eq!(
            g.feed(Up(Menu), 450),
            vec![QuickMenu],
            "the chord left the menu button dead"
        );
    }
    {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        assert_eq!(g.feed(Down(Btn::Up), 100), vec![MenuChordDown(Btn::Up)]);
        assert_eq!(g.feed(Up(Btn::Up), 150), vec![MenuChordUp(Btn::Up)]);
        assert!(g.feed(Up(Menu), 200).is_empty(), "the chord's MENU tapped");
        assert!(
            g.tick(MENU_HOLD_MS + 500).is_empty(),
            "the chord's MENU ejected"
        );
    }
    {
        let mut g = menu_display();
        g.feed(Down(Menu), 0);
        assert_eq!(g.feed(Down(Btn::Up), 100), vec![BrightnessUp]);
        assert!(g.feed(Up(Btn::Up), 150).is_empty());
        assert_eq!(g.feed(Down(Btn::Right), 200), vec![BlueLightUp]);
        assert!(g.feed(Up(Btn::Right), 250).is_empty());
        assert!(
            g.tick(MENU_HOLD_MS + 500).is_empty(),
            "the display chord ejected"
        );
        assert!(g.feed(Up(Menu), MENU_HOLD_MS + 600).is_empty());
    }
}

#[test]
fn select_and_either_volume_key_mutes_for_a_volume_wheel_with_no_chord() {
    for vol in [VolUp, VolDown] {
        let mut g = gestures();
        assert!(g.feed(Down(Select), 0).is_empty());
        assert_eq!(g.feed(Down(vol), 100), vec![MuteToggle], "{vol:?}");
        assert!(
            g.tick(100 + VOLUME_REPEAT_DELAY_MS * 3).is_empty(),
            "{vol:?} ramped the volume under SELECT"
        );
        assert!(g.feed(Up(vol), 900).is_empty(), "{vol:?}");
        assert!(
            g.feed(Up(Select), 950).is_empty(),
            "the mute chord's SELECT reached the game"
        );
    }
}

fn paired() -> Gestures {
    let mut g = gestures();
    let mut shortcuts = today();
    shortcuts.push((
        Chord {
            modifier: Some(Mod::Button(L1)),
            button: R1,
        },
        SaveState,
    ));
    shortcuts.push((
        Chord {
            modifier: Some(Mod::Button(Start)),
            button: A,
        },
        FfStart,
    ));
    g.set_shortcuts(shortcuts);
    g
}

#[test]
fn two_button_shortcuts_respect_order_and_the_games_button() {
    {
        let mut g = paired();
        assert_eq!(g.feed(Down(L1), 0), vec![GbaDown(L1)]);
        assert_eq!(g.feed(Down(R1), 40), vec![SaveState]);
        assert!(
            g.feed(Up(R1), 80).is_empty(),
            "the second button reached the game"
        );
        assert_eq!(g.feed(Up(L1), 90), vec![GbaUp(L1)]);
    }
    {
        let mut g = paired();
        assert_eq!(g.feed(Down(R1), 0), vec![GbaDown(R1)]);
        assert_eq!(g.feed(Down(L1), 40), vec![SaveState]);
        assert!(g.feed(Up(L1), 80).is_empty());
        assert_eq!(g.feed(Up(R1), 90), vec![GbaUp(R1)]);
    }
    {
        let mut g = gestures();
        assert_eq!(g.feed(Down(R1), 0), vec![GbaDown(R1)]);
        assert!(
            !g.feed(Down(Select), 40).contains(&SaveState),
            "SELECT second saved a state"
        );
    }
    {
        let mut g = paired();
        assert_eq!(g.feed(Down(A), 0), vec![GbaDown(A)]);
        assert_eq!(g.feed(Down(Start), 40), vec![GbaDown(Start)]);
    }
    {
        let pairs = [
            (F1, A, SaveState),
            (F1, F2, LoadState),
            (Start, F2, Screenshot),
        ];
        let game = || {
            let mut g = gestures();
            let mut shortcuts = today();
            shortcuts.extend(pairs.map(|(first, button, action)| {
                let modifier = Some(Mod::Button(first));
                (Chord { modifier, button }, action)
            }));
            g.set_shortcuts(shortcuts);
            g
        };
        for (first, second, action) in pairs {
            let mut g = game();
            g.feed(Down(first), 0);
            assert_eq!(g.feed(Down(second), 40), vec![action]);
            let mut g = game();
            g.feed(Down(second), 0);
            assert_eq!(g.feed(Down(first), 40), vec![GbaDown(first)]);
        }
    }
    {
        let mut g = paired();
        let mut shortcuts = today();
        shortcuts.push((
            Chord {
                modifier: Some(Mod::Button(L1)),
                button: R2,
            },
            SaveState,
        ));
        g.set_shortcuts(shortcuts);
        assert_eq!(g.feed(Down(R2), 0), vec![FfStart]);
        assert_eq!(g.feed(Down(L1), 40), vec![GbaDown(L1)]);
        assert_eq!(g.feed(Up(L1), 80), vec![GbaUp(L1)]);
        assert_eq!(g.feed(Up(R2), 400), vec![FfStop]);
        assert_eq!(g.feed(Down(L1), 500), vec![GbaDown(L1)]);
        assert_eq!(g.feed(Down(R2), 540), vec![SaveState]);
    }
}

#[test]
fn recording_a_shortcut_leaves_no_button_down() {
    {
        let mut g = paired();
        g.observe(Down(L1));
        g.observe(Up(L1));
        assert_eq!(
            g.feed(Down(R1), 0),
            vec![GbaDown(R1)],
            "a stale L1 completed the pair"
        );
    }
    {
        let mut g = menu_on(None, F1, Context::Game);
        g.feed(Down(F1), 0);
        g.observe(Up(F1));
        assert_eq!(g.tick(5000), vec![]);
    }
}

#[test]
fn select_on_the_shelf_tells_tap_hold_and_chord_apart() {
    {
        let mut g = shelf(vec![]);
        g.feed(Down(Select), 0);
        assert_eq!(holds(&g.tick(SELECT_HOLD_MS - 1)), 0);
        assert_eq!(holds(&g.tick(SELECT_HOLD_MS)), 1);
        assert_eq!(holds(&g.tick(1500)), 0);
        assert!(!g.feed(Up(Select), 1600).contains(&SelectTap));
    }
    {
        let mut g = gestures();
        g.set_context(Context::Shelf);
        let mut log = g.feed(Down(Select), 0);
        log.extend(g.feed(Down(Btn::X), 40));
        log.extend(g.feed(Up(Btn::X), 80));
        log.extend(g.feed(Up(Select), 120));
        assert!(!log.contains(&SelectTap), "{log:?}");
    }
    {
        let mut g = shelf(vec![]);
        g.feed(Down(Select), 0);
        assert_eq!(g.feed(Down(Btn::Up), 100), vec![BrightnessUp]);
        g.feed(Up(Btn::Up), 150);
        assert_eq!(holds(&g.tick(1200)), 0);
        assert_eq!(holds(&g.tick(3000)), 0);
    }
    {
        let mut g = shelf(vec![(
            Chord {
                modifier: Some(Mod::Select),
                button: L1,
            },
            LoadState,
        )]);
        g.feed(Down(Select), 0);
        let mut all = Vec::new();
        for at in [100, 700, 1300] {
            let fired = g.feed(Down(L1), at);
            assert!(fired.contains(&LoadState), "tap at {at} gave {fired:?}");
            all.extend(fired);
            all.extend(g.feed(Up(L1), at + 50));
            all.extend(g.tick(at + 100));
        }
        assert_eq!(holds(&all), 0);
    }
}

fn shelf(extra: Vec<(Chord, slot_input::Action)>) -> Gestures {
    let mut g = Gestures::new();
    let mut entries: Vec<slot_input::Entry> = today()
        .into_iter()
        .map(|(chord, action)| slot_input::Entry {
            chord,
            action,
            contexts: slot_input::Contexts::for_shortcut(action, chord.modifier.is_some()),
        })
        .collect();
    entries.extend(extra.into_iter().map(|(chord, action)| slot_input::Entry {
        chord,
        action,
        contexts: slot_input::Contexts::SHELF,
    }));
    g.set_entries(entries);
    g.set_context(Context::Shelf);
    g
}

fn holds(actions: &[slot_input::Action]) -> usize {
    actions.iter().filter(|a| **a == SelectHold).count()
}

#[test]
fn holding_menu_does_not_swallow_the_system_keys() {
    for (key, want) in [
        (Btn::Lid, LidClose),
        (Btn::Power, PowerPress),
        (VolUp, VolumeUp),
    ] {
        let mut g = gestures();
        g.feed(Down(Menu), 0);
        assert_eq!(g.feed(Down(key), 100), vec![want], "{key:?}");
    }
}

#[test]
fn a_core_menu_gets_every_button_and_no_shortcut_fires() {
    let mut g = gestures();
    assert_eq!(g.set_core_menu(true), vec![]);
    for b in [R2, L2, L1, R1, X, Btn::Up] {
        assert_eq!(g.feed(Down(b), 0), vec![GbaDown(b)]);
        assert_eq!(g.feed(Up(b), 10), vec![GbaUp(b)]);
    }
    for b in [R1, L1, L2, R2, Y] {
        assert_eq!(g.feed(Down(Select), 20), vec![]);
        assert_eq!(g.feed(Down(b), 30), vec![], "{b:?}");
        assert_eq!(g.feed(Up(b), 40), vec![], "{b:?}");
        assert_eq!(g.feed(Up(Select), 50), vec![]);
    }
    assert_eq!(g.tick(5000), vec![]);
}

#[test]
fn opening_or_closing_a_core_menu_strands_no_held_button() {
    {
        let mut g = gestures();
        assert_eq!(g.feed(Down(R2), 0), vec![FfStart]);
        assert_eq!(g.set_core_menu(true), vec![FfStop]);
        assert_eq!(g.set_core_menu(true), vec![]);
        assert!(!g.feed(Up(R2), 10).contains(&FfStop));

        let mut g = gestures();
        g.feed(Down(R2), 0);
        g.feed(Up(R2), 10);
        g.feed(Down(R2), 20);
        g.feed(Up(R2), 30);
        assert!(g.ff_latched());
        assert_eq!(g.set_core_menu(true), vec![FfStop]);
        assert!(!g.ff_latched());

        let mut g = gestures();
        assert_eq!(g.feed(Down(L2), 0), vec![RewindStart]);
        assert_eq!(g.set_core_menu(true), vec![RewindStop]);

        let mut g = gestures();
        g.feed(Down(Select), 0);
        assert_eq!(g.set_core_menu(true), vec![]);
        assert_eq!(g.feed(Up(Select), 10), vec![]);
        assert_eq!(g.tick(5000), vec![]);
    }
    {
        let mut g = gestures();
        g.set_core_menu(true);
        g.feed(Down(R2), 0);
        g.feed(Down(Select), 5);
        assert_eq!(g.set_core_menu(false), vec![]);
        assert_eq!(g.tick(10), vec![]);
        assert_eq!(g.feed(Down(R1), 15), vec![GbaDown(R1)]);
        assert_eq!(g.feed(Up(R2), 20), vec![GbaUp(R2)]);
        assert_eq!(g.feed(Up(Select), 25), vec![]);
        assert_eq!(g.feed(Down(R2), 1000), vec![FfStart]);
    }
}

#[test]
fn the_menu_button_still_leaves_a_core_menu() {
    let mut g = gestures();
    g.set_core_menu(true);
    assert_eq!(g.feed(Down(Menu), 0), vec![]);
    assert_eq!(g.feed(Up(Menu), 50), vec![QuickMenu]);
    assert_eq!(g.feed(Down(Menu), 5000), vec![]);
    assert_eq!(g.tick(5000 + MENU_HOLD_MS), vec![Eject]);
    assert_eq!(g.feed(Up(Menu), 7000), vec![]);
    assert_eq!(g.feed(Down(VolUp), 8000), vec![VolumeUp]);
    g.feed(Down(Select), 9000);
    assert_eq!(g.feed(Down(Menu), 9010), vec![]);
    assert_eq!(g.feed(Up(Menu), 9050), vec![QuickMenu]);
    assert_eq!(g.feed(Up(Select), 9060), vec![]);
}

fn menu_on(modifier: Option<Mod>, button: Btn, context: Context) -> Gestures {
    let mut g = Gestures::new();
    let mut shortcuts = today();
    shortcuts.push((Chord { modifier, button }, MenuButton));
    g.set_shortcuts(shortcuts);
    g.set_context(context);
    g
}

#[test]
fn a_bound_menu_double_tap_survives_the_menu_opening() {
    {
        let mut g = menu_on(None, F1, Context::Game);
        g.feed(Down(F1), 0);
        g.feed(Up(F1), 100);
        g.set_context(Context::Menu);
        assert_eq!(g.feed(Down(F1), 200), vec![Polaroids]);
        assert_eq!(g.feed(Up(F1), 250), vec![]);
    }
    {
        let mut g = menu_on(Some(Mod::Select), Start, Context::Game);
        g.feed(Down(Select), 0);
        g.feed(Down(Start), 50);
        assert_eq!(g.feed(Up(Start), 120), vec![QuickMenu]);
        g.set_context(Context::Menu);
        assert_eq!(g.feed(Down(Start), 250), vec![Polaroids]);
        assert_eq!(g.feed(Up(Start), 300), vec![]);
        assert_eq!(g.feed(Up(Select), 350), vec![]);
    }
}

#[test]
fn a_bound_select_chord_is_menu_everywhere() {
    for context in [Context::Game, Context::Shelf, Context::Menu] {
        let mut g = menu_on(Some(Mod::Select), Start, context);
        assert_eq!(g.feed(Down(Select), 0), vec![], "{context:?}");
        assert_eq!(g.feed(Down(Start), 50), vec![], "{context:?}");
        assert_eq!(g.feed(Up(Start), 120), vec![QuickMenu], "{context:?}");
        assert_eq!(g.feed(Up(Select), 200), vec![], "{context:?}");
        assert_eq!(g.tick(5000), vec![], "{context:?}");
    }
}

#[test]
fn a_bound_menu_press_ends_cleanly_however_it_is_released() {
    {
        let mut g = menu_on(Some(Mod::Select), Start, Context::Game);
        g.feed(Down(Select), 0);
        g.feed(Down(Start), 50);
        assert_eq!(g.feed(Up(Select), 120), vec![QuickMenu]);
        assert_eq!(g.feed(Up(Start), 200), vec![]);
        assert_eq!(g.tick(5000), vec![]);
    }
    {
        let mut g = menu_on(Some(Mod::Button(Start)), F1, Context::Game);
        g.feed(Down(Start), 0);
        g.feed(Down(F1), 50);
        assert_eq!(g.feed(Up(Start), 120), vec![QuickMenu, GbaUp(Start)]);
        assert_eq!(g.feed(Up(F1), 200), vec![]);
    }
    {
        let mut g = menu_on(Some(Mod::Select), Start, Context::Game);
        g.feed(Down(Select), 0);
        g.feed(Down(Start), 50);
        assert_eq!(g.feed(Up(Select), 600), vec![]);
        assert_eq!(g.tick(1100), vec![]);
    }
    {
        let mut g = menu_on(None, F1, Context::Game);
        let mut log = g.feed(Down(F1), 0);
        log.extend(g.feed(Down(Menu), 100));
        log.extend(g.tick(1000));
        log.extend(g.tick(1200));
        log.extend(g.feed(Up(F1), 1300));
        log.extend(g.feed(Up(Menu), 1400));
        assert_eq!(log, vec![Eject]);
    }
    {
        let mut g = menu_on(Some(Mod::Select), Start, Context::Game);
        g.feed(Down(Select), 0);
        g.feed(Down(Start), 50);
        g.feed(Down(A), 100);
        assert_eq!(g.tick(5000), vec![]);
        assert_eq!(g.feed(Up(Start), 5100), vec![]);
        let mut g = menu_on(None, F1, Context::Game);
        g.feed(Down(F1), 0);
        g.feed(Down(A), 50);
        assert_eq!(g.feed(Up(F1), 100), vec![]);
    }
}
