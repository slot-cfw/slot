mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use common::{app_booting_at, connect, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot::build_info::Build;
use slot::core_picker::{CLOSE_MS, OPEN_MS};
use slot::update::{Kind, Release, UpdateEvent, UpdateJob, UpdateJobs};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use slot_ui::QuickRow;
use tempfile::TempDir;

#[derive(Default)]
struct Log {
    asked: Vec<UpdateJob>,
    events: VecDeque<UpdateEvent>,
    cancels: usize,
    committed: bool,
}

#[derive(Clone, Default)]
struct FakeJobs(Arc<Mutex<Log>>);

impl UpdateJobs for FakeJobs {
    fn ask(&mut self, job: UpdateJob) {
        self.0.lock().unwrap().asked.push(job);
    }

    fn take(&mut self) -> Option<UpdateEvent> {
        self.0.lock().unwrap().events.pop_front()
    }

    fn cancel(&mut self) -> bool {
        let mut log = self.0.lock().unwrap();
        log.cancels += 1;
        !log.committed
    }
}

impl FakeJobs {
    fn asked(&self) -> Vec<UpdateJob> {
        self.0.lock().unwrap().asked.clone()
    }

    fn cancels(&self) -> usize {
        self.0.lock().unwrap().cancels
    }

    fn commit(&self) {
        self.0.lock().unwrap().committed = true;
    }

    fn send(&self, a: &mut App, event: UpdateEvent) {
        self.0.lock().unwrap().events.push_back(event);
        a.tick_ms(1);
    }
}

fn big_release() -> Release {
    Release {
        size: 8_000,
        ..release()
    }
}

fn release() -> Release {
    Release {
        kind: Kind::Slot,
        running: Build::current().version.into(),
        version: "99.0.0".into(),
        url: "https://example.invalid/slot.zip".into(),
        sha256: [0; 32],
        size: 1,
    }
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn on_updates() -> (TempDir, App, FakeJobs) {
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
    let jobs = FakeJobs::default();
    a.set_update_jobs(Box::new(jobs.clone()));
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    connect(&mut a);
    a.apply(Action::QuickMenu);
    while a.quick_menu() != Some(QuickRow::Network) {
        press(&mut a, Btn::Down);
    }
    press(&mut a, Btn::A);
    for _ in 0..6 {
        if a.quick_menu() == Some(QuickRow::CheckUpdates) {
            break;
        }
        press(&mut a, Btn::Down);
    }
    assert_eq!(
        a.quick_menu(),
        Some(QuickRow::CheckUpdates),
        "{:?}",
        a.hidden_rows()
    );
    (d, a, jobs)
}

fn on_updates_row(a: &App) -> bool {
    !a.update_shown() && a.quick_menu() == Some(QuickRow::CheckUpdates)
}

fn advance(a: &mut App, ms: u64) {
    for _ in 0..ms / 25 {
        a.tick_ms(a.now() + 25);
    }
}

fn settle(a: &mut App) {
    for _ in 0..60 {
        a.tick_ms(a.now() + 50);
        a.update(0.05);
    }
}

fn text(a: &App) -> Option<(String, String)> {
    a.update_text()
}

#[test]
fn closing_the_lid_mid_download_still_relaunches() {
    let (_d, mut a, jobs) = on_updates();
    press(&mut a, Btn::A);
    jobs.send(&mut a, UpdateEvent::Available(vec![release()]));
    press(&mut a, Btn::A);
    a.apply(Action::LidClose);
    a.apply(Action::LidOpen);
    jobs.send(&mut a, UpdateEvent::Staged);
    settle(&mut a);
    assert!(a.relaunching());
}

fn baseos() -> Release {
    Release {
        kind: Kind::BaseOs,
        running: "1.3.0".into(),
        version: "1.4.0".into(),
        url: "https://example.invalid/baseos-rgsp-1.4.0.bosupd".into(),
        sha256: [0; 32],
        size: 8_000,
    }
}

fn offered_both() -> (TempDir, App, FakeJobs) {
    let (d, mut a, jobs) = on_updates();
    press(&mut a, Btn::A);
    jobs.send(
        &mut a,
        UpdateEvent::Available(vec![big_release(), baseos()]),
    );
    (d, a, jobs)
}

#[test]
fn a_installs_only_the_chosen_cart() {
    let (_d, mut a, jobs) = offered_both();
    press(&mut a, Btn::Right);
    press(&mut a, Btn::A);
    assert_eq!(
        jobs.asked(),
        [UpdateJob::Check, UpdateJob::Install(baseos())]
    );
}

fn low_battery(d: &TempDir, a: &mut App) {
    let (power, _) =
        common::panel_with_battery(d.path(), std::time::Duration::from_secs(300), 1, 10);
    a.set_power(power);
    advance(a, 6_000);
    assert_eq!(a.battery().map(|b| b.percent), Some(10));
}

#[test]
fn a_low_battery_asks_before_a_baseos_install() {
    {
        let (d, mut a, jobs) = offered_both();
        low_battery(&d, &mut a);
        press(&mut a, Btn::Right);
        press(&mut a, Btn::A);
        assert_eq!(jobs.asked(), [UpdateJob::Check]);
        assert_eq!(text(&a).unwrap().0, "Battery is low");
        press(&mut a, Btn::A);
        assert_eq!(
            jobs.asked(),
            [UpdateJob::Check, UpdateJob::Install(baseos())]
        );
    }
    {
        let (d, mut a, jobs) = offered_both();
        low_battery(&d, &mut a);
        press(&mut a, Btn::Right);
        press(&mut a, Btn::A);
        press(&mut a, Btn::B);
        assert!(on_updates_row(&a));
        assert_eq!(jobs.asked(), [UpdateJob::Check]);
    }
}

#[test]
fn a_staged_baseos_update_restarts_instead_of_relaunching() {
    let (_d, mut a, jobs) = offered_both();
    press(&mut a, Btn::Right);
    press(&mut a, Btn::A);
    jobs.send(&mut a, UpdateEvent::Staged);
    for _ in 0..80 {
        a.tick_ms(a.now() + 50);
        a.update(0.05);
    }
    assert!(a.restarting(), "a BaseOS update must reboot");
    assert!(!a.relaunching());
}

#[test]
fn b_after_the_download_is_committed_keeps_installing() {
    let (_d, mut a, jobs) = offered_both();
    press(&mut a, Btn::A);
    advance(&mut a, OPEN_MS + 100);
    jobs.commit();
    press(&mut a, Btn::B);
    assert_eq!(jobs.cancels(), 1);
    advance(&mut a, CLOSE_MS + 100);
    assert!(a.update_progress().is_some());
    jobs.send(&mut a, UpdateEvent::Staged);
    assert_eq!(a.update_progress(), Some(1.0));
}

#[test]
fn a_second_install_after_a_cancel_starts_a_fresh_download() {
    let (_d, mut a, jobs) = offered_both();
    press(&mut a, Btn::A);
    advance(&mut a, OPEN_MS + 100);
    press(&mut a, Btn::B);
    advance(&mut a, CLOSE_MS + 100);
    press(&mut a, Btn::A);
    assert_eq!(a.update_progress(), Some(0.0));
    jobs.send(&mut a, UpdateEvent::Cancelled);
    assert_eq!(a.update_progress(), Some(0.0));
}
