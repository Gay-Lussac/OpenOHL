# A line from survey to plan submission

The work on a line in OHL-Design, from the survey data to the drawings a
plan submission asks for, step by step. Each step names the window and
links its section of the reference, where every control is explained;
this page says only the order and what each step needs from the one
before. The [tutorial](../tutorial/index.md) goes through steps 2 to 9 on
the starter template, with pictures; the words are those of the
[Glossary](glossary.md). Built, in active development (not approved yet);
every result must be checked by a qualified engineer.

## 1. The project

1. **Start OHL-Design** ([Installing](installing.md)): the
   [start page](project-windows.md#the-start-page) opens a project, the
   example, or makes a new one.
2. **File › New project…** ([New project](project-windows.md#new-project)):
   its line's name, its **coordinate system** (local metres, or a
   system of the EPSG list) and whether it starts with the default
   weather and load cases. A line drawn in another program comes in with
   [New project from another program](import-export.md#the-new-project-from-another-program-window).
   The first window after it, [New project: first steps](project-windows.md#new-project-first-steps),
   names the route.
3. The coordinate system can be set or changed later:
   [Coordinate system: define](coordinates.md#coordinate-system-define),
   [Reproject project](coordinates.md#reproject-project).

![The start page: New project from the starter template, Open the example (copy), New project, Open, New project from another program, Plugins, Join a server, Join a network, and its user guide button](../images/project/start-page.png)

## 2. The ground

1. **LiDAR points**: File › Import › LiDAR points (LAS/LAZ)…
   ([Import LAS/LAZ](lidar-points.md#import-laslaz)); how they are shown:
   [Survey data display options](lidar-points.md#survey-data-display-options),
   [Class colours](lidar-points.md#class-colours); a point classed wrongly:
   [Editing LiDAR points](lidar-points.md#editing-lidar-points).
2. **The terrain surface** the profile and the clearances measure to:
   [Terrain surfaces (TIN)](terrain-surfaces.md#terrain-surfaces-tin) —
   imported, or built from the LiDAR ground points.
3. **Backgrounds** under the plan: [orthophotos or maps](backgrounds.md#import-orthophotos-or-maps),
   [DXF drawings](backgrounds.md#import-dxf-drawing).

## 3. The route and its alignments

1. **The route** (named in step 1) and **its alignment**: the
   [New alignment](tools-alignments.md#new-alignment) tool, clicking the
   angle points in order (they snap to the ground and the survey); or the
   points first with [Add alignment point](tools-alignments.md#add-alignment-point).
   Later changes: [Edit alignment](tools-alignments.md#edit-alignment),
   the [Routes, Alignments and Alignment points tables](tables.md#the-routes-table).
2. **Stations**: [start station, station equations](tools-alignments.md#stations-start-station-station-equations-reversing-an-alignment).

## 4. The libraries and the criteria

1. **Wires**: Line › Sections › library: wires ([The wire library](library-editors.md#the-wire-library)).
2. **Weather cases**: Line › Criteria › Weather cases ([The Weather cases window](weather-cases-window.md#the-weather-cases-window));
   from a design code's plugin: [The Design code window](design-codes.md#the-design-code-window).
3. **How the wires are solved**: [Calculation options](calculation-options.md#calculation-options),
   [Default values](default-values.md#default-values),
   [Creep-Stretch](creep-and-bimetallic.md#creep-stretch).

## 5. The structures

1. **Structure types**: Edit › Tools › [New structure from a template](new-structure-from-a-template.md#new-structure-from-a-template)
   (a type of level 1 from its face), or the [structure library](library-editors.md#the-structure-library);
   a type built in full is made in OHL-Structure ([A structure from geometry to joints](workflow-structure.md)).
2. **Placing them**: the [Add structure](tools-structures.md#add-structure)
   tool (its type chosen in the [Structure picker](structure-picker.md#structure-picker)),
   on one point or on every point of the alignment at once; or
   proposed by [Spot structures](spotting.md#in-the-application).
   Moved and replaced: [Move structure](tools-structures.md#move-structure),
   [Replace structure](tools-structures.md#replace-structure).
3. **Their strings**: the structure's type, or the
   [Add string](tools-structures.md#add-string) tool; insulator
   assemblies: [String builder](string-builder.md#string-builder).

## 6. The wires

1. **String the sections**: the [String wire](tools-wires.md#string-wire)
   tool, the strings of a section clicked in line order; the section's
   tension and stringing in its window.
2. **Jumpers** at the strain structures: [Add jumper](tools-wires.md#add-jumper).
3. **The electrical systems and conductor paths**: the
   [Electrical systems](tables.md#the-electrical-systems-table) and
   [Conductor paths](tables.md#the-conductor-paths-table) tables — the
   voltages and currents the clearances and fields read.
4. **What the crew needs**: [The Sagging panel](sagging.md#the-sagging-panel).

## 7. The checks

Each check is a window (Checks menu) with its rules, its weather cases and
its results; a run never changes the line.

1. **To the ground and objects**: [Vertical clearances](vertical-clearances.md),
   [Radial clearances](radial-clearances.md),
   [Vegetation and danger trees](vegetation.md).
2. **Between wires and to the structures**: [Wire clearances](wire-clearances.md),
   [Distance between conductors](distance-between-conductors.md),
   [Internal clearances](internal-clearances.md),
   [Galloping ellipses](galloping.md), [Ice shedding](ice-shedding.md).
3. **Wires and strings**: [Wire tensions](wire-tensions.md),
   [String checks](string-checks.md), [Thermal rating](thermal-rating.md).
4. **Electrical**: [Line parameters](line-parameters.md),
   [Magnetic field](magnetic-field.md), [Electric field](electric-field.md),
   [Buildings (fields)](building-fields.md),
   [Lightning shielding](lightning-shielding.md).
5. **Work near the line**: [Safety volumes](safety-volumes.md).
6. **Keeping the runs**: [Performed checks](performed-checks.md#performed-checks).

## 8. The loads for the structures

1. **Load cases**: Line › Structures › Load cases… ([The Load cases library](load-case-library.md#the-load-cases-library)).
2. **Which structure takes which**: [Load cases per group](load-cases-per-group.md#load-cases-per-group).
3. **The loads and the usage**: Checks › Compute structure loads
   ([The Structure loads window](structure-loads-window.md#the-structure-loads-window));
   a structure's own check in OHL-Structure: [its Loads](structure-loads.md#take-the-lines-load-cases).

## 9. The drawings and the plan submission

1. **Profile sheets**: Plans & sheets › [Profile sheets](profile-sheets.md)
   — plan above profile, the band rows, the template's frame; looked at
   first in the [Sheet preview](profile-sheets.md#the-sheet-preview-window).
2. **Plans**: [Route plan](route-plan.md), [Situation plans](situation-plans.md),
   [Phase plan](phase-plan.md), or all at once as a
   [Plan set](drawings.md#plan-sets).
3. **Tables for the site**: [Staking table](staking-table.md#staking-table),
   [Bill of materials](bom-and-cost.md#in-the-application).
4. **Files for others**: File › Export ([Import and export](import-export.md#export)).

![The Profile sheets window on the example line: the template, the route, the paper, the scales, the line width, the sheet breaks, the formats, the name and folder, Export](../images/plans/profile-sheets-window.png)

## 10. Saving, versions and review

1. **Save** (⌘S): the project file holds the line, its libraries and its
   point clouds ([Project files](project.md)).
2. **Commits and reviews**: the Versions menu ([The Revisions, tags and
   reviews window](versions.md#the-revisions-tags-and-reviews-window)).
3. **A stage or an alternative**: [project lines](project-lines.md#the-project-lines-window),
   submitted for review when ready ([Submit for review](project-lines.md#the-submit-for-review-window)).
4. **Several people on one project**: [Working on a network](workflow-network.md).
