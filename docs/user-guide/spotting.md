# Optimum structure spotting

**Spotting** places the structures of a route: where they stand, which type and which extension. OpenOHL finds the placement that **costs least** while every span keeps its ground clearance and every structure stays within its allowable spans. The result is a proposal — a new line file — to check and refine; the model you work on is not changed.

How it works is in the [theory manual](../theory/spotting.md); the window, setting by setting: [In the application](#in-the-application).

## What it needs

- **A route** of the line: its alignment (or the polyline through its structures). Stations are measured along it; its inner points that turn are **alignment points**, where a structure must stand.
- **The ground**: a terrain surface (survey points). The profile under the route's centreline is used; holes in the surface are bridged in a straight line (and reported).
- **Structure types** (`.ohls`) and a **cost file** (`.ohlcost`, see [Bill of materials](bom-and-cost.md)): every type and extension with a price in the cost file is a candidate, at its supply + foundation + erection price. A candidate's wire height is its lowest wire point (the clamp of a suspension string, the attachment of a strain string). A type whose attachments are all strain points is a **dead-end**: only dead-ends stand at the start and the end of the route.
- **Allowable spans** (`[[capacity.spans]]` of the types, Method 1): a type may stand at a line angle only up to its last given angle; its wind span and weight span must stay within the values interpolated at its angle, **in every condition** of the run (the design condition and every case checked; the weight span as the structure checks take it: the wire's vertical load at the structure over its vertical load per metre). A type without allowable spans has no span limits, and only a dead-end of that kind may turn.
- **Swing limits** (optional, *built, in active development, not approved yet*): a type's suspension string with a swing limit (`max_swing` or `max_swing_across`, its own or its insulator's) keeps its swing across the line within it in every condition — the wire's wind on the wind span and a line angle's pull against the wire's weight on the weight span, with half the string's own weight and wind ([String swing](../theory/spotting.md#allowable-spans-and-string-swing)). Strings without a limit are not checked (said in the notes).
- **The wire**: a wire type and its **horizontal tension in the design (maximum sag) condition**. The design condition is still air at a temperature (the bare wire's own weight per metre), or one of the weather cases (its temperature, ice and wind: the wire's weight with its ice, and with wind their resultant). Each span is a catenary of that tension and load between the wire heights of its two structures.
- **The clearance**: the smallest vertical distance from that wire to the ground.
- **Weather cases checked too** (optional): the clearance is kept in each of them as well, each at the tension the spotted spans give it — strung to the design tension in the design condition. The case of the largest sag governs. **Uplift** (on by default): no structure with a suspension string may be pulled up (a weight span below 0) in the design condition or any case checked; the results say where and in which condition its weight span is smallest.
- **Obstacles in plan** (optional, *built, in active development, not approved yet*): a clearance rule file (`.ohlr`) whose **point rules** every span keeps to their targets — the coded survey points of their classes (a road with its vehicle height, a building: [Survey codes](lidar-points.md#survey-codes)) and the point cloud's points of those classes — within the line's width, by each rule's vertical and radial distances, weather cases, voltage and altitude, as the clearance checks read them ([Obstacles in plan](../theory/spotting.md#obstacles-in-plan)). Without one, the notes say NOT ON THE SAFE SIDE: only the ground is kept.
- **The step** between candidate stations, and optionally the longest and shortest span and zones where no structure may stand.
- **Pinned structures** (optional, *built, in active development, not approved yet*): stations where a structure must stand besides the alignment points, each of a given type (any of its priced extensions) or of any type that may stand there; the rest are placed between ([Pinned structures](../theory/spotting.md#pinned-structures)).

Costs: the structures (from the cost file), each span's stringing labour (`labour.per_span`), and the wire (the catenary length of each span × the wire type's price and stringing per metre × the number of wires, by default the fewest attachments of a candidate type).

## From the command line

```bash
ohl spot examples/synthetic-line/synthetic-line-typed.ohl.json --route main \
    --terrain examples/synthetic-line/synthetic-survey.csv \
    --types examples/synthetic-line/Structures \
    --cost examples/synthetic-line/unit-costs.ohlcost \
    --wire-type acsr-drake-26-7 --tension 20 --clearance 7 --step 10 --max-span 450 \
    --out spotted.ohl.json
```

| Option | Default | Notes |
|---|---|---|
| `--route` | the first route | Route id (`ohl line FILE --stations` lists them). |
| `--terrain` | | Survey points (CSV / XYZ). With `--lidar-classes`, a coded point whose class has no ground role leaves the terrain and is a target of `--rules` ([Survey codes](lidar-points.md#survey-codes)). |
| `--rules FILE` | none (NOT ON THE SAFE SIDE, said) | Clearance rules (`.ohlr`): their point rules' targets kept by every span — obstacles in plan ([theory](../theory/spotting.md#obstacles-in-plan)). Screens, rules to other lines and ground rules are not used (said; a ground rule requiring more than `--clearance` is said NOT ON THE SAFE SIDE). |
| `--lidar-classes FILE` | the point cloud's, else ASPRS LAS 1.4 | Class scheme (`.ohlc`): the survey codes' classes and the rules' roles. |
| `--pointcloud SPEC`, `--lidar PATH` | none | The LiDAR points of the rules' classes, read along the route within the width the rules can reach (a project's cloud `FILE.ohl[#name]` or a COPC file; or LAS/LAZ tiles). Need `--rules`. |
| `--voltage KV` | the largest of the line's systems | The nominal voltage for rules by voltage; none: a table's largest distance (said). |
| `--types` | the project's own, else `Structures/` next to the line | Candidates: the types the cost file prices. |
| `--insulators`, `--library` | the project's own, else the shipped libraries | Insulator assemblies, wire library. On a route with [versions of its own](library-editors.md) of the types, assemblies or the wire, those (said). |
| `--cost` | | Unit costs. |
| `--wire-type`, `--tension` | | Wire type id (`--cable` still read); horizontal tension in kN in the design condition. |
| `--temperature` | 80 °C | −50 to 250 °C. Temperature of the still-air design condition: the sections of the new line are strung to `--tension` at it, in still air. Not read with `--case`. |
| `--weather FILE --case NAME` | still air at `--temperature` | The design condition as a weather case of a weather case file (`.ohlwc`): its temperature, ice and wind ([The design condition](../theory/spotting.md#the-design-condition)). `--case` needs `--weather`; `--weather` needs `--case` or `--check-case`. |
| `--check-case NAME` | none | A weather case of `--weather` whose clearance is kept too, at the tension the spotted spans give it (repeatable; `*` and `?` match several; a name no case matches is refused). The largest sag governs ([Several weather cases](../theory/spotting.md#several-weather-cases)). |
| `--no-uplift` | uplift checked | Turns the uplift check off ([Uplift](../theory/spotting.md#uplift)). |
| `--clearance` | | Vertical ground clearance, m. |
| `--step` | 10 m | Distance between candidate stations. A step giving more than 1 000 000 stations on the route is refused (a limit of the computation; give a larger step). |
| `--max-span`, `--min-span` | twice the largest allowable wind span; 0 | Span limits, m. |
| `--forbid FROM:TO` | | No structure between these stations (repeatable), as shown along the route's alignment (its start station and station equations; a station in a gap of them refused). |
| `--pin STATION[:TYPE]` | | A structure kept at this station, as shown along the route, of this type when given (any of its priced extensions); repeatable. Inside the route only (its ends always carry a dead-end); at an alignment point it keeps the point's angle. The rest are placed between. |
| `--conductors` | the fewest attachments of a candidate | Wires per span priced per metre. |
| `--seconds` | 300 | Stops after this long (and says so). Before the run it says the candidate stations, the states of a round and about how long a round takes, sampled on this computer ([The time of a run](#the-time-of-a-run)). |
| `--out` | | Writes the proposal as a line file. |
| `--report FILE` | | Writes the report of what governed as CSV ([below](#what-governed)). |

It prints the size of a round and about how long it takes ([The time of a run](#the-time-of-a-run)), then one row per structure (station, type, extension, line angle, span ahead and its smallest clearance, the limit the structure and the span ahead use most: [what governed](#what-governed)) and the costs, then what governed (with obstacles: the targets and requirements, and the least margin to an obstacle with its rule, class and place) (with weather cases checked: the case of the largest sag; with uplift: the smallest weight span of a structure with a suspension string, where and in which condition; with swing limits: the largest swing for its limit, where and in which condition) and the notes:

```
127 candidate stations, 21600 states a round: about 0.09 s a round (from a sample)
     #  station m  type         ext    angle°    span m   clear. m         cost  structure governed by           span governed by
     1        0.0  type-06                0.0     320.0      11.70     39500.00  wind span 46 %                  ground 60 % in still air at 80 °C
     2      320.0  type-05                0.0     320.0       7.60     19500.00  wind span 91 %                  ground 92 % in still air at 80 °C
     3      640.0  type-03              -10.0     300.0      15.21     39000.00  wind span 86 %                  ground 46 % in still air at 80 °C
     4      940.0  type-05                0.0     320.0       9.05     19500.00  wind span 89 %                  ground 77 % in still air at 80 °C
     5     1260.0  type-06                0.0                          39500.00  wind span 46 %
Structures 157000.00 + spans 6000.00 + wire 9223.41 = 172223.41 EUR
uplift checked in every condition: smallest weight span 262.0 m at #3 in still air at 80 °C
```

With `--weather examples/synthetic-line/weather-cases.ohlwc --check-case "glaze ice" --check-case "rime ice + wind" --check-case everyday` the clearance is kept in those three cases too. Here 80 °C still sags most: the proposal is the same, *clearance governed by still air at 80 °C (the largest sag of the 4 conditions)*, *uplift checked in every condition: smallest weight span 245.9 m at #3 in everyday*. It took 2 rounds, 174 ms against 78 ms without the cases: each case's tension depends on the spans found ([Several weather cases](../theory/spotting.md#several-weather-cases)).

With `--lidar-classes examples/synthetic-line/survey-codes.ohlc --rules examples/synthetic-line/spotting/obstacle-rules.ohlr` the survey's coded road (its points a vehicle 4.5 m above the road, class 11 with the role *road*) is a target of the example rule *Road* (9 m vertical, invented): structure 4 moves from 940 m to 1000 m, and the output says *obstacles: 6 target(s) of 2 point rule(s) (Road, Vegetation): 2 requirement(s) checked span by span, 0 kept by the ground clearance already* and *least margin to an obstacle 0.28 m in span 4–5: rule Road (9.00 m), class 11 at 1101.0 m, 0.1 m from the centreline*. Adding `--lidar examples/synthetic-line/synthetic-lidar.las` reads its vegetation too (1 576 points within 21.8 m of the centreline): 346 requirements checked span by span, 49 kept by the ground clearance already, and the last structure becomes another type. The run takes about as long as without obstacles (65 ms against 72 ms here; a million targets along 5 km: 92 ms against 51 ms, [theory](../theory/spotting.md#checking-a-span-against-many-targets)).

The new line it writes: [The new line](#the-new-line).

## In the application

*Built, in active development (not approved yet).* **Project › Structures ›
Spot structures…** opens the **Spot structures** window: the least-cost
structures along one route of the model, on the model's terrain surface,
from its structure types and a cost file. It runs in the background and
changes nothing: the proposal is listed with its costs and saved, when you
ask, as a new line file. **Spot structures: user guide ↗** opens this
section. The window floats, or docks as a panel with 📌, like the check
windows.

![The Spot structures window on the example line, before a run: the route main, the wire type, the design tension 20 kN, the design condition still air at the design temperature, 80 °C, also checked in no other case, uplift checked, a ground clearance of 7 m, a step of 10 m, the longest span 0 (from the types), obstacles none (no rule file with point rules next to the example line), the example's invented cost file, and Run in the footer with the run's size and time estimated](../images/structures/spot-structures.png)

*The window as it opens, on the example line with its invented cost file
(`unit-costs.ohlcost`: no real prices).*

### What each setting changes

![Spotting on a profile: candidate stations every Step along the ground; structures at some of them, each a type and extension priced in the cost file; between two, the wire hangs as one catenary of the Design tension at the Design temperature; the Ground clearance kept under every span; no span longer than the Longest span](../images/structures/spotting-settings.svg)

*What the settings act on (schematic): the wire between two candidate
structures in the design condition, the ground clearance it must keep, the
candidate stations and the longest span.*

![One span over the ground: the wire in still air at the design temperature, and below it the same span with the design tension in an iced weather case, sagging more and keeping less clearance; on the right, looking along the line, a wire swung by the wind by its swing angle, its whole sag taken as vertical instead of the sag times the cosine of the angle](../images/structures/spotting-design-condition.svg)

*The design condition (schematic): the clearance is kept in that one
condition only, so choose the one with the largest sag — an iced case can
sag more than the hottest; with wind, the whole sag of the swung wire is
taken as vertical (on the safe side).*

### The window, setting by setting

Top to bottom. The settings are this window's, kept while OpenOHL runs (not
in the project); a change does not run it again — press **Run**.

| Setting | Unit | Default | Allowed | What it does — and what changes in the result | Theory |
|---|---|---|---|---|---|
| **Route** | — | the first route worked on, else the model's first | the routes of the line, [those worked on first](working-on.md#lists-you-choose-from) | The alignment the structures are spotted along: stations are measured along its centreline, its turning points are **alignment points**, where a structure must stand at the line angle there. Another route: another profile, other structures. On a route with [versions of its own](library-editors.md) of the structure types, the insulator assemblies or the wire, the proposal is made with those, and a note says so (2026-12-31; before, with the line's). | [The problem](../theory/spotting.md#the-problem) |
| **Wire type** | — | the first section's wire type | the wire library's types | The wire strung on the proposal: its weight per metre (at the design temperature) makes the catenary with the design tension, its price per metre (cost file) the wire's cost. A heavier wire sags more: shorter spans or taller structures. | [The wire and the clearance](../theory/spotting.md#the-wire-and-the-clearance) |
| **Design tension** | kN | 20 | 0.1 – 10 000 (above 0) | The wire's **horizontal tension in the design (maximum sag) condition**, the same in every span. Higher: a flatter catenary, so longer spans keep the clearance — fewer structures. | [The wire and the clearance](../theory/spotting.md#the-wire-and-the-clearance) |
| **Design condition** | — | still air at the design temperature | still air, or one of the model's weather cases (hover: the case's temperature, ice and wind) | The condition the clearance is kept in — give the one with the **largest sag**. A weather case brings its temperature, its **ice** (the wire's load per metre: its weight plus the ice) and its **wind** (the resultant of that load and the wind, the whole sag taken as vertical: on the safe side). Heavier: more sag — shorter spans, taller extensions or more structures. With ice or wind, the new line is strung in still air at the case's temperature to the tension that gives the design tension in the case. A case renamed or deleted after it was chosen: the run says so. | [The design condition](../theory/spotting.md#the-design-condition) |
| **Design temperature** | °C | 80 | −50 – 250 | The temperature of the still-air design condition (greyed out with a weather case: the case's own is used). The spotted line's sections are strung to the design tension at it; the wire's weight per metre is taken at it (the weight is conserved: per metre a little lighter when hot). Changes the proposal only through that weight. | [The proposal as a line](../theory/spotting.md#the-proposal-as-a-line) |
| **Also checked in** | — | no other case | none, one or more of the model's weather cases (a menu of boxes to tick; hover: the case's temperature, ice and wind) | Weather cases whose ground clearance is kept **too**, each at the tension the spotted spans give it: strung to the design tension in the design condition, as the saved line is. The **largest sag governs** (the results say which case). A case that sags more than the design condition gives shorter spans, taller extensions or more structures; one that sags less changes nothing. **Time**: each case's tension depends on the spans found, so the run is repeated with the tensions of the spans of the round before until they no longer change, at most 4 rounds — about 2 rounds on the example, each as long as a run without cases. A case renamed or deleted after it was ticked: the run says so. | [Several weather cases](../theory/spotting.md#several-weather-cases) |
| **Uplift** | — | checked | ticked or not | No structure with a suspension string may be **pulled up**: its weight span 0 or more in the design condition and in every case checked, each computed as the structure checks compute it (the wire swung by the wind in its own plane). Normally the coldest case pulls hardest; the results say where and in which condition the weight span is smallest. Dead-ends are not checked: their strings pull along the line. Ticked: a suspension structure is kept out of a hollow where it would be pulled up — a dead-end, a taller structure or another place instead. Unticked: said in the notes. **Time**: none to speak of (the weight spans of every condition are computed anyway, for the allowable spans). | [Uplift](../theory/spotting.md#uplift) |
| **Ground clearance** | m | 7 | 0 – 100 | The smallest **vertical** distance from the wire to the ground anywhere in a span. Larger: shorter spans, taller extensions or more structures. The regulation's value is yours to give (none is offered). | [The wire and the clearance](../theory/spotting.md#the-wire-and-the-clearance) |
| **Step** | m | 10 | 0.1 – 1 000 (above 0; at most 1 000 000 stations on the route) | The distance between **candidate stations**, from the start of the route; the alignment points and the two ends are always candidates. Smaller: more places to stand (a placement at least as cheap), more time (the time grows with the square of the stations within a span). | [The problem](../theory/spotting.md#the-problem), [Cost](../theory/spotting.md#cost) |
| **Longest span** | m | 0 | 0 – 10 000 | No span longer than this. 0: twice the largest allowable wind span of the candidate types (their first line angle), or 1 000 m where no type gives allowable spans. Shorter: more structures, quicker. | [The problem](../theory/spotting.md#the-problem) |
| **Pinned structures** | m, type | none | stations inside the route, as shown along it; a type of the library with a price, or any type | **Pin a structure** adds one at the middle of the route; each pin has its station, its type (*any type*: whichever may stand there) and 🗑 to unpin it. A structure stands at every pin, besides the alignment points (a pin at an alignment point keeps its angle); the rest are placed between. A pin can only cost more than the free optimum — or make a route without a placement (the run says which pin). The notes list the pins kept. **Time**: none to speak of. | [Pinned structures](../theory/spotting.md#pinned-structures) |
| **Obstacles** | `.ohlr` | the project's first rule file with point rules | — none —, or one of the project's clearance rule files with point rules | The **point rules** whose targets every span keeps besides the ground clearance: the model's coded survey points of their classes and its point cloud's points of those classes, within the line's width (and the wire's swing aside in a windy condition), each rule in the conditions its weather cases match. A target needing more than the ground clearance gives longer structures, other places or more of them. — none —: the ground only, said **NOT ON THE SAFE SIDE**. The voltage of rules by voltage: the largest of the line's systems (none: a table's largest, said). **Time**: the point cloud's points along the route are read first (as a clearance check reads them); a requirement the ground clearance keeps already costs nothing, the others a little per span. | [Obstacles in plan](../theory/spotting.md#obstacles-in-plan) |
| **Cost file** — **Choose…** | `.ohlcost` | the project's first cost file (next to a line file: the first there) | a [cost file](bom-and-cost.md#cost-files-ohlcost) | The prices: every structure type and extension with a supply price is a **candidate** (supply + foundation + erection), each span's stringing labour (`labour.per_span`), the wire's price and stringing per metre. A type without a price is not offered. | [The problem](../theory/spotting.md#the-problem) |
| **Save as line file…** | `.ohl.json` | — | after a run | Writes the proposal as a new line ([below](#the-new-line)); to open, import or check it. Greyed out until a proposal is listed. | — |
| **Save the report (CSV)…** | `.csv` | — | after a run | Writes the report of what governed ([below](#what-governed)), as `ohl spot --report` writes it. Greyed out until a proposal is listed. | [What governed](../theory/spotting.md#what-governed) |
| **Run** / **Stop** (footer) | — | — | — | Runs from the model as it is now (its line and ground), in the background; **Stop** ends it (no placement then). Before Run the footer says the run's size and about how long it takes; during it, how far it is ([The time of a run](#the-time-of-a-run)). A run longer than 5 minutes or 500 million states stops and says so. | [The time before Run](../theory/spotting.md#the-time-before-run) |

![The Spot structures window with a structure pinned at 200 m of type type-03: the Pinned structures row with its station, its type and the button to unpin it, Pin a structure below; the proposal of six structures with type-03 at 200 m, the rest placed between and around the alignment point at 640 m](../images/structures/spot-structures-pinned.png)

Not offered in the window (the command line's only, [above](#from-the-command-line)):
the shortest span (0 here), forbidden zones, the number of wires priced per
metre (here the fewest attachments of a candidate type), the time limit and
the nominal voltage of rules by voltage (here the largest of the line's
systems).

### The time of a run

*Built, in active development (not approved yet).* **Before Run** the
footer says what a run computes and about how long it takes on this
computer — *127 stations, 23692 states — under a second (from a sample)*;
with weather cases checked, per round and at most for the 4 rounds a run
can take (*… states a round, up to 4 rounds — about 2 s a round, at most
8 s*). It is computed in the background whenever a setting, the line or
the ground changes (*estimating the time…* meanwhile; a few hundredths of a
second): the states counted exactly and a sample of them timed
([theory](../theory/spotting.md#the-time-before-run)). The sample counts
more work than the run does, so the time is rather over than under (1.2 to
1.45 times the run's on a 5 km test route and on the example, with and
without weather cases and obstacles). The obstacles are left out of the
sample (the point cloud is read only by the run): with a dense point cloud
the first estimate can be low (about 60 % of the run with a million targets
along 5 km). After a
run, the next estimate is
corrected by it (*from a sample and the last run*, with the same obstacle
rule file) and the last run's time is added (*· last run 0.2 s*). With a
point cloud and a rule file chosen, the cloud's reading is said too: from
the last run with the same file and cloud, else *measured on the first
run*.

![The Spot structures window before a run: in the footer, beside Run, 127 stations, 23692 states — under a second (from a sample)](../images/structures/spot-structures.png)

**During the run** the footer shows a bar and *153906 of 594860 states,
0.5 s, about 1.3 s left* (the round's states done, its time and the time
left at its pace), with weather cases *round 2 of at most 4: …*; before the
rounds, *reading the obstacles: … points* while the point cloud is read,
else *preparing the route*. **Stop** ends it at once (no placement then).

![The Spot structures window during a run with a 2 m step: in the footer a bar at 25 %, 153906 of 594860 states, 0.5 s, about 1.3 s left, and Stop](../images/structures/spot-structures-running.png)

*A run with a 2 m step on the example line, caught under way.*

### The results

The proposal, one row per structure from the start of the route:

| Column | Unit | What |
|---|---|---|
| **#** | — | The structure's number along the route (T1, T2, … in the saved line). |
| **station m** | m | Its station along the route's centreline. |
| **type**, **ext** | — | The candidate chosen: its structure type and extension (empty: the base). |
| **angle °** | ° | The line angle there (0 between alignment points). |
| **span m** | m | The span ahead, horizontal (empty at the last structure). |
| **clearance m** | m | The smallest vertical clearance of the span ahead: the least of the wire minus the ground over every piece of the profile ([how it is found](../theory/spotting.md#the-wire-and-the-clearance)). |
| **obstacle m** | m | With obstacles: how far the wire of the span ahead passes above what its nearest obstacle's rule requires (+: kept; empty: no target within reach that the ground clearance does not keep already). |
| **structure governed by** | % | Of the structure's limits, the one it uses most, the share used and the condition (none: the same in every condition, the wind span): *wind span 91 %*, *weight span 96 % in glaze ice*, *uplift 85 % in cold*, *swing 98 % in wind*. Hover: every limit with its value ([What governed](#what-governed)). |
| **span governed by** | % | The same for the span ahead: the ground (*ground 92 % in still air at 80 °C*) or an obstacle's rule (*rule Road 97 % in …*). Hover: every limit. |

Under the table: the number of structures and the **total cost** with its
parts (structures, spans, wire) in the cost file's currency; **what
governed** — with weather cases checked, the case of the largest sag
(*clearance governed by …*); with uplift the smallest weight span of a
structure with a suspension string, where and in which condition (*uplift
checked in every condition: smallest weight span … m at #… in …*); with
swing limits the largest swing of a string for its limit (*string swing
across the line checked in every condition: largest …° of its …° at #… in
…*); with obstacles, the targets
and the requirements checked span by span or kept by the ground clearance
already (*obstacles: … target(s) of … point rule(s) …*) and the least margin
with its rule, class, station and distance from the centreline (*least
margin to an obstacle …*); the candidate stations, the
states the calculation went through, the rounds and its time; then the
**notes** — what was assumed or left out: the **design condition** used
(still air at its temperature, or the weather case with its ice and wind);
the conditions the clearance is kept in (this one design condition only, or
it and the cases checked) — in no other, so the saved line must be checked
in all its weather cases with the
[vertical clearances](vertical-clearances.md); whether uplift was checked;
with cases, the rounds the tensions took; the allowable spans and swing
limits checked in these conditions only; with swing limits, **NOT ON THE
SAFE SIDE**: across the line only (the swing along the line, from the
spans' own tensions, and other wires' strings are the saved line's
[string checks](string-checks.md)); a type's suspension strings without a
swing limit (not checked); with wind, **Conservative**:
the whole sag taken as vertical, with the swing angle; a type or a wire
type without a price; and the marks **NOT ON THE SAFE SIDE**: one catenary
for every span, holes in the terrain bridged in a straight line
([theory](../theory/spotting.md#the-wire-and-the-clearance)) and, with ice
or wind in the design condition, the stringing worked back from it
([theory](../theory/spotting.md#the-proposal-as-a-line)). When the line
or the ground change after a run, the results say *out of date* with what
changed, and offer to run again.

**NOT KEPT** (in red over the table): with the tensions its own spans give
in the weather cases checked, the proposal breaks a limit — no round found
one that keeps them all ([Several weather cases](../theory/spotting.md#several-weather-cases)).
The note says which limit; the clearance or uplift shown is not met. Give
a smaller step, more types or taller extensions, or the case of the largest
sag as the design condition, and run again.

![The Spot structures window after a run on the example line with three weather cases checked too (glaze ice, rime ice + wind, everyday) and uplift checked: five structures with their spans and smallest clearances, each structure governed by its wind span and each span by the ground in still air at 80 °C; the clearance governed by still air at 80 °C, the largest sag of the 4 conditions; uplift checked in every condition, the smallest weight span 245.9 m at structure 3 in everyday; 2 rounds; then the notes](../images/structures/spot-structures-cases.png)

*A proposal with three weather cases checked too and uplift (invented prices): here 80 °C still sags most.*

![The Spot structures window after a run on the example line with the example's class scheme and its obstacle rules (spotting/obstacle-rules.ohlr) chosen in Obstacles; five structures, the fourth moved to 1000 m by the coded road; the obstacle column gives each span's least margin above what its nearest obstacle requires, and span 4–5 is governed by rule Road at 97 % in still air at 80 °C; under the table the obstacles line (targets, requirements checked span by span and kept by the ground clearance) and the least margin to an obstacle with its rule, class, station and distance from the centreline; then the notes](../images/structures/spot-structures-obstacles.png)

*Obstacles in plan: the survey's coded road kept 9 m below the wire (example rules and prices, invented).*

What it refuses, said in the window: no ground (import survey data or a
surface first), no structure types, no cost file, a route the terrain does
not cover end to end, no priced type, no dead-end type among the candidates
(needed at both ends), no candidate allowed at an alignment point's angle,
and no chain of spans that keeps every limit (try a smaller step, longer
spans, taller extensions or more types).

![The Spot structures window after a run on the example line: five structures along the route with their stations, types, line angles, spans and smallest clearances, the total cost with its parts, uplift checked in every condition with the smallest weight span 262.0 m at structure 3 in still air at 80 °C; the notes follow below, under their headings](../images/structures/spot-structures-results.png)

*A proposal on the example line (invented prices).*

### What governed

*Built, in active development (not approved yet).* Each structure and each
span of the proposal is checked against several limits; the two columns
**structure governed by** and **span governed by** name the one it uses
most, and hovering over them lists every limit with its value, the limit,
the condition and the share used, the governing one first:

| Limit | Of | Share used |
|---|---|---|
| **wind span** | a structure with allowable spans | the wind span over the allowable one |
| **weight span** | the same | the largest weight span (over the conditions) over the allowable one |
| **least weight span** | a type with a least weight span | the least over the smallest weight span |
| **uplift** | a suspension structure, uplift checked | 1 − the smallest weight span over the wind span (0 on level ground, 100 % when pulled up) |
| **swing** | a type whose suspension strings have a swing limit | the largest swing across the line over its limit |
| **ground** | every span | the ground clearance required over the one kept, in the condition of the largest sag |
| **rule …** | a span with an obstacle within reach | the rule's distance over that distance plus the margin kept, in the condition its wire was checked in |

100 % is at the limit; a proposal kept never goes over. The shares compare
limits of different kinds by how much of each is used; they do not say
which limit moved a structure (that would need a run per limit) —
[theory](../theory/spotting.md#what-governed).

**Save the report (CSV)…** (and `ohl spot --report FILE`) writes it all,
for a spreadsheet: one row per structure (`structure`: its station, type,
extension and angle; the limit used most, the share and its condition; the
wind span and its allowable one, the largest weight span with its condition
and its allowable one, the smallest with its condition, the least weight
span, whether uplift was checked, the swing with its limit and condition)
and per span (`span`, *1–2*, … from the structure before: its length and
wire length, the ground clearance with the one required, its condition and
station, the obstacle's margin, rule, class, station, distance from the
centreline, required distance and condition), then what governed the run
(`summary`) and **every note** (`note`), the NOT ON THE SAFE SIDE marks
among them: a report never leaves out what was not checked. Stations are
as shown along the route.

The **new line** it saves is described [below](#the-new-line); check it with
the clearance checks before going on — the proposal keeps the clearance in
one design condition only ([Limits of this first version](#limits-of-this-first-version)).

### The new line

It has the route (its centreline as free alignment points), the structures `T1`, `T2`, … (typed, with their extension, on the ground, turned to the route — the bisector at alignment points), and one section for every attachment (set, phase) all chosen types have, strung in still air at the design condition's temperature: to the design tension, or — with ice or wind in the design condition — to the tension that gives the design tension in it (said in the notes, with the value). The rest of the original line (its other routes, structures and sections) is not carried over; its name (with "(spotted)") and coordinate system are. Phases and electrical systems are for you to assign. Open it in the application or check it with `ohl line spotted.ohl.json --terrain … --clearance …`.

## Limits of this first version

- Obstacles are taken in the wire's vertical plane over the centreline and passed over (a wire below a target is not accepted); the structures' own sites are not checked against them (said NOT ON THE SAFE SIDE).
- The clearance is checked under the centreline, to the lowest wire, in the design condition and the cases checked (a catenary for each, no string swing; with wind, the swung wire's whole sag taken as vertical, not moved aside); conductors aside of the centreline over sloping ground across the line are not checked — check the proposal with the clearance checks in all its weather cases.
- One tension section for the whole route (no tension sections broken at dead-ends; the cases' tensions over all the spotted spans).
- The allowable spans, the swing limits and uplift are checked in the design condition and the cases checked; strings swing across the line only (one tension in every span).
- Other lines' wires are not checked (survey a crossing line as coded points of a point rule's class); no constraints from drawings yet besides forbidden zones.
