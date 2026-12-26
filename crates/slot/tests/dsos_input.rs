use std::fs;
use std::path::Path;

use slot::input::evdev::{Ev, Hat, Keymap, EV_ABS, EV_KEY};
use slot_input::{Btn, RawEvent};

fn key(code: u16, value: i32) -> Ev {
    Ev {
        kind: EV_KEY,
        code,
        value,
    }
}

fn abs(code: u16, value: i32) -> Ev {
    Ev {
        kind: EV_ABS,
        code,
        value,
    }
}

fn write(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn caps(codes: &[u16]) -> String {
    let top = codes
        .iter()
        .map(|c| usize::from(*c) / 64)
        .max()
        .unwrap_or(0);
    let mut words = vec![0u64; top + 1];
    for c in codes {
        words[usize::from(*c) / 64] |= 1 << (c % 64);
    }
    words
        .iter()
        .rev()
        .map(|w| format!("{w:x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_release_file_decides_which_keymap_runs() {
    {
        let d = tempfile::tempdir().unwrap();
        let release = d.path().join("baseos-release");
        write(
            &release,
            "BASEOS_TARGET=rgdsplus\nBASEOS_PLATFORM=rk3568\nIS_DSOS=1\n",
        );
        assert_eq!(Keymap::of_release(None, &release), Keymap::DsOs);
    }
    {
        let d = tempfile::tempdir().unwrap();
        let release = d.path().join("baseos-release");
        write(&release, "BASEOS_TARGET=rgsp\nBASEOS_PLATFORM=h700\n");
        assert_eq!(Keymap::of_release(None, &release), Keymap::BaseOs);
        assert_eq!(
            Keymap::of_release(None, &d.path().join("missing")),
            Keymap::BaseOs
        );
    }
    {
        let d = tempfile::tempdir().unwrap();
        let release = d.path().join("baseos-release");
        write(&release, "IS_DSOS=1\n");
        assert_eq!(
            Keymap::of_release(Some("0".into()), &release),
            Keymap::BaseOs
        );
    }
}

#[test]
fn the_ds_plus_buttons_map_by_the_codes_it_sends() {
    let expected = [
        (0x131, Btn::A),
        (0x130, Btn::B),
        (0x133, Btn::X),
        (0x134, Btn::Y),
        (0x136, Btn::L1),
        (0x137, Btn::R1),
        (0x138, Btn::L2),
        (0x139, Btn::R2),
        (0x13a, Btn::Select),
        (0x13b, Btn::Start),
        (0x135, Btn::Menu),
        (0x13c, Btn::Logo),
        (115, Btn::VolUp),
        (114, Btn::VolDown),
        (116, Btn::Power),
    ];
    for (code, want) in expected {
        assert_eq!(Keymap::DsOs.btn(code), Some(want), "code {code:#x}");
    }
}

#[test]
fn the_ds_plus_directions_never_stick_or_cross() {
    {
        let mut hat = Hat::new(Keymap::DsOs);
        for (code, dir) in [
            (0x220, Btn::Up),
            (0x221, Btn::Down),
            (0x222, Btn::Left),
            (0x223, Btn::Right),
        ] {
            assert!(hat.takes(key(code, 1)), "{dir:?}");
            assert_eq!(hat.feed(key(code, 1)), vec![RawEvent::Down(dir)]);
            assert_eq!(hat.feed(key(code, 0)), vec![RawEvent::Up(dir)]);
        }
    }
    {
        let mut hat = Hat::new(Keymap::DsOs);
        assert_eq!(hat.feed(key(0x222, 1)), vec![RawEvent::Down(Btn::Left)]);
        assert_eq!(
            hat.feed(key(0x223, 1)),
            vec![RawEvent::Up(Btn::Left), RawEvent::Down(Btn::Right)]
        );
        assert!(hat.feed(key(0x222, 0)).is_empty());
        assert_eq!(hat.feed(key(0x223, 0)), vec![RawEvent::Up(Btn::Right)]);
    }
    {
        let mut hat = Hat::new(Keymap::DsOs);
        hat.steer_with_stick(true);
        assert!(hat.feed(abs(0x01, -800)).is_empty());
        assert_eq!(hat.feed(abs(0x01, -1000)), vec![RawEvent::Down(Btn::Up)]);
        assert_eq!(hat.feed(abs(0x01, 0)), vec![RawEvent::Up(Btn::Up)]);
        assert_eq!(hat.feed(abs(0x00, 1800)), vec![RawEvent::Down(Btn::Right)]);
    }
    {
        let mut hat = Hat::new(Keymap::DsOs);
        hat.steer_with_stick(true);
        assert_eq!(hat.feed(key(0x220, 1)), vec![RawEvent::Down(Btn::Up)]);
        assert!(hat.feed(abs(0x01, -1800)).is_empty());
        assert!(hat.feed(abs(0x01, 0)).is_empty());
        assert_eq!(hat.feed(key(0x220, 0)), vec![RawEvent::Up(Btn::Up)]);
    }
}

#[test]
fn the_back_button_node_is_opened_and_touch_is_not() {
    let d = tempfile::tempdir().unwrap();
    let (dev, sys) = (d.path().join("dev/input"), d.path().join("sys/class/input"));
    let nodes = [
        ("event0", "adc-keys-back", caps(&[0x135])),
        ("event1", "Goodix Capacitive TouchScreen", caps(&[0x14a])),
        ("event2", "retrogame_joypad", caps(&[0x130, 0x131, 0x220])),
    ];
    for (node, name, keys) in &nodes {
        write(&dev.join(node), "");
        write(&sys.join(node).join("device/name"), &format!("{name}\n"));
        write(
            &sys.join(node).join("device/capabilities/key"),
            &format!("{keys}\n"),
        );
    }
    let picked: Vec<_> = Keymap::DsOs
        .pick_devices(&dev, &sys)
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    assert_eq!(picked, ["event0", "event2"]);
}
