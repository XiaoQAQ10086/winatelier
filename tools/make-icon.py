"""Draw the WinAtelier app icon and export every asset the build needs.

Design (v8): a "liquid glass" Windows logo — four luminous, rounded glass
panes in the classic 2×2 window grid floating over an azure-to-indigo
liquid gradient tile. Each pane has a saturated light-azure frosted body
(so it stays vivid instead of turning milky grey), a soft inner glow, a
slanted highlight, a bright white glass rim and a deep-blue cast shadow,
plus one wide specular sweep across the whole logo.

Outputs (relative to the repo root):
  crates/wa-ui/assets/winatelier.ico         multi-size exe + tray icon
  crates/wa-ui/assets/winatelier-256.png     preview / store listing
  crates/wa-ui/assets/winatelier-64.rgba     raw RGBA for the iced window icon
  crates/wa-ui/assets/winatelier.rc          resource script (embedded by build.rs)
  docs/app-icon.png                          1024 master preview
  docs/app-icon-sizes.png                    contact sheet 128…16 px (light)
  docs/app-icon-sizes-dark.png               contact sheet 128…16 px (dark)

Run: python tools/make-icon.py
"""

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "crates" / "wa-ui" / "assets"
ASSETS.mkdir(parents=True, exist_ok=True)

S = 2048  # working canvas (2x the 1024 master for clean antialiasing)
MASTER = 1024


def lerp(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(len(a)))


def liquid_tile(size):
    """Diagonal 4-stop azure gradient with soft coloured liquid light blobs."""
    g = 384
    stops = [
        (0.00, (0x4F, 0xBC, 0xFF)),
        (0.35, (0x14, 0x7A, 0xFF)),
        (0.70, (0x0A, 0x40, 0xD4)),
        (1.00, (0x12, 0x14, 0x88)),
    ]

    def base(t):
        for i in range(len(stops) - 1):
            t0, c0 = stops[i]
            t1, c1 = stops[i + 1]
            if t <= t1:
                return lerp(c0, c1, (t - t0) / (t1 - t0))
        return stops[-1][1]

    blobs = [
        # (cx, cy, radius, color, strength)
        (0.18, 0.10, 0.52, (0xCF, 0xF3, 0xFF), 0.42),
        (0.88, 0.12, 0.42, (0x7C, 0xE6, 0xFF), 0.24),
        (0.90, 0.90, 0.56, (0x7C, 0x5C, 0xFF), 0.40),
        (0.10, 0.94, 0.50, (0x3C, 0xCF, 0xFF), 0.26),
        (0.52, 0.55, 0.34, (0x6F, 0xB4, 0xFF), 0.12),
    ]
    small = Image.new("RGB", (g, g))
    px = small.load()
    for y in range(g):
        fy = y / (g - 1)
        for x in range(g):
            fx = x / (g - 1)
            c = base((fx * 0.78 + fy) / 1.78)
            for cx, cy, rad, col, strength in blobs:
                d2 = (fx - cx) ** 2 + (fy - cy) ** 2
                w = strength * math.exp(-d2 / (rad * rad))
                if w > 0.002:
                    c = lerp(c, col, min(w, 1.0))
            px[x, y] = c
    return small.resize((size, size), Image.BICUBIC)


def rounded_mask(box, radius):
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle(box, radius=radius, fill=255)
    return mask


def clipped_to(layer, mask):
    """Multiply a layer's alpha by an `L` mask (keeps RGB, clips edges)."""
    layer.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
    return layer


def solid_mask(mask, color):
    """RGBA layer of a flat colour shaped by an `L` mask."""
    layer = Image.new("RGBA", (S, S), color)
    layer.putalpha(mask)
    return layer


def pane_gradient(size, top, bottom, top_a, bottom_a):
    """Vertical frosted-glass fill: saturated light azure, slightly denser at
    the top so the pane reads as a lit block of glass, not a white film."""
    g = 128
    small = Image.new("RGBA", (g, g))
    px = small.load()
    for y in range(g):
        t = y / (g - 1)
        a = round(top_a + (bottom_a - top_a) * t)
        c = lerp(top, bottom, t)
        for x in range(g):
            px[x, y] = (c[0], c[1], c[2], a)
    return small.resize((size, size), Image.BICUBIC)


def build_master():
    margin = 44
    radius = 470
    box = (margin, margin, S - margin, S - margin)
    tile_mask = rounded_mask(box, radius)

    canvas = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    canvas.paste(liquid_tile(S).convert("RGBA"), (0, 0), tile_mask)

    # --- glassy tile sheen ---------------------------------------------------
    sweep = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(sweep)
    sd.ellipse((-260, -820, 1900, 620), fill=(255, 255, 255, 60))
    sd.ellipse((-100, 1220, 2100, 2300), fill=(170, 230, 255, 44))
    sweep = sweep.filter(ImageFilter.GaussianBlur(90))
    canvas.alpha_composite(clipped_to(sweep, tile_mask))

    rim = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(rim).rounded_rectangle(
        (margin + 9, margin + 9, S - margin - 9, S - margin - 9),
        radius=radius - 10,
        outline=(255, 255, 255, 130),
        width=10,
    )
    rim = rim.filter(ImageFilter.GaussianBlur(1.2))
    canvas.alpha_composite(clipped_to(rim, tile_mask))

    # --- Windows logo: 2×2 liquid glass panes --------------------------------
    pane = 520
    gap = 104
    x0 = (S - (pane * 2 + gap)) // 2
    y0 = x0
    pane_radius = 92
    panes = [
        (x0, y0),
        (x0 + pane + gap, y0),
        (x0, y0 + pane + gap),
        (x0 + pane + gap, y0 + pane + gap),
    ]

    panes_union = Image.new("L", (S, S), 0)
    pud = ImageDraw.Draw(panes_union)
    for px_, py_ in panes:
        pud.rounded_rectangle(
            (px_, py_, px_ + pane, py_ + pane), radius=pane_radius, fill=255
        )

    # Cast shadows fall on the tile only (not on neighbouring panes).
    shadow_mask = Image.new("L", (S, S), 0)
    smd = ImageDraw.Draw(shadow_mask)
    for px_, py_ in panes:
        smd.rounded_rectangle(
            (px_, py_ + 46, px_ + pane, py_ + pane + 46),
            radius=pane_radius,
            fill=175,
        )
    shadows = solid_mask(shadow_mask, (2, 14, 64, 255)).filter(ImageFilter.GaussianBlur(46))
    canvas.alpha_composite(clipped_to(shadows, tile_mask))

    for i, (px_, py_) in enumerate(panes):
        pbox = (px_, py_, px_ + pane, py_ + pane)
        pmask = Image.new("L", (S, S), 0)
        ImageDraw.Draw(pmask).rounded_rectangle(pbox, radius=pane_radius, fill=255)

        # 1) Frosted body: saturated light-azure gradient over the tile.
        body = Image.new("RGBA", (pane, pane))
        body.alpha_composite(
            pane_gradient(pane, (222, 244, 255), (118, 192, 255), 224, 168)
        )
        if i == 0:
            # Top-left pane catches a little more light.
            body.alpha_composite(Image.new("RGBA", (pane, pane), (255, 255, 255, 20)))
        layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        layer.paste(body, (px_, py_))
        canvas.alpha_composite(clipped_to(layer, pmask))

        # 2) Soft inner top glow (light entering through the upper glass edge).
        glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        ImageDraw.Draw(glow).rounded_rectangle(
            (px_ + 26, py_ + 22, px_ + pane - 26, py_ + 120),
            radius=52,
            fill=(255, 255, 255, 120),
        )
        glow = glow.filter(ImageFilter.GaussianBlur(34))
        canvas.alpha_composite(clipped_to(glow, pmask))

        # 3) Slanted liquid highlight across the upper-left of the pane.
        gloss = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        ImageDraw.Draw(gloss).polygon(
            [
                (px_ + 20, py_ + 250),
                (px_ + 330, py_ + 20),
                (px_ + 486, py_ + 20),
                (px_ + 120, py_ + 320),
            ],
            fill=(255, 255, 255, 86),
        )
        gloss = gloss.filter(ImageFilter.GaussianBlur(24))
        canvas.alpha_composite(clipped_to(gloss, pmask))

        # 4) Bright glass rim + thin deep-blue outer edge for definition.
        edge = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        ImageDraw.Draw(edge).rounded_rectangle(
            (px_ + 12, py_ + 12, px_ + pane - 12, py_ + pane - 12),
            radius=pane_radius - 12,
            outline=(255, 255, 255, 240),
            width=16,
        )
        edge = edge.filter(ImageFilter.GaussianBlur(1.6))
        canvas.alpha_composite(clipped_to(edge, pmask))

        outer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        ImageDraw.Draw(outer).rounded_rectangle(
            pbox, radius=pane_radius, outline=(8, 44, 140, 150), width=8
        )
        canvas.alpha_composite(clipped_to(outer, pmask))

    # 5) One wide diagonal specular sweep across all panes, fading downward.
    streak = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    std = ImageDraw.Draw(streak)
    std.polygon(
        [
            (x0 - 220, y0 + 560),
            (x0 + 900, y0 - 260),
            (x0 + 1080, y0 - 260),
            (x0 - 40, y0 + 560),
        ],
        fill=(255, 255, 255, 74),
    )
    std.polygon(
        [
            (x0 + 420, y0 + 1500),
            (x0 + 1640, y0 + 320),
            (x0 + 1760, y0 + 420),
            (x0 + 540, y0 + 1600),
        ],
        fill=(255, 255, 255, 56),
    )
    streak = streak.filter(ImageFilter.GaussianBlur(40))
    alpha = ImageChops.multiply(streak.getchannel("A"), panes_union)
    fade = Image.new("L", (1, S))
    fp = fade.load()
    for y in range(S):
        t = y / (S - 1)
        fp[0, y] = round(255 * max(0.0, 1.0 - t * 0.72))
    fade = fade.resize((S, S))
    alpha = ImageChops.multiply(alpha, fade)
    canvas.alpha_composite(solid_mask(alpha, (255, 255, 255, 255)))

    return canvas.resize((MASTER, MASTER), Image.LANCZOS)


def main():
    master = build_master()
    master.save(ROOT / "docs" / "app-icon.png")

    sizes = [256, 128, 64, 48, 32, 24, 16]
    frames = {size: master.resize((size, size), Image.LANCZOS) for size in sizes}
    frames[256].save(ASSETS / "winatelier-256.png")

    ico_path = ASSETS / "winatelier.ico"
    frames[256].save(
        ico_path,
        format="ICO",
        sizes=[(s, s) for s in sizes],
        append_images=[frames[s] for s in sizes[1:]],
    )

    rgba = frames[64].convert("RGBA").tobytes()
    assert len(rgba) == 64 * 64 * 4
    (ASSETS / "winatelier-64.rgba").write_bytes(rgba)

    # Release builds embed the elevated manifest; debug/test builds use the
    # icon-only script so `cargo test` still runs from a normal terminal.
    (ASSETS / "winatelier.rc").write_text(
        '1 ICON "assets/winatelier.ico"\n', encoding="ascii"
    )
    (ASSETS / "winatelier-admin.rc").write_text(
        '1 ICON "assets/winatelier.ico"\n1 24 "assets/winatelier.manifest"\n',
        encoding="ascii",
    )

    sheets = (
        ("app-icon-sizes.png", (236, 240, 246, 255)),
        ("app-icon-sizes-dark.png", (18, 22, 30, 255)),
    )
    for name, bg in sheets:
        sheet = Image.new("RGBA", (760, 280), bg)
        x = 24
        for size in [128, 64, 48, 32, 24, 16]:
            sheet.alpha_composite(frames[size], (x, 32))
            x += size + 24
        sheet.save(ROOT / "docs" / name)

    print("icon written:", ico_path, ico_path.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
