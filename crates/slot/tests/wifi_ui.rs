mod common;

use std::sync::{Arc, Mutex, MutexGuard};

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot::wifi::{Backend, Fake, Wifi};
use slot_input::Action;
use slot_store::{write_slot_state, SlotState};
use tempfile::TempDir;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

type Log = Arc<Mutex<Vec<String>>>;

fn booted(conf: bool, mut fake: Fake) -> (TempDir, App, Log) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    if conf {
        std::fs::write(d.path().join("Config/wifi.conf"), b"network={}\n").unwrap();
        fake.add("Home", "password", false);
    }
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf));
    let log = fake.log.clone();
    a.set_wifi(Wifi::inline(Box::new(fake)));
    (d, a, log)
}

fn on_shelf() -> (TempDir, App, Log) {
    booted(true, Fake::demo())
}

fn count(log: &Log, line: &str) -> usize {
    log.lock().unwrap().iter().filter(|l| *l == line).count()
}

fn settle(a: &mut App) {
    for _ in 0..4 {
        let t = a.now();
        a.tick_ms(t + 1_000);
    }
}

fn frames(a: &mut App, n: usize) {
    for _ in 0..n {
        let t = a.now();
        a.tick_ms(t + 16);
    }
}

#[test]
fn a_game_releases_it() {
    let _g = serial();
    let (_d, mut a, log) = on_shelf();
    settle(&mut a);
    a.apply(Action::Insert);
    frames(&mut a, 2);
    assert_eq!(count(&log, "stop"), 1);
    assert!(!a.wifi().held);
}

#[test]
fn sleep_releases_it_and_waking_holds_it_again() {
    let _g = serial();
    let (_d, mut a, log) = on_shelf();
    settle(&mut a);
    a.apply(Action::LidClose);
    frames(&mut a, 2);
    assert_eq!(count(&log, "stop"), 1);
    a.apply(Action::LidOpen);
    settle(&mut a);
    assert_eq!(count(&log, "start"), 2);
    assert!(a.wifi().held);
}
