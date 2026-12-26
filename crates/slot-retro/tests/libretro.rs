use slot_retro::{ButtonMask, LibretroCore, RetroCore};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static CORE_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    CORE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn dylib() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/mgba_libretro.dylib")
}

fn test_core() -> Option<LibretroCore> {
    let p = dylib();
    if !p.exists() {
        return None;
    }
    Some(LibretroCore::open(&p).expect("vendored core is present but would not open"))
}

fn test_rom() -> PathBuf {
    const CODE: [u32; 15] = [
        0xe3a00404, 0xe3a01c04, 0xe3811003, 0xe5801000, 0xe3a02406, 0xe3a03000, 0xe1d040b6,
        0xe35400a0, 0x1afffffc, 0xe2833001, 0xe1c230b0, 0xe1d040b6, 0xe35400a0, 0x0afffffc,
        0xeafffff6,
    ];
    let mut rom = vec![0u8; 0x8000];
    rom[0..4].copy_from_slice(&0xea00002eu32.to_le_bytes());
    rom[0xa0..0xac].copy_from_slice(b"SLOT TEST\0\0\0");
    rom[0xac..0xb0].copy_from_slice(b"SLTE");
    rom[0xb0..0xb2].copy_from_slice(b"00");
    rom[0xb2] = 0x96;
    let sum = rom[0xa0..0xbd].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    rom[0xbd] = 0u8.wrapping_sub(sum).wrapping_sub(0x19);
    for (i, w) in CODE.iter().enumerate() {
        let o = 0xc0 + i * 4;
        rom[o..o + 4].copy_from_slice(&w.to_le_bytes());
    }
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("slot-test.gba");
    std::fs::write(&p, rom).expect("write test rom");
    p
}

#[test]
fn mgba_reports_gba_geometry_and_round_trips_state() {
    let _g = lock();
    let Some(mut c) = test_core() else { return };
    let rom = test_rom();
    c.load(&rom).unwrap();
    for _ in 0..60 {
        c.run_frame(ButtonMask::default());
    }
    let info = c.av_info();
    assert!((info.fps - 59.7275).abs() < 0.01, "fps {}", info.fps);
    let s = c.serialize().unwrap();
    assert!(s.len() > 100_000, "state suspiciously small: {}", s.len());
    for _ in 0..60 {
        c.run_frame(ButtonMask::default());
    }
    let diverged = c.video_xrgb8888().to_vec();
    c.unserialize(&s).unwrap();
    c.run_frame(ButtonMask::default());
    let restored = c.video_xrgb8888().to_vec();
    assert_ne!(diverged, restored, "the rom paints the same frame forever");
    drop(c);

    let mut fresh = test_core().expect("dylib was there a moment ago");
    fresh.load(&rom).unwrap();
    for _ in 0..61 {
        fresh.run_frame(ButtonMask::default());
    }
    assert_eq!(restored, fresh.video_xrgb8888());
}

const RTC_SRAM: usize = 0x2000;
const RTC_BLOCK: usize = 48;

fn rtc_rom() -> PathBuf {
    let mut rom = vec![0u8; 0x8000];
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xc3, 0x50, 0x01]);
    rom[0x104..0x108].copy_from_slice(&[0xce, 0xed, 0x66, 0x66]);
    rom[0x134..0x13d].copy_from_slice(b"SLOT RTC\0");
    rom[0x147] = 0x10;
    rom[0x148] = 0x00;
    rom[0x149] = 0x02;
    rom[0x14d] = rom[0x134..0x14d]
        .iter()
        .fold(0u8, |a, b| a.wrapping_sub(*b).wrapping_sub(1));
    rom[0x150..0x152].copy_from_slice(&[0x18, 0xfe]);
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("slot-rtc.gbc");
    std::fs::write(&p, rom).expect("write rtc rom");
    p
}

fn rtc_sav(days: u32, unix: u64) -> Vec<u8> {
    let mut sav = vec![0x5a; RTC_SRAM];
    let regs = [12u32, 34, 5, days, 0];
    for r in regs.iter().chain(regs.iter()) {
        sav.extend_from_slice(&r.to_le_bytes());
    }
    sav.extend_from_slice(&unix.to_le_bytes());
    assert_eq!(sav.len(), RTC_SRAM + RTC_BLOCK);
    sav
}

fn booted_with(sav: &[u8]) -> Option<LibretroCore> {
    let mut c = test_core()?;
    c.load(&rtc_rom()).unwrap();
    c.load_save_ram(sav).unwrap();
    for _ in 0..5 {
        c.run_frame(ButtonMask::default());
    }
    Some(c)
}

#[test]
fn a_cartridge_clock_travels_in_the_save() {
    (|| {
        let _g = lock();
        let sav = rtc_sav(100, 1_700_000_000);
        let Some(c) = booted_with(&sav) else { return };
        assert_eq!(c.save_ram().as_deref(), Some(&sav[..]));
    })();
    (|| {
        let _g = lock();
        let Some(mut a) = booted_with(&rtc_sav(100, 1_700_000_000)) else {
            return;
        };
        let state = a.serialize().unwrap();
        drop(a);
        let mut b = booted_with(&rtc_sav(200, 1_700_000_000)).unwrap();
        assert_ne!(
            state,
            b.serialize().unwrap(),
            "the save's clock never reached the core"
        );
    })();
}

#[test]
fn mgba_states_repeat_and_load_with_trailing_padding() {
    let _g = lock();
    let Some(mut c) = test_core() else { return };
    c.load(&test_rom()).unwrap();
    for _ in 0..60 {
        c.run_frame(ButtonMask::default());
    }
    let s = c.serialize().unwrap();
    assert_eq!(
        c.serialize().unwrap(),
        s,
        "a second save of the same frame differed"
    );

    c.unserialize(&s).unwrap();
    c.run_frame(ButtonMask::default());
    let expected = c.video_xrgb8888().to_vec();
    for _ in 0..60 {
        c.run_frame(ButtonMask::default());
    }

    let mut padded = s.clone();
    padded.extend_from_slice(&[0u8; 4096]);
    c.unserialize(&padded)
        .expect("mGBA refused a state with zeros after it");
    c.run_frame(ButtonMask::default());
    assert_eq!(c.video_xrgb8888(), expected);
}

#[test]
fn an_empty_state_is_refused_instead_of_crashing_mgba() {
    let _g = lock();
    let Some(mut c) = test_core() else { return };
    c.load(&test_rom()).unwrap();
    assert!(c.unserialize(&[]).is_err());
}
