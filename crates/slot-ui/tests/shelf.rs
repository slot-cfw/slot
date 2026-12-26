use slot_store::{Cart, Platform};
use slot_ui::{Canvas, Draw, Shelf, TexId, OUT_W};

fn shelf_with(n: usize) -> Shelf {
    Shelf::new(
        (0..n)
            .map(|i| Cart {
                platform: Platform::Gba,
                stem: format!("Game {i}"),
                rom: format!("Games/GBA/Game {i}.gba").into(),
                label: None,
                code: String::new(),
                shell: None,
                title: format!("GAME {i}"),
                tags: Vec::new(),
            })
            .collect(),
    )
}

fn placed(s: &Shelf) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    s.draw_row(Canvas::FRAMED, None, 0.0, 0.0, 1.0, &mut out);
    out.iter()
        .map(|d| match *d {
            Draw::Rect { x, w, .. } => (x, w),
            Draw::Tex { x, w, .. } => (x, w),
            Draw::Part { x, w, .. } => (x, w),
            Draw::Turned { x, w, .. } => (x, w),
            Draw::Game
            | Draw::Shot { .. }
            | Draw::Capture
            | Draw::Quad { .. }
            | Draw::Paper { .. } => (0.0, OUT_W as f32),
        })
        .collect()
}

#[test]
fn an_empty_shelf_is_inert() {
    let mut s = shelf_with(0);
    s.right();
    s.left();
    assert_eq!(s.index, 0);
    s.update(1.0 / 60.0);
    assert!(placed(&s).is_empty());
}

fn cart_spans(out: &[Draw]) -> Vec<(f32, f32)> {
    out.iter()
        .filter_map(|d| match *d {
            Draw::Rect { x, w, h, .. }
            | Draw::Tex { x, w, h, .. }
            | Draw::Part { x, w, h, .. }
            | Draw::Turned { x, w, h, .. } => (h > 60.0).then_some((x, x + w)),
            Draw::Game
            | Draw::Shot { .. }
            | Draw::Capture
            | Draw::Quad { .. }
            | Draw::Paper { .. } => None,
        })
        .filter(|(x0, x1)| *x1 > 0.0 && *x0 < OUT_W as f32)
        .collect()
}

fn screen_is_full_of_carts(s: &Shelf) -> Result<(), String> {
    let mut out = Vec::new();
    s.draw_row(Canvas::FRAMED, None, 0.0, 0.0, 1.0, &mut out);
    let mut spans: Vec<(f32, f32)> = cart_spans(&out)
        .into_iter()
        .map(|(a, b)| (a.max(0.0), b.min(OUT_W as f32)))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut covered, mut reach) = (0.0f32, 0.0f32);
    for (a, b) in spans {
        if b > reach {
            covered += b - a.max(reach);
            reach = b;
        }
    }
    match covered >= 0.75 * OUT_W as f32 {
        true => Ok(()),
        false => Err(format!(
            "carts cover {covered} of {OUT_W} px, scroll {} target {}",
            s.scroll,
            s.scroll_target()
        )),
    }
}

#[test]
fn slow_frames_never_leave_the_shelf_empty() {
    {
        for stall in [0.1f32, 0.2, 0.32, 1.0] {
            let mut s = shelf_with(500);
            s.hold_right(0);
            let mut now = 0u64;
            for f in 0..200 {
                let dt = if f == 120 { stall } else { 1.0 / 60.0 };
                now += (dt * 1000.0) as u64;
                s.tick(now);
                s.update(dt);
                if let Err(e) = screen_is_full_of_carts(&s) {
                    panic!("a {stall} s frame at frame 120, frame {f}: {e}");
                }
            }
        }
    }
    {
        for frame_ms in [60u64, 75, 100, 150] {
            let mut s = shelf_with(500);
            s.hold_right(0);
            for f in 1..(4000 / frame_ms) {
                s.tick(f * frame_ms);
                s.update(frame_ms as f32 / 1000.0);
                if let Err(e) = screen_is_full_of_carts(&s) {
                    panic!("held through {frame_ms} ms frames, frame {f}: {e}");
                }
            }
        }
    }
    {
        for frame_ms in [16u64, 70, 100, 150] {
            for (name, jump) in [
                ("down", Shelf::jump_next_letter as fn(&mut Shelf)),
                ("up", Shelf::jump_prev_letter as fn(&mut Shelf)),
            ] {
                let mut s = lettered_shelf(5000);
                let mut next = 0u64;
                for f in 0..(4000 / frame_ms) {
                    let now = f * frame_ms;
                    if now >= next {
                        jump(&mut s);
                        next = now + 100;
                    }
                    s.update(frame_ms as f32 / 1000.0);
                    assert!(
                        s.scroll.is_finite(),
                        "held {name}, {frame_ms} ms frames: scroll {}",
                        s.scroll
                    );
                    if let Err(e) = screen_is_full_of_carts(&s) {
                        panic!("held {name} through {frame_ms} ms frames, frame {f}: {e}");
                    }
                }
            }
        }
    }
}

fn lettered_shelf(n: usize) -> Shelf {
    Shelf::new(
        (0..n)
            .map(|i| {
                let letter = (b'A' + (i * 26 / n) as u8) as char;
                Cart {
                    platform: Platform::Gba,
                    stem: format!("{letter} Game {i}"),
                    rom: format!("Games/GBA/{letter} Game {i}.gba").into(),
                    label: None,
                    code: String::new(),
                    shell: None,
                    title: format!("{letter} GAME {i}"),
                    tags: Vec::new(),
                }
            })
            .collect(),
    )
}

#[test]
fn restocking_keeps_the_faces_of_carts_that_stay() {
    let mut s = shelf_with(4);
    for i in 0..4 {
        s.set_face(i, TexId::from_raw(100 + i));
        s.set_interior(i, TexId::from_raw(200 + i));
    }
    let kept: Vec<Cart> = [0, 2, 3].iter().map(|&i| s.carts[i].clone()).collect();
    let freed = s.restock(kept);
    assert_eq!(freed, [TexId::from_raw(101), TexId::from_raw(201)]);
    assert_eq!(s.face(0), Some(TexId::from_raw(100)));
    assert_eq!(s.face(1), Some(TexId::from_raw(102)));
    assert_eq!(s.face(2), Some(TexId::from_raw(103)));
}
