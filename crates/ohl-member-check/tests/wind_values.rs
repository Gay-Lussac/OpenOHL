// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wind on a structure's members and on a pole's shaft where nobody gave
//! a drag factor (roadmap O4 stage 2): SIA 261's force coefficients and
//! inclination factors, **the same numbers and words as the core gave
//! before the move** on a wide set of invented profiles, angles, a lattice
//! and pole shafts ([`FIXTURE`]).

use std::fmt::Write as _;
use std::path::Path;

use ohl_sections::{SectionLibrary, StructureWind};
use ohl_structures_fe::Model;
use ohl_structures_fe::pole::{Pole, PoleDrag};
use ohl_structures_fe::wind::{MemberWindSetup, WindPlate};
use ohl_structures_fe::wind_law::{
    self, CodeDrag, Curve, ForceCoefficient, Inclined, ReferenceWidth, ShaftCoefficient,
    WindSource, WindValues,
};

include!("../../ohl-structures-fe/test-data/wind_values.rs");

/// What the core gave, one line per value (numbers as their bits), recorded
/// by the ignored test `record_the_cores_wind` of the commit whose core
/// still held SIA 261 (a22fad258); never recorded again from the plugin.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/wind-core.txt");

/// Whether the bundled plugins are built (else skip, or fail when the
/// plugin tests are required).
fn built() -> bool {
    let wasm = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/codes/sia263/target/wasm32-wasip2/release/sia263.wasm"
    );
    if Path::new(wasm).is_file() {
        return true;
    }
    assert!(
        std::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "{wasm} not built"
    );
    eprintln!("skipping: {wasm} not built");
    false
}

/// The standard's values, of the bundled plugin.
fn standard() -> WindSource<'static> {
    ohl_member_check::load_values::wind()
}

fn coefficient(section: &ohl_sections::Section) -> Option<CodeDrag<'static>> {
    standard().unwrap().code_drag(section)
}

fn inclined(shape: &str, sin: f64, data: Option<&StructureWind>) -> Inclined {
    wind_law::inclination(shape, sin, data, standard())
}

fn setup<'a>(model: &'a Model, factors: Option<&'a StructureWind>) -> MemberWindSetup<'a> {
    MemberWindSetup::new(model, factors, standard())
}

fn drag(given: Option<f64>, sides: Option<u32>) -> PoleDrag {
    PoleDrag::new(given, sides, standard())
}

/// The numbers as their bits.
fn bits(xs: &[f64]) -> String {
    let all: Vec<String> = xs.iter().map(|x| format!("{:016x}", x.to_bits())).collect();
    all.join(" ")
}

/// Invented profiles of every shape in several sizes: (id, its table).
fn profiles() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut add = |shape: &str, k: usize, dims: String| {
        let id = format!("{shape}-{k}");
        out.push((
            id.clone(),
            format!("[[section]]\nid = \"{id}\"\nshape = \"{shape}\"\nmaterial = \"s\"\n{dims}\n"),
        ));
    };
    for (k, (h, b, t)) in [
        (41.0, 31.0, 4.0),
        (67.3, 43.7, 6.1),
        (103.0, 77.0, 9.0),
        (187.9, 91.3, 17.0),
    ]
    .into_iter()
    .enumerate()
    {
        let mm = |name: &str, x: f64| format!("{name} = \"{x} mm\"\n");
        let (h1, b1, t1) = (mm("h", h), mm("b", b), mm("t", t));
        add("equal_angle", k, format!("{h1}{t1}"));
        add("unequal_angle", k, format!("{h1}{b1}{t1}"));
        let web = format!("{h1}{b1}{}{}", mm("tw", 0.7 * t), mm("tf", t));
        add("channel", k, web.clone());
        add("i_section", k, web.clone());
        // Wider than high.
        add(
            "i_section",
            k + 10,
            format!(
                "{}{}{}{}",
                mm("h", b),
                mm("b", h),
                mm("tw", 0.7 * t),
                mm("tf", t)
            ),
        );
        add("double_channel", k, format!("{web}{}", mm("gap", 11.0)));
        add("rectangular_hollow", k, format!("{h1}{b1}{t1}"));
        add("circular_hollow", k, format!("{}{t1}", mm("d", 2.0 * h)));
        add("round_bar", k, mm("d", h));
        for (back, at) in [("long", 0), ("short", 10)] {
            add(
                "double_angle",
                k + at,
                format!("{h1}{b1}{t1}{}back = \"{back}\"\n", mm("gap", 9.0)),
            );
        }
        // Outstanding legs far longer than the back ones.
        add(
            "double_angle",
            k + 20,
            format!(
                "{}{}{t1}{}back = \"short\"\n",
                mm("h", 4.0 * b),
                mm("b", b),
                mm("gap", 9.0)
            ),
        );
        add("star_angle", k, format!("{h1}{t1}{}", mm("gap", 11.0)));
        add("cross_angle", k, format!("{h1}{t1}{}", mm("gap", 11.0)));
        add(
            "general",
            k,
            format!("{h1}{b1}area = \"900 mm2\"\niy = \"90 cm4\"\niz = \"40 cm4\"\n"),
        );
        for sides in [6, 8, 12, 16, 18] {
            add(
                "polygonal_hollow",
                100 * sides + k,
                format!("sides = {sides}\n{}{t1}", mm("d", 3.0 * h)),
            );
        }
    }
    out
}

fn library(wind: &str) -> SectionLibrary {
    let mut text = "version = 2\n[[material]]\nid = \"s\"\nelasticity = \"210 GPa\"\n\
                    density = \"7850 kg/m3\"\n"
        .to_owned();
    for (_, t) in profiles() {
        text.push_str(&t);
    }
    text.push_str(wind);
    SectionLibrary::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// Invented wind factors: name, `[analysis]`, `[wind]`.
const GIVEN: [(&str, &str, &str); 6] = [
    ("nothing given", "", ""),
    ("the model's drag", "drag = 1.7\n", ""),
    (
        "some shapes",
        "",
        "[wind]\nsource = \"invented\"\ndrag = { equal_angle = 1.9, round_bar = 1.1 }\n\
         [wind.inclination.equal_angle]\nangle = [0, 25, 50]\nfactor = [1.0, 0.9, 0.7]\n",
    ),
    ("sin2", "", "[wind]\nmember_law = \"sin2\"\n"),
    (
        "a curve only",
        "",
        "[wind.inclination.round_bar]\nangle = [0, 40]\nfactor = [1.0, 0.8]\n",
    ),
    (
        "faces",
        "",
        "[wind.face_drag]\nsolidity = [0.05, 0.9]\nfactor = [3.1, 1.9]\n\
         [wind.shielding]\nsolidity = [0.05, 0.9]\nfactor = [0.95, 0.4]\n",
    ),
];

/// An invented tower: a square panel 2 × 2 m, 4 m high, with a horizontal
/// and an X per face, and a member of every other profile leaning about.
fn tower(library: &SectionLibrary, analysis: &str) -> Model {
    let mut nodes = String::new();
    let mut members = String::new();
    let mut node = |id: &str, p: [f64; 3]| {
        writeln!(
            nodes,
            "[[node]]\nid = \"{id}\"\npoint = [{:?}, {:?}, {:?}]\nsupport = \"fixed\"",
            p[0], p[1], p[2]
        )
        .unwrap();
    };
    let corners = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
    for (k, [x, y]) in corners.into_iter().enumerate() {
        node(&format!("b{k}"), [x, y, 0.0]);
        node(&format!("t{k}"), [x, y, 4.0]);
    }
    let mut member = |a: String, b: String, section: &str| {
        writeln!(
            members,
            "[[member]]\nid = \"{a}-{b}\"\nnodes = [\"{a}\", \"{b}\"]\nsection = \"{section}\""
        )
        .unwrap();
    };
    for k in 0..4 {
        let n = (k + 1) % 4;
        member(format!("b{k}"), format!("t{k}"), "equal_angle-2");
        member(format!("t{k}"), format!("t{n}"), "channel-0");
        member(format!("b{k}"), format!("t{n}"), "equal_angle-0");
        member(format!("b{n}"), format!("t{k}"), "round_bar-0");
    }
    for (k, (id, _)) in profiles().iter().enumerate() {
        let k = k as f64;
        let turn = 0.37 * k;
        let a = [10.0 + 3.0 * k, 7.0, 1.0];
        let up = 0.11 * k;
        let rise = if up > 3.0 { up - 6.0 } else { up };
        // Every seventh along x, along y or upright.
        let d = match k as usize % 7 {
            0 => [[2.5, 0.0, 0.0], [0.0, 1.5, 0.0], [0.0, 0.0, 3.0]][k as usize / 7 % 3],
            _ => [2.0 * (1.0 + turn * 0.1), 0.3 * turn - 3.0, rise],
        };
        node(&format!("p{k}"), a);
        node(&format!("q{k}"), [a[0] + d[0], a[1] + d[1], a[2] + d[2]]);
        member(format!("p{k}"), format!("q{k}"), id);
    }
    let text =
        format!("[analysis]\nnonlinear = false\nself_weight = false\n{analysis}{nodes}{members}");
    Model::parse_with(&text, library).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// Every value recorded and compared, one line each, in a fixed order.
fn values() -> Vec<String> {
    let mut out = Vec::new();
    let lib = library("");
    // The force coefficients: on the reference width, and on others.
    for (id, _) in profiles() {
        out.push(match coefficient(lib.section(&id).unwrap()) {
            None => format!("coefficient|{id}|none"),
            Some(c) => format!(
                "coefficient|{id}|{}|{}",
                bits(&[
                    c.coefficient,
                    c.reference,
                    c.on_width(0.0),
                    c.on_width(0.033),
                    c.on_width(0.21)
                ]),
                c.source
            ),
        });
    }
    // The inclination factors, for sin θ from β in fine steps, the
    // numbers next to the tables' angles and beyond 60°.
    let mut sins: Vec<f64> = (0..=360)
        .map(|k| (f64::from(k) / 4.0).to_radians().cos())
        .collect();
    for beta in [0.0f64, 15.0, 30.0, 45.0, 60.0, 90.0] {
        let s = beta.to_radians().cos();
        let (mut up, mut down) = (s, s);
        for _ in 0..4 {
            up = up.next_up();
            down = down.next_down();
            sins.extend([up, down]);
        }
    }
    sins.extend([0.0, 1.0, -0.1]);
    let curve = library(GIVEN[2].2);
    let sin2 = library(GIVEN[3].2);
    for (name, data) in [
        ("none", None),
        ("curve", curve.wind.as_ref()),
        ("sin2", sin2.wind.as_ref()),
    ] {
        for shape in ["equal_angle", "round_bar"] {
            for s in &sins {
                let k = inclined(shape, *s, data);
                out.push(format!(
                    "inclination|{name}|{shape}|{}|{:?}|{}",
                    bits(&[*s, k.k]),
                    k.from,
                    k.beyond
                ));
            }
        }
    }
    for shape in ohl_sections::wind::SHAPE_NAMES {
        for beta in [0.0f64, 12.0, 33.3, 60.0, 71.0] {
            let k = inclined(shape, beta.to_radians().cos(), None);
            out.push(format!(
                "shape|{shape}|{beta}|{}|{:?}|{}",
                bits(&[k.k]),
                k.from,
                k.beyond
            ));
        }
    }
    // The wind on the invented tower, bare, iced and with gusset plates.
    for (name, analysis, wind) in GIVEN {
        let lib = library(wind);
        let model = tower(&lib, analysis);
        let plate = |id: &str, node: usize, normal: [f64; 3], members: Vec<usize>| WindPlate {
            id: id.into(),
            node,
            area: 0.043,
            normal,
            members,
        };
        let plates = vec![
            plate("g1", 0, [0.0, 1.0, 0.0], vec![0, 2]),
            plate("g2", 1, [1.0, 0.0, 0.0], vec![]),
            plate("g3", 9, [0.6, 0.8, 0.0], vec![17]),
        ];
        let wider: Vec<f64> = (0..model.members.len())
            .map(|k| 0.002 * (k % 9) as f64)
            .collect();
        for (d, direction) in [
            [1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.6, 0.8, 0.0],
            [-0.3, 0.9, -0.2],
        ]
        .into_iter()
        .enumerate()
        {
            let iced = d % 2 == 1;
            let mut s = setup(&model, lib.wind.as_ref());
            if d >= 2 {
                s = s.with_plates(plates.clone());
            }
            let w = s.wind_iced(873.0, direction, if iced { &wider } else { &[] });
            let at = format!("wind|{name}|{d}");
            for (row, r) in w.members.iter().enumerate() {
                let f = w.member_force(row);
                out.push(format!(
                    "{at}|{}|{:?}|{}",
                    model.members[r.member].id,
                    r.drag_from,
                    bits(&[
                        r.drag,
                        r.shielding,
                        r.inclination,
                        r.force,
                        f[0],
                        f[1],
                        f[2]
                    ])
                ));
            }
            for r in &w.plates {
                out.push(format!(
                    "{at}|plate {}|{}",
                    r.plate,
                    bits(&[r.drag, r.force])
                ));
            }
            out.push(format!("{at}|total|{}", bits(&w.total())));
            for n in &w.notes {
                out.push(format!("{at}|note|{n}"));
            }
        }
    }
    // The poles' shafts.
    let round = Pole::parse(
        "id = \"p\"\nmaterial = \"wood\"\nlength = \"12 m\"\nembedment = \"2 m\"\n\
         top_diameter = \"200 mm\"\nground_diameter = \"300 mm\"\nfibre_stress = \"50 MPa\"\n",
    )
    .unwrap();
    for given in [None, Some(0.7), Some(1.0)] {
        for sides in std::iter::once(None).chain((3..=40).map(Some)) {
            let mut p = round.clone();
            p.sides = sides;
            p.drag = drag(given, sides);
            out.push(format!(
                "pole|{given:?}|{sides:?}|{}|{:?}|{}",
                bits(&[p.drag_factor()]),
                p.drag,
                p.drag_text()
            ));
        }
    }
    out
}

/// Every value and every word as recorded.
#[test]
fn the_wind_gives_the_cores_numbers() {
    if !built() {
        return;
    }
    let recorded = std::fs::read_to_string(FIXTURE).unwrap();
    let recorded: Vec<&str> = recorded.lines().collect();
    let now = values();
    let wrong: Vec<String> = recorded
        .iter()
        .zip(&now)
        .filter(|(r, n)| **r != n.as_str())
        .map(|(r, n)| format!("recorded {r}\n     now {n}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} difference(s):\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert_eq!(recorded.len(), now.len());
    eprintln!("{} values as the core gave them", now.len());
}

/// The values the tests of `ohl-structures-fe` take (it runs no plugin) are
/// the plugin's.
#[test]
fn the_test_data_is_the_plugins() {
    if !built() {
        return;
    }
    assert_eq!(standard(), Ok(&wind_values_for_tests()));
}
