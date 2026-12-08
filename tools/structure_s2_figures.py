#!/usr/bin/env python3
"""Write the drawings of OHL-Structure's Loads, Results and joint pages
(docs/images/structure-app/*.svg): the share of the spans' pull, the wind on the
body's directions, the pole's drag and the angles' orientation.

Standard library only; run from the repository root with

    python3 -I tools/structure_s2_figures.py            # writes docs/images/structure-app/
    python3 -I tools/structure_s2_figures.py OUT --theme light|dark [--fit 760]
                                                        # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale
(the pole's drag is drawn to the table's values). Palette, style and helpers are the
theory manual's (tools/theory_figures.py): colours as CSS custom properties switched
by `prefers-color-scheme`, every drawing paints its own background, system fonts
only, nothing external loaded. Labels use the user guide's words for the fields:
after a change of a page or a field's name, change them here and run the script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glossary_figures as gf  # noqa: E402
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig = tf.Fig


# =====================================================================================
# Back % and Ahead %: the share of each span's horizontal pull
# =====================================================================================
def back_ahead_pull():
    f = Fig("back-ahead-pull", 760, 330, "Back % and Ahead %",
            "An attachment point in plan: the back span arrives from behind, the ahead span "
            "leaves ahead. Each span pulls the point along itself with its solved horizontal "
            "pull; Back % scales the back span's pull, Ahead % the ahead span's. The vertical "
            "load and the wind across the spans stay as solved.")
    f.text(20, 26, "Back % and Ahead %: shares of each span's pull (plan)", "t")
    px, py = 380, 170
    # the spans in plan, a small angle at the point
    bx, by = 70, 205
    ax, ay = 690, 120
    f.path(f"M{bx},{by} L{px},{py}", "st")
    f.path(f"M{px},{py} L{ax},{ay}", "st")
    f.text(bx + 10, by + 22, "back span (behind the point)", "lab")
    f.text(ax - 10, ay - 12, "ahead span", "e lab")
    # the line's axis
    f.path(f"M{px - 300},{py} L{px + 320},{py}", "thin ds")
    f.text(px + 320, py + 16, "line direction (ahead →)", "e sm")
    gf.ap(f, px, py)
    # pulls along each span, from the point towards the span
    def unit(x0, y0, x1, y1):
        d = math.hypot(x1 - x0, y1 - y0)
        return (x1 - x0) / d, (y1 - y0) / d
    ub = unit(px, py, bx, by)
    ua = unit(px, py, ax, ay)
    L = 130
    f.arrow(px, py, px + ub[0] * L, py + ub[1] * L, "wire", 2.4, 10)
    f.arrow(px, py, px + ua[0] * L, py + ua[1] * L, "wire2", 2.4, 10)
    f.text(px + ub[0] * L - 4, py + ub[1] * L + 26, "back pull × Back %", "c")
    f.text(px + ua[0] * L + 4, py + ua[1] * L - 14, "ahead pull × Ahead %", "c")
    # a reduced share drawn dashed
    s = 0.45
    f.arrow(px, py + 14, px + ub[0] * L * s, py + 14 + ub[1] * L * s, "acc", 1.6, 8, dash=True)
    f.text(px + 8, py + 30, "Back % = 45 (dashed)", "sm")
    f.text(40, 245, "Back % = 45: 45 % of the back pull; 0: none", "lab")
    f.text(40, 261, "(a broken or removed span); 100: as solved.", "lab")
    f.text(420, 245, "The vertical load and the wind across the", "lab")
    f.text(420, 261, "spans stay; the case's factors apply after.", "lab")
    f.text(20, 296, "A load assumption, not an equilibrium state: rows and results say NOT ON THE SAFE SIDE "
           "below 100 % (the real one-sided pull", "sm")
    f.text(20, 312, "can be larger; the exact way is a line case solved with the one-sided condition).", "sm")
    return f


# =====================================================================================
# The wind on the body: the eight directions, in the structure's axes
# =====================================================================================
def body_wind_directions():
    f = Fig("body-wind-directions", 760, 420, "The wind on the body's directions",
            "The structure in plan with its axes: x to the right of the line, y ahead. The eight "
            "named directions the wind on the body comes from, each with its angle: 0° from the "
            "right, 90° from ahead, 180° from the left, 270° from behind; any angle in the file.")
    f.text(20, 26, "Wind on the body › from ▾ (plan, the structure's axes)", "t")
    cx, cy, R = 300, 220, 150
    # the structure: a square of four legs
    a = 34
    f.poly([(cx - a, cy - a), (cx + a, cy - a), (cx + a, cy + a), (cx - a, cy + a)], "st", close=True)
    f.path(f"M{cx - a},{cy - a} L{cx + a},{cy + a} M{cx + a},{cy - a} L{cx - a},{cy + a}", "thin")
    for sx in (-1, 1):
        for sy in (-1, 1):
            f.dot(cx + sx * a, cy + sy * a, 3.5)
    # the line through it
    f.path(f"M{cx},{cy + R + 40} L{cx},{cy - R - 40}", "thin ds")
    f.text(cx + 6, cy - R - 28, "the line, ahead", "sm")
    # axes
    f.arrow(cx, cy, cx + 70, cy, "ink", 1.6, 8)
    f.arrow(cx, cy, cx, cy - 70, "ink", 1.6, 8)
    f.text(cx + 74, cy + 16, "x (right)", "i")
    f.text(cx + 8, cy - 74, "y (ahead)", "i")
    names = [(0, "right"), (45, "ahead_right"), (90, "ahead"), (135, "ahead_left"),
             (180, "left"), (225, "back_left"), (270, "back"), (315, "back_right")]
    for ang, name in names:
        t = math.radians(ang)
        ux, uy = math.cos(t), -math.sin(t)
        x0, y0 = cx + ux * R, cy + uy * R
        x1, y1 = cx + ux * (R - 56), cy + uy * (R - 56)
        f.arrow(x0, y0, x1, y1, "acc", 2.0, 9)
        tx, ty = cx + ux * (R + 18), cy + uy * (R + 18) + 4
        anchor = "c" if abs(ux) < 0.3 else ("" if ux > 0 else "e")
        f.text(tx, ty, f"{name} {ang}°", (anchor + " sm").strip())
    f.arc(cx, cy, 62, -90, 0, "thin")
    f.text(cx + 50, cy - 46, "90°", "sm")
    x = 520
    f.text(x, 120, "The arrows show where the wind", "lab")
    f.text(x, 136, "comes from; its pressure on the", "lab")
    f.text(x, 152, "members blows the other way.", "lab")
    f.text(x, 184, "Angles counter-clockwise from the", "lab")
    f.text(x, 200, "right (x), 90° from ahead (y);", "lab")
    f.text(x, 216, "the file takes any angle", "lab")
    f.text(x, 232, "(from = 30.0).", "lab")
    f.text(x, 264, "OHL-Design's own convention differs", "lab")
    f.text(x, 280, "(0° from ahead, clockwise): the", "lab")
    f.text(x, 296, "line's cases arrive converted.", "lab")
    f.text(x, 328, "Names as in the file; the window", "lab")
    f.text(x, 344, "says from behind left, from ahead, …", "lab")
    return f


# =====================================================================================
# The pole's drag: SIA 261:2014 Tableau 72, round bars and tubes
# =====================================================================================
def pole_drag():
    f = Fig("pole-drag", 760, 400, "The pole's drag",
            "SIA 261:2014 Tableau 72's force coefficient of smooth and slightly rough round bars "
            "and tubes against d·√q (d in m, q in kN/m²): 1.2 up to 0.07, then 0.5 (smooth) or "
            "0.7 (slightly rough). A round pole without a drag takes 1.2, the largest; a "
            "polygonal pole without one takes the member wind's 2.1 (Tableau 71's boxes, an "
            "assumption) on its width across the corners.")
    f.text(20, 26, "The pole's drag when none is given", "t")
    x0, y0, w, h = 90, 330, 360, 250       # plot origin (bottom left), size
    xmax, ymax = 0.20, 2.4

    def X(v):
        return x0 + v / xmax * w

    def Y(c):
        return y0 - c / ymax * h
    f.path(f"M{x0},{y0} L{x0 + w + 10},{y0} M{x0},{y0} L{x0},{y0 - h - 10}", "inkl")
    for v in (0.0, 0.05, 0.07, 0.10, 0.15, 0.20):
        f.path(f"M{X(v):.1f},{y0} L{X(v):.1f},{y0 + 5}", "thin")
        f.text(X(v), y0 + 19, f"{v:g}", "c sm")
    for c in (0.0, 0.5, 0.7, 1.0, 1.2, 2.1):
        f.path(f"M{x0 - 5},{Y(c):.1f} L{x0},{Y(c):.1f}", "thin")
        f.text(x0 - 9, Y(c) + 4, f"{c:g}", "e sm")
    f.text(x0 + w / 2, y0 + 40, "d·√q  [m·√(kN/m²)]", "c")
    f.text(x0 - 60, Y(2.3) - 8, "force coefficient c_{f}", "")
    # the table's values
    f.path(f"M{X(0):.1f},{Y(1.2):.1f} L{X(0.07):.1f},{Y(1.2):.1f} L{X(0.07):.1f},{Y(0.7):.1f} "
           f"L{X(0.2):.1f},{Y(0.7):.1f}", "w2l")
    f.path(f"M{X(0.07):.1f},{Y(0.7):.1f} L{X(0.07):.1f},{Y(0.5):.1f} L{X(0.2):.1f},{Y(0.5):.1f}", "w3l")
    f.text(X(0.2) - 2, Y(0.7) - 8, "slightly rough 0.7", "e sm")
    f.text(X(0.2) - 2, Y(0.5) - 8, "smooth 0.5", "e sm")
    f.text(X(0.035), Y(1.2) - 8, "1.2 (both)", "c sm")
    # what is taken
    f.path(f"M{X(0):.1f},{Y(1.2):.1f} L{X(0.2):.1f},{Y(1.2):.1f}", "acc")
    f.text(X(0.2) + 8, Y(1.2) + 4, "taken: 1.2", "")
    f.path(f"M{X(0):.1f},{Y(2.1):.1f} L{X(0.2):.1f},{Y(2.1):.1f}", "inkl ds")
    f.text(X(0.2) + 8, Y(2.1) + 4, "polygon: 2.1", "")
    x = 550
    f.text(x, 196, "Round pole, no drag: 1.2", "")
    f.text(x, 212, "at every height, the table's", "lab")
    f.text(x, 228, "largest (conservative): the", "lab")
    f.text(x, 244, "pressure is factored, the", "lab")
    f.text(x, 260, "roughness not known.", "lab")
    f.text(x, 288, "Polygon, no drag: 2.1", "")
    f.text(x, 304, "on the width across the", "lab")
    f.text(x, 320, "corners, as the member wind", "lab")
    f.text(x, 336, "(Tab. 71's boxes; assumed).", "lab")
    f.text(x, 364, "A drag given is taken.", "")
    return f


# =====================================================================================
# Orient angles: legs heel out, face members flanges in their faces
# =====================================================================================
def angle_l(f, x, y, leg, t, rot, cls="st"):
    """An equal angle's outline: heel at (x, y), legs along the directions rot and rot+90°
    (degrees on screen, 0 = +x, clockwise), leg length leg, thickness t."""
    a = math.radians(rot)
    u = (math.cos(a), math.sin(a))
    v = (math.cos(a + math.pi / 2), math.sin(a + math.pi / 2))

    def P(s, r):
        return (x + u[0] * s + v[0] * r, y + u[1] * s + v[1] * r)
    pts = [P(0, 0), P(leg, 0), P(leg, t), P(t, t), P(t, leg), P(0, leg)]
    f.poly(pts, cls, close=True)
    f.add('<path class="fi" d="M' + " L".join(f"{px:.1f},{py:.1f}" for px, py in pts) + ' Z"/>')


def orient_angles():
    f = Fig("orient-angles", 760, 400, "Orient angles",
            "A square tower's section in plan with its four leg angles and the face members: "
            "each leg stands heel out, its two flanges in the two faces that meet at it; a face "
            "member's flange lies in its face, on the outer face of the legs' flanges, the other "
            "flange pointing out of the tower.")
    f.text(20, 26, "Orient angles: as built (plan, a section through the body)", "t")
    cx, cy, a = 280, 240, 130     # centre, half width
    f.poly([(cx - a, cy - a), (cx + a, cy - a), (cx + a, cy + a), (cx - a, cy + a)], "thin ds", close=True)
    leg, t = 40, 7
    # legs: heel at the corner, flanges along the two faces, into the tower
    angle_l(f, cx - a, cy - a, leg, t, 0)        # top left: flanges +x and +y
    angle_l(f, cx + a, cy - a, leg, t, 90)       # top right: +y and -x
    angle_l(f, cx + a, cy + a, leg, t, 180)      # bottom right: -x and -y
    angle_l(f, cx - a, cy + a, leg, t, 270)      # bottom left: -y and +x
    f.label(cx - a, cy - a, cx - a - 70, cy - a - 26, "heel out", end=True)
    # face members: one flange in the face, on the outer side of the legs' flanges, the other out
    fl = 26
    for (x, y, rot) in [(cx + 20, cy - a, 180), (cx + a, cy + 20, 270), (cx - 20, cy + a, 0),
                        (cx - a, cy - 20, 90)]:
        angle_l(f, x, y, fl, 5, rot, "inkl")
    f.label(cx + 20 - fl / 2, cy - a - 3, cx + 10, cy - a - 46, "face member: one flange in the face,")
    f.text(cx + 10, cy - a - 32, "outside the legs' flanges, the other out", "lab")
    f.text(cx + a + 30, cy - 60, "a face", "lab")
    f.text(cx - 26, cy + 4, "inside", "lab")
    x = 520
    f.text(x, 110, "What turns: each member's roll", "")
    f.text(x, 126, "(the angle about its own axis):", "lab")
    f.text(x, 150, "• legs and chords: heel out,", "lab")
    f.text(x, 166, "  flanges in the two faces;", "lab")
    f.text(x, 182, "• face members: one flange in the", "lab")
    f.text(x, 198, "  face, on the legs' outer face,", "lab")
    f.text(x, 214, "  the other pointing out;", "lab")
    f.text(x, 230, "• plan members: one flange flat,", "lab")
    f.text(x, 246, "  the other down (assumed);", "lab")
    f.text(x, 262, "• rolls given by hand: kept or", "lab")
    f.text(x, 278, "  replaced, as chosen.", "lab")
    f.text(x, 310, "In the results: the sections' axes", "")
    f.text(x, 326, "turn (a frame's forces a little,", "lab")
    f.text(x, 342, "the code check's axes as turned).", "lab")
    return f


FIGURES = [back_ahead_pull, body_wind_directions, pole_drag, orient_angles]


def main(argv):
    out = "docs/images/structure-app"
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
