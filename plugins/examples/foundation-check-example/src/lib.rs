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
//! - E 6: a load case made for it (its clause ends with "E 6") must be there.
//!
//! Build with `cargo build --release --target wasm32-wasip2`.

wit_bindgen::generate!({
    path: "../../../crates/ohl-plugins/wit",
    world: "ohl:plugin/foundation-code-plugin",
    generate_all,
});

use exports::ohl::plugin::foundation_check::{
    BasisGiven, CaseUse, FoundationCase, FoundationMethod, GroundChange, Guest as Check,
    MethodKind, MethodResult, Place, Quantity, Situation, SituationResult, Subject, Verdict,
};

/// The method with the structure's own weight apart.
const APART: &str = "example-apart";
/// The method with one factor on everything.
const WHOLE: &str = "example-whole";
/// The same, on loads with their own code's factor on again.
const BACK_ON: &str = "example-back-on";

const LOADS: f64 = 1.23;
const FRICTION: f64 = 1.17;
const STRENGTH: f64 = 1.29;
const ROTATION: f64 = 0.007;
const DEPTH: f64 = 1.13;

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
            APART => 1.0,
            WHOLE | BACK_ON => LOADS,
            m => {
                return Err(format!(
                    "no method {m} (it gives: {APART}, {WHOLE}, {BACK_ON})"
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
        let mut situations = Vec::new();
        // (Without a load case there is nothing to calculate.)
        if !subject.cases.is_empty() {
            situations.push(Situation {
                name: "failure of the ground".into(),
                purpose: "E 3 (invented)".into(),
                cases: cases(LOADS, weight, "E 1 (invented)"),
                ground: vec![
                    change(Quantity::FrictionTangent, FRICTION),
                    change(Quantity::Cohesion, STRENGTH),
                    change(Quantity::UndrainedStrength, STRENGTH),
                ],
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
        _method: String,
        subject: Subject,
        basis: BasisGiven,
        results: Vec<SituationResult>,
    ) -> Result<Vec<Verdict>, String> {
        let mut out = vec![depth(&subject)?];
        for r in &results {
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
