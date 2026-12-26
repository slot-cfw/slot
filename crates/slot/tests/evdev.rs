use std::fs;
use std::path::Path;

use slot::input::evdev::{decode, Ev, Keymap, EVENT_BYTES};
use slot_input::{Btn, RawEvent};

fn to_raw(ev: Ev) -> Option<RawEvent> {
    Keymap::BaseOs.to_raw(ev)
}

fn pick_devices(dev: &Path, sys: &Path) -> Vec<std::path::PathBuf> {
    Keymap::BaseOs.pick_devices(dev, sys)
}

fn packet(kind: u16, code: u16, value: i32) -> [u8; EVENT_BYTES] {
    let mut b = [0x11u8; EVENT_BYTES];
    b[16] = kind as u8;
    b[17] = (kind >> 8) as u8;
    b[18] = code as u8;
    b[19] = (code >> 8) as u8;
    b[20..24].copy_from_slice(&value.to_le_bytes());
    b
}

const EV_KEY: u16 = 0x01;
const EV_SW: u16 = 0x05;
const CODE_R1: u16 = 0x135;
const KEY_VOLUMEUP: u16 = 115;
const SW_LID: u16 = 0x00;

#[test]
fn evdev_packets_decode_to_presses_and_the_lid() {
    {
        let down = decode(&packet(EV_KEY, CODE_R1, 1)).and_then(to_raw);
        assert_eq!(down, Some(RawEvent::Down(Btn::R1)));
        let up = decode(&packet(EV_KEY, CODE_R1, 0)).and_then(to_raw);
        assert_eq!(up, Some(RawEvent::Up(Btn::R1)));
        let vol = decode(&packet(EV_KEY, KEY_VOLUMEUP, 1)).and_then(to_raw);
        assert_eq!(vol, Some(RawEvent::Down(Btn::VolUp)));
    }
    {
        assert_eq!(decode(&packet(EV_KEY, CODE_R1, 2)).and_then(to_raw), None);
    }
    {
        let shut = decode(&packet(EV_SW, SW_LID, 1)).and_then(to_raw);
        assert_eq!(shut, Some(RawEvent::Down(Btn::Lid)));
        let open = decode(&packet(EV_SW, SW_LID, 0)).and_then(to_raw);
        assert_eq!(open, Some(RawEvent::Up(Btn::Lid)));
        assert_ne!(
            decode(&packet(EV_KEY, SW_LID, 1)).and_then(to_raw),
            Some(RawEvent::Down(Btn::Lid))
        );
    }
    {
        assert!(decode(&[0u8; EVENT_BYTES - 1]).is_none());
        assert!(decode(&[]).is_none());
    }
}

fn write(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

fn input_tree() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let (dev, sys) = (d.path().join("dev/input"), d.path().join("sys/class/input"));
    for node in ["event0", "event1", "event2", "mice"] {
        write(&dev.join(node), "");
    }
    write(&sys.join("event0/device/name"), "axp2202-pek\n");
    write(&sys.join("event0/device/capabilities/key"), "0\n");
    write(&sys.join("event1/device/name"), "gpio-keys\n");
    write(
        &sys.join("event1/device/capabilities/key"),
        "1000000000000 0 0 0 0\n",
    );
    write(&sys.join("event2/device/name"), "gpio-keys-lid\n");
    write(&sys.join("event2/device/capabilities/key"), "0\n");
    write(&sys.join("event2/device/capabilities/sw"), "1\n");
    d
}

#[test]
fn input_nodes_are_picked_by_capability() {
    {
        let d = input_tree();
        let picked = pick_devices(
            &d.path().join("dev/input"),
            &d.path().join("sys/class/input"),
        );
        let names: Vec<_> = picked
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["event1", "event2"]);
    }
    {
        let d = tempfile::tempdir().unwrap();
        let (dev, sys) = (d.path().join("dev/input"), d.path().join("sys/class/input"));
        write(&dev.join("event0"), "");
        write(&sys.join("event0/device/name"), "axp2202-pek\n");
        write(
            &sys.join("event0/device/capabilities/key"),
            "10000000000000 0\n",
        );
        assert_eq!(
            pick_devices(&dev, &sys).len(),
            1,
            "the power node was skipped"
        );
    }
}

#[test]
fn the_pad_is_polled_as_fast_as_the_kernel_tick_allows() {
    let d = input_tree();
    let sys = d.path().join("sys/class/input");
    write(&sys.join("event1/device/poll"), "20\n");
    write(&sys.join("event0/device/poll"), "20\n");
    let card = tempfile::tempdir().unwrap();
    let input = slot::input::DeviceInput::open_in(
        Keymap::BaseOs,
        &d.path().join("dev/input"),
        &sys,
        card.path(),
        false,
    );
    drop(input);
    let poll = |node: &str| std::fs::read_to_string(sys.join(node).join("device/poll")).unwrap();
    assert_eq!(
        poll("event1").trim(),
        "10",
        "the pad is still polled at 20 ms"
    );
    assert_eq!(
        poll("event0").trim(),
        "20",
        "a node slot does not read was changed"
    );
}

#[test]
fn the_pad_maps_by_the_codes_the_device_sends() {
    let expected = [
        (0x130, Btn::A),
        (0x131, Btn::B),
        (0x132, Btn::Y),
        (0x133, Btn::X),
        (0x134, Btn::L1),
        (0x135, Btn::R1),
        (0x136, Btn::Select),
        (0x137, Btn::Start),
        (0x138, Btn::Menu),
        (0x13a, Btn::L2),
        (0x13b, Btn::R2),
        (115, Btn::VolUp),
        (114, Btn::VolDown),
        (116, Btn::Power),
    ];
    for (code, want) in expected {
        assert_eq!(Keymap::BaseOs.btn(code), Some(want), "code {code:#x}");
    }
}

#[test]
fn a_hat_presses_each_way_and_releases_before_it_reverses() {
    {
        let mut hat = slot::input::evdev::Hat::default();
        let ev = |code, value| slot::input::evdev::Ev {
            kind: slot::input::evdev::EV_ABS,
            code,
            value,
        };
        assert_eq!(hat.feed(ev(0x11, -1)), vec![RawEvent::Down(Btn::Up)]);
        assert_eq!(hat.feed(ev(0x11, 0)), vec![RawEvent::Up(Btn::Up)]);
        assert_eq!(hat.feed(ev(0x11, 1)), vec![RawEvent::Down(Btn::Down)]);
        assert_eq!(hat.feed(ev(0x11, 0)), vec![RawEvent::Up(Btn::Down)]);
        assert_eq!(hat.feed(ev(0x10, -1)), vec![RawEvent::Down(Btn::Left)]);
        assert_eq!(hat.feed(ev(0x10, 0)), vec![RawEvent::Up(Btn::Left)]);
        assert_eq!(hat.feed(ev(0x10, 1)), vec![RawEvent::Down(Btn::Right)]);
        assert_eq!(hat.feed(ev(0x10, 0)), vec![RawEvent::Up(Btn::Right)]);
    }
    {
        let mut hat = slot::input::evdev::Hat::default();
        let ev = |code, value| slot::input::evdev::Ev {
            kind: slot::input::evdev::EV_ABS,
            code,
            value,
        };
        assert_eq!(hat.feed(ev(0x10, -1)), vec![RawEvent::Down(Btn::Left)]);
        assert_eq!(
            hat.feed(ev(0x10, 1)),
            vec![RawEvent::Up(Btn::Left), RawEvent::Down(Btn::Right)]
        );
        assert!(hat.feed(ev(0x10, 1)).is_empty());
    }
}

fn abs(code: u16, value: i32) -> slot::input::evdev::Ev {
    slot::input::evdev::Ev {
        kind: slot::input::evdev::EV_ABS,
        code,
        value,
    }
}

#[test]
fn the_left_stick_never_strands_or_drops_a_direction() {
    {
        let mut hat = slot::input::evdev::Hat::default();
        hat.steer_with_stick(true);
        assert!(hat.feed(abs(0x03, -1500)).is_empty());
        assert_eq!(hat.feed(abs(0x03, -3000)), vec![RawEvent::Down(Btn::Up)]);
        assert!(hat.feed(abs(0x03, -4000)).is_empty());
        assert_eq!(hat.feed(abs(0x03, 100)), vec![RawEvent::Up(Btn::Up)]);
        assert_eq!(hat.feed(abs(0x02, 4096)), vec![RawEvent::Down(Btn::Right)]);
        assert_eq!(
            hat.feed(abs(0x02, -4096)),
            vec![RawEvent::Up(Btn::Right), RawEvent::Down(Btn::Left)]
        );
    }
    {
        let mut hat = slot::input::evdev::Hat::default();
        hat.steer_with_stick(true);
        assert_eq!(hat.feed(abs(0x02, 4096)), vec![RawEvent::Down(Btn::Right)]);
        hat.steer_with_stick(false);
        assert_eq!(hat.feed(abs(0x02, 4000)), vec![RawEvent::Up(Btn::Right)]);
    }
    {
        let mut hat = slot::input::evdev::Hat::default();
        hat.steer_with_stick(true);
        assert_eq!(hat.feed(abs(0x11, -1)), vec![RawEvent::Down(Btn::Up)]);
        assert!(hat.feed(abs(0x03, -4096)).is_empty());
        assert!(hat.feed(abs(0x03, 0)).is_empty());
        assert_eq!(hat.feed(abs(0x11, 0)), vec![RawEvent::Up(Btn::Up)]);
    }
}
