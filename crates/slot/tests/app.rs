mod common;

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use slot::app::{App, Phase};
use slot::emu::{EmuHandle, Speed};
use slot::session::Session;
use slot::video_mode::{video_mode_for, VideoMode};
use slot_gfx::WHOLE_TEXTURE;
use slot_input::{Action, Btn, RawEvent};
use slot_retro::ButtonMask;
use slot_store::{write_slot_state, Cart, Core, Platform, SlotState};
use slot_ui::{Icon, TexId};

fn app_with_carts(stems: &[&str]) -> App {
    App::new(
        stems
            .iter()
            .map(|stem| Cart {
                platform: Platform::Gba,
                stem: (*stem).to_string(),
                rom: format!("Games/GBA/{stem}.gba").into(),
                label: None,
                code: String::new(),
                shell: None,
                title: stem.to_uppercase(),
                tags: Vec::new(),
            })
            .collect(),
    )
}

#[test]
fn insert_waits_for_the_core_even_after_the_animation_floor() {
    let mut a = app_with_carts(&["Emerald"]);
    a.apply(Action::Insert);
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(
        matches!(a.phase(), Phase::Inserting { .. }),
        "advanced without the core"
    );
    a.on_core_ready();
    a.update(1.0 / 60.0);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
}

fn on_shelf(stems: &[&str]) -> (tempfile::TempDir, App) {
    booted_on_shelf(common::tmp_root_with_carts(stems))
}

fn on_shelf_gb(stems: &[&str]) -> (tempfile::TempDir, App) {
    booted_on_shelf(common::tmp_root_with_gb_carts(stems))
}

fn booted_on_shelf(d: tempfile::TempDir) -> (tempfile::TempDir, App) {
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..Default::default()
        },
    )
    .unwrap();
    let app = App::boot(d.path());
    (d, app)
}

fn let_it_close(app: &mut App) {
    app.update(0.4);
}

fn let_it_hop(app: &mut App) {
    app.update(0.25);
}

#[test]
fn the_core_picker_writes_the_core_for_that_cart_only() {
    {
        let (d, mut app) = on_shelf_gb(&["Tetris", "Zzz"]);
        fake_picker_faces(&mut app);
        app.apply(Action::GbaDown(Btn::Start));
        let_it_hop(&mut app);
        app.apply(Action::GbaDown(Btn::Right));
        assert_eq!(
            app.core_picker(),
            Some(Core::Gambatte),
            "right from Gambatte wrapped round"
        );
        let_it_hop(&mut app);
        app.apply(Action::GbaDown(Btn::Left));
        assert_eq!(app.core_picker(), Some(Core::Mgba));
        app.apply(Action::GbaDown(Btn::A));
        assert_eq!(
            slot_store::core_for_platform(d.path(), "Tetris", Platform::Gb, Core::Gambatte),
            Core::Mgba
        );

        let_it_close(&mut app);
        app.apply(Action::GbaDown(Btn::Start));
        assert_eq!(
            app.core_picker(),
            Some(Core::Mgba),
            "the chip should start in the core the cart already uses"
        );
    }
    {
        let (d, mut app) = on_shelf(&["Emerald", "Zzz"]);
        fake_picker_faces(&mut app);
        app.apply(Action::GbaDown(Btn::Start));
        app.apply(Action::GbaDown(Btn::Right));
        app.apply(Action::GbaDown(Btn::A));

        assert_eq!(
            slot_store::core_for_platform(d.path(), "Emerald", Platform::Gba, Core::Mgba),
            Core::Gpsp
        );
        assert_eq!(
            slot_store::core_for_platform(d.path(), "Zzz", Platform::Gba, Core::Mgba),
            Core::Mgba,
            "the choice landed on a cart the shelf was not on"
        );
        let_it_close(&mut app);
        assert_eq!(
            app.core_picker(),
            None,
            "the picker stayed open after a choice"
        );
    }
}

struct PickerFaces {
    board: TexId,
    lid: TexId,
    sockets: [TexId; 2],
    chips: [TexId; 2],
    blank: TexId,
    shadow: TexId,
    legend: [(TexId, u32); 3],
}

fn fake_boot_faces(app: &mut App) -> PickerFaces {
    let id = TexId::from_raw;
    let f = PickerFaces {
        board: id(900),
        lid: id(901),
        sockets: [id(902), id(903)],
        chips: [id(904), id(905)],
        blank: id(906),
        shadow: id(907),
        legend: [(id(908), 60), (id(909), 90), (id(910), 80)],
    };
    app.set_core_part_faces(f.sockets.to_vec(), f.chips.to_vec(), f.blank, f.shadow);
    app.set_core_legend_faces(f.legend.to_vec(), f.legend.to_vec());
    f
}

fn fake_picker_faces(app: &mut App) -> PickerFaces {
    let f = fake_boot_faces(app);
    app.set_core_board_faces(f.board, f.lid);
    f
}

fn session_playing(root: &Path) -> Session {
    common::clocked(root);
    let mut s = Session::boot(root.to_path_buf());
    s.feed([RawEvent::Down(Btn::A)], 16);
    s.feed([RawEvent::Up(Btn::A)], 32);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        s.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    s
}

const GB_WINDOW: [f32; 4] = [40.0 / 240.0, 8.0 / 160.0, 160.0 / 240.0, 144.0 / 160.0];

fn pad(s: &Session) -> u16 {
    s.emu().expect("no core in the slot").input().0
}

#[test]
fn a_shoulder_still_held_when_the_cart_seats_never_reaches_a_game_boy_core() {
    for (label, root, want_held) in [
        (
            "Game Boy",
            common::tmp_root_with_gb_carts(&["Tetris", "Zzz"]),
            false,
        ),
        (
            "Game Boy Advance",
            common::tmp_root_with_carts(&["Emerald", "Zzz"]),
            true,
        ),
    ] {
        common::clocked(root.path());
        let mut s = Session::boot(root.path().to_path_buf());
        s.feed([RawEvent::Down(Btn::L1)], 16);
        s.feed([RawEvent::Down(Btn::A)], 32);
        s.feed([RawEvent::Up(Btn::A)], 48);
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut now = 48;
        while !matches!(s.app().phase(), Phase::Playing { .. }) {
            assert!(Instant::now() < deadline, "{label}: the cart never seated");
            now += 16;
            s.feed([], now);
            s.update(1.0 / 60.0);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            pad(&s) & ButtonMask::L != 0,
            want_held,
            "{label}: the core is holding L {} the cart seated under a thumb that never moved",
            if want_held {
                "nowhere after"
            } else {
                "ever since"
            }
        );
    }
}

#[test]
fn the_picture_mode_is_remembered_per_cart() {
    let d = common::tmp_root_with_gb_carts(&["Tetris", "Zzz"]);
    let mut s = session_playing(d.path());
    s.feed([RawEvent::Down(Btn::L1)], 100);
    s.feed([RawEvent::Up(Btn::L1)], 120);
    assert_eq!(video_mode_for(d.path(), "Tetris"), VideoMode::Stretch);
    assert_eq!(
        video_mode_for(d.path(), "Zzz"),
        VideoMode::Actual,
        "the press was recorded against another cart as well"
    );
    drop(s);

    let mut s = session_playing(d.path());
    assert_eq!(
        s.app().source_rect(),
        GB_WINDOW,
        "the cart did not come back stretched"
    );
    s.feed([RawEvent::Down(Btn::R1)], 100);
    assert_eq!(video_mode_for(d.path(), "Tetris"), VideoMode::Actual);
    assert_eq!(s.app().source_rect(), WHOLE_TEXTURE);
}

#[test]
fn a_chorded_select_never_reaches_the_pad() {
    let d = common::tmp_root_with_carts(&["Emerald", "Zzz"]);
    let mut s = session_playing(d.path());
    let (power, backlight) = common::panel(d.path(), Duration::from_secs(180));
    s.app_mut().set_power(power);
    let lit = backlight.load(Ordering::Relaxed);
    assert!(lit > 0 && lit < 9, "the level has to have room to move");

    s.feed([RawEvent::Down(Btn::Select)], 1000);
    assert_eq!(
        pad(&s) & ButtonMask::SELECT,
        0,
        "the game got a SELECT that may yet be a chord"
    );

    s.feed([RawEvent::Down(Btn::Up)], 1120);
    assert_eq!(
        backlight.load(Ordering::Relaxed),
        lit + 1,
        "SELECT+Up stopped being the brightness chord"
    );
    assert_eq!(
        pad(&s) & ButtonMask::UP,
        0,
        "the chord's second key reached the game as well as firing the chord"
    );
    s.feed([RawEvent::Up(Btn::Up)], 1200);
    assert_eq!(
        pad(&s) & ButtonMask::UP,
        0,
        "the release of a swallowed press reached the game on its own"
    );

    s.feed([RawEvent::Up(Btn::Select)], 1400);
    assert_eq!(
        pad(&s) & ButtonMask::SELECT,
        0,
        "the chord's SELECT reached the game on its release"
    );
}

#[test]
fn a_latched_fast_forward_does_not_outlive_the_cart() {
    let d = common::tmp_root_with_carts(&["Emerald", "Zzz"]);
    let mut s = session_playing(d.path());
    s.feed([RawEvent::Down(Btn::R2)], 1000);
    s.feed([RawEvent::Up(Btn::R2)], 1050);
    s.feed([RawEvent::Down(Btn::R2)], 1150);
    s.feed([RawEvent::Up(Btn::R2)], 1200);
    let mut now = run(&mut s, 1200, 2);
    assert_eq!(
        s.app().ff_badge(),
        Some(Icon::FastForwardLatched),
        "the latch never took"
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while s.emu().map(EmuHandle::observed_speed) != Some(Speed::Fast) {
        assert!(Instant::now() < deadline, "the worker never ran fast");
        now = run(&mut s, now, 1);
    }
    s.feed([RawEvent::Down(Btn::Menu)], now + 16);
    now = run(&mut s, now + 1100, 250);
    s.feed([RawEvent::Up(Btn::Menu)], now + 16);
    now += 32;
    assert!(
        matches!(s.app().phase(), Phase::Shelf),
        "the cart never came out"
    );
    s.feed([RawEvent::Down(Btn::A)], now);
    s.feed([RawEvent::Up(Btn::A)], now + 16);
    now += 32;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    run(&mut s, now, 60);
    assert_eq!(
        s.app().ff_badge(),
        None,
        "the next cart came up with the last cart's latch still showing"
    );
    assert_ne!(
        s.emu().map(EmuHandle::observed_speed),
        Some(Speed::Fast),
        "the next cart came up fast forwarding off a latch the last one was left holding"
    );
}

fn run(s: &mut Session, from: u64, frames: u64) -> u64 {
    let mut now = from;
    for _ in 0..frames {
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
    }
    now
}
