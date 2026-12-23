import json
import os
import re

import pyte
from PIL import Image, ImageDraw, ImageFont

FONT_DIR = os.environ.get("HERO_FONT_DIR", "/work/ledge-hero/.tools/fonts/fonts/ttf")
FALLBACK = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
]

BG = (21, 21, 23)
FG = (232, 232, 230)
ANSI = {
    "black": (40, 40, 44), "red": (224, 108, 117), "green": (140, 200, 120), "brown": (229, 192, 123),
    "blue": (97, 175, 239), "magenta": (198, 120, 221), "cyan": (86, 182, 194), "white": (220, 223, 228),
    "brightblack": (110, 110, 120), "brightred": (240, 130, 140), "brightgreen": (160, 220, 140),
    "brightbrown": (240, 210, 140), "brightyellow": (240, 210, 140), "brightblue": (120, 190, 250),
    "brightmagenta": (210, 140, 230), "brightcyan": (110, 200, 210), "brightwhite": (250, 250, 250),
    "yellow": (229, 192, 123),
}

QUAD = {
    0x2596: "LL", 0x2597: "LR", 0x2598: "UL", 0x2599: "UL LL LR", 0x259A: "UL LR", 0x259B: "UL UR LL",
    0x259C: "UL UR LR", 0x259D: "UR", 0x259E: "UR LL", 0x259F: "UR LL LR", 0x2588: "UL UR LL LR",
    0x2580: "UL UR", 0x2584: "LL LR", 0x258C: "UL LL", 0x2590: "UR LR",
}


class DimScreen(pyte.HistoryScreen):
    def select_graphic_rendition(self, *attrs, private=False):
        keep, dim, i = [], None, 0
        attrs = list(attrs) or [0]
        while i < len(attrs):
            a = attrs[i]
            if a in (38, 48) and i + 1 < len(attrs):
                n = 3 if attrs[i + 1] == 5 else 5 if attrs[i + 1] == 2 else 1
                keep.extend(attrs[i:i + n])
                i += n
                continue
            if a == 2:
                dim = True
            elif a in (0, 22):
                dim = False
                keep.append(a)
            elif a in (8, 28):
                pass
            else:
                keep.append(a)
            i += 1
        if keep:
            super().select_graphic_rendition(*keep)
        if dim is not None:
            self.cursor.attrs = self.cursor.attrs._replace(blink=dim)


def load_cast(path):
    lines = open(path, encoding="utf-8").read().splitlines()
    header = json.loads(lines[0])
    out, markers = [], {}
    for l in lines[1:]:
        if not l.strip():
            continue
        t, k, d = json.loads(l)
        if k == "o":
            out.append((t, d))
        elif k == "m":
            markers[d] = t
    return header, out, markers


class Fonts:
    def __init__(self, size):
        self.size = size
        self.main = {
            (False, False): ImageFont.truetype(os.path.join(FONT_DIR, "JetBrainsMono-Regular.ttf"), size),
            (True, False): ImageFont.truetype(os.path.join(FONT_DIR, "JetBrainsMono-Bold.ttf"), size),
            (False, True): ImageFont.truetype(os.path.join(FONT_DIR, "JetBrainsMono-Italic.ttf"), size),
            (True, True): ImageFont.truetype(os.path.join(FONT_DIR, "JetBrainsMono-BoldItalic.ttf"), size),
        }
        self.fallback = [ImageFont.truetype(p, size) for p in FALLBACK if os.path.exists(p)]
        from fontTools.ttLib import TTFont
        self.cmaps = [TTFont(os.path.join(FONT_DIR, "JetBrainsMono-Regular.ttf")).getBestCmap()] + [
            TTFont(p).getBestCmap() for p in FALLBACK if os.path.exists(p)
        ]
        self.cache = {}
        asc, desc = self.main[(False, False)].getmetrics()
        self.cw = size * 0.6
        self.lh = round(size * 1.32)
        self.base = round((self.lh - (asc + desc)) / 2 + asc)

    def pick(self, ch, bold, italic):
        key = (ch, bold, italic)
        if key in self.cache:
            return self.cache[key]
        cp = ord(ch[0])
        f = None
        if cp in self.cmaps[0]:
            f = self.main[(bold, italic)]
        else:
            for cm, ff in zip(self.cmaps[1:], self.fallback):
                if cp in cm:
                    f = ff
                    break
        if f is None:
            f = self.main[(bold, italic)]
        self.cache[key] = f
        return f


def color(v, default):
    if v == "default":
        return default
    if isinstance(v, str) and re.fullmatch(r"[0-9a-fA-F]{6}", v):
        return tuple(int(v[i:i + 2], 16) for i in (0, 2, 4))
    return ANSI.get(v, default)


def mix(a, b, k):
    return tuple(round(a[i] * (1 - k) + b[i] * k) for i in range(3))


class Term:
    def __init__(self, cast_path):
        self.header, self.events, self.markers = load_cast(cast_path)
        self.cols, self.rows = self.header["width"], self.header["height"]
        self.reset()

    def reset(self):
        self.screen = DimScreen(self.cols, self.rows, history=100000, ratio=0.5)
        self.stream = pyte.Stream(self.screen)
        self.i = 0
        self.t = -1.0

    def seek(self, t):
        if t < self.t:
            self.reset()
        while self.i < len(self.events) and self.events[self.i][0] <= t:
            self.stream.feed(self.events[self.i][1])
            self.i += 1
        self.t = t
        return self

    def vbuffer(self):
        return list(self.screen.history.top) + [self.screen.buffer[r] for r in range(self.rows)]

    def lines(self):
        out = []
        for line in self.vbuffer():
            out.append("".join(line[c].data for c in range(self.cols)))
        return out

    def find(self, pattern, below=None):
        lines = self.lines()
        start = 0
        if below:
            anchor = [r for r, l in enumerate(lines) if re.search(below, l)]
            if not anchor:
                return []
            start = anchor[-1] + 1
        rx = re.compile(pattern)
        return [r for r, l in enumerate(lines) if r >= start and rx.search(l)]

    def first_time(self, pattern, after=0.0, before=None, below=None):
        self.reset()
        for t, _ in self.events:
            if t < after:
                continue
            if before is not None and t > before:
                break
            self.seek(t)
            if self.find(pattern, below):
                return t
        return None

    def render(self, fonts, rows=None, pad=(0, 0)):
        buf = self.vbuffer()
        r0, r1 = rows or (len(buf) - self.rows, len(buf))
        W = round(self.cols * fonts.cw) + 2 * pad[0]
        H = (r1 - r0) * fonts.lh + 2 * pad[1]
        img = Image.new("RGB", (W, H), BG)
        d = ImageDraw.Draw(img)
        for r in range(max(r0, 0), min(r1, len(buf))):
            line = buf[r]
            y = pad[1] + (r - r0) * fonts.lh
            c = 0
            while c < self.cols:
                ch = line[c]
                data = ch.data
                wide = c + 1 < self.cols and line[c + 1].data == ""
                fg = color(ch.fg, FG)
                bg = color(ch.bg, BG)
                if ch.reverse:
                    fg, bg = bg, fg
                if ch.blink:
                    fg = mix(fg, bg, 0.45)
                x0 = pad[0] + round(c * fonts.cw)
                x1 = pad[0] + round((c + (2 if wide else 1)) * fonts.cw)
                if bg != BG:
                    d.rectangle([x0, y, x1 - 1, y + fonts.lh - 1], fill=bg)
                if data and data not in (" ", "\xa0"):
                    cp = ord(data[0])
                    if cp in QUAD:
                        mx, my = (x0 + x1) // 2, y + fonts.lh // 2
                        boxes = {"UL": (x0, y, mx, my), "UR": (mx, y, x1, my), "LL": (x0, my, mx, y + fonts.lh), "LR": (mx, my, x1, y + fonts.lh)}
                        for q in QUAD[cp].split():
                            bx = boxes[q]
                            d.rectangle([bx[0], bx[1], bx[2] - 1, bx[3] - 1], fill=fg)
                    elif cp == 0x2500:
                        th = max(1, round(fonts.size / 16))
                        my = y + fonts.lh // 2
                        d.rectangle([x0, my - th // 2, x1 - 1, my - th // 2 + th - 1], fill=fg)
                    elif cp == 0x2502:
                        th = max(1, round(fonts.size / 16))
                        mx = (x0 + x1) // 2
                        d.rectangle([mx - th // 2, y, mx - th // 2 + th - 1, y + fonts.lh - 1], fill=fg)
                    else:
                        f = fonts.pick(data, ch.bold, ch.italics)
                        d.text((x0, y + fonts.base), data, font=f, fill=fg, anchor="ls")
                    if ch.underscore:
                        uy = y + fonts.base + max(2, fonts.size // 10)
                        d.line([x0, uy, x1 - 1, uy], fill=fg, width=max(1, fonts.size // 16))
                    if ch.strikethrough:
                        sy = y + fonts.base - fonts.size // 3
                        d.line([x0, sy, x1 - 1, sy], fill=fg, width=max(1, fonts.size // 16))
                c += 2 if wide else 1
        return img
