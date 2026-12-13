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
those drawn — by areas drawn from above, a height band above or below a
terrain surface, classes, intensity and return numbers, and then
changing their class, withholding them (deleting as *withheld*: kept in
the project, gone for every view and check), cropping the cloud to them,
or restoring withheld points. How the selection decides each point:
[Selecting LiDAR points](../theory/terrain.md#selecting-lidar-points).

**How to use it.**

1. Hold the tool (the inventory, **E**, Terrain; or **Project › Terrain
   › Edit LiDAR points…**). The camera of the 3D view turns straight
   down and the window opens, ready to draw an area.
2. Click the corners of the area in the 3D view, in order. The corners
   are drawn joined and closed back to the first. **Backspace** takes the
   last corner back; **Enter** closes the area (at least three corners).
3. Tick what else selects the points (a height band, classes,
   intensity, returns), add more steps if needed, and choose the action.
4. **Preview**: the points the action would change are counted per
   class, and the time Apply takes is estimated.
5. **Apply**: one action, one undo step. From 10⁵ points on it runs in
   the background with its progress and **Stop** (nothing changes when
   stopped).

**The window.**

| Field | What it does |
|---|---|
| **Select** | Steps in order, starting from no point. The first step's points, then each next step **added**, **subtracted** or **intersected** (its first box). A step holds the points meeting everything it ticks; nothing ticked: every point. **×** removes a step. |
| in an area | Inside or outside an area drawn in the 3D view, its number of corners. **Draw again** draws it anew. A point on the edge (within half a millimetre) is inside. |
| in a height band | From … to … m above a surface: **the ground** (the surface the views and checks use, or the ground built from the LiDAR ground classes) or a terrain surface of the project. Negative heights are below it. Default 0 to 2 m. |
| of the classes | The classes ticked (by default those in the cloud). |
| of an intensity | From … to …, both included (default 0 to 65 535). |
| of the returns | Return numbers from … to … (1: the first return of a pulse), or the last return of each pulse. |
| Add a step | Another step, added by default. |
| invert (everything else) | Every point of the cloud not selected by the steps instead. |
| **Action** | **change class to** (the points of the new class already stay as they are), **withhold (delete)**, **crop (withhold everything else)**, **restore withheld** (the withheld points the selection holds). Default: withhold. |
| **Preview** | Counts the points per class in the background (progress and **Stop**), says the time Apply is estimated to take and how many blocks of the cloud were read, taken whole or skipped. |
| split into … actions | Shown above 5 × 10⁶ points: Apply then changes them as several actions, split by area, each its own undo step. Must be ticked to apply. |

The buttons: **Apply** (greyed until a preview of the selection and
action as they are; its hover says why), **Cancel**. **Escape** cancels
the window: it closes, nothing changes, Select is held again. **Enter**
closes the area being drawn and never applies.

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
