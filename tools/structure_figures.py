#!/usr/bin/env python3
"""Write the drawings of the structure windows' help pages (docs/images/structures/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/structure_figures.py            # writes docs/images/structures/
    python3 -I tools/structure_figures.py OUT --theme light|dark [--fit 760]
                                                     # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale.
Palette, style and helpers are the theory manual's (tools/theory_figures.py, itself on the
glossary's): colours as CSS custom properties switched by `prefers-color-scheme`, every
drawing paints its own background, system fonts only, nothing external loaded. Only the
colour wheel paints fixed colours (it shows them). Labels use the user guide's words for
the windows' settings: after a change of a page or a setting's name, change them here and
run the script again.
"""

import colorsys
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig, parab = tf.Fig, tf.parab


def scr(cx, cy, r, a):
    """A point at radius r and screen angle a (degrees: 0 = +x, clockwise, y down)."""
    return cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a))


# =====================================================================================
# Angles around structures: the same string with ahead at 0° and at 270°
# =====================================================================================
def angles_around_structures():
    f = Fig("angles-around-structures", 860, 420, "Angles around a structure with two settings",
            "Two structures seen from above, the line running up the page. Left, ahead at 0°: "
            "right of the line is 90°, back 180°, left 270°; a string pointing to the right of "
            "the line is shown at 90°. Right, ahead at 270°: right is 0°, back 90°, left 180°; "
            "the same string is shown at 0°. The structure's own axes stay: x to the right of "
            "the line, y ahead. Angles turn clockwise seen from above.")
    f.text(20, 26, "Only the numbers change: the structure's axes and the string stay", "t")
    for cx, ahead, title in ((215, 0, "ahead is at 0°"), (645, 270, "ahead is at 270°")):
        cy, r = 225, 120
        f.text(cx, 58, title, "c t")
        f.path(f"M{cx},{cy + r + 18} L{cx},{cy - r - 18}", "dash")
        f.text(cx + 8, cy - r + 18, "the line", "lab")
        f.arc(cx, cy, r, 0, 360, "thin", n=90)
        for k, name in enumerate(("ahead", "right", "back", "left")):
            a = (ahead + 90 * k) % 360
            ang = -90 + 90 * k              # screen angle of that direction
            x, y = scr(cx, cy, r + 26, ang)
            f.text(x, y + 4, f"{name} {a}°", "c lab" if k % 2 == 0 else ("lab" if k == 1 else "e lab"))
            tx, ty = scr(cx, cy, r, ang)
            tx2, ty2 = scr(cx, cy, r - 8, ang)
            f.path(f"M{tx:.1f},{ty:.1f} L{tx2:.1f},{ty2:.1f}", "inkl")
        # the structure and its axes
        f.add(f'<rect class="box" x="{cx - 10}" y="{cy - 10}" width="20" height="20"/>')
        f.arrow(cx, cy, cx + 58, cy, "acc", 1.6, 8)
        f.text(cx + 40, cy + 16, "x", "lab")
        f.arrow(cx, cy, cx, cy - 58, "wire2", 1.6, 8)
        f.text(cx - 14, cy - 44, "y", "lab")
        # the string pointing to the right of the line, a little ahead
        sx, sy = scr(cx, cy, 92, -90 + 90)
        f.arrow(cx, cy, sx, sy + 0.1, "wire", 2.4, 9)
        shown = (ahead + 90) % 360
        f.text(sx - 6, sy - 10, f"string: {shown}°", "e")
        # clockwise sense
        f.arc(cx, cy, 70, -80, -20, "inkl")
        hx, hy = scr(cx, cy, 70, -20)
        f.arrow(hx - 6, hy - 9, hx, hy, "ink", 1.4, 7)
    f.text(430, 404, "clockwise seen from above; the setting changes how angles are shown "
           "and typed, never where anything is", "c lab")
    return f


# =====================================================================================
# Spot structures: what each setting changes along the profile
# =====================================================================================
def spotting_settings():
    f = Fig("spotting-settings", 860, 430, "What the settings of Spot structures change",
            "A ground profile along the route with candidate stations every Step metres. "
            "Structures stand at some of them; between two, the wire hangs as one catenary "
            "of the Design tension at the Design temperature. The Ground clearance is kept "
            "under every span; no span is longer than the Longest span. The cost file prices "
            "each structure type and extension, each span and the wire.")
    f.text(20, 26, "One catenary per span: the design tension at the design temperature", "t")
    gy0 = 330

    def g(x):
        return gy0 - 30 * math.sin((x - 40) / 130) - 18 * math.sin((x - 40) / 47)
    pts = [(x, g(x)) for x in range(40, 821, 6)]
    f.poly(pts, "gnd")
    for x in range(40, 820, 30):
        f.path(f"M{x},{g(x)} L{x - 7},{g(x) + 8}", "thin")
    # candidate stations
    for k, x in enumerate(range(60, 811, 25)):
        f.path(f"M{x},{gy0 + 62} L{x},{gy0 + 70}", "thin")
    f.text(60, gy0 + 88, "candidate stations every Step (10 m)", "lab")
    towers = [85, 335, 560, 785]
    h = 120
    tops = [(x, g(x) - h) for x in towers]
    for x, y in tops:
        f.path(f"M{x},{g(x)} L{x},{y}", "st")
        f.path(f"M{x - 16},{y + 8} L{x + 16},{y + 8}", "st")
    for (xa, ya), (xb, yb) in zip(tops, tops[1:]):
        f.poly(parab(xa, ya + 8, xb, yb + 8, 62), "wire")
    # clearance in the second span
    xa, ya = tops[1]
    xb, yb = tops[2]
    curve = parab(xa, ya + 8, xb, yb + 8, 62)
    lo = min(curve, key=lambda p: g(p[0]) - p[1])
    f.vdim2(lo[0], lo[1], g(lo[0]), "≥ Ground clearance (7 m)")
    f.label(xa + 40, curve[8][1], 440, 118, "wire: Design tension (20 kN) in the Design condition")
    f.hdim2(tops[2][0], tops[3][0], 70, "span ≤ Longest span", above=True)
    f.label(towers[0], g(towers[0]) - 60, 140, 130, "a structure type and extension (cost file)")
    return f


# =====================================================================================
# Spot structures: the design condition (the largest sag; ice; wind)
# =====================================================================================
def spotting_design_condition():
    f = Fig("spotting-design-condition", 860, 430, "The design condition of Spot structures",
            "Left: one span between two structures over the ground. The wire in still air at "
            "the design temperature, and the same span with the design tension in an iced "
            "weather case: its ice makes the load per metre larger, so it sags more and keeps "
            "less clearance. The clearance is kept only in the condition chosen, so it must be "
            "the one with the largest sag. Right: looking along the line, a wire swung by the "
            "wind of a weather case by its swing angle; the spotting takes the whole sag of the "
            "swung wire as vertical, on the safe side of its real vertical part, the sag times "
            "the cosine of the angle.")
    f.text(20, 26, "The clearance is kept in the Design condition only: choose the largest sag", "t")
    gy = 360

    def g(x):
        return gy - 14 * math.sin((x - 40) / 90)
    tf.ground(f, 30, 470, gy)
    xa, xb, h = 50, 430, 210
    ya, yb = g(xa) - h, g(xb) - h + 20
    for x, y in ((xa, ya), (xb, yb)):
        f.path(f"M{x},{g(x)} L{x},{y - 8}", "st")
        f.path(f"M{x - 16},{y} L{x + 16},{y}", "st")
    hot = parab(xa, ya, xb, yb, 70)
    iced = parab(xa, ya, xb, yb, 120)
    f.poly(hot, "wire")
    f.poly(iced, "wire2")
    lo_hot = min(hot, key=lambda p: g(p[0]) - p[1])
    lo_ice = min(iced, key=lambda p: g(p[0]) - p[1])

    def on(curve, x):
        return min(curve, key=lambda p: abs(p[0] - x))[1]
    xh, xi = lo_hot[0] - 70, lo_ice[0] + 30
    f.vdim2(xh, on(hot, xh), g(xh) - 2, "clearance, still air", left=True)
    f.vdim2(xi, on(iced, xi), g(xi) - 2, "clearance in ice: smaller")
    f.label(hot[12][0], hot[12][1], 180, 70, "still air at the Design temperature (bare wire)")
    f.label(iced[27][0], iced[27][1], 220, 96, "an iced weather case: weight + ice, sags more",
            end=False)
    # Right: the swung wire, looking along the line.
    cx, cy = 650, 110
    f.text(cx, 58, "with wind, looking along the line", "c lab")
    f.add(f'<rect class="box" x="{cx - 6}" y="{cy - 6}" width="12" height="12"/>')
    theta = 32
    d = 180
    sx = cx + d * math.sin(math.radians(theta))
    sy = cy + d * math.cos(math.radians(theta))
    f.path(f"M{cx},{cy} L{cx},{cy + d + 10}", "dash")
    f.path(f"M{cx},{cy} L{sx:.1f},{sy:.1f}", "wire")
    f.ring(sx, sy, 6)
    f.arc(cx, cy, 52, 90 - theta, 90, "inkl")
    f.text(cx + 8, cy + 72, "θ", "lab")
    f.path(f"M{sx:.1f},{sy:.1f} L{cx},{sy:.1f}", "thin")
    f.vdim2(cx - 16, cy, sy, "sag × cos θ (real)", left=True)
    f.text((cx + sx) / 2 + 12, (cy + sy) / 2, "the swung", "lab")
    f.text((cx + sx) / 2 + 12, (cy + sy) / 2 + 16, "wire's sag", "lab")
    f.text(cx - 120, cy + d + 52, "taken as vertical: the whole sag", "lab")
    f.text(cx - 120, cy + d + 70, "(Conservative)", "lab")
    return f


# =====================================================================================
# New structure from a template: the face and its parameters
# =====================================================================================
def template_face():
    f = Fig("template-face", 860, 470, "A structure template's face",
            "Left, a suspension type looking ahead along the line: the shaft, crossarms at the "
            "heights the template's parameters give (lower_level, upper_level, peak), each "
            "phase's attachment point at its distance across (lower_half), the string hanging "
            "the string length to the wire point, labelled with its set. Right, a strain type "
            "seen from the side: at each attachment point two level strings along the line, "
            "the first at 180° taking the set + 20, the second at 0° the set + 40.")
    f.text(20, 26, "The parameters place the attachment points; the string length the wire points", "t")
    gy, sx = 430, 230
    tf.ground(f, 40, 420, gy)
    peak, upper, lower = 70, 150, 250
    f.path(f"M{sx},{gy} L{sx},{peak}", "st")
    for y, half in ((upper, 110), (lower, 140)):
        f.path(f"M{sx - half},{y} L{sx + half},{y}", "st")
        for side, lab, setn in ((-1, "L1", 1), (1, "L2", 2)):
            if y == upper:
                lab, setn = ("L3", 3) if side < 0 else ("L4", 4)
            ax = sx + side * half
            f.path(f"M{ax},{y} L{ax},{y + 62}", "str")
            f.add(f'<circle class="ap" cx="{ax}" cy="{y}" r="5"/>')
            f.add(f'<circle class="wp" cx="{ax}" cy="{y + 62}" r="5"/>')
            f.text(ax, y + 80, f"{lab} ({setn})", "c lab")
    f.add(f'<circle class="ap" cx="{sx}" cy="{peak}" r="5"/>')
    f.text(sx + 10, peak - 4, "earth wire (peak)", "lab")
    f.vdim2(200, gy, lower, "lower_level", left=True)
    f.vdim2(450, gy, upper, "upper_level", left=False)
    f.hdim2(sx, sx + 140, lower + 16, "lower_half", above=False)
    f.vdim2(360, upper, upper + 62, "string length")
    f.text(230, 456, "Suspension: one string hanging at each phase", "c lab")
    # strain, side view
    f.text(640, 60, "Strain, seen from the side", "c t")
    cy, ax = 220, 640
    f.path(f"M{ax},{gy} L{ax},{cy - 60}", "st")
    f.add(f'<circle class="ap" cx="{ax}" cy="{cy}" r="5"/>')
    L = 80
    for side, ang, setn in ((-1, "180°", "set + 20 (21)"), (1, "0°", "set + 40 (41)")):
        ex = ax + side * L
        f.path(f"M{ax},{cy} L{ex},{cy}", "str")
        f.add(f'<circle class="wp" cx="{ex}" cy="{cy}" r="5"/>')
        f.poly(parab(ex, cy, ex + side * 70, cy - 20, 30) if side > 0 else
               parab(ex + side * 70, cy - 20, ex, cy, 30), "wire")
        f.text(ex, cy - 16, f"{ang}: {setn}", "c lab")
    f.hdim2(ax, ax + L, cy + 26, "string length", above=False)
    f.arrow(620, 330, 540, 330, "muted", 1.2, 7)
    f.text(536, 334, "back", "e lab")
    f.arrow(660, 330, 740, 330, "muted", 1.2, 7)
    f.text(744, 334, "ahead", "lab")
    f.text(640, 456, "Strain: two level strings at each phase, along the line", "c lab")
    return f


# =====================================================================================
# Join two conductor paths
# =====================================================================================
def join_conductor_paths():
    f = Fig("join-conductor-paths", 860, 300, "Two conductor paths joined by a jumper",
            "Path A (circuit 1, phase L1, system 1) ends at a strain structure from the left; "
            "path B (circuit 1, phase L2, system 1) starts there to the right. A new jumper "
            "between their ends makes them one path. Kept: A — B's sections take A's circuit "
            "name, phase and system.")
    f.text(20, 26, "A jumper between two paths makes them one: the path kept names both", "t")
    gy = 250
    tf.ground(f, 30, 830, gy)
    xs = [80, 260, 430, 600, 780]
    top = 90
    for x in xs:
        f.path(f"M{x},{gy} L{x},{top}", "st")
        f.path(f"M{x - 22},{top + 10} L{x + 22},{top + 10}", "st")
    for k in range(4):
        cls = "wire" if k < 2 else "wire2"
        f.poly(parab(xs[k] + (12 if k == 2 else 0), top + 14, xs[k + 1] - (12 if k == 1 else 0),
                     top + 14, 46), cls)
    f.path(f"M{xs[2] - 12},{top + 14} L{xs[2] - 4},{top + 14}", "str")
    f.path(f"M{xs[2] + 4},{top + 14} L{xs[2] + 12},{top + 14}", "str")
    f.poly(parab(xs[2] - 12, top + 14, xs[2] + 12, top + 14, 26), "acc")
    f.label(xs[2], top + 40, 520, 200, "the new jumper", "")
    f.text(170, 70, "path A: circuit 1 · L1 · system 1", "c")
    f.text(600, 70, "path B: circuit 1 · L2 · system 1", "c")
    f.text(430, 284, "Keep A → B's sections become circuit 1 · L1 · system 1 (one change, one undo)", "c lab")
    return f


# =====================================================================================
# Colour tool: the wheel
# =====================================================================================
def colour_wheel():
    f = Fig("colour-wheel", 520, 420, "The colour tool's wheel",
            "The hue round the circle — red to the right, green up on the left, blue down on "
            "the left — and the saturation outwards, grey at the centre and the full colour at "
            "the rim; the brightness is the slider under it, from black to the full colour.")
    f.text(20, 26, "Round it the hue, outwards the saturation; the brightness its slider", "t")
    cx, cy, R = 200, 200, 140
    n_h, n_s = 48, 6
    for i in range(n_h):
        a0, a1 = 360 * i / n_h, 360 * (i + 1) / n_h
        for j in range(n_s):
            r0, r1 = R * j / n_s, R * (j + 1) / n_s
            hue = (a0 + a1) / 2 / 360
            sat = (j + 0.5) / n_s
            rr, gg, bb = colorsys.hsv_to_rgb(hue, sat, 1.0)
            col = f"#{int(rr * 255):02x}{int(gg * 255):02x}{int(bb * 255):02x}"
            # hue counter-clockwise from the right: screen angle = -hue
            p = [scr(cx, cy, r1, -a0), scr(cx, cy, r1, -a1), scr(cx, cy, r0, -a1), scr(cx, cy, r0, -a0)]
            d = "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in p) + " Z"
            f.add(f'<path style="fill:{col};stroke:{col};stroke-width:.6" d="{d}"/>')
    f.arc(cx, cy, R, 0, 360, "inkl", n=96)
    f.text(cx + R + 10, cy + 4, "red 0°", "lab")
    x, y = scr(cx, cy, R + 12, -120)
    f.text(x, y, "green 120°", "e lab")
    x, y = scr(cx, cy, R + 12, -240)
    f.text(x, y + 10, "blue 240°", "e lab")
    f.arc(cx, cy, R + 34, -10, -60, "inkl")
    hx, hy = scr(cx, cy, R + 34, -60)
    f.arrow(hx + 8, hy + 5, hx, hy, "ink", 1.4, 7)
    x, y = scr(cx, cy, R + 40, -35)
    f.text(x + 4, y, "hue", "")
    f.arrow(cx, cy, cx + 0.7 * R, cy + 0.7 * R, "ink", 1.4, 8)
    f.text(cx + 0.35 * R - 8, cy + 0.5 * R + 4, "saturation", "e")
    # brightness slider
    y0 = 372
    for k in range(40):
        v = k / 39
        rr, gg, bb = colorsys.hsv_to_rgb(0.03, 0.8, v)
        col = f"#{int(rr * 255):02x}{int(gg * 255):02x}{int(bb * 255):02x}"
        f.add(f'<rect x="{60 + 7 * k}" y="{y0}" width="7.4" height="14" style="fill:{col}"/>')
    f.text(60, y0 + 32, "0 % black", "lab")
    f.text(340, y0 + 32, "100 %", "e lab")
    f.text(350, y0 + 12, "brightness % (value)", "lab")
    return f


# =====================================================================================
# String builder: where a shape sits on the string
# =====================================================================================
def string_shapes():
    f = Fig("string-shapes", 860, 470, "Shapes on an insulator string",
            "A string from its top to the wire point in its own axes: the axis down the string, "
            "across to the right, along square to both. A shape's centre is on the axis at its "
            "position from the top — a fraction of the length or metres — moved by its offset "
            "across and along. Cylinders, cones and boxes have their length on the axis; a torus "
            "lies square to the axis, around it, with its outer diameter D and its tube t. "
            "Grounded shapes at the top, the insulator itself insulated, electrified shapes at "
            "the wire end.")
    f.text(20, 26, "Position along the string from its top; offsets off the axis; a state each", "t")
    x, top, bot = 300, 70, 420
    f.path(f"M{x - 60},{top - 10} L{x + 60},{top - 10}", "st")
    f.path(f"M{x},{top} L{x},{bot}", "dash")
    # grounded top fitting (box)
    f.add(f'<rect class="box" x="{x - 12}" y="{top - 8}" width="24" height="20"/>')
    # insulator (insulated, pale)
    f.add(f'<rect class="fi" x="{x - 14}" y="{top + 26}" width="28" height="300"/>')
    for k in range(14):
        yy = top + 34 + 21 * k
        f.path(f"M{x - 18},{yy} L{x + 18},{yy}", "thin")
    # horns: grounded cone at the top, electrified at the wire end, beside the axis
    f.poly([(x + 40, top + 14), (x + 46, top + 14), (x + 43, top + 70)], "inkl", close=True)
    f.poly([(x + 40, bot - 18), (x + 46, bot - 18), (x + 43, bot - 70)], "", "fill:var(--wire);stroke:var(--wire);stroke-width:1.4", close=True)
    # grading ring edge-on and clamp
    f.add(f'<ellipse cx="{x}" cy="{bot - 30}" rx="52" ry="7" style="fill:none;stroke:var(--wire);stroke-width:5"/>')
    f.add(f'<rect x="{x - 10}" y="{bot - 6}" width="20" height="14" style="fill:var(--wire);stroke:none"/>')
    f.add(f'<circle class="wp" cx="{x}" cy="{bot}" r="4"/>')
    # scale
    sx = 150
    f.path(f"M{sx},{top} L{sx},{bot}", "inkl")
    for frac, lab in ((0, "0 — the top"), (0.5, "0.5"), (1, "1 — the wire point")):
        yy = top + (bot - top) * frac
        f.path(f"M{sx - 6},{yy} L{sx + 6},{yy}", "inkl")
        f.text(sx - 10, yy + 4, lab, "e lab")
    f.text(sx - 10, top - 26, "Position: fraction, or metres from the top", "lab")
    f.label(x + 52, bot - 30, 480, bot - 60, "grading ring (torus), electrified")
    f.label(x + 10, bot + 2, 480, bot + 8, "clamp, electrified")
    f.label(x + 46, bot - 50, 480, bot - 110, "line-side horn, electrified")
    f.label(x + 46, top + 40, 480, top + 50, "tower-side horn, grounded")
    f.label(x + 12, top, 480, top - 6, "top fitting, grounded")
    f.label(x + 14, top + 180, 480, top + 160, "insulator, insulated (drawn, not measured)")
    f.hdim2(x, x + 43, top + 96, "offset across", above=False)
    # axes
    ox, oy = 170, 430
    f.arrow(ox, oy, ox, oy + 36, "ink", 1.3, 7)
    f.text(ox + 6, oy + 34, "axis", "sm")
    f.arrow(ox, oy, ox + 44, oy, "acc", 1.3, 7)
    f.text(ox + 48, oy + 4, "across", "sm")
    # torus detail
    tx, ty = 760, 360
    f.text(tx, 250, "a torus, from above", "c")
    f.add(f'<circle cx="{tx}" cy="{ty}" r="60" style="fill:none;stroke:var(--wire);stroke-width:14"/>')
    f.hdim2(tx - 67, tx + 67, ty - 84, "D: outer diameter")
    f.label(tx + 52, ty + 30, tx + 20, ty + 96, "t: tube (its thickness)")
    return f


# =====================================================================================
# The structure screen: a string's two angles
# =====================================================================================
def string_angles():
    f = Fig("string-angles", 860, 380, "A string's angle from straight down and its direction in plan",
            "Left, a string seen across its plane: the angle from straight down measured from "
            "the vertical below its attachment point — 0° hanging, 90° level, 180° straight up. "
            "Right, seen from above: the direction in plan measured clockwise from ahead — with "
            "ahead at 0°, right 90°, back 180°, left 270°. Its length and the two angles place "
            "the wire point.")
    f.text(20, 26, "Length + angle from straight down + direction in plan = the wire point", "t")
    ax, ay, L = 220, 90, 190
    f.add(f'<circle class="ap" cx="{ax}" cy="{ay}" r="6"/>')
    f.path(f"M{ax},{ay} L{ax},{ay + L + 20}", "dash")
    a = 35
    ex, ey = ax + L * math.sin(math.radians(a)), ay + L * math.cos(math.radians(a))
    f.path(f"M{ax},{ay} L{ex:.1f},{ey:.1f}", "str")
    f.add(f'<circle class="wp" cx="{ex:.1f}" cy="{ey:.1f}" r="6"/>')
    f.arc(ax, ay, 70, 90, 90 - a, "inkl")
    f.text(ax - 12, ay + 76, "angle from straight down", "e lab")
    f.text(ex + 10, ey + 4, "wire point", "lab")
    f.text((ax + ex) / 2 + 12, (ay + ey) / 2 - 6, "length", "lab")
    f.text(ax, ay + L + 44, "0° hanging · 90° level · 180° straight up (a post)", "c lab")
    # plan
    cx, cy, r = 620, 190, 110
    f.arc(cx, cy, r, 0, 360, "thin", n=90)
    for k, name in enumerate(("ahead 0°", "right 90°", "back 180°", "left 270°")):
        x, y = scr(cx, cy, r + 22, -90 + 90 * k)
        f.text(x, y + 4, name, "c lab" if k % 2 == 0 else ("lab" if k == 1 else "e lab"))
    f.path(f"M{cx},{cy + r} L{cx},{cy - r}", "dash")
    f.add(f'<circle class="ap" cx="{cx}" cy="{cy}" r="6"/>')
    d = 120
    px, py = scr(cx, cy, 80, -90 + d)
    f.path(f"M{cx},{cy} L{px:.1f},{py:.1f}", "str")
    f.add(f'<circle class="wp" cx="{px:.1f}" cy="{py:.1f}" r="6"/>')
    f.arc(cx, cy, 44, -90, -90 + d, "inkl")
    hx, hy = scr(cx, cy, 44, -90 + d)
    f.arrow(hx + 6, hy - 6, hx, hy, "ink", 1.3, 7)
    f.text(cx + 40, cy - 40, "direction in plan, clockwise", "lab")
    f.text(cx, cy + r + 50, "in the project's angles (Angles around structures)", "c lab")
    return f


# =====================================================================================
# Bill of materials: cut length, order length, jumper halves
# =====================================================================================
def order_length():
    f = Fig("order-length", 860, 420, "Cut length, order length and a jumper's halves",
            "A strain section of three spans between two strain structures. The cut length per "
            "wire is the sum of the spans' unstressed lengths at the stringing condition. The "
            "order length per wire adds the allowance percentage of it and a tail at each end. "
            "At the strain structure a jumper: one piece, or two halves overlapping by the "
            "jumper overlap, each half half of the jumper's order length. With a drum length, "
            "consecutive sections run on through a strain structure from one drum while the "
            "chain fits, with a tail at its two ends only.")
    f.text(20, 26, "Cut lengths are counted; the order lengths stand beside them", "t")
    gy = 250
    tf.ground(f, 30, 830, gy)
    xs = [60, 220, 380, 540, 700, 800]
    top = 90
    for k, x in enumerate(xs):
        f.path(f"M{x},{gy} L{x},{top}", "st")
        f.path(f"M{x - 16},{top + 10} L{x + 16},{top + 10}", "st")
    strain = {0, 3}
    for k in range(len(xs) - 1):
        xa = xs[k] + (10 if k in strain else 0)
        xb = xs[k + 1] - (10 if k + 1 in strain else 0)
        f.poly(parab(xa, top + 14, xb, top + 14, 40), "wire")
    for k in strain:
        if k > 0:
            f.poly(parab(xs[k] - 10, top + 14, xs[k] + 10, top + 14, 22), "acc")
    f.text(xs[3], top - 10, "jumper", "c lab")
    # dimensions
    f.hdim2(xs[0] + 10, xs[3] - 10, 290, "cut length per wire = Σ spans' unstressed lengths", above=False)
    f.text(300, 332, "order per wire = cut × (1 + allowance %) + 2 × tail", "c")
    f.arrow(xs[0] - 22, 300, xs[0] + 8, 300, "muted", 1.1, 6)
    f.text(xs[0] - 24, 318, "tail", "c lab")
    f.arrow(xs[3] + 20, 300, xs[3] - 10, 300, "muted", 1.1, 6)
    f.text(xs[3] + 22, 318, "tail", "c lab")
    # jumper halves
    jx, jy = 640, 360
    f.path(f"M{jx - 80},{jy} L{jx + 10},{jy}", "wire")
    f.path(f"M{jx - 10},{jy + 8} L{jx + 80},{jy + 8}", "wire2")
    f.hdim2(jx - 10, jx + 10, jy - 10, "overlap")
    f.text(jx, jy + 32, "two halves, each = (jumper cut × (1 + %) + overlap) / 2", "c lab")
    f.text(300, 360, "drums: sections run on through strain structures while the chain fits;", "c lab")
    f.text(300, 378, "a tail at the chain's two ends only; else cut at a strain structure", "c lab")
    return f


FIGURES = [angles_around_structures, spotting_settings, spotting_design_condition, template_face, join_conductor_paths,
           colour_wheel, string_shapes, string_angles, order_length]


def main(argv):
    out = "docs/images/structures"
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
