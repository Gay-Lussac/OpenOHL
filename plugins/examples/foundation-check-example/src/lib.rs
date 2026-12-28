// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Example plugin for the `foundation-check` interface (2026-12-22): a
//! foundation judged by a plugin.
//!
//! **An illustration, not a norm.** Every rule and every number is invented,
//! odd on purpose, and is no design code's:
//!
//! - E 1: every load on the structure × 1.23, its own weight × 1
//!   (method `example-apart`) or × 1.23 too (`example-whole`); a factor the
//!   load cases' own design code had on them stays off. `example-back-on`
//!   puts it on again, × 1.23, and asks for it where it is not known;
//! - E 2: the tangent of the friction angle ÷ 1.17, both strengths ÷ 1.29;
//! - E 3: by every failure method the calculator has for the foundation,
//!   demand over resistance at most 1, at each foot and for the structure
//!   on all its feet;
//! - E 4: a rotation of at most 0.007, under the loads as they are;
//! - E 5: the underside at least 1.13 m below the surface;
//! - E 6: a load case made for it (its clause ends with "E 6") must be there;
//! - E 7 to E 9 (`example-apart` only): what the leg's hold (E 7), chimney, pad
//!   and block (E 8) and a frame's beams (E 9) take under the loads of E 1, at
//!   most the numbers of [`LIMITS`];
//! - E 10 (the same): at least 41 mm of concrete over the bars;
//! - E 11 (the same): the slope as a whole, with the foundation on it, under
//!   the loads of E 1 in the ground of E 2: F at least 1.07. Only where the
//!   program says that the user asked for it (the word `slope_method`).
//!
//! `example-concrete` has E 7 to E 10 alone and says nothing of the ground: the
//! program names that with the outcome, which is then no pass. `example-whole`
//! and `example-back-on` say nothing of what is inside the concrete: the
//! program then names those parts with the outcome, as it does for any code.
//! **A verdict stands for a method of the calculator only where its title or
//! its words name it** (its title or id), so there is one verdict per method
//! here.
//!
//! Build with `cargo build --release --target wasm32-wasip2`.

wit_bindgen::generate!({
    path: "../../../crates/ohl-plugins/wit",
    world: "ohl:plugin/foundation-code-plugin",
    generate_all,
});

use exports::ohl::plugin::foundation_check::{
    BasisGiven, CaseUse, FoundationCase, FoundationMethod, GroundChange, Guest as Check,
    MethodKind, MethodResult, NamedValue, Place, Quantity, Situation, SituationResult, Subject,
    Verdict,
};

/// The method with the structure's own weight apart.
const APART: &str = "example-apart";
/// The method with one factor on everything.
const WHOLE: &str = "example-whole";
/// The same, on loads with their own code's factor on again.
const BACK_ON: &str = "example-back-on";

/// What is inside the concrete alone.
const CONCRETE: &str = "example-concrete";

const LOADS: f64 = 1.23;
const FRICTION: f64 = 1.17;
const STRENGTH: f64 = 1.29;
const ROTATION: f64 = 0.007;
const DEPTH: f64 = 1.13;

/// The least concrete over a bar (E 10), m.
const COVER: f64 = 0.041;

/// The least F of the slope as a whole (E 11).
const SLOPE: f64 = 1.07;

/// The most of a value of what is inside the concrete.
struct Limit {
    /// What the ids of the calculator's methods it is for start with.
    of: &'static str,
    /// The value's symbol.
    symbol: &'static str,
    most: f64,
    unit: &'static str,
}

const fn limit(of: &'static str, symbol: &'static str, most: f64, unit: &'static str) -> Limit {
    Limit {
        of,
        symbol,
        most,
        unit,
    }
}

/// All invented. A real code takes them from the strengths of concrete and
/// steel, which are not in the results.
const LIMITS: [Limit; 16] = [
    // Cleats, plates and bolt ends on the concrete; steel of stub and bolts;
    // the concrete over them pulled out; bolts and stub across.
    limit("hold-", "p", 13.7e6, "Pa"),
    limit("hold-", "\u{3c3}", 217e6, "Pa"),
    limit("hold-pull", "T", 113.7e3, "N"),
    limit("hold-cone", "s", 0.73e6, "Pa"),
    limit("hold-shear", "Vb", 47.3e3, "N"),
    limit("hold-shear", "V", 61.3e3, "N"),
    // Bars and links, and the bond at the bars' ends; concrete pressed, pulled
    // and sheared.
    limit("section-", "\u{3c3}_s", 391e6, "Pa"),
    limit("section-", "\u{3c3}_w", 293e6, "Pa"),
    limit("section-", "\u{3c4}_b", 2.27e6, "Pa"),
    limit("section-", "\u{3c3}_c", 17.9e6, "Pa"),
    limit("section-", "\u{3c3}_ct", 0.37e6, "Pa"),
    limit("section-pad-around", "\u{3c4}", 1.47e6, "Pa"),
    limit("section-pad-shear", "\u{3c4}", 0.53e6, "Pa"),
    limit("section-chimney-shear", "\u{3c4}", 0.53e6, "Pa"),
    limit("section-beam-shear", "\u{3c4}", 0.53e6, "Pa"),
    limit("section-block-shear", "\u{3c4}", 0.53e6, "Pa"),
];

/// Said with every check.
const EXAMPLE: &str = "EXAMPLE RULES, invented, not a norm: a foundation that keeps them can still \
                       fail. To be safe, check it by the norm that applies at the site";

struct Example;

impl Guest for Example {
    fn describe() -> PluginInfo {
        PluginInfo {
            name: "foundation-check-example".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "Example foundation check (an illustration, not a norm)".into(),
        }
    }
}

impl Check for Example {
    fn foundation_methods() -> Vec<FoundationMethod> {
        [
            (APART, "Example rules, the structure's weight apart"),
            (WHOLE, "Example rules, one factor on every load"),
            (
                BACK_ON,
                "Example rules, the load cases' own factor on again",
            ),
            (CONCRETE, "Example rules, the concrete and its steel alone"),
        ]
        .map(|(name, title)| FoundationMethod {
            name: name.into(),
            title: format!("{title} (invented)"),
            shapes: ["embedded", "block", "footing"].map(str::to_owned).to_vec(),
        })
        .to_vec()
    }

    fn basis(method: String, subject: Subject) -> Result<BasisGiven, String> {
        let weight = match method.as_str() {
            APART | CONCRETE => 1.0,
            WHOLE | BACK_ON => LOADS,
            m => {
                return Err(format!(
                    "no method {m} (it gives: {APART}, {WHOLE}, {BACK_ON}, {CONCRETE})"
                ));
            }
        };
        // The factor that was on the case, on again where the method wants
        // it (not known: asked for below).
        let own = |c: &FoundationCase| match method.as_str() {
            BACK_ON => c.own_factor.unwrap_or(1.0),
            _ => 1.0,
        };
        let cases = |factor: f64, weight_factor: f64, source: &str| {
            (0u32..)
                .zip(&subject.cases)
                .map(|(load_case, c)| CaseUse {
                    load_case,
                    factor: factor * own(c),
                    weight_factor: weight_factor * own(c),
                    source: match own(c) {
                        1.0 => source.into(),
                        own => format!("{source}, × {own} of its own code"),
                    },
                })
                .collect::<Vec<_>>()
        };
        let change = |quantity, divide_by| GroundChange {
            quantity,
            divide_by,
            layers: Vec::new(),
            source: "E 2 (invented)".into(),
        };
        let weaker = || {
            vec![
                change(Quantity::FrictionTangent, FRICTION),
                change(Quantity::Cohesion, STRENGTH),
                change(Quantity::UndrainedStrength, STRENGTH),
            ]
        };
        let mut situations = Vec::new();
        // (Without a load case there is nothing to calculate.)
        if !subject.cases.is_empty() && method != CONCRETE {
            situations.push(Situation {
                name: "failure of the ground".into(),
                purpose: "E 3 (invented)".into(),
                cases: cases(LOADS, weight, "E 1 (invented)"),
                ground: weaker(),
                rotation_limit: None,
                resistance_divide_by: 1.0,
                methods: Vec::new(),
            });
            if subject.shape.kind != "footing" {
                situations.push(Situation {
                    name: "rotation".into(),
                    purpose: "E 4 (invented)".into(),
                    cases: cases(1.0, 1.0, ""),
                    ground: Vec::new(),
                    rotation_limit: Some(ROTATION),
                    resistance_divide_by: 1.0,
                    methods: Vec::new(),
                });
            }
        }
        let inside = inside_methods(&subject);
        let concrete = [APART, CONCRETE].contains(&method.as_str());
        if concrete && !subject.cases.is_empty() && !inside.is_empty() {
            situations.push(Situation {
                name: "inside the concrete".into(),
                purpose: "E 7 to E 9 (invented)".into(),
                cases: cases(LOADS, weight, "E 1 (invented)"),
                ground: Vec::new(),
                rotation_limit: None,
                resistance_divide_by: 1.0,
                methods: inside,
            });
        }
        let slope = words(&subject, "slope_method");
        if method == APART && !subject.cases.is_empty() && !slope.is_empty() {
            situations.push(Situation {
                name: "the slope as a whole".into(),
                purpose: "E 11 (invented)".into(),
                cases: cases(LOADS, weight, "E 1 (invented)"),
                ground: weaker(),
                rotation_limit: None,
                resistance_divide_by: 1.0,
                methods: slope,
            });
        }
        let mut needed = Vec::new();
        if !subject.cases.iter().any(|c| c.clause.ends_with("E 6")) {
            needed.push("a load case with the clause \"E 6\" (E 6, invented)".to_owned());
        }
        if method == BACK_ON && subject.cases.iter().any(|c| c.own_factor.is_none()) {
            needed.push("the factor of their own code for every load case (E 1, invented)".into());
        }
        Ok(BasisGiven {
            situations,
            needed,
            not_safe: vec![EXAMPLE.into()],
        })
    }

    fn judge(
        method: String,
        subject: Subject,
        basis: BasisGiven,
        results: Vec<SituationResult>,
    ) -> Result<Vec<Verdict>, String> {
        let mut out = Vec::new();
        if method != CONCRETE {
            out.push(depth(&subject)?);
        }
        if [APART, CONCRETE].contains(&method.as_str()) {
            out.extend(cover(&subject));
        }
        for r in &results {
            let asked = &basis.situations[r.situation as usize].methods;
            if *asked == words(&subject, "slope_method") && !asked.is_empty() {
                out.extend(slope(r));
                continue;
            }
            if !asked.is_empty() {
                out.extend(inside(r));
                continue;
            }
            let rotation = basis.situations[r.situation as usize].rotation_limit;
            let (clause, title, kind) = match rotation {
                Some(_) => ("E 4", "rotation", MethodKind::Rotation),
                None => ("E 3", "failure of the ground", MethodKind::Failure),
            };
            let judge = |place: Place, methods: &[&MethodResult]| {
                let worst = worst(methods, kind);
                Verdict {
                    clause: clause.into(),
                    title: title.into(),
                    place,
                    situation: Some(r.situation),
                    load_case: worst.case,
                    usage: worst.usage,
                    fulfilled: worst.usage.map(|u| u <= 1.0),
                    demand: None,
                    limit: None,
                    unit: String::new(),
                    words: worst.words,
                    not_safe: None,
                }
            };
            for f in &r.feet {
                let methods: Vec<&MethodResult> = f.methods.iter().collect();
                out.push(judge(Place::Foot(f.foot.clone()), &methods));
            }
            if let Some(w) = &r.whole {
                out.push(judge(Place::WholeStructure, &[w]));
            }
        }
        Ok(out)
    }
}

/// E 5.
fn depth(subject: &Subject) -> Result<Verdict, String> {
    let depth = (subject.shape.values.iter())
        .find(|v| v.name == "depth")
        .ok_or("the foundation has no depth")?
        .value;
    Ok(Verdict {
        clause: "E 5".into(),
        title: "depth below the surface".into(),
        place: Place::EveryFoot,
        situation: None,
        load_case: None,
        usage: None,
        fulfilled: Some(depth >= DEPTH),
        demand: Some(depth),
        limit: Some(DEPTH),
        unit: "m".into(),
        words: "at least this deep (invented)".into(),
        not_safe: None,
    })
}

/// The calculator's methods of what is inside this foundation's concrete, by
/// id: the word `inside_methods` of its shape. One compares bolts with
/// published tests and is no rule's.
fn inside_methods(subject: &Subject) -> Vec<String> {
    let mut out = words(subject, "inside_methods");
    out.retain(|id| id != "hold-face");
    out
}

/// The ids in the word `name` of the foundation's shape (none: it is not
/// there).
fn words(subject: &Subject, name: &str) -> Vec<String> {
    (subject.shape.words.iter())
        .filter(|(n, _)| n == name)
        .flat_map(|(_, ids)| ids.split_whitespace())
        .map(str::to_owned)
        .collect()
}

/// E 11: at each foot the load case with the lowest F; the calculator's ratio
/// is 1 / F.
fn slope(r: &SituationResult) -> Vec<Verdict> {
    let all = r
        .feet
        .iter()
        .flat_map(|f| f.methods.iter().map(move |m| (f, m)));
    all.map(|(f, m)| {
        let worst = worst(&[m], MethodKind::Failure);
        let usage = worst.usage.map(|u| u * SLOPE);
        Verdict {
            clause: "E 11".into(),
            title: m.title.clone(),
            place: Place::Foot(f.foot.clone()),
            situation: Some(r.situation),
            load_case: worst.case,
            usage,
            fulfilled: usage.map(|u| u <= 1.0),
            demand: None,
            limit: None,
            unit: String::new(),
            words: match usage {
                Some(u) if u > 0.0 => {
                    format!("F = {:.2}, at least {SLOPE} (invented)", SLOPE / u)
                }
                _ if !m.missing.is_empty() => m.missing.join("; "),
                _ => worst.words,
            },
            not_safe: None,
        }
    })
    .collect()
}

/// E 10: the least cover given of any bars.
fn cover(subject: &Subject) -> Option<Verdict> {
    let least = (subject.shape.values.iter())
        .filter(|v| v.name.ends_with(".cover"))
        .min_by(|a, b| a.value.total_cmp(&b.value))?;
    Some(Verdict {
        clause: "E 10".into(),
        title: "concrete over the bars".into(),
        place: Place::EveryFoot,
        situation: None,
        load_case: None,
        usage: None,
        fulfilled: Some(least.value >= COVER),
        demand: Some(least.value),
        limit: Some(COVER),
        unit: "m".into(),
        words: format!(
            "at least so much (invented); the least given is {}",
            least.name
        ),
        not_safe: None,
    })
}

/// E 7 to E 9: a verdict per method and foot; the beams, sent with every foot,
/// once for the structure.
fn inside(r: &SituationResult) -> Vec<Verdict> {
    let mut out = Vec::new();
    for (k, f) in r.feet.iter().enumerate() {
        for m in &f.methods {
            let (clause, place) = if m.id.starts_with("section-beam") {
                if k > 0 {
                    continue;
                }
                ("E 9", Place::WholeStructure)
            } else if m.id.starts_with("hold-") {
                ("E 7", Place::Foot(f.foot.clone()))
            } else {
                ("E 8", Place::Foot(f.foot.clone()))
            };
            out.push(at_most(m, clause, place, r.situation));
        }
    }
    out
}

/// `m` against [`LIMITS`]: the load case that uses the most of any. A load
/// case without an answer, or whose first value (what the method is about) no
/// limit is for, leaves it open; one without a value uses nothing.
fn at_most(m: &MethodResult, clause: &str, place: Place, situation: u32) -> Verdict {
    let mut out = Verdict {
        clause: clause.into(),
        title: m.title.clone(),
        place,
        situation: Some(situation),
        load_case: None,
        usage: None,
        fulfilled: None,
        demand: None,
        limit: None,
        unit: String::new(),
        words: "not calculated".into(),
        not_safe: None,
    };
    let limit_of =
        |v: &NamedValue| (LIMITS.iter()).find(|l| m.id.starts_with(l.of) && l.symbol == v.symbol);
    let mut open: Option<(u32, String)> = None;
    for c in &m.cases {
        let why = match (&c.unanswered, c.values.first()) {
            (Some(why), _) => Some(why.clone()),
            // (A pad that is not bent this way has a moment of 0.)
            (None, Some(v)) if limit_of(v).is_none() && v.value != 0.0 => {
                Some(format!("no rule for \"{}\"", v.name))
            }
            _ => None,
        };
        if let Some(why) = why {
            open.get_or_insert((c.load_case, why));
            continue;
        }
        // (Without a value nothing acts this way: nothing is used.)
        if out.usage.is_none() {
            (out.usage, out.load_case) = (Some(0.0), Some(c.load_case));
            out.words = "nothing acts this way in any load case".into();
        }
        for (v, l) in c.values.iter().filter_map(|v| Some((v, limit_of(v)?))) {
            let usage = v.value / l.most;
            if out.usage.is_none_or(|u| usage > u || out.demand.is_none()) {
                out.usage = Some(usage);
                out.load_case = Some(c.load_case);
                out.demand = Some(v.value);
                out.limit = Some(l.most);
                out.unit = l.unit.into();
                out.words = format!("{} (limit invented)", v.name);
                // Under which loads, where not simply those of the case.
                if let Some(n) = c.notes.iter().find(|n| n.starts_with("load case ")) {
                    out.words += &format!("; {n}");
                }
            }
        }
    }
    out.fulfilled = out.usage.map(|u| u <= 1.0);
    if let Some((case, why)) = open.filter(|_| out.fulfilled != Some(false)) {
        out.load_case = Some(case);
        (out.usage, out.fulfilled) = (None, None);
        (out.demand, out.limit) = (None, None);
        out.words = why;
    }
    out
}

/// The worst of the methods of one kind.
struct Worst {
    case: Option<u32>,
    usage: Option<f64>,
    words: String,
}

/// The largest ratio of the methods of `kind`; none where one of them has
/// no answer for a load, or none was calculated: what is not known is not
/// taken for kept.
fn worst(methods: &[&MethodResult], kind: MethodKind) -> Worst {
    let open = |words: String, case: Option<u32>| Worst {
        case,
        usage: None,
        words,
    };
    let mut out: Option<Worst> = None;
    let mut unanswered = None;
    for m in methods.iter().filter(|m| m.kind == kind) {
        for c in &m.cases {
            let usage = if c.no_resistance {
                f64::INFINITY
            } else if let Some(r) = c.ratio {
                r
            } else {
                let why = (c.unanswered.clone()).unwrap_or_else(|| "no ratio".into());
                unanswered.get_or_insert((format!("{}: {why}", m.title), c.load_case));
                continue;
            };
            if out.as_ref().is_none_or(|w| w.usage < Some(usage)) {
                out = Some(Worst {
                    case: Some(c.load_case),
                    usage: Some(usage),
                    words: format!("{} governs", m.title),
                });
            }
        }
    }
    match (out, unanswered) {
        // Not kept already, whatever the open one would give.
        (Some(w), _) if w.usage > Some(1.0) => w,
        (_, Some((why, case))) => open(why, Some(case)),
        (Some(w), None) => w,
        (None, None) => open("no method of the calculator could be used".into(), None),
    }
}

export!(Example);
