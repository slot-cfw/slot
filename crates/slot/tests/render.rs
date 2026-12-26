#![cfg(target_os = "macos")]

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use slot_gfx::{lcd3x_mask, Compositor, HeadlessSurface, OUT_W, SRC_W};
use slot_retro::{ButtonMask, MockCore, RetroCore};

static GL: Mutex<()> = Mutex::new(());

fn compositor() -> Option<(MutexGuard<'static, ()>, HeadlessSurface, Compositor)> {
    let guard = GL.lock().unwrap_or_else(PoisonError::into_inner);
    let surface = HeadlessSurface::new().ok()?;
    let compositor = Compositor::new(&surface).ok()?;
    Some((guard, surface, compositor))
}

fn px(frame: &[u8], x: usize, y: usize) -> [u8; 3] {
    let o = (y * OUT_W as usize + x) * 4;
    [frame[o], frame[o + 1], frame[o + 2]]
}

fn mock_frame(frames: u32) -> Vec<u8> {
    let mut core = MockCore::new();
    core.load(Path::new("mock")).expect("mock load");
    for _ in 0..frames {
        core.run_frame(ButtonMask::default());
    }
    core.video_xrgb8888().to_vec()
}

#[test]
fn a_mock_frame_keeps_its_colours_through_the_game_pass() {
    let Some((_g, _s, mut c)) = compositor() else {
        return;
    };
    let src = mock_frame(7);

    c.begin_frame();
    c.upload_game(&src);
    c.draw_game();
    let frame = c.read_frame();

    let mask = lcd3x_mask();
    let mut worst = 0i32;
    for (sx, sy) in [(0, 0), (5, 1), (113, 37), (120, 80), (239, 159)] {
        let o = (sy * SRC_W as usize + sx) * 4;
        let want_rgb = [src[o + 2], src[o + 1], src[o]];
        for (oy, row) in mask.iter().enumerate() {
            for (ox, cell) in row.iter().enumerate() {
                let got = px(&frame, sx * 3 + ox, sy * 3 + oy);
                for (ch, gain) in cell.iter().enumerate() {
                    let want = (want_rgb[ch] as f32 * gain).round() as i32;
                    worst = worst.max((want - got[ch] as i32).abs());
                }
            }
        }
    }
    assert!(
        worst <= 1,
        "max channel deviation {worst} from the mock frame"
    );
}
