// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structures on feet that give, against closed forms on invented beams,
//! frames and poles; and that nothing changes where no foot gives.

use std::path::Path;

use ohl_structure_link::giving::{Giving, GivingGround, Limits, Moved, NO_LIMITS};
use ohl_structure_link::{
    CaseResult, JointOptions, RunInput, StructureRun, analyse_structure, analyse_structure_on,
    cases_to_run,
};
use ohl_structure_loads::{At, LoadRow, LoadTable, Source};
use ohl_structures::{LibraryItem as _, StructureType};

/// A ground of springs: the movements are a matrix times the loads.
struct Springs {
    /// Per foot and direction the same of every foot, m/N and rad/(N·m).
    c: Vec<Vec<f64>>,
    apart: bool,
}

impl Springs {
    fn new(feet: usize) -> Self {
        Self {
            c: vec![vec![0.0; 6 * feet]; 6 * feet],
            apart: false,
        }
    }

    fn with(mut self, a: (usize, usize), b: (usize, usize), c: f64) -> Self {
        let (a, b) = (6 * a.0 + a.1, 6 * b.0 + b.1);
        (self.c[a][b], self.c[b][a]) = (c, c);
        self
    }
}

impl GivingGround for Springs {
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
        let on: Vec<f64> = loads.iter().flatten().copied().collect();
        let u: Vec<f64> = (self.c.iter())
            .map(|r| r.iter().zip(&on).map(|(c, f)| c * f).sum())
            .collect();
        Ok(Moved {
            feet: u.chunks(6).map(|u| u.try_into().unwrap()).collect(),
            beyond: None,
        })
    }

    fn apart(&self) -> bool {
        self.apart
    }
}

fn row(joint: &str, force: [f64; 3]) -> LoadRow {
    LoadRow {
        case: "c".into(),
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

fn on(
    text: &str,
    rows: Vec<LoadRow>,
    feet: &[&str],
    ground: Option<&dyn GivingGround>,
) -> Result<StructureRun, String> {
    let structure = StructureType::parse(Path::new("invented.ohls"), text).unwrap();
    let (sections, table) = (Default::default(), LoadTable { rows });
    let cases = cases_to_run(&table, &[], None);
    let input = RunInput {
        structure: &structure,
        text,
        dir: None,
        sections: &sections,
        table: &table,
        recipes: &[],
        cases: &cases,
        extension: None,
        bolts: None,
        feet: None,
        legs: None,
    };
    let feet: Vec<String> = feet.iter().map(|f| (*f).to_owned()).collect();
    let giving = Giving {
        feet: &feet,
        under: &vec![ground; cases.len()],
    };
    let budget = ohl_structures_fe::default_budget();
    if ground.is_none() {
        return analyse_structure(&input, &budget);
    }
    analyse_structure_on(&input, &giving, &budget, JointOptions::default())
}

fn members(run: StructureRun) -> Result<CaseResult, String> {
    run.cases.into_iter().next().unwrap().fe.unwrap()
}

fn beam(rows: Vec<LoadRow>, ground: Option<&dyn GivingGround>) -> CaseResult {
    members(on(&[HEAD, BEAM].concat(), rows, &["l", "m", "r"], ground).unwrap()).unwrap()
}

/// Up on the structure at a foot, N.
fn up(r: &CaseResult, foot: &str) -> f64 {
    r.reactions.iter().find(|x| x.joint == foot).unwrap().force[2]
}

const HEAD: &str = r#"id = "b"
name = "invented"
kind = "lattice"
[analysis]
nonlinear = false
self_weight = false
capacity = "simple"
[[material]]
id = "steel"
elasticity = "210 GPa"
yield = "235 MPa"
[[section]]
id = "s"
material = "steel"
area = "5000 mm2"
iy = "8000 cm4"
iz = "8000 cm4"
"#;

/// A beam over two spans of 4 m on three feet.
const BEAM: &str = r#"[[node]]
id = "l"
point = [-4, 0, 0]
support = ["x", "y", "z", "rx"]
[[node]]
id = "p"
point = [-2, 0, 0]
[[node]]
id = "m"
point = [0, 0, 0]
support = ["y", "z"]
[[node]]
id = "q"
point = [2, 0, 0]
[[node]]
id = "r"
point = [4, 0, 0]
support = ["y", "z"]
[[member]]
id = "1"
nodes = ["l", "p"]
section = "s"
kind = "frame"
[[member]]
id = "2"
nodes = ["p", "m"]
section = "s"
kind = "frame"
[[member]]
id = "3"
nodes = ["m", "q"]
section = "s"
kind = "frame"
[[member]]
id = "4"
nodes = ["q", "r"]
section = "s"
kind = "frame"
"#;

/// What the middle foot must sink against the outer two for 1 N less on it:
/// a³ / (6 E I).
const SINK: f64 = 64.0 / (6.0 * 210e9 * 8e-5);

fn middles() -> Vec<LoadRow> {
    vec![row("p", [0.0, 0.0, 50e3]), row("q", [0.0, 0.0, 50e3])]
}

/// The middle foot on a spring of compliance c takes R / (1 + 6 E I c / a³),
/// from a ground a thousand times stiffer than the beam to one a hundred
/// times softer; the outer feet the rest.
#[test]
fn a_beam_on_three_feet_the_middle_one_giving() {
    let rigid = up(&beam(middles(), None), "m");
    // 11/16 of each load goes to the middle.
    assert!((rigid - 2.0 * 11.0 / 16.0 * 50e3).abs() < 1.0, "{rigid}");
    for softer in [1e-3, 0.1, 1.0, 10.0, 100.0] {
        let ground = Springs::new(3).with((1, 2), (1, 2), softer * SINK);
        let r = beam(middles(), Some(&ground));
        let by_hand = rigid / (1.0 + softer);
        assert!((up(&r, "m") - by_hand).abs() < 1e-3 * 100e3, "{softer}");
        assert!((up(&r, "l") - (100e3 - by_hand) / 2.0).abs() < 1e-3 * 100e3);
        let s = r.settled.expect("settled");
        assert!((s.feet[1][2] + softer * SINK * by_hand).abs() < 2e-3 * softer * SINK * rigid);
        // The foot of the structure is where the ground is.
        let at = |id: &str| r.joints.iter().find(|j| j.id == id).unwrap().displacement[2];
        assert!((at("m") - s.feet[1][2]).abs() <= s.misfit[0] + 1e-12);
        assert!(s.rounds <= 3, "{softer}: {}", s.rounds);
    }
}

/// Every foot on the same ground, each load sinking the other feet too: the
/// middle takes R less what it sinks more than the outer two, by hand.
#[test]
fn feet_that_sink_each_other() {
    let rigid = up(&beam(middles(), None), "m");
    for soft in [0.1, 1.0, 30.0] {
        let own = soft * SINK;
        let (near, far) = (0.4 * own, 0.2 * own);
        let mut ground = Springs::new(3).with((0, 2), (2, 2), far);
        for foot in 0..3 {
            ground = ground.with((foot, 2), (foot, 2), own);
        }
        for outer in [0, 2] {
            ground = ground.with((outer, 2), (1, 2), near);
        }
        // m = R − s / SINK, s = own m + 2 near e − (own + far) e − near m,
        // e = (100 kN − m) / 2.
        let (a, b) = (own - near, 2.0 * near - own - far);
        let by_hand = (rigid - b * 50e3 / SINK) / (1.0 + (a - b / 2.0) / SINK);
        let r = beam(middles(), Some(&ground));
        assert!(
            (up(&r, "m") - by_hand).abs() < 2e-3 * 100e3,
            "{soft}: {} against {by_hand}, {} rounds",
            up(&r, "m"),
            r.settled.unwrap().rounds
        );
    }
}

/// Four feet on one stiff body: a table 4 m by 4 m, its frames 1 000 times
/// stiffer than the ground. Loaded at one corner.
#[test]
fn a_stiff_table_on_soft_feet() {
    let text = table_on_four_feet();
    let c = 1e-6;
    let mut ground = Springs::new(4);
    ground.apart = true;
    for foot in 0..4 {
        for dof in 0..3 {
            ground = ground.with((foot, dof), (foot, dof), c);
        }
    }
    let rows = vec![row("ta", [0.0, 0.0, 100e3])];
    let r = members(on(&text, rows, &["a", "b", "c", "d"], Some(&ground)).unwrap()).unwrap();
    // A stiff body on four equal springs, loaded over a corner: 3/4, 1/4,
    // −1/4, 1/4 of the load.
    for (foot, share) in [("a", 0.75), ("b", 0.25), ("c", -0.25), ("d", 0.25)] {
        assert!(
            (up(&r, foot) - share * 100e3).abs() < 1e3,
            "{foot}: {}",
            up(&r, foot)
        );
    }
}

/// The same springs under every foot of the table, each foot holding no more
/// than `most` pressed and `pull` pulled.
struct Flat {
    springs: Springs,
    /// Per foot the least and the most up on the ground, N.
    limits: [[f64; 2]; 4],
}

impl Flat {
    fn new(limits: [[f64; 2]; 4]) -> Self {
        let mut springs = Springs::new(4);
        springs.apart = true;
        for foot in 0..4 {
            for dof in 0..3 {
                springs = springs.with((foot, dof), (foot, dof), 1e-6);
            }
        }
        Self { springs, limits }
    }
}

impl GivingGround for Flat {
    fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
        self.springs.moves(loads)
    }

    fn holds(&self, _: &[[f64; 6]]) -> Result<Option<Vec<Limits>>, String> {
        let of = |z: &[f64; 2]| {
            let mut l = NO_LIMITS;
            l[2] = *z;
            l
        };
        Ok(Some(self.limits.iter().map(of).collect()))
    }

    fn apart(&self) -> bool {
        true
    }
}

const WIDE: [f64; 2] = [-1e9, 1e9];

fn table_on(ground: &Flat, rows: Vec<LoadRow>) -> Result<CaseResult, String> {
    members(
        on(
            &table_on_four_feet(),
            rows,
            &["a", "b", "c", "d"],
            Some(ground),
        )
        .unwrap(),
    )
}

/// The table loaded with P = 100 kN over its corner a, foot a holding 60 kN
/// pressed. It gets there at 60 / (3/4 · 100) = 0.80 of the load. Then the
/// sums over the four feet leave b = d = P − a, c = −(P − a): 60, 40, −40
/// and 40 kN, whatever the springs.
#[test]
fn a_pressed_foot_at_its_limit() {
    let mut limits = [WIDE; 4];
    limits[0][0] = -60e3;
    let load = |p: f64| vec![row("ta", [0.0, 0.0, p])];
    let r = table_on(&Flat::new(limits), load(100e3)).unwrap();
    for (foot, by_hand) in [("a", 60e3), ("b", 40e3), ("c", -40e3), ("d", 40e3)] {
        assert!(
            (up(&r, foot) - by_hand).abs() < 200.0,
            "{foot}: {}",
            up(&r, foot)
        );
    }
    let s = r.settled.expect("settled");
    assert_eq!(s.full.len(), 1);
    let (full, first) = (s.full[0], s.first.expect("found"));
    assert_eq!((full.foot, full.dof, first.foot, first.dof), (0, 2, 0, 2));
    assert!((full.load + 60e3).abs() < 1.0);
    assert!(
        first.share <= 0.8 + 1e-3 && first.share > 0.785,
        "{}",
        first.share
    );
    // The stiff body stays one: a stands where b, c and d put it, and has
    // gone on by what that is more than its spring gives, 1 mm/kN:
    // (40 + 40 + 40) − 60.
    assert!((s.feet[0][2] + 0.120).abs() < 2e-3, "{}", s.feet[0][2]);
    assert!((full.on - 0.060).abs() < 2e-3, "{}", full.on);
    // Settled below its limit nothing is changed by having one (on feet that
    // do not move the corner takes all 70 kN, so the rounds begin there).
    let (with, without) = (Flat::new(limits), Flat::new([WIDE; 4]));
    let [with, without] = [with, without].map(|g| table_on(&g, load(70e3)).unwrap());
    assert!(with.settled.as_ref().unwrap().full.is_empty());
    assert!((up(&with, "a") - up(&without, "a")).abs() < 1.0);
}

/// Pushed at its top, 2 m up, by 200 kN: M = 400 kN·m presses a and d with
/// M / 8 = 50 kN each and pulls b and c with as much. With b holding 20 kN
/// (at 0.40 of the load) the sums leave a = 20, c = −(M/4 − 20) = −80 and
/// d = 80 kN. With c holding 60 kN too nothing is left to hold the rest:
/// by statics up to 0.80 of the load.
#[test]
fn a_pulled_foot_at_its_limit() {
    let push = || {
        (["ta", "tb", "tc", "td"].iter())
            .map(|j| row(j, [50e3, 0.0, 0.0]))
            .collect::<Vec<_>>()
    };
    let mut limits = [WIDE; 4];
    limits[1][1] = 20e3;
    let r = table_on(&Flat::new(limits), push()).unwrap();
    for (foot, by_hand) in [("a", 20e3), ("b", -20e3), ("c", -80e3), ("d", 80e3)] {
        assert!(
            (up(&r, foot) - by_hand).abs() < 400.0,
            "{foot}: {}",
            up(&r, foot)
        );
    }
    let s = r.settled.unwrap();
    let first = s.first.unwrap();
    assert_eq!((first.foot, s.full.len()), (1, 1));
    assert!(
        first.share <= 0.4 + 2e-3 && first.share > 0.385,
        "{}",
        first.share
    );
    limits[2][1] = 60e3;
    let e = table_on(&Flat::new(limits), push()).unwrap_err();
    assert!(e.contains("no equilibrium found on giving feet"), "{e}");
}

fn table_on_four_feet() -> String {
    let mut text = HEAD
        .replace("5000 mm2", "500000 mm2")
        .replace("8000 cm4", "8000000 cm4");
    let corners = [
        ("a", [2, 2]),
        ("b", [-2, 2]),
        ("c", [-2, -2]),
        ("d", [2, -2]),
    ];
    for (id, [x, y]) in corners {
        text += &format!(
            "[[node]]\nid = \"{id}\"\npoint = [{x}, {y}, 0]\nsupport = \"pinned\"\n\
             [[node]]\nid = \"t{id}\"\npoint = [{x}, {y}, 2]\n\
             [[member]]\nid = \"leg {id}\"\nnodes = [\"{id}\", \"t{id}\"]\nsection = \"s\"\n\
             kind = \"frame\"\n"
        );
    }
    for (a, b) in [("a", "b"), ("b", "c"), ("c", "d"), ("d", "a")] {
        text += &format!(
            "[[member]]\nid = \"{a}{b}\"\nnodes = [\"t{a}\", \"t{b}\"]\nsection = \"s\"\n\
             kind = \"frame\"\n"
        );
    }
    text
}

/// The ground moved as a whole besides, by a centimetre or by metres: other
/// springs lead there, and the forces are the same.
#[test]
fn what_it_settles_at_does_not_depend_on_the_springs() {
    struct Sunk(Springs, f64);
    impl GivingGround for Sunk {
        fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
            // (Softer under more load, so that every round has other springs.)
            let mut m = self.0.moves(loads)?;
            for (f, l) in m.feet.iter_mut().zip(loads) {
                f[2] *= 1.0 + (l[2] / 50e3).abs();
                f[2] -= self.1;
            }
            Ok(m)
        }
    }
    let ground = || Springs::new(3).with((1, 2), (1, 2), SINK);
    let forces = |sunk: f64| {
        let r = beam(middles(), Some(&Sunk(ground(), sunk)));
        ["l", "m", "r"].map(|f| up(&r, f))
    };
    let first = forces(0.0);
    for sunk in [0.01, 3.0] {
        for (a, b) in first.iter().zip(forces(sunk)) {
            assert!((a - b).abs() < 2e-3 * 100e3, "{sunk}: {a} {b}");
        }
    }
}

/// Ground a million times stiffer than the beam: the rigid feet's forces.
#[test]
fn hard_ground_is_rigid_ground() {
    let rigid = beam(middles(), None);
    let ground = Springs::new(3).with((1, 2), (1, 2), 1e-6 * SINK);
    let r = beam(middles(), Some(&ground));
    for (a, b) in rigid.members.iter().zip(&r.members) {
        for k in 0..6 {
            let (a, b) = (a.end_forces[0][k], b.end_forces[0][k]);
            assert!((a - b).abs() < 1e-5 * 100e3, "{a} {b}");
        }
    }
}

/// Without a ground given nothing changes, bit for bit: the results are the
/// core's own of the same model and loads, and a run told that no foot gives
/// is the run that was never told.
#[test]
fn nothing_given_nothing_changed() {
    let text = table_on_four_feet().replace("nonlinear = false", "nonlinear = true");
    let rows = || vec![row("ta", [7e3, -3e3, 100e3]), row("tc", [0.0, 5e3, 20e3])];
    let plain = on(&text, rows(), &["a", "b", "c", "d"], None).unwrap();
    let model = ohl_structures_fe::Model::from_structure_type_with(&text, &Default::default())
        .expect("a model");
    let node = |id: &str| model.nodes.iter().position(|n| n.id == id).unwrap();
    let loads = ohl_structures_fe::Loads {
        nodal: rows()
            .iter()
            .map(|r| ohl_structures_fe::NodalLoad {
                node: node(&r.label),
                force: [r.force[0], r.force[1], -r.force[2]],
                moment: [0.0; 3],
            })
            .collect(),
        ..Default::default()
    };
    let budget = ohl_structures_fe::default_budget();
    let (core, _) = ohl_structures_fe::analyse(&model, &loads, 1.0, &budget).unwrap();
    let r = members(plain.clone()).unwrap();
    assert_eq!(r.settled, None);
    for (m, c) in r.members.iter().zip(&core.members) {
        assert_eq!(m.axial.to_bits(), c.axial.to_bits());
    }
    for (a, b) in r.reactions.iter().zip(&core.reactions) {
        assert_eq!(a.force.map(f64::to_bits), b.force.map(f64::to_bits));
        assert_eq!(a.moment.map(f64::to_bits), b.moment.map(f64::to_bits));
    }
    for (a, b) in r.joints.iter().zip(&core.displacements) {
        assert_eq!(a.displacement[2].to_bits(), b[2].to_bits());
    }
    // Told that no case has a ground that gives.
    let structure = StructureType::parse(Path::new("invented.ohls"), &text).unwrap();
    let (sections, table) = (Default::default(), LoadTable { rows: rows() });
    let cases = cases_to_run(&table, &[], None);
    let told = analyse_structure_on(
        &RunInput {
            structure: &structure,
            text: &text,
            dir: None,
            sections: &sections,
            table: &table,
            recipes: &[],
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        &Giving {
            feet: &[],
            under: &[None],
        },
        &budget,
        JointOptions::default(),
    )
    .unwrap();
    let same = |run: StructureRun| {
        let mut r = members(run).unwrap();
        r.took = Default::default();
        format!("{r:?}")
    };
    assert_eq!(same(told), same(plain));
}

/// A foot loaded beyond what the ground's law holds for has no result, and
/// says why; so has a foot nobody gave a foundation.
#[test]
fn no_result_beyond_the_law() {
    struct UpTo(f64);
    impl GivingGround for UpTo {
        fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
            let down = -loads[1][2];
            let mut feet = vec![[0.0; 6]; 3];
            feet[1][2] = -SINK * down;
            Ok(Moved {
                feet,
                beyond: (down > self.0).then(|| "more than it carries".to_owned()),
            })
        }
    }
    let run = |ground: &dyn GivingGround, feet: &[&str]| {
        members(on(&[HEAD, BEAM].concat(), middles(), feet, Some(ground)).unwrap())
    };
    let feet = ["l", "m", "r"];
    // (Rigid 68.75 kN, on the spring 34.4 kN.) The rounds may pass beyond.
    assert!(run(&UpTo(40e3), &feet).is_ok());
    assert_eq!(run(&UpTo(30e3), &feet).unwrap_err(), "more than it carries");
    let e = run(&Springs::new(2), &["l", "m"]).unwrap_err();
    assert!(
        e.contains("joint r is a support without a foundation"),
        "{e}"
    );
}

/// A foot that lifts softer than it sinks: settled on the branch its load is
/// on, whichever it began on.
#[test]
fn a_foot_softer_when_pulled() {
    struct Lifts;
    impl GivingGround for Lifts {
        fn moves(&self, loads: &[[f64; 6]]) -> Result<Moved, String> {
            let mut feet = vec![[0.0; 6]; 3];
            let f = loads[1][2];
            feet[1][2] = SINK * f * if f > 0.0 { 20.0 } else { 0.05 };
            Ok(Moved { feet, beyond: None })
        }
    }
    for (load, times) in [(50e3, 0.05), (-50e3, 20.0)] {
        let rows = || vec![row("p", [0.0, 0.0, load]), row("q", [0.0, 0.0, load])];
        let rigid = up(&beam(rows(), None), "m");
        let r = beam(rows(), Some(&Lifts));
        assert!((up(&r, "m") - rigid / (1.0 + times)).abs() < 2e-3 * 100e3);
    }
}

/// A pole of 10 m, a thousand times stiffer than its ground: with the side
/// load F and the weight P at its top its foot carries F H / (1 − P H / K),
/// and where P H reaches K there is no equilibrium.
#[test]
fn a_stiff_pole_leans_in_its_ground() {
    let text = r#"id = "t"
name = "invented"
kind = "pole"
foot = 0
[pole]
material = "steel"
wall = "20 mm"
yield = "355 MPa"
elasticity = "21000 GPa"
density = 0.001
drag = 1.3
[[pole.outline]]
z = 0
diameter = "500 mm"
[[pole.outline]]
z = "10 m"
diameter = "500 mm"
[[point]]
label = "top"
point = [0, 0, 10]
"#;
    let load = |down: f64| {
        let mut r = row("top", [10e3, 4e3, down]);
        r.at = At::Point;
        vec![r]
    };
    let k = 5e6;
    let mut ground = Springs::new(1);
    for dof in [3, 4] {
        ground = ground.with((0, dof), (0, dof), 1.0 / k);
    }
    let run = |down: f64, ground: Option<&dyn GivingGround>| {
        let run = on(text, load(down), &["foot"], ground).unwrap();
        run.cases[0].pole.clone().unwrap()
    };
    for down in [0.0, 50e3, 250e3] {
        let r = run(down, Some(&ground)).unwrap();
        let more = 1.0 / (1.0 - down * 10.0 / k);
        let [leaning, upright] = r.tilted.expect("leans");
        assert!(r.ground.is_none());
        let of = |g: ohl_structure_link::GroundForces| g.amplified_moment();
        for (got, first) in [(of(leaning), more), (of(upright), 1.0)] {
            assert!(
                (got[1] / (100e3 * first) - 1.0).abs() < 3e-3,
                "{down}: {got:?}"
            );
            assert!(
                (got[0] / (-40e3 * first) - 1.0).abs() < 3e-3,
                "{down}: {got:?}"
            );
        }
        let foot = r.settled.expect("settled").feet[0];
        assert!((foot[4] - 100e3 * more / k).abs() < 3e-3 * foot[4].abs());
        // Never less than on ground that does not give.
        assert!(r.usage >= run(down, None).unwrap().usage);
    }
    let e = run(600e3, Some(&ground)).unwrap_err();
    assert!(e.contains("no equilibrium on giving ground"), "{e}");
}
