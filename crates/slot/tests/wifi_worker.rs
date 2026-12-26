use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use slot::wifi::{Cmd, Fake, Wifi};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn home() -> Fake {
    Fake::new(
        vec![
            ("Cabin", -70, true),
            ("Home", -50, true),
            ("Cafe", -60, false),
        ],
        &[("Home", "password"), ("Cabin", "cabinpass")],
    )
}

fn secs(t: Instant, s: u64) -> Instant {
    t + Duration::from_secs(s)
}

fn join(ssid: &str, password: &str) -> Cmd {
    Cmd::Join {
        ssid: ssid.into(),
        password: password.into(),
        hidden: false,
    }
}

fn id_of(w: &Wifi, ssid: &str) -> u32 {
    w.snapshot()
        .saved
        .iter()
        .find(|n| n.ssid == ssid)
        .unwrap()
        .id
}

fn lines(log: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    log.lock().unwrap().clone()
}

fn settle(w: &mut Wifi, t: Instant, from: u64, to: u64) {
    for s in from..to {
        w.poll(secs(t, s));
    }
}

#[test]
fn a_manual_network_is_rejoined_by_name_after_a_forget_renumbers() {
    let _g = serial();
    let f = home();
    let log = f.log.clone();
    let mut w = Wifi::inline(Box::new(f));
    let t = Instant::now();
    w.send(Cmd::Hold);
    w.send(join("Home", "password"));
    w.send(join("Cabin", "cabinpass"));
    w.poll(t);
    let cabin = id_of(&w, "Cabin");
    w.send(Cmd::AutoJoin {
        id: cabin,
        on: false,
    });
    w.send(Cmd::Connect(cabin));
    settle(&mut w, t, 1, 4);
    let home = id_of(&w, "Home");
    w.send(Cmd::Forget(home));
    w.poll(secs(t, 4));
    w.send(Cmd::Release);
    w.poll(secs(t, 5));
    log.lock().unwrap().clear();
    w.send(Cmd::Hold);
    w.poll(secs(t, 6));
    let now = id_of(&w, "Cabin");
    assert_ne!(now, cabin);
    assert_eq!(
        lines(&log).iter().rev().find(|x| x.starts_with("connect")),
        Some(&format!("connect {now}"))
    );
}

#[test]
fn wait_online_waits_for_a_hold_still_in_flight() {
    let _g = serial();
    let mut w = Wifi::spawn(Box::new(home()));
    w.send(Cmd::Hold);
    w.send(join("Home", "password"));
    let r = slot::wifi::wait_online(Duration::from_secs(5));
    assert!(r.is_ok(), "{r:?}");
    w.send(Cmd::Release);
}
