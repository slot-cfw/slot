use std::fs;
use std::path::{Path, PathBuf};

use slot_power::{rumble_node, Charge, DevicePlatform, Platform};
use tempfile::TempDir;

fn sysfs_with(max_brightness: &str, capacity: &str, status: Option<&str>) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    let bl = d.path().join("class/backlight/backlight-lcd0");
    fs::create_dir_all(&bl).unwrap();
    fs::write(bl.join("max_brightness"), format!("{max_brightness}\n")).unwrap();
    fs::write(bl.join("brightness"), "5\n").unwrap();
    let supply = d.path().join("class/power_supply");
    fs::create_dir_all(supply.join("axp2202-usb")).unwrap();
    fs::write(supply.join("axp2202-usb/type"), "USB\n").unwrap();
    fs::create_dir_all(supply.join("axp2202-battery")).unwrap();
    fs::write(supply.join("axp2202-battery/type"), "Battery\n").unwrap();
    fs::write(
        supply.join("axp2202-battery/capacity"),
        format!("{capacity}\n"),
    )
    .unwrap();
    if let Some(s) = status {
        fs::write(supply.join("axp2202-battery/status"), format!("{s}\n")).unwrap();
    }
    d
}

fn sysfs(max_brightness: &str, capacity: &str) -> TempDir {
    sysfs_with(max_brightness, capacity, Some("Discharging"))
}

fn charge_of(status: Option<&str>) -> Charge {
    platform(&sysfs_with("255", "87", status)).charge()
}

fn brightness(d: &TempDir) -> u32 {
    let text = fs::read_to_string(
        d.path()
            .join("class/backlight/backlight-lcd0")
            .join("brightness"),
    )
    .unwrap();
    text.trim().parse().unwrap()
}

fn platform(d: &TempDir) -> DevicePlatform {
    DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"))
        .with_sound_cards(d.path().join("asound/cards"))
}

#[test]
fn every_brightness_step_lights_the_panel() {
    {
        let d = sysfs("255", "87");
        let mut p = platform(&d);
        p.set_backlight(1);
        assert_eq!(brightness(&d), 8);
    }
    {
        let d = sysfs("255", "87");
        let mut p = platform(&d);
        let mut last = 0;
        for step in 1..=10 {
            p.set_backlight(step);
            let now = brightness(&d);
            assert!(now > last, "step {step} wrote {now}, not above {last}");
            last = now;
        }
    }
    {
        let d = sysfs("10", "87");
        let mut p = platform(&d);
        p.set_backlight(1);
        assert_eq!(brightness(&d), 1);
        p.set_backlight(10);
        assert_eq!(brightness(&d), 10);
    }
}

#[test]
fn the_battery_reading_is_real_or_absent() {
    {
        let d = sysfs("255", "87");
        assert_eq!(platform(&d).battery().map(|b| b.percent), Some(87));
    }
    {
        let d = sysfs("255", "not a number");
        assert!(platform(&d).battery().is_none());
    }
    {
        let d = tempfile::tempdir().unwrap();
        let mut p = platform(&d);
        p.set_backlight(9);
        assert!(p.battery().is_none());
    }
}

#[test]
fn charge_states_come_from_the_kernels_own_words() {
    {
        assert_eq!(charge_of(Some("Charging")), Charge::Charging);
        assert_eq!(charge_of(Some("Discharging")), Charge::Discharging);
        assert_eq!(charge_of(Some("Full")), Charge::Full);
    }
    {
        assert_eq!(charge_of(Some("Not charging")), Charge::Unknown);
        assert_eq!(charge_of(Some("Unknown")), Charge::Unknown);
        assert_eq!(charge_of(Some("")), Charge::Unknown);
        assert_eq!(charge_of(None), Charge::Unknown);
    }
}

fn dispdbg_tree() -> TempDir {
    let d = tempfile::tempdir().unwrap();
    let dbg = d.path().join("kernel/debug/dispdbg");
    fs::create_dir_all(&dbg).unwrap();
    for f in ["name", "command", "param", "start"] {
        fs::write(dbg.join(f), "").unwrap();
    }
    d
}

fn dispdbg(d: &TempDir, file: &str) -> String {
    fs::read_to_string(d.path().join("kernel/debug/dispdbg").join(file))
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn a_tree_with_no_backlight_class_drives_the_panel_through_dispdbg() {
    let d = dispdbg_tree();
    let mut p = DevicePlatform::probe(d.path(), PathBuf::from("/mnt/sdcard"));
    p.set_backlight(10);
    assert_eq!(dispdbg(&d, "name"), "lcd0");
    assert_eq!(dispdbg(&d, "command"), "setbl");
    assert_eq!(
        dispdbg(&d, "param"),
        "255",
        "top step is not full brightness"
    );
    assert_eq!(dispdbg(&d, "start"), "1", "the write was never committed");
    p.set_backlight(0);
    assert_eq!(dispdbg(&d, "param"), "0", "step zero has to be dark");
}

#[test]
fn the_motor_is_found_by_capability_rather_than_by_position() {
    let d = tempfile::tempdir().unwrap();
    for (node, ff) in [("event0", "0"), ("event1", "107030000 0"), ("event2", "0")] {
        let caps = d
            .path()
            .join("class/input")
            .join(node)
            .join("device/capabilities");
        fs::create_dir_all(&caps).unwrap();
        fs::write(caps.join("ff"), format!("{ff}\n")).unwrap();
    }
    assert_eq!(rumble_node(d.path()).as_deref(), Some("event1"));
}

fn with_jack(d: &TempDir, level: &str) {
    let dir = d.path().join("kernel/debug");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("gpio"),
        format!(
            "gpiochip0: GPIOs 0-31, parent: platform/pio, pio:\n gpio-259 (                    |Headphone detection ) in  {level}    \n gpio-260 (                    |usb_id_det          ) in  lo    \n"
        ),
    )
    .unwrap();
}

#[test]
fn headphones_are_the_jack_or_a_usb_dac() {
    {
        let d = sysfs("255", "87");
        assert!(!platform(&d).headphones(), "no gpio file reads as speaker");
        with_jack(&d, "hi");
        assert!(platform(&d).headphones());
        with_jack(&d, "lo");
        assert!(!platform(&d).headphones());
    }
    {
        let d = sysfs("255", "87");
        with_jack(&d, "lo");
        let cards = d.path().join("asound/cards");
        fs::create_dir_all(cards.parent().unwrap()).unwrap();
        fs::write(&cards, ONBOARD_CARDS).unwrap();
        assert!(!platform(&d).headphones());
        fs::write(&cards, USB_DAC_CARDS).unwrap();
        assert!(platform(&d).headphones());
    }
}

const ONBOARD_CARDS: &str =
    " 0 [audiocodec     ]: audiocodec - audiocodec\n                      audiocodec\n";

const USB_DAC_CARDS: &str = " 0 [audiocodec     ]: audiocodec - audiocodec\n                      audiocodec\n 1 [D700           ]: USB-Audio - BTD 700\n                      Sennheiser BTD 700 at usb-sunxi-ehci-1, full speed\n";

const MOUNTS: &str = "\
/dev/mmcblk0p5 / ext4 rw,noatime 0 0
/dev/mmcblk0p7 /mnt/sdcard vfat ro,noatime,fmask=0022,errors=remount-ro 0 0
tmpfs /mnt/sdcard/System/slot tmpfs rw,relatime 0 0
/dev/mmcblk1p1 /mnt/other exfat rw,noatime,errors=remount-ro 0 0
";

#[test]
fn a_read_only_card_is_judged_by_its_own_mount() {
    {
        assert!(slot_power::read_only_in(MOUNTS, Path::new("/mnt/sdcard")));
    }
    {
        assert!(!slot_power::read_only_in(MOUNTS, Path::new("/mnt/other")));
        assert!(!slot_power::read_only_in(
            MOUNTS,
            Path::new("/mnt/sdcard/System/slot")
        ));
    }
    {
        let m = "/dev/x /mnt/card vfat rw,errors=remount-ro 0 0\n";
        assert!(!slot_power::read_only_in(m, Path::new("/mnt/card")));
    }
}

#[test]
fn a_repair_targets_only_the_cards_own_partition() {
    {
        let m = slot_power::card_mount_in(MOUNTS, Path::new("/mnt/sdcard")).unwrap();
        assert_eq!(m.device, "/dev/mmcblk0p7");
        assert_eq!(m.point, Path::new("/mnt/sdcard"));
        assert_eq!(m.fs, "vfat");
        let other = slot_power::card_mount_in(MOUNTS, Path::new("/mnt/other/Saves")).unwrap();
        assert_eq!(other.device, "/dev/mmcblk1p1");
        assert_eq!(other.point, Path::new("/mnt/other"));
        assert_eq!(other.fs, "exfat");
    }
    {
        assert!(slot_power::card_mount_in(MOUNTS, Path::new("/mnt/sdcard/System/slot")).is_none());
    }
}

#[test]
fn the_repair_is_staged_off_the_card() {
    let card = tempfile::tempdir().unwrap();
    let stage = tempfile::tempdir().unwrap();
    let system = card.path().join("System");
    fs::create_dir_all(&system).unwrap();
    fs::write(system.join("repair.sh"), "#!/bin/sh\n").unwrap();
    fs::write(system.join("fsck.exfat"), "elf").unwrap();
    let script = slot_power::stage_repair(card.path(), stage.path()).unwrap();
    assert_eq!(script, stage.path().join("repair.sh"));
    assert_eq!(fs::read_to_string(&script).unwrap(), "#!/bin/sh\n");
    assert_eq!(
        fs::read_to_string(stage.path().join("fsck.exfat")).unwrap(),
        "elf"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(stage.path().join("fsck.exfat"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(
            mode & 0o111,
            0,
            "fsck.exfat was staged without its execute bit"
        );
    }
}

#[test]
fn the_repair_result_is_read_once() {
    use slot_power::RepairResult;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("slot-repair.result");
    assert_eq!(slot_power::take_repair_result(&file), None);
    for (text, want) in [
        ("repaired\n", RepairResult::Repaired),
        ("clean\n", RepairResult::Clean),
        ("failed\n", RepairResult::Failed),
        ("busy\n", RepairResult::Failed),
        ("unsupported\n", RepairResult::Failed),
    ] {
        fs::write(&file, text).unwrap();
        assert_eq!(slot_power::take_repair_result(&file), Some(want), "{text}");
        assert!(!file.exists(), "{text} was left to be shown again");
    }
}

fn second_panel(d: &TempDir, max: &str) -> PathBuf {
    let bl = d.path().join("class/backlight/backlight-lcd1");
    fs::create_dir_all(&bl).unwrap();
    fs::write(bl.join("max_brightness"), format!("{max}\n")).unwrap();
    fs::write(bl.join("brightness"), "7\n").unwrap();
    bl.join("brightness")
}

fn read_value(file: &PathBuf) -> u32 {
    fs::read_to_string(file).unwrap().trim().parse().unwrap()
}

#[test]
fn closing_the_lid_darkens_both_screens() {
    let d = sysfs("1666", "87");
    let top = second_panel(&d, "1666");
    let mut p = platform(&d);
    p.set_backlight(0);
    assert_eq!(brightness(&d), 0);
    assert_eq!(read_value(&top), 0);
}

fn sleep_script(d: &TempDir, body: &str) -> PathBuf {
    let script = d.path().join("sleep.sh");
    fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = fs::metadata(&script).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    fs::set_permissions(&script, perms).unwrap();
    script
}

fn lines_after(file: &Path, want: usize) -> usize {
    for _ in 0..200 {
        let n = fs::read_to_string(file)
            .map(|t| t.lines().count())
            .unwrap_or(0);
        if n >= want {
            return n;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    fs::read_to_string(file)
        .map(|t| t.lines().count())
        .unwrap_or(0)
}

#[test]
fn a_sleep_still_running_is_not_started_again() {
    let d = sysfs("255", "87");
    let mark = d.path().join("slept");
    let script = sleep_script(&d, &format!("echo slept >> {}; sleep 0.3", mark.display()));
    let mut p = platform(&d).with_sleep(script);
    p.sleep();
    lines_after(&mark, 1);
    p.sleep();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(lines_after(&mark, 1), 1);
    p.sleep();
    assert_eq!(lines_after(&mark, 2), 2);
    std::thread::sleep(std::time::Duration::from_millis(400));
}
