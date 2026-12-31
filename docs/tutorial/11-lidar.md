# 11. LiDAR points

<img src="../images/tutorial/tutorial-danger-trees.png" alt="You will end with this: the trees that could fall onto the wires, orange in the 3D view and the profile" width="400">

**Goal:** bring laser-scanned points into the project, make a ground from
them, and find the trees that stand too near the wires or could fall onto
them.

An aircraft or a drone with a laser scanner measures millions of points on
the ground, the trees and the wires: a **LiDAR** survey. It comes as LAS or
LAZ files (LAZ is the same, compressed). The starter template has a small
one, `starter-lidar.laz`: 25 902 points, 129 kB, along the line you built.
Like all of the tutorial it is **invented**; nobody scanned this place.

You need the line of chapters 1 to 5, and `starter-lidar.laz` in your
project's folder.

> **If the file is not there** (a project made before 2026-12-30): copy it
> from `examples/starter/` of OpenOHL.

## Bring the points in

1. Choose **File › Import › LiDAR points (LAS/LAZ)…**.
2. Click **Choose files…** and choose `starter-lidar.laz` in your project's
   folder. Its path stands under the buttons. Leave the rest as it is.

   ![The Import LAS/LAZ window: the file chosen, a new point cloud named
   lidar](../images/tutorial/tutorial-import-lidar.png)

3. Click **Import**. A second later the window says *25902 points from
   1 file imported into "lidar"*. The line with ⚠ says that the file names
   no coordinate system, so the project's is taken. Here that is right.
4. Click **Close**.

   ![The import's result: 25902 points
   imported](../images/tutorial/tutorial-import-lidar-done.png)

5. In the 3D view turn and zoom to the span between T2 and T3. The points
   are coloured by what they were classified as: brown is ground, green is
   vegetation. A wood stands beside the wires.

   ![The 3D view: brown ground points under the wires, the green trees of
   the wood beside them](../images/tutorial/tutorial-lidar-3d.png)

## A ground from the points

The survey of chapter 1 has a point every 20 m. The scan has one every
2.5 m, so its ground follows the land more closely. The next check needs
that: it asks how high each tree is, and so where the ground is under it.

1. Choose **Project › Terrain › Terrain surfaces (TIN)…**.
2. Under **Build from LiDAR**, *2 Ground* is already ticked. Click
   **Build**. A new row, *LiDAR ground*, comes into the table. The last row,
   *made from the LiDAR points*, is another one: leave it as it is.
3. In that row click the round button under **checks**. Over the table now
   stands *Checks use: surface LiDAR ground*. Your ground, the one drawn,
   stays *starter-survey*.

   ![The Terrain surfaces window: LiDAR ground built from 23 393 ground
   points and chosen for the checks](../images/tutorial/tutorial-lidar-surface.png)

4. Close the window.

## Trees near the wires

1. Choose **Checks › Vegetation…**.
2. Under **2 Scope** click **Weather cases: 1 of 5**, then **All**: trees
   are looked at with the wires hot, blown aside by the wind and heavy with
   ice. Click beside the list to close it.
3. Look at **3 Rules**. The first distance, **5.00 m**, is how near a
   tree may come to a wire. The second, **2.00 m** under *Fall-in*, is what
   must stay between a wire and a falling tree. Both are only starting
   values, not those of any regulation. Leave them.

   ![The Vegetation window's Setup: every weather case, 5 m clearance, 2 m
   for falling trees](../images/tutorial/tutorial-vegetation-setup.png)

4. Click **Run**. The **Results** tab opens with a red banner:
   *3 spans with vegetation* (each wire between two structures is a span).

   ![The Results: three spans with vegetation, one with trees that could
   fall onto the wires](../images/tutorial/tutorial-vegetation.png)

5. Read the table, one row for each span:
   - **S1 span 3** and **S5 span 3** have *Grow-in*: young trees stand
     under the wires. The nearest is 3.75 m from a wire at the maximum
     temperature, 1.25 m less than the 5 m.
   - **S1 span 2** has *Fall-in*: trees of the wood could reach the wire if
     they fell. The 99 points belong to a few trees: each point of a crown
     high enough to reach the wire counts as the top of a tree.
6. Click the pin at the top right of the window (**Dock as a panel**). The
   window becomes a page on the right and leaves the views free.
7. Click the row **S1 span 2**. The views go there: orange are the trees
   that could fall onto the wire, with the trunk down to the ground. The
   green ones stand too far away or are too low.

   ![The 3D view and the profile: the danger trees in orange, the trees grown
   too near the wires in light blue](../images/tutorial/tutorial-danger-trees.png)

8. Click **by work site (6)** over the table: the same findings by area, for
   the people who cut. Click a row to go there.
9. Close the page (the **×** on its tab). The colours go with it.

## What you should see

Two places with trees to cut or to keep an eye on: the wood between T2 and T3,
and the young trees between T3 and T4, which stand near two of the wires.
Under the banner stands one red line, *Not on the safe side (5)*: what the
check leaves out. Click it to read them, as in chapter 8.

> **If the banner names points of questionable trees:** the checks still use
> the survey's ground. It has no point within 5 m of most trees, so nobody can
> say how high they are. Choose *LiDAR ground* under **checks**, as above,
> and click **Run** again.

<details>
<summary>Why it works this way</summary>

The points are kept in the project file, so the LAZ file is no longer
needed. Every point has a **class** (ground, low or high vegetation,
building, wire…), given by whoever prepared the survey; the checks go by it.
A tree in the class *ground* would be missed, so look at the points before
you trust a result.

A ground built from the points takes the lowest ground point of each square
metre. It is kept beside the survey's, and you choose which one is drawn and
which one the checks measure to. The choice for the checks holds for
everyone who works on the project. The results of chapter 8 are out of date
after it and say so; run them again to see what the closer ground changes.

A tree falls about the edge of its root ball, in the direction that is worst
for the wire. Its trunk is taken as straight up from the ground below the
point.

</details>

Read more: [LiDAR points](../user-guide/lidar-points.md),
[Terrain surfaces](../user-guide/terrain-surfaces.md),
[Vegetation and danger trees](../user-guide/vegetation.md).

Next: [12. Drawings and exports](12-drawings.md).
