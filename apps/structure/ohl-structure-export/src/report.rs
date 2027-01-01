// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure report: a run of the structure's cases
//! ([`ohl_structure_link::StructureRun`]) as one printable HTML page —
//! no external resources: styles inline, no scripts, no images, no
//! fonts — and the members' results as CSV.
//!
//! The page holds the structure's identity, its level and the extension
//! it was solved on, the sections and materials (and the pole), the load
//! cases, the governing usage per check with its load case, every
//! member's largest usage with the case governing it, the reactions, the
//! pole check, the notes and flags of the run and of each case, the
//! software version and the pre-alpha warning ([`WARNING`]). Member
//! results are printed from their fields as they are (their `governs`
//! and the case notes in words), so what the solver adds to them shows.

use std::fmt::Write as _;

use ohl_structure_link::{CaseResult, StructureRun};
use ohl_structure_loads::{LoadCaseRecipe, LoadTable};
use ohl_structures::StructureType;

/// The warning on every report.
pub const WARNING: &str = "Pre-alpha software: results must be verified by a qualified engineer.";

/// What a report shows besides the run.
pub struct ReportInput<'a> {
    /// The structure.
    pub structure: &'a StructureType,
    /// Its file's text: what somebody typed stays as typed.
    pub text: &'a str,
    /// Its file (as shown; empty: not saved).
    pub file: &'a str,
    /// The section library, in words (where it was read).
    pub sections_from: &'a str,
    /// The load table solved.
    pub table: &'a LoadTable,
    /// The recipes of its cases.
    pub recipes: &'a [LoadCaseRecipe],
    /// The run.
    pub run: &'a StructureRun,
    /// Cases whose line values are incomplete, with why (they are not
    /// checked).
    pub incomplete: &'a [(String, String)],
    /// Software name and version, e.g. `OHL-Structure 0.1.0`.
    pub software: &'a str,
    /// The date of the report (none: not written).
    pub date: Option<&'a str>,
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

fn pct(u: Option<f64>) -> String {
    match u {
        Some(u) if u.is_finite() => format!("{} %", ohl_document::limit::percent(u, 1)),
        Some(_) => "∞".into(),
        None => "—".into(),
    }
}

/// A usage as a share of the capacity in a CSV: one over it never reads
/// 1.0000.
fn share(u: f64) -> String {
    ohl_document::limit::shown(u, Some(1.0), 4)
}

/// The class of usage `u` of what `governs` says: a usage that is not a
/// number is over (never a pass); a check not on the safe side never "ok"
/// (2026-11-08).
fn class(u: Option<f64>, governs: &str) -> &'static str {
    use ohl_structure_link::UsageClass;
    match u.map(|u| ohl_structure_link::classify(u, governs)) {
        Some(UsageClass::Over) => "over",
        Some(UsageClass::Near) => "near",
        Some(UsageClass::NotSafe) => "notsafe",
        Some(UsageClass::Pass) => "ok",
        None => "",
    }
}

/// The class of a whole result (`ohl_structure_link::state`, 2026-12-21):
/// "ok" (or near) only where every part of it passes.
fn state_class(s: &ohl_structure_link::State) -> &'static str {
    use ohl_structure_link::Standing;
    match s.standing() {
        Standing::Fails => "over",
        Standing::NotSafe => "notsafe",
        Standing::NotAllChecked => "",
        Standing::Passes => class(s.usage, ""),
    }
}

fn kn(v: f64) -> String {
    format!("{:.2}", v / 1000.0)
}

/// The class of a line of `text`: that of what warns, else none.
fn warns(text: &str) -> &'static str {
    match ohl_structure_link::state::is_warning(text) {
        true => " class=\"warns\"",
        false => "",
    }
}

/// The page's style. `notsafe` is the class of a usage or a result, violet as
/// in the application; `warns` a line that says something is not on the safe
/// side or not checked, red as there, with a bar for a page in black and white
/// (2026-12-27).
const STYLE: &str = "body{font-family:-apple-system,'Segoe UI',Helvetica,Arial,sans-serif;\
font-size:10pt;color:#111;background:#fff;margin:16px auto;max-width:1000px;padding:0 16px}\
h1{font-size:16pt;margin:0 0 4px}h2{font-size:12pt;margin:18px 0 6px;border-bottom:1px solid #999}\
h3{font-size:10.5pt;margin:12px 0 4px}\
table{border-collapse:collapse;margin:4px 0 8px;width:100%}\
th,td{border:1px solid #bbb;padding:2px 6px;text-align:left;vertical-align:top}\
th{background:#eee}td.n{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}\
.warn{border:2px solid #b00;background:#fee;color:#600;padding:6px 10px;font-weight:bold;margin:8px 0}\
.over{color:#b00;font-weight:bold}.near{color:#a60}.ok{color:#060}\
.notsafe{color:#808;font-weight:bold}\
.warns{color:#b00}li.warns{border-left:3px solid #b00;padding-left:6px}\
.note{color:#555}ul{margin:4px 0 8px 18px;padding:0}\
@media print{body{margin:0;max-width:none}h2{break-after:avoid}tr{break-inside:avoid}}";

/// The report as one HTML page (no external resources).
pub fn report_html(input: &ReportInput) -> String {
    let t = input.structure;
    let run = input.run;
    // The notes' marks of Markdown are not printed, but what was typed is.
    let mut typed = ohl_document::Typed::default();
    typed.add_file(input.text);
    typed.add(input.table);
    typed.add(input.recipes);
    let plain = |s: &str| esc(&ohl_document::without_marks(s, &typed));
    let mut h = String::new();
    let _ = write!(
        h,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Structure report — {}</title><style>{STYLE}{}</style></head><body>\n",
        esc(&t.id),
        ohl_document::NOTED_STYLE
    );
    let _ = writeln!(
        h,
        "<h1>Structure report — {} ({})</h1>",
        esc(&t.id),
        esc(&t.name)
    );
    let _ = writeln!(h, "<p class=\"warn\">{}</p>", esc(WARNING));

    // Identity.
    h.push_str("<h2>Structure</h2>\n<table>\n");
    let d = t.detail();
    let extension = match &run.extension {
        Some(e) => format!("{e} (dz {:.3} m)", run.dz),
        None => "none — as written".into(),
    };
    let mut rows: Vec<(&str, String)> = vec![
        ("Id", t.id.clone()),
        ("Name", t.name.clone()),
        ("Kind", format!("{:?}", t.kind).to_lowercase()),
        (
            "File",
            if input.file.is_empty() {
                "not saved".into()
            } else {
                input.file.to_owned()
            },
        ),
        ("Level", format!("{} — {}", d.level(), d.name())),
        ("Extension solved on", extension),
        ("Cross-section library", input.sections_from.to_owned()),
        ("Software", input.software.to_owned()),
    ];
    if let Some(date) = input.date {
        rows.push(("Date", date.to_owned()));
    }
    for (k, v) in rows {
        let _ = writeln!(h, "<tr><th>{k}</th><td>{}</td></tr>", esc(&v));
    }
    h.push_str("</table>\n");

    // What the run does not cover, before any result (2026-12-21).
    let gaps = ohl_structure_link::not_covered::not_covered(t, run, input.recipes);
    if !gaps.is_empty() {
        h.push_str("<h2>Not covered by this run</h2>\n<table>\n");
        for g in &gaps {
            let _ = writeln!(
                h,
                "<tr><th>{}</th><td{}>{}</td></tr>",
                esc(&g.what),
                warns(&g.words),
                esc(&g.words)
            );
        }
        h.push_str("</table>\n");
    }
    design_basis(&mut h, input);

    // Sections and materials.
    if !run.sections.is_empty() {
        h.push_str(
            "<h2>Sections and materials</h2>\n<table><tr><th>Section</th><th>Material</th>\
             <th>Area cm²</th><th>E GPa</th><th>f<sub>y</sub> MPa</th><th>Weight kg/m</th>\
             <th>Members</th><th>Length m</th></tr>\n",
        );
        for s in &run.sections {
            let _ = writeln!(
                h,
                "<tr><td>{}</td><td>{}</td><td class=\"n\">{:.2}</td><td class=\"n\">{:.1}</td>\
                 <td class=\"n\">{}</td><td class=\"n\">{:.2}</td><td class=\"n\">{}</td>\
                 <td class=\"n\">{:.2}</td></tr>",
                esc(&s.id),
                esc(s.material.as_deref().unwrap_or("the structure's own table")),
                s.area * 1e4,
                s.elasticity / 1e9,
                s.yield_strength
                    .map_or("—".into(), |f| format!("{:.0}", f / 1e6)),
                s.weight / ohl_core::units::STANDARD_GRAVITY,
                s.members,
                s.length
            );
        }
        h.push_str("</table>\n");
    }
    // Weight and quantities (joint details stage 4.6).
    if let Some(q) = &run.quantities {
        h.push_str(&crate::quantities::report_section(
            q,
            run.counted_self_weight,
        ));
    }
    match &run.pole {
        Some(Ok(p)) => {
            let _ = writeln!(
                h,
                "<h2>Pole</h2>\n<table><tr><th>Pole</th><th>Material</th><th>Height m</th>\
                 <th>D ground mm</th><th>D top mm</th><th>Drag</th><th>M<sub>c</sub> ground kN·m</th></tr>\n\
                 <tr><td>{}</td><td>{}</td><td class=\"n\">{:.2}</td><td class=\"n\">{:.0}</td>\
                 <td class=\"n\">{:.0}</td><td class=\"n\">{:.2}</td><td class=\"n\">{}</td></tr></table>",
                esc(&p.id),
                esc(&p.material),
                p.height,
                p.ground_diameter * 1e3,
                p.top_diameter * 1e3,
                p.drag,
                kn(p.ground_capacity)
            );
        }
        Some(Err(e)) => {
            let _ = writeln!(
                h,
                "<h2>Pole</h2>\n<p class=\"over\">The pole does not read: {}</p>",
                esc(e)
            );
        }
        None => {}
    }

    // Load cases.
    let by_hand = ohl_structure_loads::typed_by_hand(input.table, input.recipes);
    if !by_hand.is_empty() {
        let _ = writeln!(
            h,
            "<p class=\"warn\">Loads {}: {}.</p>",
            ohl_structure_loads::TYPED_BY_HAND,
            esc(&by_hand.join("; "))
        );
    }
    h.push_str(
        "<h2>Load cases</h2>\n<table><tr><th>Case</th><th>Description</th><th>Forces</th><th>Strength</th>\
         <th>Self-weight</th><th>Rows</th><th>Without a value</th><th>Σ loads x; y; z kN</th>\
         <th>Status</th><th>Comes to</th></tr>\n",
    );
    for c in &run.cases {
        let recipe = input.recipes.iter().find(|r| r.name == c.name);
        let rows = input.table.case(&c.name).count();
        let missing = input
            .table
            .case(&c.name)
            .filter(|r| r.missing.is_some())
            .count();
        let sum = match &c.fe {
            Some(Ok(r)) => format!(
                "{}; {}; {}",
                kn(r.load_sum[0]),
                kn(r.load_sum[1]),
                kn(r.load_sum[2])
            ),
            _ => "—".into(),
        };
        // What the case comes to over all its parts (2026-12-21: before, a
        // case with loads left out read "solved" alone).
        let state = ohl_structure_link::case_state(c);
        let mut status = Vec::new();
        if let Some((_, why)) = input.incomplete.iter().find(|(n, _)| *n == c.name) {
            status.push(format!("not checked — {why}"));
        }
        for (what, r) in [
            ("members", c.fe.as_ref().map(|r| r.as_ref().map(|_| ()))),
            ("pole", c.pole.as_ref().map(|r| r.as_ref().map(|_| ()))),
        ] {
            if let Some(Err(e)) = r {
                status.push(format!("{what}: {e}"));
            }
        }
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>\
             <td class=\"n\">{rows}</td><td class=\"n\">{missing}</td><td class=\"n\">{sum}</td>\
             <td>{}</td><td class=\"{}\">{}</td></tr>",
            esc(&c.name),
            esc(recipe.map_or("", |r| r.description.as_str())),
            match by_hand.contains(&c.name) {
                true => "typed by hand",
                false => "from the line, or none at the points",
            },
            recipe.map_or(1.0, |r| r.strength),
            weight_factor(run, recipe.map_or(1.0, |r| r.self_weight_factor())),
            esc(&if status.is_empty() {
                "solved".to_owned()
            } else {
                status.join("; ")
            }),
            state_class(&state),
            state.words()
        );
    }
    h.push_str("</table>\n");

    loads_table(&mut h, input);

    // Governing per check, after what the whole run comes to.
    let whole = ohl_structure_link::run_state(run);
    let _ = writeln!(
        h,
        "<p>The structure in these cases: <span class=\"{}\">{}</span></p>",
        state_class(&whole),
        whole.words()
    );
    h.push_str(
        "<h2>Usage per check</h2>\n<table><tr><th>Check</th><th>Largest usage</th>\
         <th>Governing case</th><th>What governs</th></tr>\n",
    );
    for s in run.checks() {
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td class=\"n {}\">{}</td><td>{}</td><td>{}</td></tr>",
            match s.check {
                "members" => "members (finite elements)",
                "plates" => "joints: plates and welds, bolt groups",
                _ => "pole",
            },
            state_class(&s.state),
            pct(s.usage),
            esc(&s.case),
            plain(&s.governs)
        );
        // Why it does not pass, equal reasons once (2026-12-21).
        for f in &s.state.findings {
            let _ = writeln!(
                h,
                "<tr><td></td><td class=\"{}\">{}</td><td class=\"n\">{}</td><td{}>{}</td></tr>",
                match f.standing {
                    ohl_structure_link::Standing::Fails => "over",
                    ohl_structure_link::Standing::NotSafe => "notsafe",
                    _ => "",
                },
                f.standing.as_str(),
                f.count,
                warns(&f.words()),
                plain(&f.words())
            );
        }
        for (case, e) in &s.failed {
            let _ = writeln!(
                h,
                "<tr><td></td><td class=\"over\">not solved</td><td>{}</td><td>{}</td></tr>",
                esc(case),
                esc(e)
            );
        }
        // (O44 L34, question 72) The rows at ends left for a hand detail,
        // counted apart: their results kept in the rows above.
        if s.hand.rows > 0 {
            let _ = writeln!(
                h,
                "<tr><td>of them at ends left for a hand detail</td><td class=\"n{}\">{}</td>\
                 <td>{}</td><td>{}</td></tr>",
                if s.hand.failing > 0 { " over" } else { "" },
                s.hand
                    .largest
                    .as_ref()
                    .map_or("—".to_owned(), |l| pct(Some(l.0))),
                esc(s.hand.largest.as_ref().map_or("", |l| l.1.as_str())),
                esc(&s.hand.words())
            );
        }
    }
    h.push_str("</table>\n");
    h.push_str(
        "<p class=\"note\">The usage is the most used part's; its colour counts every part: \
         green only where every part is checked and within its capacity. A part marked NOT ON \
         THE SAFE SIDE can use more than its number says.</p>\n",
    );
    if !input.incomplete.is_empty() {
        h.push_str(
            "<p class=\"note\">Cases marked <em>not checked</em> lack line values: their usage \
             counts only the loads there are.</p>\n",
        );
    }

    // Members: their largest usage and the case governing.
    let solved: Vec<(&str, &CaseResult)> = run
        .cases
        .iter()
        .filter_map(|c| match &c.fe {
            Some(Ok(r)) => Some((c.name.as_str(), r)),
            _ => None,
        })
        .collect();
    if let Some((_, first)) = solved.first() {
        h.push_str(
            "<h2>Members — largest usage over the cases</h2>\n<table><tr><th>Member</th>\
             <th>Section</th><th>Length m</th><th>Largest compression kN</th>\
             <th>Largest tension kN</th><th>Usage</th><th>Governing case</th>\
             <th>Axial kN there (+ tension)</th><th>What governs</th></tr>\n",
        );
        let mut rows: Vec<(String, Option<f64>, &str, f64, String)> = first
            .members
            .iter()
            .map(|m| {
                let mut best: Option<(f64, &str, f64, String)> = None;
                for (case, r) in &solved {
                    if let Some(x) = r.members.iter().find(|x| x.id == m.id)
                        && let Some(u) = x.usage
                        && best
                            .as_ref()
                            .is_none_or(|b| ohl_structure_link::usage_order(u, b.0).is_gt())
                    {
                        best = Some((u, case, x.axial, x.governs.clone()));
                    }
                }
                match best {
                    Some((u, case, axial, governs)) => {
                        (m.id.clone(), Some(u), case, axial, governs)
                    }
                    None => (m.id.clone(), None, "", m.axial, "no capacity".into()),
                }
            })
            .collect();
        // What each is made of and carries over the cases (2026-12-21).
        let data = member_data(t, &solved);
        rows.sort_by(|a, b| {
            ohl_structure_link::usage_order(b.1.unwrap_or(-1.0), a.1.unwrap_or(-1.0))
        });
        for (id, u, case, axial, governs) in rows {
            let d = data.get(id.as_str()).copied().unwrap_or_default();
            let _ = writeln!(
                h,
                "<tr><td>{}</td><td>{}</td><td class=\"n\">{:.3}</td><td class=\"n\">{}</td>\
                 <td class=\"n\">{}</td><td class=\"n {}\">{}</td><td>{}</td><td class=\"n\">{}</td>\
                 <td>{}</td></tr>",
                esc(&id),
                esc(d.section),
                d.length,
                kn(d.compression),
                kn(d.tension),
                class(u, &governs),
                pct(u),
                esc(case),
                kn(axial),
                plain(&governs)
            );
        }
        h.push_str("</table>\n");

        // Plates and welds (2026-11-04): each part's largest usage over the
        // cases, with what governs and its clause.
        if solved.iter().any(|(_, r)| !r.plates.is_empty()) {
            h.push_str(
                "<h2>Plates and welds — largest usage over the cases</h2>\n<table><tr>\
                 <th>Joint</th><th>Plate</th><th>Part</th><th>Usage</th><th>Governing case</th>\
                 <th>Force kN</th><th>What governs</th></tr>\n",
            );
            let parts = &solved[0].1.plates;
            for (k, p) in parts.iter().enumerate() {
                let mut best: Option<(f64, &str, f64, &str)> = None;
                for (case, r) in &solved {
                    if let Some(x) = r.plates.get(k)
                        && let Some(u) = x.usage
                        && best.is_none_or(|b| ohl_structure_link::usage_order(u, b.0).is_gt())
                    {
                        best = Some((u, case, x.force, x.governs.as_str()));
                    }
                }
                let (u, case, force, governs) = match best {
                    Some((u, c, f, g)) => (Some(u), c, f, g),
                    None => (None, "", p.force, p.governs.as_str()),
                };
                let _ = writeln!(
                    h,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"n {}\">{}</td><td>{}</td>\
                     <td class=\"n\">{}</td><td>{}</td></tr>",
                    esc(&p.joint),
                    esc(&p.plate),
                    esc(&p.part.words()),
                    class(u, governs),
                    pct(u),
                    esc(case),
                    kn(force),
                    plain(governs)
                );
            }
            h.push_str(
                "</table>\n<p class=\"note\">Per member bolting onto a plate: bearing, block \
                 shear, the plate's sections and its end and edge distances; per weld: the \
                 resultant of the member forces on the plates it holds (on the safe side) \
                 against the weld's resistance. A plate in compression: as a strut over its free \
                 length to the member, where the design code's check has it (ASCE 10-97 and SIA \
                 263 as bundled); what governs says so. Since 2026-11-19 also a plate's bolts onto the leg holding it and the \
                 bolts onto a member at a joint (its bearing) under the members' forces \
                 together. The theory pages on joint plates and joint bolt groups say every \
                 assumption.</p>\n",
            );
            joints_table(&mut h, &solved, &plain);
        }

        // Reactions: every support's, and the least and the largest of each
        // over the supports and cases (2026-12-21: the moments by axis;
        // before, their size alone).
        let mut extremes = [[f64::INFINITY, f64::NEG_INFINITY]; 6];
        h.push_str(
            "<h2>Reactions</h2>\n<table><tr><th>Case</th><th>Joint</th><th>F<sub>x</sub> kN</th>\
             <th>F<sub>y</sub> kN</th><th>F<sub>z</sub> kN</th><th>M<sub>x</sub> kN·m</th>\
             <th>M<sub>y</sub> kN·m</th><th>M<sub>z</sub> kN·m</th></tr>\n",
        );
        for (case, r) in &solved {
            for x in &r.reactions {
                for (k, v) in x.force.iter().chain(&x.moment).enumerate() {
                    extremes[k] = [extremes[k][0].min(*v), extremes[k][1].max(*v)];
                }
                let _ = writeln!(
                    h,
                    "<tr><td>{}</td><td>{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>\
                     <td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>\
                     <td class=\"n\">{}</td></tr>",
                    esc(case),
                    esc(&x.joint),
                    kn(x.force[0]),
                    kn(x.force[1]),
                    kn(x.force[2]),
                    kn(x.moment[0]),
                    kn(x.moment[1]),
                    kn(x.moment[2])
                );
            }
        }
        h.push_str(
            "</table>\n<p class=\"note\">Structure axes: x right of the line, y ahead, z up; \
             the force and the moment of the support on the structure (the foundation takes the \
             opposite), under the loads of the case with their factors; a moment turns by the \
             right-hand rule about its axis.</p>\n",
        );
        for (k, words) in ["least", "largest"].iter().enumerate() {
            if extremes.iter().all(|e| e[k].is_finite()) {
                let e: Vec<String> = extremes.iter().map(|e| kn(e[k])).collect();
                let _ = writeln!(
                    h,
                    "<p>The {words} of each over the supports and cases (not at one support or \
                     in one case): F<sub>x</sub> {}, F<sub>y</sub> {}, F<sub>z</sub> {} kN; \
                     M<sub>x</sub> {}, M<sub>y</sub> {}, M<sub>z</sub> {} kN·m.</p>",
                    e[0], e[1], e[2], e[3], e[4], e[5]
                );
            }
        }
        joints_annex(&mut h, first);
    }

    // Pole check.
    if run.cases.iter().any(|c| c.pole.is_some()) {
        h.push_str(
            "<h2>Pole check</h2>\n<table><tr><th>Case</th><th>Usage</th><th>At m</th>\
             <th>M kN·m</th><th>M<sub>c</sub> kN·m</th><th>Ground M kN·m</th>\
             <th>Of it wind kN·m</th><th>P-Delta × there</th><th>What governs</th></tr>\n",
        );
        for c in &run.cases {
            match &c.pole {
                Some(Ok(p)) => {
                    let _ = writeln!(
                        h,
                        "<tr><td>{}</td><td class=\"n {}\">{}</td><td class=\"n\">{:.2}</td>\
                         <td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>\
                         <td class=\"n\">{}</td><td class=\"n\">{:.3}</td><td>{}</td></tr>",
                        esc(&c.name),
                        class(Some(p.usage), &p.governs),
                        pct(Some(p.usage)),
                        p.height,
                        kn(p.moment),
                        kn(p.capacity),
                        kn(p.ground_moment),
                        kn(p.wind_moment),
                        p.amplification,
                        plain(&p.governs)
                    );
                }
                Some(Err(e)) => {
                    let _ = writeln!(
                        h,
                        "<tr><td>{}</td><td class=\"over\">not checked</td><td colspan=\"7\">{}</td></tr>",
                        esc(&c.name),
                        esc(e)
                    );
                }
                None => {}
            }
        }
        h.push_str("</table>\n");
    }

    // Notes and flags.
    let mut notes: Vec<String> = run.notes.clone();
    for (case, why) in input.incomplete {
        notes.push(format!("{case}: not checked — {why}"));
    }
    for c in &run.cases {
        if let Some(Ok(r)) = &c.fe {
            notes.extend(r.notes.iter().map(|n| format!("{}: {n}", c.name)));
            let scale = r.load_sum.iter().map(|x| x.abs()).fold(1.0, f64::max);
            if r.imbalance() > 1e-6 * scale {
                notes.push(format!(
                    "{}: out of balance {:.3} N (Σ loads + Σ reactions)",
                    c.name,
                    r.imbalance()
                ));
            }
        }
        if let Some(Ok(p)) = &c.pole {
            notes.extend(p.notes.iter().map(|n| format!("{} (pole): {n}", c.name)));
        }
    }
    h.push_str("<h2>Notes and flags</h2>\n");
    if notes.is_empty() {
        h.push_str("<p>None.</p>\n");
    } else {
        // (As the application's box: what is over a limit red too.)
        let of = |n: &String| match ohl_document::notes::is_over(n) {
            true => ohl_document::notes::category(n, ohl_document::notes::Weight::Red),
            false => ohl_document::printed_as(n),
        };
        let notes: Vec<_> = notes.iter().map(|n| (of(n), n.as_str())).collect();
        ohl_document::noted(&mut h, &notes, "warns", plain);
    }
    let _ = writeln!(
        h,
        "<p class=\"warn\">{}</p>\n<p class=\"note\">{} — OpenOHL, pre-alpha.</p>\n</body></html>",
        esc(WARNING),
        esc(input.software)
    );
    h
}

/// How the results were worked out: the capacity method, the analysis and
/// the pole's check, from the run (2026-12-21).
fn design_basis(h: &mut String, input: &ReportInput) {
    let run = input.run;
    let mut rows: Vec<(&str, String)> = Vec::new();
    let solved = |c: &ohl_structure_link::StructureCase| match &c.fe {
        Some(Ok(r)) => Some(r.clone()),
        _ => None,
    };
    if let Some(r) = run.cases.iter().find_map(solved) {
        if let Some(n) = r.notes.iter().find(|n| n.contains("member capacities")) {
            rows.push(("Members' capacities", n.clone()));
        }
        rows.push((
            "Analysis",
            if r.nonlinear {
                "finite elements, second order (the forces on the moved structure, P-Delta)".into()
            } else {
                "finite elements, first order".to_owned()
            },
        ));
        rows.push((
            "Supports",
            "the joints marked in the table of joints below, as the file gives them".into(),
        ));
    }
    if let Some(Ok(p)) = run.cases.iter().find_map(|c| c.pole.as_ref()) {
        // The code or the generic check, as what governs begins.
        let by = p
            .governs
            .split([':', '['])
            .next()
            .unwrap_or_default()
            .trim();
        rows.push((
            "Pole",
            format!("a cantilever from its ground line, checked at every height — {by}"),
        ));
    }
    rows.push((
        "Loads",
        "each case's forces at the points, members and joints below, its strength factor on \
         the capacities and its factor on the self-weight in the table of load cases"
            .into(),
    ));
    h.push_str("<h2>Design basis</h2>\n<table>\n");
    for (k, v) in rows {
        let _ = writeln!(h, "<tr><th>{k}</th><td>{}</td></tr>", esc(&v));
    }
    h.push_str("</table>\n");
}

/// The forces of each case at each point and joint (the sum of the table's
/// rows there), the members' surface loads as one row a case (2026-12-21).
fn loads_table(h: &mut String, input: &ReportInput) {
    use ohl_structure_loads::At;
    /// The rows of the table at one place of a case, together.
    #[derive(Default)]
    struct Sum {
        force: [f64; 3],
        moment: [f64; 3],
        rows: usize,
        missing: usize,
    }
    h.push_str(
        "<h2>Loads per point</h2>\n<table><tr><th>Case</th><th>At</th><th>Right kN</th>\
         <th>Ahead kN</th><th>Down kN</th><th>M<sub>x</sub>; M<sub>y</sub>; M<sub>z</sub> kN·m</th>\
         <th>Rows</th><th>Without a value</th></tr>\n",
    );
    for c in &input.run.cases {
        let mut at: std::collections::BTreeMap<(u8, &str), Sum> = Default::default();
        for r in input.table.case(&c.name) {
            let key = match r.at {
                At::Point => (0, r.label.as_str()),
                At::Joint => (1, r.label.as_str()),
                At::Member => (2, ""),
            };
            let e = at.entry(key).or_default();
            for k in 0..3 {
                e.force[k] += r.force[k];
                e.moment[k] += r.moment[k];
            }
            e.rows += 1;
            e.missing += usize::from(r.missing.is_some());
        }
        for ((kind, label), sum) in at {
            let Sum {
                force: f,
                moment: m,
                rows,
                missing,
            } = sum;
            let what = match kind {
                0 => format!("point {label}"),
                1 => format!("joint {label}"),
                _ => "members (surface loads, together)".to_owned(),
            };
            let _ = writeln!(
                h,
                "<tr><td>{}</td><td>{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>\
                 <td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{rows}</td>\
                 <td class=\"n\">{missing}</td></tr>",
                esc(&c.name),
                esc(&what),
                kn(f[0]),
                kn(f[1]),
                kn(f[2]),
                if m == [0.0; 3] {
                    "—".to_owned()
                } else {
                    format!("{}; {}; {}", kn(m[0]), kn(m[1]), kn(m[2]))
                }
            );
        }
    }
    h.push_str(
        "</table>\n<p class=\"note\">With their factors; the members' self-weight, the wind on \
         a pole's shaft and the ice on it are beside these (the sum of a case's loads is in the \
         table above).</p>\n",
    );
}

/// The factor a case's self-weight was taken with, `factor` its recipe's:
/// none for the members where the file switches their weight off, the
/// pole beside them keeping its own.
fn weight_factor(run: &StructureRun, factor: f64) -> String {
    match (run.no_self_weight, &run.pole) {
        (false, _) => factor.to_string(),
        (true, Some(Ok(_))) => format!("0 (off; pole: {factor})"),
        (true, _) => "0 (off)".to_owned(),
    }
}

/// A member's section, length and extreme axial forces over the cases.
#[derive(Clone, Copy, Default)]
struct MemberData<'a> {
    section: &'a str,
    length: f64,
    compression: f64,
    tension: f64,
}

/// [`MemberData`] by member id (an extension's own members, and those of a
/// model file: without a section here).
fn member_data<'a>(
    t: &'a StructureType,
    solved: &[(&str, &'a CaseResult)],
) -> std::collections::HashMap<&'a str, MemberData<'a>> {
    let mut out: std::collections::HashMap<&str, MemberData> = Default::default();
    for (_, r) in solved {
        for m in &r.members {
            let d = out.entry(m.id.as_str()).or_insert_with(|| {
                let [a, b] = m.ends.map(|e| r.joints[e].point);
                MemberData {
                    section: "—",
                    length: (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt(),
                    ..Default::default()
                }
            });
            d.compression = d.compression.min(m.axial);
            d.tension = d.tension.max(m.axial);
        }
    }
    for m in &t.members {
        if let (Some(d), Some(s)) = (out.get_mut(m.id.as_str()), m.section.as_deref()) {
            d.section = s;
        }
    }
    out
}

/// The joints with where they are and which are supported (2026-12-21).
fn joints_annex(h: &mut String, r: &CaseResult) {
    h.push_str(
        "<h2>Joints of the model</h2>\n<table><tr><th>Joint</th><th>x m</th><th>y m</th>\
         <th>z m</th><th>Support</th></tr>\n",
    );
    for j in &r.joints {
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td class=\"n\">{:.3}</td><td class=\"n\">{:.3}</td>\
             <td class=\"n\">{:.3}</td><td>{}</td></tr>",
            esc(&j.id),
            j.point[0],
            j.point[1],
            j.point[2],
            if j.support { "yes" } else { "" }
        );
    }
    h.push_str("</table>\n");
}

/// The usage per joint (2026-11-19, stage 4.5 of the joint details): the
/// largest over the cases of its plates', welds', bolt groups' and bearing
/// checks, with the part and the check that give it; the joints with a
/// part not checked counted beside; a joint that does not fit as given
/// reads so (failing, counted apart: no usage); one that does not fit only
/// where its placements were assumed reads "does not fit as assumed — not
/// detailed", counted apart again (D14, 2026-11-19).
fn joints_table(h: &mut String, solved: &[(&str, &CaseResult)], plain: &dyn Fn(&str) -> String) {
    let mut best: std::collections::BTreeMap<&str, (f64, &str, String, &str)> =
        std::collections::BTreeMap::new();
    let mut bare: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for (case, r) in solved {
        for p in &r.plates {
            match p.usage {
                Some(u) => {
                    // (Question 72) A part at an end left for a hand
                    // detail says so; its usage kept.
                    let what = || {
                        if p.hand.is_empty() {
                            p.what()
                        } else {
                            format!(
                                "{} — {} ({})",
                                p.what(),
                                ohl_structure_link::hand_rows::LEFT_FOR_HAND,
                                p.hand.join(", ")
                            )
                        }
                    };
                    let e = best.entry(p.joint.as_str()).or_insert((
                        u,
                        case,
                        what(),
                        p.governs.as_str(),
                    ));
                    if ohl_structure_link::usage_order(u, e.0).is_gt() {
                        *e = (u, case, what(), p.governs.as_str());
                    }
                }
                None if std::ptr::eq(*r, solved[0].1) => {
                    *bare.entry(p.joint.as_str()).or_insert(0) += 1;
                }
                None => {}
            }
        }
    }
    // Geometry: the same in every case.
    let misfit = solved
        .first()
        .map(|(_, r)| ohl_structure_link::joints_not_fitting_with(&r.plates))
        .unwrap_or_default();
    if best.is_empty() && bare.is_empty() && misfit.is_empty() {
        return;
    }
    h.push_str(
        "<h2>Joints — usage per joint, largest over the cases</h2>\n<table><tr><th>Joint</th>\
         <th>Usage</th><th>Governing case</th><th>Part</th><th>What governs</th>\
         <th>Parts not checked</th></tr>\n",
    );
    // Each joint's colour counts all its parts over the cases (2026-12-21).
    let mut states: std::collections::BTreeMap<String, ohl_structure_link::State> =
        Default::default();
    for (_, r) in solved {
        for (j, s) in ohl_structure_link::joint_states(&r.plates) {
            let worst = states.entry(j).or_default();
            if s.standing() > worst.standing() {
                *worst = s;
            }
        }
    }
    let mut joints: Vec<&str> = best
        .keys()
        .chain(bare.keys())
        .copied()
        .chain(misfit.keys().map(String::as_str))
        .collect();
    joints.sort();
    joints.dedup();
    for j in joints {
        let n = bare.get(j).copied().unwrap_or(0);
        if let Some(m) = misfit.get(j) {
            let (cell, head) = if m.assumed {
                (
                    "does not fit as assumed",
                    ohl_structure_link::DOES_NOT_FIT_ASSUMED,
                )
            } else {
                ("does not fit", ohl_structure_link::DOES_NOT_FIT)
            };
            let _ = writeln!(
                h,
                "<tr><td>{}</td><td class=\"n over\">{cell}</td><td></td><td></td>\
                 <td>{}</td><td class=\"n\">{}</td></tr>",
                esc(j),
                esc(&format!("{head}: {}", m.words)),
                n
            );
            continue;
        }
        let (u, case, part, governs) = match best.get(j) {
            Some((u, c, p, g)) => (Some(*u), *c, p.clone(), *g),
            None => (None, "", String::new(), ""),
        };
        let _ = writeln!(
            h,
            "<tr><td>{}</td><td class=\"n {}\">{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td class=\"n\">{}</td></tr>",
            esc(j),
            match states.get(j) {
                Some(s) if !s.passes() => state_class(s),
                _ => class(u, governs),
            },
            pct(u),
            esc(case),
            esc(&part),
            plain(governs),
            n
        );
    }
    h.push_str(
        "</table>\n<p class=\"note\">A joint's usage is the largest of its plates', welds', \
         bolt groups' and bearing checks; a part not checked (its data not given, or no \
         design code's check) is counted beside it and never taken as a pass.</p>\n",
    );
    let assumed = misfit.values().filter(|m| m.assumed).count();
    let given = misfit.len() - assumed;
    if given > 0 {
        let _ = writeln!(
            h,
            "<p class=\"warn\">{given} joint(s) do not fit as given (a bolt off the flange or \
             plate it bolts onto, holes overlapping, a bolt beyond a member's end): failing, \
             counted apart, without a usage. Correct their details and run again.</p>"
        );
    }
    if assumed > 0 {
        let _ = writeln!(
            h,
            "<p class=\"warn\">{assumed} joint(s) do not fit as assumed — not detailed: they do \
             not fit only where their placements were assumed (not given, not laid out by the \
             joint layout): failing, counted apart, without a usage. Detail them (by hand or \
             Design › Lay out joints…) and run again.</p>"
        );
    }
    // (O44 L34, question 72) The rows at ends left for a hand detail.
    let hand = ohl_structure_link::hand_rows::hand_count(
        solved.iter().map(|(c, r)| (*c, r.plates.as_slice())),
    );
    if hand.rows > 0 {
        let _ = writeln!(
            h,
            "<p class=\"warn\">Rows at ends left for a hand detail, counted apart: {}. The joint \
             layout left these ends as they were; the checks read their default drawing, which \
             nobody made. Their results are kept in the rows (a row failing still fails); \
             detail the ends (by hand or Design › Lay out joints…) and run again.</p>",
            esc(&hand.words())
        );
    }
}

/// Every member's result in every case solved, as CSV:
/// `case,member,axial_n,usage,governs,slack` (axial in N, tension
/// positive; usage as a share, empty without a capacity).
pub fn members_csv(run: &StructureRun) -> String {
    let q = ohl_core::text::csv_field;
    let mut out = String::from("case,member,axial_n,usage,governs,slack\n");
    for c in &run.cases {
        let Some(Ok(r)) = &c.fe else {
            continue;
        };
        for m in &r.members {
            let _ = writeln!(
                out,
                "{},{},{:.1},{},{},{}",
                q(&c.name),
                q(&m.id),
                m.axial,
                m.usage.map_or(String::new(), share),
                q(&m.governs),
                m.slack
            );
        }
    }
    out
}

/// Today's date (UTC) as `YYYY-MM-DD`, from the system clock
/// ([`crate::ifc::iso_time`]'s date).
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    crate::ifc::iso_time(secs)[..10].to_owned()
}

/// Counts the weight and quantities of a tower with joint details into
/// `run` when the run did not (it counts them only where every joint is
/// defined), for the report's section; the bolt libraries beside `dir`.
/// What cannot be counted is left out, said in the run's notes.
pub fn with_quantities(
    run: &mut ohl_structure_link::StructureRun,
    structure: &StructureType,
    text: &str,
    sections: &ohl_sections::SectionLibrary,
    dir: Option<&std::path::Path>,
) {
    if run.quantities.is_some()
        || structure.model.is_some()
        || (structure.connections.is_empty()
            && structure.plates.is_empty()
            && structure.splices.is_empty())
    {
        return;
    }
    let bolts = dir
        .map(|d| ohl_structures::bolts::BoltLibrary::beside(d).0)
        .unwrap_or_default();
    match ohl_structure_link::structure_quantities(text, sections, &bolts) {
        Ok(q) => run.quantities = Some(q),
        Err(e) => run
            .notes
            .push(format!("weight and quantities not counted: {e}")),
    }
}

/// What [`from_text`] reports on.
pub struct FromText<'a> {
    /// The structure file's text.
    pub text: &'a str,
    /// The file, as shown.
    pub file: &'a str,
    /// Its folder (a model or pole file it names).
    pub dir: Option<&'a std::path::Path>,
    /// The section library.
    pub sections: &'a ohl_sections::SectionLibrary,
    /// Where it was read, in words.
    pub sections_from: &'a str,
    /// The load table.
    pub table: &'a LoadTable,
    /// The recipes of its cases.
    pub recipes: &'a [LoadCaseRecipe],
    /// The extension to stand on (none: as written).
    pub extension: Option<&'a str>,
    /// One case only (none: every case of the table).
    pub case: Option<&'a str>,
    /// Cases whose line values are incomplete, with why.
    pub incomplete: &'a [(String, String)],
    /// Software name and version.
    pub software: &'a str,
    /// The date (none: not written).
    pub date: Option<&'a str>,
}

/// A report: the page, the members' CSV and a summary in lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The HTML page.
    pub html: String,
    /// The members' results ([`members_csv`]).
    pub csv: String,
    /// Per check its largest usage and governing case, one line each.
    pub summary: Vec<String>,
    /// The run reported on.
    pub run: ohl_structure_link::StructureRun,
}

/// Solves the cases of a structure file (each under 200 iterations and
/// 30 s, as the application's results panel) and makes its report.
pub fn from_text(input: &FromText) -> Result<Report, String> {
    use ohl_structures::LibraryItem as _;
    let structure = StructureType::parse(std::path::Path::new("structure.ohls"), input.text)
        .map_err(|e| e.message)?;
    let cases = ohl_structure_link::cases_to_run(input.table, input.recipes, input.case);
    if cases.is_empty() {
        return Err(match input.case {
            Some(c) => format!("no case \"{c}\" in the load table"),
            None => "no case in the load table".into(),
        });
    }
    let budget = ohl_core::budget::Budget::new()
        .max_iterations(200)
        .time_limit(std::time::Duration::from_secs(30));
    let mut run = ohl_structure_link::analyse_structure(
        &ohl_structure_link::RunInput {
            structure: &structure,
            text: input.text,
            dir: input.dir,
            sections: input.sections,
            table: input.table,
            recipes: input.recipes,
            cases: &cases,
            extension: input.extension,
            bolts: None,
            feet: None,
            legs: None,
        },
        &budget,
    )?;
    with_quantities(&mut run, &structure, input.text, input.sections, input.dir);
    let html = report_html(&ReportInput {
        structure: &structure,
        text: input.text,
        file: input.file,
        sections_from: input.sections_from,
        table: input.table,
        recipes: input.recipes,
        run: &run,
        incomplete: input.incomplete,
        software: input.software,
        date: input.date,
    });
    let summary = run
        .checks()
        .iter()
        .flat_map(|s| {
            let mut line = format!(
                "{}: {} in case {}{}",
                s.check,
                pct(s.usage),
                if s.case.is_empty() { "—" } else { &s.case },
                if s.governs.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", s.governs)
                }
            );
            if !s.failed.is_empty() {
                let _ = write!(line, "; {} case(s) not solved", s.failed.len());
            }
            // (O44 L34, question 72) The rows at ends left for a hand
            // detail, counted apart: a line of their own.
            let mut lines = vec![line];
            if s.hand.rows > 0 {
                lines.push(format!(
                    "{} at ends left for a hand detail (counted apart): {}",
                    s.check,
                    s.hand.words()
                ));
            }
            lines
        })
        .collect();
    Ok(Report {
        csv: members_csv(&run),
        html,
        summary,
        run,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usage_just_over_its_capacity_never_reads_as_it() {
        for (u, percent, csv) in [
            (0.99996, "100.0 %", "1.0000"),
            (1.0, "100.0 %", "1.0000"),
            (1.00004, "100.004 %", "1.00004"),
            (1.3, "130.0 %", "1.3000"),
        ] {
            assert_eq!([pct(Some(u)), share(u)], [percent, csv]);
        }
        assert_eq!(pct(Some(f64::INFINITY)), "∞");
    }
}
