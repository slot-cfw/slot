use crate::{art, cart};

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let sector = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r, g, b].map(|v| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

pub fn fallback_hue(stem: &str) -> u16 {
    cart::label_hue(&cart::clean_label(stem))
}

pub fn rgb_to_hsl(rgb: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) / 2.0;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    (hue(r, g, b), s.clamp(0.0, 1.0), l)
}

fn hue(r: f32, g: f32, b: f32) -> f32 {
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    }
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let s = if max == 0.0 { 0.0 } else { d / max };
    (hue(r, g, b), s, max)
}

pub fn logo_luma(png: &[u8]) -> f32 {
    let Some((px, w, h)) = art::decode_png_bytes(png) else {
        return 255.0;
    };
    let (mut sum, mut n) = (0.0, 0usize);
    for i in 0..(w * h) as usize {
        if px[i * 4 + 3] < 200 {
            continue;
        }
        sum += 0.2126 * px[i * 4] as f32
            + 0.7152 * px[i * 4 + 1] as f32
            + 0.0722 * px[i * 4 + 2] as f32;
        n += 1;
    }
    if n == 0 {
        255.0
    } else {
        sum / n as f32
    }
}

pub fn box_hue(png: &[u8]) -> Option<u16> {
    let (px, w, h) = art::decode_png_bytes(png)?;
    let (mx, my) = ((w as f32 * 0.06) as u32, (h as f32 * 0.06) as u32);
    let mut bins = [0f32; 36];
    for y in my..h.saturating_sub(my) {
        for x in mx..w.saturating_sub(mx) {
            let i = ((y * w + x) * 4) as usize;
            if px[i + 3] < 128 {
                continue;
            }
            let (hue, s, v) = rgb_to_hsv(px[i], px[i + 1], px[i + 2]);
            if s < 0.35 || v < 0.25 {
                continue;
            }
            bins[((hue / 10.0) as usize).min(35)] += s * v;
        }
    }
    let (best, weight) =
        bins.iter().enumerate().fold(
            (0, 0.0),
            |acc, (i, w)| if *w > acc.1 { (i, *w) } else { acc },
        );
    (weight > 0.0).then_some(best as u16 * 10 + 5)
}
