// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Commands applied in place against the same commands the whole way
//! ([`Session::set_whole_only`]): two project files fed the same random
//! command sequences (moves, puts valid and not, deletions with what they
//! take, renames, alignment points, spacers, taps, undo, redo, rollbacks,
//! project lines, units of work failing half-way). After every step: the
//! same answer, the same objects, the same line — which is also the line
//! made again from the objects — the same spatial index; at the end the
//! same rows in both files.

use super::*;
use std::path::PathBuf;

/// A small deterministic random source (xorshift).
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub(crate) fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The example line with a spacer, a jumper on a tap of a span, a jumper
/// on that jumper's point and a circuit start.
pub(crate) fn rich() -> Line {
    let mut line = Line::load(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap();
    let clamp = |label: &str, span: usize, f: f64| ohl_line::SpanPoint {
        label: label.into(),
        span,
        at: ohl_line::SpanPlace::at_fraction(f),
        description: String::new(),
        object: Some(ohl_line::LineObject::clamp(30.0)),
    };
    line.sections[0].span_points.push(clamp("C1", 0, 0.4));
    // A bare end: the spacer gives it a clamp when the line is read.
    line.sections[1].span_points.push(ohl_line::SpanPoint {
        object: None,
        ..clamp("C1", 0, 0.4)
    });
    line.sections[0].span_points.push(clamp("TAP", 1, 0.5));
    line.spacers.push(ohl_line::Spacer {
        id: "SP1".into(),
        a: ohl_line::SpanPointRef {
            section: line.sections[0].id.clone(),
            point: "C1".into(),
        },
        b: ohl_line::SpanPointRef {
            section: line.sections[1].id.clone(),
            point: "C1".into(),
        },
        compression: Some(10_000.0),
        ..Default::default()
    });
    let mut j = line.jumpers[0].clone();
    j.id = "JT".into();
    j.from = ohl_line::JumperEnd::tap(ohl_line::Tap::Span(ohl_line::SpanPointRef {
        section: line.sections[0].id.clone(),
        point: "TAP".into(),
    }));
    j.set_supports(Vec::new());
    j.set_support(None);
    j.sag = None;
    j.length = Some(400.0);
    j.points.push(ohl_line::JumperPoint {
        label: "K".into(),
        at: ohl_line::JumperPlace::Fraction(0.5),
        description: String::new(),
        object: Some(ohl_line::LineObject::clamp(10.0)),
    });
    line.jumpers.push(j);
    let mut jj = line.jumpers[0].clone();
    jj.id = "JJ".into();
    jj.from = ohl_line::JumperEnd::tap(ohl_line::Tap::Jumper {
        jumper: "JT".into(),
        point: "K".into(),
    });
    jj.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T4", 1));
    jj.set_supports(Vec::new());
    jj.set_support(None);
    jj.sag = None;
    jj.length = Some(400.0);
    line.jumpers.push(jj);
    line.circuit_starts
        .push(ohl_line::SectionPoint::new("T1", 1));
    line.read_older();
    line.validate().expect("the rich line is valid");
    line
}

fn open(name: &str, line: &Line) -> (PathBuf, Session) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-in-place-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    for ext in ["", "-wal", "-shm"] {
        std::fs::remove_file(format!("{}{ext}", path.display())).ok();
    }
    let mut s = Session::open(&path).unwrap();
    s.import(line, "ana").unwrap();
    s.set_user("ana", "ben", Role::Designer).unwrap();
    (path, s)
}

/// A random command on `s`'s line (valid or not).
pub(crate) fn command(s: &Session, rng: &mut Rng) -> Command {
    let line = s.line();
    let pick = |rng: &mut Rng, n: usize| rng.below(n);
    let structure = |rng: &mut Rng| {
        (!line.structures.is_empty())
            .then(|| line.structures[pick(rng, line.structures.len())].clone())
    };
    let section = |rng: &mut Rng| {
        (!line.sections.is_empty()).then(|| line.sections[pick(rng, line.sections.len())].clone())
    };
    let jumper = |rng: &mut Rng| {
        (!line.jumpers.is_empty()).then(|| line.jumpers[pick(rng, line.jumpers.len())].clone())
    };
    let nothing = || Command::Batch { commands: vec![] };
    match rng.below(20) {
        0..=3 => match structure(rng) {
            Some(t) => Command::MoveStructure {
                id: t.id,
                position: [
                    t.position[0] + rng.f() * 30.0 - 15.0,
                    t.position[1] + rng.f() * 30.0 - 15.0,
                    t.position[2],
                ],
            },
            None => nothing(),
        },
        4 => match structure(rng) {
            Some(mut t) => {
                let mut v = json(&t);
                match rng.below(5) {
                    0 => t.soil_resistivity_ohm_m = Some(-1.0),
                    1 => t.soil_resistivity_ohm_m = Some(100.0),
                    2 => {
                        if !t.wires.is_empty() {
                            let k = rng.below(t.wires.len());
                            t.wires.remove(k);
                        }
                    }
                    3 => {
                        v["position"] = Value::Null;
                        return put_value(Kind::Structure, &t.id, v);
                    }
                    _ => {
                        v["id"] = Value::String("other".into());
                        return put_value(Kind::Structure, &t.id, v);
                    }
                }
                put(Kind::Structure, &t.id, &t)
            }
            None => nothing(),
        },
        5 => match section(rng) {
            Some(sec) => Command::SetStringing {
                section: sec.id,
                stringing: Stringing::Tension {
                    horizontal_tension: if rng.below(4) == 0 {
                        -5.0
                    } else {
                        5000.0 + rng.f() * 20000.0
                    },
                    temperature: 15.0,
                    condition: Default::default(),
                },
            },
            None => nothing(),
        },
        6 => match section(rng) {
            Some(mut sec) => {
                match rng.below(6) {
                    0 => sec.points.truncate(1),
                    1 => sec.system = Some("nope".into()),
                    2 => sec.phase_label = "L3".into(),
                    3 => {
                        // A copy: joins its conductor path (perhaps
                        // with another phase).
                        sec.id = format!("{}c{}", sec.id, rng.below(50));
                        sec.span_points.clear();
                        sec.spreads.clear();
                        if rng.below(2) == 0 {
                            sec.phase_label = "L2".into();
                        }
                    }
                    4 => sec.span_points.retain(|p| p.label != "C1"),
                    _ => sec.circuit_name = "a circuit nobody has".into(),
                }
                put(Kind::Section, &sec.id, &sec)
            }
            None => nothing(),
        },
        7 => match jumper(rng) {
            Some(mut j) => {
                match rng.below(5) {
                    0 => j.to = j.from.clone(),
                    1 => {
                        j.from = ohl_line::JumperEnd::tap(ohl_line::Tap::Jumper {
                            jumper: "JJ".into(),
                            point: "K".into(),
                        })
                    }
                    2 => {
                        j.id = format!("{}c{}", j.id, rng.below(50));
                        j.from = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", 1));
                        j.to = ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", 11));
                        j.points.clear();
                        j.length = None;
                        j.sag = Some(1.0);
                    }
                    3 => j.sag = Some(-1.0),
                    _ => j.bundle_spacing = Some(0.4),
                }
                put(Kind::Jumper, &j.id, &j)
            }
            None => nothing(),
        },
        8 => {
            let kinds = [
                Kind::Structure,
                Kind::Section,
                Kind::Jumper,
                Kind::Spacer,
                Kind::AlignmentPoint,
                Kind::Alignment,
                Kind::Route,
            ];
            let kind = kinds[rng.below(kinds.len())];
            let ids: Vec<&String> = s
                .objects
                .keys()
                .filter(|(k, _)| *k == kind)
                .map(|(_, id)| id)
                .collect();
            if ids.is_empty() {
                return nothing();
            }
            Command::Delete {
                kind,
                id: ids[rng.below(ids.len())].clone(),
                confirm: rng.below(3) > 0,
            }
        }
        9 => match structure(rng) {
            Some(t) if !t.wires.is_empty() => Command::DeleteAttachment {
                structure: t.id.clone(),
                set: t.wires[rng.below(t.wires.len())].set.unwrap_or(1),
                phase: None,
                confirm: true,
            },
            _ => nothing(),
        },
        10 => {
            let kinds = [Kind::Structure, Kind::Section, Kind::Jumper];
            let kind = kinds[rng.below(3)];
            let ids: Vec<&String> = s
                .objects
                .keys()
                .filter(|(k, _)| *k == kind)
                .map(|(_, id)| id)
                .collect();
            if ids.is_empty() {
                return nothing();
            }
            let id = ids[rng.below(ids.len())].clone();
            Command::Rename {
                kind,
                new_id: format!("{id}r{}", rng.below(9)),
                id,
            }
        }
        11 => {
            if line.alignments.is_empty() {
                return nothing();
            }
            let a = &line.alignments[rng.below(line.alignments.len())];
            let n = a.points.len();
            match rng.below(5) {
                0 => Command::MoveAlignmentPoint {
                    route: a.id.clone(),
                    index: rng.below(n + 1),
                    position: [rng.f() * 1000.0, rng.f() * 500.0, 500.0],
                },
                1 => Command::InsertAlignmentPoint {
                    route: a.id.clone(),
                    index: rng.below(n + 1),
                    position: [rng.f() * 1000.0, rng.f() * 500.0, 500.0],
                    point: None,
                },
                2 => Command::RemoveAlignmentPoint {
                    route: a.id.clone(),
                    index: rng.below(n + 1),
                },
                3 => match structure(rng) {
                    Some(t) => Command::TieAlignmentPoint {
                        route: a.id.clone(),
                        index: rng.below(n + 1),
                        structure: t.id,
                    },
                    None => nothing(),
                },
                _ => Command::DetachAlignmentPoint {
                    route: a.id.clone(),
                    index: rng.below(n + 1),
                },
            }
        }
        12 => match s.objects.keys().find(|(k, _)| *k == Kind::Spacer) {
            Some((_, id)) => {
                let mut sp: ohl_line::Spacer = s.objects[&(Kind::Spacer, id.clone())]
                    .value
                    .parse()
                    .unwrap();
                match rng.below(3) {
                    0 => sp.weight = -1.0,
                    1 => sp.weight = 5.0,
                    _ => sp.a.point = "nope".into(),
                }
                put(Kind::Spacer, id, &sp)
            }
            None => nothing(),
        },
        13 => match section(rng) {
            Some(sec) => Command::SetWindFactor {
                section: sec.id,
                spans: [0, rng.below(3)],
                factor: rng.f() * 2.0,
            },
            None => nothing(),
        },
        14 => match section(rng) {
            Some(sec) if !sec.span_points.is_empty() => Command::RenamePoint {
                kind: Kind::Section,
                id: sec.id,
                label: sec.span_points[0].label.clone(),
                new_label: format!("N{}", rng.below(9)),
            },
            _ => nothing(),
        },
        15 => {
            let a = command(s, rng);
            let b = command(s, rng);
            Command::Batch {
                commands: vec![a, b],
            }
        }
        // A setting (the whole way in both).
        16 => {
            let mut d = line.defaults;
            d.spacer_compression = 1000.0 + rng.below(10) as f64;
            s.defaults_command(d)
        }
        // A library file and a report (not part of the line).
        17 => put_value(
            Kind::Library,
            "cables/x.ohlc",
            library_value("cables", "x.ohlc", &format!("# {}", rng.below(99))),
        ),
        _ => match structure(rng) {
            Some(t) => Command::MoveStructure {
                id: t.id,
                position: t.position,
            },
            None => nothing(),
        },
    }
}

fn put_value(kind: Kind, id: &str, value: Value) -> Command {
    Command::Put {
        kind,
        id: id.to_owned(),
        value,
        ord: None,
    }
}

/// What the two sessions give, to compare.
fn answer<T: fmt::Debug>(r: &Result<T, SessionError>) -> String {
    match r {
        // (Which way a command went, `Applied::whole`, is what differs.)
        Ok(v) => format!("ok {v:?}")
            .replace(", whole: true", "")
            .replace(", whole: false", ""),
        Err(e) => format!("err {e:?}"),
    }
}

/// The two sessions hold the same, and the in-place one what the whole
/// path would make of its objects.
fn same(a: &Session, b: &Session, at: &str) {
    assert_eq!(a.current, b.current, "{at}: line worked on");
    assert!(a.objects == b.objects, "{at}: objects");
    assert!(a.line == b.line, "{at}: line");
    if !a.objects.is_empty() {
        let again = line_of(&a.objects).expect("valid");
        assert!(a.line == again, "{at}: line made again");
    }
    assert!(a.spatial == b.spatial, "{at}: spatial index");
    assert!(
        a.spatial == spatial::entries(&a.line, &a.grid),
        "{at}: spatial index made again"
    );
    a.check_kept().unwrap_or_else(|e| panic!("{at}: {e}"));
    if let Some(index) = &a.index {
        assert!(
            **index == ohl_line::index::LineIndex::of(&a.line),
            "{at}: reference index"
        );
    }
    for name in a.others.keys() {
        let (st, other) = (a.other(name).unwrap(), b.other(name).unwrap());
        assert!(
            st.objects == other.objects && st.line == other.line,
            "{at}: line {name}"
        );
    }
}

/// The rows of a project file that matter, times left out.
fn rows(path: &Path) -> Vec<String> {
    let conn = Connection::open(path).unwrap();
    let mut out = Vec::new();
    for (table, cols) in [
        ("model_object", "line, kind, id, ord, version, json, gone"),
        (
            "oplog",
            "seq, user, kind, command, inverse, objects, sections, undoes, undone_by, note, line",
        ),
        (
            "spatial_index",
            "rowid, line, kind, id, level, tx, ty, xmin, ymin, xmax, ymax",
        ),
    ] {
        let mut stmt = conn
            .prepare(&format!("SELECT {cols} FROM {table} ORDER BY rowid"))
            .unwrap();
        let n = stmt.column_count();
        let mut q = stmt.query([]).unwrap();
        while let Some(r) = q.next().unwrap() {
            let mut row = format!("{table}:");
            for k in 0..n {
                let v: rusqlite::types::Value = r.get(k).unwrap();
                row.push_str(&format!(" {v:?}"));
            }
            out.push(row);
        }
    }
    out
}

/// A random change of what gives the routes: an alignment added (first or
/// last), put on another route, led through others of the points or the
/// other way round, deleted alone; a route added with an alignment.
pub(crate) fn route_command(s: &Session, rng: &mut Rng) -> Command {
    let line = s.line();
    let nothing = || Command::Batch { commands: vec![] };
    if line.alignments.is_empty() || line.routes.is_empty() {
        return nothing();
    }
    let mut a = line.alignments[rng.below(line.alignments.len())].clone();
    let route = line.routes[rng.below(line.routes.len())].id.clone();
    let value = |x: &ohl_line::Alignment| serde_json::to_value(x).unwrap();
    let put_at = |a: &ohl_line::Alignment, ord: Option<i64>| Command::Put {
        kind: Kind::Alignment,
        id: a.id.clone(),
        value: value(a),
        ord,
    };
    // Some of the line's points, in their order.
    let some = |rng: &mut Rng| -> Vec<String> {
        (line.alignment_points.iter())
            .filter(|_| rng.below(2) == 0)
            .map(|p| p.id.clone())
            .collect()
    };
    let n = rng.below(1000);
    match rng.below(7) {
        0 => {
            a.id = format!("NA{n}");
            a.route = route;
            a.points = some(rng);
            put_at(&a, (rng.below(2) == 0).then_some(-1))
        }
        1 => {
            a.route = route;
            put_at(&a, None)
        }
        2 => {
            a.points = some(rng);
            put_at(&a, None)
        }
        3 => {
            a.points.reverse();
            put_at(&a, None)
        }
        4 if a.points.len() > 1 => {
            a.points.remove(rng.below(a.points.len()));
            put_at(&a, None)
        }
        5 => Command::Delete {
            kind: Kind::Alignment,
            id: a.id,
            confirm: true,
        },
        _ => {
            let r = ohl_line::Route::new(&format!("NR{n}"), "added");
            a.id = format!("NA{n}");
            a.route = r.id.clone();
            Command::Batch {
                commands: vec![
                    put_value(Kind::Route, &r.id, serde_json::to_value(&r).unwrap()),
                    put_at(&a, None),
                ],
            }
        }
    }
}

/// A random change of the settings kept as objects (session schema 7,
/// O17's C3): as a settings row (older clients, an undo of an older
/// command) or as objects, valid or not.
pub(crate) fn settings_command(s: &Session, rng: &mut Rng) -> Command {
    use ohl_line::circuits::Circuit;
    let line = s.line();
    let row = |id: &str, list: Value| Command::Put {
        kind: Kind::Meta,
        id: id.into(),
        value: serde_json::json!({ id: list }),
        ord: None,
    };
    let point = |rng: &mut Rng| {
        let with: Vec<_> = line
            .sections
            .iter()
            .filter(|s| !s.points.is_empty())
            .collect();
        let sec = with[rng.below(with.len())];
        sec.points[rng.below(sec.points.len())].clone()
    };
    let pointless = line.sections.iter().all(|s| s.points.is_empty());
    match rng.below(10) {
        6 | 7 if pointless => Command::Batch { commands: vec![] },
        0 => {
            // The circuits' row: a description changed, the order
            // changed, a circuit added (its name maybe taken) or dropped.
            let mut c = line.circuits.clone();
            if !c.is_empty() {
                let k = rng.below(c.len());
                c[k].description = format!("d{}", rng.below(100));
            }
            match rng.below(4) {
                0 if c.len() > 1 => c.swap(0, 1),
                1 => c.push(Circuit::new(
                    format!("C{}", rng.below(4)),
                    format!("N{}", rng.below(4)),
                )),
                2 if !c.is_empty() => {
                    c.remove(rng.below(c.len()));
                }
                _ => {}
            }
            row("circuits", crate::json(&c))
        }
        1 => {
            // A circuit as an object: changed, new (its system maybe
            // unknown) or deleted.
            let mut c = Circuit::new(format!("C{}", rng.below(4)), format!("N{}", rng.below(6)));
            if rng.below(3) == 0 {
                c.system = Some(if rng.below(2) == 0 { "ex220" } else { "nope" }.into());
            }
            if let Some(old) = line.circuits.get(rng.below(line.circuits.len() + 2)) {
                c = old.clone();
                c.description = format!("e{}", rng.below(100));
                if rng.below(3) == 0 {
                    return Command::Delete {
                        kind: Kind::Circuit,
                        id: c.id,
                        confirm: false,
                    };
                }
            }
            Command::Put {
                kind: Kind::Circuit,
                id: c.id.clone(),
                value: crate::json(&c),
                ord: None,
            }
        }
        2 => {
            // The systems' row: a description changed, a system added
            // (its id maybe taken) or the first dropped (refused while
            // sections use it).
            let mut v = line.systems.clone();
            match rng.below(3) {
                0 if !v.is_empty() => v[0].description = format!("s{}", rng.below(100)),
                1 if !v.is_empty() => {
                    let mut x = v[0].clone();
                    x.id = format!("x{}", rng.below(2));
                    if rng.below(4) == 0 {
                        x.id = v[0].id.clone();
                    }
                    v.push(x);
                }
                _ if !v.is_empty() => {
                    v.remove(0);
                }
                _ => {}
            }
            row("systems", crate::json(&v))
        }
        3 => {
            // A system as an object: changed, a copy, deleted.
            let Some(first) = line.systems.first() else {
                return Command::Batch { commands: vec![] };
            };
            let mut x = first.clone();
            match rng.below(3) {
                0 => x.description = format!("t{}", rng.below(100)),
                1 => x.id = format!("x{}", rng.below(2)),
                _ => {
                    let id = line.systems[rng.below(line.systems.len())].id.clone();
                    return Command::Delete {
                        kind: Kind::System,
                        id,
                        confirm: false,
                    };
                }
            }
            Command::Put {
                kind: Kind::System,
                id: x.id.clone(),
                value: crate::json(&x),
                ord: None,
            }
        }
        4 => {
            // The structure groups' row: a group added (its name maybe
            // taken or empty) or the first dropped.
            let mut g = line.structure_groups.clone();
            if rng.below(3) == 0 && !g.is_empty() {
                g.remove(0);
            } else {
                let st = &line.structures[rng.below(line.structures.len())];
                g.push(ohl_line::StructureGroup {
                    name: ["", "G1", "G2", "G3"][rng.below(4)].into(),
                    structures: vec![st.id.clone()],
                    ..Default::default()
                });
            }
            row("structure_groups", crate::json(&g))
        }
        5 => {
            // A structure group as an object: put or deleted.
            let name = format!("G{}", rng.below(3));
            if rng.below(3) == 0 {
                return Command::Delete {
                    kind: Kind::StructureGroup,
                    id: format!("group/{name}"),
                    confirm: false,
                };
            }
            let st = &line.structures[rng.below(line.structures.len())];
            let g = ohl_line::StructureGroup {
                name: name.clone(),
                description: format!("g{}", rng.below(100)),
                structures: vec![st.id.clone()],
                ..Default::default()
            };
            Command::Put {
                kind: Kind::StructureGroup,
                id: format!("group/{name}"),
                value: crate::json(&g),
                ord: None,
            }
        }
        6 => {
            // The circuit starts' row: one added (maybe twice) or dropped.
            let mut v = line.circuit_starts.clone();
            if rng.below(3) == 0 && !v.is_empty() {
                v.remove(0);
            } else {
                v.push(point(rng));
            }
            row("circuit_starts", crate::json(&v))
        }
        7 => {
            // A circuit start as an object: at a section's point, at a
            // point of none (not read), deleted; or its id not its own.
            let mut p = point(rng);
            if rng.below(4) == 0 {
                p.set = 99;
            }
            let id = format!("{}@{}", p.set, p.structure);
            match rng.below(5) {
                0 => Command::Delete {
                    kind: Kind::CircuitStart,
                    id,
                    confirm: false,
                },
                1 => Command::Put {
                    kind: Kind::CircuitStart,
                    id: "1@nowhere".into(),
                    value: crate::json(&p),
                    ord: None,
                },
                _ => Command::Put {
                    kind: Kind::CircuitStart,
                    id,
                    value: crate::json(&p),
                    ord: None,
                },
            }
        }
        8 => {
            // A circuit renamed with its sections (Project › Circuits).
            let mut after = line.clone();
            let Some(k) = (!after.circuits.is_empty()).then(|| rng.below(after.circuits.len()))
            else {
                return Command::Batch { commands: vec![] };
            };
            let old = after.circuits[k].name.clone();
            let new = format!("R{}", rng.below(3));
            after.circuits[k].name = new.clone();
            for sec in &mut after.sections {
                if sec.circuit_name == old {
                    sec.circuit_name = new.clone();
                }
            }
            crate::line_circuits_change(line, &after).unwrap_or(Command::Batch { commands: vec![] })
        }
        _ => {
            // Settings with a random command.
            Command::Batch {
                commands: vec![settings_command(s, rng), command(s, rng)],
            }
        }
    }
}

/// One random step on both sessions.
fn step(a: &mut Session, b: &mut Session, rng: &mut Rng, at: &str) {
    let user = if rng.below(4) == 0 { "ben" } else { "ana" };
    match rng.below(20) {
        // The settings kept as objects (session schema 7).
        17..=19 => {
            let c = settings_command(a, rng);
            let (x, y) = (a.apply(user, c.clone()), b.apply(user, c.clone()));
            assert_eq!(answer(&x), answer(&y), "{at}: settings {c:?}");
        }
        // Commands the whole way (O17, C1's question 7): the wind sides
        // kept through them when they change none of what the sides are
        // made of, made again in them otherwise ([`Session::check_kept`]
        // compares them with a whole remake after every step).
        14 => {
            // A settings row (Criteria › Default values, a circuit's
            // settings): the line's settings only.
            let mut d = a.line().defaults;
            d.jumper_stiffness_factor = 0.5 + rng.f();
            let c = a.defaults_command(d);
            let (x, y) = (a.apply(user, c.clone()), b.apply(user, c.clone()));
            assert_eq!(answer(&x), answer(&y), "{at}: settings row");
        }
        15 => {
            // Update library pins: library files only.
            let text = format!("x = {}", rng.below(1000));
            let changes = vec![("cables".to_owned(), "pin.ohlw".to_owned(), Some(text))];
            let stale = BTreeMap::new();
            let (x, y) = (
                a.library_pins_update("ana", &changes, &stale, "pins"),
                b.library_pins_update("ana", &changes, &stale, "pins"),
            );
            assert_eq!(answer(&x), answer(&y), "{at}: library pins");
        }
        16 => {
            // A settings row with a random command: the whole way, the
            // sides made again when the command moved what they are made
            // of.
            let mut d = a.line().defaults;
            d.jumper_exit_angle_deg = 5.0 + 10.0 * rng.f();
            let settings = a.defaults_command(d);
            let c = Command::Batch {
                commands: vec![settings, command(a, rng)],
            };
            let (x, y) = (a.apply(user, c.clone()), b.apply(user, c.clone()));
            assert_eq!(answer(&x), answer(&y), "{at}: settings row and {c:?}");
        }
        0 => {
            let (x, y) = (a.undo(user), b.undo(user));
            assert_eq!(answer(&x), answer(&y), "{at}: undo");
        }
        1 => {
            let (x, y) = (a.redo(user), b.redo(user));
            assert_eq!(answer(&x), answer(&y), "{at}: redo");
        }
        2 => {
            // Another project line: made, worked on, back.
            let name = format!("p{}", rng.below(3));
            if !a.is_line(&name) {
                let (x, y) = (
                    a.create_line("ana", &name, &a.current.clone()),
                    b.create_line("ana", &name, &b.current.clone()),
                );
                assert_eq!(answer(&x), answer(&y), "{at}: line made");
            }
            let c = command(a, rng);
            let (x, y) = (
                a.with_line(&name, |s| s.apply("ana", c.clone())),
                b.with_line(&name, |s| s.apply("ana", c.clone())),
            );
            assert_eq!(answer(&x), answer(&y), "{at}: on {name}: {c:?}");
        }
        3 => {
            // A unit of work refused after two commands: nothing stays.
            let (c1, c2) = (command(a, rng), command(a, rng));
            let run = |s: &mut Session| {
                s.unit(|s| {
                    s.apply("ana", c1.clone())?;
                    s.apply("ana", c2.clone())?;
                    Err::<(), _>(refused("refused at the end"))
                })
            };
            let (x, y) = (run(a), run(b));
            assert_eq!(answer(&x), answer(&y), "{at}: unit");
        }
        4 if rng.below(4) == 0 => {
            let last = a.last_seq().unwrap();
            let seq = last - 1 - rng.below(3) as i64;
            let (x, y) = (a.rollback_after("ana", seq), b.rollback_after("ana", seq));
            assert_eq!(answer(&x), answer(&y), "{at}: rollback after {seq}");
        }
        _ => {
            let c = command(a, rng);
            let (x, y) = (a.apply(user, c.clone()), b.apply(user, c.clone()));
            assert_eq!(answer(&x), answer(&y), "{at}: {c:?}");
        }
    }
}

fn run(line: &Line, name: &str, seeds: std::ops::RangeInclusive<u64>, steps: usize) {
    run_as(line, name, seeds, steps, false);
}

/// [`run`]; `rows`: the projects made with the settings in rows (as
/// before session schema 7), turned into objects by the commands.
fn run_as(
    line: &Line,
    name: &str,
    seeds: std::ops::RangeInclusive<u64>,
    steps: usize,
    in_rows: bool,
) {
    for seed in seeds {
        crate::setting_objects::AS_ROWS.with(|c| c.set(in_rows));
        let (pa, mut a) = open(&format!("{name}-a{seed}"), line);
        let (pb, mut b) = open(&format!("{name}-b{seed}"), line);
        crate::setting_objects::AS_ROWS.with(|c| c.set(false));
        b.set_whole_only(true);
        let mut rng = Rng(0x5DEE_CE66_D1CE_4E5B ^ seed.wrapping_mul(0x9E37_79B9));
        for k in 0..steps {
            let at = format!("{name} seed {seed} step {k}");
            step(&mut a, &mut b, &mut rng, &at);
            same(&a, &b, &at);
        }
        drop((a, b));
        assert_eq!(rows(&pa), rows(&pb), "{name} seed {seed}: the files");
    }
    let [done, whole, refused] = crate::in_place::COUNTS.with(|c| *c.borrow());
    eprintln!("{name}: {done} in place, {whole} the whole way, {refused} refused");
    assert!(
        done > 100 && refused > 20,
        "{name}: {done} in place, {refused} refused"
    );
}

#[test]
fn in_place_equals_the_whole_way_on_random_commands() {
    run(&rich(), "rich", 1..=8, 150);
    // The wind sides were kept through commands the whole way and made
    // again in them, each compared with a whole remake (question 7).
    let [kept, remade] = crate::in_place::SIDES_THROUGH.with(|c| *c.borrow());
    eprintln!(
        "rich: wind sides kept through {kept}, made again in {remade} commands the whole way"
    );
    assert!(kept > 5 && remade > 5, "kept {kept}, made again {remade}");
}

/// The settings in rows (projects before session schema 7) turned into
/// objects by random commands: the same answers, objects, lines and files
/// in place and the whole way.
#[test]
fn settings_rows_turned_into_objects_on_random_commands() {
    run_as(&rich(), "rows", 1..=6, 150, true);
}

/// A project with its settings in rows reads the same line as one with
/// them as objects; the first change of a list turns its row into
/// objects (one command, the whole way), the next goes in place.
#[test]
fn settings_rows_read_as_objects() {
    let mut line = rich();
    line.circuits = vec![
        ohl_line::circuits::Circuit::new("Example 1", "Example 1"),
        ohl_line::circuits::Circuit::new("Branch", "Branch"),
    ];
    crate::setting_objects::AS_ROWS.with(|c| c.set(true));
    let (_, mut rows) = open("rows-read", &line);
    crate::setting_objects::AS_ROWS.with(|c| c.set(false));
    let (_, mut objects) = open("objects-read", &line);
    assert_eq!(rows.line(), objects.line());
    assert!(rows.objects.contains_key(&(Kind::Meta, "circuits".into())));
    assert!(
        !objects
            .objects
            .contains_key(&(Kind::Meta, "circuits".into()))
    );
    assert!(
        objects
            .objects
            .contains_key(&(Kind::Circuit, "Branch".into()))
    );
    let mut after = rows.line().clone();
    after.circuits[1].description = "the branch".into();
    let first = rows
        .apply("ana", crate::line_settings_change(rows.line(), &after))
        .unwrap();
    assert!(first.whole, "the row turned into objects");
    assert!(!rows.objects.contains_key(&(Kind::Meta, "circuits".into())));
    assert_eq!(rows.line(), &after);
    after.circuits[0].description = "the first".into();
    let next = rows
        .apply("ana", crate::line_settings_change(rows.line(), &after))
        .unwrap();
    assert!(!next.whole, "a circuit changed in place");
    assert_eq!(next.objects, vec![(Kind::Circuit, "Example 1".to_owned())]);
    assert!(next.sections.is_empty());
    assert_eq!(rows.line(), &after);
    rows.check_kept().unwrap();
    // Undone: the description back, in place; the turn into objects undone
    // the whole way, the row back.
    assert!(!rows.undo("ana").unwrap().whole);
    assert!(rows.undo("ana").unwrap().whole);
    assert!(rows.objects.contains_key(&(Kind::Meta, "circuits".into())));
    assert_eq!(rows.line(), objects.line());
    rows.check_kept().unwrap();
    // A row put as the objects are: a change of nothing, logged (as a
    // row put the same before), never refused as empty.
    let same = Command::Put {
        kind: Kind::Meta,
        id: "circuits".into(),
        value: serde_json::json!({ "circuits": objects.line().circuits }),
        ord: None,
    };
    let applied = objects.apply("ana", same).unwrap();
    assert!(!applied.whole && applied.sections.is_empty());
    assert_eq!(objects.line(), rows.line());
    objects.check_kept().unwrap();
}

/// O17, C3's question 17: random commands (in place, the whole way,
/// settings, library files, refused), each in a unit held for a larger
/// unit of the store; about half of those units then not kept by the store
/// (its savepoint rolled back, as after the network server's failed
/// commit) and put back in memory from their journals — or, after a
/// command the whole way, the project read again. After every step the
/// session holds what the project read again from its file holds: the
/// objects, the line, the spatial and reference indexes, the wind sides
/// (`check_kept`), the log.
#[test]
fn a_unit_not_kept_is_put_back_as_the_project_read_again() {
    let mut put_back = 0usize;
    let mut read_again = 0usize;
    for seed in 1..=6u64 {
        let (path, mut a) = open(&format!("held{seed}"), &rich());
        let mut rng = Rng(0x2545_F491_4F6C_DD1D ^ seed.wrapping_mul(0x9E37_79B9));
        for k in 0..150 {
            let at = format!("held seed {seed} step {k}");
            // (The index by place is brought back too.)
            a.ensure_places();
            let c = match rng.below(12) {
                0 => settings_command(&a, &mut rng),
                10 | 11 => route_command(&a, &mut rng),
                1 => Command::Batch {
                    commands: vec![
                        put_value(
                            Kind::Library,
                            "cables/pin.ohlw",
                            crate::library_value(
                                "cables",
                                "pin.ohlw",
                                &format!("x = {}", rng.below(1000)),
                            ),
                        ),
                        command(&a, &mut rng),
                    ],
                },
                _ => command(&a, &mut rng),
            };
            let keep = rng.below(2) == 0;
            a.conn.savepoint("ohl_server_test").unwrap();
            let r = a.atomically_held(|s| s.apply("ana", c.clone()));
            if keep {
                a.conn.release("ohl_server_test").unwrap();
                continue;
            }
            // (Undone and ended.)
            a.conn.roll_back_to("ohl_server_test").unwrap();
            if let Ok((_, held)) = r {
                let in_place = held.in_place();
                match a.put_back(held) {
                    Ok(()) => {
                        assert!(in_place, "{at}");
                        put_back += 1;
                    }
                    Err(_) => {
                        assert!(!in_place, "{at}");
                        read_again += 1;
                        a = Session::open(&path).unwrap();
                    }
                }
            }
            let fresh = Session::open(&path).unwrap();
            assert!(a.objects == fresh.objects, "{at}: objects ({c:?})");
            assert!(a.line == fresh.line, "{at}: line ({c:?})");
            assert!(a.spatial == fresh.spatial, "{at}: spatial index");
            a.check_kept().unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(a.last_seq().unwrap(), fresh.last_seq().unwrap(), "{at}");
        }
    }
    eprintln!("held: {put_back} put back from their journals, {read_again} read again");
    assert!(
        put_back > 100 && read_again > 5,
        "{put_back} / {read_again}"
    );
}

/// The reference index shared with a program holding the line resolved
/// (2026-12-20): random commands applied while the index taken before
/// each is held; the one held stays the index of the line it was taken
/// with, the session's is the index of its line now (copied before the
/// change, never changed behind the holder's back).
#[test]
fn an_index_held_elsewhere_is_never_changed_behind_its_back() {
    let (_, mut a) = open("shared-index", &rich());
    let mut rng = Rng(0x5DEE_CE66_D1CE_4E5B);
    let mut changed = 0;
    for k in 0..400 {
        let before = a.line().clone();
        let held = a.line_index_shared();
        let c = command(&a, &mut rng);
        let _ = a.apply("ana", c);
        if let Some(held) = &held {
            assert!(
                **held == ohl_line::index::LineIndex::of(&before),
                "step {k}: held"
            );
        }
        if let Some(now) = a.line_index_made() {
            assert!(
                *now == ohl_line::index::LineIndex::of(a.line()),
                "step {k}: now"
            );
            if held.as_deref().is_some_and(|h| h != now) {
                changed += 1;
            }
        }
    }
    // (Most commands move objects: their index the same.)
    assert!(changed >= 5, "{changed}");
}
