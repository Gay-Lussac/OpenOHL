# Thermal rating

*Built, in active development (not approved yet).* **Checks › Thermal
rating…** in OHL-Design: a window of **four pages**, chosen at its top,
each a check window of its own with its **Setup** and **Results** tabs and
its footer (decided 2026-11-04). Its **Thermal rating: user guide ↗**
opens the section of the page shown. The ambient case file (`.ohlta`), what
a conductor needs and the command line: [Thermal rating (.ohlta)](thermal.md);
the method: [theory › Thermal rating](../theory/thermal.md).

| Page | What it computes | When |
|---|---|---|
| [**Ampacity**](#ampacity) | the current each section may carry at a maximum conductor temperature, per ambient case | at once |
| [**Temperature at a current**](#temperature-at-a-current) | the steady conductor temperature of each section at its circuit's current, per ambient case | at once |
| [**Step change**](#step-change) | the conductor temperature over time after the current steps from one value to another | at once |
| [**Clearance**](#clearance) | the highest temperature the ground and point clearances allow, or the clearances at the temperature the current gives | on **Run** |

![Four small graphs: the ampacity read where the steady temperature reaches the maximum temperature; the temperature read at the circuit's current; the temperature over time after a step of current and the time to reach a temperature; the clearance falling as the conductor heats and the limit where it reaches the rule's distance](../images/analyses/thermal-pages.svg)

*What each page reads off the same heat balance: heat in (Joule I²R(T),
the sun) equals heat out (convection by the wind, radiation)
([theory › Heat balance](../theory/thermal.md#heat-balance)).*

## What every page shares

The page buttons at the top (**Ampacity**, **Temperature at a current**,
**Step change**, **Clearance**; each keeps its own tab), then the Setup in
the check windows' sections
([Check windows: Setup and Results](desktop-app.md#check-windows-setup-and-results)):

- **1 What it checks** — in short, the longer text in its **(?)**, and
  **How it is computed** folded below it with its drawings (the heat
  balance; the step of current; the span sagging down to the clearance
  rule as it heats). **Thermal rating: user guide ↗** above it opens the
  page's section here.
- **2 Scope** — shared by the four pages:

| Control | Default | What it does — what changes in the result |
|---|---|---|
| **Circuits**, **Routes**, **Sections** | all | the sections computed (the shared picker: [The scope of a check](desktop-app.md#the-scope-of-a-check)); greyed while the Clearance page runs. With routes ticked in Versions › Working on…, untouched: those routes; **Whole line**: every route ([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)) |
| **Ambient cases** — the file's name, **Choose…** | the project's `.ohlta` file (next to a line file), else none | the ambient cases (air, wind, sun), each a column of results; each case in a few words below. Without a file: *Choose an ambient case file* — nothing to compute. Only the heat balance takes them ([Ambient cases](thermal.md#ambient-cases-ohlta)) |
| **Weather case heated** (Clearance page only) | the first weather case | the loads on the wires (wind, ice) while their temperature is raised: usually still air; whether before or after creep is each section's own calculation, not the case's; its rules apply (a rule limited to other cases is not checked) |

- **3 What to compute** — the page's own inputs, below, each with its
  effect on hover.
- **4 Model** (folded) — where a page has modelling settings: Step
  change's time step, the clearance limit's scan step and tolerance.

**Method**, on every page: **IEEE 738** (the default), **CIGRE TB 601**
or **CIGRE TB 207** — the same for every page. They differ mostly in the
convection at low wind and the sun's heat: a few % to 10 % on the
current, a few °C on the temperature. The two CIGRE brochures also count
the sky's diffuse light differently, TB 601 less of it (since 2026-12-26 as
the brochure does: its ratings in the sun rose a little, about 1 % in light
wind and 2 to 3 % in still air at 80 °C; the earlier ones were on the safe
side)
([IEEE Std 738-2012](../theory/thermal.md#ieee-std-738-2012),
[CIGRE TB 601 and TB 207](../theory/thermal.md#cigre-tb-601-and-tb-207)).

**The current** (Temperature, Step change, Clearance at the current):
**each circuit's operating current** — the system's `current_a` (Project ›
Electrical systems, column **A**; the systems giving one listed on
hover; a system without one gives no result, said) — or **typed**: one
current, A rms per phase, in every phase section in scope (default 600 A,
0 to 20 000 A). A bundle shares it equally among its subconductors. The
Joule heat grows with its square: 10 % more current, about 20 % more heat
and a hotter conductor. Earth wires carry no operating current and are
left out.

The results are the shared table
([The results table everywhere](desktop-app.md#the-results-table-everywhere));
a row clicked selects the section's spans. Nothing in the model changes.

### A section on routes of different parameters

*Built 2026-12-26 for the library sets, 2027-01-01 for the parameters; in active
development, not approved yet.* A route may have
[parameters of its own](route-parameters.md) (the wind law, the stiffness of the
strings, the default emissivity, absorptivity, albedo and roughness, …) and may
be [pinned to releases of its own](library-editors.md) of the wire types. A
section is rated under those of its own route. One that lies on two routes that
differ is rated under each of them, and the worst is kept: the least ampacity,
the hottest temperature, the lowest clearance limit, the least margin.

- **Wire type** names whose values the row has: *AL1 under route B's
  parameters*. The ampacity's cells name it on hover.
- The note above the results lists these sections with every way they are rated.
- **Step change** draws a curve of each.
- Where one of them cannot be rated, the section has no result (*—*, why on
  hover), so that the other's is not taken for both.
- `ohl thermal` and the report *Temperatures limited by the clearances* name it
  in their tables too.

The wires are solved once more for each further set, so a search takes about
twice as long on sections of two routes.

Before 2026-12-31 every section took the line's default values: ratings of
sections on routes with values of their own have to be made again ([how
much](../theory/route-parameters.md#the-thermal-rating-under-every-set)).

`ohl thermal clearance-limit` and `clearance-check` do the same.

## Ampacity

![The Thermal rating window on the Ampacity page, Setup tab, on the example line: the four page buttons, 1 What it checks, 2 Scope with the circuits, routes, sections and the ambient case file, 3 What to compute with the method and the maximum temperature](../images/analyses/thermal-ampacity-setup.png)

*The Ampacity page as it opens, on the example line with its ambient case
file.*

**3 What to compute:**

| Control | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Method** | — | IEEE 738 | IEEE 738, CIGRE TB 601, CIGRE TB 207 | how the heat terms are computed (above) | [Heat balance](../theory/thermal.md#heat-balance) |
| **Maximum temperature** | °C | 80 | −20 to 300 | the conductor temperature the ampacity is computed at: higher, more current (the cooling grows with the temperature above the air). Must be above the air temperature of the case | [Heat balance](../theory/thermal.md#heat-balance) |

Shown at once (well under a millisecond per section; the footer says how
long the last took).

![The Ampacity page's Results tab: per section its wire type, bundle and the ampacity at the maximum temperature in each ambient case](../images/analyses/thermal-ampacity-results.png)

| Column | Unit | What it is |
|---|---|---|
| **Section**, **Wire type** | — | the section and its wire type |
| **Bundle** | — | subconductors per phase |
| ***case* at *T* °C [A]** (one per ambient case) | A | the ampacity per phase: one subconductor's current times the bundle's; on hover one subconductor's current and the heat terms (Joule, sun, convection, radiation) |

## Temperature at a current

**3 What to compute:** **Method** (above) and the **Current** (above:
each circuit's operating current, or typed).

![The Temperature at a current page's Results tab: per section the current, the steady temperature in each ambient case and the hottest](../images/analyses/thermal-temperature-results.png)

*The Results tab at a typed 900 A.*

| Column | Unit | What it is | Theory |
|---|---|---|---|
| **Section**, **Wire type**, **Bundle** | — | as above | — |
| **Current [A]** | A | the current per phase (its source on hover) | — |
| ***case* [°C]** (one per ambient case) | °C | the steady conductor temperature; the heat terms on hover. Solved by halving between the air temperature and a temperature where the conductor loses more than it gains, to a millionth of a degree | [Heat balance](../theory/thermal.md#heat-balance) |
| **Hottest [°C]** | °C | the hottest ambient case's temperature: the one that governs | — |

## Step change

![The Step change page, Setup tab: the method, the ambient case, the current before the step, the current after it (typed 1200 A), the duration and a row every so many seconds; 4 Model folded](../images/analyses/thermal-step-setup.png)

**3 What to compute:**

| Control | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Method** | — | IEEE 738 | as above | the heat terms | [Heat balance](../theory/thermal.md#heat-balance) |
| **Ambient case** | — | the file's first | the file's cases | the weather the step happens in: more wind, a cooler air or no sun, a slower and smaller rise | — |
| **From (before the step)** | A | 300 | 0 to 20 000 | rms per phase, carried long enough for the conductor to be at its steady temperature: where the curve starts | [Heat balance](../theory/thermal.md#heat-balance) |
| **To (after the step)** | A | each circuit's operating current | each circuit's operating current, or typed (0 to 20 000) | the current after the step: the curve tends to its steady temperature | [Heat balance](../theory/thermal.md#heat-balance) |
| **Duration** | s | 3 600 | 10 to 86 400 | how long after the step the curve and the table end (a conductor takes several of its time constants — some minutes each — to settle); longer, more steps (still well under a second) | — |
| **rows every** | s | 300 | 1 to 86 400 | a row of the Results table every this many seconds; the plot and its CSV keep every time step; the results are not changed | — |

**4 Model** (folded):

| Control | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Time step**, **default** | s | the line's default values' (10 s) | 0.1 to 600 | the step of the Runge–Kutta integration: smaller, a smoother, more exact curve (the error falls with the step's fourth power) and more steps (the last time on hover); larger than about a tenth of the conductor's time constant, the curve becomes coarse or diverges (said). **default** goes back to the line's | [Heat balance](../theory/thermal.md#heat-balance) |

One curve per wire type, bundle and current among the sections in scope
(sections alike heat alike), each said in a line — the temperature
before, after the duration, steady, and when it reaches the Ampacity
page's **maximum temperature** —, plotted (temperature over time, the
maximum temperature dashed, the values under the pointer on hover) and
listed:

![The Step change page's Results tab: one line per curve, the plot of the temperature over time with the maximum temperature dashed, and the table of the temperature every 300 s](../images/analyses/thermal-step-results.png)

| Column | Unit | What it is |
|---|---|---|
| **Time [s]** | s | after the step, every *rows every* seconds |
| ***curve* [°C]** (one per curve) | °C | the conductor temperature (its sections on hover); above the maximum temperature in the error colour |

The transient: \\( m c \, dT/dt = I^2R(T) + \text{sun} - \text{convection}
- \text{radiation} \\), stepped by fourth-order Runge–Kutta from the steady
temperature before the step; \\( m c \\) the heat capacity per metre
estimated from the wire's materials and mass — a **Simplification**: a
lower heat capacity heats faster
([theory › Heat balance](../theory/thermal.md#heat-balance)).

## Clearance

![The Clearance page, Setup tab: Find the clearance at the current chosen, the method, the current typed 900 A and the ambient case, the hottest of each section; the Run footer](../images/analyses/thermal-clearance-setup.png)

*The Clearance page at the current (a typed 900 A).*

**3 What to compute:** **Find** — one of two:

| Control | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Find**: *the clearance limit* | — | chosen | — | per section the highest conductor temperature at which the ground and point rules are met: a scan up by the step, then halving to the tolerance — about 20 solves per section | [Maximum operating temperature from clearance](../theory/thermal.md#maximum-operating-temperature-from-clearance) |
| **Find**: *the clearance at the current* | — | — | — | per section the clearances at the temperature its current gives: one solve per section, pass or fail, the least clearance | [Maximum operating temperature from clearance](../theory/thermal.md#maximum-operating-temperature-from-clearance) |
| **Method** | — | IEEE 738 | as above | the clearance limit: the ampacity at the limit; at the current: the temperature the current gives | [Heat balance](../theory/thermal.md#heat-balance) |
| **Searched from** … **to** (the clearance limit) | °C | 0 to 150 | −50 to 400 (from below to) | the range searched: a section failing at its bottom is said *below* the range, one passing at its top *above*; a wider range, about one more solve per step per section | [Maximum operating temperature from clearance](../theory/thermal.md#maximum-operating-temperature-from-clearance) |
| **Current** (at the current) | A | each circuit's operating current | as above | the temperature each section is checked at | [Heat balance](../theory/thermal.md#heat-balance) |
| **Ambient case** (at the current) | — | the hottest of each section | the hottest of each section, or one case | the ambient case whose temperature the sections are checked at: the hottest of each is on the safe side; a hotter case, more sag and less clearance | — |

The limits as a document with a cross-section at each: [Temperature limited
by the clearances](reports.md#temperature-limited-by-the-clearances).

**4 Model** (folded; the clearance limit only):

| Control | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Scan step** | °C | 10 | 0.5 to 50 | the search goes up by this step until a rule fails; smaller, it finds a limit hidden between two steps (rare), one more solve per step per section | [Maximum operating temperature from clearance](../theory/thermal.md#maximum-operating-temperature-from-clearance) |
| **Tolerance** | °C | 0.5 | 0.05 to 10 | the limit is found to this: the temperature given passes, one tolerance above fails; halved, one more solve per section | [Maximum operating temperature from clearance](../theory/thermal.md#maximum-operating-temperature-from-clearance) |

The line under them: about range/step + log₂(step/tolerance) solves per
section, now.

The rules are the **ground and point rules** of the rule file chosen
under Checks › Wire clearances (that apply to the weather case heated),
against the ground and LiDAR points of the checks. The file's `[check]`
`method` is taken as `ohl thermal` takes it: the page says it above the
settings, and the same file gives the same limits both ways (2026-12-28;
before, the page dropped it without a word). The rest of `[check]` is not
taken, and said in the results: the page has a scope of its own. The
structures' local wind and ice are never taken here; where one is above 1
and the case heated has that wind or ice, the results say NOT ON THE SAFE
SIDE ([Who takes what of
`[check]`](terrain.md#who-takes-what-of-check)). **Run** (the footer;
greyed with the reason without a rule file, a section in scope or, at the
current, an ambient case file) runs in the background with a progress bar
and **Stop**; before it the footer says what it will do and about how
long, from the last run.

![The Clearance page's Results tab at the current: the verdict, the red headings of its notes with their numbers, under the one of what is not on the safe side what they are about (the jumpers open, their first note opened to its whole text), and per section the current, the ambient case, the temperature, the least clearance, the requirement, the margin, pass or fail and the governing rule, span and measure](../images/analyses/thermal-clearance-results.png)

*The Results tab at a typed 900 A on the example line. One rule names a
weather case that this check does not run, so the verdict adds NOT ALL
CHECKED. Under it, and counted in it, everything the check leaves out that is
not on the safe side, in red; the other notes are folded (2026-12-27).*

Above the tables the Results tab names the ground the rules were
measured to, as every clearance result does (since 2026-12-07): the
surface chosen for the checks, else your ground, or a rule's own
surface; for a ground built from LiDAR (the lowest point per cell) it
adds **Ground — NOT ON THE SAFE SIDE** in red, saying
what it leaves out, why it can be unsafe and what makes it safe ([The
ground in the results](terrain-surfaces.md#the-ground-in-the-results)).
When the checks' surface is not read yet, the window reads it before the
run, so the run never goes without its ground.

**What was not checked** stands in red above the tables, as in every
clearance result (since 2026-12-24, [What was not
checked](terrain.md#what-was-not-checked)): a section of which nothing was
checked says **NOT CHECKED** where its limit would stand, never *above* the
range. The rules to points take the LiDAR points and the survey's coded
points (*Survey codes*), as the other clearance windows do; how many of each
were checked is said, as are points withheld or turned off and coded points
that no rule applying to the weather case heated checks ([Survey
codes](lidar-points.md)). The time limit for reading the LiDAR points is that
of the other clearance windows: 900 s and 20 s more per million points of the
rules' classes (since 2026-12-25; before, 600 s whatever their number). Where
they are more than 16 million, those along each section are read when it is
searched, with the same result. They
are read as far beside the spans as the rules look from the wires at the
temperatures tried ([how
far](../theory/terrain.md#how-far-beside-the-spans-points-and-ground-are-read)),
the model's corridor at least; where farther, that is said (since 2026-12-26).

*The clearance limit* — per section:

| Column | Unit | What it is |
|---|---|---|
| **Section**, **Wire type** | — | as above |
| **Clearance limit [°C]** | °C | the last temperature that passed (*below* / *above* the range said) |
| **Governing** | — | the clearance that fails just above the limit (rule, span, measure) |
| ***case* at limit [A]** (one per ambient case) | A | the ampacity at the limit temperature |

*The clearance at the current* — the verdict line above, then per section
(**Only violations** on by default):

| Column | Unit | What it is |
|---|---|---|
| **Section**, **Wire type** | — | as above |
| **Current [A]** | A | rms per phase |
| **Ambient case** | — | the case it was checked in |
| **Temperature [°C]** | °C | the steady conductor temperature it was solved at |
| **Least clearance [m]** | m | the smallest clearance of its ground and point rules |
| **Required [m]** | m | that rule's distance |
| **Margin [m]** | m | clearance minus requirement: negative fails |
| **Result** | — | pass or fail |
| **Governing** | — | the rule, span and measure of the least clearance |

The clearances found are **drawn in the views** (a red line from the wire
to the ground or point; at the current the failing ones, else the least
margins) while the window is open, dimmed when out of date; a changed
model, current, ambient case, method, weather case or range shows the
*Out of date* banner with *Run again*.

## What is conservative and what is not

From the [theory](../theory/thermal.md):

- **Conservative**: corona and rain cooling left out (they only cool);
  with no line azimuth, the sun square to the conductor; the clearance
  limit is the last temperature that passed, and a section passing over
  the whole range gets its top (*above the range*, the ampacity *at
  least*).
- **NOT ON THE SAFE SIDE**, said above the results where it applies: one
  uniform temperature in the conductor (a heavily loaded core runs hotter
  and sags more than its surface's temperature says); the magnetic
  heating of steel cores (ACSR, ACSS) beyond the AC resistance left out;
  the same temperature along a section (a sheltered span runs hotter);
  for the clearance limit, a radial clearance failing only between two
  steps of the scan, and wire-to-wire rules left out of the limit. Each
  says what is left out, why it can be unsafe and what makes it safe
  ([theory › Heat balance](../theory/thermal.md#heat-balance),
  [theory › Maximum operating temperature from clearance](../theory/thermal.md#maximum-operating-temperature-from-clearance)).
- **NOT ON THE SAFE SIDE** for the clearance limit, the **jumpers' loads
  estimated** (the default; said since 2026-12-28, the clamps named): at a
  clamp hanging on strings with a jumper on it the wires can hang lower than
  computed, so the limit can be lower ([how
  much](../theory/clearances.md#the-jumpers-loads-estimated)). The search
  solves each section alone and takes the estimate even where *The jumper's
  own pull* is chosen, so it is said then too. Safe: the clearance check with
  the limit's temperature as a weather case and *The jumper's own pull*
  ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **Simplification**: the heat capacity estimated from the wire's
  materials (Step change only).
