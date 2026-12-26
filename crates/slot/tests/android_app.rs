mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::{App, Phase};
use slot_input::Action;
use slot_store::{Core, Platform, StateRing};

#[test]
fn a_doze_on_android_never_powers_off() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    a.apply(Action::LidClose);
    assert!(matches!(a.phase(), Phase::Doze { .. }));
    a.on_doze_timeout();
    assert!(!a.powering_off(), "the doze timed out into a power off");
    assert!(
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .read_resume()
            .unwrap()
            .is_some(),
        "closing the lid did not make the game durable"
    );
}

#[test]
fn a_game_that_seats_while_locked_waits_for_the_unlock() {
    let (_d, mut a) = on_the_shelf();
    a.apply(Action::Insert);
    assert!(matches!(a.phase(), Phase::Inserting { .. }));
    a.apply(Action::LidClose);
    a.on_core_ready();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(matches!(a.phase(), Phase::Doze { .. }), "{:?}", a.phase());
    a.apply(Action::LidOpen);
    assert!(
        matches!(a.phase(), Phase::Playing { .. }),
        "{:?}",
        a.phase()
    );
}

struct Volumes(
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    slot_power::SimPlatform,
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
);

impl slot_power::Platform for Volumes {
    fn set_backlight(&mut self, step: u8) {
        self.1.set_backlight(step);
    }
    fn battery(&self) -> Option<slot_power::Battery> {
        self.1.battery()
    }
    fn charge(&self) -> slot_power::Charge {
        self.1.charge()
    }
    fn set_led(&mut self, state: slot_power::LedState) {
        self.1.set_led(state);
    }
    fn poweroff(&mut self) -> ! {
        self.1.poweroff()
    }
    fn restart(&mut self) -> ! {
        self.1.restart()
    }
    fn root(&self) -> &std::path::Path {
        self.1.root()
    }
    fn now(&self) -> i64 {
        self.1.now()
    }
    fn set_clock(&mut self, secs: i64) {
        self.1.set_clock(secs);
    }
    fn set_rumble(&mut self, strength: u16) {
        self.1.set_rumble(strength);
    }
    fn set_volume(&mut self, percent: u8) {
        self.0.lock().unwrap().push(percent);
    }
    fn set_system_brightness(&mut self, step: u8) {
        self.2.lock().unwrap().push(step);
    }
}

fn android_with_volumes() -> (
    tempfile::TempDir,
    slot::app::App,
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    let set = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    a.set_power(slot_power::Power::new(
        Box::new(Volumes(
            set.clone(),
            slot_power::SimPlatform::at(d.path().to_path_buf()),
            Default::default(),
        )),
        std::time::Duration::from_secs(60),
    ));
    a.set_on_android(true);
    (d, a, set)
}

#[test]
fn android_volume_is_set_once_and_never_echoed() {
    {
        let (_d, mut a, set) = android_with_volumes();
        let before = a.volume();
        a.apply(Action::VolumeUp);
        let after = a.volume();
        assert!(after > before);
        assert_eq!(set.lock().unwrap().last(), Some(&after));
        assert_eq!(a.applied_volume(), 100);
    }
    {
        let (_d, mut a, set) = android_with_volumes();
        a.adopt_system_volume(20);
        assert_eq!(a.volume(), 20);
        assert!(
            set.lock().unwrap().is_empty(),
            "adopting the volume wrote it back"
        );
    }
}

fn on_the_shelf() -> (tempfile::TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    slot_store::write_slot_state(
        d.path(),
        &slot_store::SlotState {
            clock_set: true,
            ..Default::default()
        },
    )
    .unwrap();
    let (mut a, _) = common::app_booting_at(d.path(), common::CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    a.set_on_android(true);
    (d, a)
}

fn settle(a: &mut App, ms: u128, until: impl Fn(&App) -> bool) -> bool {
    let began = std::time::Instant::now();
    while began.elapsed().as_millis() < ms {
        a.tick_ms(a.now() + 1);
        if until(a) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    false
}

fn has(a: &App, stem: &str) -> bool {
    a.carts().any(|c| c.stem == stem)
}

#[test]
fn coming_back_finds_games_copied_while_away() {
    let (d, mut a) = on_the_shelf();
    std::fs::write(d.path().join("Games/GBA/Minish.gba"), [0u8; 64]).unwrap();
    assert!(
        !settle(&mut a, 300, |a| has(a, "Minish")),
        "found before coming back"
    );
    a.rescan_library();
    assert!(
        settle(&mut a, 5000, |a| has(a, "Minish")),
        "Minish never appeared"
    );
    assert!(has(&a, "Emerald"));
}

#[test]
fn a_game_in_play_holds_the_rescan() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    std::fs::write(d.path().join("Games/GBA/Minish.gba"), [0u8; 64]).unwrap();
    a.rescan_library();
    assert!(!settle(&mut a, 300, |a| has(a, "Minish")));
    assert!(matches!(a.phase(), Phase::Playing { .. }));
}
