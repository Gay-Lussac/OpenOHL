#!/usr/bin/env python3
"""Write the drawings of the help pages on the electrical, thermal and analysis windows
(docs/images/analyses/*.svg): ice shedding, the thermal rating's four pages, the string
checks, the as-built wires, the buildings (fields) and the line parameters' rows.

Standard library only; run from the repository root with

    python3 -I tools/analysis_figures.py            # writes docs/images/analyses/
    python3 -I tools/analysis_figures.py OUT --theme light|dark [--fit 760]
                                                    # copies with one palette forced, in OUT

The drawings are invented sketches (no real line), schematic and not to scale. Palette,
style and helpers are the theory manual's (tools/theory_figures.py, itself on the
glossary's): colours as CSS custom properties switched by `prefers-color-scheme`, every
drawing paints its own background, system fonts only, nothing external loaded. Labels use
the user guide's words for the windows' settings: after a change of a page or a setting's
name, change them here and run the script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig, parab = tf.Fig, tf.parab


def tower(f, x, y_ground, y_top, arm=22):
    """A plain structure: a mast from the ground to its top with an arm each side."""
    f.path(f"M{x},{y_ground} L{x},{y_top}", "st")
    f.path(f"M{x - arm},{y_top + 12} L{x + arm},{y_top + 12}", "st")


def catenary_pts(x0, y0, x1, y1, sag, n=40):
    return parab(x0, y0, x1, y1, sag, n)


# =====================================================================================
# Ice shedding: one span alone or every span
# =====================================================================================
def ice_shedding_spans():
    f = Fig("ice-shedding-spans", 900, 420, "Ice shedding: the spans shedding",
            "Left, one span alone sheds its ice: its neighbours stay iced and hold the iced "
            "tension through the strings, the bare wire rises on the catenary of that "
            "tension, the largest rise. Right, every span sheds: the section is solved bare, "
            "the tension drops, the wire rises less. In both the jump is k times the rise and "
            "the clearance after the jump is measured to the wire above, which keeps its ice.")
    f.text(20, 26, "Spans shedding: one span alone, or every span of the wire", "t")
    for k, (x0, title, rise, all_spans) in enumerate([
            (30, "one span alone (tension held): the largest rise", 34, False),
            (470, "every span (bare case solved): a smaller rise", 20, True)]):
        xs = [x0 + 10, x0 + 140, x0 + 270, x0 + 400]
        yt, yl = 90, 150
        tf.ground(f, x0, x0 + 410, 330)
        for x in xs:
            tower(f, x, 330, yt - 12)
        f.text(x0 + 205, 56, title, "lab c")
        for i in range(3):
            a, b = xs[i], xs[i + 1]
            # The wire above: always iced.
            f.poly(catenary_pts(a, yt, b, yt, 46), "wire2")
            middle = i == 1
            sheds = all_spans or middle
            iced_sag = 92
            f.poly(catenary_pts(a, yl, b, yl, iced_sag), "wire" if not sheds else "wire ds")
            if sheds:
                bare = iced_sag - rise
                f.poly(catenary_pts(a, yl, b, yl, bare), "inkl")
                jump = iced_sag - 2 * rise
                f.poly(catenary_pts(a, yl, b, yl, jump), "acc")
        # Labels on the middle span.
        a, b = xs[1], xs[2]
        mx = (a + b) / 2
        f.vdim2(mx + 2, yl + 92, yl + 92 - rise, "Δ")
        yjump = yl + 92 - 2 * rise
        yabove = yt + 46
        f.vdim2(mx - 16, yabove + 2, yjump - 2, "c", left=True)
        if k == 0:
            for n, (cls, words) in enumerate([("wire2", "the wire above (iced)"),
                                              ("wire ds", "iced (before)"),
                                              ("inkl", "bare at rest"),
                                              ("acc", "jumped: iced + k Δ")]):
                lx, ly = 40 + (n % 2) * 220, 372 + (n // 2) * 20
                f.path(f"M{lx},{ly - 4} L{lx + 30},{ly - 4}", cls)
                f.text(lx + 38, ly, words, "lab")
        if k == 0:
            f.text(x0 + 205, 352, "the neighbours keep their ice and hold the tension", "lab c")
        else:
            f.text(x0 + 205, 352, "the section re-balanced bare: the tension drops", "lab c")
    return f


# =====================================================================================
# Thermal rating: the four pages
# =====================================================================================
def thermal_pages():
    f = Fig("thermal-pages", 900, 440, "Thermal rating: what each page computes",
            "Four small graphs. Ampacity: the steady conductor temperature rising with the "
            "current, the current read where it reaches the maximum temperature. Temperature "
            "at a current: the same curve read the other way, the temperature at the given "
            "current. Step change: the temperature over time after the current steps up, "
            "from the steady temperature before to the one after, and the time it takes to "
            "reach a temperature. Clearance: the clearance to the ground falling as the "
            "conductor heats, the limit temperature where it reaches the rule's distance.")
    f.text(20, 26, "The four pages of the Thermal rating window", "t")
    W, H = 170.0, 130.0

    def axes(ox, oy, xl, yl, title):
        f.arrow(ox, oy, ox + W + 14, oy, "muted", 1.1, 7)
        f.arrow(ox, oy, ox, oy - H - 14, "muted", 1.1, 7)
        f.text(ox + W + 10, oy - 8, xl, "lab e")
        f.text(ox - 6, oy - H - 18, yl, "lab")
        f.text(ox + W / 2, oy - H - 40, title, "c")

    def heat(ox, oy):
        """Steady temperature against current: rising faster than linearly."""
        return [(ox + W * t, oy - 18 - (H - 24) * (t ** 1.7)) for t in (i / 40 for i in range(41))]

    # 1 Ampacity.
    ox, oy = 50, 240
    axes(ox, oy, "current I", "T", "Ampacity")
    c = heat(ox, oy)
    f.poly(c, "wire")
    tmax_y = oy - 18 - (H - 24) * 0.72 ** 1.7
    f.path(f"M{ox},{tmax_y:.1f} L{ox + W},{tmax_y:.1f}", "acc ds")
    f.text(ox + 4, tmax_y - 6, "maximum temperature", "lab")
    xi = ox + W * 0.72
    f.path(f"M{xi:.1f},{tmax_y:.1f} L{xi:.1f},{oy}", "inkl ds")
    f.dot(xi, tmax_y, 3.5, "acc")
    f.text(xi, oy + 16, "ampacity", "lab c")
    # 2 Temperature at a current.
    ox = 280
    axes(ox, oy, "current I", "T", "Temperature at a current")
    c = heat(ox, oy)
    f.poly(c, "wire")
    xi = ox + W * 0.55
    yi = oy - 18 - (H - 24) * 0.55 ** 1.7
    f.path(f"M{xi:.1f},{oy} L{xi:.1f},{yi:.1f} L{ox},{yi:.1f}", "inkl ds")
    f.dot(xi, yi, 3.5, "acc")
    f.text(xi, oy + 16, "the circuit's current", "lab c")
    f.text(ox + 6, yi - 6, "steady T", "lab")
    # 3 Step change.
    ox = 510
    axes(ox, oy, "time", "T", "Step change")
    t0, t1 = 40.0, 110.0
    pts = []
    for i in range(61):
        s = i / 60
        tau = 0.28
        pts.append((ox + 20 + (W - 20) * s, oy - t0 - (t1 - t0) * (1 - math.exp(-s / tau))))
    f.path(f"M{ox},{oy - t0} L{ox + 20},{oy - t0}", "wire")
    f.poly(pts, "wire")
    f.path(f"M{ox},{oy - t1} L{ox + W},{oy - t1}", "inkl dt")
    f.text(ox + W, oy - t1 - 6, "steady after", "lab e")
    f.text(ox + 24, oy - t0 + 14, "steady before", "lab")
    f.path(f"M{ox + 20},{oy} L{ox + 20},{oy - 8}", "inkl")
    f.text(ox + 20, oy + 16, "step", "lab c")
    yr = oy - t0 - (t1 - t0) * 0.8
    sr = -0.28 * math.log(0.2)
    xr = ox + 20 + (W - 20) * sr
    f.path(f"M{ox},{yr:.1f} L{xr:.1f},{yr:.1f} L{xr:.1f},{oy}", "acc ds")
    f.text(xr + 4, oy + 16, "time to reach", "lab")
    # 4 Clearance.
    ox = 740
    W2 = 130
    f.arrow(ox, oy, ox + W2 + 14, oy, "muted", 1.1, 7)
    f.arrow(ox, oy, ox, oy - H - 14, "muted", 1.1, 7)
    f.text(ox + W2 + 10, oy - 8, "T", "lab e")
    f.text(ox - 6, oy - H - 18, "clearance", "lab")
    f.text(ox + W2 / 2, oy - H - 40, "Clearance", "c")
    cl = [(ox + W2 * t, oy - H + 10 + (H - 30) * t ** 1.15) for t in (i / 30 for i in range(31))]
    f.poly(cl, "wire")
    yd = oy - 52
    f.path(f"M{ox},{yd} L{ox + W2},{yd}", "acc ds")
    f.text(ox + 4, yd - 6, "rule's distance", "lab")
    tl = ((H - 10 - 52) / (H - 30)) ** (1 / 1.15)
    xl = ox + W2 * tl
    f.dot(xl, yd, 3.5, "acc")
    f.path(f"M{xl:.1f},{yd} L{xl:.1f},{oy}", "inkl ds")
    f.text(xl, oy + 16, "limit", "lab c")
    # The heat balance beneath.
    f.text(450, 300, "Every page: heat in = heat out", "c")
    f.text(450, 326, "Joule I²R(T) + the sun  =  convection by the wind + radiation", "c")
    f.text(450, 352, "steady (Ampacity, Temperature, Clearance)  ·  m c dT/dt = in − out over "
           "time (Step change)", "lab c")
    f.text(450, 390, "Ampacity: solved for I at the maximum temperature.  Temperature: solved "
           "for T at the current.", "lab c")
    f.text(450, 412, "Clearance: each section solved again hotter until a ground or point rule "
           "fails (or once, at the current's temperature).", "lab c")
    return f


# =====================================================================================
# String checks: what is checked
# =====================================================================================
def string_checks():
    f = Fig("string-checks", 900, 380, "String checks: load, swing and uplift",
            "Left, across the line: a suspension string swung by the wind from straight down "
            "by its swing angle, its axial force along it. Middle, along the line: the string "
            "swung towards the longer or higher span by its swing along. Right, uplift: a "
            "suspension string whose wires pull it up rather than down goes slack (a "
            "flexible string) or is pushed into compression (a post), against the compression "
            "it may take.")
    f.text(20, 26, "String checks: the load, the swing and the uplift of each string", "t")
    # Across.
    cx, cy, L = 150, 90, 150
    f.path(f"M{cx - 60},{cy} L{cx + 60},{cy}", "st")
    f.path(f"M{cx},{cy} L{cx},{cy + L}", "dash")
    a = math.radians(32)
    ex, ey = cx + L * math.sin(a), cy + L * math.cos(a)
    f.path(f"M{cx},{cy} L{ex:.1f},{ey:.1f}", "str")
    f.dot(ex, ey, 5, "wire")
    f.arc(cx, cy, 60, 90, 90 - 32, "thin")
    f.text(cx - 8, cy + 56, "swing across", "lab e")
    f.arrow(cx - 70, ey - 10, cx - 20, ey - 10, "acc", 1.8, 9)
    f.text(cx - 70, ey - 18, "wind", "lab")
    f.arrow(ex, ey, cx + (ex - cx) * 0.45, cy + (ey - cy) * 0.45, "ink", 1.6, 8)
    f.text(ex - 4, ey + 26, "axial force (load)", "lab e")
    f.text(cx, 330, "across the line", "c")
    f.text(cx, 350, "its load against its maximum load", "lab c")
    # Along.
    cx = 450
    f.path(f"M{cx - 20},{cy} L{cx + 20},{cy}", "st")
    f.path(f"M{cx},{cy} L{cx},{cy + L}", "dash")
    a = math.radians(-14)
    ex, ey = cx + L * math.sin(a), cy + L * math.cos(a)
    f.path(f"M{cx},{cy} L{ex:.1f},{ey:.1f}", "str")
    f.dot(ex, ey, 5, "wire")
    f.poly(parab(ex - 150, ey - 30, ex, ey, 26, 30), "wire")
    f.poly(parab(ex, ey, ex + 160, ey - 10, 20, 30), "wire")
    f.arc(cx, cy, 70, 90, 104, "thin")
    f.text(cx - 110, cy + 60, "swing along", "lab")
    f.text(cx, 330, "along the line", "c")
    f.text(cx, 350, "its swing against its own limits and the rule's", "lab c")
    # Uplift.
    cx = 760
    f.path(f"M{cx - 30},{cy} L{cx + 30},{cy}", "st")
    f.path(f"M{cx},{cy} L{cx},{cy + 120}", "str ds")
    f.dot(cx, cy + 120, 5, "wire")
    f.poly(parab(cx, cy + 120, cx - 120, cy + 40, 14, 30), "wire")
    f.poly(parab(cx, cy + 120, cx + 120, cy + 50, 12, 30), "wire")
    f.arrow(cx, cy + 120, cx, cy + 66, "acc", 1.8, 9)
    f.text(cx + 10, cy + 84, "net pull upwards", "lab")
    f.text(cx - 10, cy + 40, "string slack", "lab e")
    f.text(cx, 330, "uplift (suspension strings)", "c")
    f.text(cx, 350, "slack, or pushed beyond", "lab c")
    f.text(cx, 366, "the compression it may take", "lab c")
    return f


# =====================================================================================
# As-built wires: the fitted catenary against the model
# =====================================================================================
def wire_fit():
    f = Fig("wire-fit", 860, 390, "As-built wires: the catenary fitted to the LiDAR points",
            "A span from the side: the LiDAR points of the wire classes near it (dots), the "
            "catenary fitted to them (solid), the model's wire in still air (dashed), and the "
            "differences of the sag and of the height at mid-span; an outlier far from the "
            "wire is dropped. The model solved again at other temperatures until it hangs "
            "the same as the fitted wire: the temperature at the survey.")
    f.text(20, 26, "As-built wires: a catenary fitted to the points, the model compared", "t")
    x0, x1, y = 80, 700, 90
    tf.ground(f, 40, 760, 320)
    tower(f, x0, 320, y - 12)
    tower(f, x1, 320, y - 12)
    fit = parab(x0, y, x1, y, 150, 60)
    model = parab(x0, y, x1, y, 130, 60)
    f.poly(model, "inkl ds")
    f.poly(fit, "wire")
    import random
    rnd = random.Random(7)
    for i in range(4, 57, 2):
        px, py = fit[i]
        f.dot(px + rnd.uniform(-2, 2), py + rnd.uniform(-3, 3), 2.2, "wire2")
    f.dot(330, 150, 2.6, "acc")
    f.label(330, 150, 300, 120, "an outlier: dropped", end=True)
    mx = (x0 + x1) / 2
    f.vdim2(mx + 40, y + 130, y + 150, "Δ sag", cls="sm")
    f.label(model[18][0], model[18][1], model[18][0] + 40, model[18][1] - 50, "the model in still air")
    f.label(fit[42][0], fit[42][1], fit[42][0] + 30, fit[42][1] + 50, "the fitted catenary")
    f.label(fit[52][0], fit[52][1] - 2, 600, 120, "LiDAR points of the wire classes", end=True)
    f.text(40, 350, "The model is solved again hotter or colder until it hangs the same as the "
           "fitted wire: the temperature at the survey;", "lab")
    f.text(40, 370, "the differences of the sag and of the height at mid-span are listed per span.",
           "lab")
    return f


# =====================================================================================
# Buildings (fields): the cuts and the places
# =====================================================================================
def building_cuts():
    f = Fig("building-cuts", 860, 372, "Buildings (fields): the cuts and the places",
            "In plan: the line's centre line, the buildings near it found from the point "
            "cloud's building classes or the survey's building codes, a cut across the line "
            "at each building (for the 2D field profiles) and a point at each place of "
            "sensitive use (for the field at points). Set up the field tools hands them to "
            "the Magnetic field and Electric field windows, where they are run.")
    f.text(20, 26, "Buildings (fields): found by the plugin, handed to the field windows", "t")
    y = 180
    f.path(f"M40,{y} L820,{y}", "wire")
    for x in (80, 420, 780):
        f.dot(x, y, 5, "ink")
    f.text(820, y - 10, "the line (centre line)", "lab e")
    for (bx, by, w, h, name, place) in [(200, 70, 70, 50, "A", (230, 120)),
                                        (520, 230, 90, 60, "B", (540, 230)),
                                        (640, 90, 60, 40, "C", None)]:
        f.add(f'<rect class="box" x="{bx}" y="{by}" width="{w}" height="{h}"/>')
        f.text(bx + 8, by + 18, name)
        cx = bx + w / 2
        f.path(f"M{cx},{min(by, y) - 30} L{cx},{max(by + h, y) + 16}", "acc ds")
        if place:
            f.dot(place[0], place[1], 4.5, "acc")
    f.label(235, 40, 300, 50, "a cut across the line at each building")
    f.label(230, 120, 310, 140, "a place of sensitive use (a point)")
    f.text(40, 336, "the plugin reads: the cloud's building and ground classes ticked, the "
           "survey's codes ticked, the line solved in the weather case", "lab")
    f.text(40, 356, "it gives: the outlines, the cuts and the places — the fields are computed "
           "in the field windows, not here", "lab")
    return f


# =====================================================================================
# Line parameters: the rows of the table
# =====================================================================================
def line_parameter_rows():
    f = Fig("line-parameter-rows", 860, 316, "Line parameters: circuits, stretches and couplings",
            "A line from structure 1 to structure 6 with two circuits, North on every span "
            "and South from structure 3 to 6. Each circuit gives a row (its whole length), "
            "each stretch where its cross-section stays the same a row of its own, and the "
            "stretch where both circuits share the structures a zero sequence mutual "
            "coupling row.")
    f.text(20, 26, "One table: a row per circuit, per stretch of it, per mutual coupling", "t")
    xs = [80, 220, 360, 500, 640, 780]
    f.add('<rect class="fa" x="360" y="96" width="420" height="84"/>')
    f.add('<rect class="dash" x="360" y="96" width="420" height="84"/>')
    for i, x in enumerate(xs):
        f.path(f"M{x},250 L{x},90", "st")
        f.text(x, 270, f"{i + 1}", "lab c")
    for i in range(5):
        f.poly(parab(xs[i], 110, xs[i + 1], 110, 14, 20), "wire")
    for i in range(2, 5):
        f.poly(parab(xs[i], 160, xs[i + 1], 160, 14, 20), "wire2")
    f.text(70, 110, "North", "lab e")
    f.text(350, 160, "South", "lab e")
    f.dim(80, 780, 60, "circuit North: one row, the whole length")
    f.dim(80, 360, 210, "stretch 1–3")
    f.dim(360, 780, 210, "stretch 3–6 (another section)")
    f.text(80, 300, "shaded: both circuits on the same structures, coupled: a zero sequence "
           "mutual row", "lab")
    return f


FIGURES = [
    ("analyses", ice_shedding_spans),
    ("analyses", thermal_pages),
    ("analyses", string_checks),
    ("analyses", wire_fit),
    ("analyses", building_cuts),
    ("analyses", line_parameter_rows),
]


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
