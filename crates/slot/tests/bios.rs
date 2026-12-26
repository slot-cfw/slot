mod common;

use std::path::PathBuf;

use common::core_lock;
use slot::core::open_core_for_palette;
use slot_retro::ButtonMask;
use slot_store::{Core, Platform};
use tempfile::tempdir;

fn gambatte() -> Option<PathBuf> {
    let p = common::repo_root().join(format!(
        "vendor/gambatte_libretro.{}",
        std::env::consts::DLL_EXTENSION
    ));
    p.exists().then_some(p)
}

fn sram_writer_rom() -> Vec<u8> {
    let mut rom = vec![0u8; 0x8000];
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xc3, 0x50, 0x01]);
    rom[0x147] = 0x03;
    rom[0x149] = 0x02;
    rom[0x150..0x15c].copy_from_slice(&[
        0x3e, 0x0a, 0xea, 0x00, 0x00, 0x3e, 0x99, 0xea, 0x00, 0xa0, 0x18, 0xfe,
    ]);
    rom
}

fn first_sram_byte_after_boot(bios: Option<&[u8]>) -> Option<u8> {
    let dylib = gambatte()?;
    let d = tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("BIOS")).unwrap();
    std::fs::create_dir_all(d.path().join("Saves")).unwrap();
    if let Some(bytes) = bios {
        std::fs::write(d.path().join("BIOS/gb_bios.bin"), bytes).unwrap();
    }
    let rom = d.path().join("writer.gb");
    std::fs::write(&rom, sram_writer_rom()).unwrap();
    let mut core = open_core_for_palette(
        d.path(),
        Core::Gambatte,
        Platform::Gb,
        "auto",
        false,
        None,
        &[dylib],
    );
    core.load(&rom).unwrap();
    for _ in 0..30 {
        core.run_frame(ButtonMask::default());
    }
    core.save_ram().map(|ram| ram[0])
}

#[test]
fn gambatte_boots_through_a_card_bios_only_when_there_is_one() {
    (|| {
        let _g = core_lock();
        let Some(first) = first_sram_byte_after_boot(None) else {
            return;
        };
        assert_eq!(
            first, 0x99,
            "the test cart never ran, so the BIOS test proves nothing"
        );
    })();
    (|| {
        let _g = core_lock();
        let mut stuck = vec![0u8; 0x100];
        stuck[..2].copy_from_slice(&[0x18, 0xfe]);
        let Some(first) = first_sram_byte_after_boot(Some(&stuck)) else {
            return;
        };
        assert_ne!(
            first, 0x99,
            "the cart ran, so Gambatte skipped BIOS/gb_bios.bin"
        );
    })();
}

#[test]
fn only_a_real_bios_image_turns_the_boot_splash_on() {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let bios = d.path().join("BIOS").join("gba_bios.bin");

    assert!(
        !slot::root::has_real_bios(d.path()),
        "an empty BIOS folder counted as a BIOS"
    );

    for (bytes, what) in [
        (vec![], "a zero byte file"),
        (vec![0x18u8; 1024], "a truncated image, right first byte"),
        (vec![0x18u8; 16 * 1024 - 1], "one byte short of an image"),
        (vec![0x18u8; 16 * 1024 + 1], "one byte past an image"),
        (vec![0u8; 16 * 1024], "16 KB that starts like nothing"),
        (vec![0xffu8; 16 * 1024], "16 KB of erased flash"),
    ] {
        std::fs::write(&bios, &bytes).unwrap();
        assert!(
            !slot::root::has_real_bios(d.path()),
            "{what} counted as a BIOS: gpSP would fall back to its built-in one and boot \
             through a splash that does not exist"
        );
    }

    let mut real = vec![0u8; 16 * 1024];
    real[0] = 0x18;
    std::fs::write(&bios, &real).unwrap();
    assert!(
        slot::root::has_real_bios(d.path()),
        "a 16 KB image starting 0x18 is what gpSP itself accepts, and it was refused"
    );
}
