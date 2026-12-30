# Ice shedding

*Built, in active development (not approved yet).* **Checks › Ice
shedding…** in OHL-Design: the jump of a wire when its ice drops, against
the other wires of its span. This page explains the window setting by
setting; its **Ice shedding: user guide ↗** opens it. The method in
detail, with its sources: [theory › Ice shedding](../theory/ice-shedding.md).

A rule takes one of two methods. The **simplified** one, the default, raises the
wire by a factor and takes a second or two. The other one **[follows the wire
over time](#followed-over-time)**: it shows how the wire swings aside, how hard it
pulls and when, and takes from seconds to many minutes
([how long](#how-long-it-takes)).

## What it answers

**When the ice falls off a span at once, does the wire that jumps up keep
its distance to the wires above and beside it?** Each span of the wires a
rule names is raised from its iced position by the rule's **rebound
factor** k times its **static rise** (the bare position at rest less the
iced one); the clearance from the jumped wire to every other wire of the
same span and of the two neighbouring spans near the shared structures
(phase to phase, phase to earth wire), the other wires keeping their
ice, is compared with the rule's distance.

![A span from the side: the wire above iced; the lower wire iced, bare at rest and jumped; the static rise Δ, the jump k Δ and the clearance c](../images/theory/ice-jump.svg)

*The jumped wire: its iced position raised by k times the static rise Δ;
the clearance c after the jump to the wire above (schematic).*

![The Ice shedding window, Setup tab, on the example line with the example's two rules: 1 What it checks, 2 Scope with the circuits, routes and sections, 3 Rules with the rule table and the selected rule's fields, the Run footer](../images/analyses/ice-shedding-setup.png)

*The window as it opens (Setup tab), on the example line with the
example's rule file (invented factors).*

## How the simplified method works, step by step

1. **The iced cases.** Each rule names its iced weather cases (none
   named: every case with ice; a case without ice is skipped). The line
   is solved in each, each section by its own calculation unless the
   rule's **Calculation** says otherwise.
2. **The static rise Δ.** *One span alone* (the default): the span's
   iced horizontal tension is held (its neighbours keep their ice and
   hold it through the strings) and the bare wire hangs on the catenary
   of that tension and its bare weight — the largest rise at
   rest. *Every span*: the line is solved in the **bare
   case** too and Δ is the bare position less the iced one — the tension
   drops, the rise is smaller
   ([theory › The static rise](../theory/ice-shedding.md#the-static-rise)).
3. **The jump.** The jumped wire is the iced one raised point by point
   by k Δ; the jump reported is the largest k Δ of the span
   ([theory › The jump](../theory/ice-shedding.md#the-jump)).
4. **The clearance.** Between the jumped wire (bare, its own radius) and
   each other wire hanging between the same two structures (iced), the
   shortest distance, segment against segment, less both wires' outer
   radii; with both wires iced it is listed as *Before*. Each other
   wire of a **neighbouring span** (one sharing a structure with the
   jumping span: the next span's phases and earth wires near that
   structure) is measured the same way and listed when the jump brings
   the two closer (by 1 mm or more); the others are counted in the
   notes (their closest place stays at the shared structure, as iced;
   since 2026-12-06), and so are those of them closer than required
   already as iced — a clearance between the wires at the structure,
   which the clearance checks between wires measure
   ([theory › The clearance](../theory/ice-shedding.md#the-clearance)).
5. **The rule's distance** at the pair's voltage (the higher of the
   two, their sum, or the voltage between them): fixed, by voltage or a
   base plus an amount per kV
   ([how a distance is read](wire-clearances.md#6-the-rules-distance-at-the-pairs-voltage)).

![The jump and the spans shedding: left, one span alone, the iced tension held and the bare wire on the catenary of that tension, the largest rise; right, every span, the line solved bare, the tension drops and the rise is smaller](../images/analyses/ice-shedding-spans.svg)

*Spans shedding: one span alone gives the largest rise at rest; every span
re-balances the section and rises less at rest, but overshoots by more.*

## The window, setting by setting

The Setup tab, top to bottom. Every change is kept at once in the
project's rule file of the window (`<line>.ice-shedding-rules.ohlr`) and
marks the results *out of date*. The layout every check window shares:
[Check windows: Setup and Results](desktop-app.md#check-windows-setup-and-results).

### 1 What it checks

The question in short, the longer text in its **(?)**, and **How it is
computed** folded below it: the method in a paragraph and a drawing of
the iced, bare and jumped wire. **Ice shedding: user guide ↗** opens this
page.

### 2 Scope

**Circuits**, **Routes** (and their alignments) and **Sections**: the
wires that **shed**. The other wires of their spans are checked against
in any case. All ticked is the whole line; nothing ticked greys **Run**
with the reason. The shared picker:
[The scope of a check](desktop-app.md#the-scope-of-a-check). Fewer wires:
fewer spans jumped, a shorter run; the solves are the same.

With routes ticked in Versions › Working on…, a scope left untouched covers
those routes, and only their sections and those at the same structures are
solved; **Whole line** covers every route. The other wires at the same
structures are read as targets: the jump of each is measured against the
wires checked too ([Working on chosen routes](working-on.md#the-checks-with-routes-worked-on)).

### 3 Rules

The rules in the table every rule window shares
([The rule table](desktop-app.md#the-rule-table)): **Preset** (a
design-code plugin's or the project's; only their ice shedding rules are
taken), **Import…** / **Export…** (`.ohlr`), **Add rule** (*An ice
shedding rule*: every wire, one span shedding alone, k = 2.25, its distance
to set), **Duplicate**, **Remove**, **Move up**, **Move down**. Each row:
**Name**, **Target** (*jump × k, one/all*), **Voltages** (`-`),
**Weather cases** (the iced and the bare case), **Distance**, **Wires**.
**Run** is greyed while there is no rule or a rule has no distance above
0. A click on a row opens its fields below:

| Field | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Name** | — | *rule n* | any text | the rule's name in the results | — |
| **Iced cases** | names | every case with ice | the project's cases (and groups) | the cases the wire sheds its ice in; a case without ice is skipped. Each case named is solved once (per calculation) | [The static rise](../theory/ice-shedding.md#the-static-rise) |
| **Bare case** | name | the iced case without its ice | *the iced case without its ice*, or a case of the project | gives the bare wire's weight (one span) or the bare line (every span); the default keeps the iced case's temperature and wind | [The static rise](../theory/ice-shedding.md#the-static-rise) |
| **Calculation** | — | each section's own | initial, creep, load or max sag, by ruling span or finite elements | how the wires are solved for this rule (the shared choice: [The wires' calculation](desktop-app.md#check-windows-setup-and-results)); another calculation solves the cases once more | [Weather cases in the calculations](../theory/sagtension.md#weather-cases-in-the-calculations) |
| **Method** | — | simplified (static rise × rebound factor) | simplified; dynamic (the wire followed over time) | simplified: the wire is raised by k times its rise, straight up, in a moment. Dynamic: the wire is followed from the moment the ice falls, up and aside, with no factor; far longer ([how long](#how-long-it-takes)). It then has the fields **Damping** instead of the next two ([below](#its-settings)) | [Followed over time](../theory/ice-shedding.md#followed-over-time) |
| **Spans shedding** | — | one span alone (tension held) | one span alone; every span of the wire (bare case solved) | one span alone: the largest rise at rest, one solve per iced case; every span: the bare line solved too (one solve more per iced case), a smaller rise and a larger clearance shown after the jump — with its default factor 2 too large a one, **NOT ON THE SAFE SIDE**. In sections with unequal spans neither covers the short ones: there take the Method *dynamic* ([why](../theory/ice-shedding.md#the-factor-2-is-no-upper-bound)) | [The static rise](../theory/ice-shedding.md#the-static-rise) |
| **Rebound factor k** | — | 2.25 with one span alone (since 2026-12-30, 2 before); 2 with every span | 0 to 10 (above 0 to run) | the jump is k × the rise: k = 1 is the bare wire at rest, a larger k a higher jump and a smaller clearance after it. 2.25 is our own value, above the largest our trials needed (2.10); 2 is one mass on a spring, undamped. Neither is a published factor nor an upper bound: give the one of the method you design to. When **Spans shedding** is changed, a factor left at its default changes with it; one of your own stays | [The default factor](../theory/ice-shedding.md#the-default-factor-with-one-span-alone) |
| **Distance** | m | 0 (to set) | **One distance**; **Table by voltage** (rows of voltage and distance: **+ Add row**, **×** to remove one, **Sort by voltage**); **Base + per kV** | the clearance required after the jump: a larger distance, more pairs fail. Its preview at the line's voltages beside it | [The clearance](../theory/ice-shedding.md#the-clearance) |
| **Pair voltage** | — | the higher of the two | the higher of the two; the sum of both; the voltage between them | the voltage a distance by voltage is read at; earth wires count as 0 kV | [The clearance](../theory/ice-shedding.md#the-clearance) |
| **Wires that shed** | — | every wire | wire types, electrical systems, circuits (a tick menu) | only the wires in every list ticked shed; the others are still checked against | — |

Under the fields, the **(?)** says what each setting does to the result
(the text of the table above, in short).

### The footer

**Use local conditions** (the structures' local wind and ice on their
spans, each case solved again: [Local conditions](weather.md#local-conditions)),
the line saying what a run will do (spans, cases, the time measured on
the last run; for wires followed over time, the jumps and about how long they
take, before any run too), **Run** and **Stop**
([The Run footer](desktop-app.md#check-windows-the-run-footer)).

## The results

![The Ice shedding window, Results tab after a run on the example line: the verdict, the red headings of its notes with their numbers, the other notes folded, the table of every pair with its span, other wire, rule, case, rise, jump, before, after, required, where and verdict, and Save in Performed checks below](../images/analyses/ice-shedding-results.png)

*The Results tab after a run on the example line (every row shown): the
branch S3 leaves T3 1.2 m from S2's wire, so its first span fails against
S2's spans next to T3 — below 2 m already as iced, and the jump brings it
closer.*

The **verdict** first — red with the number of pairs below their distance
and the worst one, green with the smallest margin, red too when nothing
was checked (no span of the rules' wires with another wire in it), in the
text's colour when no jump brings a wire closer (no distance was compared,
2026-12-29); a click on it selects the worst span, drawn in its iced case. **Notes**
(what was assumed, what was left out) are folded above the table, but those
**NOT ON THE SAFE SIDE** or **NOT CHECKED**: they stand there under red
headings with their numbers, which a click
[opens](desktop-app.md#the-notes-of-a-result). The
table (the shared one: [The results table everywhere](desktop-app.md#the-results-table-everywhere)),
one row per span × other wire × rule × case, the smallest margin first:

| Column | Unit | What it is | How it is computed |
|---|---|---|---|
| **Span** | — | the span that jumps (*S1 span 2*; its structures on hover) | — |
| **Other wire** | — | the other wire: of the same span, or of a neighbouring span (its own span number) | every wire between the same two structures; a neighbouring span's wire where the jump brings it closer |
| **Rule** | — | the rule | — |
| **Case** | — | the iced case (and the rule's calculation, when it has one) | — |
| **Rise [m]** | m | the largest static rise, iced to bare at rest | [The static rise](../theory/ice-shedding.md#the-static-rise) |
| **Jump [m]** | m | k × the rise | [The jump](../theory/ice-shedding.md#the-jump) |
| **Before [m]** | m | the clearance with both wires iced | surface to surface ([The clearance](../theory/ice-shedding.md#the-clearance)) |
| **After [m]** | m | the clearance with the wire jumped (red below the distance) | surface to surface, the jumped wire bare |
| **Required [m]** | m | the rule's distance at the pair's voltage | — |
| **At [%]** | % | where along the span, in plan, the clearance after is smallest | — |
| **Shed** | — | only with wires followed over time: the spans that shed when it comes nearest | the worst of each span alone and every span ([Which spans shed](../theory/ice-shedding.md#which-spans-shed)) |
| **Time [s]** | s | only with wires followed over time: when that is, after the ice fell | — |
| **Verdict** | — | pass or fail | After ≥ Required |

**Group by** rule, case or span; **Export CSV…** writes the rows shown;
**Full report (CSV)…** — every field (both spans' structures, the bare case, the factor, the
margin, the closest points) as `ohl ice-shedding` writes it. A row
clicked selects its span, drawn in its iced case. The 3D view's layer
*Ice shedding (jumped wires)* draws each jumped span (red where a
clearance after the jump is short, else orange) and the shortest
distance of each failing pair, while the window is open.

**Save in the library of performed checks as** a name, then **Save in
Performed checks**: the run kept with the branch
([Performed checks](performed-checks.md)); a name taken asks a second
click (*Replace it*).

## What is conservative and what is not

From the [theory](../theory/ice-shedding.md), for the simplified method; what
the wire followed over time leaves out is [there](../theory/ice-shedding.md#what-it-leaves-out):

- **Conservative**: one span alone holds its iced tension — the largest
  rise at rest; a wire above that sheds as well is kept iced (lowest, closest); a
  bundle is taken as its outer envelope all round.
- **Simplification**: in an iced case with wind, the rise is taken in the
  vertical, the sideways swing kept as iced (said in the notes); the
  jumped wire is the iced polyline moved point by point.
- **NOT ON THE SAFE SIDE**: the jump is measured against the wires of
  its span and of the two neighbouring spans only — not against another
  line's wires, the jumpers or the structures (crossarms, strings); said
  in the notes of every result. Where one of them is near, check the
  span's *Jump [m]* against it by hand
  ([theory › The clearance](../theory/ice-shedding.md#the-clearance)).
- **The jumpers' loads estimated** (since 2026-12-28; the default): at a
  clamp hanging on strings with a jumper on it, the wires and the jumper can
  hang elsewhere than computed: in a trial up to 9 cm at suspension strings,
  a few centimetres at tension strings of tight spans, up to 79 cm at those of
  a slack span ([how much](../theory/clearances.md#the-jumpers-loads-estimated)).
  NOT ON THE SAFE SIDE: said in the results, the clamps named. Safe: *The
  jumper's own pull* ([Calculation options](calculation-options.md#jumpers-on-the-clamps)).
- **NOT ON THE SAFE SIDE**: the wires are solved with the structures
  rigid; said in the notes of every result. A wire that hangs lower where
  a structure gives can jump higher, but two wires can also stay further
  apart: which of the two is not known. Keep a margin on the rule's
  distance ([theory › The
  structures rigid, by check](../theory/clearances.md#the-structures-rigid-by-check)).
- **NOT ON THE SAFE SIDE for wires side by side**: the simplified method moves
  a wire up only. After the drop it also swings aside, even without wind, and
  can come closer to a wire beside it than shown. Keep a margin on the
  distance, or have the wire [followed over time](#followed-over-time). Every
  result of the simplified method says so (since 2026-12-28).
- **What was passed over is named** (since 2026-12-28): a section that was not
  solved, a bare case that is not there, a rule with nothing to measure are
  **NOT CHECKED**, in the window and in `ohl ice-shedding`. **Such runs end
  differently now**: exit status 3, where the command ended with 0 before for
  the bare case and for nothing to measure. A section that hangs alone while
  others of the rule are measured is named in a plain note.
- **A voltage above the distance table's last row**: those pairs are **not
  checked** and said, with their number (since 2026-12-24; before, the last
  row's distance was taken, a lower voltage's). Give the table a row up to
  the line's voltage.
- **NOT ON THE SAFE SIDE**: the rebound factor used when a rule gives
  none, 2.25 with one span shedding and 2 with every span, is neither a published
  factor nor an upper bound; a rule using it says so in the notes. A span
  swings in several modes at once and stiffens as it tightens. In our own trial
  calculations (invented spans, no damping; trials, not a validation) the
  factor needed was at most 2.10 with **one span alone**. With **every span
  shedding** it was up to 4.1 with equal spans and up to 16.7 in the short spans of
  sections with unequal ones: no factor of this size covers that, one of your
  own neither. With one span alone 2.25 is above every trial, with some 7 % in hand. Safer: with one span alone, a factor of your own with its
  source; with every span, the wire [followed over time](#followed-over-time)
  ([theory › The factor 2 is no upper bound](../theory/ice-shedding.md#the-factor-2-is-no-upper-bound)).
- **Rules kept from before 2026-12-30 keep the factor written in them**, most of them
  2: the window writes it into the rule file. Such a rule says **NOT ON THE SAFE
  SIDE: your rebound factor 2 is smaller than 2.25** with one span shedding. Set k to 2.25
  in the rule and run the check again: the jump is then 12.5 % higher and the clearance after it smaller.
- **NOT ON THE SAFE SIDE where the spans of a section are unequal** (said since
  2026-12-29, whatever the factor): **one span alone does not stand for every
  span shedding at once**. The long spans throw up a short one beside them, in our trials
  3.05 m higher than the factor 2.25 shows. The note names the sections and the
  one with the most unequal spans. Safer: the wire followed over time, which
  calculates every span at once too.
- No factor and no distance come from a regulation here: the factor is
  the published method's, the distance your regulation's.

## Followed over time

*Built 2026-12-28, in active development (not approved yet).* With a rule's
**Method** on *dynamic*, the wire is not raised by a factor: it is followed from
the moment the ice falls, as it jumps, swings and falls back.

![Two wires side by side seen along the line at mid-span: the path of the wire that shed its ice, its greatest height, the place where it is nearest to the wire beside it, lower and at another moment, and the simplified method straight up](../images/theory/ice-jump-aside.svg)

*Why it is worth its time: the wire also swings aside, and where it is highest it
is not nearest (schematic).*

**When to take it**: wires side by side, sections with unequal spans, a distance
that is just kept, or where you need the pulls on the strings. The simplified method moves the wire up only
and is NOT ON THE SAFE SIDE for wires side by side.

**What is calculated**: each span of a section shedding alone, and every span at
once; both again where marker balls or weights on a span carry ice (it falls, or
it stays). For each distance, height and pull the worst of them counts. The method:
[theory › Followed over time](../theory/ice-shedding.md#followed-over-time).

### Its settings

![The Setup tab with a rule followed over time: the Method on dynamic, the Damping tick, no spans shedding and no factor; in the footer the number of jumps and about how long they take](../images/analyses/ice-shedding-over-time-setup.png)

| Field | Unit | Default | Range | What it does — what changes in the result | Theory |
|---|---|---|---|---|---|
| **Damping** | — | not ticked: none | ticked: a value of your own | not ticked: nothing slows the wire, the jump is the highest (conservative). Ticked: the two fields below, and the results name your value | [The motion](../theory/ice-shedding.md#the-motion) |
| **Of the critical one** | % | 0 | 0 to 99 | how much of the critical damping the slowest swing has; a larger value, a lower jump, and swings that die out. On the example line (glaze ice) 2 % brought the highest jump of a span shedding alone down by 3 to 7 %. A run takes about as long, or longer where the wire can then be followed for more swings | [The motion](../theory/ice-shedding.md#the-motion) |
| **Its source** | text | empty (to give) | any text | where the value comes from: **Run** stays grey without it. It is written into the results: they are as good as this value | — |

**Spans shedding** and **Rebound factor k** are gone: every pattern is calculated,
and no factor is used. The other fields are those of the simplified method.

### How long it takes

The line beside **Run** says before the run how many jumps there are and about how
long they take on this computer, from the pull the wires were strung with. While
After a run on this computer the time comes from that run instead (*from the
last run*): the estimate before the first one is wide, and the longer time is
for a computer busy with other work. While
it runs a bar shows how far it has got and how long is left; **Stop** ends it at
once and keeps the results before.

What to expect of one section, in one iced case and by one rule, on a computer with ten
cores (worked out as the window does, for a wire whose stiffness EA is 1000 times its
pull; a wire that goes slack takes the longer time):

| Spans of the section | Jumps | About |
|---|---|---|
| 4 | 5 | 1 to 7 s |
| 8 | 9 | 1 to 13 s |
| 16 | 17 | 4 to 43 s |
| 40 | 41 | 20 s to 5 min |

Every phase and earth wire is a section of its own, so a whole line takes that many
times over: thirty wires of 16 spans, 2 to 22 min a case.

The time grows with the square of the number of spans of a section (each span
is one jump more, and each jump has all the spans), with the iced cases and with
the rules. To shorten it: name the iced cases that count, the wires in **Wires
that shed**, the sections in **2 Scope**. None of that changes what the others
give.

### Its results

![The Results tab after a run over time: the verdict with the spans that shed and the moment, the choice between Distances, Heights and pulls of the wires and Pulls of the strings, the table with its columns Shed and Time](../images/analyses/ice-shedding-over-time-results.png)

The verdict and the table are those [above](#the-results), with the columns
**Shed** and **Time [s]**. *After* is the least distance at any moment. Above the
table you choose what it shows:

- **Distances**: each wire against the others, judged by the rules.
- **Heights and pulls of the wires**, per span: **Highest** (above its place with
  the ice), **Aside** (in plan), the pull of one wire **with the ice** and its
  **largest**, each with the spans that shed and the moment.
- **Pulls of the strings**, per string: its pull **with the ice** and its
  **largest**, and its force on the structure at that moment (**East**, **North**,
  **Up**; below 0 it pulls down). The whole phase's for a bundle.

The last two are for information: no rule judges them. Take the largest pulls to
the strings' and the structures' own checks by hand. Where the pulls do not
prove themselves, `-` stands there and the notes say so. Each table has its own
**Export CSV…**.

A run saved in Performed checks keeps all of it.

### In the 3D view

![Span 2 of S2 on the example line from above: the wire at the moment it comes nearest to the wire beside it, with that distance, and the thin line of its greatest heights](../images/analyses/ice-shedding-over-time-3d.png)

*From above, span 2 of S2 on the example line (an invented distance of 8 m): the
greatest heights (thin yellow) stay near the wire's own place, 11.3 m from the
wire beside it. The wire itself (red) comes within 7.9 m, 55 s after the drop.*

The layer *Ice shedding (jumped wires)* draws for each span:

- **thick, orange or red**: the wire at the moment it comes nearest to a wire of its
  own span (none there: of a neighbouring one), and the distance to it; red when it is
  too short. Of several such wires, the one with the smallest margin;
- **thick, red**: the same for every other distance too short, each at its own moment;
- **thin, yellow**: the greatest height of each place, reached at different
  moments. The wire never hangs in this shape.

A span that comes nearer to no other wire has its greatest heights only.

### What to do when it says NOT ALL CHECKED

A section it does not take, or a jump that does not prove itself, is named with
the reason. Take the simplified method for it, in a rule of its own on those
wires, with a margin on the distance.

## Without the window

`ohl ice-shedding` runs the same check from a rule file:

```bash
ohl ice-shedding synthetic-line.ohl.json --weather weather-cases.ohlwc \
    --rules ice-shedding-rules.ohlr --csv ice-shedding.csv
```

```text
rule                     case             section  span other     rise m  jump m before m  after m  required status
Every span               glaze ice        S1          2 S2          1.32    2.64    11.30    11.00      2.00 pass
One span                 glaze ice        S2          2 S1          6.60   13.21    11.30    11.31      2.00 pass
```

A row per rule, iced case, span that sheds and other wire: the largest
rise, the jump, the clearance before and after, the required distance and
pass or fail, the smallest margin first; exit status 0 when every
clearance is kept, 1 when one is not, 2 on an error, 3 when none is found
that is not, but not everything was checked ([exit
status](getting-started.md#what-a-checks-exit-status-says)). CSV columns: rule,
case, bare case, section, span, `from_structure`, `to_structure`, other
section, other span, `other_from_structure`, `other_to_structure` (each
span's first and last structure in the line's direction), factor, rise,
jump, before, after, required, margin, status, where (fraction of the
span), the closest points.

The rules are `[[ice_shedding_rule]]` tables of a rule file (`.ohlr`),
the window's fields one for one:

```toml
[[ice_shedding_rule]]
name = "One span sheds"
cases = ["glaze ice"]       # Iced cases (none: every case with ice)
# bare = "-5 °C bare"       # Bare case (default: the iced case without its ice)
# shedding = "all"          # Spans shedding: one (default) or all
# calculation = "creep-fe"  # Calculation (default: each section's own)
factor = 2.0                # Rebound factor k (default 2, no upper bound:
                            # give a published one)
distance = "2 m"            # Distance, or { by_voltage = [[110, "1 m"], [245, "2 m"]] }
# pair_voltage = "higher"   # Pair voltage: higher (default), sum or difference
# targets = { circuits = ["North"] }   # Wires that shed (default: every wire)
```

The wire followed over time:

```toml
[[ice_shedding_rule]]
name = "Over time"
cases = ["glaze ice"]
method = "dynamic"
distance = "2 m"
# damping = { percent = 0.5, source = "where the value comes from" }
```

`ohl ice-shedding` then says before it starts how many jumps there are and about
how long they take, and every 5 s how far it has got. Below its table, for each
section: how high and how far aside each span comes, the wire's largest pull, and
each string's with its direction on the structure. `shed` and `time_s` are two
columns more at the end of the CSV.

The `[check]` table keeps the window's scope (`circuits`, `routes`,
`alignments`, `sections`) and **Use local conditions** (`local`); the
window writes `checks = ["ice-shedding"]`. Two keys more are taken when
somebody wrote them into the file: `method` (`"fe"` or `"rs"`: every section
solved by it, unless a rule gives its own calculation; `"rs"` gives other rises
and distances, and no wire can be followed over time by it) and `cases` (the
weather cases run, of those the rules name). The window shows them below the
scope with **Take it out**; the results say them. `ohl ice-shedding` takes the
same keys and gives the same rows for the same file (2026-12-28; before, it took
`local` alone, and neither it nor the window said that `method` and `cases` were
left out). `--case` and `--tag` go before `cases`. **Import…** takes the rules
and `local`, and says that the rest stays behind. A circuit, route, alignment
or section named there that the line does not have refuses Run, with the
names or ids given and the line's (2026-12-15).
