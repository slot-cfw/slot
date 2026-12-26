use slot_store::{parse_stamp, Zone};

fn at(stamp: &str) -> i64 {
    parse_stamp(stamp).expect("a stamp")
}

fn zone(name: &str) -> Zone {
    Zone::ALL
        .into_iter()
        .find(|z| z.name() == name)
        .unwrap_or_else(|| panic!("no {name} on the list"))
}

#[test]
fn clocks_change_on_the_real_dates() {
    {
        let ny = zone("New York");
        assert_eq!(ny.offset_min(at("2026-01-15_12-00-00")), -300);
        assert_eq!(ny.offset_min(at("2026-03-08_06-59-59")), -300);
        assert_eq!(ny.offset_min(at("2026-03-08_07-00-00")), -240);
        assert_eq!(ny.offset_min(at("2026-11-01_05-59-59")), -240);
        assert_eq!(ny.offset_min(at("2026-11-01_06-00-00")), -300);
    }
    {
        let london = zone("London");
        assert_eq!(london.offset_min(at("2026-03-29_00-59-59")), 0);
        assert_eq!(london.offset_min(at("2026-03-29_01-00-00")), 60);
        assert_eq!(london.offset_min(at("2026-10-25_00-59-59")), 60);
        assert_eq!(london.offset_min(at("2026-10-25_01-00-00")), 0);
    }
    {
        let sydney = zone("Sydney");
        assert_eq!(sydney.offset_min(at("2026-01-15_00-00-00")), 660);
        assert_eq!(sydney.offset_min(at("2026-04-04_15-59-59")), 660);
        assert_eq!(sydney.offset_min(at("2026-04-04_16-00-00")), 600);
        assert_eq!(sydney.offset_min(at("2026-10-03_15-59-59")), 600);
        assert_eq!(sydney.offset_min(at("2026-10-03_16-00-00")), 660);
    }
    {
        let auckland = zone("Auckland");
        assert_eq!(auckland.offset_min(at("2026-04-04_13-59-59")), 780);
        assert_eq!(auckland.offset_min(at("2026-04-04_14-00-00")), 720);
        assert_eq!(auckland.offset_min(at("2026-09-26_13-59-59")), 720);
        assert_eq!(auckland.offset_min(at("2026-09-26_14-00-00")), 780);
    }
}

extern "C" {
    fn tzset();
}

fn libc_offset_min(utc: i64) -> i64 {
    let t = utc as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm.tm_gmtoff as i64 / 60
}

#[test]
fn libc_reads_every_city_the_way_slot_does() {
    let start = at("2026-01-01_00-00-00");
    let end = at("2028-01-01_00-00-00");
    for z in Zone::ALL {
        std::env::set_var("TZ", z.posix());
        unsafe { tzset() };
        let mut utc = start;
        while utc < end {
            assert_eq!(
                libc_offset_min(utc),
                z.offset_min(utc),
                "{} ({}) at {utc}",
                z.name(),
                z.posix()
            );
            utc += 900;
        }
    }
}
