// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tables' rows: the objects' values as text, the defaults shown, a
//! new row's cells.

use super::*;

/// The sets of the wire points string `x` of `s` holds (through its
/// wire's component), in order.
pub(super) fn string_sets(s: &Structure, x: &ohl_line::InsulatorString) -> Vec<u32> {
    s.component(&x.wire)
        .wires
        .iter()
        .filter_map(|&i| s.wires[i].set)
        .collect()
}

/// Shows the values used where an object leaves a value to its default
/// (dimmed; left unset on Apply unless typed in): a section's electrical
/// system from its conductor path and the weather cases it is drawn in, a
/// strain string's estimated weight, a jumper's bundle (from its section),
/// bending stiffness (estimated from its cable) and clamp exit angles.
pub(super) fn defaults(kind: TableKind, model: &Model, case: usize, rows: &mut [Row]) {
    let line = &model.line;
    let set = |row: &mut Row, c: usize, text: String| {
        if row.cells[c].is_empty() || row.defaulted.get(c).copied().unwrap_or(false) {
            row.cells[c] = text;
            row.defaulted.resize(row.cells.len(), false);
            row.defaulted[c] = true;
        }
    };
    match kind {
        TableKind::Sections => {
            // The system of a conductor path: that of any of its sections.
            let mut system: std::collections::HashMap<&str, String> =
                std::collections::HashMap::new();
            for path in ohl_line::electrical::conductor_paths(line) {
                let given = path
                    .iter()
                    .find_map(|id| line.section_by_id(id).and_then(|s| s.system.clone()));
                if let Some(g) = given {
                    for id in &path {
                        if let Some(s) = line.section_by_id(id) {
                            system.insert(s.id.as_str(), g.clone());
                        }
                    }
                }
            }
            let shown: Vec<String> = model
                .shown(case)
                .iter()
                .filter_map(|k| model.cases.get(*k))
                .map(|c| c.case.name.clone())
                .collect();
            for row in rows.iter_mut() {
                set(
                    row,
                    TableKind::Sections.column("system"),
                    system
                        .get(row.key.as_str())
                        .cloned()
                        .unwrap_or_else(|| "earthed".into()),
                );
                set(
                    row,
                    TableKind::Sections.column("display cases"),
                    shown.join("; "),
                );
                // A bundle not turned: 0°.
                if row.cells[5].trim().parse::<u32>().is_ok_and(|n| n > 1) {
                    set(
                        row,
                        TableKind::Sections.column("bundle angle °"),
                        "0".into(),
                    );
                }
            }
        }
        TableKind::Strings => {
            // Weights estimated for strain strings given without one.
            let mut weight: std::collections::HashMap<(&str, String), f64> =
                std::collections::HashMap::new();
            if let Some(solved) = model.cases.get(case) {
                for shape in &solved.shapes {
                    let Some(sec) = line.section_by_id(&shape.section) else {
                        continue;
                    };
                    for ((p, w), strings) in sec
                        .points
                        .iter()
                        .zip(&shape.estimated_weights)
                        .zip(&shape.strings)
                    {
                        if let (Some(w), [x]) = (w, strings.as_slice()) {
                            weight.insert((p.structure.as_str(), x.label.clone()), *w);
                        }
                    }
                }
            }
            // A strain string's weight estimated in a solve of its section,
            // which is not worked on (a tower shared with a route worked
            // on): said, never 0.
            let mut unknown: std::collections::HashSet<(&str, &str)> = Default::default();
            if let Some(part) = model.worked_part() {
                let listed: std::collections::HashSet<&str> = rows
                    .iter()
                    .map(|r| r.key.split_once('\t').map_or(r.key.as_str(), |(s, _)| s))
                    .collect();
                for sec in line
                    .sections
                    .iter()
                    .filter(|s| !part.sections.contains(&s.id) && model.not_worked(&s.id, case))
                {
                    for p in sec
                        .points
                        .iter()
                        .filter(|p| listed.contains(p.structure.as_str()))
                    {
                        let Some(st) = line.structure(&p.structure) else {
                            continue;
                        };
                        let Some(wire) = st.wire_at_set(p.set).map(|w| w.label.as_str()) else {
                            continue;
                        };
                        unknown.extend(
                            st.strings
                                .iter()
                                .filter(|x| x.wire == wire && x.weight == 0.0)
                                .filter(|x| line.is_dead_end(st, &x.wire))
                                .map(|x| (st.id.as_str(), x.label.as_str())),
                        );
                    }
                }
            }
            for row in rows.iter_mut() {
                let (structure, label) = row.key.split_once('\t').unwrap_or((&row.key, ""));
                if unknown.contains(&(structure, label)) {
                    row.cells[6].clear();
                    set(row, 6, crate::worked_part::NOT_CALCULATED.to_owned());
                    continue;
                }
                if let Some(w) = weight.get(&(structure, label.to_owned())).copied() {
                    let w = f(w, 1);
                    row.cells[6].clear();
                    set(row, 6, w);
                }
            }
        }
        TableKind::Jumpers => {
            // C3's question 24: the wires as their routes' library sets read
            // them, by jumper; made once (2026-12-29; before, for each row).
            let mut wires: std::collections::HashMap<&str, String> =
                std::collections::HashMap::new();
            if line.route_libraries.has_wires() {
                for (j, wire) in line.jumpers.iter().zip(line.route_wires().jumpers) {
                    wires.entry(j.id.as_str()).or_insert(wire);
                }
            }
            for row in rows.iter_mut() {
                let Some(j) = line.jumper_by_id(&row.key) else {
                    continue;
                };
                let b = line.jumper_bundle(j);
                set(row, 7, b.count.to_string());
                if b.count > 1 {
                    set(row, 8, b.spacing.map_or(String::new(), |v| f(v, 3)));
                }
                let wire = wires.get(j.id.as_str()).unwrap_or(&j.cable);
                // Its route's default values, where that has its own.
                let (own, _) = model.jumper_defaults(j);
                if let Some(c) = model.library.get(wire) {
                    set(
                        row,
                        9,
                        f(ohl_line::jumper::jumper_bending_stiffness(j, c, &own), 1),
                    );
                }
                set(row, 10, f(own.jumper_stiffness_factor, 2));
                let angle = f(own.jumper_exit_angle_deg, 1);
                set(row, 11, angle.clone());
                set(row, 12, angle);
            }
        }
        TableKind::WeatherCases => {
            let q = f(model.line.defaults.air_density_factor, 3);
            for row in rows.iter_mut() {
                set(row, W_Q, q.clone());
            }
        }
        _ => {}
    }
}

impl TableKind {
    /// The table's rows; with `scope` (the routes worked on), the
    /// structures, strings, sections and jumpers of other routes are not
    /// made (the rest are kept by [`TableKind::rows_counted`]): on a line
    /// of 12 000 pylons a whole table's rows take 15–90 s.
    pub(super) fn own_rows(
        self,
        model: &Model,
        case: usize,
        scope: Option<&crate::model::Scope>,
    ) -> Vec<Row> {
        let line = &model.line;
        let structure_on = |id: &str| scope.is_none_or(|s| s.structures.contains(id));
        let section_on = |id: &str| scope.is_none_or(|s| s.sections.contains(id));
        let jumper_on = |id: &str| scope.is_none_or(|s| s.jumpers.contains(id));
        // The sections through each wire point and each structure, the
        // structures' routes and the sections' ends: made once for the
        // tables that show them (O17 phase W's question 27: not for every
        // table, nor searched for each row).
        let mut through: std::collections::HashMap<(&str, u32), usize> =
            std::collections::HashMap::new();
        let mut at_structure: std::collections::HashMap<&str, usize> =
            std::collections::HashMap::new();
        if matches!(self, TableKind::Structures | TableKind::Strings) {
            for s in &line.sections {
                for p in &s.points {
                    *through.entry((p.structure.as_str(), p.set)).or_default() += 1;
                }
                let mut ids: Vec<&str> = s.points.iter().map(|p| p.structure.as_str()).collect();
                ids.sort_unstable();
                ids.dedup();
                for id in ids {
                    *at_structure.entry(id).or_default() += 1;
                }
            }
        }
        // (The line's structure routes as [`Model::routes_of`] keeps them
        // for the line's version.)
        let routes_of =
            matches!(self, TableKind::Structures | TableKind::Routes).then(|| model.routes_of());
        let searched_routes = crate::kept::searched().then(|| line.structure_routes());
        let no_routes = std::collections::BTreeMap::new();
        let on_routes = searched_routes
            .as_ref()
            .or(routes_of.as_ref().map(|r| &r.structures))
            .unwrap_or(&no_routes);
        let ends = if self == TableKind::Strings {
            dead_end_sets(line)
        } else {
            Default::default()
        };
        // The load case library's names: a group ticking a case not there
        // is said in the load cases column (2026-11-14).
        let known = (self == TableKind::Structures)
            .then(|| crate::load_case_sets::library_names(model).ok())
            .flatten();
        let stands_on = match self {
            TableKind::Structures => crate::stands_on::table_words(line, model),
            _ => Default::default(),
        };
        // Every structure's groups and cases, resolved once (2026-11-15).
        let sets = (self == TableKind::Structures).then(|| line.case_sets());
        // Each case's solved shapes by section, made when first asked.
        let shapes_of = ShapesOf::new(model);
        let mut rows: Vec<Row> = match self {
            TableKind::Structures => line
                .structures
                .iter()
                .filter(|s| structure_on(&s.id))
                .map(|s| Row {
                    // Routes from the alignments: dimmed.
                    defaulted: if s.routes.is_empty() {
                        let mut d = vec![false; STRUCTURES.len()];
                        d[TableKind::Structures.column("routes")] = true;
                        d
                    } else {
                        Vec::new()
                    },
                    key: s.id.clone(),
                    select: Selection::Structure(s.id.clone()),
                    cells: vec![
                        s.id.clone(),
                        s.structure_type.clone().unwrap_or_default(),
                        s.extension.clone().unwrap_or_default(),
                        f(s.orientation_deg, 3),
                        f(s.position[0], 3),
                        f(s.position[1], 3),
                        f(s.position[2], 3),
                        s.sets().count().to_string(),
                        at_structure
                            .get(s.id.as_str())
                            .copied()
                            .unwrap_or(0)
                            .to_string(),
                        if s.routes.is_empty() {
                            on_routes.get(&s.id).cloned().unwrap_or_default().join(", ")
                        } else {
                            s.routes.join(", ")
                        },
                        s.description.clone(),
                        s.soil_resistivity_ohm_m
                            .map(|r| f(r, 3))
                            .unwrap_or_default(),
                        s.earthing_resistance_ohm
                            .map(|r| f(r, 3))
                            .unwrap_or_default(),
                        // What it stands on (decided 2026-12-23).
                        (s.foundation.as_ref())
                            .and_then(|f| f.foundation_type.clone())
                            .unwrap_or_default(),
                        (s.foundation.as_ref())
                            .and_then(|f| f.ground.clone())
                            .unwrap_or_default(),
                        stands_on.get(&s.id).cloned().unwrap_or_default(),
                        // Its local conditions (decided 2026-11-03).
                        s.local.wind_static.map(|v| f(v, 3)).unwrap_or_default(),
                        s.local.wind_clearance.map(|v| f(v, 3)).unwrap_or_default(),
                        s.local.wire_ice.map(|v| f(v, 3)).unwrap_or_default(),
                        s.local
                            .structure_ice
                            .map(|v| f(v * 1000.0, 1))
                            .unwrap_or_default(),
                        s.local
                            .snow_ground
                            .map(|v| f(v / 1000.0, 3))
                            .unwrap_or_default(),
                        s.local.snow_altitude.map(|v| f(v, 1)).unwrap_or_default(),
                        s.local.wind_study.map(|v| f(v, 1)).unwrap_or_default(),
                        sets.as_ref().map_or_else(String::new, |sets| {
                            crate::load_case_sets::cell(sets, s, known.as_deref())
                        }),
                    ],
                })
                .collect(),
            TableKind::Routes => {
                let views = line.alignment_views();
                let (sections, _) = line.wire_routes();
                line.routes
                    .iter()
                    .map(|r| {
                        let on: Vec<&str> = views
                            .iter()
                            .filter(|a| a.route == r.id)
                            .map(|a| a.id.as_str())
                            .collect();
                        Row {
                            defaulted: Vec::new(),
                            key: r.id.clone(),
                            select: Selection::None,
                            cells: vec![
                                r.id.clone(),
                                r.name.clone(),
                                on.join(", "),
                                on_routes
                                    .values()
                                    .filter(|rs| rs.contains(&r.id))
                                    .count()
                                    .to_string(),
                                sections
                                    .values()
                                    .filter(|rs| rs.contains(&r.id))
                                    .count()
                                    .to_string(),
                                r.description.clone(),
                            ],
                        }
                    })
                    .collect()
            }
            TableKind::Sections => line
                .sections
                .iter()
                .filter(|s| section_on(&s.id))
                .map(|s| {
                    let shapes_of = &shapes_of;
                    let (condition, value) = match &s.stringing {
                        Stringing::Tension {
                            horizontal_tension, ..
                        } => (
                            "tension".to_owned(),
                            format!("{} kN", f(horizontal_tension / 1000.0, 2)),
                        ),
                        Stringing::CatenaryConstant { constant, .. } => (
                            "catenary constant".to_owned(),
                            format!("{} m", f(*constant, 1)),
                        ),
                        Stringing::Sag { sag, span, .. } => (
                            span.map_or("sag, ruling span".into(), |k| {
                                format!("sag, span {}", k + 1)
                            }),
                            format!("{} m", f(*sag, 3)),
                        ),
                        Stringing::UnstressedLengths { lengths, .. } => {
                            (format!("{} lengths", lengths.len()), String::new())
                        }
                    };
                    // A value that holds after creep or after load says so.
                    let condition = match s.stringing.condition() {
                        ohl_line::StrungAt::Initial => condition,
                        held => format!("{condition}, {}", held.label()),
                    };
                    // Per case its shape; none: not solved in it (Properties
                    // of its spans says why).
                    let in_cases: Vec<Option<&ohl_line::solve::SectionShape>> = model
                        .section_cases(&s.id, case)
                        .into_iter()
                        .filter_map(|k| {
                            let shape = shapes_of.shape(k, &s.id);
                            let failed = || {
                                (model.solved(k))
                                    .is_some_and(|c| c.unsolved.iter().any(|(id, _)| *id == s.id))
                            };
                            (shape.is_some() || failed()).then_some(shape)
                        })
                        .collect();
                    let shapes = || in_cases.iter().flatten();
                    Row {
                        defaulted: Vec::new(),
                        key: s.id.clone(),
                        select: Selection::Span {
                            section: s.id.clone(),
                            span: 0,
                        },
                        cells: vec![
                            s.id.clone(),
                            s.cable.clone(),
                            s.circuit_name.clone(),
                            s.phase_label.clone(),
                            s.system.clone().unwrap_or_default(),
                            s.bundle.to_string(),
                            s.bundle_spacing.map_or(String::new(), |v| f(v, 3)),
                            s.bundle_rotation_deg.map_or(String::new(), |v| f(v, 1)),
                            if s.stringing.clipped() {
                                "clipped in".into()
                            } else {
                                "in the blocks".into()
                            },
                            condition,
                            value,
                            f(s.stringing.temperature(), 1),
                            // The initial tension worked back: drawn for
                            // the rows shown only (roadmap O22 item 3).
                            String::new(),
                            s.points.iter().map(point).collect::<Vec<_>>().join(", "),
                            s.display_cases.join("; "),
                            s.display_temperature_c
                                .map_or(String::new(), |t| t.to_string()),
                            // One value per display case; a case where a
                            // span's tension exceeds the wire's RTS says so
                            // (decided 2026-10-22).
                            in_cases
                                .iter()
                                .filter_map(|x| {
                                    let Some(x) = x else {
                                        return Some(NOT_SOLVED.to_owned());
                                    };
                                    let sp = x.spans.first()?;
                                    let over = if ohl_line::solve::above_rts(x) {
                                        " (above RTS)"
                                    } else {
                                        ""
                                    };
                                    Some(format!("{}{over}", f(sp.horizontal_tension / 1000.0, 2)))
                                })
                                .collect::<Vec<_>>()
                                .join(" / "),
                            in_cases
                                .iter()
                                .map(|x| {
                                    x.map_or(NOT_SOLVED.to_owned(), |x| {
                                        f(x.spans.iter().map(|sp| sp.sag).fold(0.0, f64::max), 3)
                                    })
                                })
                                .collect::<Vec<_>>()
                                .join(" / "),
                            s.calculation.label().to_owned(),
                            // Its bimetallic model (roadmap O22 item 1);
                            // the default past the knee in a case drawn.
                            crate::wire_models::cell(
                                crate::wire_models::model_of(model, &s.cable),
                                shapes().any(|x| {
                                    x.flags.iter().any(|f| crate::wire_models::is_past_knee(f))
                                }),
                            ),
                            s.color.clone().unwrap_or_default(),
                            s.description.clone(),
                            s.wind_factors_text(),
                            s.ice_factors_text(),
                            // When its wires were scanned (decided
                            // 2026-12-08), as last read.
                            model.scan_times.get(&s.id).cloned().unwrap_or_default(),
                        ],
                    }
                })
                .collect(),
            TableKind::Strings => line
                .structures
                .iter()
                .filter(|s| structure_on(&s.id))
                .flat_map(|s| {
                    let (through, ends) = (&through, &ends);
                    // The structure as stored, found once (not for each
                    // of its strings).
                    let stored = model.stored_line().and_then(|l| l.structure(&s.id));
                    let deflection = ["deflection mm", "deflection load N"].map(|c| self.column(c));
                    s.strings.iter().map(move |x| {
                        let sets = string_sets(s, x);
                        let dead_end = if crate::kept::searched() {
                            line.is_dead_end(s, &x.wire)
                        } else {
                            is_dead_end(ends, s, &x.wire)
                        };
                        // Limits its insulator gives (not its own): dimmed.
                        let own = stored.and_then(|o| o.string(&x.label));
                        // A post's compression likewise: written back as its
                        // own, what the rating is would be left out.
                        let push_inherited =
                            x.compression.is_some() && own.is_some_and(|o| o.compression.is_none());
                        let own = own.map(|o| o.limits());
                        let (l, given) = (x.limits(), own.unwrap_or(x.limits()));
                        let inherited = [
                            l.max_load.is_some() && given.max_load.is_none(),
                            l.max_swing_deg.is_some() && given.max_swing_deg.is_none(),
                            l.max_swing_across_deg.is_some()
                                && given.max_swing_across_deg.is_none(),
                            l.max_swing_along_deg.is_some() && given.max_swing_along_deg.is_none(),
                        ];
                        let limit = |v: Option<f64>, d: usize| v.map_or(String::new(), |v| f(v, d));
                        // What its ratings are (decided 2026-12-09, the
                        // eighth round's question 5): its own as stated (written back as
                        // is), else the kind it takes with its assembly's, dimmed.
                        let own_ratings = stored
                            .and_then(|o| o.string(&x.label))
                            .map_or(x.ratings, |o| o.ratings);
                        let ratings_inherited = x.ratings.is_some() && own_ratings.is_none();
                        // Its deflection likewise.
                        let bent_inherited = x.deflection.is_some()
                            && stored
                                .and_then(|o| o.string(&x.label))
                                .is_some_and(|o| o.deflection.is_none());
                        Row {
                            // Not flagged: from where it is.
                            defaulted: (0..super::columns::STRINGS.len())
                                .map(|c| {
                                    (c == 9 && !x.strain)
                                        || (11..15).contains(&c) && inherited[c - 11]
                                        || c == 15 && ratings_inherited
                                        || c == 8 && push_inherited
                                        || deflection.contains(&c) && bent_inherited
                                })
                                .collect(),
                            key: format!("{}\t{}", s.id, x.label),
                            select: match sets.first() {
                                Some(&set) => Selection::Attachment {
                                    structure: s.id.clone(),
                                    set,
                                },
                                None => Selection::Structure(s.id.clone()),
                            },
                            cells: vec![
                                s.id.clone(),
                                x.label.clone(),
                                x.top.clone(),
                                x.wire.clone(),
                                sets.iter()
                                    .map(u32::to_string)
                                    .collect::<Vec<_>>()
                                    .join(" "),
                                s.string_length(x).map_or(String::new(), |l| f(l, 3)),
                                f(x.weight, 1),
                                x.insulator.clone().unwrap_or_default(),
                                x.compression.map_or(String::new(), |c| f(c, 0)),
                                if dead_end { "strain" } else { "suspension" }.into(),
                                if x.wind_area > 0.0 {
                                    f(x.wind_area, 3)
                                } else {
                                    String::new()
                                },
                                limit(l.max_load, 0),
                                limit(l.max_swing_deg, 2),
                                limit(l.max_swing_across_deg, 2),
                                limit(l.max_swing_along_deg, 2),
                                own_ratings
                                    .or(x.ratings)
                                    .map_or(String::new(), |k| k.as_str().replace('_', " ")),
                                limit(x.exit_angle_deg, 2),
                                limit(x.exit_direction_deg, 2),
                                limit(x.deflection.map(|d| d.by * 1000.0), 2),
                                limit(x.deflection.map(|d| d.under), 0),
                                sets.iter()
                                    .map(|set| {
                                        through.get(&(s.id.as_str(), *set)).copied().unwrap_or(0)
                                    })
                                    .sum::<usize>()
                                    .to_string(),
                                x.description.clone(),
                            ],
                        }
                    })
                })
                .collect(),
            TableKind::Jumpers => line
                .jumpers
                .iter()
                .filter(|j| jumper_on(&j.id))
                .map(|j| Row {
                    defaulted: Vec::new(),
                    key: j.id.clone(),
                    select: Selection::Jumper(j.id.clone()),
                    cells: vec![
                        j.id.clone(),
                        end_text(&j.from),
                        end_text(&j.to),
                        j.cable.clone(),
                        j.length.map_or(String::new(), |v| f(v, 3)),
                        j.sag.map_or(String::new(), |v| f(v, 3)),
                        f(j.temperature, 1),
                        j.bundle.map_or(String::new(), |v| v.to_string()),
                        j.bundle_spacing.map_or(String::new(), |v| f(v, 3)),
                        j.bending_stiffness.map_or(String::new(), |v| f(v, 1)),
                        j.stiffness_factor.map_or(String::new(), |v| f(v, 2)),
                        j.angle_from_deg.map_or(String::new(), |v| f(v, 1)),
                        j.angle_to_deg.map_or(String::new(), |v| f(v, 1)),
                        if j.rigid { "yes" } else { "no" }.into(),
                        clamps_text(j),
                        j.description.clone(),
                    ],
                })
                .collect(),
            TableKind::Systems => line
                .systems
                .iter()
                .enumerate()
                .map(|(k, s)| Row {
                    defaulted: {
                        let column = |name| TableKind::Systems.column(name);
                        let (codes, colour, insulation) =
                            (column("line codes"), column("colour"), column("insulation"));
                        (0..=codes.max(colour).max(insulation))
                            .map(|c| {
                                (c == codes && s.phases.iter().all(|p| p.code.is_none()))
                                    || (c == colour && s.color.is_none())
                                    || (c == insulation && s.insulation_level.is_none())
                            })
                            .collect()
                    },
                    key: s.id.clone(),
                    select: Selection::None,
                    cells: vec![
                        s.id.clone(),
                        s.name.clone(),
                        match s.kind {
                            ohl_line::electrical::SystemKind::Ac => "AC".into(),
                            ohl_line::electrical::SystemKind::Dc => "DC".into(),
                        },
                        f(s.voltage_kv, 1),
                        s.highest_voltage_kv.map_or(String::new(), |v| f(v, 1)),
                        s.insulation().as_str().to_owned(),
                        s.frequency_hz.map_or(String::new(), |v| f(v, 1)),
                        s.phases
                            .iter()
                            .map(|p| p.label.clone())
                            .collect::<Vec<_>>()
                            .join(" "),
                        (0..s.phases.len())
                            .map(|p| s.line_code(p))
                            .collect::<Vec<_>>()
                            .join(" "),
                        line.system_color(k),
                        line.sections
                            .iter()
                            .filter(|x| x.system.as_deref() == Some(s.id.as_str()))
                            .count()
                            .to_string(),
                        s.description.clone(),
                        s.owner.clone(),
                        s.number.clone(),
                        s.current_a.map_or(String::new(), |v| f(v, 1)),
                    ],
                })
                .collect(),
            TableKind::ConductorPaths => circuit_rows(line),
            TableKind::Circuits => circuit_list_rows(line),
            TableKind::Alignments => line
                .alignments
                .iter()
                .enumerate()
                .map(|(k, a)| Row {
                    defaulted: Vec::new(),
                    key: a.id.clone(),
                    select: a.points.first().map_or(Selection::None, |p| {
                        Selection::AlignmentPoint { id: p.clone() }
                    }),
                    cells: vec![
                        a.id.clone(),
                        a.name.clone(),
                        a.route.clone(),
                        (k + 1).to_string(),
                        a.points.len().to_string(),
                        a.description.clone(),
                        if a.start_station == 0.0 {
                            String::new()
                        } else {
                            a.start_station.to_string()
                        },
                        ohl_line::stationing::equations_text(&a.station_equations),
                    ],
                })
                .collect(),
            TableKind::AlignmentPoints => point_rows(line),
            TableKind::Insulators => insulator_rows(model),
            TableKind::StringShapes => string_shape_rows(model),
            TableKind::WeatherCases => model
                .cases
                .iter()
                .enumerate()
                .map(|(k, c)| Row {
                    defaulted: Vec::new(),
                    key: k.to_string(),
                    select: Selection::None,
                    cells: weather_cells(&c.case, k + 1, model.line.defaults.air_density_factor),
                })
                .collect(),
            TableKind::Spacers => spacer_rows(model, case),
            TableKind::LoadTypes => load_type_rows(model),
            TableKind::SpanObjects => span_object_rows(model),
        };
        defaults(self, model, case, &mut rows);
        rows
    }

    /// A new row's cells, before anything is typed.
    pub fn new_row(self, model: &Model, case: usize, added: &[Vec<String>]) -> Vec<String> {
        let line = &model.line;
        let n = self.columns().len();
        let mut cells = vec![String::new(); n];
        let taken_after = |ids: Vec<&str>, like: &str| {
            let added_ids: Vec<&str> = added.iter().map(|r| r[0].as_str()).collect();
            crate::editors::next_id(ids.into_iter().chain(added_ids), like)
        };
        match self {
            TableKind::Structures => {
                cells[0] = taken_after(
                    line.structures.iter().map(|s| s.id.as_str()).collect(),
                    line.structures.last().map_or("T0", |s| s.id.as_str()),
                );
                cells[3] = "0".into();
            }
            TableKind::Sections => {
                cells[0] = taken_after(
                    line.sections.iter().map(|s| s.id.as_str()).collect(),
                    line.sections.last().map_or("S0", |s| s.id.as_str()),
                );
                let like = SectionForm::new_through(model, case, Vec::new(), None);
                cells[1] = like.cable;
                cells[2] = like.circuit;
                cells[3] = like.phase_label;
                cells[4] = like.system.unwrap_or_default();
                cells[5] = like.bundle.to_string();
                cells[6] = f(like.spacing, 3);
                let col = |n: &str| TableKind::Sections.column(n);
                cells[col("status")] = "in the blocks".into();
                cells[col("calculation")] = ohl_line::condition::Calculation::default().label();
                cells[col("condition")] = "tension".into();
                cells[col("value")] = "20".into();
                cells[col("temp °C")] = "15".into();
            }
            TableKind::Strings => {
                cells[9] = "suspension".into();
            }
            TableKind::Jumpers => {
                cells[0] = taken_after(
                    line.jumpers.iter().map(|j| j.id.as_str()).collect(),
                    line.jumpers.last().map_or("J0", |j| j.id.as_str()),
                );
                cells[6] = "15".into();
                cells[13] = "no".into();
            }
            // Conductor paths follow the connections: no rows of their own.
            TableKind::ConductorPaths => {}
            TableKind::Circuits => {
                cells[0] = taken_after(line.circuits.iter().map(|c| c.id.as_str()).collect(), "C0");
                if !line.circuits.iter().any(|c| c.name == cells[0]) {
                    cells[1] = cells[0].clone();
                }
            }
            TableKind::Routes => {
                let mut taken = line.clone();
                for r in added {
                    taken.routes.push(ohl_line::Route::new(&r[0], ""));
                }
                cells[0] = crate::editors::free_route_id(&taken);
            }
            TableKind::Systems => {
                cells[0] = taken_after(
                    line.systems.iter().map(|s| s.id.as_str()).collect(),
                    "system-0",
                );
                cells[self.column("kind")] = "AC".into();
                cells[self.column("Hz")] = "50".into();
                cells[self.column("phases")] = "L1 L2 L3".into();
            }
            TableKind::Alignments => {
                let mut taken = line.clone();
                for r in added {
                    taken
                        .alignments
                        .push(ohl_line::Alignment::new(&r[0], "", Vec::new()));
                }
                cells[0] = crate::editors::free_alignment_id(&taken);
                // The one route worked on, else the only one.
                cells[2] = model
                    .one_work_route()
                    .map(str::to_owned)
                    .filter(|w| line.routes.iter().any(|r| &r.id == w))
                    .or_else(|| match &line.routes[..] {
                        [only] => Some(only.id.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                cells[3] = (line.alignments.len() + added.len() + 1).to_string();
            }
            TableKind::AlignmentPoints => {
                // At the end of the first alignment, a new point id.
                let mut taken = line.clone();
                for r in added {
                    taken
                        .alignment_points
                        .push(ohl_line::AlignmentPoint::free(&r[2], [0.0; 3]));
                }
                if let Some(a) = line.alignments.first() {
                    let more = added.iter().filter(|r| r[0] == a.id).count();
                    cells[0] = a.id.clone();
                    cells[1] = (a.points.len() + more + 1).to_string();
                }
                cells[2] = taken.new_point_id();
            }
            TableKind::Insulators => {
                let ids: Vec<&str> = model
                    .types
                    .as_ref()
                    .map(|(_, i)| i.iter().map(|a| a.id.as_str()).collect())
                    .unwrap_or_default();
                cells[0] = taken_after(ids, "string-1");
                cells[1] = "Suspension string".into();
                cells[2] = "suspension".into();
                cells[3] = "3".into();
                cells[4] = "0".into();
                cells[5] = "0".into();
                cells[6] = "50000000".into();
                cells[TableKind::Insulators.column("strings")] = "1".into();
            }
            TableKind::StringShapes => {
                // On the first assembly, a free name; a sphere at the
                // middle (to be set).
                let first = model
                    .types
                    .as_ref()
                    .and_then(|(_, i)| i.iter().next())
                    .map(|a| (a.id.clone(), a.volumes.shapes.clone()));
                if let Some((id, shapes)) = first {
                    let more = added.iter().filter(|r| r[0] == id).count();
                    let names: Vec<String> = shapes
                        .iter()
                        .map(|s| s.name.clone())
                        .chain(added.iter().filter(|r| r[0] == id).map(|r| r[1].clone()))
                        .collect();
                    cells[0] = id;
                    cells[1] = (shapes.len() + more + 1..)
                        .map(|k| format!("shape {k}"))
                        .find(|n| !names.contains(n))
                        .expect("a free name");
                }
                cells[2] = "sphere".into();
                cells[3] = "electrified".into();
                cells[4] = "0.5".into();
                cells[5] = "0.2".into();
            }
            TableKind::WeatherCases => {
                cells[W_ORDER] = (model.cases.len() + added.len() + 1).to_string();
                cells[W_NAME] = format!("new case {}", added.len() + 1);
                cells[W_TEMP] = "15".into();
                cells[W_ICE] = "0".into();
                cells[W_PRESSURE] = "0".into();
            }
            // Added with tools in the views.
            TableKind::Spacers | TableKind::SpanObjects => {}
            TableKind::LoadTypes => {
                cells[1] = "project".into();
                cells[3] = "body".into();
                cells[5] = "point".into();
            }
        }
        cells
    }
}

/// A weather case's cells in the Weather cases table, `order` its # and
/// `q` the project's air density factor (for the velocity shown).
pub(super) fn weather_cells(w: &ohl_weather::WeatherCase, order: usize, q: f64) -> Vec<String> {
    let mut c = vec![String::new(); WEATHER.len()];
    c[W_ORDER] = order.to_string();
    c[W_NAME] = w.name.clone();
    c[W_DESCRIPTION] = w.description.clone();
    c[W_TAGS] = w.tags.join(", ");
    c[W_Q] = w.air_density_factor.map_or(String::new(), |q| f(q, 3));
    c[W_VELOCITY] = f(w.wind_velocity_with(q), 2);
    c[W_PRESSURE] = f(w.wind_pressure.si(), 1);
    c[W_ICE] = f(w.ice_thickness.si() * 1000.0, 1);
    c[W_ICE_DENSITY] = w.ice_density.map_or(String::new(), |v| f(v.si(), 0));
    c[W_ICE_LOAD] = w.ice_load.map_or(String::new(), |v| f(v.si(), 2));
    c[W_ICE_LOAD_MIN] = w.ice_load_min.map_or(String::new(), |v| f(v.si(), 2));
    c[W_TEMP] = f(w.temperature.celsius(), 1);
    c[W_AMBIENT] = w
        .ambient_temperature
        .map_or(String::new(), |t| f(t.celsius(), 1));
    // As in the file (the display may show it mirrored).
    c[W_DIRECTION] = crate::model::side_shown(w.clone(), ohl_weather::WindSide::Right)
        .wind_direction
        .map_or(String::new(), |d| {
            let a = d.degrees();
            if a.fract() == 0.0 {
                format!("{a:.0}")
            } else {
                format!("{a}")
            }
        });
    c
}

/// The wire points where a section ends: (structure, set) of every
/// section's first and last point — what [`ohl_line::Line::is_dead_end`]
/// searches the sections for, once for all the strings of a table (O17
/// phase W's question 27).
pub(crate) fn dead_end_sets(line: &ohl_line::Line) -> std::collections::HashSet<(&str, u32)> {
    line.sections
        .iter()
        .flat_map(|s| [s.points.first(), s.points.last()])
        .flatten()
        .map(|p| (p.structure.as_str(), p.set))
        .collect()
}

/// [`ohl_line::Line::is_dead_end`] with the sections' ends looked up in
/// `ends` ([`dead_end_sets`] of the same line): a section ends at the wire
/// point's set, or a string to it is flagged `strain`.
pub(crate) fn is_dead_end(
    ends: &std::collections::HashSet<(&str, u32)>,
    structure: &ohl_line::Structure,
    wire: &str,
) -> bool {
    let at_end = structure
        .wire(wire)
        .and_then(|w| w.set)
        .is_some_and(|set| ends.contains(&(structure.id.as_str(), set)));
    at_end || structure.strings_to(wire).any(|x| x.strain)
}

/// What the Sections table has for a value of a section in a weather case it
/// is not solved in.
const NOT_SOLVED: &str = "not solved";

/// Each drawn case's solved shapes by section ([`Model::solved`]), each
/// case's made when first asked: the first shape of a section, as a
/// search through the case's shapes finds it.
pub(crate) struct ShapesOf<'a> {
    model: &'a Model,
    by_case: std::cell::RefCell<
        std::collections::HashMap<usize, std::rc::Rc<std::collections::HashMap<&'a str, usize>>>,
    >,
}

impl<'a> ShapesOf<'a> {
    pub(crate) fn new(model: &'a Model) -> Self {
        Self {
            model,
            by_case: Default::default(),
        }
    }

    /// Section `id`'s shape in the case drawn under `k`.
    pub(crate) fn shape(&self, k: usize, id: &str) -> Option<&'a ohl_line::solve::SectionShape> {
        let solved = self.model.solved(k)?;
        if crate::kept::searched() {
            return solved.shapes.iter().find(|x| x.section == id);
        }
        let at = self
            .by_case
            .borrow_mut()
            .entry(k)
            .or_insert_with(|| {
                let mut m = std::collections::HashMap::with_capacity(solved.shapes.len());
                for (n, x) in solved.shapes.iter().enumerate() {
                    m.entry(x.section.as_str()).or_insert(n);
                }
                std::rc::Rc::new(m)
            })
            .clone();
        at.get(id).map(|&n| &solved.shapes[n])
    }
}

#[cfg(test)]
mod own_direction_tests {
    use super::*;

    /// The Weather cases table shows a case's own direction across the
    /// line, as given and mirrored (before 2026-11-15 a 270° case showed
    /// none); a case without a direction shows none.
    #[test]
    fn the_table_shows_an_own_direction_across() {
        let file = ohl_weather::WeatherCases::parse(
            "format = \"ohl-weather-cases\"\nversion = 2\n\
             [[case]]\nname = \"w\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\
             wind_direction = 270\n\
             [[case]]\nname = \"r\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n\
             wind_direction = \"right\"\n\
             [[case]]\nname = \"p\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n",
        )
        .unwrap()
        .cases;
        for (c, want) in file.iter().zip(["270", "90", ""]) {
            let shown = crate::model::as_shown(c.clone());
            for case in [shown.clone(), crate::model::mirror_case(&shown)] {
                let cells = weather_cells(&case, 1, 0.613);
                assert_eq!(cells[W_DIRECTION], want, "{}", c.name);
            }
        }
    }
}
