// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What governed a proposal (roadmap O33 part 2): for each structure and
//! each span, every limit it was checked against — its value, the limit,
//! the condition it is largest in — and the one it uses most.
//!
//! Each limit's **share used** is what the proposal takes of what is
//! allowed, 1 at the limit (above 1: broken, which a kept proposal never
//! is):
//! - wind span, largest weight span, swing: the value over its limit;
//! - least weight span: the limit over the smallest weight span;
//! - uplift (limit 0): 1 − the smallest weight span over the wind span (on
//!   level ground a structure's weight span is its wind span: 0; at the
//!   point of being pulled up its weight span is 0: 1);
//! - ground clearance: the clearance required over the clearance there;
//! - an obstacle: its rule's distance over that distance plus the margin
//!   the wire keeps above what it requires.
//!
//! The limit of the largest share **governs** the structure or the span:
//! the nearest to stopping a cheaper placement there.

use std::fmt::Write as _;

use ohl_core::text::csv_field;

use crate::route::RouteProblem;
use crate::{Condition, Problem, Spotting};

/// A limit a structure or a span is checked against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// The structure's wind span against its type's allowable one, m.
    WindSpan,
    /// Its largest weight span against its type's allowable one, m.
    WeightSpan,
    /// Its smallest weight span against its type's least weight span, m.
    LeastWeightSpan,
    /// Its smallest weight span against 0 (pulled up), m.
    Uplift,
    /// Its suspension strings' largest swing across the line against their
    /// limit, degrees.
    Swing,
    /// The span's smallest vertical clearance to the ground against the
    /// one required, m.
    Ground,
    /// The span's least margin to an obstacle: its target
    /// ([`crate::Obstacles::targets`]); distances in m.
    Obstacle(usize),
}

impl Limit {
    /// Its name in the report.
    pub fn name(&self) -> &'static str {
        match self {
            Limit::WindSpan => "wind span",
            Limit::WeightSpan => "weight span",
            Limit::LeastWeightSpan => "least weight span",
            Limit::Uplift => "uplift",
            Limit::Swing => "swing",
            Limit::Ground => "ground",
            Limit::Obstacle(_) => "obstacle",
        }
    }

    /// Its unit.
    fn unit(&self) -> &'static str {
        match self {
            Limit::Swing => "°",
            _ => " m",
        }
    }
}

/// A limit as a structure or a span uses it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Use {
    /// The limit.
    pub limit: Limit,
    /// The value checked: m, or degrees for the swing (for an obstacle:
    /// its rule's distance plus the margin kept).
    pub value: f64,
    /// What it is checked against (the same unit).
    pub allowed: f64,
    /// The condition of the value (none: the same in every condition, the
    /// wind span).
    pub condition: Option<Condition>,
    /// The share of what is allowed used: 1 at the limit (see the module).
    pub share: f64,
}

/// What governed a proposal ([`governed`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Governed {
    /// Per structure, in station order: every limit it is checked
    /// against.
    pub structures: Vec<Vec<Use>>,
    /// Per span, the same.
    pub spans: Vec<Vec<Use>>,
}

/// The limit of the largest share (the first of equal ones; none: no
/// limit checked).
pub fn most(uses: &[Use]) -> Option<&Use> {
    uses.iter()
        .reduce(|a, b| if b.share > a.share { b } else { a })
}

/// `need` over `there`: 0 when nothing is needed, infinite when nothing is
/// there.
fn over(need: f64, there: f64) -> f64 {
    if need <= 0.0 {
        0.0
    } else if there <= 0.0 {
        f64::INFINITY
    } else {
        need / there
    }
}

/// Every limit each structure and span of `result` (of `problem`) is
/// checked against, as the run checked it.
pub fn governed(problem: &Problem, result: &Spotting) -> Governed {
    let structures = result
        .structures
        .iter()
        .map(|p| {
            let cand = &problem.candidates[p.candidate];
            let mut out = Vec::new();
            if let Some(l) = p.limits {
                out.push(Use {
                    limit: Limit::WindSpan,
                    value: p.wind_span,
                    allowed: l.wind_span,
                    condition: None,
                    share: over(p.wind_span, l.wind_span),
                });
                let (w, c) = p.weight_largest;
                out.push(Use {
                    limit: Limit::WeightSpan,
                    value: w,
                    allowed: l.weight_span,
                    condition: Some(c),
                    share: over(w, l.weight_span),
                });
                if let Some(m) = l.min_weight_span {
                    let (w, c) = p.weight_smallest;
                    out.push(Use {
                        limit: Limit::LeastWeightSpan,
                        value: w,
                        allowed: m,
                        condition: Some(c),
                        share: over(m, w),
                    });
                }
            }
            if result.uplift && !cand.dead_end {
                let (w, c) = p.weight_smallest;
                out.push(Use {
                    limit: Limit::Uplift,
                    value: w,
                    allowed: 0.0,
                    condition: Some(c),
                    share: if p.wind_span > 0.0 {
                        (1.0 - w / p.wind_span).max(0.0)
                    } else {
                        f64::INFINITY
                    },
                });
            }
            if let Some(s) = p.swing {
                out.push(Use {
                    limit: Limit::Swing,
                    value: s.angle_deg,
                    allowed: s.max_deg,
                    condition: Some(s.condition),
                    share: over(s.angle_deg, s.max_deg),
                });
            }
            out
        })
        .collect();
    let spans = result
        .spans
        .iter()
        .map(|s| {
            let mut out = vec![Use {
                limit: Limit::Ground,
                value: s.clearance,
                allowed: problem.clearance,
                condition: Some(result.clearance_condition),
                share: over(problem.clearance, s.clearance),
            }];
            if let Some(h) = s.obstacle {
                let d = problem.obstacles.targets[h.target].distance;
                out.push(Use {
                    limit: Limit::Obstacle(h.target),
                    value: d + h.margin,
                    allowed: d,
                    condition: Some(h.condition),
                    share: over(d, d + h.margin),
                });
            }
            out
        })
        .collect();
    Governed { structures, spans }
}

/// A condition's name in the report.
fn condition_name(rp: &RouteProblem, c: Option<Condition>) -> String {
    c.map_or("every condition".into(), |c| {
        rp.condition_name(c).to_owned()
    })
}

/// What a limit is in words: the obstacle's rule, class and place, else
/// its name.
fn what(rp: &RouteProblem, u: &Use) -> String {
    match u.limit {
        Limit::Obstacle(k) => {
            let o = &rp.problem.obstacles;
            let t = &o.targets[k];
            format!(
                "rule {} (class {} at {:.1} m, {:.1} m from the centreline)",
                o.rules[t.rule as usize].name,
                t.class,
                rp.route.stationing.shown(t.station),
                t.offset
            )
        }
        l => l.name().to_owned(),
    }
}

/// The limit used most, in a few words: "weight span 96 % in cold"
/// (empty: none checked).
pub fn short(rp: &RouteProblem, uses: &[Use]) -> String {
    most(uses).map_or(String::new(), |u| {
        let name = match u.limit {
            Limit::Obstacle(k) => {
                let o = &rp.problem.obstacles;
                format!("rule {}", o.rules[o.targets[k].rule as usize].name)
            }
            l => l.name().to_owned(),
        };
        let at = match u.condition {
            Some(c) => format!(" in {}", rp.condition_name(c)),
            None => String::new(),
        };
        format!("{name} {:.0} %{at}", 100.0 * u.share)
    })
}

/// Every limit, one per line: "weight span 431.2 m of 450.0 m in cold
/// (96 %)"; the one used most first, marked.
pub fn detail(rp: &RouteProblem, uses: &[Use]) -> String {
    let mut order: Vec<&Use> = uses.iter().collect();
    order.sort_by(|a, b| b.share.total_cmp(&a.share));
    let mut out = String::new();
    for (k, u) in order.iter().enumerate() {
        let unit = u.limit.unit();
        let (value, allowed) = match u.limit {
            Limit::LeastWeightSpan => (
                format!("{:.1}{unit}", u.value),
                format!("at least {:.1}{unit}", u.allowed),
            ),
            Limit::Uplift => (format!("{:.1}{unit}", u.value), "at least 0 m".into()),
            Limit::Ground | Limit::Obstacle(_) => (
                format!("{:.2}{unit}", u.value),
                format!("{:.2}{unit} required", u.allowed),
            ),
            _ => (
                format!("{:.1}{unit}", u.value),
                format!("of {:.1}{unit}", u.allowed),
            ),
        };
        let _ = writeln!(
            out,
            "{}{} {value} {allowed} in {} ({:.0} %)",
            if k == 0 { "governed by " } else { "" },
            what(rp, u),
            condition_name(rp, u.condition),
            100.0 * u.share
        );
    }
    if out.is_empty() {
        out.push_str("no limit checked");
    }
    out.trim_end().to_owned()
}

/// The header of [`report_csv`].
pub const REPORT_CSV_HEADER: &str = "kind,item,station m,type,extension,angle °,governed by,\
use %,in,wind span m,allowable wind span m,largest weight span m,largest in,allowable weight \
span m,smallest weight span m,smallest in,least weight span m,uplift checked,swing °,swing limit \
°,swing in,length m,wire length m,ground clearance m,required clearance m,ground in,ground at station \
m,obstacle margin m,obstacle rule,obstacle class,obstacle station m,obstacle offset m,obstacle \
distance m,obstacle in";

/// The report of what governed, as `ohl spot --report` writes it and the
/// window saves it: one row per structure (`structure`) and per span
/// (`span`, from the structure before), every limit with its value and
/// condition, the one used most; then what governed the run (`summary`)
/// and every note (`note`), what is left out among them. Stations as
/// shown along the route.
pub fn report_csv(rp: &RouteProblem, result: &Spotting) -> String {
    let g = governed(&rp.problem, result);
    let shown = |s: f64| format!("{:.2}", rp.route.stationing.shown(s));
    let name = |c: Condition| csv_field(rp.condition_name(c));
    let opt = |v: Option<f64>, digits: usize| v.map_or(String::new(), |x| format!("{x:.digits$}"));
    let head = |uses: &[Use]| match most(uses) {
        Some(u) => format!(
            "{},{:.1},{}",
            csv_field(&what(rp, u)),
            100.0 * u.share,
            csv_field(&condition_name(rp, u.condition))
        ),
        None => ",,".into(),
    };
    let mut out = String::from(REPORT_CSV_HEADER);
    out.push('\n');
    for (k, (p, uses)) in result.structures.iter().zip(&g.structures).enumerate() {
        let c = &rp.problem.candidates[p.candidate];
        let limit = |l: Limit| uses.iter().find(|u| u.limit == l);
        let _ = writeln!(
            out,
            "structure,{},{},{},{},{:.2},{},{:.2},{},{:.2},{},{},{:.2},{},{},{},{},{},{},,,,,,,,,,,,,",
            k + 1,
            shown(p.station),
            csv_field(&c.structure_type),
            csv_field(c.extension.as_deref().unwrap_or("")),
            p.angle_deg,
            head(uses),
            p.wind_span,
            opt(p.limits.map(|l| l.wind_span), 2),
            p.weight_largest.0,
            name(p.weight_largest.1),
            opt(p.limits.map(|l| l.weight_span), 2),
            p.weight_smallest.0,
            name(p.weight_smallest.1),
            opt(p.limits.and_then(|l| l.min_weight_span), 2),
            if limit(Limit::Uplift).is_some() {
                "yes"
            } else {
                ""
            },
            opt(p.swing.map(|s| s.angle_deg), 2),
            opt(p.swing.map(|s| s.max_deg), 2),
            p.swing.map_or(String::new(), |s| name(s.condition)),
        );
    }
    for (k, (s, uses)) in result.spans.iter().zip(&g.spans).enumerate() {
        let o = &rp.problem.obstacles;
        let obstacle = match s.obstacle {
            Some(h) => {
                let t = &o.targets[h.target];
                format!(
                    "{:.3},{},{},{},{:.2},{:.2},{}",
                    h.margin,
                    csv_field(&o.rules[t.rule as usize].name),
                    t.class,
                    shown(t.station),
                    t.offset,
                    t.distance,
                    name(h.condition)
                )
            }
            None => ",,,,,,".into(),
        };
        let _ = writeln!(
            out,
            "span,{}–{},{},,,,{},,,,,,,,,,,,,{:.2},{:.2},{:.3},{:.2},{},{},{obstacle}",
            k + 1,
            k + 2,
            shown(result.structures[k].station),
            head(uses),
            s.length,
            s.wire_length,
            s.clearance,
            rp.problem.clearance,
            name(result.clearance_condition),
            shown(s.clearance_at),
        );
    }
    for line in crate::route::conditions_summary(rp, result) {
        let _ = writeln!(out, "summary,{}", csv_field(&line));
    }
    for n in &rp.notes {
        let _ = writeln!(out, "note,{}", csv_field(n));
    }
    out
}
