use std::path::Path;

use slot::label_cache::{cache_path, fresh, label_art, learn_stamps, relearn_stamps, Rebuild};
use slot_store::{Cart, Platform};

fn label_png(path: &Path, w: u32, h: u32, rgb: [u8; 3]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgb);
    let mut writer = enc.write_header().unwrap();
    let px: Vec<u8> = (0..w * h).flat_map(|_| rgb).collect();
    writer.write_image_data(&px).unwrap();
}

fn cart_with_label(root: &Path, rgb: [u8; 3]) -> Cart {
    let label = root.join("Labels/GBA/Emerald.png");
    label_png(&label, 640, 330, rgb);
    Cart {
        platform: Platform::Gba,
        stem: "Emerald".into(),
        rom: root.join("Games/GBA/Emerald.gba"),
        label: Some(label),
        title: String::new(),
        code: String::new(),
        shell: None,
        tags: Vec::new(),
    }
}

#[test]
fn a_truncated_cache_file_is_rebuilt() {
    let d = tempfile::tempdir().unwrap();
    let cart = cart_with_label(d.path(), [200, 10, 10]);
    let good = label_art(d.path(), &cart).unwrap();
    let cached = cache_path(d.path(), &cart);
    let bytes = std::fs::read(&cached).unwrap();
    std::fs::write(&cached, &bytes[..bytes.len() / 2]).unwrap();
    assert!(
        !fresh(d.path(), &cart),
        "a cut-off cache file counted as fresh"
    );
    assert_eq!(label_art(d.path(), &cart), Some(good));
    assert_eq!(std::fs::read(&cached).unwrap(), bytes);
}

#[test]
fn a_rebuild_that_stops_moving_lets_the_shelf_come_up() {
    let d = tempfile::tempdir().unwrap();
    let mut cart = cart_with_label(d.path(), [10, 10, 10]);
    let stuck = d.path().join("Labels/GBA/Stuck.png");
    let made = std::process::Command::new("mkfifo")
        .arg(&stuck)
        .status()
        .unwrap();
    assert!(made.success());
    cart.stem = "Stuck".into();
    cart.label = Some(stuck);
    let mut rebuild =
        Rebuild::start_with_stall(d.path(), vec![cart], std::time::Duration::from_millis(300));
    let began = std::time::Instant::now();
    while !rebuild.stalled() {
        assert!(
            began.elapsed().as_secs() < 5,
            "a label read that never returned held the screen"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!rebuild.finished());
}

#[test]
fn a_changed_label_is_redrawn_despite_learned_stamps() {
    {
        let d = tempfile::tempdir().unwrap();
        let cart = cart_with_label(d.path(), [200, 10, 10]);
        label_art(d.path(), &cart).unwrap();
        label_png(cart.label.as_ref().unwrap(), 600, 330, [10, 10, 200]);
        learn_stamps(d.path());
        assert_eq!(&label_art(d.path(), &cart).unwrap()[..3], &[10, 10, 200]);
    }
    {
        let d = tempfile::tempdir().unwrap();
        let cart = cart_with_label(d.path(), [200, 10, 10]);
        learn_stamps(d.path());
        label_art(d.path(), &cart).unwrap();
        label_png(cart.label.as_ref().unwrap(), 600, 330, [10, 10, 200]);
        relearn_stamps(d.path());
        assert_eq!(&label_art(d.path(), &cart).unwrap()[..3], &[10, 10, 200]);
    }
    {
        let d = tempfile::tempdir().unwrap();
        let cart = cart_with_label(d.path(), [200, 10, 10]);
        learn_stamps(d.path());
        label_art(d.path(), &cart).unwrap();
        label_png(cart.label.as_ref().unwrap(), 600, 330, [10, 10, 200]);
        relearn_stamps(d.path()).unwrap().join().unwrap();
        assert_eq!(&label_art(d.path(), &cart).unwrap()[..3], &[10, 10, 200]);
    }
}
