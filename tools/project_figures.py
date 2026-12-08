#!/usr/bin/env python3
"""Write the drawings of the help pages on the project windows (docs/images/project/*.svg):
the Level of detail page's distances, the Replace mode of Import another project into this
one, and the twin distance of Join routes.

Standard library only; run from the repository root with

    python3 -I tools/project_figures.py            # writes docs/images/project/
    python3 -I tools/project_figures.py OUT --theme light|dark [--fit 760]
                                                   # copies with one palette forced, in OUT

The drawings are invented sketches (no real line), schematic and not to scale. Palette,
style and helpers are the theory manual's (tools/theory_figures.py): colours as CSS custom
properties switched by `prefers-color-scheme`, every drawing paints its own background,
system fonts only, nothing external loaded. Labels use the user guide's words for the
windows' settings: after a change of a page or a setting's name, change them here and run
the script again.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig = tf.Fig


# =====================================================================================
# Level of detail: one layer's distances from the eye
# =====================================================================================
def lod_distances():
    f = Fig("lod-distances", 860, 300, "Level of detail: one layer's distances",
            "Along the view from the eye: up to the row's level 1 from distance its chunks are "
            "drawn at level 0 (everything), from there to level 2 from at level 1, from there "
            "to the render distance at level 2; beyond the render distance nothing is drawn, "
            "and beyond 1.5 times it the chunks leave the GPU. The default terrain row is "
            "shown: 1.5 km, 5 km, 30 km. Display only.")
    f.text(20, 26, "One row of the table: the distances from the eye (terrain's defaults)", "t")
    x0, y = 60, 150
    # Not to scale: the bands' widths are chosen to read.
    xs = [x0, 210, 400, 640, 760]
    fills = ["fa", "f2", "f3", "fi"]
    names = ["level 0: everything", "level 1: an 8 m grid", "level 2: a 32 m grid",
             "not drawn"]
    for k in range(4):
        f.add(f'<rect class="{fills[k]}" x="{xs[k]}" y="{y - 36}" width="{xs[k + 1] - xs[k]}" '
              f'height="72"/>')
        f.text((xs[k] + xs[k + 1]) / 2, y + 4, names[k], "c")
    # The eye.
    f.dot(x0 - 18, y, 6, "ink")
    f.path(f"M{x0 - 12},{y} L{x0},{y - 30} M{x0 - 12},{y} L{x0},{y + 30}", "thin")
    f.text(x0 - 18, y + 54, "eye", "lab c")
    for x, s in [(210, "level 1 from (1.5 km)"), (400, "level 2 from (5 km)"),
                 (640, "render distance (30 km)")]:
        f.path(f"M{x},{y - 52} L{x},{y + 52}", "inkl ds")
        f.text(x, y - 58, s, "c")
    f.path(f"M760,{y - 52} L760,{y + 52}", "dash")
    f.text(760, y + 70, "1.5 × the render distance:", "lab c")
    f.text(760, y + 86, "chunks leave the GPU", "lab c")
    f.arrow(x0, y + 100, 820, y + 100, "muted", 1.2, 8)
    f.text(820, y + 118, "distance of a 256 m chunk's nearest point from the eye", "lab e")
    f.text(20, 286, "a chunk farther than its level's start is drawn coarser; calculations, "
           "checks and clicks use the full model", "lab")
    return f


# =====================================================================================
# Import another project into this one: Replace, the stretch and the tolerance
# =====================================================================================
def import_replace_stretch():
    f = Fig("import-replace-stretch", 900, 380,
            "Import another project: Replace, the stretch it covers",
            "In plan, the project's structures 1 to 7 along its line and an imported variant "
            "holding 2, 3a, 5 and 6. The imported 2, 5 and 6 lie within the tolerance (a "
            "circle of 1 m by default) of the project's own: they are the same structures. "
            "Between 2 and 5 the import has no other structure in both, so that stretch is "
            "covered: the project's 3 and 4 there are removed (listed, each remove or keep) "
            "and the imported 3a comes in. Structures 1 and 7, outside, stay.")
    f.text(20, 26, "Replace: the import covers the stretch between structures in both", "t")
    ys, yi = 140, 250
    xs = [70, 190, 310, 430, 550, 670, 790]
    # The stretch covered.
    f.add(f'<rect class="fw" x="{xs[1]}" y="{ys - 50}" width="{xs[4] - xs[1]}" '
          f'height="{yi - ys + 90}"/>')
    f.text((xs[1] + xs[4]) / 2, ys - 58, "the stretch the import covers", "c")
    # The project's line.
    f.poly([(x, ys) for x in xs], "inkl")
    f.text(20, ys - 14, "this project", "lab")
    for i, x in enumerate(xs):
        removed = i in (2, 3)
        f.path(f"M{x - 7},{ys - 7} L{x + 7},{ys + 7} M{x - 7},{ys + 7} L{x + 7},{ys - 7}",
               "wire" if removed else "st")
        f.text(x, ys + 26, str(i + 1), "c")
        if i in (1, 4, 5):
            f.add(f'<circle class="dash" cx="{x}" cy="{ys}" r="18"/>')
    f.text((xs[2] + xs[3]) / 2, ys + 46, "3 and 4: removed (listed: remove / keep)", "lab c")
    # The import's variant.
    imp = [(xs[1] + 4, yi), (370, yi), (xs[4] - 3, yi), (xs[5] + 5, yi)]
    f.poly(imp, "acc")
    f.text(20, yi - 14, "the import", "lab")
    for (x, y), name in zip(imp, ["2", "3a", "5", "6"]):
        f.dot(x, y, 6, "acc")
        f.text(x, y + 24, name, "c")
    for i in (1, 4, 5):
        f.path(f"M{xs[i]},{ys + 32} L{xs[i]},{yi - 12}", "dash")
    f.text((xs[1] + xs[4]) / 2, yi + 50, "3a: new, added; 2 and 5: taken from the import "
           "under the project's ids", "lab c")
    f.text(xs[0], yi + 50, "1 stays", "lab c")
    f.text(xs[6], yi + 50, "7 stays", "lab c")
    f.text(20, 346, "dashed circle: the tolerance — nearer in plan is the same place (1 m by "
           "default, drawn far larger)", "lab")
    f.text(20, 366, "schematic, not to scale; Add mode removes nothing", "lab")
    return f


# =====================================================================================
# Join routes: the twin distance
# =====================================================================================
def join_twins():
    f = Fig("join-twins", 860, 340, "Join routes: twins within the twin distance",
            "In plan, your line and the other file's line meeting at a tower. A tower of the "
            "other file of the same type as one of yours and at most the twin distance from it "
            "in plan (0.5 m by default) is listed as a twin; it becomes one shared tower only "
            "when its tick is set. A tower of another type, or farther, stays a tower of its "
            "own.")
    f.text(20, 26, "Twins: the same type, at most the twin distance apart in plan", "t")
    y = 170
    f.poly([(60, y), (420, y)], "inkl")
    f.poly([(420, y), (800, 90)], "acc")
    f.poly([(420, y), (800, 250)], "inkl")
    f.text(60, y - 14, "your line", "lab")
    f.text(800, 72, "the other file's route", "lab e")
    f.add(f'<circle class="dash" cx="420" cy="{y}" r="40"/>')
    f.path(f"M413,{y - 7} L427,{y + 7} M413,{y + 7} L427,{y - 7}", "st")
    f.dot(432, y - 8, 5, "acc")
    f.label(392, y + 28, 340, y + 40, "twin distance (0.5 m), drawn large", end=True)
    f.label(436, y - 2, 560, y + 92, "the other file's tower: a twin")
    f.text(20, 304, "ticked: one shared tower — yours kept, its sections re-attached "
           "by wire point label", "lab")
    # A tower farther away.
    f.path(f"M233,{y - 7} L247,{y + 7} M233,{y + 7} L247,{y - 7}", "st")
    f.dot(250, y - 60, 5, "acc")
    f.label(250, y - 60, 300, y - 100, "farther, or another type: joined apart")
    f.text(20, 326, "schematic, not to scale; nothing is merged without the tick", "lab")
    return f


FIGURES = [
    ("project", lod_distances),
    ("project", import_replace_stretch),
    ("project", join_twins),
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
