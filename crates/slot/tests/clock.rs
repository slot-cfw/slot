mod common;

use common::{app_booting_at, tmp_root_with_carts, Clock};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::{parse_stamp, read_slot_state, write_slot_state, SlotState, Zone};
use slot_ui::{ClockPicker, ClockRow, Part, QuickRow};
use tempfile::TempDir;

#[test]
fn boot_asks_for_the_clock_only_when_it_was_never_really_set() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let a = App::boot(d.path());
        assert!(
            matches!(a.phase(), Phase::SetClock { .. }),
            "not asked on first launch"
        );

        let mut a = App::boot(d.path());
        a.confirm_clock();
        assert!(read_slot_state(d.path()).clock_set);
        let again = App::boot(d.path());
        assert!(
            !matches!(again.phase(), Phase::SetClock { .. }),
            "asked twice"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        write_slot_state(
            d.path(),
            &SlotState {
                cart: Some("Emerald".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let a = App::boot(d.path());
        assert!(matches!(a.phase(), Phase::SetClock { .. }));
    }
    {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        write_slot_state(
            d.path(),
            &SlotState {
                clock_set: true,
                ..SlotState::default()
            },
        )
        .unwrap();
        let (a, _clock) = app_booting_at(d.path(), 0);
        assert!(
            matches!(a.phase(), Phase::SetClock { .. }),
            "a 1970 clock was taken at face value: {:?}",
            a.phase()
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        write_slot_state(
            d.path(),
            &SlotState {
                clock_set: true,
                ..SlotState::default()
            },
        )
        .unwrap();
        let (a, _clock) = app_booting_at(d.path(), 1_786_568_000);
        assert!(
            !matches!(a.phase(), Phase::SetClock { .. }),
            "asked again for a clock that was already right"
        );
    }
}

fn at(stamp: &str) -> i64 {
    parse_stamp(stamp).expect("a stamp")
}

fn city(name: &str) -> Zone {
    Zone::ALL
        .into_iter()
        .find(|z| z.name() == name)
        .unwrap_or_else(|| panic!("no {name} on the list"))
}

fn on_row(c: &mut ClockPicker, row: ClockRow) {
    while c.row() != row {
        c.down();
    }
}

fn open(c: &mut ClockPicker, row: ClockRow, part: Part) {
    on_row(c, row);
    c.a();
    while c.part() != Some(part) {
        c.right();
    }
}

#[test]
fn editing_the_date_gives_a_real_day_and_the_right_utc() {
    {
        let mut c = ClockPicker::from_ymd(2028, 2, 28);
        open(&mut c, ClockRow::Date, Part::Day);
        c.up();
        assert_eq!(c.day(), 29, "2028 is a leap year");
        let mut c = ClockPicker::from_ymd(2027, 2, 28);
        open(&mut c, ClockRow::Date, Part::Day);
        c.up();
        assert_eq!(c.day(), 1, "2027 has no 29th of February");
    }
    {
        let mut c = ClockPicker::from_ymd(2026, 1, 31);
        open(&mut c, ClockRow::Date, Part::Month);
        c.up();
        assert_eq!((c.month(), c.day()), (2, 28));
    }
    {
        let mut c = ClockPicker::new(at("2026-07-04_13-00-00"), city("New York"), true);
        assert_eq!(c.offset_text(), "UTC-04:00");
        open(&mut c, ClockRow::Date, Part::Month);
        for _ in 0..6 {
            c.down();
        }
        assert_eq!(c.value_text(ClockRow::Date), "JAN 4 2026");
        assert_eq!(c.offset_text(), "UTC-05:00");
        assert_eq!(c.secs(), at("2026-01-04_14-00-00"));
    }
}

const AT: i64 = 1_786_568_022;
const OPEN_FOR: i64 = 100;

#[derive(Copy, Clone, Debug)]
enum Way {
    FirstBoot,
    QuickMenu,
}

fn clock_screen(way: Way) -> (TempDir, App, Clock) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    if let Way::QuickMenu = way {
        write_slot_state(
            d.path(),
            &SlotState {
                clock_set: true,
                zone: city("New York"),
                ..SlotState::default()
            },
        )
        .unwrap();
    }
    let (mut a, clock) = app_booting_at(d.path(), AT);
    if let Way::QuickMenu = way {
        a.apply(Action::QuickMenu);
        for _ in 0..QuickRow::General.position(&a.hidden_rows()) {
            a.apply(Action::GbaDown(Btn::Down));
        }
        a.apply(Action::GbaDown(Btn::A));
        for _ in 0..QuickRow::DateTime.position(&a.hidden_rows()) {
            a.apply(Action::GbaDown(Btn::Down));
        }
        a.apply(Action::GbaDown(Btn::A));
    }
    assert!(
        matches!(a.phase(), Phase::SetClock { .. }),
        "{way:?} never reached the clock: {:?}",
        a.phase()
    );
    (d, a, clock)
}

fn to_the_city(a: &mut App) {
    while a.picker().expect("on the clock").row() != ClockRow::Zone {
        a.apply(Action::GbaDown(Btn::Down));
    }
}

#[test]
fn leaving_the_clock_moves_it_by_exactly_what_was_changed() {
    {
        for way in [Way::FirstBoot, Way::QuickMenu] {
            let (_d, mut a, clock) = clock_screen(way);
            clock.advance(OPEN_FOR);
            a.apply(Action::GbaDown(Btn::B));
            assert_eq!(
                clock.get(),
                AT + OPEN_FOR,
                "{way:?}: an untouched confirm moved the clock by {} s",
                clock.get() - (AT + OPEN_FOR)
            );
        }
    }
    {
        for way in [Way::FirstBoot, Way::QuickMenu] {
            let (_d, mut a, clock) = clock_screen(way);
            a.apply(Action::GbaDown(Btn::Down));
            a.apply(Action::GbaDown(Btn::A));
            a.apply(Action::GbaDown(Btn::Right));
            assert_eq!(a.picker().expect("on the clock").part(), Some(Part::Minute));
            a.apply(Action::GbaDown(Btn::Up));
            a.apply(Action::GbaDown(Btn::A));
            clock.advance(OPEN_FOR);
            a.apply(Action::GbaDown(Btn::B));
            assert_eq!(
                clock.get(),
                AT + OPEN_FOR + 60,
                "{way:?}: a minute on moved the clock by {} s",
                clock.get() - (AT + OPEN_FOR)
            );
        }
    }
    {
        for way in [Way::FirstBoot, Way::QuickMenu] {
            let (d, mut a, clock) = clock_screen(way);
            let before = a.picker().expect("on the clock").zone();
            to_the_city(&mut a);
            a.apply(Action::GbaDown(Btn::A));
            a.apply(Action::GbaDown(Btn::Down));
            a.apply(Action::GbaDown(Btn::A));
            let after = before.east();
            let moved = (before.offset_min(AT) - after.offset_min(AT)) * 60;
            assert_ne!(moved, 0, "{way:?}: the next city shows the same time");
            clock.advance(OPEN_FOR);
            a.apply(Action::GbaDown(Btn::B));
            assert_eq!(
                clock.get(),
                AT + OPEN_FOR + moved,
                "{way:?}: moving a city east moved the clock by {} s",
                clock.get() - (AT + OPEN_FOR)
            );
            assert_eq!(
                read_slot_state(d.path()).zone,
                after,
                "{way:?}: the city was not saved"
            );
        }
    }
}

fn libc_offset_min(utc: i64) -> i64 {
    let t = utc as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_gmtoff as i64 / 60
}

#[test]
fn the_cores_read_the_cart_clock_in_the_chosen_city() {
    {
        std::env::set_var("TZ", "<+13>-13");
        let d = tmp_root_with_carts(&["Boktai"]);
        write_slot_state(
            d.path(),
            &SlotState {
                clock_set: true,
                zone: city("New York"),
                ..Default::default()
            },
        )
        .unwrap();
        let _a = App::boot(d.path());
        assert_eq!(libc_offset_min(at("2026-01-15_15-50-00")), -300);
        assert_eq!(libc_offset_min(at("2026-07-15_14-50-00")), -240);
    }
    {
        std::env::set_var("TZ", "<+13>-13");
        let d = tmp_root_with_carts(&["Boktai"]);
        let (mut a, _clock) = app_booting_at(d.path(), 1_700_000_000);
        a.apply(Action::GbaDown(Btn::Down));
        a.apply(Action::GbaDown(Btn::Down));
        a.apply(Action::GbaDown(Btn::A));
        a.apply(Action::GbaDown(Btn::Down));
        a.apply(Action::GbaDown(Btn::A));
        a.confirm_clock();
        let zone = read_slot_state(d.path()).zone;
        assert_ne!(zone, Zone::default());
        assert_eq!(
            libc_offset_min(1_700_000_000),
            zone.offset_min(1_700_000_000)
        );
    }
}
