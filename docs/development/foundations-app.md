# Foundations application crates

OHL-Foundations calculates the foundations of a line's structures. It is
in active development and not approved yet. Its crates live in
`apps/foundations/` (workspace members `apps/foundations/*`), apart from
the core and from the structure application.

| Crate | What | Depends on |
|---|---|---|
| `ohl-foundation-model` | The data: the ground at a site (`.ohlgr`), foundation types (`.ohlfo`), the loads of a structure on its foundations (`ohl-support-loads`, JSON), where each value comes from | `ohl-core` |
| `ohl-foundation-link` | **The boundary**: the one crate that meets OpenOHL. A structure file with its load cases becomes `SupportLoads` | `ohl-structure-link` and the model and format crates |
| `ohl-foundation-calc` | The calculator: the methods ([theory](../theory/foundations.md)), the results (`ohl-foundation-results`, JSON), the report | the model, `ohl-document` |
| `ohl-foundation-cli` | The command `ohl-foundation` ([user page](../user-guide/foundations.md)) | the three above |

## A calculator; the norms are plugins

Decision (2026-12-22): "the foundation should be mostly a calculator and
norms plugins that check the values but go ahead with recommendations".

- The application gives forces, resistances, settlements and tilts by a
  named published method, and the ratio of resistance to load. It gives
  **no verdict**: a result says "calculated, not checked".
- **No value of a standard** is in these crates: no safety factor, no least
  depth, no typical value of a soil, not as a default nor as an example.
- A norm plugin gives factors and limits and judges. A factor on a ground
  value acts inside the calculation (a smaller angle of friction changes a
  resistance more than in proportion), so the factors come first, then the
  calculation, then the verdict. That interface is not built yet.

## Rules of the data

- **Every ground value says where it comes from** (`Origin`: test, ground
  report, records, map, typical value, assumption); the last three have to
  be confirmed at the site, and the program lists them.
- **A value nobody gave is `Missing`**: the calculation that needs it stops
  and names it. Two exceptions, both said in the result: groundwater not
  known is taken at the surface (safe side), and a saturated weight not
  given is taken from the weight above the water, which is less (safe side
  where the ground's weight resists).
- **Room for later stages:** a foundation type is one of several shapes, a
  loads file has any number of feet, the ground any number of layers.

## The loads

`ohl_foundation_link::support_loads` runs the structure as OHL-Structure
does (`analyse_structure_with`) and turns its reactions into the loads on
the foundations.

- **Whole load cases.** A structure with second-order effects and members
  that carry tension only answers a combination differently than its parts,
  so reactions are never added up from single actions. A norm plugin will
  name the cases its checks need, with their factors.
- **Every foot of one solve together, never an envelope.** With the joint
  options of level 4, OHL-Structure shows each reaction component by
  component as the larger of two solves. That is no equilibrium and can
  hide an uplift. `CaseResult::reaction_solves` keeps the reactions of
  each solve (with and without the joint options, the estimated
  eccentricities, the foot movements), and each becomes a case of its own.
- **The sign is turned round once**, in `FootLoad::from_reaction`: the file
  gives what the structure does to its foundation, in the structure's axes
  (x right of the line, y ahead, z up). Tested against equilibrium by hand:
  the feet on the side a load comes from are pulled up.
- **A pole** has one foot at its ground line. The pole check gives the size
  of its moment only; `GroundForces` (`ohl-structure-link`) gives the force
  and the moment as vectors, the bending times the check's P-Delta
  amplification, tested against the forces the pole check itself uses.
- **Refused**, with the reason: a structure with members *and* a pole (how
  they share the loads is not known), and a pole on an extension (its lower
  shaft, with its wind and weight, is not in the file).
- **Nothing is dropped:** a case that did not solve stays in the file with
  why, a case with loads missing says which.
- **NOT ON THE SAFE SIDE:** the structure is solved on feet that do not
  move. A foundation that tilts lets the structure lean, and its vertical
  loads then bend it more. Keep a margin where the tilt is not small; the
  tilt given back to the structure is a later stage.

## The calculator

`ohl_foundation_calc::calculate` takes a foundation, the ground, the loads and
optionally a largest rotation, and gives `Results`.

- **A method is two parts**: the equations alone, in SI numbers (`broms`,
  `hays`, `ivey`, `sulzberger`, `springs`, `beam`, `bearing`, `uplift`), tested against published
  examples; and what it takes from the ground, what it assumes and what it
  says (`methods`).
- **`Results` has a list of feet, each a list of methods, each a list of
  cases**, so that footings, frames and piles add entries and change nothing.
  `Kind` says what a method finds; only `Failure` governs.
- **A pole that bends** (`beam`): `Beam::solve` answers for a force and a moment
  of 1 at the head under a fixed push down; every load and both directions are
  then sums of the two (`Solved::at`). `Beam::solve_yielding` takes the loads
  themselves, since the ground gives way at a limit (`Stretch::limits`); its
  answer is the same pair, on springs as soft as those loads left them, and holds
  for them alone. `Beam::holds` is the load at which all of it gives way. `CaseResult::profile` has the pole by
  depth, `CaseResult::head` the stiffness at the surface, meant for the
  structure's calculation in a later stage; no other method gives either.
- **The pole's bending stiffness** is the foundation's own (`bending_stiffness`)
  or the structure's at its ground line (`PoleInfo::ground_bending_stiffness`,
  carried in the loads file). With neither the method names it as missing.
- **Separate footings** (`footings`): one `Site` per foot (`Site::index`), the same
  methods for each, and `Results::whole` for the structure tipping over with all of
  them. It stands beside the feet and never governs in their place. A footing's
  methods give no `resistance`, which is a horizontal force and a moment; their limit
  is in the values.
- **The ground beside a footing** (`Site::beside_pad`) gives a force and its height, or
  the reason why it is not counted, which becomes an assumption of the method.
  `CaseResult::ratio_without_beside` keeps the ratio without it.
- **`CaseResult::open`** is a load the method has no answer for (a leg that pulls and does
  not press). It never governs, so the summary and the report say it on their own.
- **A ratio is a number.** The words of a verdict do not occur in the results
  (a test looks for them in the report).
- **Limits of use as data:** `measures` gives the longest edge, the slope and
  the depth over the width. The calculator compares them with nothing; a norm
  plugin does. A limit a method's own source states (how slender a rigid pier
  may be) is said with the method.
- **The validation cases** are in the crate (`benchmarks/`, run by
  `tests/benchmarks.rs`), as the structure application's are: `ohl validate`
  runs the core's calculations only.
