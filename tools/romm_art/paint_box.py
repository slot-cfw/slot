import io, pathlib, subprocess
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
OUT = ROOT / "assets/romm"
LOGO = HERE / "nostalgia_logo.svg"
HAND = ROOT / "crates/slot-ui/assets/NoSmear.ttf"
BLACK = "/System/Library/Fonts/Supplemental/Arial Black.ttf"
BOLD = "/System/Library/Fonts/Supplemental/Arial Bold.ttf"
BRAND = "NOSTALGIA BOX"
MODEL = "N-1989"
FROM = "RomM"
BOX_NO = "1"
HOLE = (76, 22)
rng = np.random.default_rng(9)

CARD = np.array((184, 142, 98), float)
KRAFT = np.array((160, 120, 80), float)
INK = (18, 17, 18, 255)
PEN = (22, 22, 26, 255)


def alpha(name):
    return np.asarray(Image.open(OUT / f"{name}.png").convert("RGBA"))[..., 3].astype(float) / 255


def texture(h, w, amount=3.2):
    fine = rng.normal(0, amount, (h, w))
    small = rng.integers(0, 255, (max(1, h // 22), max(1, w // 22))).astype(np.uint8)
    blot = np.asarray(Image.fromarray(small).resize((w, h), Image.BICUBIC)).astype(float)
    flutes = np.sin(np.arange(w) / 2.6 * np.pi) * 0.9
    return (fine + (blot / 255 - 0.5) * 5 + flutes[None, :])[..., None]


def bevel(rgb, mask, light=12, dark=34):
    m = mask > 0.5
    top = np.zeros_like(m)
    top[1:] = m[1:] & ~m[:-1]
    bottom = np.zeros_like(m)
    bottom[:-1] = m[:-1] & ~m[1:]
    side = np.zeros_like(m)
    side[:, 1:] |= m[:, 1:] & ~m[:, :-1]
    side[:, :-1] |= m[:, :-1] & ~m[:, 1:]
    rgb[top] += light
    rgb[bottom] -= dark
    rgb[side] -= 18


def printed(size, fn, wear):
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    fn(ImageDraw.Draw(layer), layer)
    a = np.asarray(layer).astype(float)
    n = rng.uniform(0, 255, (a.shape[0] // 3 + 1, a.shape[1] // 3 + 1)).astype(np.uint8)
    n = np.asarray(Image.fromarray(n).resize((a.shape[1], a.shape[0]), Image.BICUBIC)).astype(float) / 255
    a[..., 3] *= wear[0] + (wear[1] - wear[0]) * n
    return a


def apply(rgb, layer, strength):
    al = layer[..., 3:] / 255 * strength
    rgb[:] = rgb * (1 - al) + layer[..., :3] * al


def logo(size):
    png = subprocess.run(["rsvg-convert", "-w", "120", str(LOGO)], check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA").resize((size, size), Image.LANCZOS)


def body():
    a = alpha("box_body").copy()
    h, w = a.shape
    rgb = np.zeros((h, w, 3)) + CARD
    rgb += texture(h, w)
    t = np.linspace(0, 1, h)
    rgb += (4 - t * 16)[:, None, None]
    top = np.zeros(h)
    top[2:9] = np.linspace(-38, -4, 7)
    rgb += top[:, None, None]

    yy, xx = np.mgrid[0:h, 0:w]
    hx0, hx1, hy0, hy1, r = w // 2 - 34, w // 2 + 34, 9, 25, 6
    cx = np.clip(xx, hx0 + r, hx1 - r)
    cy = np.clip(yy, hy0 + r, hy1 - r)
    hole = ((xx - cx) ** 2 + (yy - cy) ** 2) <= r * r
    hole &= (xx >= hx0) & (xx <= hx1) & (yy >= hy0) & (yy <= hy1)
    grown = np.asarray(Image.fromarray((hole * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5))) > 0
    lip = grown & ~hole
    rgb[lip & (yy > (hy0 + hy1) / 2)] = KRAFT + 10
    rgb[lip & (yy <= (hy0 + hy1) / 2)] -= 30
    rgb[hole] = (20, 18, 18)
    a[hole] = 1

    def art(d, layer):
        d.text((18, 36), BRAND, font=ImageFont.truetype(BLACK, 17), fill=INK)
        layer.alpha_composite(logo(38), (w - 56, 19))
        x0, y0, x1, y1 = 18, 64, w - 18, 136
        d.rectangle((x0, y0, x1, y1), outline=INK, width=1)
        lab = ImageFont.truetype(BOLD, 7)
        y = y0 + 30
        d.line((x0 + 6, y, x1 - 6, y), fill=INK, width=1)
        d.text((x0 + 6, y + 2), "CONTENTS", font=lab, fill=INK)
        mid = (x0 + x1) // 2 + 20
        y = y0 + 56
        d.line((x0 + 6, y, mid - 10, y), fill=INK, width=1)
        d.text((x0 + 6, y + 2), "FROM", font=lab, fill=INK)
        d.line((mid, y, x1 - 6, y), fill=INK, width=1)
        d.text((mid, y + 2), "BOX NO.", font=lab, fill=INK)
        d.text((x0, y1 + 1), MODEL, font=ImageFont.truetype(BLACK, 9), fill=INK)

    apply(rgb, printed((w, h), art, (0.55, 0.95)), 0.88)

    def hand(d, layer):
        f2 = ImageFont.truetype(str(HAND), 16)
        d.text((30, 64 + 56 - 18), FROM, font=f2, fill=PEN)
        d.text(((18 + w - 18) // 2 + 34, 64 + 56 - 18), BOX_NO, font=f2, fill=PEN)

    apply(rgb, printed((w, h), hand, (0.85, 1.0)), 0.92)
    rgb += rng.normal(0, 1.6, (h, w))[..., None]
    bevel(rgb, a)
    a[hole] = 0
    return rgb, a


def inside():
    a = alpha("box_inside")
    h, w = a.shape
    m = a > 0.5
    rows = np.nonzero(m.any(axis=1))[0]
    top, bot = rows.min(), rows.max()
    lt = np.nonzero(m[top])[0].min()
    rt = np.nonzero(m[top])[0].max()
    yy, xx = np.mgrid[0:h, 0:w]
    depth = np.clip((yy - top) / max(1, bot - top), 0, 1)[..., None]
    back = KRAFT * (0.92 - 0.30 * depth ** 1.6)
    left = KRAFT * (0.88 - 0.28 * depth ** 1.6)
    right = KRAFT * (0.86 - 0.28 * depth ** 1.6)
    rgb = np.where((xx < lt + 1)[..., None], left, np.where((xx > rt - 1)[..., None], right, back))
    seam = ((xx == lt + 1) | (xx == rt - 1)) & m
    rgb[seam] -= 8
    rgb += texture(h, w, 2.2)
    edge = m & ~(np.asarray(Image.fromarray((m * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(3))) > 0)
    rgb[edge] = KRAFT * 1.08
    rgb[m & (yy <= top + 1)] = KRAFT * 1.12
    return rgb, a


def lid():
    a = alpha("lid")
    h, w = a.shape
    rgb = np.zeros((h, w, 3)) + CARD
    rgb += texture(h, w)
    top_face = np.zeros((h, w), bool)
    top_face[:50] = True
    rgb[top_face] += 10
    ty = np.clip((np.arange(h) - 14) / 36, 0, 1)
    rgb += np.where(top_face[..., None], (-6 + ty * 8)[:, None, None], 0)
    fy = np.clip((np.arange(h) - 50) / 55, 0, 1)
    rgb += np.where(~top_face[..., None], (2 - fy * 20)[:, None, None], 0)
    for cx in (w // 2 - 70, w // 2 + 70):
        rgb[43:47, cx - 16:cx + 16] = KRAFT
        rgb[43, cx - 16:cx + 16] -= 30
    edge = np.zeros((h, w), bool)
    edge[49:51] = True
    edge &= a > 0.5
    rgb[edge] += 14
    rgb += rng.normal(0, 1.4, (h, w))[..., None]
    bevel(rgb, a, 10, 40)
    return rgb, a


def holes():
    hw, hh = HOLE
    dark = np.zeros((hh, hw, 3)) + (18, 16, 16)
    t = np.linspace(0, 1, hh)[:, None, None]
    lit = KRAFT * (0.62 + 0.18 * t) + rng.normal(0, 2, (hh, hw))[..., None]
    lit[:5] -= np.linspace(30, 0, 5)[:, None, None]
    return (dark, np.ones((hh, hw))), (lit, np.ones((hh, hw)))


def save(rgb, a, name):
    out = np.dstack([np.clip(rgb, 0, 255), a * 255]).astype(np.uint8)
    Image.fromarray(out, "RGBA").save(OUT / f"{name}.png", optimize=True)


painted = {"box_body": body(), "box_inside": inside(), "lid": lid()}
dark, lit = holes()
painted["hole_dark"] = dark
painted["hole_lit"] = lit
for name, layer in painted.items():
    save(*layer, name)
