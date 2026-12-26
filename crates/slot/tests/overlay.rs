use std::path::Path;

use slot::overlay::usable;
use slot_store::Platform;

fn put(root: &Path, dir: &str, name: &str, w: u32, h: u32) {
    let dir = root.join("Overlays").join(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    let mut writer = enc.write_header().unwrap();
    writer
        .write_image_data(&vec![0u8; (w * h * 4) as usize])
        .unwrap();
    drop(writer);
    std::fs::write(dir.join(name), out).unwrap();
}

#[test]
fn hidden_and_broken_files_are_skipped() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "GB", "._grid_tile.png", 3, 3);
    std::fs::write(d.path().join("Overlays/GB/broken_tile.png"), b"not a png").unwrap();
    assert!(usable(d.path(), Platform::Gb, (720, 480), (480, 432)).is_empty());
}
