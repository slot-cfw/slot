mod common;

use slot_store::{Core, Platform};

fn dylib_for(core: Core) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor")
        .join(slot::core::dylib_name(core))
}

#[test]
fn a_gpsp_carts_resume_is_read_from_its_own_core_directory_through_the_session() {
    use slot::app::Phase;
    use slot::persist;
    use slot::session::Session;
    use slot_input::{Btn, RawEvent};
    use slot_store::{StateRing, SELECTED_CORE_FILE};
    use std::time::{Duration, Instant};

    let d = common::tmp_root_with_carts(&["Emerald", "Fusion"]);
    std::fs::write(d.path().join(SELECTED_CORE_FILE), "Emerald = gpsp\n").unwrap();

    StateRing::new(d.path(), Platform::Gba, Core::Gpsp, "Emerald")
        .write_resume(&700_000u64.to_le_bytes())
        .unwrap();
    StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
        .write_resume(&1u64.to_le_bytes())
        .unwrap();

    common::clocked(d.path());
    let mut s = Session::boot(d.path().to_path_buf());
    s.feed([RawEvent::Down(Btn::A)], 16);
    s.feed([RawEvent::Up(Btn::A)], 32);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut now = 32;
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    s.app_mut().tick_ms(300_000);
    s.app_mut().settle_saves();

    let state = persist::read_resume(d.path(), Platform::Gba, Core::Gpsp, "Emerald")
        .unwrap()
        .expect("nothing resumed");
    let n = u64::from_le_bytes(state.try_into().expect("mock state is 8 bytes"));
    assert!(
        n >= 700_000,
        "the session resumed the wrong core's state (or none): counter is {n}"
    );
}

#[test]
fn a_gpsp_cart_runs_the_dylib_planted_under_its_own_name_through_the_session() {
    use slot::app::Phase;
    use slot::persist;
    use slot::session::Session;
    use slot_input::{Btn, RawEvent};
    use slot_store::SELECTED_CORE_FILE;
    use std::time::{Duration, Instant};

    let Some(mgba) = common::vendored_core() else {
        eprintln!("no host-openable dylib on this machine, skipping");
        return;
    };
    let _g = common::core_lock();

    let d = common::tmp_root_with_real_carts(&["Emerald"]);
    std::fs::write(d.path().join(SELECTED_CORE_FILE), "Emerald = gpsp\n").unwrap();
    let planted = d
        .path()
        .join("System")
        .join(slot::core::dylib_name(Core::Gpsp));
    std::fs::copy(&mgba, &planted).expect("plant a dylib under gpSP's name");

    common::clocked(d.path());
    let mut s = Session::boot(d.path().to_path_buf());
    s.feed([RawEvent::Down(Btn::A)], 16);
    s.feed([RawEvent::Up(Btn::A)], 32);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut now = 32;
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    s.app_mut().tick_ms(300_000);
    s.app_mut().settle_saves();

    let state = persist::read_resume(d.path(), Platform::Gba, Core::Gpsp, "Emerald")
        .unwrap()
        .expect("nothing resumed");
    assert!(
        state.len() > 100_000,
        "the session ran the mock, not the dylib the ini named: {} bytes",
        state.len()
    );
}

#[test]
fn changing_the_core_mid_session_moves_no_state() {
    {
        use slot::app::Phase;
        use slot::session::Session;
        use slot_input::{Btn, RawEvent};
        use slot_store::{StateRing, SELECTED_CORE_FILE};
        use std::time::{Duration, Instant};

        let d = common::tmp_root_with_carts(&["Emerald"]);
        std::fs::write(d.path().join(SELECTED_CORE_FILE), "Emerald = gpsp\n").unwrap();

        common::clocked(d.path());
        let mut s = Session::boot(d.path().to_path_buf());
        s.feed([RawEvent::Down(Btn::A)], 16);
        s.feed([RawEvent::Up(Btn::A)], 32);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut now = 32;
        while !matches!(s.app().phase(), Phase::Playing { .. }) {
            assert!(Instant::now() < deadline, "the cart never seated");
            now += 16;
            s.feed([], now);
            s.update(1.0 / 60.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        std::fs::remove_file(d.path().join(SELECTED_CORE_FILE)).unwrap();

        s.app_mut().tick_ms(300_000);
        s.app_mut().settle_saves();

        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Gpsp, "Emerald")
                .read_resume()
                .unwrap()
                .is_some(),
            "the autosave did not land under the seated core's own directory"
        );
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_none(),
            "the autosave followed the ini's new (absent) reading instead of the core the \
         session actually spawned"
        );
    }
    {
        use slot::app::Phase;
        use slot::session::Session;
        use slot_input::{Action, Btn, RawEvent};
        use slot_store::{StateRing, SELECTED_CORE_FILE};
        use std::time::{Duration, Instant};

        let d = common::tmp_root_with_carts(&["Emerald"]);
        std::fs::write(d.path().join(SELECTED_CORE_FILE), "Emerald = gpsp\n").unwrap();

        common::clocked(d.path());
        let mut s = Session::boot(d.path().to_path_buf());
        s.feed([RawEvent::Down(Btn::A)], 16);
        s.feed([RawEvent::Up(Btn::A)], 32);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut now = 32;
        while !matches!(s.app().phase(), Phase::Playing { .. }) {
            assert!(Instant::now() < deadline, "the cart never seated");
            now += 16;
            s.feed([], now);
            s.update(1.0 / 60.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        std::fs::remove_file(d.path().join(SELECTED_CORE_FILE)).unwrap();

        s.app_mut().apply(Action::SaveState);

        assert!(
            !StateRing::new(d.path(), Platform::Gba, Core::Gpsp, "Emerald")
                .list()
                .unwrap()
                .is_empty(),
            "the manual save did not land under the seated core's own directory"
        );
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .list()
                .unwrap()
                .is_empty(),
            "the manual save followed the ini's new (absent) reading instead of the core the \
         session actually spawned"
        );
    }
    {
        use slot::app::Phase;
        use slot::session::Session;
        use slot_input::{Action, Btn, RawEvent};
        use slot_store::{StateRing, SELECTED_CORE_FILE};
        use std::time::{Duration, Instant};

        let d = common::tmp_root_with_carts(&["Emerald", "Fusion"]);
        std::fs::write(d.path().join(SELECTED_CORE_FILE), "Emerald = gpsp\n").unwrap();

        common::clocked(d.path());
        let mut s = Session::boot(d.path().to_path_buf());
        s.feed([RawEvent::Down(Btn::A)], 16);
        s.feed([RawEvent::Up(Btn::A)], 32);

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut now = 32;
        while !matches!(s.app().phase(), Phase::Playing { .. }) {
            assert!(Instant::now() < deadline, "the cart never seated");
            now += 16;
            s.feed([], now);
            s.update(1.0 / 60.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        std::fs::remove_file(d.path().join(SELECTED_CORE_FILE)).unwrap();

        s.app_mut().apply(Action::Eject);
        s.app_mut().settle_saves();

        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Gpsp, "Emerald")
                .read_resume()
                .unwrap()
                .is_some(),
            "the ejected cart's resume did not land under the seated core's own directory"
        );
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_none(),
            "the ejected cart's resume followed the ini's new (absent) reading instead of the \
         core the session actually spawned"
        );
    }
}

#[test]
fn a_game_boy_carts_gpsp_line_is_dropped_and_it_runs_on_the_platform_default() {
    let default = Core::Gambatte;
    use slot::app::Phase;
    use slot::persist;
    use slot::session::Session;
    use slot_input::{Btn, RawEvent};
    use slot_store::{StateRing, SELECTED_CORE_FILE};
    use std::time::{Duration, Instant};

    let d = common::tmp_root_with_gb_carts(&["Tetris", "Zzz"]);
    std::fs::write(d.path().join(SELECTED_CORE_FILE), "Tetris = gpsp\n").unwrap();
    StateRing::new(d.path(), Platform::Gb, default, "Tetris")
        .write_resume(&700_000u64.to_le_bytes())
        .unwrap();

    common::clocked(d.path());
    let mut s = Session::boot(d.path().to_path_buf());
    s.feed([RawEvent::Down(Btn::A)], 16);
    s.feed([RawEvent::Up(Btn::A)], 32);

    let mut now = 32;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
    }

    let counter = |core| {
        persist::read_resume(d.path(), Platform::Gb, core, "Tetris")
            .unwrap()
            .map(|b| u64::from_le_bytes(b.try_into().expect("the mock's state is 8 bytes")))
    };

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if counter(default).is_some_and(|n| n > 700_000) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the ini's `Tetris = gpsp` was honoured for a Game Boy cart: States/GB/{} still \
             reads {:?} and States/GB/gpsp reads {:?}",
            default.as_str(),
            counter(default),
            counter(Core::Gpsp)
        );
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
        s.app_mut().flush_resume();
    }
    assert_eq!(
        counter(Core::Gpsp),
        None,
        "a Game Boy cart's state was filed under States/GB/gpsp"
    );
}

fn cart_clock(state: &[u8]) -> Option<u32> {
    let at = state.windows(8).rposition(|w| w == b"RTCPROBE")?;
    let t = &state[at + 8..at + 15];
    let bcd = |b: u8| u32::from(b >> 4) * 10 + u32::from(b & 0xf);
    Some(bcd(t[4] & 0x3f) * 3600 + bcd(t[5]) * 60 + bcd(t[6]))
}

fn seconds_of_day() -> u32 {
    let out = std::process::Command::new("date")
        .arg("+%H %M %S")
        .output()
        .expect("date");
    let f: Vec<u32> = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect();
    f[0] * 3600 + f[1] * 60 + f[2]
}

fn keeps_time_while_off(which: Core) {
    use slot_retro::{ButtonMask, RetroCore};
    let path = dylib_for(which);
    if !path.exists() {
        eprintln!("no {} dylib on this host, skipping", which.as_str());
        return;
    }
    let rom =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/rtc_probe/probe.gba");
    let _g = common::core_lock();
    let boot = |state: Option<&[u8]>| {
        let mut core = slot_retro::LibretroCore::open(&path).expect("open the core");
        slot::core::apply_core_options(&mut core, which, Platform::Gba, "auto", false, false, None);
        core.load(&rom).expect("load the probe");
        if let Some(s) = state {
            core.unserialize(s).expect("resume");
        }
        for _ in 0..30 {
            core.run_frame(ButtonMask::default());
        }
        core.serialize().expect("state")
    };
    let state = boot(None);
    std::thread::sleep(std::time::Duration::from_secs(3));
    let resumed = boot(Some(&state));
    let cart = cart_clock(&resumed).expect("the probe wrote no time");
    let wall = seconds_of_day();
    assert!(
        wall.abs_diff(cart) <= 1,
        "{}: the cart reads {cart} s into the day where the wall clock reads {wall}: the time spent off was lost",
        which.as_str()
    );
}

#[test]
fn the_gba_cartridge_clock_keeps_time_while_off() {
    {
        keeps_time_while_off(Core::Gpsp);
    }
    {
        keeps_time_while_off(Core::Mgba);
    }
}
