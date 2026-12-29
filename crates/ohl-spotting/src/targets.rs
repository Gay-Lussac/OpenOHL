// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The obstacles of a route ([`crate::obstacles`]) from a clearance rule
//! file's point rules and the points of their classes — the coded survey
//! objects and the LiDAR points — by the rules as the clearance checks
//! read them (`ohl_clearance`: classes and roles, weather cases, required
//! distances by voltage, altitude). Never a second copy of the rules.

use ohl_clearance::{Requirement, Rule, Target};

use crate::Condition;
use crate::obstacles::{Obstacle, ObstacleRule};
use crate::route::RouteProblem;

/// The clearance rules for a spotting run and how their targets are read
/// ([`add_obstacles`]).
#[derive(Debug, Clone, Copy)]
pub struct ObstacleSource<'a> {
    /// The rule file's rules (its point rules are kept; the others said).
    pub rules: &'a [Rule],
    /// The class scheme of the points (the rules' roles resolved by it).
    pub scheme: &'a ohl_lidar::ClassScheme,
    /// The line's nominal voltage, kV (none: a rule whose distance
    /// depends on the voltage at its table's largest distance).
    pub voltage_kv: Option<f64>,
    /// How far from the centreline in plan the points were read, m
    /// ([`read_width`]).
    pub read_width: f64,
}

/// Whether spotting keeps a rule: a point rule, not a screen, for the
/// voltage given.
fn kept(rule: &Rule, kv: Option<f64>) -> bool {
    matches!(rule.target, Target::Points { .. })
        && !rule.screen
        && (rule.vertical.is_some() || rule.radial.is_some())
        && kv.is_none_or(|kv| rule.checks_voltage(Some(kv)))
}

/// The classes of the point rules spotting keeps, sorted: the points to
/// read.
pub fn obstacle_classes(
    rules: &[Rule],
    scheme: &ohl_lidar::ClassScheme,
    kv: Option<f64>,
) -> Vec<u8> {
    let mut out: Vec<u8> = rules
        .iter()
        .filter(|r| kept(r, kv))
        .flat_map(|r| r.point_classes(|role| scheme.codes_with_role(role)))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// A distance of a rule at `kv`, m, and whether a table's largest was
/// taken (no voltage given).
fn distance(rule: &Rule, q: &Requirement, kv: Option<f64>) -> Result<(f64, bool), String> {
    match (kv, q) {
        (Some(kv), q) => q
            .at(kv)
            .map(|d| (d, false))
            .map_err(|e| format!("rule \"{}\": {e}", rule.name)),
        (None, Requirement::Fixed(d)) => Ok((*d, false)),
        (None, Requirement::ByVoltage(rows)) => {
            Ok((rows.iter().map(|r| r.1).fold(0.0, f64::max), true))
        }
        (None, Requirement::Formula { .. }) => Err(format!(
            "rule \"{}\": its distance grows with the voltage without a largest: give the \
             line's nominal voltage",
            rule.name
        )),
    }
}

/// How far from the centreline in plan the targets are to be read, m: the
/// line's half width, the largest distance of a point rule kept (at the
/// altitude of the highest wire point plus 200 m) and twice the wire's
/// swing in the run's conditions as estimated before spotting, plus 10 m.
/// A run whose requirements reach farther says so (NOT ON THE SAFE SIDE).
pub fn read_width(rp: &RouteProblem, rules: &[Rule], kv: Option<f64>) -> f64 {
    let p = &rp.problem;
    let h = rp.wire_top + 200.0;
    let mut reach = 0.0_f64;
    for r in rules.iter().filter(|r| kept(r, kv)) {
        let f = ohl_clearance::rules::Altitude::of(r.altitude.as_ref(), h);
        let d = |q: &Option<Requirement>| {
            q.as_ref()
                .and_then(|q| distance(r, q, kv).ok())
                .map_or(0.0, |d| d.0 * f)
        };
        reach = reach.max(d(&r.radial)).max(if r.vertical.is_some() {
            r.vertical_band
        } else {
            0.0
        });
    }
    let params = p.params();
    let mut swing = p.swing_bound(params.design, p.design_cos);
    for c in &p.cases {
        swing = swing.max(p.swing_bound(c.parameter, c.parameter / c.vertical_parameter));
    }
    p.obstacles.half_width + reach + 2.0 * swing + 10.0
}

/// Adds the obstacles of `source` to the route's problem, with what is
/// left out said in its notes. `read` hands over the targets one by one:
/// (x, y, z) in the project's coordinates and class — the coded survey
/// objects (raised by their object heights) and the LiDAR points of the
/// rules' classes ([`obstacle_classes`]); its notes come before those of
/// the rules. Each target is taken as it comes and only those the ground
/// clearance does not keep already are held
/// ([`crate::Problem::kept_by_ground`]).
pub fn add_obstacles(
    rp: &mut RouteProblem,
    source: &ObstacleSource<'_>,
    read: impl FnOnce(&mut dyn FnMut([f64; 3], u8)) -> Result<Vec<String>, String>,
) -> Result<(), String> {
    let names: Vec<String> = if rp.condition_names.is_empty() {
        vec![rp.design_name.clone()]
    } else {
        rp.condition_names.clone()
    };
    let with_cases = !rp.problem.cases.is_empty();
    let cond = |k: usize| {
        if with_cases {
            Condition::Case(k)
        } else {
            Condition::Design
        }
    };
    let kv = source.voltage_kv;
    let mut notes: Vec<String> = Vec::new();
    let mut largest_taken: Vec<&str> = Vec::new();
    let mut other_lines = false;
    // Per class, the rules kept on it (index in `rules`).
    let mut by_class: Vec<Vec<usize>> = vec![Vec::new(); 256];
    let mut rules: Vec<ObstacleRule> = Vec::new();
    // Per rule kept: its vertical and radial distances (before altitude).
    let mut wanted: Vec<(&Rule, Option<f64>, Option<f64>)> = Vec::new();
    for r in source.rules {
        match &r.target {
            Target::OtherLines => other_lines = true,
            Target::Ground => {
                let applies = names.iter().any(|n| ohl_clearance::applies(r, n));
                if let Some(q) = &r.vertical
                    && applies
                {
                    let (d, _) = distance(r, q, kv)?;
                    let d =
                        d * ohl_clearance::rules::Altitude::of(r.altitude.as_ref(), rp.wire_top);
                    if d > rp.problem.clearance + 1e-9 {
                        notes.push(format!(
                            "NOT ON THE SAFE SIDE: ground rule \"{}\" of the rule file requires \
                             {d:.2} m, more than the ground clearance {:.2} m kept: the rule \
                             file's ground rules are not read by spotting — the ground can be \
                             nearer than the rule allows; give a ground clearance of at least \
                             {d:.2} m",
                            r.name, rp.problem.clearance
                        ));
                    }
                }
            }
            Target::SameLine { .. } => {}
            Target::Points { .. } if r.screen => notes.push(format!(
                "screen \"{}\" not used: a band in plan the placement cannot change (the \
                 Vertical clearances window reports its points on the saved line)",
                r.name
            )),
            Target::Points { .. } => {}
        }
        if !kept(r, kv) {
            continue;
        }
        let conditions: Vec<Condition> = names
            .iter()
            .enumerate()
            .filter(|(_, n)| ohl_clearance::applies(r, n))
            .map(|(k, _)| cond(k))
            .collect();
        if conditions.is_empty() {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: point rule \"{}\" applies to none of the run's \
                 conditions ({}), so its targets are not checked: they can be nearer the wire \
                 than the rule allows in its own weather cases ({}); choose one of them in Also \
                 checked in (--check-case), or check the saved line (Vertical/Radial \
                 clearances)",
                r.name,
                names.join(", "),
                r.cases.join(", ")
            ));
            continue;
        }
        let classes = r.point_classes(|role| source.scheme.codes_with_role(role));
        if classes.is_empty() {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: point rule \"{}\": no class of the class scheme \"{}\" \
                 matches it, so nothing is checked by it; give the class scheme the rule file \
                 is written for",
                r.name, source.scheme.name
            ));
            continue;
        }
        let mut at = |q: &Option<Requirement>| -> Result<Option<f64>, String> {
            q.as_ref()
                .map(|q| {
                    let (d, largest) = distance(r, q, kv)?;
                    if largest && !largest_taken.contains(&r.name.as_str()) {
                        largest_taken.push(&r.name);
                    }
                    Ok(d)
                })
                .transpose()
        };
        let (v, rad) = (at(&r.vertical)?, at(&r.radial)?);
        if r.calculation.is_some() {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: point rule \"{}\" names its own calculation, not used: \
                 it is kept in the run's conditions at the design tension — a wire solved by \
                 the rule's calculation can hang lower; check the saved line (Vertical/Radial \
                 clearances)",
                r.name
            ));
        }
        let k = rules.len();
        for c in classes {
            by_class[c as usize].push(k);
        }
        rules.push(ObstacleRule {
            name: r.name.clone(),
            conditions,
            band: r.vertical_band,
            depth: r.vertical_depth,
            low: 0,
            low_reach: 0.0,
        });
        wanted.push((r, v, rad));
    }
    // The centreline in plan: each target projected on every segment it is
    // within the width read of (near an angle point on both).
    let centre: Vec<[f64; 2]> = rp.centreline.iter().map(|p| [p[0], p[1]]).collect();
    let mut segments = Vec::new();
    let mut start = 0.0;
    for w in centre.windows(2) {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let len = dx.hypot(dy);
        if len > 0.0 {
            segments.push((w[0], [dx / len, dy / len], len, start));
            start += len;
        }
    }
    let width = if source.read_width > 0.0 {
        source.read_width
    } else {
        f64::INFINITY
    };
    let mut targets = Vec::new();
    let (problem, wire_top) = (&rp.problem, rp.wire_top);
    let said = read(&mut |xyz: [f64; 3], class: u8| {
        let on = &by_class[class as usize];
        if on.is_empty() {
            return;
        }
        for &(a, d, len, s0) in &segments {
            let (rx, ry) = (xyz[0] - a[0], xyz[1] - a[1]);
            let t = (rx * d[0] + ry * d[1]).clamp(0.0, len);
            let offset = (rx - t * d[0]).hypot(ry - t * d[1]);
            if offset > width {
                continue;
            }
            for &k in on {
                let (r, v, rad) = wanted[k];
                // Never below the wire's highest point (conservative).
                let f =
                    ohl_clearance::rules::Altitude::of(r.altitude.as_ref(), wire_top.max(xyz[2]));
                for (d, radial) in [(v, false), (rad, true)] {
                    let Some(d) = d else {
                        continue;
                    };
                    let target = Obstacle {
                        station: s0 + t,
                        offset,
                        z: xyz[2],
                        distance: d * f,
                        rule: k as u32,
                        class,
                        radial,
                    };
                    if problem.kept_by_ground(&target, &rules[k]) {
                        rules[k].leave_out(&target);
                    } else {
                        targets.push(target);
                    }
                }
            }
        }
    })?;
    if !rules.is_empty() {
        notes.push(
            "Conservative: every obstacle projected on the centreline and taken in the wire's \
             vertical plane at the lowest wire point's height (a distance in that plane is \
             never more than in space), within the line's width and the wire's swing aside; a \
             target above the wire is taken as passed over (the wire above it by the rule's \
             distance), a radial clearance kept outside the 16-gon circumscribed about its \
             circle; exclusion zones near the clamps not used"
                .to_owned(),
        );
        notes.push(
            "NOT ON THE SAFE SIDE: the structures' own sites are not checked against the \
             obstacles: a structure can be proposed on a coded object or in a tree stand, \
             where it cannot be built or its clearances differ from a span's; check the sites, \
             or keep structures out of them (--forbid)"
                .to_owned(),
        );
    }
    if !largest_taken.is_empty() {
        notes.push(format!(
            "Conservative: no nominal voltage given: rule(s) {} at their table's largest \
             distance",
            largest_taken.join(", ")
        ));
    }
    if other_lines {
        notes.push(
            "NOT ON THE SAFE SIDE: the rule file's rules to other lines' wires are not checked \
             by spotting: a crossing line can be nearer than its rule allows; survey it as a \
             coded object of a point rule's class, or check the saved line (Radial clearances)"
                .to_owned(),
        );
    }
    rp.notes.retain(|n| n != crate::route::NO_OBSTACLES_NOTE);
    rp.notes.extend(said);
    rp.notes.extend(notes);
    rp.problem.obstacles.rules = rules;
    rp.problem.obstacles.targets = targets;
    rp.problem.obstacles.read_width = source.read_width;
    Ok(())
}

/// What the obstacles of a result came to, in words (none without
/// obstacles), and a note when their requirements reach farther than the
/// targets were read.
pub fn obstacle_lines(rp: &RouteProblem, result: &crate::Spotting) -> (Vec<String>, Vec<String>) {
    let o = &rp.problem.obstacles;
    let (mut lines, mut notes) = (Vec::new(), Vec::new());
    if o.rules.is_empty() {
        return (lines, notes);
    }
    let (kept, implied) = result.obstacle_requirements;
    lines.push(format!(
        "obstacles: {} target(s) of {} point rule(s) ({}): {kept} requirement(s) checked span \
         by span, {implied} kept by the ground clearance already",
        o.targets.len() + o.rules.iter().map(|r| r.low).sum::<usize>(),
        o.rules.len(),
        o.rules
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ));
    let least = result
        .spans
        .iter()
        .enumerate()
        .filter_map(|(k, s)| Some((k, s.obstacle?)))
        .min_by(|a, b| a.1.margin.total_cmp(&b.1.margin));
    if let Some((k, h)) = least {
        let t = &o.targets[h.target];
        lines.push(format!(
            "least margin to an obstacle {:.2} m in span {}–{}: rule {} ({:.2} m), class {} at \
             {:.1} m, {:.1} m from the centreline",
            h.margin,
            k + 1,
            k + 2,
            o.rules[t.rule as usize].name,
            t.distance,
            t.class,
            rp.route.stationing.shown(t.station),
            t.offset
        ));
    }
    if o.read_width > 0.0 && result.obstacle_reach > o.read_width + 1e-9 {
        notes.push(format!(
            "NOT ON THE SAFE SIDE: the targets were read within {:.1} m of the centreline, but \
             the requirements reach {:.1} m (the line's half width, the wire's swing in the \
             wind, the rules' distances): a target between is left out and can be nearer the \
             wire than its rule allows; read a wider corridor",
            o.read_width, result.obstacle_reach
        ));
    }
    (lines, notes)
}
