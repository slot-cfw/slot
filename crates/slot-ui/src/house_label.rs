use resvg::tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use slot_store::Platform;

use crate::{art, hue};

const GLANCE_W: usize = 32;
const GLANCE_H: usize = 16;
const GLANCE_TOLERANCE: u8 = 16;
const TAG_KEY: &str = "slot-label";

pub const W: u32 = 1280;
pub const H: u32 = 661;

pub const GB_W: u32 = 1024;
pub const GB_H: u32 = 901;
#[cfg(feature = "nds")]
pub const DS_W: u32 = 1024;
#[cfg(feature = "nds")]
pub const DS_H: u32 = 1104;

pub fn size(platform: Platform) -> (u32, u32) {
    match platform {
        Platform::Gba | Platform::Gbav => (W, H),
        #[cfg(feature = "nds")]
        Platform::Nds => (DS_W, DS_H),
        Platform::Gb | Platform::Gbc => (GB_W, GB_H),
    }
}

const BOX_W_OF: f32 = 920.0 / W as f32;
const BOX_H_OF: f32 = 423.0 / 640.0;
const TALL_TOP_OF: f32 = 70.0 / 640.0;
const MID_ROW_OF: f32 = 320.0 / 640.0;
const ALPHA_EDGE: u8 = 16;

pub const BRIGHT: f32 = 110.0;

pub fn stops(hue: u16, logo_luma: f32) -> ([u8; 3], [u8; 3]) {
    let h = hue as f32;
    if logo_luma < BRIGHT {
        (
            hue::hsl_to_rgb(h, 0.55, 0.62),
            hue::hsl_to_rgb(h, 0.50, 0.84),
        )
    } else {
        let h = if (OLIVE_LO..=OLIVE_HI).contains(&hue) {
            AMBER
        } else {
            h
        };
        (
            hue::hsl_to_rgb(h, 0.65, 0.24),
            hue::hsl_to_rgb(h, 0.60, 0.46),
        )
    }
}

const OLIVE_LO: u16 = 45;
const OLIVE_HI: u16 = 75;
const AMBER: f32 = 38.0;

pub fn pale_for(deep: [u8; 3]) -> [u8; 3] {
    let (h, s, l) = hue::rgb_to_hsl(deep);
    hue::hsl_to_rgb(h, (s - 0.05).clamp(0.0, 1.0), (l + 0.22).clamp(0.0, 1.0))
}

pub fn gradient(lw: u32, lh: u32, deep: [u8; 3], pale: [u8; 3]) -> Vec<u8> {
    let mut px = Vec::with_capacity((lw * lh * 4) as usize);
    for y in 0..lh {
        for x in 0..lw {
            let t = 0.88 * x as f32 / lw as f32 + 0.12 * y as f32 / lh as f32;
            for c in 0..3 {
                px.push((deep[c] as f32 + (pale[c] as f32 - deep[c] as f32) * t).round() as u8);
            }
            px.push(255);
        }
    }
    px
}

pub fn trim(rgba: &[u8], w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for y in 0..h {
        for x in 0..w {
            if rgba[((y * w + x) * 4 + 3) as usize] < ALPHA_EDGE {
                continue;
            }
            bounds = Some(match bounds {
                None => (x, y, x + 1, y + 1),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
            });
        }
    }
    bounds
}

pub fn placement(lw: u32, lh: u32, w: u32, h: u32) -> (f32, f32, f32) {
    let by_w = BOX_W_OF * lw as f32 / w as f32;
    let by_h = BOX_H_OF * lh as f32 / h as f32;
    let scale = by_w.min(by_h);
    let x = (lw as f32 - w as f32 * scale) / 2.0;
    let y = if by_h <= by_w {
        TALL_TOP_OF * lh as f32
    } else {
        MID_ROW_OF * lh as f32 - h as f32 * scale / 2.0
    };
    (scale, x, y)
}

fn premultiplied(logo: &[u8], w: u32, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> Vec<u8> {
    let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            let a = logo[i + 3] as u32;
            for c in 0..3 {
                out.push(((logo[i + c] as u32 * a + 127) / 255) as u8);
            }
            out.push(a as u8);
        }
    }
    out
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Band {
    pub edge: Edge,
    pub size: f32,
    pub colour: [u8; 3],
}

impl Band {
    pub fn parse(edge: &str, size: f32, colour: &[u8]) -> Option<Band> {
        let edge = match edge {
            "top" => Edge::Top,
            "bottom" => Edge::Bottom,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => return None,
        };
        (size > 0.0 && size < 0.5 && colour.len() >= 3).then(|| Band {
            edge,
            size,
            colour: [colour[0], colour[1], colour[2]],
        })
    }

    fn strip(&self, lw: u32, lh: u32) -> (u32, u32, u32, u32) {
        let (x0, y0, x1, y1) = shown(lw, lh);
        let (tw, th) = (self.across(x1 - x0), self.across(y1 - y0));
        match self.edge {
            Edge::Top => (0, 0, lw, y0 + th),
            Edge::Bottom => (0, y1 - th, lw, lh),
            Edge::Left => (0, 0, x0 + tw, lh),
            Edge::Right => (x1 - tw, 0, lw, lh),
        }
    }

    fn rest(&self, lw: u32, lh: u32) -> (u32, u32, u32, u32) {
        let (x0, y0, x1, y1) = shown(lw, lh);
        let (tw, th) = (self.across(x1 - x0), self.across(y1 - y0));
        match self.edge {
            Edge::Top => (x0, y0 + th, x1 - x0, y1 - y0 - th),
            Edge::Bottom => (x0, y0, x1 - x0, y1 - y0 - th),
            Edge::Left => (x0 + tw, y0, x1 - x0 - tw, y1 - y0),
            Edge::Right => (x0, y0, x1 - x0 - tw, y1 - y0),
        }
    }

    fn across(&self, n: u32) -> u32 {
        ((n as f32 * self.size).round() as u32).min(n)
    }
}

fn shown(lw: u32, lh: u32) -> (u32, u32, u32, u32) {
    let (ww, wh) = if (lw, lh) == (W, H) {
        (crate::cart::LABEL_W, crate::cart::LABEL_H)
    } else {
        (crate::cart::GB_LABEL_W, crate::cart::GB_LABEL_H)
    };
    let well = ww as f32 / wh as f32;
    if lw as f32 / lh as f32 > well {
        let vw = ((lh as f32 * well).round() as u32).min(lw);
        let x0 = (lw - vw) / 2;
        (x0, 0, x0 + vw, lh)
    } else {
        let vh = ((lw as f32 / well).round() as u32).min(lh);
        let y0 = (lh - vh) / 2;
        (0, y0, lw, y0 + vh)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compose(
    logo: &[u8],
    w: u32,
    h: u32,
    lw: u32,
    lh: u32,
    deep: [u8; 3],
    pale: [u8; 3],
    band: Option<Band>,
) -> Vec<u8> {
    let mut ground = gradient(lw, lh, deep, pale);
    if let Some(b) = band {
        let (x0, y0, x1, y1) = b.strip(lw, lh);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * lw + x) * 4) as usize;
                ground[i..i + 3].copy_from_slice(&b.colour);
            }
        }
    }
    let Some(bounds) = trim(logo, w, h) else {
        return ground;
    };
    let (tw, th) = (bounds.2 - bounds.0, bounds.3 - bounds.1);
    let Some(src) = IntSize::from_wh(tw, th)
        .and_then(|size| Pixmap::from_vec(premultiplied(logo, w, bounds), size))
    else {
        return ground;
    };
    let size = IntSize::from_wh(lw, lh).expect("the label's size is not zero");
    let mut dst = Pixmap::from_vec(ground, size).expect("the gradient is the label's size");
    let (ax, ay, aw, ah) = band.map_or((0, 0, lw, lh), |b| b.rest(lw, lh));
    let (scale, x, y) = placement(aw, ah, tw, th);
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    dst.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &paint,
        Transform::from_row(scale, 0.0, 0.0, scale, x + ax as f32, y + ay as f32),
        None,
    );
    dst.take()
}

fn chunks(png: &[u8]) -> Option<Vec<(&[u8], std::ops::Range<usize>)>> {
    const SIGNATURE: usize = 8;
    if png.len() < SIGNATURE || png[..SIGNATURE] != [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
    {
        return None;
    }
    let mut out = Vec::new();
    let mut at = SIGNATURE;
    while at + 12 <= png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().ok()?) as usize;
        let end = at.checked_add(12)?.checked_add(len)?;
        if end > png.len() {
            return None;
        }
        out.push((&png[at + 4..at + 8], at..end));
        at = end;
    }
    Some(out)
}

fn is_tag(png: &[u8], kind: &[u8], at: &std::ops::Range<usize>) -> bool {
    kind == b"tEXt" && png[at.start + 8..at.end - 4].starts_with(TAG_KEY.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelTag {
    Logo([u8; 3]),
    Text([u8; 3]),
}

pub fn label_tag(png: &[u8]) -> Option<LabelTag> {
    let list = chunks(png)?;
    let (_, at) = list.iter().find(|(kind, at)| is_tag(png, kind, at))?;
    let text = std::str::from_utf8(png.get(at.start + 8 + TAG_KEY.len() + 1..at.end - 4)?).ok()?;
    let (kind, hex) = text.split_once(' ')?;
    let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    match kind {
        "logo" if [r, g, b] == [0; 3] => None,
        "logo" => Some(LabelTag::Logo([r, g, b])),
        "text" => Some(LabelTag::Text([r, g, b])),
        _ => None,
    }
}

pub fn logo_tag(png: &[u8]) -> Option<[u8; 3]> {
    match label_tag(png)? {
        LabelTag::Logo(ground) => Some(ground),
        LabelTag::Text(_) => None,
    }
}

pub fn text_png(rgba: &[u8], w: u32, h: u32, colour: [u8; 3]) -> Vec<u8> {
    let [r, g, b] = colour;
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk(TAG_KEY.to_string(), format!("text {r:02x}{g:02x}{b:02x}"))
            .expect("the tag is valid Latin-1");
        enc.write_header()
            .expect("a PNG header writes into a Vec")
            .write_image_data(rgba)
            .expect("PNG data writes into a Vec");
    }
    out
}

pub fn glance(png: &[u8]) -> Option<Vec<u8>> {
    let (rgba, w, h) = art::decode_png_bytes(png)?;
    let (w, h) = (w as usize, h as usize);
    let mut out = Vec::with_capacity(GLANCE_W * GLANCE_H * 3);
    for row in 0..GLANCE_H {
        let (top, bottom) = (
            row * h / GLANCE_H,
            ((row + 1) * h / GLANCE_H).max(row * h / GLANCE_H + 1),
        );
        for col in 0..GLANCE_W {
            let (left, right) = (
                col * w / GLANCE_W,
                ((col + 1) * w / GLANCE_W).max(col * w / GLANCE_W + 1),
            );
            let mut sum = [0u32; 3];
            for y in top..bottom {
                for p in rgba[(y * w + left) * 4..(y * w + right) * 4].chunks_exact(4) {
                    for (s, c) in sum.iter_mut().zip(p) {
                        *s += u32::from(*c);
                    }
                }
            }
            let cells = ((bottom - top) * (right - left)) as u32;
            out.extend(sum.map(|s| (s / cells) as u8));
        }
    }
    Some(out)
}

pub fn looks_same(a: &[u8], b: &[u8]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| x.abs_diff(*y) <= GLANCE_TOLERANCE)
}

pub fn untagged(png: &[u8]) -> Vec<u8> {
    let Some(list) = chunks(png) else {
        return png.to_vec();
    };
    let mut out = png[..8].to_vec();
    for (kind, at) in &list {
        if !is_tag(png, kind, at) {
            out.extend_from_slice(&png[at.clone()]);
        }
    }
    out
}

pub struct Label {
    logo: Option<(Vec<u8>, u32, u32)>,
    lw: u32,
    lh: u32,
    deep: [u8; 3],
    band: Option<Band>,
    rgba: Vec<u8>,
}

impl Label {
    pub fn from_png(
        png: &[u8],
        deep: [u8; 3],
        platform: Platform,
        band: Option<Band>,
    ) -> Option<Label> {
        let (logo, w, h) = art::decode_png_bytes(png)?;
        let (lw, lh) = size(platform);
        let rgba = compose(&logo, w, h, lw, lh, deep, pale_for(deep), band);
        Some(Label {
            logo: Some((logo, w, h)),
            lw,
            lh,
            deep,
            band,
            rgba,
        })
    }

    pub fn full(png: &[u8], platform: Platform) -> Option<Label> {
        let (art, w, h) = art::decode_png_bytes(png)?;
        let (lw, lh) = size(platform);
        let mut rgba = art::cover_rgba(&art, w, h, lw, lh)?;
        for p in rgba.chunks_exact_mut(4) {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
            p[3] = 255;
        }
        Some(Label {
            logo: None,
            lw,
            lh,
            deep: [0; 3],
            band: None,
            rgba,
        })
    }

    pub fn covered(&self, w: u32, h: u32) -> Option<Vec<u8>> {
        art::cover_rgba(&self.rgba, self.lw, self.lh, w, h)
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub fn size(&self) -> (u32, u32) {
        (self.lw, self.lh)
    }

    pub fn deep(&self) -> Vec<u8> {
        self.deep.to_vec()
    }

    pub fn set_deep(&mut self, deep: &[u8]) {
        let Some((logo, w, h)) = &self.logo else {
            return;
        };
        self.deep = [deep[0], deep[1], deep[2]];
        self.rgba = compose(
            logo,
            *w,
            *h,
            self.lw,
            self.lh,
            self.deep,
            pale_for(self.deep),
            self.band,
        );
    }

    pub fn png(&self) -> Vec<u8> {
        let rgb: Vec<u8> = self
            .rgba
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.lw, self.lh);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            if self.logo.is_some() {
                let [r, g, b] = self.deep;
                enc.add_text_chunk(TAG_KEY.to_string(), format!("logo {r:02x}{g:02x}{b:02x}"))
                    .expect("the tag is valid Latin-1");
            }
            enc.write_header()
                .expect("a PNG header writes into a Vec")
                .write_image_data(&rgb)
                .expect("PNG data writes into a Vec");
        }
        out
    }
}
