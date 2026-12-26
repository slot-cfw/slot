mod common;

use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use common::{
    app_playing_in, app_playing_with, panel_with_battery, tmp_root_with_carts, StubSnapshot,
};
use slot::app::Phase;
use slot::emu::Speed;
use slot::link_net::{Cancel, TcpLink};
use slot::session::Session;
use slot_input::{Action, Btn, Millis, RawEvent};
use slot_retro::{LinkChannel, LoopbackLink, NETPACKET_RELIABLE};
use slot_store::{write_slot_state, Core, Platform, SlotState, StateRing};

#[test]
fn batched_writes_keep_their_boundaries() {
    let port = common::free_port();
    let server = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(std::time::Duration::from_millis(150));
    let mut raw = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    let mut host = server.join().expect("host thread");

    let mut batch = Vec::new();
    batch.extend_from_slice(&5u16.to_be_bytes());
    batch.extend_from_slice(b"first");
    batch.extend_from_slice(&6u16.to_be_bytes());
    batch.extend_from_slice(b"second");
    raw.write_all(&batch).expect("write batch");

    assert_eq!(wait_for(&mut host).as_deref(), Some(&b"first"[..]));
    assert_eq!(wait_for(&mut host).as_deref(), Some(&b"second"[..]));
}

#[test]
fn send_never_blocks_on_a_peer_that_stopped_reading() {
    let port = common::free_port();
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("bind");
    let acceptor = std::thread::spawn(move || listener.accept().expect("accept").0);
    let mut client = TcpLink::join("127.0.0.1", port).expect("join");
    let _peer = acceptor.join().expect("accept thread");

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let payload = vec![0u8; 60_000];
        for _ in 0..300 {
            client.send(NETPACKET_RELIABLE, &payload);
        }
        let _ = tx.send(());
    });

    assert!(
        rx.recv_timeout(Duration::from_secs(2)).is_ok(),
        "send blocked on a peer that stopped reading"
    );
}

#[test]
fn wrap_disables_nagle_on_both_sockets() {
    let port = common::free_port();
    let server = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
    std::thread::sleep(Duration::from_millis(150));
    let client = TcpLink::join("127.0.0.1", port).expect("join");
    let host = server.join().expect("host thread");

    assert!(
        host.nodelay().expect("nodelay"),
        "the host socket must disable Nagle"
    );
    assert!(
        client.nodelay().expect("nodelay"),
        "the joiner socket must disable Nagle"
    );
}

#[test]
fn host_binds_the_address_it_is_given_not_every_interface() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let kind = TcpLink::host("203.0.113.1", 0).err().map(|e| e.kind());
        let _ = tx.send(kind);
    });
    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(Some(kind)) => assert_eq!(kind, std::io::ErrorKind::AddrNotAvailable),
        Ok(None) => panic!("must not silently bind 0.0.0.0"),
        Err(_) => panic!(
            "host() did not return within 2s -- a bind-address regression blocks forever in \
             accept() instead of failing to bind, which is exactly what this test exists to \
             catch without hanging the suite to do it"
        ),
    }
}

fn wait_for(link: &mut TcpLink) -> Option<Vec<u8>> {
    for _ in 0..200 {
        if let Some(p) = link.try_recv() {
            return Some(p);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    None
}

#[test]
fn a_live_session_refuses_every_time_jump() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.begin_link(0);

        a.apply(Action::RewindStart);
        assert!(
            a.refusal_active(a.now()),
            "a refused rewind must shake, not vanish silently"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.apply(Action::SaveState);
        a.begin_link(0);

        a.apply(Action::LoadState);
        assert!(
            a.refusal_active(a.now()),
            "a refused load must shake, not vanish silently"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
        r.push(&[0u8; 64], b"png", "2026-08-09_00-00-00").unwrap();
        let mut a = app_playing_in(d.path(), "Emerald");
        a.apply(Action::Polaroids);
        a.begin_link(0);

        a.apply(Action::GbaDown(Btn::A));
        assert!(
            a.refusal_active(a.now()),
            "picking a state in the switcher must be refused during a session"
        );
        assert!(
            matches!(a.phase(), Phase::Polaroids { .. }),
            "a refused pick must not also close the switcher"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
        r.push(&[7u8; 64], b"png", "2026-08-09_00-00-00").unwrap();
        let (snapshot, loaded) = StubSnapshot::pair();
        let mut a = app_playing_with(d.path(), "Emerald", snapshot);

        a.apply(Action::Polaroids);
        a.apply(Action::GbaDown(Btn::A));
        assert!(a.undo_available(a.now()), "the load did not offer an undo");
        *loaded.lock().unwrap() = None;

        a.begin_link(0);
        a.undo(a.now());

        assert!(
            a.refusal_active(a.now()),
            "undoing a load must be refused during a session, the same hazard load_file guards"
        );
        assert!(
            loaded.lock().unwrap().is_none(),
            "the core must not have been moved to the prior state"
        );
        assert!(
            a.undo_available(a.now()),
            "a refused undo must not consume the offer"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
        r.push(&[0u8; 64], b"png", "2026-08-09_00-00-00").unwrap();
        let mut a = app_playing_in(d.path(), "Emerald");
        a.begin_link(0);

        a.apply(Action::Polaroids);
        assert!(
            matches!(a.phase(), Phase::Playing { .. }),
            "opening the switcher pauses the core, which a session forbids"
        );
        assert!(
            a.refusal_active(a.now()),
            "a refused switcher open must shake"
        );
    }
}

#[test]
fn ejecting_or_powering_off_ends_the_session() {
    {
        let d = tmp_root_with_carts(&["Emerald", "Ruby"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.begin_link(0);
        assert!(a.link_active());

        a.apply(Action::Eject);
        assert!(
            !a.link_active(),
            "an ejected cart must not leave a phantom session behind"
        );
        assert!(a.may_rewind());
        assert!(a.may_load_state());
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.begin_link(0);

        a.apply(Action::PowerHold);
        assert!(!a.link_active(), "the link outlived the shutdown");
        assert!(a.powering_off(), "the hold did not power off");
    }
}

fn step(s: &mut Session, now: &mut Millis, ev: Option<RawEvent>) {
    *now += 16;
    s.feed(ev, *now);
    s.update(1.0 / 60.0);
}

fn wait_until(cond: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if cond() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_lid_close_or_flat_battery_ends_the_link_on_the_emulator_thread() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        write_slot_state(
            d.path(),
            &SlotState {
                cart: Some("Emerald".into()),
                clock_set: true,
                ..Default::default()
            },
        )
        .expect("write slot.state");
        let mut s = Session::boot(d.path().to_path_buf());
        let mut now: Millis = 0;

        let deadline = Instant::now() + Duration::from_secs(10);
        while !matches!(s.app().phase(), Phase::Playing { .. }) {
            assert!(Instant::now() < deadline, "the cart never seated");
            step(&mut s, &mut now, None);
            std::thread::sleep(Duration::from_millis(1));
        }

        s.emu()
            .expect("a cart is seated, a core must be running")
            .begin_link(0, Box::new(LoopbackLink::default()));
        assert!(
            wait_until(|| s.emu().is_some_and(|e| e.net().is_active())),
            "begin_link never took"
        );
        s.app_mut().begin_link(0);
        assert!(s.app().link_active());

        step(&mut s, &mut now, Some(RawEvent::Down(Btn::Lid)));
        assert!(
            !s.app().link_active(),
            "the app's own bookkeeping should have ended"
        );
        assert!(
            wait_until(|| s.emu().is_some_and(|e| !e.net().is_active())),
            "ending a session at the App level must reach the emulator thread too"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        write_slot_state(
            d.path(),
            &SlotState {
                cart: Some("Emerald".into()),
                clock_set: true,
                ..Default::default()
            },
        )
        .expect("write slot.state");
        let mut s = Session::boot(d.path().to_path_buf());
        let mut now: Millis = 0;

        let deadline = Instant::now() + Duration::from_secs(10);
        while !matches!(s.app().phase(), Phase::Playing { .. }) {
            assert!(Instant::now() < deadline, "the cart never seated");
            step(&mut s, &mut now, None);
            std::thread::sleep(Duration::from_millis(1));
        }

        s.emu()
            .expect("a cart is seated, a core must be running")
            .begin_link(0, Box::new(LoopbackLink::default()));
        assert!(
            wait_until(|| s.emu().is_some_and(|e| e.net().is_active())),
            "begin_link never took"
        );
        s.app_mut().begin_link(0);
        assert!(s.app().link_active());

        let (power, _) = panel_with_battery(d.path(), Duration::from_secs(300), 1, 3);
        s.app_mut().set_power(power);
        step(&mut s, &mut now, None);

        assert!(
            !s.app().link_active(),
            "a critical battery reading must end a live session"
        );
        assert!(
            wait_until(|| s.emu().is_some_and(|e| !e.net().is_active())),
            "ending a session from inside `update` must reach the emulator thread too"
        );
    }
}

#[test]
fn a_live_session_refuses_fast_forward() {
    let d = tmp_root_with_carts(&["Emerald"]);
    write_slot_state(
        d.path(),
        &SlotState {
            cart: Some("Emerald".into()),
            clock_set: true,
            ..Default::default()
        },
    )
    .expect("write slot.state");
    let mut s = Session::boot(d.path().to_path_buf());
    let mut now: Millis = 0;

    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        step(&mut s, &mut now, None);
        std::thread::sleep(Duration::from_millis(1));
    }

    s.app_mut().begin_link(0);
    step(&mut s, &mut now, Some(RawEvent::Down(Btn::R2)));
    for _ in 0..5 {
        step(&mut s, &mut now, None);
    }

    assert!(
        wait_until(|| s.emu().is_some_and(|e| e.observed_speed() == Speed::Normal)),
        "fast forward must be refused while a session is live"
    );
}

#[test]
fn the_link_screen_over_a_session_leaves_the_core_running() {
    let d = tmp_root_with_carts(&["Emerald"]);
    write_slot_state(
        d.path(),
        &SlotState {
            cart: Some("Emerald".into()),
            clock_set: true,
            ..Default::default()
        },
    )
    .expect("write slot.state");
    let mut s = Session::boot(d.path().to_path_buf());
    let mut now: Millis = 0;

    let deadline = Instant::now() + Duration::from_secs(10);
    while !matches!(s.app().phase(), Phase::Playing { .. }) {
        assert!(Instant::now() < deadline, "the cart never seated");
        step(&mut s, &mut now, None);
        std::thread::sleep(Duration::from_millis(1));
    }

    s.app_mut().begin_link(0);
    s.app_mut().apply(Action::GameMenu);
    assert!(s.app().game_menu_open(), "the screen never opened");
    for _ in 0..5 {
        step(&mut s, &mut now, None);
    }

    assert!(
        wait_until(|| s.emu().is_some_and(|e| e.observed_speed() == Speed::Normal)),
        "the screen paused a session that cannot survive being paused"
    );
    assert!(
        s.app().link_active(),
        "opening the screen ended the session"
    );

    step(&mut s, &mut now, Some(RawEvent::Down(Btn::A)));
    for _ in 0..3 {
        step(&mut s, &mut now, None);
    }
    assert!(
        s.emu().is_some_and(|e| e.input().0 == 0),
        "a press reached the game from under an open menu"
    );
}

#[test]
fn waiting_for_a_peer_ends_on_its_bound_or_a_cancel() {
    {
        let cancel = Cancel::new();
        let started = Instant::now();
        let Err(err) = TcpLink::host_until("127.0.0.1", 0, Duration::from_millis(300), &cancel)
        else {
            panic!("nobody connected, so this must not succeed");
        };
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "waited past its bound"
        );
    }
    {
        let cancel = Cancel::new();
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            flag.cancel();
        });
        let started = Instant::now();
        let Err(err) = TcpLink::host_until("127.0.0.1", 0, Duration::from_secs(60), &cancel) else {
            panic!("cancelled, so this must not succeed");
        };
        assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "cancel did not take effect"
        );
    }
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);

        let cancel = Cancel::new();
        let started = Instant::now();
        let Err(e) = TcpLink::join_until("127.0.0.1", port, Duration::from_millis(300), &cancel)
        else {
            panic!("connected to a host that does not exist");
        };
        assert_eq!(
            e.kind(),
            std::io::ErrorKind::TimedOut,
            "a host that never came is `nobody arrived`, not a peer that vanished"
        );
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "waited past its bound"
        );
    }
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);

        let cancel = Cancel::new();
        let flag = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            flag.cancel();
        });
        let started = Instant::now();
        let Err(e) = TcpLink::join_until("127.0.0.1", port, Duration::from_secs(60), &cancel)
        else {
            panic!("cancelled, so this must not succeed");
        };
        assert_eq!(e.kind(), std::io::ErrorKind::Interrupted);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the bound was a minute; cancellation is what ended this"
        );
    }
}

#[test]
fn a_joiner_waits_for_a_host_that_is_not_listening_yet() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let cancel = Cancel::new();
    let started = Instant::now();
    let host = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        TcpLink::host("127.0.0.1", port)
    });

    let mut joiner = TcpLink::join_until("127.0.0.1", port, Duration::from_secs(10), &cancel)
        .expect("the joiner must wait for a host that is merely late");
    let mut hosted = host.join().unwrap().expect("host bound");
    assert!(
        started.elapsed() >= Duration::from_millis(400),
        "connected before the host existed, so this proves nothing"
    );

    joiner.send(0, b"up");
    assert_eq!(wait_for(&mut hosted), Some(b"up".to_vec()));
    hosted.send(0, b"down");
    assert_eq!(wait_for(&mut joiner), Some(b"down".to_vec()));
}

#[test]
fn control_frames_neither_forge_an_ending_nor_shift_the_stream() {
    {
        let port = common::free_port();
        let server = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
        std::thread::sleep(Duration::from_millis(150));
        let mut raw = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        let mut host = server.join().expect("host thread");

        let mut batch = Vec::new();
        batch.extend_from_slice(&0u16.to_be_bytes());
        batch.extend_from_slice(&1u16.to_be_bytes());
        batch.push(0x7f);
        batch.extend_from_slice(&5u16.to_be_bytes());
        batch.extend_from_slice(b"after");
        raw.write_all(&batch).expect("write");

        let got = wait_for(&mut host);
        assert_eq!(
            got.as_deref(),
            Some(&b"after"[..]),
            "the packet behind an unknown control frame was lost or misread"
        );
        assert!(
            !host.peer_ended(),
            "an opcode this build does not know ended the session anyway"
        );
    }
    {
        let port = common::free_port();
        let server = std::thread::spawn(move || TcpLink::host("127.0.0.1", port).expect("host"));
        std::thread::sleep(Duration::from_millis(150));
        let mut client = TcpLink::join("127.0.0.1", port).expect("join");
        let mut host = server.join().expect("host thread");

        host.send(NETPACKET_RELIABLE, b"");
        host.send(NETPACKET_RELIABLE, b"real");

        let got = wait_for(&mut client);
        assert_eq!(
            got.as_deref(),
            Some(&b"real"[..]),
            "an empty packet was framed and arrived as one"
        );
        assert!(
            !client.peer_ended(),
            "an empty packet forged a control frame and ended the session"
        );
    }
}
