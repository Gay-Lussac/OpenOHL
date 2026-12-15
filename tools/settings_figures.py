#!/usr/bin/env python3
"""Write the drawings of the help pages on loads, weather and the calculation settings
(docs/images/settings/*.svg and docs/images/loads/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/settings_figures.py            # writes docs/images/settings/, loads/
    python3 -I tools/settings_figures.py OUT --theme light|dark [--fit 760]
                                                    # copies with one palette forced, in OUT

The drawings are invented sketches (no real line), schematic and not to scale unless a
page's own numbers are drawn. Palette, style and helpers are the theory manual's
(tools/theory_figures.py, itself on the glossary's): colours as CSS custom properties
switched by `prefers-color-scheme`, every drawing paints its own background, system fonts
only, nothing external loaded. Labels use the user guide's words for the windows'
settings: after a change of a page or a setting's name, change them here and run the
script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig, parab = tf.Fig, tf.parab


def tower(f, x, y_ground, y_top, arm=26):
    """A plain structure: a mast from the ground to its top with one arm to the right."""
    f.path(f"M{x},{y_ground} L{x},{y_top}", "st")
    f.path(f"M{x - arm},{y_top + 14} L{x + arm},{y_top + 14}", "st")


# =====================================================================================
# Creep-Stretch: the two final states
# =====================================================================================
def creep_states():
    f = Fig("creep-states", 860, 380, "The final states after creep and after load",
            "Left, stress against strain: the initial curve from zero, the creep curve below "
            "it; from the point reached on each, the final modulus line goes down to the "
            "permanent set on the strain axis. Right, a span in profile: the wire as strung, "
            "after load and after creep, each longer and lower.")
    f.text(20, 26, "Creep-Stretch: each final state leaves a permanent set", "t")
    # Left: stress-strain.
    ox, oy, W, H = 70.0, 320.0, 330.0, 240.0
    f.arrow(ox, oy, ox + W + 20, oy, "muted", 1.2, 8)
    f.arrow(ox, oy, ox, oy - H - 20, "muted", 1.2, 8)
    f.text(ox + W + 18, oy + 18, "strain", "lab e")
    f.text(ox - 8, oy - H - 24, "stress", "lab")

    def curve(k, n=40):
        return [(ox + W * t, oy - H * (1 - math.exp(-k * t)) / (1 - math.exp(-k))) for t in
                (i / n for i in range(n + 1))]

    f.poly(curve(2.6), "wire")
    f.label(ox + W * 0.55, oy - H * 0.86, ox + W * 0.42, oy - H - 6, "initial curve")
    creep = [(x + 0.16 * W * (1 - (oy - y) / H) * 0 + 34 * ((oy - y) / H), y)
             for x, y in curve(2.6)]
    f.poly(creep, "wire2")
    f.label(creep[22][0], creep[22][1], creep[22][0] + 60, creep[22][1] + 30, "creep curve (10 years)")
    # After load: from a high point of the initial curve down the final modulus.
    lx, ly = curve(2.6)[34]
    set_l = lx - (oy - ly) / 2.4
    f.path(f"M{lx},{ly} L{set_l},{oy}", "acc")
    f.dot(lx, ly, 3.5, "acc")
    f.text(lx + 6, ly - 6, "the heaviest load", "lab")
    # After creep: from the everyday tension on the creep curve.
    cx, cy = creep[12]
    set_c = cx - (oy - cy) / 2.4
    f.path(f"M{cx},{cy} L{set_c},{oy}", "acc ds")
    f.dot(cx, cy, 3.5, "acc")
    f.text(cx + 8, cy + 14, "everyday tension, held", "lab")
    f.dot(set_l, oy, 3.5, "ink")
    f.dot(set_c, oy, 3.5, "ink")
    f.text(set_l, oy + 18, "set after load", "lab c")
    f.text(set_c, oy + 34, "set after creep", "lab c")
    f.text(ox + 4, oy + 52, "final modulus lines (accent): the wire unloaded keeps its set", "lab")
    # Right: the span.
    x0, x1, yt = 500.0, 820.0, 90.0
    tower(f, x0, 330, yt - 14)
    tower(f, x1, 330, yt - 14)
    tf.ground(f, 470, 850, 330)
    f.poly(parab(x0, yt, x1, yt, 90, 50), "wire")
    f.poly(parab(x0, yt, x1, yt, 118, 50), "acc")
    f.poly(parab(x0, yt, x1, yt, 136, 50), "wire2")
    mx = (x0 + x1) / 2
    f.label(mx - 4, yt + 90, mx - 14, yt + 44, "as strung (initial)", end=True)
    f.label(mx + 40, yt + 112, mx + 90, yt + 190, "after load")
    f.label(mx - 30, yt + 134, mx - 70, yt + 200, "after creep", end=True)
    f.text(x0 - 30, 360, "The longer wire sags more; per case the longer governs.", "lab")
    return f


# =====================================================================================
# Bimetallic conductor model: the hot sag of the three models
# =====================================================================================
def bimetallic_models():
    f = Fig("bimetallic-models", 760, 380, "Hot sag of the bimetallic models",
            "Sag of the benchmark 300 m span against the conductor temperature: one curve "
            "below the knee point at 140.6 °C; above it compression without limit sags most "
            "(10.644 m at 150 °C), the bird cage least (10.523 m), a compression limit between.")
    f.text(20, 26, "Above the knee point the models part (the benchmark span, 300 m)", "t")
    ox, oy, W, H = 90.0, 320.0, 600.0, 250.0
    t0, t1, s0, s1 = 120.0, 160.0, 9.6, 10.9

    def X(t):
        return ox + W * (t - t0) / (t1 - t0)

    def Y(s):
        return oy - H * (s - s0) / (s1 - s0)

    f.arrow(ox, oy, ox + W + 20, oy, "muted", 1.2, 8)
    f.arrow(ox, oy, ox, oy - H - 20, "muted", 1.2, 8)
    for t in (120, 130, 140, 150, 160):
        f.path(f"M{X(t)},{oy} L{X(t)},{oy + 5}", "thin")
        f.text(X(t), oy + 20, f"{t} °C", "lab c")
    for s in (9.6, 9.8, 10.0, 10.2, 10.4, 10.6, 10.8):
        f.path(f"M{ox - 5},{Y(s)} L{ox},{Y(s)}", "thin")
        f.text(ox - 8, Y(s) + 4, f"{s:.1f} m", "lab e")
    # The default keeps the composite's expansion: one straight line through the knee;
    # the bird cage goes on with the core's (about 0.61 of it: 11.5 / 18.85). The two
    # values at 150 °C are the page's; the lines between are schematic.
    knee, up, bc = 140.64, 10.644, 10.523
    slope_up = (up - bc) / ((150 - knee) * (1 - 11.5 / 18.85))
    s_knee = up - slope_up * (150 - knee)
    slope_bc = (bc - s_knee) / (150 - knee)
    slope_lim = (slope_up + slope_bc) / 2
    f.path(f"M{X(t0)},{Y(s_knee - slope_up * (knee - t0))} L{X(knee)},{Y(s_knee)}", "wire")
    for slope, cls in ((slope_up, "wire"), (slope_lim, "acc ds"), (slope_bc, "wire2")):
        f.path(f"M{X(knee)},{Y(s_knee)} L{X(156)},{Y(s_knee + slope * (156 - knee))}", cls)
    f.path(f"M{X(knee)},{oy} L{X(knee)},{Y(s_knee) - 30}", "thin dt")
    f.text(X(knee) - 6, Y(s_knee) - 36, "knee point 140.6 °C", "lab e")
    f.dot(X(150), Y(up), 3.5, "ink")
    f.dot(X(150), Y(bc), 3.5, "ink")
    f.label(X(150), Y(up), X(150) - 70, Y(up) - 34, "compression, no limit (default): 10.644 m", end=True)
    f.label(X(156), Y(s_knee + slope_lim * (156 - knee)), X(156) + 14,
            Y(s_knee + slope_lim * (156 - knee)) + 2, "a limit")
    f.label(X(150), Y(bc), X(150) + 30, Y(bc) + 40, "bird cage: 10.523 m")
    f.text(ox, 364, "Strung at 28 kN and 20 °C; values at 150 °C computed (tbbim-002, -003), "
           "the lines between schematic.", "lab")
    return f


# =====================================================================================
# Display weather cases: a wind and its mirror, two cases (2026-12-15)
# =====================================================================================
def display_mirror():
    f = Fig("display-mirror", 760, 330, "A wind and its mirror about the line: two cases",
            "Plan of a line going up the page: a wind from the right at 90° blows the wire to "
            "the left, its mirror from the left at 270° blows it to the right; a wind at θ "
            "from ahead-right and its mirror at 360° − θ.")
    f.text(20, 26, "Each case drawn as it is given; both drawn when both are ticked", "t")
    for cx, ang, mir, name, mname in ((250, 90, 270, "90°, from the right", "270°, mirror"),
                                      (590, 40, 320, "θ = 40°", "360° − θ = 320°")):
        y0, y1 = 290, 60
        f.path(f"M{cx},{y0} L{cx},{y1}", "thin ds")
        f.arrow(cx, y0 - 10, cx, y0 - 40, "muted", 1.2, 7)
        f.text(cx + 6, y0 - 16, "ahead", "lab")
        for a, cls, col, lab in ((ang, "wire", "wire", name), (mir, "wire2", "wire2", mname)):
            r = math.radians(a)
            # Where the wind comes from: 0° ahead (up), 90° right, clockwise.
            sx, sy = cx + 120 * math.sin(r), 175 - 120 * math.cos(r)
            ex, ey = cx + 40 * math.sin(r), 175 - 40 * math.cos(r)
            f.arrow(sx, sy, ex, ey, col, 2.0, 9)
            f.text(sx + (8 if math.sin(r) >= 0 else -8), sy - 6, lab, "lab" if math.sin(r) >= 0 else "lab e")
            # The wire blown away from the wind, across the line.
            side = -1 if math.sin(r) > 0 else 1
            f.path(f"M{cx},{y1 + 30} Q{cx + side * 46},175 {cx},{y0 - 50}", cls)
    f.text(20, 318, "The other side is a case of its own: tick it too to see both sides.", "lab")
    return f


# =====================================================================================
# Calculation options: four of the choices
# =====================================================================================
def calculation_options_parts():
    f = Fig("calculation-options-parts", 900, 330, "What four calculation options change",
            "Four small drawings: a jumper's load shared to its clamps by length (estimate) or "
            "its own pull along it; ice and wind per stretched metre; a section in the blocks "
            "over sheaves with the string swung against equal H with the string plumb; a span "
            "between structures of factors 1.0 and 1.4 taking 1.4 (worst) or 1.2 (mean).")
    f.text(20, 26, "Jumpers · loads per metre · in the blocks · local conditions", "t")
    # 1 Jumper.
    x0, x1, y = 40.0, 200.0, 110.0
    f.path(f"M{x0},{y} L{x0},{y - 40} M{x1},{y} L{x1},{y - 40}", "st")
    f.poly(parab(x0, y, x1, y, 70, 30), "wire")
    f.arrow(x0, y, x0, y + 46, "acc", 1.8, 8)
    f.arrow(x1, y, x1, y + 46, "acc", 1.8, 8)
    f.text(120, y + 96, "estimate: weight, ice, wind", "lab c")
    f.text(120, y + 112, "shared by length", "lab c")
    f.arrow(x0, y, x0 + 26, y + 40, "wire2", 1.8, 8)
    f.arrow(x1, y, x1 - 26, y + 40, "wire2", 1.8, 8)
    f.text(120, y + 132, "own pull: along the jumper too", "lab c")
    # 2 Stretched metre.
    bx = 250.0
    f.path(f"M{bx},{100} L{bx + 150},{100}", "thin")
    f.text(bx + 75, 92, "L₀ unstretched", "lab c")
    f.path(f"M{bx},{150} L{bx + 162},{150}", "wire")
    f.text(bx + 81, 142, "L = L₀ (1 + T/EA)", "lab c")
    for i in range(7):
        xx = bx + 6 + i * 25
        f.arrow(xx, 160, xx, 186, "acc", 1.3, 6)
    f.text(bx + 81, 208, "ice and wind per metre of L", "lab c")
    f.text(bx + 81, 224, "(default; per L₀: ~0.1 % less)", "lab c")
    # 3 In the blocks.
    cx = 520.0
    f.path(f"M{cx},{60} L{cx + 8},{100}", "str")
    f.ring(cx + 8, 104, 6, "ink", 1.8)
    f.poly(parab(cx - 110, 80, cx + 8, 110, 30, 20), "wire")
    f.poly(parab(cx + 8, 110, cx + 120, 70, 40, 20), "wire")
    f.text(cx, 160, "over sheaves: T equal both sides,", "lab c")
    f.text(cx, 176, "the string swings along the line", "lab c")
    f.text(cx, 200, "equal H: the string plumb", "lab c")
    f.path(f"M{cx},{60} L{cx},{100}", "thin ds")
    # 4 Local conditions.
    lx0, lx1, ly = 680.0, 860.0, 120.0
    tower(f, lx0, 220, ly - 14, 16)
    tower(f, lx1, 220, ly - 14, 16)
    f.poly(parab(lx0, ly, lx1, ly, 40, 30), "wire")
    f.text(lx0, 240, "factor 1.0", "lab c")
    f.text(lx1, 240, "factor 1.4", "lab c")
    f.text((lx0 + lx1) / 2, 268, "the span: 1.4 (worst, default)", "lab c")
    f.text((lx0 + lx1) / 2, 284, "or 1.2 (mean)", "lab c")
    return f


# =====================================================================================
# Wire colours: phases told apart by line code
# =====================================================================================
def wire_line_codes():
    f = Fig("wire-line-codes", 700, 200, "Phases drawn by system and line code",
            "Three phases of one system in its colour: the first solid, the second dash-dot, "
            "the third dash-dot-dot; an earth wire grey.")
    f.text(20, 26, "Drawn by system: the line code tells the phases apart", "t")
    rows = (("L1: solid", ""), ("L2: ·–·–", "stroke-dasharray:12 5 2 5"),
            ("L3: ·––·––", "stroke-dasharray:12 5 12 5 2 5"))
    for k, (name, dash) in enumerate(rows):
        y = 64 + k * 34
        f.path(f"M40,{y} L520,{y}", "wire", dash)
        f.text(540, y + 4, name, "lab")
    f.path("M40,170 L520,170", "thin")
    f.text(540, 174, "earth wire: grey", "lab")
    return f


# =====================================================================================
# Loads: the parts of a load case
# =====================================================================================
def load_case_parts():
    f = Fig("load-case-parts", 860, 400, "The parts of a load case at a structure",
            "A structure seen from above with the line through it: x to the right looking "
            "ahead, y ahead; at an attachment the load's components V, T and L; the spans "
            "behind and ahead, a broken span behind, ice on the spans ahead only; the wind on "
            "the body from θ.")
    f.text(20, 26, "Plan: the structure's axes and what each section of a case acts on", "t")
    cx, cy = 430.0, 210.0
    # The line through the structure, going up the page (ahead).
    f.path(f"M{cx},{380} L{cx},{40}", "wire")
    f.path(f"M{cx - 50},{cy} L{cx + 50},{cy}", "st")
    f.add(f'<rect x="{cx - 14}" y="{cy - 14}" width="28" height="28" class="box"/>')
    f.dot(cx, cy, 4, "ink")
    f.arrow(cx, cy, cx + 90, cy, "acc", 2.0, 9)
    f.text(cx + 96, cy + 4, "T, x: across, to the right", "lab")
    f.arrow(cx, cy, cx, cy - 90, "acc", 2.0, 9)
    f.text(cx + 8, cy - 94, "L, y: ahead", "lab")
    f.ring(cx, cy, 9, "acc", 2.0)
    f.text(cx - 18, cy + 30, "V: down (into the page)", "lab e")
    f.text(cx - 10, 60, "spans ahead", "lab e")
    f.text(cx - 10, 372, "spans behind", "lab e")
    # Section 4: ice on the spans ahead only.
    f.path(f"M{cx - 7},{70} L{cx - 7},{cy - 20}", "f2", "stroke:var(--wire2);stroke-width:7;stroke-opacity:.35")
    f.label(cx - 11, 110, cx - 60, 140, "4 ice × on the spans ahead (a rule)", end=True)
    # Section 3: a broken span behind.
    f.path(f"M{cx - 9},{300} L{cx + 9},{312} M{cx - 9},{312} L{cx + 9},{300}", "st")
    f.label(cx + 10, 306, cx + 70, 336, "3 a span broken")
    # Section 5: the wind on the body from θ.
    th = math.radians(60)
    sx, sy = cx + 220 * math.sin(th), cy - 220 * math.cos(th)
    ex, ey = cx + 60 * math.sin(th), cy - 60 * math.cos(th)
    f.arrow(sx, sy, ex, ey, "wire2", 2.0, 9)
    f.text(sx + 6, sy - 6, "5 the wind on the body, from θ", "lab")
    f.arc(cx, cy, 44, -90, -90 + 60, "thin")
    f.text(cx + 22, cy - 50, "θ", "lab i")
    # Section 2 and 7 notes.
    f.text(20, 300, "1 weather, the wires' condition", "lab")
    f.text(20, 318, "2 the wind on the wires: a side or a direction", "lab")
    f.text(20, 336, "6 ice and snow on the members", "lab")
    f.text(20, 354, "7 factors × V, × T, × L; φ on capacities", "lab")
    return f


def groups_union():
    f = Fig("groups-union", 860, 330, "What a structure takes: the union of its groups",
            "Three groups as sets of structures with their cases; a structure in two groups "
            "takes the union; a structure in no group takes every case; a case's own list adds "
            "or excludes one case for one structure.")
    f.text(20, 26, "Groups give cases; a structure takes the union of its groups' cases", "t")
    xs = {f"T{k}": 70 + (k - 1) * 120 for k in range(1, 8)}
    y = 250
    for name, x in xs.items():
        f.add(f'<rect x="{x - 18}" y="{y - 14}" width="36" height="28" class="box"/>')
        f.text(x, y + 5, name, "lab c")
    groups = (("suspension (picked T2, T4, T6): everyday, wind", ["T2", "T4", "T6"], 120, "wire"),
              ("angle (rule: line angle 10–30°, T3): everyday, wind, ice", ["T3"], 150, "wire2"),
              ("crossing (picked T4): ice", ["T4"], 180, "acc"))
    for k, (title, members, gy, cls) in enumerate(groups):
        ly = 52 + k * 18
        f.path(f"M20,{ly - 4} L44,{ly - 4}", cls)
        f.text(52, ly, title, "lab")
        for m in members:
            f.path(f"M{xs[m]},{gy} L{xs[m]},{y - 16}", cls)
            f.dot(xs[m], gy, 3.5, "ink")
    for name, l1, l2 in (("T1", "no group:", "every case"), ("T4", "everyday, wind,", "ice (union)"),
                         ("T5", "no group,", "wind excluded"), ("T7", "no group:", "every case")):
        f.text(xs[name], y + 34, l1, "lab c")
        f.text(xs[name], y + 50, l2, "lab c")
    f.text(20, 318, "T5: in no group, so every case — but the own list of wind excludes it.", "lab")
    return f


FIGURES = (
    ("settings", creep_states),
    ("settings", bimetallic_models),
    ("settings", display_mirror),
    ("settings", calculation_options_parts),
    ("settings", wire_line_codes),
    ("loads", load_case_parts),
    ("loads", groups_union),
)


def main(argv):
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
    root = args[0] if args else None
    for sub, make in FIGURES:
        out = root or os.path.join("docs/images", sub)
        os.makedirs(out, exist_ok=True)
        fig = make()
        with open(os.path.join(out, fig.name + ".svg"), "w", encoding="utf-8") as fh:
            fh.write(fig.svg(theme, fit))
    print(f"{len(FIGURES)} drawings written")


if __name__ == "__main__":
    main(sys.argv[1:])
