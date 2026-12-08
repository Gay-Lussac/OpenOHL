#!/usr/bin/env python3
"""Write the drawings of the terrain, background, coordinate-system and LiDAR windows'
help pages (docs/images/terrain/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/terrain_figures.py            # writes docs/images/terrain/
    python3 -I tools/terrain_figures.py OUT --theme light|dark [--fit 760]
                                                   # copies with one palette forced

The drawings are invented sketches (no real line, no real survey), schematic and not to
scale. Palette, style and helpers are the theory manual's (tools/theory_figures.py, itself
on the glossary's): colours as CSS custom properties switched by `prefers-color-scheme`,
every drawing paints its own background, system fonts only, nothing external loaded.
Labels use the user guide's words for the windows' settings: after a change of a page or
a setting's name, change them here and run the script again.
"""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig = tf.Fig


# =====================================================================================
# Build from LiDAR: the lowest point of each cell
# =====================================================================================
def lowest_per_cell():
    f = Fig("lowest-per-cell", 860, 414, "The lowest point of each cell",
            "A cut through the ground. Ground-class points scatter a little above and below "
            "the true ground; one point is kept in each square cell of the cell size, the "
            "lowest, and the surface is the triangles between the points kept. On even ground "
            "it follows the ground; where points scatter or a narrow ridge lies inside a cell "
            "the surface lies below the highest points by up to their spread.")
    f.text(20, 26, "Build from LiDAR keeps the lowest ground-class point of each cell", "t")
    x0, x1, base = 60, 800, 250
    rnd = random.Random(7)

    def true_ground(x):
        z = 30 * math.sin((x - x0) / 160) + 0.08 * (x - x0)
        if 520 < x < 560:                       # a narrow ridge, narrower than a cell
            z += 22 * math.sin(math.pi * (x - 520) / 40)
        return base - z

    pts = [(x, true_ground(x)) for x in range(x0, x1 + 1, 4)]
    f.poly(pts, "gnd")
    cell = 74
    kept = []
    for k, cx in enumerate(range(x0, x1, cell)):
        f.path(f"M{cx},{base - 120} L{cx},{base + 70}", "dash")
        cell_pts = []
        for j in range(6):
            x = cx + 6 + j * (cell - 12) / 5 + rnd.uniform(-3, 3)
            z = true_ground(x) + rnd.uniform(-7, 7)
            cell_pts.append((x, z))
        low = max(cell_pts, key=lambda p: p[1])     # screen y down: lowest = largest y
        for p in cell_pts:
            if p is low:
                continue
            f.dot(p[0], p[1], 2.6, "muted")
        f.dot(low[0], low[1], 4.2, "acc")
        kept.append(low)
    f.path(f"M{x1},{base - 120} L{x1},{base + 70}", "dash")
    f.poly(kept, "acc")
    f.hdim2(x0 + cell, x0 + 2 * cell, base + 84, "cell (default 1 m)", above=True)
    f.label(540, true_ground(540) - 2, 600, 92, "a ridge inside one cell: lost", "")
    f.text(60, 360, "the ground-class points", "lab")
    f.dot(52, 356, 2.6, "muted")
    f.dot(250, 356, 4.2, "acc")
    f.text(258, 360, "the point kept in its cell; the line: the surface between them", "lab")
    f.text(60, 384, "grey line: the real ground. The surface lies on the lowest points:", "lab")
    f.text(60, 400, "on the unsafe side for a clearance to it by up to the points' spread in a cell",
           "lab")
    return f


# =====================================================================================
# The longest side: no ground across gaps
# =====================================================================================
def longest_side():
    f = Fig("longest-side", 860, 380, "The longest side of a triangle",
            "Ground points seen from above with a gap in the data (a lake, a building, a strip "
            "not flown). The triangles between the points are kept only when none of their "
            "sides is longer than the longest side: across the gap they are left out, and "
            "there is no ground there. Shorter: more holes; longer: ground invented across "
            "the gap.")
    f.text(20, 26, "Longest side: triangles with a longer side are left out (no ground there)",
           "t")
    rnd = random.Random(3)
    for panel, (ox, limit, title) in enumerate(((40, 70, "longest side 50 m"),
                                                (450, 1000, "longest side 10 000 m"))):
        f.text(ox + 185, 58, title, "c")
        grid = {}
        for i in range(8):
            for j in range(7):
                if 3 <= i <= 5 and 2 <= j <= 4:     # the gap: no points
                    continue
                grid[(i, j)] = (ox + 20 + i * 48 + rnd.uniform(-8, 8),
                                80 + j * 40 + rnd.uniform(-8, 8))
        pts = list(grid.values())
        # a simple triangulation of the grid: neighbours in rows and columns
        tris = []
        for i in range(7):
            for j in range(6):
                a, b, c, d = (grid.get((i, j)), grid.get((i + 1, j)), grid.get((i, j + 1)),
                              grid.get((i + 1, j + 1)))
                for t in ((a, b, c), (b, d, c)):
                    if all(t):
                        tris.append(t)
        # across the gap: long triangles joining its edges
        q = [grid[(2, 1)], grid[(6, 1)], grid[(6, 5)], grid[(2, 5)]]
        tris.append((q[0], q[1], q[3]))
        tris.append((q[1], q[2], q[3]))
        for t in tris:
            longest = max(math.dist(t[k], t[(k + 1) % 3]) for k in range(3))
            kept = longest <= limit + 20
            if kept:
                f.poly(list(t), "fa", close=True)
            f.poly(list(t), "thin" if kept else "dash", close=True)
        for p in pts:
            f.dot(p[0], p[1], 2.6, "ink")
        if panel == 0:
            f.text(ox + 205, 212, "no ground", "c lab")
        else:
            f.text(ox + 205, 212, "ground invented", "c lab")
    f.text(430, 360, "shaded: the triangles kept, the ground; dashed: left out", "c lab")
    return f


# =====================================================================================
# Near the line only: the corridor
# =====================================================================================
def near_the_line():
    f = Fig("near-the-line", 860, 330, "Near the line only",
            "The line seen from above: structures and the spans' chords between them. Near "
            "the line only reads the points within the corridor, a band of the model's "
            "corridor half width (60 m by default) each side of every chord; the points "
            "outside it are not read. Unticked, the whole cloud is read.")
    f.text(20, 26, "Near the line only: the points within ± the corridor of every span's chord",
           "t")
    towers = [(80, 200), (260, 170), (440, 190), (620, 150), (800, 165)]
    w = 46
    for (xa, ya), (xb, yb) in zip(towers, towers[1:]):
        dx, dy = xb - xa, yb - ya
        n = math.hypot(dx, dy)
        nx, ny = -dy / n * w, dx / n * w
        f.poly([(xa + nx, ya + ny), (xb + nx, yb + ny), (xb - nx, yb - ny), (xa - nx, ya - ny)],
               "", "fill:var(--fill);stroke:none", close=True)
    for (xa, ya) in towers:
        f.arc(xa, ya, w, 0, 360, "", "fill:var(--fill);stroke:none", n=48)
    rnd = random.Random(11)
    for _ in range(260):
        x, y = rnd.uniform(40, 840), rnd.uniform(60, 300)
        inside = any(_seg_dist((x, y), a, b) <= w for a, b in zip(towers, towers[1:]))
        f.dot(x, y, 1.8 if inside else 1.4, "ink" if inside else "muted")
    f.poly(towers, "wire")
    for x, y in towers:
        f.add(f'<rect class="box" x="{x - 6}" y="{y - 6}" width="12" height="12"/>')
    xa, ya = towers[2]
    f.arrow(xa, ya, xa, ya - w, "acc", 1.4, 7)
    f.text(xa + 8, ya - w / 2, "corridor half width (60 m)", "lab")
    f.text(430, 318, "dark points: read; grey: left out. The band is the same one the model "
           "builds its ground from", "c lab")
    return f


def _seg_dist(p, a, b):
    (px, py), (ax, ay), (bx, by) = p, a, b
    dx, dy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - ax - t * dx, py - ay - t * dy)


# =====================================================================================
# Where an image lies: the world file
# =====================================================================================
def world_file():
    f = Fig("world-file", 860, 400, "Where an image lies: its world file",
            "A north-up image of pixels. Its world file holds six numbers: the pixel width, "
            "two rotation terms (zero for a north-up image), the pixel height (negative: rows "
            "go south), and the easting and northing of the centre of the upper-left pixel. "
            "The image then covers from that corner, half a pixel out, its width times the "
            "pixel width east and its height times the pixel height south.")
    f.text(20, 26, "A world file places a north-up image: six numbers", "t")
    ox, oy, px, n = 90, 96, 34, 7
    for i in range(n + 1):
        f.path(f"M{ox + i * px},{oy} L{ox + i * px},{oy + 6 * px}", "thin")
    for j in range(7):
        f.path(f"M{ox},{oy + j * px} L{ox + n * px},{oy + j * px}", "thin")
    f.poly([(ox, oy), (ox + n * px, oy), (ox + n * px, oy + 6 * px), (ox, oy + 6 * px)],
           "inkl", close=True)
    f.dot(ox + px / 2, oy + px / 2, 4, "acc")
    f.label(ox + px / 2, oy + px / 2, ox + 70, 66, "C, F: the upper-left pixel's centre", "")
    f.hdim2(ox, ox + px, oy + 6 * px + 20, "A: pixel width", above=False)
    f.vdim2(ox + n * px + 14, oy, oy + px, "−E: pixel height")
    f.arrow(ox - 34, oy + 4 * px, ox - 34, oy + 2 * px, "ink", 1.4, 7)
    f.text(ox - 34, oy + 2 * px - 8, "N", "c")
    f.arrow(ox - 34, oy + 4 * px, ox - 14, oy + 4 * px, "ink", 1.4, 7)
    f.text(ox - 30, oy + 4 * px + 18, "E", "")
    x = 500
    f.text(x, 90, "world file (.tfw, .jgw, .pgw, .wld)", "t")
    rows = [("A", "pixel width (east)"), ("D", "rotation: 0"), ("B", "rotation: 0"),
            ("E", "pixel height, negative"), ("C", "easting of that centre"),
            ("F", "northing of that centre")]
    for k, (s, what) in enumerate(rows):
        f.text(x, 122 + k * 26, f"line {k + 1}: {s}", "")
        f.text(x + 90, 122 + k * 26, what, "lab")
    f.text(x, 300, "image corner = (C − A/2, F − E/2)", "")
    f.text(x, 324, "a rotation term not 0: refused", "lab")
    f.text(430, 386, "a GeoTIFF carries the same in its tags (no world file needed)", "c lab")
    return f


# =====================================================================================
# Heights kept or ellipsoidal
# =====================================================================================
def heights():
    f = Fig("heights", 860, 380, "Heights above the geoid and above the ellipsoid",
            "A cut through the earth's surface. A point's height above the geoid (orthometric "
            "height H, as on lines, surveys and most LiDAR) and above the ellipsoid "
            "(ellipsoidal height h, as GNSS gives it) differ by the geoid height N: h = H + N. "
            "Heights kept: the height passes through unchanged. Heights are ellipsoidal: it is "
            "taken as h and changed with the datum shift, as the position is.")
    f.text(20, 26, "Heights are ellipsoidal: unticked, the height is kept as it is", "t")
    xs = range(40, 821, 10)
    ell = [(x, 290) for x in xs]
    geo = [(x, 250 - 18 * math.sin((x - 40) / 130)) for x in xs]
    gnd = [(x, 170 - 40 * math.sin((x - 40) / 210) - 14 * math.sin((x - 40) / 47)) for x in xs]
    f.poly(ell, "w2l")
    f.poly(geo, "acc ds")
    f.poly(gnd, "gnd")
    f.text(820, 304, "ellipsoid (GNSS)", "e lab")
    f.text(820, 236, "geoid", "e lab")
    f.text(820, 120, "ground", "e lab")
    x = 470
    zg = 250 - 18 * math.sin((x - 40) / 130)
    zp = 170 - 40 * math.sin((x - 40) / 210) - 14 * math.sin((x - 40) / 47) - 30
    f.dot(x, zp, 4.5, "ink")
    f.text(x + 8, zp - 6, "point", "")
    f.vdim2(x - 16, zp, zg, "H (orthometric)", left=True)
    f.vdim2(x + 16, zp, 290, "h (ellipsoidal)")
    f.vdim2(x + 190, 250 - 18 * math.sin((x + 150) / 130), 290, "N = h − H")
    f.text(430, 340, "a datum shift moves positions; heights kept: H passes through unchanged "
           "(no geoid model applied)", "c lab")
    f.text(430, 362, "Heights are ellipsoidal ticked: h goes through the datum shift — for "
           "GNSS heights only", "c lab")
    return f


# =====================================================================================
# Survey data display options: the share near the camera, thinned farther away
# =====================================================================================
def survey_share():
    f = Fig("survey-share", 860, 330, "Points shown near the camera and farther away",
            "The share of the cloud held for the view (Points shown near the camera, default "
            "25 %) is drawn whole near the camera; the Level of detail table thins it farther "
            "away: a quarter of it from 500 m, a twentieth from 1.5 km, nothing beyond the "
            "render distance of 3 km. Classes of up to 20 000 points are always whole. "
            "Calculations always read every stored point.")
    f.text(20, 26, "Points shown near the camera: what the view holds; the levels thin it "
           "with distance", "t")
    x0, x1, y = 80, 800, 210
    scale = (x1 - x0) / 3200
    f.arrow(x0, y, x1 + 20, y, "ink", 1.4, 8)
    f.text((x0 + x1) / 2, y + 48, "distance from the camera", "c lab")
    f.add(f'<rect class="box" x="{x0 - 30}" y="{y - 16}" width="22" height="32"/>')
    f.text(x0 - 19, y + 36, "camera", "c lab")
    bands = [(0, 500, 1.0, "level 0: the share chosen"), (500, 1500, 0.25, "level 1: 25 % of it"),
             (1500, 3000, 0.05, "level 2: 5 % of it")]
    rnd = random.Random(5)
    for a, b, share, title in bands:
        xa, xb = x0 + a * scale, x0 + b * scale
        f.path(f"M{xa:.1f},{y - 110} L{xa:.1f},{y + 10}", "dash")
        n = int(220 * share * (b - a) / 1000) + 3
        for _ in range(n):
            f.dot(rnd.uniform(xa + 2, xb - 2), rnd.uniform(y - 100, y - 10), 1.6, "ink")
        f.text((xa + xb) / 2, y - 118, title, "c lab")
        f.text(xa, y + 24, f"{a / 1000:g} km" if a else "0", "c lab")
    xe = x0 + 3000 * scale
    f.path(f"M{xe:.1f},{y - 110} L{xe:.1f},{y + 10}", "dash")
    f.text(xe, y + 24, "3 km: render distance", "c lab")
    f.text(430, 290, "Points shown near the camera (0.1–100 %, default 25 %) sets level 0; the "
           "distances and shares are the Level of detail table's", "c lab")
    f.text(430, 312, "display only: the checks and the ground read every stored point", "c lab")
    return f


# =====================================================================================
# Export LAS/LAZ: only around the line
# =====================================================================================
def export_area():
    f = Fig("export-area", 860, 340, "Export: only around the line",
            "The line's structures seen from above. Only around the line writes the points in "
            "one rectangle, north-up: the smallest rectangle round every structure, grown by "
            "the margin on each side. It is a rectangle, not a band along the line: a line "
            "that turns takes far more than a corridor.")
    f.text(20, 26, "Only around the line: one rectangle round every structure, grown by the "
           "margin", "t")
    towers = [(160, 250), (300, 220), (420, 160), (560, 120), (700, 110)]
    xs, ys = [t[0] for t in towers], [t[1] for t in towers]
    m = 44
    f.poly([(min(xs), min(ys)), (max(xs), min(ys)), (max(xs), max(ys)), (min(xs), max(ys))],
           "dash", close=True)
    f.poly([(min(xs) - m, min(ys) - m), (max(xs) + m, min(ys) - m), (max(xs) + m, max(ys) + m),
            (min(xs) - m, max(ys) + m)], "fa", close=True)
    f.poly([(min(xs) - m, min(ys) - m), (max(xs) + m, min(ys) - m), (max(xs) + m, max(ys) + m),
            (min(xs) - m, max(ys) + m)], "acc", close=True)
    f.poly(towers, "wire")
    for x, y in towers:
        f.add(f'<rect class="box" x="{x - 6}" y="{y - 6}" width="12" height="12"/>')
    f.hdim2(max(xs), max(xs) + m, max(ys) + m + 18, "margin (100 m)", above=False)
    f.text(min(xs) + 6, min(ys) - 6, "the structures' extent", "lab")
    f.text(430, 330, "shaded: what is written; beyond it nothing, whatever the classes", "c lab")
    return f


# =====================================================================================
# Lines on the ground: the band from the outermost conductor or the axis
# =====================================================================================
def ground_lines_band():
    f = Fig("ground-lines-band", 860, 420, "Lines on the ground beside the line",
            "A line of three spans seen from above. From the outermost conductor: the wires as "
            "they hang in the weather cases displayed, swung out by the wind from both sides, "
            "and on each side a line the distance away from the outermost of them: the outer "
            "edge of the band, bulging where the wind swings the span out, closed round the "
            "end beyond the wires' ends. From the line's axis: the distance from the "
            "alignment, the same in every case.")
    f.text(20, 26, "Lines on the ground: the distance from the outermost conductor (with its "
           "blowout) or from the axis", "t")
    towers = [(90, 210), (330, 210), (570, 210), (760, 210)]
    d = 34
    phase = 22
    for (xa, ya), (xb, _) in zip(towers, towers[1:]):
        for s in (-1, 1):
            f.path(f"M{xa},{ya + s * phase} L{xb},{ya + s * phase}", "wire")
            blown = tf.parab(xa, ya + s * phase, xb, ya + s * phase, s * 26)
            f.poly(blown, "wire ds")
    f.poly(towers, "dash")
    # the outer band: the distance from the outermost position on each side
    top, bot = [], []
    for (xa, ya), (xb, _) in zip(towers, towers[1:]):
        for k in range(21):
            t = k / 20
            x = xa + (xb - xa) * t
            out = phase + 26 * 4 * t * (1 - t)
            top.append((x, ya - out - d))
            bot.append((x, ya + out + d))
    xe, ye = towers[-1]
    end = [(xe + (phase + d) * math.sin(math.radians(a)) * 0 + d * math.cos(math.radians(a)),
            ye + (phase + d) * math.sin(math.radians(a))) for a in range(-90, 91, 10)]
    xs, ys = towers[0]
    start = [(xs - d * math.cos(math.radians(a)), ys - (phase + d) * math.sin(math.radians(a)))
             for a in range(-90, 91, 10)]
    f.poly(top + end + bot[::-1] + start, "acc")
    # the axis option
    f.path(f"M{towers[0][0]},{towers[0][1] - 110} L{towers[-1][0]},{towers[-1][1] - 110}",
           "w3l ds")
    for x, y in towers:
        f.add(f'<rect class="box" x="{x - 7}" y="{y - 7}" width="14" height="14"/>')
    xm = (towers[1][0] + towers[2][0]) / 2
    f.vdim2(xm + 16, 210 - phase - 26, 210 - phase - 26 - d, "distance (10 m)")
    f.label(xm - 60, 210 + phase + 22, xm - 140, 330, "swung out by the wind, both sides", "")
    f.label(towers[-1][0] + d, 210, 800, 330, "closed round the end", "e")
    f.text(towers[0][0], towers[0][1] - 118, "from the line's axis: the distance from the "
           "alignment (drawn here for one side, shifted up)", "lab")
    f.text(430, 396, "solid wires: in still air; dashed: blown out; the outer line: the line "
           "on the ground (draped on the terrain)", "c lab")
    return f


FIGURES = [lowest_per_cell, longest_side, near_the_line, world_file, heights, survey_share,
           export_area, ground_lines_band]


def main(argv):
    out = "docs/images/terrain"
    theme = None
    args = list(argv)
    fit = None
    if "--fit" in args:
        i = args.index("--fit")
        fit = int(args[i + 1])
        del args[i:i + 2]
    if "--theme" in args:
        i = args.index("--theme")
        theme = args[i + 1]
        del args[i:i + 2]
    if args:
        out = args[0]
    os.makedirs(out, exist_ok=True)
    for make in FIGURES:
        fig = make()
        with open(os.path.join(out, fig.name + ".svg"), "w", encoding="utf-8") as fh:
            fh.write(fig.svg(theme, fit))
    print(f"{len(FIGURES)} drawings written to {out}")


if __name__ == "__main__":
    main(sys.argv[1:])
