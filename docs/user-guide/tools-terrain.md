# Tools: Terrain

*Built, in active development (not approved yet).* The tools of the
**Terrain** theme work on the project's survey data. For now it holds one
tool, **Edit LiDAR points**: the LiDAR editing window. Single points and
a box or lasso of the points drawn are changed with the
[Edit](tools-general.md#edit) tool instead
([Editing LiDAR points](lidar-points.md#editing-lidar-points)).

## Edit LiDAR points

![The LiDAR editing window: one step selecting the points of class 5 inside an area of four corners, the action withhold, and the preview counting the points per class with the time Apply takes](../images/tools/tool-edit-lidar-points.png)

**What it is for.** Selecting points of the whole cloud — not only
those drawn — by areas in plan, a height band above or below a
terrain surface, classes, intensity and return numbers, and then
changing their class, withholding them (deleting as *withheld*: kept in
the project, gone for every view and check), cropping the cloud to them,
or restoring withheld points. How the selection decides each point:
[Selecting LiDAR points](../theory/terrain.md#selecting-lidar-points).

**How to use it.**

1. Hold the tool (its hotbar slot, by a click or its key; the inventory,
   **E**, Terrain; or **Edit › Tools › Edit LiDAR points**, the menu of
   every tool — the Project › Terrain menu no longer takes it,
   2026-12-15).
   **Nothing opens and the view does not move** (2026-12-15): the status
   line says what to do.
2. Click the corners of the area in the 3D view, in order: each click is
   a corner on the ground where the pointer is, in the view as it is —
   seen from the side or from above. The corners are drawn joined, and
   closed back to the first from the third on. **Backspace** takes the
   last corner back. Between the clicks the view moves as always — drag
   to turn it (or to look around in the first-person scheme), right or
   middle drag to pan, the wheel to zoom, the movement keys over the
   view: while the tool is held the mouse is **never captured**
   (first-person scheme included, 2026-12-14), so a click is a corner at
   once. For an area exact in plan, **Look down** at the start of the
   hint under the hotbar turns the view straight down (nothing else of
   the view changes; the tool never does it by itself).
3. **Enter** closes the area and **only then opens the window**, with
   that area in its first step. With fewer than three corners nothing
   opens and the status line says why; the corners stay to add more.
4. Tick what else selects the points (a height band, classes,
   intensity, returns), add more steps if needed, and choose the action.
5. **Preview**: the points the action would change are counted per
   class, and the time Apply takes is estimated.
6. **Apply**: one action, one undo step. From 10⁵ points on it runs in
   the background with its progress and **Stop** (nothing changes when
   stopped).

A window opens when an area is finished: **Enter** for the corners
clicked (this window), or **releasing a box or lasso** — Alt + drag, Alt
+ Shift + drag, already closed — whose points open at once in the
[LiDAR points window](lidar-points.md#editing-lidar-points), the tool
held or not. **Project › Terrain › Find duplicate LiDAR points…** opens
this window at once at its Clean section, with no area (2026-12-15:
[Clean](#clean-duplicate-points)).

**The window.**

| Field | What it does |
|---|---|
| **Select** | Steps in order, starting from no point. The first step's points, then each next step **added**, **subtracted** or **intersected** (its first box). A step holds the points meeting everything it ticks; nothing ticked: every point. **×** removes a step. |
| in an area | Inside or outside an area in plan, its corners clicked on the ground in the 3D view; its number of corners. **Draw again** draws it anew (its corners clicked, Enter closes it; the window stays open). A point on the edge (within half a millimetre) is inside. |
| in a height band | From … to … m above a surface: **the ground** (the surface the views and checks use, or the ground built from the LiDAR ground classes) or a terrain surface of the project. Negative heights are below it. Default 0 to 2 m. |
| of the classes | The classes ticked (by default those in the cloud). |
| of an intensity | From … to …, both included (default 0 to 65 535). |
| of the returns | Return numbers from … to … (1: the first return of a pulse), or the last return of each pulse. |
| Add a step | Another step, added by default. |
| invert (everything else) | Every point of the cloud not selected by the steps instead. |
| **Action** | **change class to** (the points of the new class already stay as they are), **withhold (delete)**, **crop (withhold everything else)**, **restore withheld** (the withheld points the selection holds). Default: withhold. |
| **Preview** | Counts the points per class in the background (progress and **Stop**), says the time Apply is estimated to take and how many blocks of the cloud were read, taken whole or skipped. |
| split into … actions | Shown above 5 × 10⁶ points: Apply then changes them as several actions, split by area, each its own undo step. Must be ticked to apply. |
| **Clean** | Duplicate points of the whole cloud found, checked and the exact copies withheld ([below](#clean-duplicate-points)). |

The buttons: **Apply** (greyed until a preview of the selection and
action as they are; its hover says why), **Cancel** (the window closes,
nothing changes, the tool stays held). **Enter** closes the area being
drawn and never applies.

**Escape steps back one level at a time** (2026-12-14):

1. while a box or lasso is being dragged (Alt + drag), it gives up that
   box or lasso only;
2. with the **LiDAR points (n)** window of a box or lasso open, it closes
   that window, as its Cancel (nothing changes);
3. while the corners of an area are being clicked (or after **Draw
   again**), it gives up that drawing only: the corners clicked go, an
   area drawn before stays;
4. with the window open, it closes the window, as Cancel: nothing
   changes, the tool stays held — the next corners clicked and Enter
   open it again, with a new selection;
5. with the window closed, it leaves the tool (Select is held again), as
   with every tool.

**Good to know.**

- **Every point of the cloud** is looked at, read from the project file,
  not only the points drawn (a view draws a share of the points far
  away). Blocks of the cloud wholly outside an area or of another class
  are not read.
- **Withheld points** stay in the project, gone for every view and
  check; each check says how many it left out
  ([Withholding points](lidar-points.md#withholding-points)).
- Where a band's surface has no height (outside its triangles), a point
  is never in the band; the preview says how many such points there
  were. With **crop**, they are withheld: marked NOT ON THE SAFE SIDE in
  the preview (real points outside the surface go from every check;
  safe when the surface covers the corridor, else restore them).
- **Joined to a server**, the action is sent as every edit is, and the
  answer is waited for longer the more points it changes.
- **Undo**: one step takes back one action (a split selection: one
  action per step). Results computed from the points (clearances,
  vegetation, as-built wires) show they are out of date after an action.
- A viewer sees the window read-only. A COPC file is read as it is:
  import it into the project first.

### Clean: duplicate points

![The Clean section of the LiDAR editing window: Find duplicates, the points per kind and class in a table (exact copies, same place with another class, near within 5 mm), the pairs to look at each with its go-to button, and Withhold the exact copies](../images/tools/tool-edit-lidar-points-clean.png)

**What it is for.** Finding duplicate points in the whole cloud — after
importing overlapping flight strips or tiles twice — checking them by
hand, and then withholding the exact copies. Decided 2026-12-08: within
5 mm, the first imported point kept, points at one place with another
class only reported. How they are found:
[Duplicate points](../theory/terrain.md#duplicate-points).

**How to use it.**

1. **Project › Terrain › Find duplicate LiDAR points…** opens the
   window at once with **Clean** open (2026-12-15): no area to draw
   (*in an area* unticked), the tool not taken, the view not moved;
   **Escape** or **Cancel** closes it. Or, in the window opened by the
   tool *Edit LiDAR points* (as above), open **Clean** at its bottom.
2. **Find duplicates**: every point of the cloud is read in the
   background, with progress and **Stop**; nothing is changed. The time
   it takes is shown beside the button.
3. Read the table and look at some pairs (**⤴**, below).
4. **Withhold the … exact copies**: one action, one undo step. From 10⁵
   points on it runs in the background with progress and Stop.
5. **Find duplicates** again: no exact copy is left; the other kinds
   stay as they were.

| Field | What it does |
|---|---|
| **Find duplicates** | Reads the whole cloud (withheld points not) and counts the duplicates per kind and class. Beside it: the cloud's points and the time estimated. While it runs: its progress and **Stop** (nothing found, nothing changed). |
| *… points looked at in …* | The points read, the time it took, the chunks, and how many points near a chunk's edge were compared across it. *Out of date* once the cloud's points change (an action, an undo): Find again. |
| **class** | Each class holding a duplicate, with its name in the class scheme; **all** at the bottom. |
| **exact copies** | Points of the class at the same stored coordinates as another of the class, the first imported of each place not counted (it is kept). These are withheld by the button below. |
| **same place, another class** | Points at the same stored coordinates as a point of another class. Reported only. |
| **near, within 5 mm** | Points of the class within 5 mm (in 3D) of another of the class, not at the same place. Reported only. |
| **Pairs to look at** | Up to ten pairs per kind and class: the kind, the classes, the distance in mm and where. **⤴** selects both points and brings the 3D view to them (3 m away). |
| split into … actions | Shown above 5 × 10⁶ copies: they are then withheld as several actions, split by area, each its own undo step. Must be ticked. |
| **Withhold the … exact copies** | Withholds the copies (kept in the project, gone for every view and check): one action, one undo step. Its time beside it. Greyed with no copies, a result out of date, or a read-only project. |

**How to check the result by hand** (before withholding):

1. In the table, note the classes with exact copies.
2. Click **⤴** on an *exact duplicates* pair: both points are selected
   and the 3D view is 3 m from them; the list says **0.0 mm apart**:
   the two lie at one place, drawn as one.
3. Click **⤴** on a *near* pair: two points of one class, a few
   millimetres apart (the distance in the list). Overlapping flight
   strips give many such pairs: they stay.
4. Click **⤴** on a *same place, another class* pair: one place, two
   classes. Decide which class is right and change the other with the
   selection above, or leave both.
5. Optionally: `ohl pointcloud dedup project.ohl --report-only` prints
   the same counts and pairs.

**Good to know.**

- **The first imported is kept**: of points at one place, the one
  imported first stays; a later survey repeating a point does not
  replace it. In clouds imported before 2026-12-13 the point kept is the
  first in its block, fixed but not necessarily the first imported (the
  theory says why).
- **Only exact copies are withheld.** Points at one place with another
  class, and near points, are left for you to decide: overlapping
  flight strips are real data.
- **Withheld, not deleted**: Edit › Undo, or the action *restore
  withheld*, brings them back; every check says how many withheld points
  it left out.
- About 0.2 s for 4 × 10⁶ points (measured; the first search after
  opening the project about 1 s, the file being read from disk). The
  memory is that of about 10⁶ points at a time, whatever the cloud's
  size.
