mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use common::{app_playing_with, boot, tmp_root_with_carts, StubSnapshot, CLOCK_IS_SET};
use slot::app::App;
use slot::session::Session;
use slot_input::{Action, Btn, RawEvent};
use slot_power::{Battery, Charge, LedState, Power, RepairResult};
use slot_ui::Toast;

struct Card {
    root: PathBuf,
    read_only: Arc<AtomicBool>,
    result: Option<RepairResult>,
    battery: Option<Battery>,
}

impl slot_power::Platform for Card {
    fn set_backlight(&mut self, _step: u8) {}
    fn battery(&self) -> Option<Battery> {
        self.battery
    }
    fn charge(&self) -> Charge {
        self.battery.map_or(Charge::Discharging, |b| b.charge)
    }
    fn set_led(&mut self, _state: LedState) {}
    fn poweroff(&mut self) -> ! {
        panic!("the test card never powers off")
    }
    fn restart(&mut self) -> ! {
        panic!("the test card never restarts")
    }
    fn root(&self) -> &Path {
        &self.root
    }
    fn now(&self) -> i64 {
        CLOCK_IS_SET
    }
    fn set_clock(&mut self, _secs: i64) {}
    fn set_rumble(&mut self, _strength: u16) {}
    fn card_read_only(&self) -> bool {
        self.read_only.load(Ordering::Relaxed)
    }
    fn take_repair_result(&mut self) -> Option<RepairResult> {
        self.result.take()
    }
}

fn power(root: &Path, result: Option<RepairResult>) -> (Power, Arc<AtomicBool>) {
    powered(root, result, None)
}

fn powered(
    root: &Path,
    result: Option<RepairResult>,
    battery: Option<Battery>,
) -> (Power, Arc<AtomicBool>) {
    let read_only = Arc::new(AtomicBool::new(false));
    let card = Card {
        root: root.to_path_buf(),
        read_only: read_only.clone(),
        result,
        battery,
    };
    (
        Power::new(Box::new(card), Duration::from_secs(300)),
        read_only,
    )
}

fn read_only_now(a: &mut App, read_only: &AtomicBool) {
    read_only.store(true, Ordering::Relaxed);
    a.tick_ms(3_000);
    assert!(a.card_alarm());
}

#[test]
fn a_low_battery_holds_the_repair_back_until_it_charges() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
    for (charge, offered) in [(Charge::Discharging, false), (Charge::Charging, true)] {
        let mut a = boot(d.path());
        let battery = Battery {
            percent: 10,
            charge,
        };
        let (p, read_only) = powered(d.path(), None, Some(battery));
        a.set_power(p);
        read_only.store(true, Ordering::Relaxed);
        a.tick_ms(10_000);
        a.tick_ms(12_100);
        let toast = if offered {
            Toast::CardRepair
        } else {
            Toast::CardRepairCharge
        };
        assert_eq!(a.alarm_toast(), Some(toast), "{charge:?}");
        a.apply(Action::RepairCard);
        assert_eq!(a.repair_prompt(), offered, "{charge:?}");
    }
}

#[test]
fn a_game_offers_the_repair_too() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_with(d.path(), "Emerald", StubSnapshot::boxed());
    let (p, read_only) = power(d.path(), None);
    a.set_power(p);
    read_only_now(&mut a, &read_only);
    assert_eq!(a.alarm_toast(), Some(Toast::CardRepair));
    a.apply(Action::RepairCard);
    assert!(a.repair_prompt());
    a.apply(Action::GbaDown(Btn::A));
    a.tick_ms(3_400);
    assert!(a.ready_to_repair());
}

fn press(s: &mut Session, at: u64, b: Btn) {
    s.feed([RawEvent::Down(b)], at);
}

#[test]
fn select_and_start_together_open_the_repair() {
    let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
    common::clocked(d.path());
    let mut s = Session::boot(d.path().to_path_buf());
    let (p, read_only) = power(d.path(), None);
    s.app_mut().set_power(p);
    read_only_now(s.app_mut(), &read_only);
    press(&mut s, 3_000, Btn::Select);
    press(&mut s, 3_050, Btn::Start);
    assert!(s.app().repair_prompt());
}
