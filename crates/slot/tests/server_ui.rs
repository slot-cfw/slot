mod common;

use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot::server::{Responder, ServerNet, ServerPaper};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, Platform, Recent, SlotState};
use slot_ui::QuickRow;
use tempfile::TempDir;

fn lan() -> Option<Ipv4Addr> {
    Some(Ipv4Addr::LOCALHOST)
}

fn no_mdns(_: Ipv4Addr) -> Option<Responder> {
    None
}

fn net(ports: &[u16]) -> ServerNet {
    ServerNet {
        ip: lan,
        ports: ports.to_vec(),
        responder: no_mdns,
    }
}

fn free_port() -> u16 {
    TcpListener::bind(("0.0.0.0", 0))
        .and_then(|l| l.local_addr())
        .unwrap()
        .port()
}

fn answers(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok()
}

fn on_shelf() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf));
    common::connect(&mut a);
    (d, a)
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn open(a: &mut App) {
    a.apply(Action::QuickMenu);
    for _ in 0..QuickRow::Network.position(&a.hidden_rows()) {
        press(a, Btn::Down);
    }
    press(a, Btn::A);
    for _ in 0..QuickRow::Server.position(&a.hidden_rows()) {
        press(a, Btn::Down);
    }
    assert!(matches!(
        a.phase(),
        Phase::QuickMenu {
            row: QuickRow::Server
        }
    ));
    press(a, Btn::A);
    assert!(a.server_open());
}

fn until(a: &mut App, mut done: impl FnMut(&mut App) -> bool) {
    let by = Instant::now() + Duration::from_secs(10);
    while !done(a) {
        assert!(Instant::now() < by, "timed out");
        let t = a.now();
        a.tick_ms(t + 16);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn paper(a: &mut App) -> ServerPaper {
    until(a, |a| a.server_paper().is_some());
    a.server_paper().unwrap().clone()
}

#[test]
fn b_stops_the_server() {
    let (_d, mut a) = on_shelf();
    let port = free_port();
    a.set_server_net(net(&[port]));
    open(&mut a);
    paper(&mut a);
    assert!(answers(port));
    press(&mut a, Btn::B);
    until(&mut a, |a| !a.server_open());
    assert!(!answers(port));
    assert!(matches!(
        a.phase(),
        Phase::QuickMenu {
            row: QuickRow::Server
        }
    ));
}

#[test]
fn close_reloads_favorites_and_collections_edited_by_the_server() {
    {
        let (d, mut a) = on_shelf();
        a.set_server_net(net(&[free_port()]));
        open(&mut a);
        paper(&mut a);
        let mut disk = slot_store::read_slot_state(d.path());
        disk.favorites = vec![Recent {
            platform: Platform::Gba,
            stem: "Fusion".into(),
        }];
        write_slot_state(d.path(), &disk).unwrap();
        press(&mut a, Btn::B);
        until(&mut a, |a| !a.server_open());
        a.flush_state();
        let after = slot_store::read_slot_state(d.path());
        assert_eq!(after.favorites.len(), 1);
        assert!(a.is_favorite(Platform::Gba, "Fusion"));
    }
    {
        let (d, mut a) = on_shelf();
        let cols = d.path().join("Collections");
        std::fs::create_dir_all(&cols).unwrap();
        std::fs::write(cols.join("Puzzlers.txt"), "gba/Emerald\n").unwrap();
        a.set_server_net(net(&[free_port()]));
        open(&mut a);
        paper(&mut a);
        std::fs::write(cols.join("Puzzlers.txt"), "gba/Fusion\n").unwrap();
        std::fs::write(cols.join("Arcade.txt"), "gba/Emerald\n").unwrap();
        press(&mut a, Btn::B);
        until(&mut a, |a| !a.server_open());
        assert_eq!(a.collection_names(), ["Arcade", "Puzzlers"]);
    }
}

#[test]
fn nothing_overwrites_the_servers_edits_during_a_session() {
    let (d, mut a) = on_shelf();
    a.set_server_net(net(&[free_port()]));
    open(&mut a);
    paper(&mut a);
    let mut disk = slot_store::read_slot_state(d.path());
    disk.favorites = vec![Recent {
        platform: Platform::Gba,
        stem: "Fusion".into(),
    }];
    write_slot_state(d.path(), &disk).unwrap();
    a.set_wifi_off(true);
    a.flush_state();
    assert_eq!(slot_store::read_slot_state(d.path()).favorites.len(), 1);
}

#[test]
fn screen_blocks_game_launch() {
    let (_d, mut a) = on_shelf();
    a.set_server_net(net(&[free_port()]));
    open(&mut a);
    paper(&mut a);
    for action in [
        Action::Insert,
        Action::Eject,
        Action::QuickMenu,
        Action::GbaDown(Btn::A),
        Action::GbaDown(Btn::Start),
        Action::SelectTap,
    ] {
        a.apply(action);
        assert!(a.server_open());
        assert!(matches!(
            a.phase(),
            Phase::QuickMenu {
                row: QuickRow::Server
            }
        ));
    }
}

#[test]
fn closing_the_lid_stops_the_server() {
    let (_d, mut a) = on_shelf();
    let port = free_port();
    a.set_server_net(net(&[port]));
    open(&mut a);
    paper(&mut a);
    a.apply(Action::LidClose);
    until(&mut a, |a| !a.server_open());
    assert!(!answers(port));
}

fn power_goes_down_after_the_server(mut a: App, d: TempDir, port: u16) {
    let mut disk = slot_store::read_slot_state(d.path());
    disk.favorites = vec![Recent {
        platform: Platform::Gba,
        stem: "Fusion".into(),
    }];
    write_slot_state(d.path(), &disk).unwrap();
    until(&mut a, |a| a.ready_to_power_off());
    assert!(!a.server_open());
    assert!(!answers(port));
    a.flush_state();
    assert_eq!(slot_store::read_slot_state(d.path()).favorites.len(), 1);
    assert!(a.is_favorite(Platform::Gba, "Fusion"));
}

#[test]
fn power_waits_for_the_server_to_stop() {
    {
        let (d, mut a) = on_shelf();
        let port = free_port();
        a.set_server_net(net(&[port]));
        open(&mut a);
        paper(&mut a);
        a.apply(Action::PowerHold);
        power_goes_down_after_the_server(a, d, port);
    }
    {
        let (d, mut a) = on_shelf();
        let port = free_port();
        a.set_server_net(net(&[port]));
        open(&mut a);
        paper(&mut a);
        a.on_battery(slot_power::Battery {
            percent: 1,
            charge: slot_power::Charge::Discharging,
        });
        power_goes_down_after_the_server(a, d, port);
    }
}
