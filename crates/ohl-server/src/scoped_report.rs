// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A scoped check run and reported (phase 10), shared by the network's
//! server and an offline working set's checks (phase 12): the same check
//! on the same neighbours gives the same report, whoever runs it. What a
//! report says of a neighbour is decided by a [`Viewer`] (the server: the
//! user's rights; an offline file: everything it holds — what its user
//! could not see was never written into it).

use std::collections::{BTreeMap, BTreeSet};

use ohl_document::limit::{over, shown};
use ohl_scope::clearance::{ClearanceResult, Outcome, WireId};
use ohl_scope::electric::{ElectricResult, ElectricSpec};
use ohl_scope::fields::{FieldResult, FieldSpec};
use ohl_scope::loads::LoadsResult;
use ohl_scope::{Neighbour, NeighbourKind, Neighbourhood, PulledIn, WorkingSet};

use crate::{Finding, PulledReport, ScopedCheck, ScopedReport};

/// What a check computed, before a viewer's filter.
pub(crate) enum Raw {
    Clearances(Box<ClearanceResult>),
    Fields(Box<FieldResult>),
    Electric(Box<ElectricResult>),
    Loads(Box<LoadsResult>),
}

impl Raw {
    pub(crate) fn pulled(&self) -> &PulledIn {
        match self {
            Raw::Clearances(r) => &r.pulled,
            Raw::Fields(r) => &r.pulled,
            Raw::Electric(r) => &r.pulled,
            Raw::Loads(r) => &r.pulled,
        }
    }

    pub(crate) fn reach(&self) -> ohl_scope::Reach {
        match self {
            Raw::Clearances(r) => r.reach,
            Raw::Fields(r) => r.reach,
            Raw::Electric(r) => r.reach,
            Raw::Loads(r) => r.reach(),
        }
    }
}

/// Who reads a report: what of the neighbours it may be told.
pub(crate) trait Viewer {
    /// Whether neighbour `n` may be named and placed.
    fn see(&mut self, n: &Neighbour) -> bool;
    /// The routes of neighbour `n` it may be told, and how many it may not
    /// (none: its model is not known).
    fn routes(&mut self, n: &Neighbour) -> Option<(BTreeSet<String>, usize)>;
    /// Whether `text` names something it may not see.
    fn names_hidden(&self, text: &str) -> bool;
    /// The wire types the wire library of line `model` left out when the
    /// check read it ([`crate::web::wires_left_out`]); none where it was
    /// not read.
    fn wires_left_out(&self, model: &str) -> Vec<String>;
    /// The names (circuit, system, wire type) that only sections the reader
    /// may not see carry, of those `pulled` in beside `ws`: no object's id, so
    /// not found by [`Viewer::names_hidden`].
    fn unseen_names(&mut self, _ws: &WorkingSet, _pulled: &PulledIn) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// Whether `text` speaks of a circuit, a voltage or a wire type and names one
/// of `names`. (A name can be a mere number: not looked for elsewhere.)
fn names_circuit(text: &str, names: &BTreeSet<String>) -> bool {
    ["circuit", "voltage", "wire type"]
        .iter()
        .any(|w| text.contains(w))
        && names.iter().any(|n| ohl_session::rights::names_id(text, n))
}

/// What is told of a note that names something the reader may not see,
/// without naming it. One that makes the result unsafe is always told as
/// that, wherever in its text it says so; one that says the result is on the
/// safe side is left out: it would only tell that there is something there.
fn of_hidden(note: &str) -> Option<String> {
    let words = note.to_lowercase();
    if words.contains("not on the safe side") || words.contains("not checked") {
        Some(
            "NOT ON THE SAFE SIDE: something left out about a neighbour you may not see (not \
             named) can make this result look better than it is; someone with rights to it \
             sees why"
                .into(),
        )
    } else if words.contains("on the safe side") {
        None
    } else {
        Some("a note about a neighbour you may not see (not named)".into())
    }
}

/// Runs `check` on working set `ws` (its structures may be narrowed: the
/// loads on its towers with a twin or on several routes, `shared`) with the
/// neighbours `net` gives.
pub(crate) fn run<N: Neighbourhood>(
    net: &mut N,
    ws: &mut WorkingSet,
    check: &ScopedCheck,
    mut shared: impl FnMut(&mut N, &str, &str) -> bool,
) -> Result<Raw, String> {
    let model = ws.model.clone();
    Ok(match check {
        ScopedCheck::Clearances { case, rules } => {
            let rules = ohl_clearance::RuleSet::parse(rules)?.rules;
            let case = find_case(net, &model, case)?;
            Raw::Clearances(Box::new(ohl_scope::clearance::clearances(
                net, ws, &rules, &case,
            )?))
        }
        ScopedCheck::Fields {
            case,
            distance,
            amps,
            limit_ut,
        } => {
            let case = find_case(net, &model, case)?;
            let spec = FieldSpec {
                distance: distance.unwrap_or(ohl_scope::reach::FIELD_DISTANCE),
                amps: *amps,
                limit_ut: *limit_ut,
                ..FieldSpec::default()
            };
            Raw::Fields(Box::new(ohl_scope::fields::fields(net, ws, &case, &spec)?))
        }
        ScopedCheck::ElectricField {
            case,
            distance,
            limit_kv_m,
        } => {
            let case = find_case(net, &model, case)?;
            let spec = ElectricSpec {
                distance: distance.unwrap_or(ohl_scope::reach::FIELD_DISTANCE),
                limit_kv_m: *limit_kv_m,
                ..ElectricSpec::default()
            };
            Raw::Electric(Box::new(ohl_scope::electric::electric_field(
                net, ws, &case, &spec,
            )?))
        }
        ScopedCheck::StructureLoads { structures } => {
            if structures.is_empty() {
                let all = std::mem::take(&mut ws.structures);
                ws.structures = all.into_iter().filter(|s| shared(net, &model, s)).collect();
            } else {
                for s in structures {
                    if !ws.structures.contains(s) {
                        return Err(format!("structure {s} is not in the working set"));
                    }
                }
                ws.structures = structures.clone();
            }
            Raw::Loads(Box::new(ohl_scope::loads::shared_tower_loads(
                net,
                ws,
                // No clock: the result never depends on the load.
                &ohl_scope::solve_budget(),
            )?))
        }
    })
}

/// The structures of working set `ws`, of the line `session` works on, that
/// are on several routes: a check of loads takes them as shared where it names
/// none (none for another check).
pub(crate) fn on_several_routes(
    session: &mut ohl_session::Session,
    ws: &WorkingSet,
    check: &ScopedCheck,
) -> BTreeSet<String> {
    match check {
        ScopedCheck::StructureLoads { structures } if structures.is_empty() => {}
        _ => return BTreeSet::new(),
    }
    let keys: Vec<(ohl_session::Kind, String)> = (ws.structures.iter())
        .map(|s| (ohl_session::Kind::Structure, s.clone()))
        .collect();
    let routes = session.object_routes(&keys);
    (keys.into_iter().zip(routes))
        .filter(|(_, r)| r.len() > 1)
        .map(|((_, id), _)| id)
        .collect()
}

/// Weather case `name` of `model`.
pub(crate) fn find_case<N: Neighbourhood>(
    net: &mut N,
    model: &str,
    name: &str,
) -> Result<ohl_weather::WeatherCase, String> {
    let cases = net.cases(model)?;
    cases
        .weather
        .iter()
        .find(|c| c.name == name)
        .cloned()
        .ok_or_else(|| {
            format!(
                "no weather case \"{name}\" on line {model} (its cases: {})",
                cases
                    .weather
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

/// The report of `raw` as `v` may read it.
pub(crate) fn report(
    v: &mut dyn Viewer,
    ws: &WorkingSet,
    name: &str,
    raw: &Raw,
    seconds: f64,
) -> ScopedReport {
    let pulled = raw.pulled();
    let mut report = PulledReport {
        read: pulled.read.len(),
        ..PulledReport::default()
    };
    let mut lines = BTreeSet::new();
    let mut routes = BTreeSet::new();
    for n in &pulled.used {
        if v.see(n) {
            lines.insert(n.model.clone());
            if let Some((rs, _)) = v.routes(n) {
                for r in rs {
                    routes.insert(format!("line {}: route {r}", n.model));
                }
            }
            report
                .objects
                .push(format!("line {}: {} {}", n.model, n.kind.word(), n.id));
        } else {
            report.hidden += 1;
        }
    }
    report.lines = lines.into_iter().collect();
    report.routes = routes.into_iter().collect();
    let mut findings = Vec::new();
    let (mut results, mut violations) = (0, 0);
    let mut not_all: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    match raw {
        Raw::Clearances(r) => {
            not_all.extend(r.not_all_checked.iter().cloned());
            notes.extend(r.notes.iter().cloned());
            for rule in &r.rules {
                let name = &set_seen(v, &rule.name);
                let mut lowest: BTreeMap<&'static str, Finding> = BTreeMap::new();
                let mut push = |f: Finding, findings: &mut Vec<Finding>| {
                    if f.violates {
                        findings.push(f.clone());
                    }
                    let k = if f.measure == "radial" {
                        "radial"
                    } else {
                        "vertical"
                    };
                    if lowest.get(k).is_none_or(|l| f.value < l.value) {
                        lowest.insert(k, f);
                    }
                };
                match &rule.outcome {
                    Outcome::NotChecked(why) => {
                        not_all.push(format!("rule {name}: {why}"));
                    }
                    Outcome::Wires(w) => {
                        for (a, x) in w {
                            results += 1;
                            violations += usize::from(x.violates());
                            for f in wire_findings(v, name, a, None, x) {
                                push(f, &mut findings);
                            }
                        }
                    }
                    Outcome::Pairs(p) => {
                        for (a, b, x) in p {
                            results += 1;
                            violations += usize::from(x.violates());
                            for f in wire_findings(v, name, a, Some(b), x) {
                                push(f, &mut findings);
                            }
                        }
                    }
                }
                for (_, f) in lowest {
                    if !f.violates {
                        findings.push(Finding {
                            what: format!("{} (lowest)", f.what),
                            ..f
                        });
                    }
                }
            }
        }
        Raw::Fields(r) => {
            not_all.extend(r.not_all_checked.iter().cloned());
            notes.extend(r.notes.iter().cloned());
            for p in &r.profiles {
                results += p.points.len();
                let top = p.points.iter().max_by(|a, b| a.b_ut.total_cmp(&b.b_ut));
                if let Some(t) = top {
                    findings.push(Finding {
                        what: "magnetic field".into(),
                        on: format!("span {}–{}", p.from, p.to),
                        against: None,
                        measure: "B (µT)".into(),
                        value: t.b_ut,
                        required: r.limit_ut,
                        violates: r.limit_ut.is_some_and(|l| over(t.b_ut, l)),
                        at: Some(t.at),
                        hidden: false,
                    });
                }
            }
            violations = r.above_limit;
            if report.hidden > 0 {
                notes.push(format!(
                    "the field of {} object(s) you may not see is in the values (not named)",
                    report.hidden
                ));
            }
        }
        Raw::Electric(r) => {
            not_all.extend(r.not_all_checked.iter().cloned());
            notes.extend(r.notes.iter().cloned());
            notes.push(format!("phase angles: {}", r.method));
            notes.extend(r.taken_in.iter().map(|t| format!("taken in: {t}")));
            for p in &r.profiles {
                results += p.points.len();
                let top = p.points.iter().max_by(|a, b| a.e_kv_m.total_cmp(&b.e_kv_m));
                if let Some(t) = top {
                    findings.push(Finding {
                        what: "electric field".into(),
                        on: format!("span {}–{}", p.from, p.to),
                        against: None,
                        measure: "E (kV/m)".into(),
                        value: t.e_kv_m,
                        required: r.limit_kv_m,
                        violates: r.limit_kv_m.is_some_and(|l| over(t.e_kv_m, l)),
                        at: Some(t.at),
                        hidden: false,
                    });
                }
            }
            violations = r.above_limit;
            if report.hidden > 0 {
                notes.push(format!(
                    "the field of {} object(s) you may not see is in the values (not named)",
                    report.hidden
                ));
            }
        }
        Raw::Loads(r) => {
            not_all.extend(r.not_all_checked.iter().cloned());
            for t in &r.towers {
                let seen = t.twins.iter().filter(|n| v.see(n)).count();
                let tower = Neighbour::new(&ws.model, NeighbourKind::Structure, &t.structure);
                let (named, more) = v.routes(&tower).unwrap_or_default();
                let several = named.len() + more > 1;
                if several {
                    let mut on: Vec<String> = named.into_iter().collect();
                    if more > 0 {
                        on.push(format!("{more} you may not see"));
                    }
                    notes.push(format!(
                        "structure {}: on several routes ({}), the sections of each in the loads",
                        t.structure,
                        on.join(", ")
                    ));
                }
                if !several || !t.twins.is_empty() {
                    notes.push(format!(
                        "structure {}: {} twin(s) of other lines on it{}",
                        t.structure,
                        t.twins.len(),
                        if seen < t.twins.len() {
                            format!(
                                ", {} you may not see (their sections in the loads, not named)",
                                t.twins.len() - seen
                            )
                        } else {
                            String::new()
                        }
                    ));
                }
                notes.extend(t.notes.iter().cloned());
                for c in &t.cases {
                    results += c.points.len();
                }
                // Its usage on every line's loads (2026-11-25).
                if let Some(u) = &t.usage {
                    let (f, n, over) = usage_finding(v, ws, t, u);
                    findings.extend(f);
                    notes.extend(n);
                    violations += over;
                    results += u.cases.len();
                }
                let measures = [
                    "factored transverse (N)",
                    "factored longitudinal (N)",
                    "factored vertical (N)",
                ];
                for w in &t.worst {
                    for (k, measure) in measures.iter().enumerate() {
                        let (line, case) = &w.governing[k];
                        let case = set_seen(v, case);
                        let own = *line == ws.model;
                        let line_seen = own
                            || t.twins
                                .iter()
                                .filter(|n| &n.model == line)
                                .any(|n| v.see(n));
                        findings.push(Finding {
                            what: "structure loads (worst)".into(),
                            on: format!(
                                "structure {} point {}",
                                t.structure,
                                if w.point.is_empty() {
                                    "(body)"
                                } else {
                                    &w.point
                                }
                            ),
                            against: Some(if own {
                                format!("case {case}")
                            } else if line_seen {
                                format!("line {line}'s case {case}")
                            } else {
                                "a case of a line you may not see".into()
                            }),
                            measure: (*measure).into(),
                            value: w.factored[k],
                            required: None,
                            violates: false,
                            at: None,
                            hidden: !line_seen,
                        });
                    }
                }
            }
        }
    }
    // A note that says NOT CHECKED takes "every part checked" away as in the
    // check windows, one about what the reader may not see too: looked for
    // before its words are replaced.
    let all_checked = not_all.is_empty() && !notes.iter().any(|n| ohl_document::is_open(n));
    // What is said of a field's limit names the working set's own spans, as the
    // findings do: not looked through for what the reader may not see (a tower
    // of another line can have the same name).
    let of_limit: Vec<String> = match raw {
        Raw::Fields(r) => r.limit_notes.clone(),
        Raw::Electric(r) => r.limit_notes.clone(),
        Raw::Clearances(_) | Raw::Loads(_) => Vec::new(),
    };
    // Texts naming what the reader may not see: counted, not named.
    let names = v.unseen_names(ws, pulled);
    let hides = |v: &dyn Viewer, t: &str| v.names_hidden(t) || names_circuit(t, &names);
    let mut unseen: BTreeSet<String> = BTreeSet::new();
    let mut not_all: Vec<String> = not_all
        .into_iter()
        .map(|t| crate::packager::told(&t))
        .filter_map(|t| {
            if !hides(v, &t) {
                return Some(t);
            }
            // (One that makes the result unsafe is told as that.)
            if t.contains("NOT ON THE SAFE SIDE") {
                return of_hidden(&t);
            }
            unseen.insert(t);
            None
        })
        .collect();
    not_all.extend(match unseen.len() {
        0 => None,
        1 => Some(
            "a neighbour you may not see could not be read or solved: not all checked".to_owned(),
        ),
        n => Some(format!(
            "{n} parts of neighbours you may not see could not be read or solved (not named): not \
             all checked"
        )),
    });
    let mut notes: Vec<String> = notes
        .into_iter()
        .map(|t| crate::packager::told(&t))
        .filter_map(|t| if hides(v, &t) { of_hidden(&t) } else { Some(t) })
        .collect();
    notes.dedup();
    // The wire types left out of the lines' wire libraries, under the
    // line's code as a tile's package says them
    // ([`crate::packager::seen_notes`]): of the own line and the
    // neighbours' lines the reader sees something of in the result; of
    // another line nothing, not even that there is a note.
    let others = report.lines.iter().filter(|m| **m != ws.model);
    for model in std::iter::once(&ws.model).chain(others) {
        let said = v.wires_left_out(model).into_iter();
        let said = said.map(|w| format!("{model}: {w}"));
        notes.extend(said.filter(|n| !v.names_hidden(n)));
    }
    notes.splice(0..0, of_limit);
    not_all.dedup();
    ScopedReport {
        check: name.to_owned(),
        model: ws.model.clone(),
        reach: raw.reach().describe(),
        status: match all_checked {
            true => ScopedReport::EVERY_PART.into(),
            false => ohl_document::NOT_ALL_CHECKED.into(),
        },
        findings,
        results,
        violations,
        pulled: report,
        not_all_checked: not_all,
        notes,
        seconds,
        both_still_shapes: true,
    }
}

/// `name` of a rule or a case with the parameter set it was checked under
/// ("ice, under route B's parameters"): the set's routes left out for a
/// reader who may not see them.
fn set_seen(v: &dyn Viewer, name: &str) -> String {
    match name.split_once(", under ") {
        Some((of, set)) if v.names_hidden(set) => {
            format!("{of}, under the parameters of a route you may not see")
        }
        _ => name.to_owned(),
    }
}

/// A shared tower's usage on every line's loads as a finding (its
/// governing case, against 100 %), its notes (what was not checked, not
/// a plain pass) and whether it is over its capacity.
fn usage_finding(
    v: &mut dyn Viewer,
    ws: &WorkingSet,
    t: &ohl_scope::loads::TowerLoads,
    u: &ohl_scope::loads::TowerUsage,
) -> (Vec<Finding>, Vec<String>, usize) {
    use ohl_loads::capacity::UsageStatus;
    let mut notes = Vec::new();
    let line_words = |v: &mut dyn Viewer, line: &str, case: &str| -> (String, bool) {
        let case = set_seen(v, case);
        let own = line == ws.model;
        let seen = own || t.twins.iter().filter(|n| n.model == line).any(|n| v.see(n));
        let words = if own {
            format!("case {case}")
        } else if seen {
            format!("line {line}'s case {case}")
        } else {
            "a case of a line you may not see".into()
        };
        (words, seen)
    };
    // Per reason, the cases it holds in (one note each).
    const USAGE: &str = "usage on every line's loads";
    let mut by_why: Vec<(String, Vec<String>)> = Vec::new();
    for (line, case, s) in &u.cases {
        let (words, _) = line_words(v, line, case);
        let why = match s.status() {
            UsageStatus::NotChecked => Some(format!(
                "NOT CHECKED: its {USAGE}{}",
                (s.notes.first()).map_or(String::new(), |n| {
                    format!(": {}", n.trim_end_matches(": not checked"))
                })
            )),
            UsageStatus::Incomplete => Some(format!("{USAGE} {}", s.incomplete_text())),
            UsageStatus::Approximate => Some(format!("{USAGE} {}", s.approximate_text())),
            UsageStatus::NotSafe => Some(format!("{USAGE} {}", s.not_safe_text())),
            UsageStatus::Pass | UsageStatus::Over => None,
        };
        if let Some(why) = why {
            match by_why.iter_mut().find(|(w, _)| *w == why) {
                Some((_, cases)) => cases.push(words),
                None => by_why.push((why, vec![words])),
            }
        }
    }
    for (why, cases) in by_why {
        let named: Vec<&str> = cases.iter().take(4).map(String::as_str).collect();
        notes.push(format!(
            "structure {}: {why} — in {}{}",
            t.structure,
            named.join(", "),
            if cases.len() > named.len() {
                format!(" and {} more case(s)", cases.len() - named.len())
            } else {
                String::new()
            }
        ));
    }
    let Some((line, case, s)) = u.governing() else {
        return (Vec::new(), notes, 0);
    };
    let Some(g) = s.governing() else {
        return (Vec::new(), notes, 0);
    };
    let (against, seen) = line_words(v, line, case);
    // The route's set or the line's version of the type it is under: what
    // governs is a part of that type, not named to who may not see it.
    let (governs, under) = match &s.under {
        Some(u) if v.names_hidden(u) => {
            ("a part of it", ", under a version you may not see".into())
        }
        Some(u) => (g.governs.as_str(), format!(", under {u}")),
        None => (g.governs.as_str(), String::new()),
    };
    let over = usize::from(s.status() == UsageStatus::Over);
    (
        vec![Finding {
            what: "structure usage on every line's loads (governing)".into(),
            on: format!(
                "structure {} ({}: {governs}{under})",
                t.structure,
                g.method.as_str(),
            ),
            against: Some(against),
            measure: "usage (1 = 100 %)".into(),
            value: g.usage,
            required: Some(1.0),
            violates: over > 0,
            at: None,
            hidden: !seen,
        }],
        notes,
        over,
    )
}

/// One clearance result as findings (radial, vertical), its target
/// named and placed only when the reader may see it.
fn wire_findings(
    v: &mut dyn Viewer,
    rule: &str,
    a: &WireId,
    b: Option<&WireId>,
    x: &ohl_clearance::WireResult,
) -> Vec<Finding> {
    // Of two wires of the line worked on either can be the reader's own: the
    // one they may see is named, the other is the hidden one (2027-01-01).
    let (a, b) = match b {
        Some(b) if !v.see(&a.neighbour()) => (b, Some(a)),
        _ => (a, b),
    };
    let seen = b.is_none_or(|b| v.see(&b.neighbour()));
    let against = b.map(|b| {
        if !seen {
            if b.model == a.model {
                "a hidden object of this line".to_owned()
            } else {
                "a hidden object of another line".to_owned()
            }
        } else if b.model == a.model {
            b.describe()
        } else {
            format!("line {}: {}", b.model, b.describe())
        }
    });
    let mut out = Vec::new();
    for (measure, hit, required, count) in x.measures() {
        let Some(h) = hit else { continue };
        let violates = required.is_some() && count > 0;
        out.push(Finding {
            what: rule.to_owned(),
            on: if !seen && violates {
                format!(
                    "{} — check result limited by an object you may not see",
                    a.describe()
                )
            } else {
                a.describe()
            },
            against: against.clone(),
            measure: measure.to_owned(),
            value: h.distance,
            required,
            violates,
            at: seen.then_some(h.wire),
            hidden: !seen,
        });
    }
    out
}

impl ScopedReport {
    /// Whether it looks for the largest value (a field, against its limit)
    /// and not for the smallest (against what is required).
    fn largest(&self) -> bool {
        matches!(self.check.as_str(), "magnetic field" | "electric field")
    }

    /// What is not kept, counted: "3 point(s) over the limit", "2 result(s)
    /// below what is required" (none: nothing).
    pub fn failing(&self) -> Option<String> {
        let n = self.violations;
        (n > 0).then(|| match self.largest() {
            true => format!("{n} point(s) over the limit"),
            false => format!("{n} result(s) below what is required"),
        })
    }

    /// Its results counted, and what of them is not kept.
    pub fn counted(&self) -> String {
        let (n, bad) = (self.results, self.violations);
        if !self.largest() {
            return format!("{n} result(s), {bad} below what is required");
        }
        match self.findings.iter().any(|f| f.required.is_some()) {
            true => format!("{n} point(s), {bad} over the limit"),
            false => format!("{n} point(s), no limit given"),
        }
    }

    /// The value of `f`, one of its findings, with what is required: one not
    /// kept with as many digits as show it.
    pub fn value_words(&self, f: &Finding) -> String {
        match f.required {
            Some(l) if self.largest() => {
                format!("{} (limit {l})", shown(f.value, Some(l), 2))
            }
            Some(q) => {
                let d = ohl_clearance::written::decimals(f.value, q, 2);
                format!("{:.d$} (required {q:.d$})", f.value)
            }
            None => format!("{:.2}", f.value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader who may not see route B.
    struct NotB;

    impl Viewer for NotB {
        fn see(&mut self, _: &Neighbour) -> bool {
            true
        }
        fn routes(&mut self, _: &Neighbour) -> Option<(BTreeSet<String>, usize)> {
            None
        }
        fn names_hidden(&self, text: &str) -> bool {
            text.contains("route B")
        }
        fn wires_left_out(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
    }

    /// Of a note on a line not seen: unsafe is told as unsafe, also where the
    /// note says so after its first words (2026-12-26), with no name; one on
    /// the safe side is not told.
    #[test]
    fn a_note_on_a_line_not_seen() {
        for note in [
            "NOT ON THE SAFE SIDE: the structures of route B rigid",
            "route B: STRINGS WITHOUT A WIND AREA, NOT ON THE SAFE SIDE: the string(s) S1",
            "route B: 2 spans NOT CHECKED",
        ] {
            let told = of_hidden(note).expect("told");
            assert!(told.starts_with("NOT ON THE SAFE SIDE: "), "{told}");
            assert!(!NotB.names_hidden(&told), "{told}");
        }
        let safe = "route B: outer strands take compression: on the safe side for clearances";
        assert_eq!(of_hidden(safe), None);
        let told = of_hidden("route B: read as given").expect("told");
        assert!(
            !told.contains("SAFE") && !NotB.names_hidden(&told),
            "{told}"
        );
    }

    /// A case with each section under a set of its own (2026-12-25) names the
    /// routes no more than one with a single set does.
    #[test]
    fn a_combination_of_sets_names_no_hidden_route() {
        let seen = |name: &str| set_seen(&NotB, name);
        for name in [
            "ice, under route B's parameters",
            "ice, under the line's parameters (S1) and route B's parameters (S2)",
        ] {
            assert_eq!(
                seen(name),
                "ice, under the parameters of a route you may not see"
            );
        }
        let name = "ice, under the line's parameters (S1) and route A's parameters (S2)";
        assert_eq!(seen(name), name);
    }

    /// A field looks for the largest value, against its limit, the other
    /// checks for the smallest (2026-12-31): each said in its own words, a
    /// value over the limit never as the limit.
    #[test]
    fn a_field_is_over_its_limit_not_below_what_is_required() {
        let report = |check: &str, value: f64, required: Option<f64>, bad: usize| {
            let text = serde_json::json!({
                "check": check, "model": "A", "reach": "r", "status": "every part checked",
                "findings": [{
                    "what": check, "on": "span T1–T2", "measure": "m", "value": value,
                    "required": required, "violates": bad > 0,
                }],
                "results": 21, "violations": bad, "not_all_checked": [], "notes": [],
                "pulled": {"lines": [], "routes": [], "objects": [], "hidden": 0, "read": 0},
                "seconds": 0.1,
            });
            serde_json::from_value::<ScopedReport>(text).unwrap()
        };
        let said = |r: &ScopedReport| (r.counted(), r.failing(), r.value_words(&r.findings[0]));
        assert_eq!(
            said(&report("electric field", 5.0004, Some(5.0), 1)),
            (
                "21 point(s), 1 over the limit".into(),
                Some("1 point(s) over the limit".into()),
                "5.0004 (limit 5)".into()
            )
        );
        assert_eq!(
            said(&report("magnetic field", 1.0, None, 0)),
            ("21 point(s), no limit given".into(), None, "1.00".into())
        );
        assert_eq!(
            said(&report("clearances", 3.2, Some(4.0), 2)),
            (
                "21 result(s), 2 below what is required".into(),
                Some("2 result(s) below what is required".into()),
                "3.20 (required 4.00)".into()
            )
        );
        let near = report("clearances", 3.9996, Some(4.0), 1);
        assert_eq!(said(&near).2, "3.9996 (required 4.0000)");
    }
}
