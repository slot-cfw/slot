use crate::core::{GBA_H, GBA_W};

const PLAIN: usize = (GBA_W * GBA_H * 4) as usize;
const HEADER: usize = 16;
const MAX_SIDE: u32 = 2048;

#[derive(Clone, Default)]
pub(crate) struct Picture {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View<'a> {
    pub w: u32,
    pub h: u32,
    pub px: &'a [u8],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TwoScreens<'a> {
    pub game: View<'a>,
    pub companion: View<'a>,
}

fn bytes(w: u32, h: u32) -> usize {
    w as usize * h as usize * 4
}

pub(crate) fn pack(game: &Picture, companion: &Picture, out: &mut Vec<u8>) {
    out.clear();
    out.resize(PLAIN, 0);
    crop_gba(game, out);
    for n in [game.w, game.h, companion.w, companion.h] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(&game.px);
    out.extend_from_slice(&companion.px);
}

fn crop_gba(game: &Picture, out: &mut [u8]) {
    let k = (game.w / GBA_W).min(game.h / GBA_H).max(1);
    let (w, h) = ((game.w / k).min(GBA_W), (game.h / k).min(GBA_H));
    let (sx, sy) = ((game.w - w * k) / 2, (game.h - h * k) / 2);
    let (dx, dy) = ((GBA_W - w) / 2, (GBA_H - h) / 2);
    for y in 0..h {
        for x in 0..w {
            let from = ((sy + y * k) as usize * game.w as usize + (sx + x * k) as usize) * 4;
            let to = ((dy + y) * GBA_W + dx + x) as usize * 4;
            out[to..to + 4].copy_from_slice(&game.px[from..from + 4]);
        }
    }
}

pub fn unpack(frame: &[u8]) -> Option<TwoScreens<'_>> {
    let head = frame.get(PLAIN..PLAIN + HEADER)?;
    let n = |i: usize| {
        let b = &head[i * 4..i * 4 + 4];
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    };
    let (gw, gh, cw, ch) = (n(0), n(1), n(2), n(3));
    if [gw, gh, cw, ch].iter().any(|&v| v > MAX_SIDE) || gw == 0 || gh == 0 {
        return None;
    }
    let game = PLAIN + HEADER;
    let companion = game + bytes(gw, gh);
    let end = companion + bytes(cw, ch);
    if frame.len() != end {
        return None;
    }
    Some(TwoScreens {
        game: View {
            w: gw,
            h: gh,
            px: &frame[game..companion],
        },
        companion: View {
            w: cw,
            h: ch,
            px: &frame[companion..end],
        },
    })
}
