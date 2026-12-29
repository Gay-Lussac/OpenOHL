// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Invented structures on feet that have moved and on foundations that give:
//! what comes out holds in equilibrium and fits together, the loads on feet
//! that do not move stay as they were, and a check only gets worse.

use std::path::Path;

use ohl_core::units::{Length, Stress};
use ohl_foundation_calc::giving::{Sideways, State, with_law};
use ohl_foundation_calc::sections::CHIMNEY;
use ohl_foundation_calc::{Input, calculate, within};
use ohl_foundation_link::check::{Norm, Outcome};
use ohl_foundation_link::stands::{
    CREEP, MemberChange, RESISTANCE_LEFT, WIRES, Way, short_state, strength_known,
};
use ohl_foundation_link::{
    Ask, FootMovements, Giving, JointOptions, LoadTable, OnGiving, SectionLibrary, Stands,
    default_budget, loads_and_giving,
};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{CaseLoads, FailedCase, FootLoad, SupportLoads};
use ohl_structure_link::giving::{Giving as Under, GivingGround, Moved, feet_moved};
use ohl_structure_link::{CaseToRun, RunInput, analyse_structure_on};
use ohl_structure_loads::{At, LoadRow, Source};
use ohl_structures::{LibraryItem as _, StructureType};

mod example_plugin;
use example_plugin::{NAME, folder, judged_by};

fn example(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn row(case: &str, joint: &str, force: [f64; 3]) -> LoadRow {
    LoadRow {
        case: case.into(),
        load: None,
        at: At::Joint,
        label: joint.into(),
        force,
        source: Source::Typed,
        evaluated: None,
        missing: None,
        note: String::new(),
        area: None,
        moment: [0.0; 3],
    }
}

const AREA: f64 = 1000e-6;
const E: f64 = 210e9;

/// Four hinged legs from (±2, ±2, 0) m to a top at (0, 0, 4) m.
const PYRAMID: &str = r#"id = "py"
name = "pyramid (invented)"
kind = "lattice"
[analysis]
nonlinear = false
self_weight = false
capacity = "simple"
[[material]]
id = "steel"
elasticity = "210 GPa"
yield = "200 MPa"
[[section]]
id = "s"
material = "steel"
area = "1000 mm2"
iy = "200 cm4"
iz = "200 cm4"
[[node]]
id = "bl"
point = [-2, -2, 0]
support = "pinned"
[[node]]
id = "br"
point = [2, -2, 0]
support = "pinned"
[[node]]
id = "ar"
point = [2, 2, 0]
support = "pinned"
[[node]]
id = "al"
point = [-2, 2, 0]
support = "pinned"
[[node]]
id = "top"
point = [0, 0, 4]
[[member]]
id = "1"
nodes = ["bl", "top"]
section = "s"
kind = "truss"
[[member]]
id = "2"
nodes = ["br", "top"]
section = "s"
kind = "truss"
[[member]]
id = "3"
nodes = ["ar", "top"]
section = "s"
kind = "truss"
[[member]]
id = "4"
nodes = ["al", "top"]
section = "s"
kind = "truss"
"#;

/// An invented solid pole, 300 mm all along, 10 m high; at its top 3 kN to
/// the right and 20 kN down.
const POLE: &str = r#"format = "ohl-structure"
version = 23
id = "p"
name = "pole (invented)"
kind = "pole"
foot = "0 m"
[[point]]
label = "A1"
point = ["0 m", "0 m", "10 m"]
[pole]
material = "wood"
wall = "solid"
fibre_stress = "40 MPa"
density = "600 kg/m3"
[[pole.outline]]
z = "0 m"
diameter = "300 mm"
[[pole.outline]]
z = "10 m"
diameter = "300 mm"
[[load_case]]
name = "wind"
[[load_case.structure.point]]
value = "3 kN"
direction = "x"
points = ["A1"]
[[load_case.structure.point]]
value = "20 kN"
direction = "-z"
points = ["A1"]
"#;

struct Site {
    foundation: FoundationType,
    ground: GroundProfile,
}

impl Site {
    fn new(foundation: &str, ground: &str) -> Self {
        Self {
            foundation: FoundationType::parse(foundation).unwrap(),
            ground: GroundProfile::parse(ground).unwrap(),
        }
    }

    fn pads() -> Self {
        Self::new(&example("pad-footing.ohlfo"), &example("gravel.ohlgr"))
    }
}

type Solved = (SupportLoads, Option<OnGiving>);

fn solve(
    text: &str,
    rows: Option<Vec<LoadRow>>,
    moved: Option<&FootMovements>,
    on: Option<&Site>,
) -> Result<Solved, String> {
    solve_with(&SectionLibrary::default(), text, rows, moved, on)
}

fn solve_with(
    sections: &SectionLibrary,
    text: &str,
    rows: Option<Vec<LoadRow>>,
    moved: Option<&FootMovements>,
    on: Option<&Site>,
) -> Result<Solved, String> {
    let table = rows.map(|rows| LoadTable { rows });
    let ask = Ask {
        text,
        dir: None,
        sections,
        table: table.as_ref(),
        behind: None,
        made: None,
        extension: None,
        case: None,
        options: JointOptions::default(),
        stands: Stands {
            moved,
            giving: on.map(|s| Giving {
                foundation: &s.foundation,
                ground: &s.ground,
                progress: None,
            }),
        },
        software: "test",
    };
    loads_and_giving(&ask, &default_budget())
}

fn moved(text: &str) -> FootMovements {
    let head = "format = \"ohl-foot-movements\"\nversion = 1\n";
    FootMovements::parse(&format!("{head}{text}")).unwrap()
}

/// 60 kN to the right and 200 kN down at the top (a table's vertical is
/// down): two feet are pulled a little less than they are pressed.
fn wind() -> Vec<LoadRow> {
    vec![row("wind", "top", [60e3, 10e3, 200e3])]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| a[k] * b[k]).sum()
}

/// Whether the legs, stretched by their forces, meet at one top when the
/// feet stand where `d` puts them: three of them say where it is, the fourth
/// has to agree. m.
fn gap(l: &SupportLoads, c: &CaseLoads, d: &[[f64; 3]]) -> f64 {
    let mut rows = Vec::new();
    for (k, f) in l.feet.iter().enumerate() {
        let to = [0, 1, 2].map(|i| [0.0, 0.0, 4.0][i] - f.position[i]);
        let long = dot(to, to).sqrt();
        let u = to.map(|v| v / long);
        // (A leg that pulls pulls its foot towards the top.)
        let n = dot(c.feet[k].force, u);
        rows.push((u, n * long / (E * AREA) + dot(d[k], u)));
    }
    // With the feet round the base the legs' directions add up as
    // u1 − u2 + u3 − u4 = 0, and so has the right side to.
    (rows.iter().zip([1.0, -1.0, 1.0, -1.0]))
        .map(|(r, s)| s * r.1)
        .sum()
}

fn first3(d: &[[f64; 6]]) -> Vec<[f64; 3]> {
    d.iter().map(|d| [d[0], d[1], d[2]]).collect()
}

#[test]
fn legs_and_ground_fit_together_in_every_state() {
    let site = Site::pads();
    let (firm, none) = solve(PYRAMID, Some(wind()), None, None).unwrap();
    assert!(none.is_none() && firm.cases.len() == 1);
    let (l, on) = solve(PYRAMID, Some(wind()), None, Some(&site)).unwrap();
    let on = on.unwrap();
    assert_eq!(on.states.len(), 16);
    assert_eq!((l.cases.len(), l.failed.len()), (17, 0), "{:?}", l.failed);
    // On feet that do not move: to the last bit as without.
    assert_eq!(l.cases[0], firm.cases[0]);
    assert!(gap(&l, &l.cases[0], &[[0.0; 3]; 4]).abs() < 1e-9);
    let mut far = 0.0_f64;
    for (c, m) in l.cases[1..].iter().zip(&on.moved) {
        assert_eq!((c.solve.as_str(), &c.case), (m.state.as_str(), &m.case));
        let sum = [0, 1, 2].map(|k| c.feet.iter().map(|f| f.force[k]).sum::<f64>());
        for (s, of) in sum.into_iter().zip([60e3, 10e3, -200e3]) {
            assert!((s - of).abs() < 1.0, "{}: {sum:?}", c.solve);
        }
        // Within what the rounds settle to.
        let g = gap(&l, c, &first3(&m.feet));
        assert!(g.abs() < 3e-5, "{}: {g}", c.solve);
        far = far.max(c.feet[0].force[2] - firm.cases[0].feet[0].force[2]);
    }
    // Not all states say the same: the feet share the loads otherwise.
    assert!(far > 5e3, "{far}");
    // The members and the feet that changed most are said, once each.
    assert!(!on.members.is_empty() && on.feet.len() == 4);
    assert!(on.members.iter().all(|m| m.giving > m.rigid));
    assert_eq!(on.reach().len(), 4);
    let said = l.notes.join("\n");
    assert!(said.contains(WIRES) && said.contains("Pais and Kausel"));
    assert!(!said.contains("was solved on feet that do not move"));
    assert!(firm.notes.join("\n").contains("feet that do not move"));
}

/// The tutorial's pylon on its footings tied by beams, with the wind that
/// nearly lifts two of them: at rest in every state, within few rounds. Its
/// loads but a few newtons beside it move the feet by next to nothing more:
/// one equilibrium, not one of several that lie close.
#[test]
fn a_pylon_whose_tied_feet_nearly_lift() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/tutorial-structures");
    let text = std::fs::read_to_string(dir.join("tutorial-pylon.ohls")).unwrap();
    let sections = SectionLibrary::load(&dir.join("Sections")).unwrap();
    let foundation = FoundationType::parse(&example("pad-with-tie-beams.ohlfo")).unwrap();
    let ground = GroundProfile::parse(&example("gravel.ohlgr")).unwrap();
    let ask = Ask {
        text: &text,
        dir: Some(&dir),
        sections: &sections,
        table: None,
        behind: None,
        made: None,
        extension: None,
        case: Some("Wind, from the right"),
        options: JointOptions::default(),
        stands: Stands {
            moved: None,
            giving: Some(Giving {
                foundation: &foundation,
                ground: &ground,
                progress: None,
            }),
        },
        software: "test",
    };
    let (l, on) = loads_and_giving(&ask, &default_budget()).unwrap();
    let on = on.unwrap();
    assert!(l.failed.is_empty(), "{:?}", l.failed);
    let found = on.searched.unwrap();
    assert_eq!((found.cases, l.cases.len()), (1, 1 + 4 + found.solves));
    assert!(on.most_rounds < 40, "{}", on.most_rounds);
    let feet = |more: f64| {
        let mut on = l.cases[0].feet.clone();
        on[0].force[0] += more;
        with_law(&foundation, &ground, &l.feet, |law| {
            (law.states().iter())
                .map(|s| law.moves(s, &on, None).unwrap().feet)
                .collect::<Vec<_>>()
        })
        .unwrap()
    };
    for (a, b) in feet(0.0).iter().flatten().zip(feet(3.0).iter().flatten()) {
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-6, "{a:?} {b:?}");
        }
    }
}

/// Footings tied by beams: in the ends and the worst found the legs, on feet that move each
/// other, meet at one top again, and the feet share the loads less
/// differently than separate footings do. With beams as good as not there it
/// is what comes of separate footings.
#[test]
fn a_structure_on_footings_tied_by_beams() {
    let tied = Site::new(
        &example("pad-with-tie-beams.ohlfo"),
        &example("gravel.ohlgr"),
    );
    let beamless = |thin: bool| {
        let mut s = Site::new(
            &example("pad-with-tie-beams.ohlfo"),
            &example("gravel.ohlgr"),
        );
        if thin {
            let f = s.foundation.frame.as_mut().unwrap();
            (f.width, f.height) = (Length::from_si(1e-7), Length::from_si(1e-4));
            (f.elasticity.as_mut().unwrap()).value = Stress::from_si(1.0);
        } else {
            s.foundation.frame = None;
        }
        s
    };
    let firm = solve(PYRAMID, Some(wind()), None, None).unwrap().0;
    let far = |l: &SupportLoads| {
        (l.cases.iter())
            .map(|c| (c.feet[0].force[2] - firm.cases[0].feet[0].force[2]).abs())
            .fold(0.0, f64::max)
    };
    let (l, on) = solve(PYRAMID, Some(wind()), None, Some(&tied)).unwrap();
    let on = on.unwrap();
    let found = on.searched.unwrap();
    assert!((1..=60).contains(&found.solves), "{found:?}");
    let all = 1 + 4 + found.solves;
    assert_eq!((l.cases.len(), l.failed.len()), (all, 0), "{:?}", l.failed);
    assert_eq!(l.cases[0], firm.cases[0]);
    for (c, m) in l.cases[1..].iter().zip(&on.moved) {
        assert!(c.solve.contains(", beams cracked") || c.solve.contains(", beams uncracked"));
        let sum = [0, 1, 2].map(|k| c.feet.iter().map(|f| f.force[k]).sum::<f64>());
        for (s, of) in sum.into_iter().zip([60e3, 10e3, -200e3]) {
            assert!((s - of).abs() < 1.0, "{}: {sum:?}", c.solve);
        }
        let g = gap(&l, c, &first3(&m.feet));
        assert!(g.abs() < 3e-5, "{}: {g}", c.solve);
    }
    assert!(on.most_rounds < 40, "{}", on.most_rounds);
    let [apart, thin] = [false, true].map(|thin| {
        let (l, on) = solve(PYRAMID, Some(wind()), None, Some(&beamless(thin))).unwrap();
        (far(&l), l, on.unwrap())
    });
    assert!(far(&l) < apart.0 && far(&l) > 0.02 * apart.0, "{}", far(&l));
    // (A stiff separate footing is taken not to gape, one of a frame gapes.)
    let mut same = 0;
    for a in &apart.1.cases[1..] {
        let named = format!("{}, beams uncracked", a.solve);
        // (Of tied ones the ends, and what the search finds.)
        let Some(b) = thin.1.cases.iter().find(|b| b.solve == named) else {
            continue;
        };
        same += 1;
        let hair = if named.contains("all soft") { 1.0 } else { 1e3 };
        for (a, b) in a.feet.iter().zip(&b.feet) {
            assert!(
                (a.force[2] - b.force[2]).abs() < hair,
                "{named}: {a:?} {b:?}"
            );
        }
    }
    assert_eq!(same, 2);
    let said = l.notes.join("\n");
    assert!(said.contains("solved together") && said.contains("cracked beams"));
}

/// How long the feet that give take under the tutorial pylon, for `cargo test
/// --release -- --ignored how_long --nocapture`.
#[test]
#[ignore = "measures time"]
fn how_long() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/tutorial-structures");
    let text = std::fs::read_to_string(dir.join("tutorial-pylon.ohls")).unwrap();
    let sections = SectionLibrary::load(&dir.join("Sections")).unwrap();
    for (foundation, ground, weak) in [
        ("pad-footing", "gravel", ""),
        ("pad-with-tie-beams", "gravel", ""),
        ("pad-with-tie-beams", "gravel", "18 deg"),
        ("pad-on-micropiles", "clay-over-gravel", ""),
    ] {
        let of = FoundationType::parse(&example(&format!("{foundation}.ohlfo"))).unwrap();
        let mut on = example(&format!("{ground}.ohlgr"));
        if !weak.is_empty() {
            on = on.replace("33 deg", weak);
        }
        let on = GroundProfile::parse(&on).unwrap();
        let ask = Ask {
            text: &text,
            dir: Some(&dir),
            sections: &sections,
            table: None,
            behind: None,
            made: None,
            extension: None,
            case: None,
            options: JointOptions::default(),
            stands: Stands {
                moved: None,
                giving: Some(Giving {
                    foundation: &of,
                    ground: &on,
                    progress: None,
                }),
            },
            software: "test",
        };
        let (l, on) = loads_and_giving(&ask, &default_budget()).unwrap();
        let on = on.unwrap();
        println!(
            "{foundation} on {ground} {weak}: {} cases, {:.2?}; {} loads, {} failed, {} at their limit",
            on.cases,
            on.took,
            l.cases.len(),
            l.failed.len(),
            on.limits.len()
        );
    }
}

/// Pressed with more than the ground carries a tied footing goes on down and
/// the others take the rest: the case has its results, the legs still meet at
/// one top, and it is no pass.
#[test]
fn a_tied_footing_its_ground_does_not_carry() {
    let site = Site::new(
        &example("pad-with-tie-beams.ohlfo"),
        &example("gravel.ohlgr"),
    );
    // Pressed down over one corner.
    let of = |down: f64| {
        let rows = vec![row("wind", "top", [0.3 * down, 0.3 * down, down])];
        let (l, on) = solve(PYRAMID, Some(rows), None, Some(&site)).unwrap();
        (l, on.unwrap())
    };
    let (l, on) = of(1000e3);
    assert!(on.limits.is_empty() && l.failed.is_empty(), "{l:?}");
    let (l, on) = of(2400e3);
    assert!(!on.limits.is_empty(), "{:?}", l.failed);
    for a in &on.limits {
        assert!(a.way == Way::Pressed && a.first.is_none(), "{a:?}");
        assert!(a.on >= 0.0 && a.on < 0.5, "{a:?}");
        // Among the loads the footings and the beams are held against.
        let c = (l.cases.iter()).find(|c| (&c.case, &c.solve) == (&a.case, &a.state));
        let c = c.unwrap();
        let m = on.moved.iter().find(|m| m.state == a.state).unwrap();
        let g = gap(&l, c, &first3(&m.feet));
        assert!(c.stands.is_some() && g.abs() < 1e-4, "{}: {g}", a.state);
    }
    let of_it = |f: &&FailedCase| f.case == "wind (on giving feet)";
    let whys: Vec<&str> = (l.failed.iter().filter(of_it))
        .map(|f| f.why.as_str())
        .collect();
    let why = (whys.iter()).find(|w| w.contains("pressed with all the ground carries"));
    assert!(why.unwrap().contains("load case is no pass"), "{whys:?}");
}

/// Ground of springs in every direction, m/N, and what its rounds begin with.
struct Springs(f64, Option<Vec<[f64; 6]>>);

impl GivingGround for Springs {
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
        Ok(Moved {
            feet: loads.iter().map(|l| l.map(|v| self.0 * v)).collect(),
            beyond: None,
        })
    }

    fn begins(&self) -> Option<Vec<[f64; 6]>> {
        self.1.clone()
    }
}

/// One foot of the pyramid moved: its four legs have one way to be strained
/// without a load, N, −N, N, −N, as their directions add up so. By hand: moved
/// by d along the leg's direction u, 4 N L / E A = −d · u with the leg's sign.
/// And the rounds with a ground end where they do whatever they begin with.
#[test]
fn a_structure_as_its_feet_meet_it() {
    let t = StructureType::parse(Path::new("structure.ohls"), PYRAMID).unwrap();
    let table = LoadTable {
        rows: vec![row("wind", "top", [60e3, 10e3, 200e3])],
    };
    let cases = [CaseToRun {
        name: "wind".into(),
        strength: 1.0,
        self_weight: 0.0,
    }];
    let input = RunInput {
        structure: &t,
        text: PYRAMID,
        dir: None,
        sections: &SectionLibrary::default(),
        table: &table,
        recipes: &[],
        cases: &cases,
        extension: None,
        bolts: None,
        feet: None,
        legs: None,
    };
    let feet = ["bl", "br", "ar", "al"].map(str::to_owned);
    let of = JointOptions::default();
    let m = feet_moved(&input, &feet, of, &default_budget()).unwrap();
    assert_eq!((m.members.join(" "), m.loads.len()), ("1 2 3 4".into(), 24));
    let long = 24.0_f64.sqrt();
    let u = [[2.0, 2.0], [-2.0, 2.0], [-2.0, -2.0], [2.0, -2.0]]
        .map(|[x, y]| [x, y, 4.0].map(|v| v / long));
    let sign = [1.0, -1.0, 1.0, -1.0];
    for foot in 0..4 {
        for dof in 0..6 {
            let d = if dof < 3 { u[foot][dof] } else { 0.0 };
            for leg in 0..4 {
                let n = 0.0 - sign[foot] * d * E * AREA / (4.0 * long);
                let (axial, on) = (m.axial[6 * foot + dof][leg], m.loads[6 * foot + dof][leg]);
                assert!((axial - sign[leg] * n).abs() < 1e-6 * E * AREA, "{axial}");
                // (A leg pulled pulls its foot towards the top.)
                for i in 0..3 {
                    assert!((on[i] - sign[leg] * n * u[leg][i]).abs() < 1e-6 * E * AREA);
                }
            }
        }
    }
    let settled = |begins: Option<Vec<[f64; 6]>>| {
        let ground = Springs(1e-8, begins);
        let run = analyse_structure_on(
            &input,
            &Under {
                feet: &feet,
                under: &[Some(&ground)],
            },
            &default_budget(),
            of,
        )
        .unwrap();
        run.cases[0].fe.clone().unwrap().unwrap().settled.unwrap()
    };
    let plain = settled(None);
    let there: Vec<[f64; 6]> = plain.feet.iter().map(|f| f.map(|v| v / 1e-8)).collect();
    let near = settled(Some(there));
    let off = settled(Some(vec![[1e5, -3e5, 2e5, 0.0, 0.0, 0.0]; 4]));
    assert!(near.rounds < plain.rounds || plain.rounds == 1, "{near:?}");
    for (a, b) in [&near, &off]
        .iter()
        .flat_map(|s| s.feet.iter().zip(&plain.feet))
    {
        for (a, b) in a.iter().zip(b) {
            assert!((a - b).abs() < 2e-5, "{a} {b}");
        }
    }
}

/// One foot settled by 20 mm: the legs strained as they have to be; both
/// solves stay, and what has to be said is.
#[test]
fn a_foot_that_has_settled() {
    let slip =
        moved("[movements]\n[[movements.feet]]\njoint = \"br\"\ntranslation = [0, 0, -0.02]\n");
    let (l, _) = solve(PYRAMID, Some(wind()), Some(&slip), None).unwrap();
    let solves: Vec<&str> = l.cases.iter().map(|c| c.solve.as_str()).collect();
    assert_eq!(solves, ["on its moved feet", "without the foot movements"]);
    let at = |f: &str| l.feet.iter().position(|g| g.id == f).unwrap();
    let mut d = [[0.0; 3]; 4];
    d[at("br")][2] = -0.02;
    assert!(gap(&l, &l.cases[0], &d).abs() < 1e-9);
    assert!(gap(&l, &l.cases[1], &[[0.0; 3]; 4]).abs() < 1e-9);
    // The settled foot is let off, its neighbours take more.
    let push = |c: usize, f: &str| -l.cases[c].feet[at(f)].force[2];
    assert!(push(0, "br") < push(1, "br") - 1e5 && push(0, "bl") > push(1, "bl") + 1e5);
    let said = l.notes.join("\n");
    for s in [RESISTANCE_LEFT, CREEP, WIRES] {
        assert!(said.contains(s), "{s}");
    }
}

#[test]
fn what_the_movements_are_counted_from() {
    let feet = "[movements]\n[[movements.feet]]\njoint = \"br\"\ntranslation = [0, 0, -0.02]\n";
    let fitted = moved(&format!("since = \"bolting\"\n{feet}"));
    assert_eq!(fitted.of_the_steel(), None);
    let (l, _) = solve(PYRAMID, Some(wind()), Some(&fitted), None).unwrap();
    let (none, _) = solve(PYRAMID, Some(wind()), None, None).unwrap();
    assert_eq!(l.cases, none.cases);
    assert!(l.notes.iter().any(|n| n.contains("was fitted to them")));
    let later = moved(&format!("since = \"first_survey\"\n{feet}"));
    let (l, _) = solve(PYRAMID, Some(wind()), Some(&later), None).unwrap();
    let said = |t: &str| l.notes.iter().any(|n| n.starts_with(t));
    assert!(said(
        "NOT ON THE SAFE SIDE: the feet's movements are counted from a first survey"
    ));
}

/// Measured on the concrete 0.5 m under the steel, the foundation tilted by
/// 1° to the right: the steel has moved by 0.5 m · tan 1° more to the right.
#[test]
fn measured_on_the_concrete() {
    let m = moved(
        "[movements]\n[[movements.feet]]\njoint = \"a\"\ntranslation = [0.01, 0, 0]\n\
         tilt_deg = [1.0, 0.0]\n[[measured_at]]\njoint = \"a\"\npoint = [0, 0, -0.5]\n",
    );
    let steel = m.of_the_steel().unwrap();
    let t = steel.feet[0].translation;
    assert!(
        (t[0] - 0.01 - 0.5 * 1.0_f64.to_radians()).abs() < 1e-9,
        "{t:?}"
    );
    // And back into a file and out again.
    assert_eq!(FootMovements::parse(&m.to_toml().unwrap()).unwrap(), m);
}

#[test]
fn what_cannot_be_measured_is_refused_at_its_key() {
    let at = |text: &str| -> Vec<String> {
        let head = "format = \"ohl-foot-movements\"\nversion = 1\n";
        let m: FootMovements = toml::from_str(&format!("{head}{text}")).unwrap();
        assert!(FootMovements::parse(&format!("{head}{text}")).is_err());
        m.problems().into_iter().map(|p| p.at).collect()
    };
    assert_eq!(at("[movements]\n"), ["movements.feet"]);
    let twice =
        "[movements]\n[[movements.feet]]\njoint = \"a\"\n[[movements.feet]]\njoint = \"a\"\n";
    assert_eq!(at(twice), ["movements.feet.1.joint"]);
    let other = "[movements]\n[[movements.feet]]\njoint = \"all\"\n[[measured_at]]\n\
                 joint = \"b\"\npoint = [0, 0, 0]\n[[measured_at]]\njoint = \"all\"\n\
                 point = [0, 0, 0]\n";
    assert_eq!(at(other), ["measured_at.0.joint", "measured_at.1.joint"]);
    // A foot the structure does not have is no foot that did not move.
    let slip =
        moved("[movements]\n[[movements.feet]]\njoint = \"x\"\ntranslation = [0, 0, -0.02]\n");
    for on in [None, Some(&Site::pads())] {
        let e = solve(PYRAMID, Some(wind()), Some(&slip), on).unwrap_err();
        assert!(e.contains("foot x, which is not there"), "{e}");
    }
}

/// A pole leaning as measured gets the loads leaning and upright (its load
/// at the top at a lever of 10 m · tan 1°).
#[test]
fn a_pole_that_was_measured_to_lean() {
    let slip = moved("[movements]\n[[movements.feet]]\njoint = \"base\"\ntilt_deg = [1.0, 0.0]\n");
    let (l, _) = solve(POLE, None, Some(&slip), None).unwrap();
    let my = |k: usize| l.cases[k].feet[0].moment[1];
    let solves: Vec<&str> = l.cases.iter().map(|c| c.solve.as_str()).collect();
    assert_eq!(solves, ["on its moved feet", "without the foot movements"]);
    let more = my(0) - my(1);
    let lever = 20e3 * 10.0 * 1.0_f64.to_radians();
    assert!(
        more > 0.95 * lever && more < 1.2 * lever,
        "{more} against {lever}"
    );
}

/// The pole leans, its weight acts at a lever, it leans more, until both
/// agree; the ground answers the loads found with the lean found.
#[test]
fn a_pole_and_its_ground_settle() {
    let site = Site::new(
        &example("pole-in-ground.ohlfo").replace("3.4 m", "2.4 m"),
        &example("gravel.ohlgr"),
    );
    let (l, on) = solve(POLE, None, None, Some(&site)).unwrap();
    let on = on.unwrap();
    assert_eq!((on.states.len(), l.cases.len()), (1, 2), "{:?}", l.failed);
    let lean = on.moved[0].feet[0][4];
    let more = l.cases[1].feet[0].moment[1] - l.cases[0].feet[0].moment[1];
    let lever = 20e3 * 10.0 * lean;
    assert!(
        lean > 1e-3 && more > 0.95 * lever && more < 1.2 * lever,
        "{lean} {more} {lever}"
    );
    let again =
        ohl_foundation_calc::giving::with_law(&site.foundation, &site.ground, &l.feet, |law| {
            law.moves(&State::of(&[true]), &l.cases[1].feet, None)
                .unwrap()
                .feet[0][4]
        });
    assert!((again.unwrap() - lean).abs() < 2e-3 * lean);
    assert!(l.notes.iter().any(|n| n.contains("largest tilt")));
}

/// A slip and giving feet: the whole of it added, less what the ground gave
/// on the day of the survey, and without; the first two strain the legs by
/// what lies between them.
#[test]
fn moved_feet_that_give_besides() {
    let site = Site::pads();
    let feet = "[movements]\n[[movements.feet]]\njoint = \"br\"\ntranslation = [0, 0, -0.02]\n";
    let named = moved(&format!("surveyed_under = \"calm\"\n{feet}"));
    let mut rows = wind();
    rows.push(row("calm", "top", [0.0, 0.0, 200e3]));
    let (l, on) = solve(PYRAMID, Some(rows.clone()), Some(&named), Some(&site)).unwrap();
    let on = on.unwrap();
    assert_eq!(on.states.len(), 3 * 16);
    assert_eq!(
        (l.cases.len(), l.failed.len()),
        (2 * (2 + 3 * 16), 0),
        "{:?}",
        l.failed
    );
    // The survey: all feet pressed alike by 50 kN, so its movement is one
    // body's where the ground is one, and only a mixed state strains.
    let of = |solve: &str| {
        (l.cases.iter())
            .find(|c| c.case == "wind" && c.solve == solve)
            .unwrap()
    };
    let all = of("on giving feet, all soft, moved as measured and giving besides");
    let less = of("on giving feet, all soft, moved as measured, less what they gave on that day");
    let none = of("on giving feet, all soft, without the measured movements");
    let diff = |a: &CaseLoads, b: &CaseLoads| {
        (a.feet.iter().zip(&b.feet))
            .map(|(a, b)| (a.force[2] - b.force[2]).abs())
            .fold(0.0, f64::max)
    };
    assert!(
        diff(all, less) < 0.02 * diff(all, none),
        "{} {}",
        diff(all, less),
        diff(all, none)
    );
    let mixed = |s: &str| of(&format!("on giving feet, soft: br, {s}"));
    let (a, b) = (
        mixed("moved as measured and giving besides"),
        mixed("moved as measured, less what they gave on that day"),
    );
    assert!(diff(a, b) > 1e3, "{}", diff(a, b));
    // Without its own weight and without a case named nobody knows.
    let (l, on) = solve(PYRAMID, Some(rows.clone()), Some(&moved(feet)), Some(&site)).unwrap();
    assert_eq!(on.unwrap().states.len(), 2 * 16);
    assert!(l.notes.iter().any(|n| n.contains("those are not known")));
    let wrong = moved(&format!("surveyed_under = \"storm\"\n{feet}"));
    let e = solve(PYRAMID, Some(rows), Some(&wrong), Some(&site)).unwrap_err();
    assert!(e.contains("\"storm\""), "{e}");
}

/// Where no load case has a result on giving feet, no word that nothing
/// changes: nothing is known.
#[test]
fn without_a_result_nothing_is_said_to_change() {
    let gives = |h: f64| {
        let rows = vec![row("wind", "top", [h, 0.0, 100e3])];
        let (l, on) = solve(PYRAMID, Some(rows), None, Some(&Site::pads())).unwrap();
        let on = on.unwrap();
        assert_eq!(on.asked, 16);
        (on, l)
    };
    // (Said once for all states.)
    let (none, l) = gives(5e6);
    assert_eq!((none.without, none.fails.len(), l.failed.len()), (16, 1, 1));
    assert!(
        l.failed[0]
            .why
            .starts_with("fails under this load case: by statics alone")
    );
    let said = none.lines().join("\n");
    assert!(said.contains("no load case has a result on giving feet"));
    assert!(!said.contains("used more") && !said.contains("largest change"));
    assert!(gives(10e3).0.lines().iter().all(|l| !l.contains("NOT ON")));
}

/// Pulled by more than one foot holds, by less than they do together: the
/// foot goes on moving, the others take the rest, the state is said, and
/// the solve is beside those the foundation is checked with.
#[test]
fn a_foot_at_its_resistance() {
    let site = Site::pads();
    // Growing until some foot gets there and every state has an answer.
    let (l, on) = ((4..40).map(|k| f64::from(k) * 25e3))
        .find_map(|h| {
            let rows = vec![row("wind", "top", [h, 0.3 * h, 100e3])];
            let (l, on) = solve(PYRAMID, Some(rows), None, Some(&site)).unwrap();
            let on = on.unwrap();
            (!on.limits.is_empty()).then_some((l, on))
        })
        .expect("a foot at its resistance");
    let all = on.at_limits();
    assert_eq!(all.len(), 1);
    let c = &all[0];
    let share = c.share.expect("found");
    assert!(share > 0.5 && share < 1.0 && c.until > 1.0, "{c:?}");
    assert!(c.states >= 1 && c.on > 0.0 && c.way == Way::Pulled, "{c:?}");
    let words = c.words(16);
    assert!(words.contains(short_state(c.state)), "{words}");
    // Not among the loads the foundation is judged by, and said beside them.
    for a in &on.limits {
        assert!(
            l.cases
                .iter()
                .all(|c| (&c.case, &c.solve) != (&a.case, &a.state))
        );
    }
    let said = (l.failed.iter())
        .find(|f| f.case == "wind (on giving feet)")
        .unwrap();
    assert!(
        said.why.contains("foundation is not judged by them"),
        "{}",
        said.why
    );
    assert!(
        on.limits_in_words()[0].starts_with("wind: foot "),
        "{:?}",
        on.limits_in_words()
    );
    // The members know these solves.
    assert!(on.moved.iter().any(|m| m.state.ends_with("bases sliding")));
    assert!(
        on.moved
            .iter()
            .any(|m| m.state.ends_with("bases held sideways"))
    );
    // And what is inside the concrete does: the leg pulls with all the
    // ground holds there.
    assert_eq!(
        on.at_limit.iter().filter(|c| c.case == "wind").count(),
        on.at_limit.len()
    );
    let full = on.limits.iter().find(|a| a.way == Way::Pulled).unwrap();
    let at = l.feet.iter().position(|f| f.id == full.foot).unwrap();
    let words = format!("foot {} at its resistance", full.foot);
    let there = (on.at_limit.iter())
        .find(|c| c.solve.contains(&full.state) && c.solve.contains(&words))
        .unwrap();
    assert!(
        (there.feet[at].uplift() / full.load - 1.0).abs() < 1e-3,
        "{there:?}"
    );
    let inside = example("pad-with-stub.ohlfo");
    let foundation = FoundationType::parse(&inside).unwrap();
    let input = Input {
        foundation: &foundation,
        ground: &site.ground,
        loads: &l,
        rotation_limit: None,
        software: "test",
    };
    let mut r = calculate(&input).unwrap();
    within::add(&mut r, &input, &Profiles::default(), &on.at_limit);
    let m = (r.inside[at].methods.iter())
        .find(|m| m.id == CHIMNEY)
        .unwrap();
    assert_eq!(m.cases.len(), l.cases.len() + on.at_limit.len());
    let first = |k: usize| m.cases[k].values[0].value;
    let most = m.governing.unwrap();
    assert!((0..m.cases.len()).all(|k| first(k) <= first(most)));
    // (All its cases have the chimney pulled by their own loads.)
    let n = l.cases.len() + on.at_limit.iter().position(|c| c == there).unwrap();
    assert_eq!(m.cases[n].title, there.title());
    assert!(first(n) > 0.0);
}

/// The same on ground that falls to one side: a foot gets there under no more
/// load than on level ground, the feet still take the whole load together, and
/// each that is pressed moves as on level ground with the push of the ground
/// uphill, by hand, put on it beside its leg's load. (The bases alone: what
/// the ground beside holds is less on a slope.)
#[test]
fn a_foot_at_its_resistance_on_a_slope() {
    // (Its legs steep, so that they hardly spread the feet.)
    let steep = PYRAMID.replace("[0, 0, 4]", "[0, 0, 12]");
    let first = |site: &Site| {
        ((4..80).map(|k| f64::from(k) * 5e3))
            .find_map(|h| {
                let rows = vec![row("wind", "top", [h, 0.3 * h, 100e3])];
                let (l, on) = solve(&steep, Some(rows), None, Some(site)).unwrap();
                let on = on.unwrap();
                (!on.limits.is_empty()).then_some((h, l, on))
            })
            .expect("a foot at its resistance")
    };
    let level = Site::pads();
    let (flat, _, on_level) = first(&level);
    // On the 2.8 × 2.8 m of a footing 2.5 m deep: 0.3 m of topsoil without a
    // friction angle, gravel below; and how high above the underside.
    let [sin, tan] = [f64::sin, f64::tan].map(|f| f(6f64.to_radians()));
    let k = |phi: f64| (1.0 - phi.to_radians().sin()) * (1.0 + sin);
    let [top, rest] = [k(0.0) * 16e3 * 0.3, k(33.0) * 19e3 * 2.2].map(|f| 2.8 * 2.8 * tan * f);
    let push = top + rest;
    let above = (top * 2.35 + rest * 1.1) / push;
    let bases_alone =
        GroundProfile::parse(&example("gravel.ohlgr").replace("subgrade_at_2m", "# ")).unwrap();
    for (way, sign) in [("90", 1.0), ("270", -1.0)] {
        let slope = format!("slope = \"6 deg\"\nslope_direction = \"{way} deg\"");
        let ground = example("gravel.ohlgr").replace("slope = \"0 deg\"", &slope);
        let site = Site::new(&example("pad-footing.ohlfo"), &ground);
        let (h, l, on) = first(&site);
        assert!(h <= flat, "{way}: {h} {flat}");
        let full = &on.limits[0];
        assert_eq!(full.way, Way::Pulled);
        assert!(full.load <= on_level.limits[0].load * (1.0 + 1e-9));
        let c = (on.at_limit.iter())
            .find(|c| c.solve == format!("{}, foot {} at its resistance", full.state, full.foot))
            .unwrap();
        let sum = [0, 1, 2].map(|i| c.feet.iter().map(|f| f.force[i]).sum::<f64>());
        for (s, of) in sum.into_iter().zip([h, 0.3 * h, -100e3]) {
            assert!((s - of).abs() < 1.0, "{sum:?}");
        }
        let soft: Vec<bool> = (l.feet.iter())
            .map(|f| full.state.contains(&f.id))
            .collect();
        // Downhill, 4 m away, the feet stand higher above the ground.
        let up = |k: usize| {
            let downhill = l.feet[k].position[0] * sign > 0.0;
            if downhill { 4.0 * tan } else { 0.0 }
        };
        // (A pulled foot is left out: pressed a little instead.)
        let both: Vec<FootLoad> = (c.feet.iter().enumerate())
            .map(|(k, f)| {
                let mut f = *f;
                if f.force[2] > 0.0 {
                    f.force = [0.0, 0.0, -100e3];
                }
                f.moment[0] -= up(k) * f.force[1];
                f.moment[1] += up(k) * f.force[0];
                // (Below the foot, 0.3 m above the ground.)
                f.force[0] += sign * push;
                f.moment[1] -= sign * push * (2.8 - above);
                f
            })
            .collect();
        let state = State::of(&soft);
        // (A pulled foot is left out: pressed a little instead.)
        let both: Vec<FootLoad> = (both.into_iter())
            .map(|mut f| {
                if f.force[2] > 0.0 {
                    f = FootLoad::default();
                    f.force[2] = -100e3;
                }
                f
            })
            .collect();
        let hand = with_law(&level.foundation, &bases_alone, &l.feet, |law| {
            law.moves(&state, &both, Some(Sideways::AsBefore)).unwrap()
        })
        .unwrap();
        let moved = (on.moved.iter()).find(|m| m.state == full.state).unwrap();
        let mut held = 0;
        for (k, f) in l.feet.iter().enumerate().filter(|(_, f)| f.id != full.foot) {
            if c.feet[k].force[2] > 0.0 {
                continue;
            }
            held += 1;
            let mut by_hand = hand.feet[k];
            by_hand[0] += up(k) * by_hand[4];
            by_hand[1] -= up(k) * by_hand[3];
            for (a, b) in moved.feet[k].iter().zip(by_hand) {
                assert!(
                    (a - b).abs() <= 1e-3 * b.abs() + 1e-7,
                    "{way}, {}: {:?} {by_hand:?}",
                    f.id,
                    moved.feet[k]
                );
            }
        }
        assert_eq!(held, 2);
    }
}

/// The example's pole set too shallow overturns in its ground: no result, and what can be done.
#[test]
fn a_pole_its_ground_does_not_hold() {
    let site = Site::new(
        &example("pole-in-ground.ohlfo").replace("3.4 m", "2.4 m"),
        &example("gravel.ohlgr"),
    );
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/tutorial-structures");
    let text = std::fs::read_to_string(dir.join("tutorial-pole.ohls")).unwrap();
    let lib = SectionLibrary::load(&dir.join("Sections")).unwrap();
    let (l, on) = solve_with(&lib, &text, None, None, Some(&site)).unwrap();
    let on = on.unwrap();
    assert!(
        !on.fails.is_empty() && on.fails.len() == l.failed.len(),
        "{:?}",
        l.failed
    );
    let why = &on.fails[0].why;
    for s in [
        "fails under this load case, already with the structure upright",
        "the ground does not hold the foundation",
        "What can be done: set it deeper or wider",
    ] {
        assert!(why.contains(s), "{why}");
    }
    assert!(on.nothing());
}

/// Pulled on fixed feet, pressed on giving ones, and nothing left by its
/// check: said with its name, both forces, the state and the reason.
#[test]
fn a_bar_that_turns_from_pulled_to_pressed() {
    let mut m = MemberChange {
        member: "H1".into(),
        rigid: 0.14,
        giving: f64::INFINITY,
        case: "wind".into(),
        state: "on giving feet, soft: a, b".into(),
        force: Some([5e3, -9.5e3]),
        governs: "compression 9.5 kN of 12.0 kN [limit exceeded: KL/r 266 above 200 (bracing, \
                  clause 1) \u{2014} not allowed by the code, whatever its usage] [assumed: x]"
            .into(),
    };
    assert_eq!(
        m.why().unwrap(),
        "H1 is pulled with 5.0 kN on feet that do not move and pressed with 9.5 kN on giving \
         ones (wind, soft: a, b). Its check does not allow that, however small the force: KL/r \
         266 above 200 (bracing, clause 1). (By strength alone: compression 9.5 kN of 12.0 kN.) \
         What can be done: a stockier section, or a point more that holds it between its ends"
    );
    assert_eq!(MemberChange::percent(m.giving), "not allowed");
    m.giving = 0.5;
    m.governs = "compression 9.5 kN of 19.0 kN (KL/r 150) [assumed: x]".into();
    let why = m.why().unwrap();
    assert!(why.ends_with("its check: compression 9.5 kN of 19.0 kN (KL/r 150)"));
    m.force = Some([5e3, 9e3]);
    assert_eq!(m.why(), None);
}

/// A foundation that has slipped, with the strength it has left, from its
/// files to the check: never better than with all of its strength, and what
/// was not on the safe side is no longer said.
#[test]
fn a_slipped_foundation_with_less_strength() {
    let Some(dir) = folder("slipped") else { return };
    let norm = Norm::find(&format!("{NAME}/example-apart"), &dir).unwrap();
    let head = "origin = ";
    let text = example("gravel.ohlgr");
    let at = text.find(head).unwrap();
    let less = format!(
        "{}strength_left = {{ value = 0.6, origin = \"test\", source = \"pulled again\" }}\n{}",
        &text[..at],
        &text[at..]
    );
    let slip =
        moved("[movements]\n[[movements.feet]]\njoint = \"br\"\ntranslation = [0, 0, -0.02]\n");
    let judged = |ground: &str, give: bool| {
        let site = Site::new(&example("pad-footing.ohlfo"), ground);
        let rows = vec![row("wind", "top", [100e3, 0.0, 100e3])];
        let on = give.then_some(&site);
        let (mut loads, on) = solve(&heavy(), Some(rows), Some(&slip), on).unwrap();
        strength_known(&mut loads, &site.ground);
        for c in &mut loads.cases {
            c.clause = "E 6".into();
        }
        let input = Input {
            foundation: &site.foundation,
            ground: &site.ground,
            loads: &loads,
            rotation_limit: None,
            software: "test",
        };
        let r = calculate(&input).unwrap();
        (judged_by(&norm, &input, None, None), r.notes, on)
    };
    for give in [false, true] {
        let (whole, said, _) = judged(&text, give);
        assert!(said.iter().any(|n| n == RESISTANCE_LEFT));
        let (weak, said, on) = judged(&less, give);
        assert!(!said.iter().any(|n| n == RESISTANCE_LEFT));
        let left = said
            .iter()
            .find(|n| n.starts_with("the ground has slipped"));
        assert!(left.unwrap().contains("60 %") && left.unwrap().contains("pulled again"));
        assert_eq!(on.is_some(), give);
        let mut lower = false;
        for v in &whole.verdicts {
            let same = |w: &&ohl_foundation_link::check::Judged| {
                (&w.clause, &w.place, &w.title) == (&v.clause, &v.place, &v.title)
            };
            let worst = |c: &ohl_foundation_link::check::Checked| {
                (c.verdicts.iter().filter(same))
                    .filter_map(|w| w.usage)
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let (a, b) = (worst(&whole), worst(&weak));
            assert!(b >= a - 1e-9, "{give}: {} {a} {b}", v.clause);
            lower |= b > 1.05 * a;
        }
        assert!(lower, "{give}: nothing changed");
    }
}

/// The pyramid with the weight of its legs.
fn heavy() -> String {
    (PYRAMID.replace("self_weight = false", "self_weight = true"))
        .replace("yield = ", "density = \"7850 kg/m3\"\nyield = ")
}

/// Pulled out on feet that do not move, or only on giving ones: neither can
/// pass because the feet give.
#[test]
fn a_foundation_that_fails_never_passes_by_giving() {
    let Some(dir) = folder("giving") else { return };
    let norm = Norm::find(&format!("{NAME}/example-apart"), &dir).unwrap();
    let site = Site::pads();
    let judged = |rows: &[LoadRow], give: bool| {
        let on = give.then_some(&site);
        let (mut loads, _) = solve(&heavy(), Some(rows.to_vec()), None, on).unwrap();
        // (What the invented rules ask for: a load case of theirs.)
        for c in &mut loads.cases {
            c.clause = "E 6".into();
        }
        let input = Input {
            foundation: &site.foundation,
            ground: &site.ground,
            loads: &loads,
            rotation_limit: None,
            software: "test",
        };
        let c = judged_by(&norm, &input, None, None);
        (c, loads)
    };
    // Far beyond: every state fails or has no answer.
    let strong = [row("storm", "top", [900e3, 0.0, 0.0])];
    let ((firm, _), (give, l)) = (judged(&strong, false), judged(&strong, true));
    assert_eq!(
        (firm.outcome, give.outcome),
        (Outcome::NotKept, Outcome::NotKept)
    );
    assert!(!l.failed.is_empty() && l.cases[0].solve.is_empty());
    let kept = |c: &ohl_foundation_link::check::Checked| -> Vec<(String, String)> {
        (c.verdicts.iter())
            .filter(|v| v.kept == Some(false))
            .map(|v| (v.clause.clone(), v.place.clone()))
            .collect()
    };
    for v in kept(&firm) {
        assert!(kept(&give).contains(&v), "{v:?} is kept on giving feet");
    }
    // Every load from a little to too much: with the feet giving the outcome
    // is never better, and no usage smaller.
    let rank = |o: Outcome| match o {
        Outcome::Kept => 0,
        Outcome::NotJudged => 1,
        Outcome::NotKept => 2,
    };
    for h in [50e3, 150e3, 250e3, 350e3] {
        let rows = [row("wind", "top", [h, 0.0, 100e3])];
        let ((firm, _), (give, l)) = (judged(&rows, false), judged(&rows, true));
        assert!(rank(give.outcome) >= rank(firm.outcome), "{h}");
        assert!(give.outcome != Outcome::Kept || l.failed.is_empty(), "{h}");
        for v in &firm.verdicts {
            let same = |w: &&ohl_foundation_link::check::Judged| {
                (&w.clause, &w.place, &w.title) == (&v.clause, &v.place, &v.title)
            };
            let worst = (give.verdicts.iter().filter(same))
                .filter_map(|w| w.usage)
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                v.usage.is_none_or(|u| worst >= u - 1e-9),
                "{h}: {} {worst}",
                v.clause
            );
        }
    }
}

/// On a slab the pylon leans as a whole: no leg is strained, so the feet
/// share the loads as on feet that do not move, and the slab's tilt is given
/// back.
#[test]
fn a_structure_on_a_slab_is_not_strained() {
    let text = example("pad-footing.ohlfo").replace("[footing", "[slab");
    let mut site = Site::new(&text, &example("gravel.ohlgr"));
    let slab = site.foundation.slab.as_mut().unwrap();
    (slab.width, slab.length) = (Length::from_si(9.0), Length::from_si(9.0));
    let (l, on) = solve(PYRAMID, Some(wind()), None, Some(&site)).unwrap();
    let on = on.unwrap();
    assert_eq!((l.cases.len(), l.failed.len()), (2, 0), "{:?}", l.failed);
    assert_eq!(l.cases[1].solve, "on giving feet");
    assert!(on.moved[0].feet[0][4] > 1e-5);
    for (a, b) in l.cases[0].feet.iter().zip(&l.cases[1].feet) {
        for (a, b) in a.force.iter().zip(b.force) {
            assert!((a - b).abs() < 1e-3 * 200e3, "{a} {b}");
        }
    }
    let r = calculate(&Input {
        foundation: &site.foundation,
        ground: &site.ground,
        loads: &l,
        rotation_limit: None,
        software: "test",
    })
    .unwrap();
    assert!(
        !r.not_calculated
            .iter()
            .any(|t| t.contains("not given back"))
    );
    assert!(
        r.not_calculated
            .iter()
            .any(|t| t.contains("how the slab bends"))
    );
}
