use std::fs::File;
use std::path::PathBuf;

use slot_store::header_clean;
use tempfile::TempDir;

fn clean_header() -> Vec<u8> {
    let mut rom = vec![0u8; 0x100];
    rom[3] = 0xEA;
    rom[0xB2] = 0x96;
    rom
}

fn write_rom(d: &TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = d.path().join(name);
    std::fs::write(&path, bytes).expect("write rom");
    path
}

#[test]
fn only_a_clean_16mb_header_reads_as_retail() {
    {
        let d = tempfile::tempdir().expect("tempdir");
        let rom = write_rom(&d, "Clean.gba", &clean_header());
        assert!(header_clean(&rom));
    }
    {
        let d = tempfile::tempdir().expect("tempdir");
        let mut bytes = clean_header();
        bytes[3] = 0x00;
        let rom = write_rom(&d, "BadOpcode.gba", &bytes);
        assert!(!header_clean(&rom));
    }
    {
        let d = tempfile::tempdir().expect("tempdir");
        let mut bytes = clean_header();
        bytes[0xB2] = 0x00;
        let rom = write_rom(&d, "BadFixed.gba", &bytes);
        assert!(!header_clean(&rom));
    }
    {
        let d = tempfile::tempdir().expect("tempdir");
        let rom = write_rom(&d, "Big.gba", &clean_header());
        let f = File::options().write(true).open(&rom).expect("open");
        f.set_len(16 * 1024 * 1024 + 1).expect("set_len");
        assert!(!header_clean(&rom));
    }
}
