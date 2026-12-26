use slot_store::scan;
use slot_ui::{cart_face, CART_H, CART_W};
use tempfile::TempDir;

fn tmp_root() -> TempDir {
    let d = tempfile::tempdir().expect("tempdir");
    for sub in [
        "Games",
        "Games/GBA",
        "Labels",
        "Saves",
        "States",
        "System",
        "Config",
    ] {
        std::fs::create_dir(d.path().join(sub)).expect("create content dir");
    }
    d
}

fn write_rom(d: &TempDir, name: &str, title: &str) {
    let mut rom = vec![0u8; 0x100];
    rom[0xa0..0xa0 + title.len()].copy_from_slice(title.as_bytes());
    std::fs::write(d.path().join("Games/GBA").join(name), rom).expect("write rom");
}

#[test]
fn a_malformed_label_falls_back_to_a_generated_one() {
    let d = tmp_root();
    write_rom(&d, "Broken.gba", "BROKEN");
    std::fs::create_dir_all(d.path().join("Labels/GBA")).unwrap();
    std::fs::write(d.path().join("Labels/GBA/Broken.png"), b"not a png").unwrap();
    let cart = scan(d.path()).unwrap()[0].clone();
    let face = cart_face(&cart);
    assert_eq!((face.w, face.h), (CART_W, CART_H));
    let mut plain = cart.clone();
    plain.label = None;
    assert!(
        face.rgba == slot_ui::cart_face_with(&plain, None).rgba,
        "a broken label file did not fall back to the handwritten one"
    );
}
