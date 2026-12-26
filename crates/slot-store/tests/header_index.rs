use std::path::{Path, PathBuf};

use slot_store::header_index::{gb_header, load, peek_gb_header, save, verify};

fn gb_rom(root: &Path, name: &str, cgb: u8, len: usize) -> PathBuf {
    let path = root.join("Games/GB").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut rom = vec![0u8; len];
    rom[0x134..0x13a].copy_from_slice(b"TETRIS");
    rom[0x143] = cgb;
    rom[0x14a] = 1;
    std::fs::write(&path, rom).unwrap();
    path
}

#[test]
fn a_replaced_rom_is_read_again() {
    let d = tempfile::tempdir().unwrap();
    let gb = gb_rom(d.path(), "Pak.gb", 0x00, 0x150);
    assert_eq!(gb_header(&gb).unwrap().cgb, 0x00);
    save(d.path()).unwrap();
    load(d.path());
    gb_rom(d.path(), "Pak.gb", 0xc0, 0x200);
    verify(&gb);
    assert_eq!(gb_header(&gb).unwrap().cgb, 0xc0);
}

#[test]
fn a_corrupt_index_loads_as_empty() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Cache")).unwrap();
    std::fs::write(
        d.path().join("Cache/headers"),
        b"G\tnot\tenough\n\xff\xfe junk\n",
    )
    .unwrap();
    load(d.path());
    assert_eq!(peek_gb_header(&d.path().join("Games/GB/not")), None);
}
