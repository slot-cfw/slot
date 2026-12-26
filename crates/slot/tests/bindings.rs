mod common;

use std::path::Path;

use common::{app_playing_in, clocked, tmp_root_with_carts, write_gb_cart};
use slot::app::{App, Phase};
use slot::session::Session;
use slot_input::{Action, Btn, Millis, RawEvent};
use slot_store::{
    read_controls, read_shortcuts, write_shortcuts, Binding, Controls, Device, GameButton,
    Modifier, Shortcut, ShortcutKeys,
};
use slot_ui::QuickRow;
use tempfile::TempDir;

const FRAME: Millis = 16;

fn step(s: &mut Session, now: &mut Millis, events: &[RawEvent]) {
    *now += FRAME;
    s.feed(events.iter().copied(), *now);
    s.update(FRAME as f32 / 1000.0);
}

fn tap(s: &mut Session, now: &mut Millis, btn: Btn) {
    step(s, now, &[RawEvent::Down(btn)]);
    step(s, now, &[RawEvent::Up(btn)]);
    for _ in 0..25 {
        step(s, now, &[]);
    }
}

fn shelf_card() -> TempDir {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_gb_cart(&d, "Tetris", "TETRIS");
    clocked(d.path());
    d
}

fn on_shelf(root: &Path) -> (Session, Millis) {
    let mut s = Session::boot(root.to_path_buf());
    let mut now = 0;
    for _ in 0..30 {
        if matches!(s.app().phase(), Phase::Shelf) {
            return (s, now);
        }
        step(&mut s, &mut now, &[]);
    }
    panic!("never reached the shelf: {:?}", s.app().phase());
}

fn shelf_with(keys: ShortcutKeys) -> (TempDir, Session, Millis) {
    let d = shelf_card();
    write_shortcuts(d.path(), &keys).expect("write shortcuts");
    let (s, now) = on_shelf(d.path());
    (d, s, now)
}

fn chord(s: &mut Session, now: &mut Millis, first: Btn, second: Btn) {
    step(s, now, &[RawEvent::Down(first)]);
    step(s, now, &[RawEvent::Down(second)]);
    step(s, now, &[RawEvent::Up(second)]);
    step(s, now, &[RawEvent::Up(first)]);
    for _ in 0..25 {
        step(s, now, &[]);
    }
}

#[test]
fn a_brightness_pair_on_the_shoulders_works_on_the_shelf_without_switching() {
    let mut keys = ShortcutKeys::default();
    keys.set(
        Shortcut::BrightnessUp,
        Binding::pair(Device::L1, Device::R1),
    );
    let (_d, mut s, mut now) = shelf_with(keys);
    let (shelf, bright) = (
        s.app().shelf_platform_name().map(str::to_string),
        s.app().brightness(),
    );
    chord(&mut s, &mut now, Btn::L1, Btn::R1);
    assert_eq!(s.app().brightness(), bright + 1);
    assert_eq!(
        s.app().shelf_platform_name(),
        shelf.as_deref(),
        "the chord switched shelves"
    );
    tap(&mut s, &mut now, Btn::L1);
    assert_ne!(
        s.app().shelf_platform_name(),
        shelf.as_deref(),
        "L1 alone no longer switches"
    );
}

#[test]
fn a_card_with_turbo_off_unbinds_both_turbo_buttons_once() {
    let mut keys = ShortcutKeys::default();
    keys.set(Shortcut::SaveState, Binding::plain(Device::X));
    let d = shelf_card();
    write_shortcuts(d.path(), &keys).expect("write shortcuts");
    let state_file = d.path().join("Config/slot.state");
    let text = std::fs::read_to_string(&state_file).expect("read slot.state");
    let text: String = text
        .lines()
        .filter(|l| !l.starts_with("turbo="))
        .map(|l| format!("{l}\n"))
        .collect();
    std::fs::write(&state_file, format!("{text}turbo=0\n")).expect("write slot.state");

    let (s, _) = on_shelf(d.path());
    for g in [GameButton::TurboA, GameButton::TurboB] {
        assert_eq!(
            read_controls(d.path()).game(g),
            None,
            "{g:?} still bound on the card"
        );
    }
    for row in [QuickRow::GameTurboA, QuickRow::GameTurboB] {
        assert!(!s.app().hidden_rows().contains(&row), "{row:?} is hidden");
        assert_eq!(s.app().clash(row), None);
    }
    let own_x = cfg!(feature = "pokedaisy").then_some(QuickRow::ScPokedaisyMenu);
    assert_eq!(s.app().clash(QuickRow::ScSave), own_x);
    let text = std::fs::read_to_string(&state_file).expect("read slot.state");
    assert!(
        !text.lines().any(|l| l.starts_with("turbo=")),
        "the old switch is still on the card, so the next boot would unbind again"
    );
    drop(s);

    let mut controls = read_controls(d.path());
    controls.set_game(GameButton::TurboA, Binding::plain(Device::L2));
    slot_store::write_controls(d.path(), &controls).expect("write controls");
    let (_s, _) = on_shelf(d.path());
    assert_eq!(
        read_controls(d.path()).game(GameButton::TurboA),
        Binding::plain(Device::L2),
        "a later boot undid the player's own turbo binding"
    );
}

fn press(a: &mut App, b: Btn) {
    a.apply(Action::GbaDown(b));
    a.apply(Action::GbaUp(b));
}

fn controls_at(a: &mut App, row: QuickRow) {
    for _ in 0..4 {
        if a.quick_menu().is_none() {
            break;
        }
        press(a, Btn::B);
    }
    a.apply(Action::QuickMenu);
    let mut path = vec![row];
    while let Some(parent) = path.last().and_then(|r| r.parent()) {
        path.push(parent);
    }
    for (depth, step) in path.iter().rev().enumerate() {
        if depth > 0 {
            press(a, Btn::A);
        }
        for _ in 0..step.position(&a.hidden_rows()) {
            press(a, Btn::Down);
        }
    }
    assert_eq!(a.quick_menu(), Some(row));
}

fn bind(a: &mut App, presses: &[RawEvent]) {
    press(a, Btn::A);
    assert!(a.capturing(), "A did not start waiting for a press");
    for ev in presses {
        a.capture_input(*ev);
    }
    assert!(!a.capturing(), "still waiting after {presses:?}");
}

fn shelf_app() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    let (a, _) = common::app_booting_at(d.path(), common::CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    (d, a)
}

#[test]
fn a_on_the_reset_prompt_resets_every_button_and_nothing_else() {
    let (d, mut a) = shelf_app();
    controls_at(&mut a, QuickRow::GameA);
    bind(&mut a, &[RawEvent::Down(Btn::X)]);
    controls_at(&mut a, QuickRow::GameR);
    press(&mut a, Btn::X);
    let mut keys = ShortcutKeys::default();
    keys.set(Shortcut::SaveState, None);
    write_shortcuts(d.path(), &keys).expect("write shortcuts");
    controls_at(&mut a, QuickRow::GameA);
    press(&mut a, Btn::Y);
    press(&mut a, Btn::A);
    assert!(!a.reset_prompt());
    assert_eq!(a.quick_menu(), Some(QuickRow::GameA));
    assert_eq!(a.controls(), Controls::default());
    assert_eq!(read_controls(d.path()), Controls::default());
    assert_eq!(read_shortcuts(d.path()), keys);
}

#[test]
fn a_change_in_game_is_saved_at_once_for_every_game() {
    let (d, mut a) = shelf_app();
    controls_at(&mut a, QuickRow::GameA);
    bind(&mut a, &[RawEvent::Down(Btn::X)]);
    assert_eq!(
        read_controls(d.path()).game(GameButton::A),
        Binding::plain(Device::X)
    );
    write_gb_cart(&d, "Tetris", "TETRIS");
    for stem in ["Fusion", "Tetris"] {
        assert_eq!(
            app_playing_in(d.path(), stem)
                .controls()
                .game(GameButton::A),
            Binding::plain(Device::X),
            "{stem}"
        );
    }
}

fn menu_on(binding: Option<Binding>) -> ShortcutKeys {
    let mut keys = ShortcutKeys::default();
    keys.set(Shortcut::Menu, binding);
    keys
}

fn hold(s: &mut Session, now: &mut Millis, btn: Btn, frames: usize) {
    step(s, now, &[RawEvent::Down(btn)]);
    for _ in 0..frames {
        step(s, now, &[]);
    }
    step(s, now, &[RawEvent::Up(btn)]);
}

#[test]
fn a_bound_chord_opens_and_closes_settings_from_the_shelf() {
    let (_d, mut s, mut now) = shelf_with(menu_on(Binding::with(Modifier::Select, Device::Start)));
    chord(&mut s, &mut now, Btn::Select, Btn::Start);
    assert!(s.app().quick_menu().is_some());
    chord(&mut s, &mut now, Btn::Select, Btn::Start);
    assert!(s.app().quick_menu().is_none());
    assert!(matches!(s.app().phase(), Phase::Shelf));
}

fn selecting_with_menu_on(button: Device) -> (TempDir, Session, Millis) {
    let (d, mut s, mut now) = shelf_with(menu_on(Binding::plain(button)));
    hold(&mut s, &mut now, Btn::Select, 45);
    assert!(
        matches!(s.app().edit(), Some(slot::editing::Edit::Selecting { .. })),
        "holding SELECT did not start selecting"
    );
    (d, s, now)
}

#[test]
fn a_bound_menu_button_keeps_its_job_while_selecting() {
    {
        let (_d, mut s, mut now) = selecting_with_menu_on(Device::Start);
        tap(&mut s, &mut now, Btn::Start);
        assert!(
            matches!(s.app().edit(), Some(slot::editing::Edit::Choosing { .. })),
            "START did not go on to choosing a collection"
        );
        for _ in 0..20 {
            if s.app().keyboard().is_some() {
                break;
            }
            tap(&mut s, &mut now, Btn::Down);
            tap(&mut s, &mut now, Btn::A);
        }
        assert!(s.app().keyboard().is_some(), "no keyboard to type a name");
        tap(&mut s, &mut now, Btn::Start);
        assert!(
            s.app().keyboard().is_none_or(|k| !k.help()),
            "START opened the keyboard help"
        );
    }
    {
        let (_d, mut s, mut now) = selecting_with_menu_on(Device::B);
        tap(&mut s, &mut now, Btn::B);
        assert!(s.app().edit().is_none());
        assert!(s.app().quick_menu().is_none());
    }
}
