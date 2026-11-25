"""Draw the V1 icons K1 to K16 (design note docs/design/v1-layout-mods-theme.md, 12.1).

Each icon is drawn twice, on a 32 x 32 grid and on a 16 x 16 grid, with no smoothing.
A 1 px dark outline is added around the shape at the end, so that the icon reads on
the night panel (#18233a) and on a light panel (#f2efe6).

Run:  python3 icons.py [out_dir] [sheet_path]
Defaults: ../ui/static/art/icons and art/icons-sheet.png (relative to this folder).
"""

import os
import sys

from PIL import Image, ImageDraw

# The night palette (ui/src/app.css) and the colours of the art (prototype/web/*.webp).
P = {
    "k": "#0b111c",  # outline (--bg-deep)
    "n": "#2b3a5c",  # line (--line)
    "m": "#1f2d4a",  # dark body (--panel-2)
    "s": "#3f5480",  # slate body
    "S": "#5f78aa",  # slate light
    "d": "#93a2c2",  # dim (--dim)
    "w": "#e6ecf8",  # text (--text)
    "A": "#5ee0c0",  # accent (--accent)
    "a": "#2fa58c",  # accent dark
    "h": "#b4f4e4",  # accent light (lens, highlight)
    "o": "#ffc56b",  # amber (--st-question, the lit monitor of the art)
    "O": "#d98f3a",  # amber dark
    "b": "#a0643e",  # wood (office floor and desk of the art)
    "B": "#c98a52",  # wood light
    "v": "#6e432b",  # wood dark
    "r": "#ff7a90",  # danger (--danger)
    "g": "#6fd08c",  # ok (--ok)
    "u": "#5aa9f2",  # blue (--st-working)
    "f": "#f5d2b4",  # skin (agent art)
    "F": "#d9a98a",  # skin shade
    "x": "#101826",  # screen (--bg)
}


def rgba(c):
    c = P[c]
    return (int(c[1:3], 16), int(c[3:5], 16), int(c[5:7], 16), 255)


class C:
    """A small canvas with pixel primitives. Coordinates are inclusive."""

    def __init__(self, n):
        self.n = n
        self.im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.im)

    def px(self, x, y, c):
        if 0 <= x < self.n and 0 <= y < self.n:
            self.im.putpixel((x, y), rgba(c) if c else (0, 0, 0, 0))

    def rect(self, x0, y0, x1, y1, c):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.px(x, y, c)

    def frame(self, x0, y0, x1, y1, c):
        self.rect(x0, y0, x1, y0, c)
        self.rect(x0, y1, x1, y1, c)
        self.rect(x0, y0, x0, y1, c)
        self.rect(x1, y0, x1, y1, c)

    def line(self, pts, c):
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            dx, dy = abs(x1 - x0), -abs(y1 - y0)
            sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
            err = dx + dy
            while True:
                self.px(x0, y0, c)
                if x0 == x1 and y0 == y1:
                    break
                e2 = 2 * err
                if e2 >= dy:
                    err += dy
                    x0 += sx
                if e2 <= dx:
                    err += dx
                    y0 += sy

    def poly(self, pts, c):
        self.d.polygon(pts, fill=rgba(c))

    def disc(self, cx, cy, r, c):
        """A filled circle; cx, cy may be half values."""
        for y in range(self.n):
            for x in range(self.n):
                if (x - cx) ** 2 + (y - cy) ** 2 <= r * r:
                    self.px(x, y, c)

    def ring(self, cx, cy, r0, r1, c):
        for y in range(self.n):
            for x in range(self.n):
                if r0 * r0 <= (x - cx) ** 2 + (y - cy) ** 2 <= r1 * r1:
                    self.px(x, y, c)

    def get(self, x, y):
        return self.im.getpixel((x, y))[3] > 0

    def outline(self, c="k"):
        """Add a 1 px outline (4 neighbours) around every opaque pixel."""
        n = self.n
        add = []
        for y in range(n):
            for x in range(n):
                if self.get(x, y):
                    continue
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    xx, yy = x + dx, y + dy
                    if 0 <= xx < n and 0 <= yy < n and self.get(xx, yy):
                        add.append((x, y))
                        break
        for x, y in add:
            self.px(x, y, c)


def dashed(c, pts, col, on=3, off=2, w=1):
    """A dashed polyline: `on` pixels drawn, `off` pixels left out."""
    path = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        steps = max(abs(x1 - x0), abs(y1 - y0))
        for i in range(steps):
            t = i / steps
            path.append((round(x0 + (x1 - x0) * t), round(y0 + (y1 - y0) * t)))
    for i, (x, y) in enumerate(path):
        if i % (on + off) < on:
            c.rect(x, y, x + w - 1, y + w - 1, col)


# ---------------------------------------------------------------- 32 x 32


def k1_32(c):  # door sign with a logo square
    c.rect(15, 2, 16, 3, "d")  # nail
    c.line([(15, 4), (7, 11)], "d")
    c.line([(16, 4), (24, 11)], "d")
    c.rect(3, 11, 28, 26, "S")
    c.rect(3, 11, 28, 11, "A")  # teal top edge, as the trim of the office
    c.rect(4, 26, 28, 26, "s")
    c.rect(5, 13, 26, 24, "m")
    c.rect(7, 15, 12, 20, "A")
    c.rect(9, 17, 10, 18, "a")
    c.rect(7, 15, 12, 15, "h")
    c.rect(15, 15, 24, 16, "d")
    c.rect(15, 19, 21, 20, "d")
    c.rect(7, 22, 18, 22, "n")


def head(c, cx, top, hair, shirt, shade, big=False):
    w = 5 if big else 4  # half width of the head
    hh = 9 if big else 8
    # shoulders
    c.rect(cx - w - 3, top + hh + 1, cx + w + 2, top + hh + 8, shirt)
    c.rect(cx - w - 3, top + hh + 1, cx - w - 2, top + hh + 1, None)
    c.rect(cx + w + 1, top + hh + 1, cx + w + 2, top + hh + 1, None)
    c.rect(cx + w, top + hh + 2, cx + w + 2, top + hh + 8, shade)
    # neck
    c.rect(cx - 1, top + hh, cx, top + hh + 1, "F")
    # face
    c.rect(cx - w, top + 2, cx + w - 1, top + hh - 1, "f")
    c.rect(cx - w + 1, top + hh - 1, cx + w - 2, top + hh - 1, "f")
    c.rect(cx - w, top + hh - 1, cx - w, top + hh - 1, None)
    c.rect(cx + w - 1, top + hh - 1, cx + w - 1, top + hh - 1, None)
    c.rect(cx + w - 2, top + 3, cx + w - 1, top + hh - 2, "F")
    # hair
    c.rect(cx - w + 1, top, cx + w - 2, top, hair)
    c.rect(cx - w, top + 1, cx + w - 1, top + 2, hair)
    c.rect(cx - w, top + 3, cx - w, top + 4, hair)
    # eyes
    c.px(cx - 2, top + 5, "k")
    c.px(cx + 1, top + 5, "k")


def k2_32(c):  # three heads in a row
    head(c, 7, 7, "v", "u", "s")
    head(c, 25, 7, "O", "o", "O")
    # the middle one is in front: an outline between them
    tmp = C(32)
    head(tmp, 16, 4, "k", "A", "a", big=True)
    tmp.outline()
    c.im.alpha_composite(tmp.im)
    head(c, 16, 4, "n", "A", "a", big=True)
    c.rect(16 - 6, 4 + 18, 16 + 5, 4 + 18, "a")


def k3_32(c):  # speech bubble with 3 lines
    c.rect(3, 4, 28, 21, "w")
    c.rect(2, 5, 29, 20, "w")
    c.rect(3, 21, 28, 21, "d")
    c.rect(29, 6, 29, 20, "d")
    c.poly([(7, 21), (13, 21), (6, 28)], "w")
    c.line([(12, 22), (7, 27)], "d")
    c.rect(7, 8, 24, 9, "n")
    c.rect(7, 12, 21, 13, "n")
    c.rect(7, 16, 16, 17, "a")


def k4_32(c):  # the tower, 3 floors
    c.rect(15, 1, 16, 3, "d")
    c.px(15, 1, "r")
    c.px(16, 1, "r")
    c.rect(7, 4, 24, 6, "A")
    c.rect(7, 6, 24, 6, "a")
    c.rect(8, 7, 23, 29, "s")
    c.rect(8, 7, 9, 29, "S")
    c.rect(22, 7, 23, 29, "n")
    for i, fy in enumerate((8, 15, 22)):
        if i > 0:
            c.rect(8, fy - 1, 23, fy - 1, "n")
        lit = [("o", "x", "o"), ("x", "o", "o"), ("o", "o", "x")][i]
        for j, wx in enumerate((11, 15, 19)):
            c.rect(wx, fy + 1, wx + 1, fy + 3, lit[j])
            if lit[j] == "o":
                c.px(wx, fy + 1, "w")
    c.rect(14, 26, 17, 29, "v")
    c.rect(14, 26, 17, 26, "b")
    c.rect(4, 30, 27, 30, "n")


def folder(c, x, y, w, h, body, shade, tab, edge):
    c.rect(x, y, x + 8, y + 2, "k")
    c.rect(x + 1, y + 1, x + 7, y + 2, tab)
    c.rect(x, y + 2, x + w, y + h, "k")
    c.rect(x + 1, y + 3, x + w - 1, y + h - 1, body)
    c.rect(x + 1, y + 3, x + w - 1, y + 3, edge)
    c.rect(x + 1, y + h - 1, x + w - 1, y + h - 1, shade)


def k5_32(c):  # stack of 3 folders
    folder(c, 9, 2, 21, 13, "v", "k", "v", "b")
    folder(c, 5, 8, 21, 13, "b", "v", "b", "B")
    folder(c, 1, 14, 21, 14, "o", "O", "o", "w")
    c.rect(6, 22, 15, 23, "O")


def desk(c, monitor=True):
    # iso desk top: L(2,17) T(12,12) R(30,21) B(20,26), 2 px thick, 3 legs
    c.rect(2, 19, 3, 24, "m")
    c.rect(19, 28, 20, 30, "m")
    c.rect(28, 22, 29, 26, "m")
    c.poly([(2, 17), (20, 26), (20, 28), (2, 19)], "v")
    c.poly([(20, 26), (30, 21), (30, 23), (20, 28)], "O")
    c.poly([(2, 17), (12, 12), (30, 21), (20, 26)], "b")
    c.line([(2, 17), (12, 12), (30, 21)], "B")
    c.line([(3, 18), (20, 26)], "B")
    if monitor:
        c.line([(15, 16), (15, 19)], "n")  # neck
        c.line([(16, 16), (16, 19)], "m")
        c.poly([(12, 20), (14, 19), (19, 21), (17, 22)], "n")  # foot
        c.poly([(9, 3), (22, 9), (22, 19), (9, 13)], "k")  # bezel
        c.poly([(10, 5), (21, 10), (21, 17), (10, 12)], "o")  # screen
        c.line([(10, 5), (21, 10)], "w")
        c.line([(10, 12), (21, 17)], "O")
        c.line([(10, 6), (10, 11)], "B")


def k6_32(c):  # isometric desk with a monitor
    desk(c)
    c.poly([(21, 23), (25, 21), (28, 22), (24, 24)], "k")  # keyboard
    c.line([(23, 23), (25, 22)], "d")


def k7_32(c):  # organisation chart: 1 box above 2
    c.rect(15, 11, 16, 15, "d")
    c.rect(7, 15, 24, 16, "d")
    c.rect(7, 15, 8, 19, "d")
    c.rect(23, 15, 24, 19, "d")
    c.rect(10, 2, 21, 10, "A")
    c.rect(10, 2, 21, 2, "h")
    c.rect(10, 10, 21, 10, "a")
    c.rect(13, 5, 18, 6, "a")
    for x in (2, 18):
        c.rect(x, 20, x + 11, 28, "S")
        c.rect(x, 20, x + 11, 20, "d")
        c.rect(x, 28, x + 11, 28, "s")
        c.rect(x + 3, 23, x + 8, 24, "s")


def k8_32(c):  # board with 3 cards
    c.rect(1, 3, 30, 26, "b")
    c.rect(1, 3, 30, 3, "B")
    c.rect(3, 5, 28, 24, "m")
    c.rect(3, 5, 28, 5, "k")
    c.rect(4, 27, 5, 30, "v")
    c.rect(26, 27, 27, 30, "v")
    for x, col, sh in ((5, "w", "d"), (13, "o", "O"), (21, "A", "a")):
        c.rect(x, 8, x + 5, 16, col)
        c.rect(x, 16, x + 5, 16, sh)
        c.rect(x + 1, 11, x + 4, 11, "n")
        c.rect(x + 1, 13, x + 3, 13, "n")
        c.px(x + 2, 7, "r")
        c.px(x + 3, 7, "r")
    c.rect(5, 18, 10, 22, "w")
    c.rect(5, 22, 10, 22, "d")
    c.rect(6, 20, 9, 20, "n")


def monitor(c, screen="x"):
    c.rect(2, 3, 29, 23, "s")
    c.rect(2, 3, 29, 3, "S")
    c.rect(2, 23, 29, 23, "n")
    c.rect(4, 5, 27, 21, "k")
    c.rect(5, 6, 26, 20, screen)
    c.rect(14, 24, 17, 26, "n")
    c.rect(9, 27, 22, 29, "s")
    c.rect(9, 27, 22, 27, "S")


def k9_32(c):  # monitor with a prompt >_
    monitor(c)
    c.line([(8, 9), (11, 12), (8, 15)], "A")
    c.line([(9, 9), (12, 12), (9, 15)], "A")
    c.rect(14, 14, 19, 15, "A")
    c.rect(5, 6, 26, 6, "m")


def k10_32(c):  # hourglass
    c.rect(5, 2, 26, 4, "b")
    c.rect(5, 2, 26, 2, "B")
    c.rect(5, 27, 26, 29, "b")
    c.rect(5, 27, 26, 27, "B")
    c.rect(5, 29, 26, 29, "v")
    c.rect(6, 5, 7, 26, "v")
    c.rect(24, 5, 25, 26, "v")
    c.poly([(9, 5), (22, 5), (17, 15), (17, 16), (22, 26), (9, 26), (14, 16), (14, 15)], "n")
    c.poly([(10, 6), (21, 6), (16, 15), (16, 16), (21, 25), (10, 25), (15, 16), (15, 15)], "d")
    # sand
    c.poly([(12, 10), (19, 10), (16, 14), (15, 14)], "o")
    c.rect(15, 15, 16, 21, "o")
    c.poly([(11, 25), (15, 20), (16, 20), (20, 25)], "o")
    c.line([(12, 25), (19, 25)], "O")
    c.line([(10, 6), (12, 9)], "w")


def k11_32(c):  # monitor with a crack
    monitor(c, screen="m")
    c.line([(15, 6), (14, 9), (17, 12), (13, 15), (16, 18), (15, 20)], "w")
    c.line([(17, 12), (21, 11), (24, 13)], "w")
    c.line([(13, 15), (9, 16), (7, 19)], "w")
    c.line([(14, 9), (10, 8)], "d")
    c.line([(16, 18), (20, 19)], "d")
    c.px(18, 12, "r")
    c.px(12, 15, "r")
    c.px(15, 10, "r")


def k12_32(c):  # empty desk with a dotted outline of a monitor
    desk(c, monitor=False)
    return lambda c: dashed(c, [(9, 3), (22, 9), (22, 19), (9, 13), (9, 3)], "d", on=2, off=2)


def k13_32(c):  # monitor that is off, with a power sign
    monitor(c, screen="m")
    c.ring(15.5, 13.5, 4.0, 5.6, "d")
    c.rect(13, 6, 18, 10, "m")
    c.rect(15, 7, 16, 13, "d")
    c.rect(5, 6, 9, 6, "n")


def k14_32(c):  # clipboard with a magnifying glass
    c.rect(3, 4, 22, 29, "b")
    c.rect(3, 4, 22, 4, "B")
    c.rect(5, 7, 20, 27, "w")
    c.rect(5, 27, 20, 27, "d")
    c.rect(8, 2, 17, 6, "s")
    c.rect(8, 2, 17, 2, "S")
    c.rect(11, 3, 14, 3, "k")
    for y, w in ((10, 11), (13, 9), (16, 11), (19, 6)):
        c.rect(7, y, 7 + w, y, "n")
    # magnifying glass
    c.line([(24, 23), (29, 28)], "v")
    c.line([(25, 23), (30, 28)], "v")
    c.line([(24, 24), (29, 29)], "v")
    c.line([(25, 24), (30, 29)], "b")
    c.disc(20.5, 18.5, 6.4, "S")
    c.disc(20.5, 18.5, 4.4, "h")
    c.rect(18, 15, 19, 15, "w")
    c.px(17, 16, "w")
    c.rect(19, 21, 23, 21, "A")


def k15_32(c):  # dotted square with a plus sign
    c.rect(14, 9, 17, 22, "A")
    c.rect(9, 14, 22, 17, "A")
    c.rect(14, 9, 17, 9, "h")
    c.rect(9, 14, 13, 14, "h")
    c.rect(18, 14, 22, 14, "h")
    return lambda c: dashed(c, [(2, 2), (28, 2), (28, 28), (2, 28), (2, 2)], "S", on=4, off=3, w=2)


def k16_32(c):  # puzzle piece
    c.rect(3, 9, 22, 28, "A")
    c.rect(11, 7, 14, 8, "A")  # top neck
    c.disc(12.5, 4.5, 3.2, "A")  # top knob
    c.rect(23, 17, 24, 20, "A")  # right neck
    c.disc(26.5, 18.5, 3.2, "A")  # right knob
    c.rect(3, 17, 4, 20, None)  # left hole
    c.disc(6.5, 18.5, 2.7, None)
    c.rect(11, 27, 14, 28, None)  # bottom hole
    c.disc(12.5, 24.5, 2.7, None)
    shade(c)


def shade(c):
    """Light on the top and left edges, shade on the right and bottom edges."""
    n = c.n
    for y in range(n):
        for x in range(n):
            if c.get(x, y):
                if y == 0 or x == 0 or not c.get(x, y - 1) or not c.get(x - 1, y):
                    c.px(x, y, "h")
                elif (x + 1 < n and not c.get(x + 1, y)) or (y + 1 < n and not c.get(x, y + 1)):
                    c.px(x, y, "a")


# ---------------------------------------------------------------- 16 x 16


def k1_16(c):
    c.px(7, 1, "d")
    c.px(8, 1, "d")
    c.line([(6, 2), (4, 4)], "d")
    c.line([(9, 2), (11, 4)], "d")
    c.rect(1, 5, 14, 13, "S")
    c.rect(1, 5, 14, 5, "A")
    c.rect(2, 6, 13, 12, "m")
    c.rect(3, 7, 5, 9, "A")
    c.px(4, 8, "a")
    c.rect(7, 7, 11, 7, "d")
    c.rect(7, 9, 10, 9, "d")


def head16(c, cx, top, hair, shirt):
    c.rect(cx - 2, top + 6, cx + 2, top + 9, shirt)
    c.rect(cx - 1, top + 1, cx + 1, top + 4, "f")
    c.rect(cx - 2, top + 2, cx + 2, top + 4, "f")
    c.rect(cx - 2, top + 1, cx + 2, top + 1, hair)
    c.rect(cx - 1, top, cx + 1, top, hair)
    c.rect(cx - 1, top + 5, cx + 1, top + 5, "F")


def k2_16(c):
    head16(c, 3, 4, "v", "u")
    head16(c, 12, 4, "O", "o")
    tmp = C(16)
    head16(tmp, 7, 2, "k", "A")
    tmp.rect(5, 8, 10, 12, "A")
    tmp.outline()
    c.im.alpha_composite(tmp.im)
    head16(c, 7, 2, "n", "A")
    c.rect(5, 8, 10, 12, "A")
    c.rect(5, 12, 10, 12, "a")


def k3_16(c):
    c.rect(1, 2, 14, 10, "w")
    c.rect(1, 10, 14, 10, "d")
    c.rect(3, 11, 5, 11, "w")
    c.rect(3, 12, 4, 12, "w")
    c.px(3, 13, "w")
    c.rect(3, 4, 11, 4, "n")
    c.rect(3, 6, 10, 6, "n")
    c.rect(3, 8, 7, 8, "a")


def k4_16(c):
    c.px(7, 0, "d")
    c.rect(3, 1, 12, 2, "A")
    c.rect(4, 3, 11, 14, "s")
    c.rect(4, 3, 4, 14, "S")
    c.rect(11, 3, 11, 14, "n")
    c.rect(4, 7, 11, 7, "n")
    c.rect(4, 11, 11, 11, "n")
    for y, lit in ((4, "ox o"), (8, "xo o"), (12, "o x ")):
        for j, x in enumerate((6, 8)):
            c.px(x, y, "o" if lit[j * 2] == "o" else "x")
            c.px(x, y + 1, "o" if lit[j * 2] == "o" else "x")
    c.rect(7, 13, 8, 14, "v")


def k5_16(c):
    for x, y, body, tab in ((5, 1, "v", "v"), (3, 4, "b", "b"), (1, 7, "o", "o")):
        c.rect(x, y, x + 4, y + 1, "k")
        c.rect(x + 1, y + 1, x + 3, y + 1, tab)
        c.rect(x, y + 1, x + 10, y + 7, "k")
        c.rect(x + 1, y + 2, x + 9, y + 6, body)
    c.rect(2, 9, 10, 9, "w")
    c.rect(2, 13, 10, 13, "O")


def k6_16(c, monitor=True):
    c.rect(1, 10, 1, 12, "m")
    c.rect(9, 14, 9, 15, "m")
    c.rect(14, 11, 14, 13, "m")
    c.poly([(1, 9), (9, 13), (9, 14), (1, 10)], "v")
    c.poly([(9, 13), (15, 10), (15, 11), (9, 14)], "O")
    c.poly([(1, 9), (6, 6), (15, 10), (9, 13)], "b")
    c.line([(1, 9), (6, 6), (15, 10)], "B")
    if monitor:
        c.rect(7, 9, 7, 10, "n")
        c.poly([(4, 1), (11, 4), (11, 9), (4, 6)], "k")
        c.poly([(5, 3), (10, 5), (10, 8), (5, 6)], "o")
        c.line([(5, 3), (10, 5)], "w")


def k7_16(c):
    c.rect(7, 5, 8, 7, "d")
    c.rect(3, 7, 12, 7, "d")
    c.rect(3, 7, 3, 9, "d")
    c.rect(12, 7, 12, 9, "d")
    c.rect(5, 1, 10, 4, "A")
    c.rect(5, 1, 10, 1, "h")
    c.rect(1, 10, 6, 14, "S")
    c.rect(9, 10, 14, 14, "S")
    c.rect(1, 10, 6, 10, "d")
    c.rect(9, 10, 14, 10, "d")


def k8_16(c):
    c.rect(0, 1, 15, 12, "b")
    c.rect(1, 2, 14, 11, "m")
    c.rect(2, 14, 2, 15, "v")
    c.rect(13, 14, 13, 15, "v")
    c.rect(2, 13, 2, 13, "v")
    c.rect(13, 13, 13, 13, "v")
    for x, col in ((2, "w"), (6, "o"), (10, "A")):
        c.rect(x, 3, x + 3, 7, col)
        c.rect(x + 1, 5, x + 2, 5, "n")
    c.rect(2, 8, 5, 10, "w")


def mon16(c, screen="x"):
    c.rect(1, 1, 14, 11, "s")
    c.rect(1, 1, 14, 1, "S")
    c.rect(2, 2, 13, 10, "k")
    c.rect(3, 3, 12, 9, screen)
    c.rect(7, 12, 8, 13, "n")
    c.rect(4, 14, 11, 14, "s")


def k9_16(c):
    mon16(c)
    c.line([(4, 4), (6, 6), (4, 8)], "A")
    c.rect(7, 8, 10, 8, "A")


def k10_16(c):
    c.rect(2, 0, 13, 1, "b")
    c.rect(2, 14, 13, 15, "b")
    c.rect(3, 2, 3, 13, "v")
    c.rect(12, 2, 12, 13, "v")
    c.poly([(5, 2), (10, 2), (8, 7), (8, 8), (10, 13), (5, 13), (7, 8), (7, 7)], "d")
    c.rect(6, 4, 9, 4, "o")
    c.rect(7, 5, 8, 5, "o")
    c.rect(7, 7, 8, 10, "o")
    c.rect(6, 11, 9, 13, "o")
    c.rect(5, 13, 10, 13, "O")


def k11_16(c):
    mon16(c, screen="m")
    c.line([(7, 3), (6, 5), (9, 6), (6, 8), (7, 9)], "w")
    c.line([(9, 6), (11, 5)], "w")
    c.px(8, 6, "r")
    c.px(5, 5, "d")


def k12_16(c):
    k6_16(c, monitor=False)

    def post(c):
        for x, y in ((4, 1), (6, 2), (8, 3), (10, 4), (11, 6), (11, 8), (9, 8), (7, 7), (5, 6), (4, 4)):
            c.px(x, y, "d")
    return post


def k13_16(c):
    mon16(c, screen="m")
    for dy, row in enumerate(("..##..", "#.##.#", "#.##.#", "#....#", ".####.")):
        for dx, ch in enumerate(row):
            if ch == "#":
                c.px(5 + dx, 4 + dy, "d")


def k14_16(c):
    c.rect(1, 2, 11, 15, "b")
    c.rect(2, 4, 10, 14, "w")
    c.rect(4, 1, 8, 3, "s")
    c.rect(3, 6, 8, 6, "n")
    c.rect(3, 8, 7, 8, "n")
    c.rect(3, 10, 6, 10, "n")
    c.line([(12, 12), (15, 15)], "v")
    c.line([(13, 12), (15, 14)], "v")
    c.disc(10.5, 9.5, 3.6, "S")
    c.disc(10.5, 9.5, 2.2, "h")
    c.px(10, 8, "w")


def k15_16(c):
    c.rect(7, 4, 8, 11, "A")
    c.rect(4, 7, 11, 8, "A")

    def post(c):
        for i in range(1, 15):
            if i % 4 < 2:
                for a, b in ((i, 1), (i, 14), (1, i), (14, i)):
                    c.px(a, b, "S")
    return post


def k16_16(c):
    c.rect(1, 5, 11, 14, "A")
    c.rect(6, 4, 7, 4, "A")
    c.rect(5, 1, 8, 3, "A")
    c.rect(12, 9, 12, 10, "A")
    c.rect(13, 8, 14, 11, "A")
    c.rect(1, 9, 2, 10, None)
    c.rect(6, 13, 7, 14, None)
    shade(c)


ICONS = [
    ("panel-office-header", k1_32, k1_16),
    ("panel-agents", k2_32, k2_16),
    ("panel-team-activity", k3_32, k3_16),
    ("panel-building", k4_32, k4_16),
    ("panel-floors", k5_32, k5_16),
    ("panel-office-room", k6_32, k6_16),
    ("panel-hierarchy", k7_32, k7_16),
    ("panel-task-board", k8_32, k8_16),
    ("panel-terminal", k9_32, k9_16),
    ("state-slow", k10_32, k10_16),
    ("state-broken", k11_32, k11_16),
    ("state-missing", k12_32, k12_16),
    ("state-off", k13_32, k13_16),
    ("state-review", k14_32, k14_16),
    ("state-empty", k15_32, k15_16),
    ("mod-default", k16_32, k16_16),
]


def render(fn, n):
    c = C(n)
    post = fn(c)
    c.outline()
    if post:  # parts drawn after the outline (dashed lines with no outline)
        post(c)
    return c.im


# A 3 x 5 font for the labels of the contact sheet only (not in the icons).
DIG = {
    "0": "111101101101111", "1": "010110010010111", "2": "111001111100111",
    "3": "111001111001111", "4": "101101111001001", "5": "111100111001111",
    "6": "111100111101111", "7": "111001001001001", "8": "111101111101111",
    "9": "111101111001111", "K": "101101110101101",
}


def label(im, x, y, s, col, k=2):
    for ch in s:
        g = DIG[ch]
        for i, bit in enumerate(g):
            if bit == "1":
                for yy in range(k):
                    for xx in range(k):
                        im.putpixel((x + (i % 3) * k + xx, y + (i // 3) * k + yy), col)
        x += 4 * k


def sheet(imgs, path):
    """Each cell: label, the 32 px and 16 px icons at 1x, then both at 4x; dark and light rows."""
    cw, ch = 16 + 128 + 8 + 64 + 16, 176
    cols = 4
    rows = (len(imgs) + cols - 1) // cols
    W, H = cols * cw, rows * ch * 2
    out = Image.new("RGBA", (W, H), (0, 0, 0, 255))
    for band, bg, fg in ((0, (0x18, 0x23, 0x3a, 255), (0x93, 0xa2, 0xc2, 255)),
                         (1, (0xf2, 0xef, 0xe6, 255), (0x2b, 0x3a, 0x5c, 255))):
        oy = band * rows * ch
        out.paste(bg, (0, oy, W, oy + rows * ch))
        for i, (i32, i16) in enumerate(imgs):
            x0 = (i % cols) * cw + 16
            y0 = oy + (i // cols) * ch + 12
            label(out, x0, y0, "K%d" % (i + 1), fg)
            out.alpha_composite(i32, (x0, y0 + 16))
            out.alpha_composite(i16, (x0 + 40, y0 + 16))
            out.alpha_composite(i32.resize((128, 128), Image.NEAREST), (x0, y0 + 40))
            out.alpha_composite(i16.resize((64, 64), Image.NEAREST), (x0 + 136, y0 + 40))
    out.convert("RGB").save(path, optimize=True)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    out_dir = sys.argv[1] if len(sys.argv) > 1 else os.path.join(here, "..", "ui", "static", "art", "icons")
    sheet_path = sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, "art", "icons-sheet.png")
    os.makedirs(out_dir, exist_ok=True)
    imgs = []
    for name, f32, f16 in ICONS:
        a, b = render(f32, 32), render(f16, 16)
        a.save(os.path.join(out_dir, name + "-32.png"), optimize=True)
        b.save(os.path.join(out_dir, name + "-16.png"), optimize=True)
        imgs.append((a, b))
    sheet(imgs, sheet_path)
    print("wrote", len(imgs) * 2, "icons to", out_dir, "and", sheet_path)


if __name__ == "__main__":
    main()
