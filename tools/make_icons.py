"""Generates assets/icons/*.png (white on transparent, 128px). The app tints them at runtime.
Run: python tools/make_icons.py   (needs Pillow)"""
import math, os
from PIL import Image, ImageDraw
S, K = 128, 4
W = (255, 255, 255, 255)
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "icons")
os.makedirs(OUT, exist_ok=True)

def canvas():
    im = Image.new("RGBA", (S * K, S * K), (0, 0, 0, 0))
    return im, ImageDraw.Draw(im)
def P(pts): return [(x * K, y * K) for x, y in pts]
def dot(d, x, y, r): d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], fill=W)
def line(d, pts, w=9):
    d.line(P(pts), fill=W, width=int(w * K), joint="curve")
    for x, y in (pts[0], pts[-1]): dot(d, x, y, w / 2)
    for x, y in pts[1:-1]: dot(d, x, y, w / 2)
def poly(d, pts, round_w=0):
    d.polygon(P(pts), fill=W)
    if round_w:
        line(d, pts + [pts[0]], round_w)
def ring(d, cx, cy, r, w=9):
    d.ellipse([(cx - r) * K, (cy - r) * K, (cx + r) * K, (cy + r) * K], outline=W, width=int(w * K))
def rrect(d, box, r, fill=False, w=9):
    b = [v * K for v in box]
    if fill: d.rounded_rectangle(b, radius=r * K, fill=W)
    else: d.rounded_rectangle(b, radius=r * K, outline=W, width=int(w * K))
def save(name, im):
    im.resize((S, S), Image.LANCZOS).save(os.path.join(OUT, name + ".png"))
def arc(d, cx, cy, r, a0, a1, w=8):
    d.arc([(cx - r) * K, (cy - r) * K, (cx + r) * K, (cy + r) * K], a0, a1, fill=W, width=int(w * K))
def star(d, cx, cy, r):
    k = 0.28
    poly(d, [(cx, cy - r), (cx + r * k, cy - r * k), (cx + r, cy), (cx + r * k, cy + r * k), (cx, cy + r), (cx - r * k, cy + r * k), (cx - r, cy), (cx - r * k, cy - r * k)])

icons = {}
def icon(name):
    def deco(fn):
        im, d = canvas(); fn(d); save(name, im); return fn
    return deco

@icon("close")
def _(d): line(d, [(38, 38), (90, 90)], 11); line(d, [(90, 38), (38, 90)], 11)
@icon("minimize")
def _(d): line(d, [(34, 64), (94, 64)], 11)
@icon("maximize")
def _(d): rrect(d, (36, 36, 92, 92), 9, w=10)
@icon("restore")
def _(d):
    rrect(d, (30, 48, 80, 98), 8, w=9); line(d, [(48, 40), (48, 30), (98, 30), (98, 80), (90, 80)], 9)
@icon("play")
def _(d): poly(d, [(46, 30), (46, 98), (100, 64)], 10)
@icon("pause")
def _(d): rrect(d, (36, 30, 56, 98), 8, fill=True); rrect(d, (72, 30, 92, 98), 8, fill=True)
@icon("prev")
def _(d): rrect(d, (28, 30, 42, 98), 6, fill=True); poly(d, [(98, 30), (98, 98), (50, 64)], 8)
@icon("next")
def _(d): rrect(d, (86, 30, 100, 98), 6, fill=True); poly(d, [(30, 30), (30, 98), (78, 64)], 8)
@icon("shuffle")
def _(d):
    line(d, [(22, 42), (50, 42), (78, 86), (96, 86)], 9); line(d, [(22, 86), (50, 86), (78, 42), (96, 42)], 9)
    poly(d, [(92, 28), (114, 42), (92, 56)]); poly(d, [(92, 72), (114, 86), (92, 100)])
@icon("repeat")
def _(d):
    line(d, [(26, 66), (26, 46), (88, 46)], 9); poly(d, [(84, 30), (108, 46), (84, 62)])
    line(d, [(102, 62), (102, 82), (40, 82)], 9); poly(d, [(44, 66), (20, 82), (44, 98)])
@icon("repeat_one")
def _(d):
    line(d, [(26, 66), (26, 46), (88, 46)], 9); poly(d, [(84, 30), (108, 46), (84, 62)])
    line(d, [(102, 62), (102, 82), (40, 82)], 9); poly(d, [(44, 66), (20, 82), (44, 98)])
    line(d, [(55, 60), (64, 54), (64, 74)], 6)
@icon("volume")
def _(d):
    poly(d, [(24, 52), (42, 52), (64, 32), (64, 96), (42, 76), (24, 76)], 6)
    arc(d, 62, 64, 22, -50, 50, 8); arc(d, 62, 64, 40, -50, 50, 8)
@icon("more")
def _(d):
    for y in (28, 64, 100): dot(d, 64, y, 9)
@icon("search")
def _(d): ring(d, 54, 54, 26, 10); line(d, [(74, 74), (100, 100)], 11)
@icon("plus")
def _(d): line(d, [(64, 28), (64, 100)], 11); line(d, [(28, 64), (100, 64)], 11)
@icon("minus")
def _(d): line(d, [(28, 64), (100, 64)], 11)
@icon("folder")
def _(d):
    rrect(d, (22, 44, 106, 98), 8, w=9); line(d, [(24, 50), (24, 34), (52, 34), (62, 46)], 9)
@icon("edit")
def _(d): line(d, [(80, 30), (98, 48), (52, 94), (30, 98), (34, 76), (80, 30)], 8); line(d, [(68, 42), (86, 60)], 7)
@icon("trash")
def _(d):
    line(d, [(26, 40), (102, 40)], 9); line(d, [(52, 40), (52, 28), (76, 28), (76, 40)], 8)
    line(d, [(36, 46), (42, 100), (86, 100), (92, 46)], 8); line(d, [(56, 56), (57, 88)], 7); line(d, [(72, 56), (71, 88)], 7)
@icon("import")
def _(d): line(d, [(64, 24), (64, 78)], 10); line(d, [(40, 56), (64, 82), (88, 56)], 10); line(d, [(28, 100), (100, 100)], 10)
@icon("export")
def _(d): line(d, [(64, 84), (64, 30)], 10); line(d, [(40, 54), (64, 28), (88, 54)], 10); line(d, [(28, 100), (100, 100)], 10)
@icon("now")
def _(d):
    for x, y0 in ((30, 56), (50, 30), (70, 46), (90, 66)): rrect(d, (x, y0, x + 14, 98), 7, fill=True)
@icon("songs")
def _(d):
    dot(d, 44, 90, 16); line(d, [(58, 90), (58, 30)], 9)
    poly(d, [(58, 30), (96, 44), (96, 62), (58, 48)], 4)
@icon("playlist")
def _(d):
    for y in (34, 64, 94):
        line(d, [(52, y), (104, y)], 9); dot(d, 28, y, 7)
@icon("album")
def _(d): ring(d, 64, 64, 40, 9); dot(d, 64, 64, 11)
@icon("spotify")
def _(d):
    ring(d, 64, 64, 44, 8)
    arc(d, 64, 84, 36, 212, 328, 9); arc(d, 64, 84, 26, 212, 328, 8); arc(d, 64, 84, 16, 212, 328, 7)
@icon("theme")
def _(d): star(d, 52, 72, 34); star(d, 94, 34, 16); star(d, 100, 92, 12)
@icon("settings")
def _(d):
    ring(d, 64, 64, 26, 10)
    for i in range(8):
        a = i * math.pi / 4; c, s = math.cos(a), math.sin(a)
        x0, y0, x1, y1 = 64 + c * 28, 64 + s * 28, 64 + c * 44, 64 + s * 44
        line(d, [(x0, y0), (x1, y1)], 14)
@icon("piano")
def _(d):
    rrect(d, (20, 32, 108, 96), 9, w=9)
    for x in (42, 64, 86): line(d, [(x, 60), (x, 94)], 6)
    for x in (36, 58, 80): rrect(d, (x, 34, x + 12, 66), 3, fill=True)
@icon("heart")
def _(d):
    pts = []
    for i in range(0, 360, 4):
        t = math.radians(i)
        x = 16 * math.sin(t) ** 3
        y = 13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t)
        pts.append((64 + x * 3.3, 60 - y * 3.3))
    poly(d, pts)
@icon("link")
def _(d):
    rrect(d, (14, 44, 74, 84), 20, w=10); rrect(d, (54, 44, 114, 84), 20, w=10)
@icon("eq")
def _(d):
    for x, ky in ((34, 78), (64, 46), (94, 68)):
        line(d, [(x, 24), (x, 104)], 8); dot(d, x, ky, 13)
@icon("cider")
def _(d):
    # a plain fruit with a stem and a leaf (generic, not any company's logo)
    d.ellipse([(30) * K, (42) * K, (100) * K, (112) * K], fill=W)
    d.ellipse([(52) * K, (36) * K, (116) * K, (106) * K], fill=W)
    line(d, [(66, 40), (68, 22)], 8)
    poly(d, [(72, 30), (100, 16), (96, 40)])
@icon("mini")
def _(d):
    rrect(d, (18, 26, 110, 102), 12, w=9); rrect(d, (58, 60, 98, 90), 6, fill=True)
@icon("expand")
def _(d):
    line(d, [(26, 54), (26, 26), (54, 26)], 9); line(d, [(102, 74), (102, 102), (74, 102)], 9); line(d, [(30, 30), (60, 60)], 9); line(d, [(98, 98), (68, 68)], 9)
@icon("pin")
def _(d):
    poly(d, [(44, 24), (84, 24), (78, 56), (98, 74), (30, 74), (50, 56)]); line(d, [(64, 74), (64, 108)], 9)
print("icons:", len(os.listdir(OUT)))
