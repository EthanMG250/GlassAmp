"""Generates README/branding images into assets/branding (+ assets/glassamp.ico).
Needs Pillow and the Poppins/Inter fonts (paths below). Run: python tools/make_branding.py"""
import math, os
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageChops

ROOT = os.path.join(os.path.dirname(__file__), "..")
OUT = os.path.join(ROOT, "assets", "branding")
ICONS = os.path.join(ROOT, "assets", "icons")
os.makedirs(OUT, exist_ok=True)
POP = "/usr/share/fonts/truetype/google-fonts/Poppins-%s.ttf"
INTER = "/usr/share/fonts/opentype/inter/Inter-%s.otf"
def font(path, size): return ImageFont.truetype(path, size)

icon = Image.open(os.path.join(ROOT, "assets", "logo.png")).convert("RGBA")   # 512 glass icon
icon.save(os.path.join(OUT, "glassamp-icon.png"))

# ---------------------------------------------------------------- flat "Amp" icon
def flat_icon(size=512):
    S = size * 4
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    m = int(S * 0.03)
    d.rounded_rectangle((m, m, S - m, S - m), radius=int(S * 0.225), fill=(43, 41, 48, 255))
    heights = [0.25, 0.42, 0.59, 0.37, 0.21]
    bw, gap = S * 0.092, S * 0.032
    total = 5 * bw + 4 * gap; x0 = (S - total) / 2; base = S * 0.70
    for i, h in enumerate(heights):
        x = x0 + i * (bw + gap)
        d.rounded_rectangle((x, base - S * h, x + bw, base), radius=bw / 2, fill=(208, 188, 255, 255))
    return im.resize((size, size), Image.LANCZOS)
amp_icon = flat_icon()
amp_icon.save(os.path.join(OUT, "amp-icon.png"))

# ---------------------------------------------------------------- wordmark logos
def gradient_text(text, fnt, c0, c1, pad=20):
    dummy = Image.new("L", (10, 10)); bb = ImageDraw.Draw(dummy).textbbox((0, 0), text, font=fnt)
    w, h = bb[2] - bb[0] + pad * 2, bb[3] - bb[1] + pad * 2
    mask = Image.new("L", (w, h), 0); ImageDraw.Draw(mask).text((pad - bb[0], pad - bb[1]), text, font=fnt, fill=255)
    grad = Image.new("RGBA", (w, h))
    gp = grad.load()
    for x in range(w):
        t = x / max(1, w - 1)
        col = tuple(int(c0[i] + (c1[i] - c0[i]) * t) for i in range(3)) + (255,)
        for y in range(h): gp[x, y] = col
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0)); out.paste(grad, (0, 0), mask)
    return out

def logo(icon_img, left, right, name, dark_bg, tagline=None):
    f = font(POP % "Bold", 210)
    if dark_bg: a = gradient_text(left, f, (190, 170, 255), (120, 170, 255)) if left else None; b_col = (245, 240, 250)
    else:       a = gradient_text(left, f, (96, 60, 220), (40, 110, 200)) if left else None; b_col = (30, 28, 40)
    b = gradient_text(right, f, b_col, b_col)
    H = 440
    ic = icon_img.resize((380, 380), Image.LANCZOS)
    parts_w = (a.width if a else 0) + b.width
    W = 40 + 380 + 20 + parts_w - (40 if a else 0) + 40
    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    canvas.alpha_composite(ic, (40, (H - 380) // 2))
    x = 40 + 380 + 10
    cy = H // 2
    if a:
        canvas.alpha_composite(a, (x, cy - a.height // 2 - 6)); x += a.width - 40
    canvas.alpha_composite(b, (x, cy - b.height // 2 - 6))
    canvas.save(os.path.join(OUT, name))
logo(icon, "Glass", "Amp", "glassamp-logo-dark.png", True)
logo(icon, "Glass", "Amp", "glassamp-logo-light.png", False)
logo(amp_icon, None, "Amp", "amp-logo-dark.png", True)
logo(amp_icon, None, "Amp", "amp-logo-light.png", False)
# default single-file logo (works on both light and dark GitHub themes: gradient text, no white)
def logo_neutral():
    f = font(POP % "Bold", 210)
    a = gradient_text("Glass", f, (150, 120, 255), (90, 150, 245)); b = gradient_text("Amp", f, (90, 150, 245), (60, 190, 210))
    H = 440; ic = icon.resize((380, 380), Image.LANCZOS)
    W = 40 + 380 + 10 + a.width - 40 + b.width + 40
    c = Image.new("RGBA", (W, H), (0, 0, 0, 0)); c.alpha_composite(ic, (40, 30))
    x = 430; c.alpha_composite(a, (x, H // 2 - a.height // 2 - 6)); c.alpha_composite(b, (x + a.width - 40, H // 2 - b.height // 2 - 6))
    c.save(os.path.join(OUT, "glassamp-logo.png"))
logo_neutral()

# ---------------------------------------------------------------- banner 1280x640
def banner():
    W, H = 1280, 640
    bg = Image.new("RGB", (W, H))
    px = bg.load()
    for y in range(H):
        for x in range(W):
            t = (x / W * 0.6 + y / H * 0.4)
            px[x, y] = (int(22 + 26 * t), int(14 + 20 * t), int(52 + 40 * (1 - t)))
    blobs = Image.new("RGB", (W, H), (0, 0, 0)); d = ImageDraw.Draw(blobs)
    for cx, cy, r, col in [(180, 140, 330, (140, 70, 255)), (1120, 520, 360, (30, 150, 235)), (760, 90, 230, (230, 70, 170)), (330, 560, 240, (50, 200, 190))]:
        d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=col)
    blobs = blobs.filter(ImageFilter.GaussianBlur(130))
    bg = ImageChops.screen(bg, Image.eval(blobs, lambda v: int(v * 0.85))).convert("RGBA")
    # frosted glass card
    cx0, cy0, cx1, cy1 = 40, 130, 1240, 510
    mask = Image.new("L", (W, H), 0); ImageDraw.Draw(mask).rounded_rectangle((cx0, cy0, cx1, cy1), radius=70, fill=255)
    frost = bg.filter(ImageFilter.GaussianBlur(26))
    frost = Image.blend(frost, Image.new("RGBA", (W, H), (255, 255, 255, 255)), 0.10)
    sh = Image.new("RGBA", (W, H), (0, 0, 0, 0)); ImageDraw.Draw(sh).rounded_rectangle((cx0, cy0 + 22, cx1, cy1 + 22), radius=70, fill=(0, 0, 0, 120))
    bg.alpha_composite(sh.filter(ImageFilter.GaussianBlur(28)))
    bg.paste(frost, (0, 0), mask)
    rim = Image.new("RGBA", (W, H), (0, 0, 0, 0)); rd = ImageDraw.Draw(rim)
    rd.rounded_rectangle((cx0, cy0, cx1, cy1), radius=70, outline=(255, 255, 255, 90), width=3)
    rd.arc((cx0 + 4, cy0 + 4, cx0 + 4 + 140, cy0 + 4 + 140), 180, 270, fill=(255, 255, 255, 220), width=4)
    x_a, x_b = cx0 + 74, cx1 - 120
    for k in range(60):
        xa = x_a + (x_b - x_a) * k / 60; xb = x_a + (x_b - x_a) * (k + 1) / 60
        rd.line((xa, cy0 + 4, xb, cy0 + 4), fill=(255, 255, 255, int(190 * (1 - k / 60) ** 1.5)), width=4)
    bg.alpha_composite(rim)
    # content
    ic = icon.resize((250, 250), Image.LANCZOS); bg.alpha_composite(ic, (cx0 + 70, cy0 + 65))
    f = font(POP % "Bold", 128)
    t1 = gradient_text("Glass", f, (205, 190, 255), (150, 190, 255)); t2 = gradient_text("Amp", f, (245, 240, 252), (245, 240, 252))
    tx = cx0 + 340; ty = cy0 + 40
    bg.alpha_composite(t1, (tx, ty)); bg.alpha_composite(t2, (tx + t1.width - 28, ty))
    d = ImageDraw.Draw(bg)
    d.text((tx + 6, ty + 175), "Liquid glass music player  ·  glass off, and it's just Amp", font=font(INTER % "Medium", 27), fill=(235, 230, 245, 235))
    chips = ["10-band EQ", "MIDI piano roll", "Spotify mode", "Discord presence", ".gat themes"]
    x = tx + 6; y = ty + 235; cf = font(INTER % "SemiBold", 19)
    for c in chips:
        w = d.textlength(c, font=cf) + 30
        chip = Image.new("RGBA", (int(w), 40), (0, 0, 0, 0)); cd = ImageDraw.Draw(chip)
        cd.rounded_rectangle((0, 0, int(w) - 1, 39), radius=20, fill=(255, 255, 255, 38), outline=(255, 255, 255, 90), width=2)
        cd.text((15, 8), c, font=cf, fill=(250, 246, 255, 255))
        bg.alpha_composite(chip, (int(x), int(y))); x += w + 10
    bg.convert("RGB").save(os.path.join(OUT, "banner.png"))
banner()

# ---------------------------------------------------------------- icon sheet
def icon_sheet():
    names = sorted(os.listdir(ICONS)); cols = 8; cell = 140
    rows = (len(names) + cols - 1) // cols
    W, H = cols * cell + 80, rows * cell + 200
    bg = Image.new("RGBA", (W, H), (24, 20, 44, 255))
    blob = Image.new("RGBA", (W, H), (0, 0, 0, 0)); bd = ImageDraw.Draw(blob)
    bd.ellipse((-150, -150, 450, 350), fill=(130, 80, 255, 140)); bd.ellipse((W - 450, H - 350, W + 100, H + 100), fill=(30, 150, 230, 120))
    bg.alpha_composite(blob.filter(ImageFilter.GaussianBlur(90)))
    d = ImageDraw.Draw(bg)
    d.text((40, 36), "Every icon is its own PNG", font=font(POP % "Bold", 44), fill=(245, 240, 252, 255))
    d.text((40, 100), "assets/icons  ·  white on transparent  ·  tinted at runtime, so no font glyphs and no boxes", font=font(INTER % "Medium", 21), fill=(200, 192, 220, 255))
    f = font(INTER % "Medium", 15)
    for i, n in enumerate(names):
        x, y = 40 + (i % cols) * cell, 170 + (i // cols) * cell
        card = Image.new("RGBA", (cell - 16, cell - 16), (0, 0, 0, 0)); cd = ImageDraw.Draw(card)
        cd.rounded_rectangle((0, 0, cell - 17, cell - 17), radius=26, fill=(255, 255, 255, 26), outline=(255, 255, 255, 60), width=2)
        bg.alpha_composite(card, (x, y))
        im = Image.open(os.path.join(ICONS, n)).convert("RGBA").resize((64, 64), Image.LANCZOS)
        bg.alpha_composite(im, (x + (cell - 16 - 64) // 2, y + 16))
        label = n[:-4].replace("_", " ")
        tw = d.textlength(label, font=f); d.text((x + (cell - 16 - tw) / 2, y + 90), label, font=f, fill=(215, 208, 232, 255))
    bg.convert("RGB").save(os.path.join(OUT, "icon-set.png"))
icon_sheet()

# ---------------------------------------------------------------- credits art for Claude (sparkle in a circle, own design)
def claude_mark(size=256):
    S = size * 4; im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.ellipse((0, 0, S - 1, S - 1), fill=(79, 55, 139, 255)); d.ellipse((S * 0.02, S * 0.02, S * 0.98, S * 0.98), outline=(208, 188, 255, 255), width=int(S * 0.02))
    sp = Image.open(os.path.join(ICONS, "theme.png")).convert("RGBA").resize((int(S * 0.55), int(S * 0.55)), Image.LANCZOS)
    tinted = Image.new("RGBA", sp.size, (208, 188, 255, 255)); tinted.putalpha(sp.getchannel("A"))
    im.alpha_composite(tinted, ((S - sp.width) // 2, (S - sp.height) // 2))
    im.resize((size, size), Image.LANCZOS).save(os.path.join(OUT, "claude-credit.png"))
claude_mark()
Image.open(os.path.join(ROOT, "assets", "ethanmg250.png")).convert("RGBA").resize((256, 256), Image.LANCZOS).save(os.path.join(OUT, "ethanmg250.png"))

# ---------------------------------------------------------------- .ico for the exe / installers
sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
icon.save(os.path.join(ROOT, "assets", "glassamp.ico"), sizes=sizes)
print("branding done:", sorted(os.listdir(OUT)))
