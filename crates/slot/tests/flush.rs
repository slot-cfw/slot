mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use common::{app_playing_in, app_playing_with, tmp_root_with_carts};
use slot::persist;
use slot::persist::Snapshot;
use slot_input::Action;
use slot_power::{Battery, Charge};
use slot_store::{read_slot_state, Core, Platform, StateRing};

fn unknown(percent: u8) -> Battery {
    Battery {
        percent,
        charge: Charge::Unknown,
    }
}

#[test]
fn power_press_edge_flushes_immediately_not_on_release() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.apply(Action::PowerTap);
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    assert!(
        r.read_resume().unwrap().is_some(),
        "flush must happen on press, a held power button is a hardware cutoff"
    );
}

#[test]
fn the_resume_autosaves_every_five_minutes() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.tick_ms(299_999);
        a.settle_saves();
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_none()
        );
        a.tick_ms(300_000);
        a.settle_saves();
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_some()
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let (snapshot, flushes) = counting();
        let mut a = app_playing_with(d.path(), "Emerald", snapshot);
        a.tick_ms(300_000);
        assert_eq!(flushes.load(Ordering::Relaxed), 1);
        a.tick_ms(599_999);
        assert_eq!(
            flushes.load(Ordering::Relaxed),
            1,
            "one resume per five minutes"
        );
        a.tick_ms(600_000);
        assert_eq!(flushes.load(Ordering::Relaxed), 2);
    }
}

#[test]
fn an_in_game_save_made_mid_session_reaches_the_card_within_a_minute() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (snapshot, sav) = saving(vec![1u8; 32]);
    let mut a = app_playing_with(d.path(), "Emerald", snapshot);
    a.tick_ms(60_000);
    a.settle_saves();
    *sav.lock().unwrap() = vec![2u8; 32];
    a.tick_ms(120_000);
    a.settle_saves();
    assert_eq!(
        persist::read_sav(d.path(), Platform::Gba, "Emerald").unwrap(),
        Some(vec![2u8; 32])
    );
}

#[test]
fn only_a_flat_battery_off_the_charger_powers_off() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.on_battery(unknown(3));
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_some()
        );
        assert!(a.powering_off());
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.on_battery(unknown(20));
        assert!(!a.powering_off());
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_none()
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.on_battery(at(3, Charge::Charging));
        assert!(
            !a.powering_off(),
            "the cable is in, there is nothing to save from"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.on_battery(at(3, Charge::Full));
        assert!(!a.powering_off());
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        a.on_battery(at(3, Charge::Discharging));
        assert!(a.powering_off());
        assert!(
            StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
                .read_resume()
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn a_hold_flushes_and_powers_off_without_ejecting() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");

    a.apply(Action::PowerHold);
    assert!(a.powering_off(), "the hold did not power off");
    assert!(
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .read_resume()
            .unwrap()
            .is_some(),
        "the resume was not on the card before the shutdown began"
    );
    assert_eq!(
        read_slot_state(d.path()).cart,
        Some("Emerald".into()),
        "power off is not an eject"
    );
}

fn counting() -> (Box<dyn Snapshot>, Arc<AtomicUsize>) {
    let flushes = Arc::new(AtomicUsize::new(0));
    (
        Box::new(CountingSnapshot {
            flushes: flushes.clone(),
        }),
        flushes,
    )
}

struct CountingSnapshot {
    flushes: Arc<AtomicUsize>,
}

impl Snapshot for CountingSnapshot {
    fn state(&self) -> Option<Vec<u8>> {
        Some(vec![self.flushes.fetch_add(1, Ordering::Relaxed) as u8; 64])
    }

    fn save_ram(&self) -> Option<Vec<u8>> {
        None
    }

    fn thumb(&self) -> Option<Vec<u8>> {
        None
    }

    fn load(&self, _state: Vec<u8>) {}
}

fn saving(sav: Vec<u8>) -> (Box<dyn Snapshot>, Arc<std::sync::Mutex<Vec<u8>>>) {
    let sav = Arc::new(std::sync::Mutex::new(sav));
    (Box::new(SavingSnapshot { sav: sav.clone() }), sav)
}

struct SavingSnapshot {
    sav: Arc<std::sync::Mutex<Vec<u8>>>,
}

impl Snapshot for SavingSnapshot {
    fn state(&self) -> Option<Vec<u8>> {
        Some(vec![3u8; 64])
    }

    fn save_ram(&self) -> Option<Vec<u8>> {
        Some(self.sav.lock().unwrap().clone())
    }

    fn thumb(&self) -> Option<Vec<u8>> {
        None
    }

    fn load(&self, _state: Vec<u8>) {}
}

fn at(percent: u8, charge: Charge) -> Battery {
    Battery { percent, charge }
}

#[test]
fn one_stem_on_two_platforms_writes_two_saves() {
    let d = tempfile::tempdir().unwrap();
    persist::write_sav(d.path(), Platform::Gba, "Tetris", &[1u8; 32]).unwrap();
    persist::write_sav(d.path(), Platform::Gb, "Tetris", &[2u8; 8]).unwrap();

    assert_eq!(
        persist::read_sav(d.path(), Platform::Gba, "Tetris")
            .unwrap()
            .unwrap(),
        vec![1u8; 32]
    );
    assert_eq!(
        persist::read_sav(d.path(), Platform::Gb, "Tetris")
            .unwrap()
            .unwrap(),
        vec![2u8; 8]
    );
    assert!(d.path().join("Saves/GBA/Tetris.sav").is_file());
    assert!(d.path().join("Saves/GB/Tetris.sav").is_file());
}

#[test]
fn a_lid_close_right_after_an_autosave_leaves_the_lids_state() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (snapshot, _) = counting();
    let mut a = app_playing_with(d.path(), "Emerald", snapshot);
    a.tick_ms(300_000);
    a.apply(Action::LidClose);
    a.settle_saves();
    let state = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
        .read_resume()
        .unwrap()
        .expect("no resume written");
    assert_eq!(
        state,
        vec![1u8; 64],
        "the autosave landed over the lid's save"
    );
}

fn lock_the_card(root: &std::path::Path) {
    let states = root.join("States");
    let _ = std::fs::remove_dir_all(&states);
    std::fs::write(&states, b"").unwrap();
}

#[test]
fn a_refused_autosave_alarms_until_a_write_lands() {
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        lock_the_card(d.path());
        a.tick_ms(300_000);
        a.settle_saves();
        a.tick_ms(300_010);
        assert!(a.card_alarm(), "a refused autosave raised no alarm");
        a.tick_ms(3_600_000);
        assert!(
            a.card_alarm(),
            "the alarm went away while the card still refused"
        );
    }
    {
        let d = tmp_root_with_carts(&["Emerald"]);
        let mut a = app_playing_in(d.path(), "Emerald");
        lock_the_card(d.path());
        a.tick_ms(300_000);
        a.settle_saves();
        a.tick_ms(300_010);
        assert!(a.card_alarm());
        std::fs::remove_file(d.path().join("States")).unwrap();
        a.tick_ms(600_000);
        a.settle_saves();
        a.tick_ms(600_010);
        assert!(!a.card_alarm(), "the alarm stayed after a write landed");
    }
}

#[test]
fn a_card_the_kernel_made_read_only_raises_the_alarm_without_a_save() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, read_only) = common::app_playing_with_card(d.path(), "Emerald");
    a.tick_ms(1_000);
    assert!(!a.card_alarm());
    read_only.store(true, Ordering::Relaxed);
    a.tick_ms(3_100);
    assert!(a.card_alarm(), "a read-only card went unnoticed");
    read_only.store(false, Ordering::Relaxed);
    a.tick_ms(5_200);
    assert!(
        !a.card_alarm(),
        "the alarm stayed once the card was writable"
    );
}

fn rzip(raw: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut out = b"#RZIPv\x01#".to_vec();
    out.extend_from_slice(&0x2_0000u32.to_le_bytes());
    out.extend_from_slice(&(raw.len() as u64).to_le_bytes());
    for chunk in raw.chunks(0x2_0000) {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(chunk).unwrap();
        let z = z.finish().unwrap();
        out.extend_from_slice(&(z.len() as u32).to_le_bytes());
        out.extend_from_slice(&z);
    }
    out
}

fn place_sav(root: &std::path::Path, bytes: &[u8]) -> std::path::PathBuf {
    let dir = root.join("Saves").join("GBA");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Emerald.sav");
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_retroarch_compressed_save_reads_whole_or_not_at_all() {
    {
        let d = tempfile::tempdir().unwrap();
        let raw: Vec<u8> = (0..0x3_0000u32).map(|i| (i % 251) as u8).collect();
        place_sav(d.path(), &rzip(&raw));
        assert_eq!(
            persist::read_sav(d.path(), Platform::Gba, "Emerald").unwrap(),
            Some(raw)
        );
    }
    {
        let d = tempfile::tempdir().unwrap();
        let raw = vec![7u8; 0x2_0000];
        let whole = rzip(&raw);
        place_sav(d.path(), &whole[..whole.len() - 4]);
        assert!(persist::read_sav(d.path(), Platform::Gba, "Emerald").is_err());
    }
}
