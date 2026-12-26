mod common;

use slot::app::App;
use slot_store::{write_slot_state, SlotState, WallpaperPick};
use std::path::{Path, PathBuf};

fn write_png(dir: &Path, name: &str) {
    let f = std::fs::File::create(dir.join(name)).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), 2, 2);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()
        .unwrap()
        .write_image_data(&[0u8; 12])
        .unwrap();
}

fn papers(names: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let d = common::tmp_root_with_carts(&["Emerald"]);
    let dir = d.path().join("Wallpapers");
    std::fs::create_dir_all(&dir).unwrap();
    for n in names {
        write_png(&dir, n);
    }
    (d, dir)
}

fn booted_with(wallpaper: WallpaperPick) -> (tempfile::TempDir, App) {
    let (d, _) = papers(&[]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            wallpaper,
            ..SlotState::default()
        },
    )
    .unwrap();
    let a = App::boot(d.path());
    (d, a)
}

#[test]
fn slots_wallpapers_never_touch_the_players_own() {
    {
        let (d, dir) = papers(&["Slot.png"]);
        let mine = std::fs::read(dir.join("Slot.png")).unwrap();
        App::boot(d.path());
        assert_eq!(std::fs::read(dir.join("Slot.png")).unwrap(), mine);
        assert_eq!(
            std::fs::read(dir.join("Slot Blur.png")).unwrap(),
            slot_ui::SLOT_BLUR_WALLPAPER_PNG
        );
    }
    {
        let (d, _) = booted_with(WallpaperPick::Default);
        let dir = d.path().join("Wallpapers");
        std::fs::remove_file(dir.join("Slot.png")).unwrap();
        std::fs::remove_file(dir.join("Slot Blur.png")).unwrap();
        let a = App::boot(d.path());
        assert!(!dir.join("Slot.png").exists());
        assert!(!dir.join("Slot Blur.png").exists());
        assert_eq!(a.resolved_wallpaper(), WallpaperPick::None);
    }
    {
        let (d, a) = booted_with(WallpaperPick::Shelf);
        assert_eq!(a.wallpaper(), WallpaperPick::Shelf);
        assert!(d.path().join("Wallpapers/Slot.png").exists());
    }
}
