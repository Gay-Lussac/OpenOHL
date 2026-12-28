// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire ends of a placed structure in its line-values file (version
//! 13, `ohl_structure_link::wire_ends`) on invented lines that branch: a
//! branch on another route and on the same one, phases to three portals,
//! two branches nearly parallel, a branch drawn towards the structure.
//! Each time the directions are the wires' own, the pulls of a point's
//! ends in still air are the point's horizontal force, and what the wind
//! adds blows the way the file says.

use std::path::Path;

use ohl_line::Line;
use ohl_loads::{CaseLoads, LoadCases};
use ohl_structure_link::{line_values, placed_values};
use ohl_structure_loads::{LineQuantity, PlacedValues, SpanSide, WireAttachment, WireEnd};
use serde_json::{Value, json};

/// A structure at `at` facing +x, and a wire of an invented line: from
/// one structure to the next, each time (structure, set).
struct Drawn {
    structures: Vec<(&'static str, [f64; 2])>,
    wires: Vec<Wire>,
    /// Alignments: id, route, structures in order.
    alignments: Vec<(&'static str, &'static str, Vec<&'static str>)>,
    jumpers: Vec<(&'static str, u32, u32)>,
}

struct Wire {
    id: &'static str,
    system: bool,
    bundle: u32,
    points: Vec<(&'static str, u32)>,
}

fn wire(id: &'static str, points: &[(&'static str, u32)]) -> Wire {
    Wire {
        id,
        system: true,
        bundle: 1,
        points: points.to_vec(),
    }
}

impl Drawn {
    fn at(&self, id: &str) -> [f64; 2] {
        self.structures.iter().find(|s| s.0 == id).unwrap().1
    }

    /// Every set hangs at its own place, 25 m up: a wire passing on a
    /// string down, a wire ending on a string towards the next structure.
    fn line(&self) -> Line {
        let structures: Vec<Value> = self
            .structures
            .iter()
            .map(|(id, p)| {
                let (mut points, mut strings, mut wires) = (vec![], vec![], vec![]);
                for w in &self.wires {
                    for (k, (s, set)) in w.points.iter().enumerate() {
                        if s != id {
                            continue;
                        }
                        let top = [p[0], p[1] + 3.0 * f64::from(*set), 25.0];
                        let next = match k {
                            0 => Some(w.points[1].0),
                            k if k + 1 == w.points.len() => Some(w.points[k - 1].0),
                            _ => None,
                        };
                        let to = match next {
                            Some(n) => {
                                let q = self.at(n);
                                let d = [q[0] - p[0], q[1] - p[1]];
                                let l = d[0].hypot(d[1]);
                                [2.0 * d[0] / l, 2.0 * d[1] / l, -0.2]
                            }
                            None => [0.0, 0.0, -2.0],
                        };
                        let length = to.iter().map(|x| x * x).sum::<f64>().sqrt();
                        points.push(json!({ "label": format!("A{set}"), "position": top }));
                        strings.push(json!({
                            "label": format!("S{set}"), "top": format!("A{set}"),
                            "wire": format!("W{set}"), "length": length,
                            "weight": 500.0, "wind_area": 0.2, "strain": next.is_some(),
                        }));
                        wires.push(json!({
                            "label": format!("W{set}"), "set": set,
                            "position": [top[0] + to[0], top[1] + to[1], top[2] + to[2]],
                        }));
                    }
                }
                json!({ "id": id, "position": [p[0], p[1], 0.0], "orientation_deg": -90.0,
                        "points": points, "strings": strings, "wires": wires })
            })
            .collect();
        let sections: Vec<Value> = self
            .wires
            .iter()
            .map(|w| {
                let mut s = json!({
                    "id": w.id, "cable": "acsr-drake-26-7", "circuit_name": "Example",
                    "phase_label": w.id, "bundle": w.bundle,
                    "points": w.points.iter()
                        .map(|(s, set)| json!({ "structure": s, "set": set }))
                        .collect::<Vec<_>>(),
                    "stringing": { "kind": "tension", "horizontal_tension": 20000.0,
                                   "temperature": 15.0 },
                });
                if w.system {
                    s["system"] = json!("ex");
                }
                s
            })
            .collect();
        let mut routes: Vec<&str> = self.alignments.iter().map(|a| a.1).collect();
        routes.dedup();
        let points: Vec<Value> = self
            .structures
            .iter()
            .map(|(id, p)| {
                json!({ "id": format!("P-{id}"), "position": [p[0], p[1], 0.0], "structure": id })
            })
            .collect();
        let line = json!({
            "format": "ohl-line", "version": 6, "name": "invented", "crs": "local (invented)",
            "routes": routes.iter().map(|r| json!({ "id": r, "name": r })).collect::<Vec<_>>(),
            "alignments": self.alignments.iter().map(|(id, route, on)| json!({
                "id": id, "name": id, "route": route,
                "points": on.iter().map(|s| format!("P-{s}")).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "alignment_points": points,
            "structures": structures,
            "sections": sections,
            "jumpers": self.jumpers.iter().map(|(s, a, b)| json!({
                "id": format!("J{a}-{b}"), "cable": "acsr-drake-26-7",
                "from": { "structure": s, "set": a }, "to": { "structure": s, "set": b },
                "sag": 1.0, "temperature": 15.0,
            })).collect::<Vec<_>>(),
            "systems": [{ "id": "ex", "name": "example", "kind": "ac", "voltage_kv": 220.0,
                          "frequency_hz": 50.0,
                          "phases": [{ "label": "L1", "angle_deg": 0.0 }] }],
        });
        serde_json::from_value(line).unwrap()
    }
}

fn solved(line: &Line) -> Vec<CaseLoads> {
    let library = ohl_cables::Library::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/cables"),
    )
    .unwrap();
    let weather = ohl_weather::WeatherCases::parse(
        "format = \"ohl-weather-cases\"\nversion = 2\nname = \"invented\"\n\
         [[case]]\nname = \"still\"\ntemperature = \"0 °C\"\n\
         [[case]]\nname = \"right\"\ntemperature = \"0 °C\"\nwind_pressure = \"400 Pa\"\n\
         wind_direction = 90\n\
         [[case]]\nname = \"left\"\ntemperature = \"0 °C\"\nwind_pressure = \"400 Pa\"\n\
         wind_direction = 270\n",
    )
    .unwrap()
    .cases;
    let cases = LoadCases::parse(
        "format = \"ohl-load-cases\"\nversion = 1\nname = \"invented\"\n\
         [[case]]\nname = \"still\"\nweather = \"still\"\ncondition = \"initial\"\n\
         [[case]]\nname = \"right\"\nweather = \"right\"\ncondition = \"initial\"\n\
         [[case]]\nname = \"left\"\nweather = \"left\"\ncondition = \"initial\"\n",
    )
    .unwrap();
    ohl_loads::structure_loads(
        line,
        &library,
        &weather,
        &cases.cases,
        &ohl_wirefe::default_fe_budget(),
    )
    .unwrap()
}

/// The line values at `Y`, checked against the line: each end's direction
/// is the way to the next structure's wire point; per point the ends'
/// pulls in still air are its force; what the wind adds to them blows
/// `wind_from_right`, and the other way from the left.
fn values(d: &Drawn) -> PlacedValues {
    let line = d.line();
    let loads = solved(&line);
    for c in &loads {
        assert!(c.failed.is_empty(), "{:?}", c.failed);
    }
    let placed = placed_values(&loads, &line, "Y", "invented");
    // (20: whose wires its jumpers join.)
    let version = if line.jumpers.is_empty() { 13 } else { 20 };
    assert_eq!(placed.version, version);
    assert_eq!(PlacedValues::parse(&placed.to_json()).unwrap(), placed);
    let v = line_values(&loads, &line, "Y");
    let force = |case: &str, e: &WireEnd| {
        [LineQuantity::Transverse, LineQuantity::Longitudinal]
            .map(|q| v.get(case, &e.points[0], &[e.set], q).unwrap())
    };
    for e in &placed.wire_ends {
        let (p, q) = (d.at("Y"), d.at(&e.to));
        // Facing +x: right is −y, ahead is +x. The wire points are off the
        // straight line between the structures by the crossarms, so the
        // direction agrees to a few degrees; exactly with its own points.
        let to = [-(q[1] - p[1]), q[0] - p[0]];
        let l = to[0].hypot(to[1]);
        let cos = (to[0] * e.direction[0] + to[1] * e.direction[1]) / l;
        assert!(cos > 0.995, "{} to {}: {cos}", e.section, e.to);
        assert!((e.direction[0].hypot(e.direction[1]) - 1.0).abs() < 1e-12);
        assert_eq!(e.points, [format!("A{}", e.set)]);
        assert_eq!(e.no_pulls, None);
        assert_eq!(e.pulls.len(), 3);
        assert!(e.pull("still").unwrap() > 15000.0);
        let mates: Vec<&WireEnd> = placed.wire_ends.iter().filter(|o| o.set == e.set).collect();
        let sum = |case: &str| {
            mates.iter().fold([0.0; 2], |a, o| {
                let p = o.pulls.iter().find(|p| p.case == case).unwrap().pull;
                [a[0] + p[0], a[1] + p[1]]
            })
        };
        let (f, s) = (force("still", e), sum("still"));
        assert!(
            (f[0] - s[0]).abs() < 1.0 && (f[1] - s[1]).abs() < 1.0,
            "{f:?} {s:?}"
        );
        if mates.len() == 1 {
            for (case, sign) in [("right", 1.0), ("left", -1.0)] {
                let (f, s) = (force(case, e), sum(case));
                let along = sign
                    * ((f[0] - s[0]) * e.wind_from_right[0] + (f[1] - s[1]) * e.wind_from_right[1]);
                assert!(along > 500.0, "{case} on {}: {along}", e.section);
            }
        }
    }
    placed
}

fn end<'a>(v: &'a PlacedValues, section: &str, to: &str) -> &'a WireEnd {
    v.wire_ends
        .iter()
        .find(|e| e.section == section && e.to == to)
        .unwrap()
}

/// A main line M1–Y–M2 along +x with a branch to B, on route `route`,
/// its alignment in the order `on`.
fn branch(route: &'static str, on: [&'static str; 2]) -> Drawn {
    let mut earth = wire("E", &[("M1", 9), ("Y", 9), ("M2", 9)]);
    earth.system = false;
    let mut b = wire("B1", &on.map(|s| (s, if s == "Y" { 2 } else { 1 })));
    b.bundle = 2;
    Drawn {
        structures: vec![
            ("M1", [-300.0, 0.0]),
            ("Y", [0.0, 0.0]),
            ("M2", [300.0, 0.0]),
            ("B", [150.0, 250.0]),
        ],
        wires: vec![wire("C1", &[("M1", 1), ("Y", 1), ("M2", 1)]), b, earth],
        alignments: vec![
            ("main", "main", vec!["M1", "Y", "M2"]),
            ("branch", route, on.to_vec()),
        ],
        jumpers: vec![("Y", 2, 1)],
    }
}

/// A branch on another route, on the same route, and drawn towards the
/// structure: the same three directions and pulls each time.
#[test]
fn a_branch_is_a_direction_whatever_its_route() {
    let other = values(&branch("branch", ["Y", "B"]));
    let same = values(&branch("main", ["Y", "B"]));
    assert_eq!(other.wire_ends, same.wire_ends);
    let towards = values(&branch("branch", ["B", "Y"]));
    assert_eq!(other.wire_ends.len(), 5);
    let (a, t) = (end(&other, "B1", "B"), end(&towards, "B1", "B"));
    assert_eq!((a.side, t.side), (SpanSide::Ahead, SpanSide::Back));
    assert_eq!(a.direction, t.direction);
    let pulls = [a.pull("still").unwrap(), t.pull("still").unwrap()];
    assert!((pulls[0] / pulls[1] - 1.0).abs() < 1e-3, "{pulls:?}");
    // Its route runs the other way: the wind from its right too.
    for k in 0..2 {
        assert!((a.wind_from_right[k] + t.wind_from_right[k]).abs() < 1e-12);
    }
    // Held: the branch dead-ended with the jumper going on, the main
    // conductor passing; the wire without a system an earth wire.
    assert_eq!(a.attachment, WireAttachment::DeadEnded);
    assert_eq!((a.subconductors, a.earth), (2, false));
    let c = end(&other, "C1", "M2");
    assert_eq!(c.attachment, WireAttachment::Suspended);
    // From wire point to wire point: 2 m of string at each end.
    assert!(
        (c.section_length - 596.0).abs() < 0.1,
        "{}",
        c.section_length
    );
    assert!(end(&other, "E", "M1").earth);
    assert_eq!(c.wind_from_right, end(&other, "C1", "M1").wind_from_right);
    // Facing +x, the wind from the right blows to the left.
    assert!(c.wind_from_right[0] < -0.999);
    assert_eq!(other.string_areas.len(), 3);
    assert!((other.string_areas[0].area - 0.2).abs() < 1e-12);
}

/// Without the jumper nothing answers the branch: it ends for good.
#[test]
fn a_wire_nothing_answers_ends_here() {
    let mut d = branch("branch", ["Y", "B"]);
    d.jumpers.clear();
    let v = values(&d);
    assert_eq!(end(&v, "B1", "B").attachment, WireAttachment::Ending);
}

/// A line ending on Y, each phase to its own portal.
#[test]
fn phases_to_three_portals_are_three_directions() {
    let v = values(&Drawn {
        structures: vec![
            ("M1", [-300.0, 0.0]),
            ("Y", [0.0, 0.0]),
            ("P1", [80.0, -40.0]),
            ("P2", [90.0, 0.0]),
            ("P3", [80.0, 40.0]),
        ],
        wires: vec![
            wire("C1", &[("M1", 1), ("Y", 1)]),
            wire("C2", &[("M1", 2), ("Y", 2)]),
            wire("C3", &[("M1", 3), ("Y", 3)]),
            wire("D1", &[("Y", 4), ("P1", 4)]),
            wire("D2", &[("Y", 5), ("P2", 5)]),
            wire("D3", &[("Y", 6), ("P3", 6)]),
        ],
        alignments: vec![("main", "main", vec!["M1", "Y", "P2"])],
        jumpers: vec![("Y", 1, 4), ("Y", 2, 5), ("Y", 3, 6)],
    });
    let mut to: Vec<&str> = v.wire_ends.iter().map(|e| e.to.as_str()).collect();
    to.sort_unstable();
    assert_eq!(to, ["M1", "M1", "M1", "P1", "P2", "P3"]);
    assert!(
        v.wire_ends
            .iter()
            .all(|e| e.attachment == WireAttachment::DeadEnded)
    );
}

/// Two branches 10° apart: two directions, not one.
#[test]
fn two_branches_nearly_parallel_stay_apart() {
    let v = values(&Drawn {
        structures: vec![
            ("M1", [-300.0, 0.0]),
            ("Y", [0.0, 0.0]),
            ("A", [298.9, 26.1]),
            ("B", [298.9, -26.1]),
        ],
        wires: vec![
            wire("C1", &[("M1", 1), ("Y", 1), ("A", 1)]),
            wire("C2", &[("M1", 2), ("Y", 2), ("B", 2)]),
        ],
        alignments: vec![("a", "a", vec!["M1", "Y", "A"]), ("b", "b", vec!["Y", "B"])],
        jumpers: vec![],
    });
    let (a, b) = (end(&v, "C1", "A"), end(&v, "C2", "B"));
    let c = a.direction[0] * b.direction[0] + a.direction[1] * b.direction[1];
    let apart = c.acos().to_degrees();
    assert!((9.0..12.0).contains(&apart), "{apart}");
}

/// Two wires leaving one wire point on the same side share one pull in
/// the line's results: said, not divided; nothing of the wire is lost.
#[test]
fn two_wires_from_one_point_have_no_pull_of_their_own() {
    let mut d = branch("branch", ["Y", "B"]);
    d.wires[1].points = vec![("Y", 1), ("B", 1)];
    d.jumpers.clear();
    let line = d.line();
    let placed = placed_values(&solved(&line), &line, "Y", "invented");
    let branch = end(&placed, "B1", "B");
    assert!(branch.pulls.is_empty());
    assert!(branch.no_pulls.as_ref().unwrap().contains("together"));
    assert!(end(&placed, "C1", "M2").no_pulls.is_some());
    assert!(end(&placed, "C1", "M1").no_pulls.is_none());
    // Answered at its wire point.
    assert_eq!(branch.attachment, WireAttachment::DeadEnded);
}
