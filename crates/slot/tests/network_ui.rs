mod common;

use std::sync::{Arc, Mutex, MutexGuard};

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot::networks::{Line, ENTER_PASSWORD, SCAN_NETWORKS};
use slot::wifi::{Backend, Cmd, Fake, Wifi};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use slot_ui::QuickRow;
use tempfile::TempDir;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

type Log = Arc<Mutex<Vec<String>>>;

fn booted(fake: Fake) -> (TempDir, App, Log) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    std::fs::write(d.path().join("Config/wifi.conf"), b"network={}\n").unwrap();
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    let log = fake.log.clone();
    a.set_wifi(Wifi::inline(Box::new(fake)));
    settle(&mut a);
    (d, a, log)
}

fn settle(a: &mut App) {
    for _ in 0..4 {
        let t = a.now();
        a.tick_ms(t + 1_000);
    }
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn logged(log: &Log, line: &str) -> bool {
    log.lock().unwrap().iter().any(|l| l == line)
}

fn open_networks(a: &mut App) {
    a.apply(Action::QuickMenu);
    for row in [QuickRow::General, QuickRow::Wifi, QuickRow::Networks] {
        for _ in 0..12 {
            if a.quick_menu() == Some(row) {
                break;
            }
            press(a, Btn::Down);
        }
        assert_eq!(a.quick_menu(), Some(row), "{:?}", a.phase());
        if row != QuickRow::Networks {
            press(a, Btn::A);
        }
    }
    press(a, Btn::A);
    assert!(
        matches!(a.phase(), Phase::Networks { .. }),
        "{:?}",
        a.phase()
    );
    settle(a);
}

fn lines(a: &App) -> Vec<Line> {
    a.network_screen().expect("no network screen").lines
}

fn labels(a: &App) -> Vec<String> {
    lines(a).into_iter().map(|l| l.label).collect()
}

fn selected_label(a: &App) -> String {
    let s = a.network_screen().unwrap();
    s.lines[s.selected].label.clone()
}

fn select(a: &mut App, label: &str) {
    for _ in 0..20 {
        if selected_label(a) == label {
            return;
        }
        press(a, Btn::Down);
    }
    panic!("{label} is not on the list: {:?}", labels(a));
}

fn type_text(a: &mut App, text: &str) {
    for ch in text.chars() {
        let want = ch.to_string();
        let kb = a.keyboard().expect("no keyboard");
        let (r, c) = kb
            .rows()
            .iter()
            .enumerate()
            .find_map(|(r, row)| {
                row.iter()
                    .position(|cap| kb.label(*cap) == want)
                    .map(|c| (r, c))
            })
            .unwrap_or_else(|| panic!("no key for {ch}"));
        for _ in 0..12 {
            if a.keyboard().unwrap().row() == r {
                break;
            }
            press(a, Btn::Down);
        }
        for _ in 0..12 {
            if a.keyboard().unwrap().col() == c {
                break;
            }
            press(a, Btn::Right);
        }
        press(a, Btn::A);
    }
    assert!(a.keyboard().unwrap().text().ends_with(text));
}

fn open_scan(a: &mut App) {
    open_networks(a);
    select(a, SCAN_NETWORKS);
    press(a, Btn::A);
    assert!(
        matches!(a.phase(), Phase::NetworkScan { .. }),
        "{:?}",
        a.phase()
    );
    settle(a);
}

fn page_labels(a: &App) -> Vec<String> {
    labels(a)
}

fn wait_failed(a: &mut App) {
    for _ in 0..8 {
        settle(a);
    }
}

fn enter(a: &mut App, password: &str) {
    select(a, "Home");
    press(a, Btn::A);
    type_text(a, password);
    press(a, Btn::Start);
    assert!(a.keyboard().is_none());
    wait_failed(a);
}

fn retype(a: &mut App, password: &str) {
    select(a, ENTER_PASSWORD);
    press(a, Btn::A);
    assert!(a.keyboard().is_some());
    type_text(a, password);
    press(a, Btn::Start);
    assert!(a.keyboard().is_none());
    wait_failed(a);
}

#[test]
fn a_new_network_with_a_wrong_password_is_not_saved() {
    let _g = serial();
    let (_d, mut a, log) = booted(Fake::demo());
    open_scan(&mut a);
    enter(&mut a, "wrongpass");
    assert!(a.wifi().saved.is_empty(), "{:?}", a.wifi().saved);
    assert!(logged(&log, "forget 0"), "{log:?}");
    let rows = page_labels(&a);
    assert!(rows.iter().any(|r| r == ENTER_PASSWORD), "{rows:?}");
    assert!(!rows.iter().any(|r| r == "Forget"), "{rows:?}");
    assert!(!rows.iter().any(|r| r == "Auto-Join"), "{rows:?}");
    assert_eq!(lines(&a)[0].value.as_deref(), Some("Wrong Password"));
}

fn with_old_password() -> (TempDir, App, Log) {
    let mut fake = Fake::demo();
    let id = fake.add("Home", "oldpassword", false).unwrap();
    let (d, mut a, log) = booted(fake);
    a.wifi_send(Cmd::Connect(id));
    open_networks(&mut a);
    select(&mut a, "Home");
    press(&mut a, Btn::A);
    wait_failed(&mut a);
    (d, a, log)
}

#[test]
fn a_second_wrong_password_keeps_the_saved_network() {
    let _g = serial();
    let (_d, mut a, _log) = with_old_password();
    retype(&mut a, "stillwrong");
    assert_eq!(a.wifi().saved.len(), 1);
    assert_eq!(lines(&a)[0].value.as_deref(), Some("Wrong Password"));
}
