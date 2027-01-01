// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **conductor jump when ice drops** (ice shedding; roadmap O13,
//! decided 2026-11-02: "Let's go with the simplified for now") — Checks ›
//! Ice shedding… and `ohl ice-shedding`. Built, in active development,
//! not approved yet.
//!
//! The **dynamic method** ([`Method::Dynamic`], 2026-12-27) follows the wire
//! over time instead ([`over_time`]). A rule asks for it; without that
//! word nothing of what follows changes.
//!
//! The **simplified method** ([`Method::Simplified`], the default): when the ice falls off a wire, the wire rises from its iced
//! position towards its bare one and overshoots it. The static rise
//! Δ(x) — the bare position less the iced one at each point x of the
//! span — times the rule's **rebound factor** k gives the jumped
//! position:
//!
//! ```text
//! p_jump(x) = p_iced(x) + k · Δ(x)
//! ```
//!
//! k = 1 is the bare position at rest, above 1 the overshoot. The rule's
//! `factor` defaults to [`Shedding::default_factor`]: with one span shedding
//! alone 2.25, the program's own value above every one of its trials (decided
//! 2026-12-30; 2 before), with every span 2, the undamped rebound of one mass
//! on a linear spring whose load is removed at once. Neither is a published
//! factor nor, for a wire, an **upper bound**: a span swings in several modes
//! at once and stiffens as it tightens (said in the results by
//! [`factor_note`], and what one span alone leaves out in sections of unequal
//! spans by `uneven_note`); a rule may give its own (see the theory page,
//! `docs/theory/ice-shedding.md`).
//!
//! The static rise, by the rule's `shedding`:
//!
//! - [`Shedding::One`] (default): **one span sheds alone**, the others
//!   keep their ice. The span's horizontal tension is taken as held at its
//!   iced value (the neighbouring iced spans hold it through the swinging
//!   strings — the limit of a long section with free strings), so the bare
//!   wire hangs on a catenary of parameter c_b = c_i · w_i / w_b, c_i the
//!   iced span's (fitted to its solved sag), w_i and w_b the wire's
//!   vertical load per metre iced and bare. A **conservative assumption**:
//!   any drop in tension (strings that do not swing freely, a short
//!   section, every span shedding) makes the bare sag larger and the rise
//!   smaller. The rise is vertical.
//! - [`Shedding::All`]: **every span of the wire sheds** at once: the line
//!   solved in the bare case (the section's tensions re-balanced, the
//!   strings swung, the wire's elasticity), Δ the bare point less the
//!   iced one at the same fraction of the span.
//!
//! The bare case is the rule's `bare` case, else the iced case without
//! its ice (the same temperature and wind). The **other wires keep their
//! ice**: they stay where the iced case puts them (the wire above that
//! shed too would rise as well: keeping it iced is the conservative
//! assumption). The clearance is the shortest distance between the jumped
//! wire's polyline and each other wire of the same span (segment against
//! segment, exact), less both wires' outer radii — the jumped wire's
//! bare, the other's iced — and the polylines' error bounds.
//!
//! **The neighbouring spans** (decided 2026-12-06): each other wire of a
//! span sharing one structure with the jumping span (the next span's
//! phases and earth wires near that structure) is measured the same way,
//! and listed when the jump brings the two closer than before (by
//! [`NEXT_CLOSER`] or more); one whose closest place the jump leaves where
//! it was (at the shared structure, where the rise is nil) is counted in
//! the notes, with those closer than required already as iced — that
//! clearance is the wires' at the structure, not the jump's, and the
//! clearance checks between wires measure it. Another line's wires, the jumpers and
//! the structures are not measured (NOT ON THE SAFE SIDE, said in every
//! result: [`NOT_MEASURED_NOTE`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ohl_core::budget::Budget;
use ohl_line::Line;
use ohl_line::solve::SectionShape;
use ohl_weather::WeatherCase;
use serde::{Deserialize, Serialize};

use crate::calculation::Calc;
use crate::checks::{Wire, wires_of};
use crate::geometry::{P3, closest_between_segments, distance};
use crate::rules::{PairVoltage, RawRequirement, Requirement};
use crate::tension::TensionTargets;

pub mod over_time;

/// The rebound factor when a rule with one span shedding alone gives none:
/// above the largest any of our 201 trials needed (2.10), with some 7 % in
/// hand. Our own value, not a published factor and not proven to be the most
/// ([`factor_note`]). Decided 2026-12-30; 2 before.
pub const DEFAULT_FACTOR: f64 = 2.25;

/// The same with every span shedding: 2, the undamped rebound of one mass on
/// a linear spring whose load is removed at once (it swings to twice its
/// static displacement). Too small there, as any factor of this size
/// ([`factor_note`]).
pub const DEFAULT_FACTOR_ALL: f64 = 2.0;

/// Said in every result (decided 2026-12-06): what the jump is not
/// measured against.
pub const NOT_MEASURED_NOTE: &str = "NOT ON THE SAFE SIDE: the jump is measured against the \
    other wires of its span and of the two neighbouring spans only — not against another line's \
    wires, the jumpers or the structures (crossarms, strings). A jumping wire can come closer to \
    one of them, and that clearance is not measured: where one is near, check the span's Jump \
    [m] against its distance by hand.";

/// Said in every result of the simplified method, once (2026-12-28): the
/// wire also swings aside, which it leaves out.
pub const SIDEWAYS_NOTE: &str = "NOT ON THE SAFE SIDE: the simplified method moves a wire up \
    only. Left out: after the drop it also swings aside, without wind too (where its strings \
    hang at an angle, up and down turns into sideways). Unsafe: wires side by side can come \
    closer than shown: 7.9 m where this method shows 11.3 m, on an invented line. To be safe: a \
    margin on the distance, or the wire followed over time (the rule's method \"dynamic\").";

/// The note on a rule's rebound factor (the trials it speaks of:
/// `docs/theory/ice-shedding.md`): the default one is not proven to be the
/// most, and with every span shedding no factor covers a section of unequal
/// spans, a factor of the rule's own neither. With one span shedding a factor
/// of its own is told where it is smaller than the default (2026-12-30: rules
/// kept from before have the 2 written in them); none where it is larger (what
/// that leaves out: `uneven_note`).
pub fn factor_note(rule: &IceSheddingRule) -> Option<String> {
    let name = &rule.name;
    let usual = rule.shedding.default_factor();
    match (rule.shedding, rule.factor == usual) {
        (Shedding::All, true) => Some(format!(
            "NOT ON THE SAFE SIDE: \"{name}\": rebound factor {usual} (the value used \
             when a rule gives none) is too small with every span shedding. Left out: a span \
             swings in several modes at once, it stiffens as it tightens, and long spans throw \
             up a short one beside them. In our own trial calculations (invented spans, no \
             damping; trials, not a validation) the jump was up to 4.1 times the rise at rest \
             with equal spans, and up to 16.7 times in the short spans of sections with unequal \
             ones: no factor of this size covers that. To be safer: the wire followed over time \
             (the rule's method \"dynamic\")"
        )),
        (Shedding::All, false) => Some(format!(
            "NOT ON THE SAFE SIDE where the spans of a section are unequal: \"{name}\": your \
             rebound factor {} multiplies the rise at rest with every span bare. Left out: long \
             spans throw up a short one beside them. In our own trial calculations (invented \
             spans, no damping; trials, not a validation) the jump was up to 4.1 times that rise \
             with equal spans, and up to 16.7 times in the short spans of sections with unequal \
             ones. To be safer: the wire followed over time (the rule's method \"dynamic\"); with \
             equal spans, check that your factor's source means the same rise",
            rule.factor
        )),
        (Shedding::One, true) => Some(format!(
            "NOT ON THE SAFE SIDE (small): \"{name}\": rebound factor {usual} (the value used when \
             a rule gives none) is our own value, not a published factor and not proven to be the \
             most. It is above the largest our own trial calculations needed, 2.10 times the rise \
             with the tension held (invented spans, no damping; trials, not a validation). Left \
             out: other wires and spans can need more. To be safe: a factor of your own, with its \
             source, or a margin on the distance"
        )),
        (Shedding::One, false) if rule.factor < usual => Some(format!(
            "NOT ON THE SAFE SIDE: \"{name}\": your rebound factor {} is smaller than {usual}, the \
             value used when a rule gives none. Left out: a span swings in several modes at once, \
             and it stiffens as it tightens, so the jump can be higher: up to 2.10 times the rise \
             with the tension held in our own trial calculations (invented spans, no damping; \
             trials, not a validation). To be safe: the factor {usual} or more, or the wire \
             followed over time (the rule's method \"dynamic\")",
            rule.factor
        )),
        (Shedding::One, false) => None,
    }
}

/// Spans of a section whose lengths in plan differ by more than this share
/// of the shortest are unequal (`uneven_note`). Small on purpose: from which
/// difference on it matters was not tried.
const UNEVEN: f64 = 0.01;

/// The shortest and the longest span of a section as solved, m in plan, where
/// they are unequal ([`UNEVEN`]).
fn uneven_spans(shape: &SectionShape) -> Option<(f64, f64)> {
    let lengths = shape.spans.iter().filter_map(|s| {
        let (a, b) = (s.points.first()?, s.points.last()?);
        Some((b[0] - a[0]).hypot(b[1] - a[1]))
    });
    let (min, max) = lengths.fold((f64::INFINITY, 0.0f64), |(lo, hi), l| {
        (lo.min(l), hi.max(l))
    });
    (max > min * (1.0 + UNEVEN)).then_some((min, max))
}

/// Said of a rule with one span shedding alone, whatever its factor, where
/// sections it makes jump have unequal spans (`uneven`: each with its shortest
/// and longest span, m): it does not stand for every span shedding at once
/// (2026-12-29).
fn uneven_note(rule: &IceSheddingRule, uneven: &BTreeMap<&str, (f64, f64)>) -> Option<String> {
    let share = |(lo, hi): &(f64, f64)| hi / lo;
    let (most, (lo, hi)) = uneven
        .iter()
        .max_by(|a, b| share(a.1).total_cmp(&share(b.1)))?;
    Some(format!(
        "NOT ON THE SAFE SIDE: \"{}\": one span shedding alone does not stand for every span \
         shedding at once where the spans of a section are unequal: {} (the most: {most}, spans of \
         {lo:.0} to {hi:.0} m). Left out: the long spans throw up a short one beside them. In our \
         own trial calculations (invented spans, no damping; trials, not a validation; the \
         longest span three times the shortest) short spans then jumped up to 3.9 times the rise \
         this rule takes, 3.05 m higher than the factor 2.25 gives. To be safer: the wire \
         followed over time (the rule's method \"dynamic\"), which calculates every span at once too",
        rule.name,
        names(&uneven.keys().map(|s| (*s).to_owned()).collect()),
    ))
}

/// How the jump is found (decided 2026-11-02: the simplified method first;
/// the dynamic one beside it since 2026-12-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Method {
    /// The static rise between the iced and the bare wire times a
    /// rebound factor.
    #[default]
    Simplified,
    /// The wire followed over time from the moment the ice falls
    /// ([`over_time`]): each span of a section alone and every span at
    /// once, the worst taken; the rebound factor is not used.
    Dynamic,
}

impl Method {
    /// `"simplified"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Simplified => "simplified",
            Self::Dynamic => "dynamic",
        }
    }

    /// From its name.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "simplified" => Ok(Self::Simplified),
            "dynamic" => Ok(Self::Dynamic),
            other => Err(format!("method \"{other}\": use simplified or dynamic")),
        }
    }

    /// In words, for tables.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Simplified => "simplified (static rise × rebound factor)",
            Self::Dynamic => "dynamic (the wire followed over time)",
        }
    }
}

/// Which spans of a wire shed their ice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Shedding {
    /// Each span alone, the others keeping their ice: the tension held at
    /// its iced value (the largest static rise).
    #[default]
    One,
    /// Every span of the wire at once: the line solved in the bare case.
    All,
}

impl Shedding {
    /// The rebound factor of a rule that gives none.
    pub fn default_factor(self) -> f64 {
        match self {
            Self::One => DEFAULT_FACTOR,
            Self::All => DEFAULT_FACTOR_ALL,
        }
    }

    /// `"one"` or `"all"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::All => "all",
        }
    }

    /// From its name.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "one" => Ok(Self::One),
            "all" => Ok(Self::All),
            other => Err(format!("shedding \"{other}\": use one or all")),
        }
    }

    /// In words, for tables.
    pub fn describe(self) -> &'static str {
        match self {
            Self::One => "one span alone (tension held)",
            Self::All => "every span of the wire (bare case solved)",
        }
    }
}

/// One rule of the ice shedding check (`[[ice_shedding_rule]]`).
#[derive(Debug, Clone, PartialEq)]
pub struct IceSheddingRule {
    /// Name, for reports.
    pub name: String,
    /// The iced weather cases (names, `*` `?` wildcards); empty: every
    /// case with ice.
    pub cases: Vec<String>,
    /// The bare case after the ice fell (a weather case's name); none:
    /// each iced case without its ice.
    pub bare: Option<String>,
    /// How the wires are solved (none: each section's own calculation).
    pub calculation: Calc,
    /// How the jump is found.
    pub method: Method,
    /// Which spans shed (the dynamic method always takes both).
    pub shedding: Shedding,
    /// The rebound factor k (above 0; [`Shedding::default_factor`] when the
    /// rule gives none; the dynamic method has none).
    pub factor: f64,
    /// A damping of your own with its source, for the dynamic method (none:
    /// no damping, the jump the highest).
    pub damping: Option<over_time::Damping>,
    /// The clearance to keep between the jumped wire and each other wire.
    pub distance: Requirement,
    /// The voltage of a pair, for a distance by voltage.
    pub pair_voltage: PairVoltage,
    /// The wires that shed (none given: every wire).
    pub targets: TensionTargets,
}

impl IceSheddingRule {
    /// A rule for every wire in every iced case, its factor and distance
    /// to set.
    pub fn blank(name: &str) -> Self {
        Self {
            name: name.into(),
            cases: Vec::new(),
            bare: None,
            calculation: None,
            method: Method::Simplified,
            shedding: Shedding::One,
            factor: DEFAULT_FACTOR,
            damping: None,
            distance: Requirement::Fixed(0.0),
            pair_voltage: PairVoltage::Higher,
            targets: TensionTargets::default(),
        }
    }

    /// Whether it applies to weather case `case` (by its name; whether it
    /// has ice is asked apart).
    pub fn applies(&self, case: &str) -> bool {
        ohl_core::pattern::matches_list(&self.cases, case)
    }

    /// What is wrong with it (none: nothing).
    pub fn problem(&self) -> Option<String> {
        if !(self.factor.is_finite() && self.factor > 0.0) {
            return Some(format!("\"{}\": a rebound factor above 0", self.name));
        }
        if let Some(d) = &self.damping {
            if self.method != Method::Dynamic {
                return Some(format!(
                    "\"{}\": a damping is for method = \"dynamic\" only: take it out, or ask \
                     for that method",
                    self.name
                ));
            }
            if let Some(e) = over_time::damping_problem(d) {
                return Some(format!("\"{}\": {e}", self.name));
            }
        }
        if let Some(e) = self.distance.problem() {
            return Some(format!("\"{}\": {e}", self.name));
        }
        if self.bare.as_deref().is_some_and(|b| b.trim().is_empty()) {
            return Some(format!("\"{}\": the bare case has no name", self.name));
        }
        None
    }

    /// The bare case for iced case `iced`, from the weather cases `all`:
    /// the rule's, else `iced` without its ice.
    pub fn bare_case(
        &self,
        iced: &WeatherCase,
        all: &[WeatherCase],
    ) -> Result<WeatherCase, String> {
        match &self.bare {
            None => Ok(iced.without_ice()),
            Some(name) => all
                .iter()
                .find(|c| &c.name == name)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "\"{}\": its bare case \"{name}\" is not a weather case",
                        self.name
                    )
                }),
        }
    }

    /// How it takes the jump, in words.
    pub fn jump_words(&self) -> String {
        match self.method {
            Method::Simplified => format!(
                "rebound factor {}, {}",
                self.factor,
                self.shedding.describe()
            ),
            Method::Dynamic => "followed over time, each span alone and every span".into(),
        }
    }

    /// The rule as an `[[ice_shedding_rule]]` table of a rule file.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write;
        let q = |t: &str| toml::Value::String(t.to_owned()).to_string();
        let list = |v: &[String]| {
            format!(
                "[{}]",
                v.iter().map(|x| q(x)).collect::<Vec<_>>().join(", ")
            )
        };
        let mut t = format!("\n[[ice_shedding_rule]]\nname = {}\n", q(&self.name));
        if !self.cases.is_empty() {
            let _ = writeln!(t, "cases = {}", list(&self.cases));
        }
        if let Some(b) = &self.bare {
            let _ = writeln!(t, "bare = {}", q(b));
        }
        t.push_str(&crate::calculation::toml_line(self.calculation));
        if self.method != Method::Simplified {
            let _ = writeln!(t, "method = \"{}\"", self.method.as_str());
        }
        if self.shedding != Shedding::One {
            let _ = writeln!(t, "shedding = \"{}\"", self.shedding.as_str());
        }
        if self.method == Method::Simplified || self.factor != self.shedding.default_factor() {
            let _ = writeln!(t, "factor = {:?}", self.factor);
        }
        if let Some(d) = &self.damping {
            let _ = writeln!(
                t,
                "damping = {{ percent = {:?}, source = {} }}",
                over_time::percent(d.share),
                q(&d.source)
            );
        }
        let _ = writeln!(t, "distance = {}", self.distance.to_toml());
        match self.pair_voltage {
            PairVoltage::Higher => {}
            PairVoltage::Sum => t.push_str("pair_voltage = \"sum\"\n"),
            PairVoltage::Difference => t.push_str("pair_voltage = \"difference\"\n"),
        }
        if !self.targets.is_all() {
            let mut parts = Vec::new();
            for (k, v) in [
                ("wire_types", &self.targets.wire_types),
                ("systems", &self.targets.systems),
                ("circuits", &self.targets.circuits),
            ] {
                if !v.is_empty() {
                    parts.push(format!("{k} = {}", list(v)));
                }
            }
            let _ = writeln!(t, "targets = {{ {} }}", parts.join(", "));
        }
        t
    }
}

/// An `[[ice_shedding_rule]]` table as read.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawIceSheddingRule {
    name: String,
    #[serde(default)]
    cases: Vec<String>,
    #[serde(default)]
    bare: Option<String>,
    #[serde(default)]
    calculation: Option<ohl_line::condition::Calculation>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    shedding: Option<String>,
    #[serde(default)]
    factor: Option<f64>,
    #[serde(default)]
    damping: Option<RawDamping>,
    distance: RawRequirement,
    #[serde(default)]
    pair_voltage: Option<String>,
    #[serde(default)]
    targets: Option<RawTargets>,
}

/// `damping = { percent = …, source = "…" }`: percent of the critical
/// damping at the slowest swing.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDamping {
    percent: f64,
    source: String,
}

#[derive(serde::Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawTargets {
    #[serde(default)]
    wire_types: Vec<String>,
    #[serde(default)]
    systems: Vec<String>,
    #[serde(default)]
    circuits: Vec<String>,
}

impl RawIceSheddingRule {
    pub(crate) fn resolve(self) -> Result<IceSheddingRule, String> {
        let bad = |e: String| format!("ice shedding rule \"{}\": {e}", self.name);
        let method = self
            .method
            .as_deref()
            .map_or(Ok(Method::Simplified), Method::parse)
            .map_err(bad)?;
        let shedding = self
            .shedding
            .as_deref()
            .map_or(Ok(Shedding::One), Shedding::parse)
            .map_err(bad)?;
        let pair_voltage = self
            .pair_voltage
            .as_deref()
            .map_or(Ok(PairVoltage::Higher), PairVoltage::parse)
            .map_err(bad)?;
        let distance = self
            .distance
            .resolve()
            .map_err(|e| bad(format!("distance: {e}")))?;
        let t = self.targets.unwrap_or_default();
        let rule = IceSheddingRule {
            name: self.name,
            cases: self.cases,
            bare: self.bare,
            calculation: self.calculation,
            method,
            shedding,
            factor: self.factor.unwrap_or(shedding.default_factor()),
            damping: self.damping.map(|d| over_time::Damping {
                share: d.percent / 100.0,
                source: d.source,
            }),
            distance,
            pair_voltage,
            targets: TensionTargets {
                wire_types: t.wire_types,
                systems: t.systems,
                circuits: t.circuits,
            },
        };
        match rule.problem() {
            Some(e) => Err(format!("ice shedding rule {e}")),
            None => Ok(rule),
        }
    }
}

/// The deflection below the chord of a catenary of parameter `c` (m)
/// hanging over a span of horizontal length `l` and height difference `h`
/// (m, the far end higher when positive), at `x` (m from the first end):
/// \\( \delta(x) = h x / l - z(x) \\), \\( z(x) = c\,[\cosh((x-m)/c) -
/// \cosh(m/c)] \\), the low point at
/// \\( m = l/2 - c\,\mathrm{asinh}(h / (2c \sinh(l/2c))) \\).
pub fn catenary_deflection(l: f64, h: f64, c: f64, x: f64) -> f64 {
    let m = l / 2.0 - c * (h / (2.0 * c * (l / (2.0 * c)).sinh())).asinh();
    let z = c * (((x - m) / c).cosh() - (m / c).cosh());
    h * x / l - z
}

/// The sag of that catenary: its largest deflection below the chord,
/// where its slope is the chord's (\\( \sinh((x-m)/c) = h/l \\)).
pub fn catenary_sag(l: f64, h: f64, c: f64) -> f64 {
    let m = l / 2.0 - c * (h / (2.0 * c * (l / (2.0 * c)).sinh())).asinh();
    let x = (m + c * (h / l).asinh()).clamp(0.0, l);
    catenary_deflection(l, h, c, x)
}

/// The catenary parameter c (m) giving sag `sag` over that span, by
/// bisection on ln c (the sag falls as c grows); none for no sag.
pub fn fit_parameter(l: f64, h: f64, sag: f64) -> Option<f64> {
    if !(l > 0.0 && sag > 0.0 && l.is_finite() && h.is_finite() && sag.is_finite()) {
        return None;
    }
    // From a sag of about l/2 down to a sag of a micrometre.
    let (mut lo, mut hi) = ((l * 1e-3).ln(), (l * l / 8e-6).ln());
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if catenary_sag(l, h, mid.exp()) > sag {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some((0.5 * (lo + hi)).exp())
}

/// The vertical rise (m, upwards) at each of `points` (an iced span's
/// polyline) when the span sheds alone with its tension held
/// ([`Shedding::One`]): the iced catenary fitted to the span's sag
/// `sag`, the bare one of parameter c · `ratio` (`ratio` = w_i / w_b);
/// rise = δ_iced(x) − δ_bare(x). Empty when the span has no sag.
pub fn rise_held(points: &[P3], sag: f64, ratio: f64) -> Vec<f64> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let l = (last[0] - first[0]).hypot(last[1] - first[1]);
    let h = last[2] - first[2];
    let Some(c) = fit_parameter(l, h, sag) else {
        return vec![0.0; points.len()];
    };
    let cb = c * ratio;
    points
        .iter()
        .map(|p| {
            // Along the span in plan, from its first end.
            let x = ((p[0] - first[0]) * (last[0] - first[0])
                + (p[1] - first[1]) * (last[1] - first[1]))
                / l;
            let x = x.clamp(0.0, l);
            catenary_deflection(l, h, c, x) - catenary_deflection(l, h, cb, x)
        })
        .collect()
}

/// The rise at each of `iced` towards `bare` (both one span's polylines,
/// in the same direction) at the same fraction of the span in plan
/// ([`Shedding::All`]).
pub fn rise_to(iced: &[P3], bare: &[P3]) -> Vec<P3> {
    let Some(first) = iced.first() else {
        return Vec::new();
    };
    let last = iced[iced.len() - 1];
    let len = (last[0] - first[0]).hypot(last[1] - first[1]);
    iced.iter()
        .map(|p| {
            let t = if len > 0.0 {
                ((p[0] - first[0]) * (last[0] - first[0])
                    + (p[1] - first[1]) * (last[1] - first[1]))
                    / (len * len)
            } else {
                0.0
            };
            let b = crate::galloping::at_fraction(bare, t);
            [b[0] - p[0], b[1] - p[1], b[2] - p[2]]
        })
        .collect()
}

/// The shortest distance between two polylines (segment against segment,
/// exact), m, and the closest points (on `a`, on `b`) with the fraction
/// of `a`'s horizontal length where it is.
pub fn polyline_distance(a: &[P3], b: &[P3]) -> Option<(f64, [P3; 2], f64)> {
    if a.len() < 2 || b.len() < 2 {
        return None;
    }
    let boxed = |s: &[P3]| -> ([f64; 3], [f64; 3]) {
        let mut lo = s[0];
        let mut hi = s[0];
        for p in s {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    };
    let gap = |x: &([f64; 3], [f64; 3]), y: &([f64; 3], [f64; 3])| -> f64 {
        let mut d2 = 0.0;
        for k in 0..3 {
            let g = (x.0[k] - y.1[k]).max(y.0[k] - x.1[k]).max(0.0);
            d2 += g * g;
        }
        d2.sqrt()
    };
    let boxes_b: Vec<_> = b.windows(2).map(boxed).collect();
    let mut best: Option<(f64, [P3; 2], usize, P3)> = None;
    for (i, sa) in a.windows(2).enumerate() {
        let ba = boxed(sa);
        for (sb, bb) in b.windows(2).zip(&boxes_b) {
            if best.as_ref().is_some_and(|x| gap(&ba, bb) >= x.0) {
                continue;
            }
            let (p, q) = closest_between_segments(sa[0], sa[1], sb[0], sb[1]);
            let d = distance(p, q);
            if best.as_ref().is_none_or(|x| d < x.0) {
                best = Some((d, [p, q], i, p));
            }
        }
    }
    let (d, pts, _, p) = best?;
    // Where along `a` in plan, as a fraction.
    let (f, l) = (a[0], a[a.len() - 1]);
    let len = (l[0] - f[0]).hypot(l[1] - f[1]);
    let at = if len > 0.0 {
        (((p[0] - f[0]) * (l[0] - f[0]) + (p[1] - f[1]) * (l[1] - f[1])) / (len * len))
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((d, pts, at))
}

/// A wire's span that sheds, with what its jump needs.
#[derive(Debug, Clone, PartialEq)]
pub struct JumpWire {
    /// The wire in the iced case.
    pub wire: Wire,
    /// Its rise at each point (iced to bare at rest), m.
    pub rise: Vec<P3>,
    /// Its subconductors' bare surface radius, m.
    pub bare_radius: f64,
}

impl JumpWire {
    /// The jumped polyline: each point raised by `factor` × its rise.
    pub fn jumped(&self, factor: f64) -> Vec<P3> {
        self.wire
            .points
            .iter()
            .zip(&self.rise)
            .map(|(p, r)| {
                [
                    p[0] + factor * r[0],
                    p[1] + factor * r[1],
                    p[2] + factor * r[2],
                ]
            })
            .collect()
    }

    /// The largest vertical rise (at rest), m.
    pub fn largest_rise(&self) -> f64 {
        self.rise.iter().map(|r| r[2]).fold(0.0, f64::max)
    }
}

/// One wire's span jumping against one other wire of its span, by one
/// rule in one iced case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IceSheddingRow {
    /// Index of the rule.
    pub rule: usize,
    /// The iced case.
    pub case: String,
    /// The bare case.
    pub bare: String,
    /// The calculation the wires were solved by (none: each section's
    /// own).
    pub calculation: Calc,
    /// The section that sheds.
    pub section: String,
    /// Its span, from 0.
    pub span: usize,
    /// The other wire's section.
    pub other: String,
    /// Its span, from 0.
    pub other_span: usize,
    /// The largest static rise (iced to bare at rest), m.
    pub rise: f64,
    /// The largest jump: factor × rise, m (followed over time: the
    /// greatest height the span came above its iced place).
    pub jump: f64,
    /// The clearance with both wires iced, m.
    pub before: f64,
    /// The clearance with the wire jumped, m (followed over time: the
    /// least at any moment).
    pub after: f64,
    /// Required, m.
    pub required: f64,
    /// The pair's voltage, kV (none: both earthed).
    pub kv: Option<f64>,
    /// Where: fraction of the span (in plan) on the jumped wire.
    pub at: f64,
    /// The closest points: on the jumped wire, on the other.
    pub points: [P3; 2],
    /// Followed over time: which spans shed when it came closest, and when
    /// (none: the simplified method).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_time: Option<over_time::When>,
}

impl IceSheddingRow {
    /// Whether the clearance is kept.
    pub fn passes(&self) -> bool {
        self.after >= self.required
    }

    /// Clearance less required, m.
    pub fn margin(&self) -> f64 {
        self.after - self.required
    }
}

/// A jumped span drawn in the views.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JumpedSpan {
    /// Index of the rule.
    pub rule: usize,
    /// The iced case.
    pub case: String,
    /// The section.
    pub section: String,
    /// The span, from 0.
    pub span: usize,
    /// The jumped polyline (followed over time: the greatest height of each
    /// place, over the place it had with its ice).
    pub points: Vec<P3>,
    /// A clearance of it below the requirement.
    pub short: bool,
    /// Followed over time: where it comes nearest to another wire — each
    /// distance too short, and of the wires of its own span the one with the
    /// smallest margin (none: the simplified method, or no other wire it
    /// comes closer to).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nearest: Vec<over_time::ComesNearest>,
}

/// The result of a check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IceSheddingReport {
    /// Every pair checked, the smallest margin first.
    pub rows: Vec<IceSheddingRow>,
    /// Every jumped span.
    pub jumped: Vec<JumpedSpan>,
    /// What was assumed, not checked, and why.
    pub notes: Vec<String>,
    /// The sections followed over time (the dynamic method): heights and
    /// pulls.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over_time: Vec<over_time::SectionJump>,
}

impl IceSheddingReport {
    /// Wires were measured, and the jump brings none of them closer: no row,
    /// and nothing wrong with that.
    pub fn none_closer(&self) -> bool {
        self.rows.is_empty()
            && self.notes.iter().any(|n| n.contains(NOT_LISTED))
            && crate::not_checked::left_out(&self.notes) == 0
    }

    /// The rows below their requirement.
    pub fn failures(&self) -> impl Iterator<Item = &IceSheddingRow> {
        self.rows.iter().filter(|r| !r.passes())
    }

    /// The results as CSV (one row per pair, rule and case; the smallest
    /// margin first), both spans' structures taken from `line`
    /// ([`Line::span_structures`], 2026-12-02).
    pub fn csv(&self, rules: &[IceSheddingRule], line: &Line) -> String {
        use std::fmt::Write;
        let mut out = String::from(
            "rule,case,bare_case,section,span,from_structure,to_structure,other_section,\
             other_span,other_from_structure,other_to_structure,factor,rise_m,jump_m,\
             before_m,after_m,required_m,margin_m,status,at_fraction,x,y,z,other_x,other_y,other_z",
        );
        // Two columns more where a wire was followed over time.
        let timed = self.rows.iter().any(|r| r.over_time.is_some());
        out.push_str(if timed { ",shed,time_s\n" } else { "\n" });
        let q = ohl_core::text::csv_field;
        for r in &self.rows {
            let rule = &rules[r.rule];
            let [from, to] = line.span_structures(&r.section, r.span);
            let [other_from, other_to] = line.span_structures(&r.other, r.other_span);
            let [after, required, margin] = crate::written::cells(r.after, Some(r.required));
            let _ = write!(
                out,
                "{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3},{:.3},{after},{required},{margin},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
                ohl_core::text::csv_field(&rule.name),
                ohl_core::text::csv_field(&crate::calculation::label(&r.case, r.calculation)),
                ohl_core::text::csv_field(&r.bare),
                ohl_core::text::csv_field(&r.section),
                r.span + 1,
                q(&from),
                q(&to),
                ohl_core::text::csv_field(&r.other),
                r.other_span + 1,
                q(&other_from),
                q(&other_to),
                if r.over_time.is_some() {
                    String::new()
                } else {
                    rule.factor.to_string()
                },
                r.rise,
                r.jump,
                r.before,
                if r.passes() { "pass" } else { "fail" },
                r.at,
                r.points[0][0],
                r.points[0][1],
                r.points[0][2],
                r.points[1][0],
                r.points[1][1],
                r.points[1][2],
            );
            match &r.over_time {
                Some(w) => {
                    let _ = write!(out, ",{},{:.2}", q(&w.shed.words()), w.time);
                }
                None if timed => out.push_str(",,"),
                None => {}
            }
            out.push('\n');
        }
        out
    }
}

/// How much closer, m, the jump must bring a neighbouring span's wire for
/// a passing pair to be listed (1 mm: below the polylines' precision; at
/// the shared structure the jumped wire leaves its end, so a wire there is
/// brought closer by microns).
pub const NEXT_CLOSER: f64 = 1e-3;

/// What the note counts of those closer by less.
const NOT_LISTED: &str = "pair(s) with a wire of a neighbouring span not listed";

/// What [`check_spans`] found: the rows, the jumped spans, and the pairs
/// with a neighbouring span's wire left out because the jump does not
/// bring them closer — how many, and how many of them are closer than
/// required already as iced — and the voltages, kV, of the pairs not
/// checked: above the last row of the rule's table, one per pair.
pub type Checked = (Vec<IceSheddingRow>, Vec<JumpedSpan>, [usize; 2], Vec<f64>);

/// Checks the jumps of `jumping` (index `rule` of a rule `rule_def`)
/// against `others` (every wire of the line in the iced case): each
/// jumping span against each other wire hanging between the same two
/// structures, and each other wire of a span sharing one structure with
/// it (another section's: the next span's wires near that structure),
/// listed when the jump brings the two closer. Exit
/// clause: `budget`, one step per pair.
pub fn check_spans(
    rule: usize,
    rule_def: &IceSheddingRule,
    jumping: &[JumpWire],
    others: &[Wire],
    run: &mut ohl_core::budget::Run<'_>,
) -> Result<Checked, String> {
    check_pairs(rule, rule_def, jumping, others, &|_, _| true, run)
}

/// The wires of a line in one case by the structures they hang between.
struct Around<'a> {
    others: &'a [Wire],
    keys: Vec<Option<[String; 2]>>,
    /// By structure, the places in `others`.
    at: HashMap<String, Vec<usize>>,
}

impl<'a> Around<'a> {
    fn of(others: &'a [Wire]) -> Self {
        let keys: Vec<Option<[String; 2]>> = others.iter().map(Wire::structures).collect();
        let mut at: HashMap<String, Vec<usize>> = HashMap::new();
        for (n, k) in keys.iter().enumerate() {
            for s in k.iter().flatten() {
                let ks = at.entry(s.clone()).or_default();
                if ks.last() != Some(&n) {
                    ks.push(n);
                }
            }
        }
        Self { others, keys, at }
    }

    /// The other sections' wires of `wire`'s span and of the neighbouring
    /// ones (one structure shared: true), in the order given. None: it
    /// hangs between no two structures.
    fn beside(&self, wire: &Wire) -> Option<Vec<(usize, bool)>> {
        let key = wire.structures()?;
        // Those sharing a structure with it, in the order given.
        let near: BTreeSet<usize> = key
            .iter()
            .flat_map(|s| self.at.get(s).into_iter().flatten().copied())
            .collect();
        let beside = near.into_iter().filter_map(|n| {
            let k = self.keys[n].as_ref()?;
            // The same span, or a neighbouring one (one structure shared).
            let same = *k == key;
            let next = !same && k.iter().any(|s| key.contains(s));
            ((same || next) && self.others[n].section != wire.section).then_some((n, next))
        });
        Some(beside.collect())
    }
}

/// [`check_spans`] of the pairs `pairs` takes (the jumping section, the
/// other's).
fn check_pairs(
    rule: usize,
    rule_def: &IceSheddingRule,
    jumping: &[JumpWire],
    others: &[Wire],
    pairs: &dyn Fn(&str, &str) -> bool,
    run: &mut ohl_core::budget::Run<'_>,
) -> Result<Checked, String> {
    let around = Around::of(others);
    let mut rows = Vec::new();
    let mut drawn = Vec::new();
    let mut unchanged = [0, 0];
    let mut beyond = Vec::new();
    for j in jumping {
        // (Always some: a span has its two attachments, only a jumper has
        // not, and none jumps.)
        let Some(near) = around.beside(&j.wire) else {
            continue;
        };
        let jumped = j.jumped(rule_def.factor);
        let jumped_wire = Wire {
            points: jumped.clone(),
            surface_radius: j.bare_radius,
            ..j.wire.clone()
        };
        let mut short = false;
        for (n, next) in near {
            let o = &others[n];
            if !pairs(&j.wire.section, &o.section) {
                continue;
            }
            run.step()
                .map_err(|e| format!("ice shedding check stopped: {e}"))?;
            let (Some(after), Some(before)) = (
                polyline_distance(&jumped, &o.points),
                polyline_distance(&j.wire.points, &o.points),
            ) else {
                // (Never: a wire solved has both its ends.)
                continue;
            };
            let kv = rule_def
                .pair_voltage
                .of(j.wire.potential.as_ref(), o.potential.as_ref());
            // (No distance for that voltage: not checked, never by the last
            // row's — a lower voltage's, before 2026-12-24.)
            let Ok(required) = rule_def.distance.at(kv.unwrap_or(0.0)) else {
                beyond.extend(kv);
                continue;
            };
            let row = IceSheddingRow {
                rule,
                case: String::new(),
                bare: String::new(),
                calculation: rule_def.calculation,
                section: j.wire.section.clone(),
                span: j.wire.span,
                other: o.section.clone(),
                other_span: o.span,
                rise: j.largest_rise(),
                jump: rule_def.factor * j.largest_rise(),
                before: (before.0 - j.wire.outer_radius() - o.outer_radius()).max(0.0),
                after: (after.0 - jumped_wire.outer_radius() - o.outer_radius()).max(0.0),
                required,
                kv,
                at: after.2,
                points: after.1,
                over_time: None,
            };
            // A neighbouring span's wire the jump does not bring closer
            // (by less than NEXT_CLOSER): its closest place is the wires'
            // as iced at the shared structure, not the jump's (counted,
            // and counted apart when closer than required already).
            if next && after.0 >= before.0 - NEXT_CLOSER {
                unchanged[0] += 1;
                unchanged[1] += usize::from(!row.passes());
                continue;
            }
            short |= !row.passes();
            rows.push(row);
        }
        drawn.push(JumpedSpan {
            rule,
            case: String::new(),
            section: j.wire.section.clone(),
            span: j.wire.span,
            points: jumped,
            short,
            nearest: Vec::new(),
        });
    }
    Ok((rows, drawn, unchanged, beyond))
}

/// One weather case solved by one calculation: (case, calculation, the
/// sections solved).
pub type Solved<'a> = (&'a WeatherCase, Calc, &'a [SectionShape]);

/// What the rules need solved, from the weather cases `cases` (the first
/// `checked` of them checked as iced cases, every one a bare case a rule
/// may name): each iced case a rule applies to (with ice) and, for a rule
/// shedding every span, its bare case — each with the rule's calculation,
/// each pair once. With notes: the rules that apply to no iced case. (A bare
/// case not found: [`check`] says it.)
pub fn solves(
    rules: &[IceSheddingRule],
    cases: &[WeatherCase],
    checked: usize,
) -> (Vec<(WeatherCase, Calc)>, Vec<String>) {
    let mut out: Vec<(WeatherCase, Calc)> = Vec::new();
    let mut notes = Vec::new();
    let mut push = |c: WeatherCase, calc: Calc| {
        if !out.iter().any(|(x, k)| x.name == c.name && *k == calc) {
            out.push((c, calc));
        }
    };
    for r in rules {
        if r.problem().is_some() {
            continue;
        }
        let mut any = false;
        for c in cases[..checked.min(cases.len())]
            .iter()
            .filter(|c| r.applies(&c.name) && c.has_ice())
        {
            any = true;
            push(c.clone(), r.calculation);
            // (The dynamic method solves the wires after the drop itself.)
            if r.shedding == Shedding::All
                && r.method == Method::Simplified
                && let Ok(b) = r.bare_case(c, cases)
            {
                push(b, r.calculation);
            }
        }
        if !any {
            notes.push(crate::not_checked::note(
                &r.name,
                if cases[..checked.min(cases.len())]
                    .iter()
                    .any(|c| r.applies(&c.name))
                {
                    crate::not_checked::Why::Other(
                        "none of its weather cases run has ice, so no wire jumps in them: run \
                         one with ice, or give its name in the rule"
                            .into(),
                    )
                } else {
                    crate::not_checked::Why::NoCase(r.cases.clone())
                },
            ));
        }
    }
    notes.dedup();
    (out, notes)
}

/// The note of a weather case that was not solved.
fn not_solved(label: &str) -> String {
    format!(
        "{}: weather case \"{label}\" not solved: correct what stops the solve and run the \
         check again",
        crate::not_checked::MARK
    )
}

/// Checks `rules` on `line`: `solved` holds each case of [`solves`]
/// solved (a case missing is noted), `cases` the weather cases (the first
/// `checked` checked as iced cases, every one a bare case a rule may
/// name), `filter` the structure and section overrides, `keep` the
/// sections that may shed (none: all), `targets` those that shed too but
/// are compared with the sections of `keep` only (the wires of routes not
/// worked on: what happens between two of them is not asked). Exit
/// clause: `budget`.
///
/// The rules of the dynamic method come last ([`over_time`]): where the
/// time limit ends them, what is not calculated is said to be not checked,
/// and the rest stays.
#[allow(clippy::too_many_arguments)]
pub fn check(
    line: &Line,
    library: &ohl_cables::Library,
    rules: &[IceSheddingRule],
    cases: &[WeatherCase],
    checked: usize,
    solved: &[Solved<'_>],
    filter: &ohl_weather::CaseFilter,
    keep: Option<&BTreeSet<String>>,
    targets: Option<&BTreeSet<String>>,
    budget: &Budget,
) -> Result<IceSheddingReport, String> {
    let ask = Ask {
        line,
        library,
        rules,
        cases,
        checked,
        solved,
        failed: &[],
        filter,
        keep,
        targets,
    };
    check_told(&ask, &over_time::Progress::default(), budget)
}

/// A section a solve of [`solves`] gave no shape of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The solve: [`crate::calculation::label`].
    pub label: String,
    /// The section.
    pub section: String,
    /// Why, as the solve says it.
    pub why: String,
}

/// What [`check`] is asked: see there.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    /// The line.
    pub line: &'a Line,
    /// Its wire types.
    pub library: &'a ohl_cables::Library,
    /// The rules.
    pub rules: &'a [IceSheddingRule],
    /// The weather cases.
    pub cases: &'a [WeatherCase],
    /// How many of them, from the first, are checked as iced cases.
    pub checked: usize,
    /// Those of [`solves`], solved.
    pub solved: &'a [Solved<'a>],
    /// The sections missing there, with why ([`check`]: none named; what a
    /// rule needs and is missing is said all the same).
    pub failed: &'a [Failed],
    /// The structure and section overrides.
    pub filter: &'a ohl_weather::CaseFilter,
    /// The sections that may shed (none: all).
    pub keep: Option<&'a BTreeSet<String>>,
    /// Those that shed too, against the sections of `keep` only.
    pub targets: Option<&'a BTreeSet<String>>,
}

impl<'a> Ask<'a> {
    fn kept(&self, id: &str) -> bool {
        self.keep.is_none_or(|k| k.contains(id))
    }

    fn target(&self, id: &str) -> bool {
        self.targets.is_some_and(|t| t.contains(id))
    }

    /// The sections of case `name` as solved with calculation `calc`.
    fn find(&self, name: &str, calc: Calc) -> Option<&'a [SectionShape]> {
        self.solved
            .iter()
            .find(|(c, k, _)| c.name == name && *k == calc)
            .map(|(_, _, s)| *s)
    }

    /// Whether `rule` asks for the jumps of `section`.
    fn asks(&self, rule: &IceSheddingRule, section: &ohl_line::Section) -> bool {
        rule.targets.takes(section) && (self.kept(&section.id) || self.target(&section.id))
    }

    /// The note on what `rule` needs of the solve `label` and `shapes` has
    /// not: the sections that jump, and those beside them. None: all there,
    /// or named in [`Ask::failed`].
    fn missing(
        &self,
        rule: &IceSheddingRule,
        label: &str,
        shapes: &[SectionShape],
    ) -> Option<String> {
        let mut there: BTreeSet<&str> = shapes.iter().map(|s| s.section.as_str()).collect();
        there.extend(
            self.failed
                .iter()
                .filter(|f| f.label == label)
                .map(|f| f.section.as_str()),
        );
        let missing: Vec<&ohl_line::Section> = self
            .line
            .sections
            .iter()
            .filter(|s| !there.contains(s.id.as_str()))
            .collect();
        if missing.is_empty() {
            return None;
        }
        // The structures of the sections that jump: of all, of those kept.
        let mut at = [BTreeSet::new(), BTreeSet::new()];
        for s in self.line.sections.iter().filter(|s| self.asks(rule, s)) {
            let ends = || s.points.iter().map(|p| p.structure.as_str());
            at[0].extend(ends());
            if self.kept(&s.id) {
                at[1].extend(ends());
            }
        }
        // (Between two sections not kept nothing is asked.)
        let needed: BTreeSet<String> = missing
            .into_iter()
            .filter(|s| {
                let at = &at[usize::from(!self.kept(&s.id))];
                self.asks(rule, s) || s.points.iter().any(|p| at.contains(p.structure.as_str()))
            })
            .map(|s| s.id.clone())
            .collect();
        (!needed.is_empty()).then(|| {
            crate::not_checked::note(
                &rule.name,
                crate::not_checked::Why::Other(format!(
                    "\"{label}\": not solved: section {}. Their jumps are not calculated, and no \
                     wire is measured against them: correct what stops the solve and run the \
                     check again",
                    names(&needed)
                )),
            )
        })
    }

    /// What is said of the sections of `rule` with no distance to measure:
    /// two wires are measured against each other where their sections share a
    /// structure ([`Around::beside`]).
    fn unmeasured(&self, rule: &IceSheddingRule) -> Option<String> {
        // (Without an iced case: [`solves`] says it.)
        self.iced_cases(rule).next()?;
        let mut at: HashMap<&str, BTreeSet<&str>> = HashMap::new();
        for s in &self.line.sections {
            for p in &s.points {
                at.entry(p.structure.as_str()).or_default().insert(&s.id);
            }
        }
        let asked = || {
            let of = self.line.sections.iter();
            of.filter(|s| rule.targets.takes(s) && self.kept(&s.id))
        };
        let alone: BTreeSet<String> = asked()
            .filter(|s| s.points.iter().all(|p| at[p.structure.as_str()].len() < 2))
            .map(|s| s.id.clone())
            .collect();
        let not_checked = |why: String| {
            Some(crate::not_checked::note(
                &rule.name,
                crate::not_checked::Why::Other(why),
            ))
        };
        match (asked().count(), alone.len()) {
            (0, _) => not_checked(
                "nothing to measure: none of the wires checked is one it names: correct the \
                 wires in the rule, or what is checked"
                    .into(),
            ),
            (_, 0) => None,
            (n, m) if n == m => not_checked(format!(
                "nothing to measure: no other wire hangs in the spans of {} or in the spans next \
                 to them. Wires of another line, jumpers and structures are not looked at: where \
                 one is near, check the jump against its distance by hand",
                names(&alone)
            )),
            _ => Some(format!(
                "\"{}\": nothing to measure for {}: no other wire hangs in the spans there or in \
                 the spans next to them",
                rule.name,
                names(&alone)
            )),
        }
    }

    /// The iced cases of `rule`.
    fn iced_cases(&self, rule: &IceSheddingRule) -> impl Iterator<Item = &'a WeatherCase> {
        self.cases[..self.checked.min(self.cases.len())]
            .iter()
            .filter(|c| rule.applies(&c.name) && c.has_ice())
    }
}

/// "S1, S2, S3 and 4 more".
fn names(of: &BTreeSet<String>) -> String {
    const NAMED: usize = 6;
    let mut out: Vec<&str> = of.iter().take(NAMED).map(String::as_str).collect();
    let more = of.len().saturating_sub(NAMED);
    let last = format!("and {more} more");
    if more > 0 {
        out.push(&last);
    }
    out.join(", ").replace(", and ", " and ")
}

/// The note of a rule whose bare case is not there (`e`:
/// [`IceSheddingRule::bare_case`]).
fn no_bare_case(e: &str) -> String {
    crate::not_checked::note(
        "",
        crate::not_checked::Why::Other(format!(
            "{e}; no jump of it was calculated: give the case that name, or correct the rule"
        )),
    )
}

/// [`check`], telling `progress` how far the jumps over time have got. A
/// section on a route with a library release of its own jumps as that
/// version of its wire type, which it is solved with (2026-12-30: as the
/// line's).
pub fn check_told(
    ask: &Ask<'_>,
    progress: &over_time::Progress,
    budget: &Budget,
) -> Result<IceSheddingReport, String> {
    let read = ask.line.reading_wires();
    let ask = &Ask {
        line: &read,
        ..*ask
    };
    let mut report = simplified(ask, budget)?;
    over_time::check(ask, &mut report, progress, budget)?;
    report
        .rows
        .sort_by(|a, b| a.margin().total_cmp(&b.margin()));
    Ok(report)
}

/// The notes of every method, and the rules of the simplified one.
fn simplified(ask: &Ask<'_>, budget: &Budget) -> Result<IceSheddingReport, String> {
    let Ask {
        line,
        library,
        rules,
        cases,
        solved,
        filter,
        ..
    } = *ask;
    let kept = |id: &str| ask.kept(id);
    let mut report = IceSheddingReport::default();
    let mut run = budget.start();
    let mut sections: HashMap<&str, &ohl_line::Section> = HashMap::new();
    for s in &line.sections {
        sections.entry(s.id.as_str()).or_insert(s);
    }
    let mut noted = BTreeSet::new();
    report.notes.push(NOT_MEASURED_NOTE.to_owned());
    if rules
        .iter()
        .any(|r| r.method == Method::Simplified && r.problem().is_none())
    {
        report.notes.push(SIDEWAYS_NOTE.to_owned());
    }
    report.notes.extend(ask.failed.iter().map(|f| {
        format!(
            "{}: \"{}\": section {} not solved: {}. Its jump is not calculated, and no wire is \
             measured against it",
            crate::not_checked::MARK,
            f.label,
            f.section,
            f.why
        )
    }));
    report.notes.extend(crate::solve_notes::of(
        line,
        Some(library),
        solved.iter().flat_map(|(_, _, shapes)| *shapes),
        crate::solve_notes::Check::own(crate::solve_notes::Own::IceShedding),
    ));
    // The suspension strings the wire lifts (2026-12-17), one note.
    report.notes.extend(ohl_line::solve::lifted_notes(
        solved
            .iter()
            .map(|(case, _, shapes)| (case.name.as_str(), *shapes)),
    ));
    for (k, rule) in rules.iter().enumerate() {
        if let Some(e) = rule.problem() {
            report.notes.push(crate::not_checked::note(
                "",
                crate::not_checked::Why::Other(e),
            ));
            continue;
        }
        if rule.method == Method::Dynamic {
            continue;
        }
        report.notes.extend(factor_note(rule));
        report.notes.extend(ask.unmeasured(rule));
        // Where one span alone does not stand for every span at once.
        let mut uneven: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
        for case in ask.iced_cases(rule) {
            let label = crate::calculation::label(&case.name, rule.calculation);
            let Some(iced) = ask.find(&case.name, rule.calculation) else {
                report.notes.push(not_solved(&label));
                continue;
            };
            let bare_case = match rule.bare_case(case, cases) {
                Ok(b) => b,
                Err(e) => {
                    // (The same for its other cases.)
                    report.notes.push(no_bare_case(&e));
                    break;
                }
            };
            report.notes.extend(ask.missing(rule, &label, iced));
            if case.wind_pressure.si() > 0.0 && rule.shedding == Shedding::One {
                report.notes.push(format!(
                    "\"{label}\" has wind: the rise of a span shedding alone is taken in the \
                     vertical from the vertical loads; the wire's sideways swing kept as iced"
                ));
            }
            let bare = match rule.shedding {
                Shedding::One => None,
                Shedding::All => {
                    let label = crate::calculation::label(&bare_case.name, rule.calculation);
                    match ask.find(&bare_case.name, rule.calculation) {
                        Some(s) => {
                            report.notes.extend(ask.missing(rule, &label, s));
                            Some(s)
                        }
                        None => {
                            report.notes.push(not_solved(&label));
                            continue;
                        }
                    }
                }
            };
            let wires = wires_of(line, iced, &[]);
            let sags = iced.iter().flat_map(|s| s.spans.iter().map(|x| x.sag));
            let mut jumping = Vec::new();
            for (w, sag) in wires.iter().zip(sags) {
                // (Always there: the shapes are this line's.)
                let Some(&section) = sections.get(w.section.as_str()) else {
                    continue;
                };
                if !ask.asks(rule, section) {
                    continue;
                }
                let end = |j: usize| section.points.get(j).map_or("", |p| p.structure.as_str());
                // (An override of the user's takes the span out of this case.)
                if !filter.takes_span(&section.id, [end(w.span), end(w.span + 1)], &case.name) {
                    continue;
                }
                let Some(cable) = library.get(&section.cable) else {
                    if noted.insert(section.cable.clone()) {
                        report.notes.push(format!(
                            "{}: wire type {}: not in the library; its wires can come closer \
                             than required: give the library that has it",
                            crate::not_checked::MARK,
                            section.cable
                        ));
                    }
                    continue;
                };
                let rise = match (rule.shedding, bare) {
                    (Shedding::One, _) => {
                        // The span's own ice, as it was solved with: the
                        // case's times its local factor (2026-12-22).
                        let load = |c: &WeatherCase| {
                            c.with_ice_factor(section.ice_factor(w.span))
                                .wire_load(cable.diameter, cable.weight())
                                .vertical
                                .si()
                        };
                        let (wi, wb) = (load(case), load(&bare_case));
                        if !(wb > 0.0 && wi > 0.0) {
                            if noted.insert(section.cable.clone()) {
                                report.notes.push(format!(
                                    "{}: wire type {}: no weight; its wires can come closer than \
                                     required: give it its weight in the library",
                                    crate::not_checked::MARK,
                                    section.cable
                                ));
                            }
                            continue;
                        }
                        rise_held(&w.points, sag, wi / wb)
                            .into_iter()
                            .map(|z| [0.0, 0.0, z])
                            .collect()
                    }
                    (Shedding::All, Some(bare)) => {
                        let Some(b) = bare
                            .iter()
                            .find(|s| s.section == section.id)
                            .and_then(|s| s.spans.get(w.span))
                        else {
                            // (Said: `failed` or `missing` of the bare case.)
                            continue;
                        };
                        rise_to(&w.points, &b.points)
                    }
                    // (Never: a bare case not solved ends the case above.)
                    (Shedding::All, None) => continue,
                };
                jumping.push(JumpWire {
                    wire: w.clone(),
                    rise,
                    bare_radius: cable.diameter.si() / 2.0,
                });
            }
            if rule.shedding == Shedding::One {
                let jumps: BTreeSet<&str> =
                    jumping.iter().map(|j| j.wire.section.as_str()).collect();
                uneven.extend(
                    iced.iter()
                        .filter(|s| kept(&s.section) && jumps.contains(s.section.as_str()))
                        .filter_map(|s| Some((s.section.as_str(), uneven_spans(s)?))),
                );
            }
            let (mut rows, mut drawn, unchanged, beyond) = check_pairs(
                k,
                rule,
                &jumping,
                &wires,
                &|jumps, other| kept(jumps) || kept(other),
                &mut run,
            )?;
            // A target's jump is drawn where it comes too close to a wire
            // kept.
            drawn.retain(|d| d.short || kept(&d.section));
            if let Some(kv) = beyond.iter().copied().reduce(f64::max) {
                report.notes.push(crate::not_checked::note(
                    &rule.name,
                    crate::not_checked::Why::Other(format!(
                        "\"{label}\": {} pair(s) of wires up to {kv:.0} kV, above the last row \
                         of its distance table, have no distance required; they can come closer \
                         than such a voltage needs: give the table a row up to their voltage",
                        beyond.len()
                    )),
                ));
            }
            if unchanged[0] > 0 {
                report.notes.push(format!(
                    "\"{label}\": {} {NOT_LISTED}: the \
                     jump brings them less than 1 mm closer (their closest place stays at the \
                     shared structure, as iced){}",
                    unchanged[0],
                    if unchanged[1] > 0 {
                        format!(
                            "; {} of them closer than required already as iced, before any \
                             jump — a clearance between the wires at the structure: check it \
                             with the clearance checks between wires",
                            unchanged[1]
                        )
                    } else {
                        String::new()
                    }
                ));
            }
            for r in &mut rows {
                r.case = case.name.clone();
                r.bare = bare_case.name.clone();
            }
            for d in &mut drawn {
                d.case = label.clone();
            }
            report.rows.extend(rows);
            report.jumped.extend(drawn);
        }
        report.notes.extend(uneven_note(rule, &uneven));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleSet;

    fn wire(section: &str, y: f64, z: f64, sag: f64) -> Wire {
        Wire {
            section: section.into(),
            span: 0,
            circuit: "c".into(),
            phase: section.into(),
            potential: None,
            bundle: vec![],
            // A parabola over 400 m, `sag` at mid-span, 10 m pieces.
            points: (0..=40)
                .map(|k| {
                    let t = k as f64 / 40.0;
                    [400.0 * t, y, z - 4.0 * sag * t * (1.0 - t)]
                })
                .collect(),
            ends: vec![format!("T1:1:{section}"), format!("T2:1:{section}")],
            surface_radius: 0.0,
            polyline_error: 0.0,
            other_shape: false,
            under: None,
        }
    }

    /// The catenary by hand (invented span): level, 400 m, c = 1000 m —
    /// sag c (cosh(L/2c) − 1) = 20.067 m; sloped (h = 40 m) the sag at the
    /// point of the chord's slope; the fit gives c back.
    #[test]
    fn catenary_by_hand() {
        let sag = 1000.0 * (0.2f64.cosh() - 1.0);
        assert!((catenary_sag(400.0, 0.0, 1000.0) - sag).abs() < 1e-9);
        assert!((catenary_deflection(400.0, 0.0, 1000.0, 200.0) - sag).abs() < 1e-9);
        assert!(catenary_deflection(400.0, 0.0, 1000.0, 0.0).abs() < 1e-9);
        assert!(catenary_deflection(400.0, 40.0, 1000.0, 400.0).abs() < 1e-9);
        // Sloped: the largest deflection where sinh((x − m)/c) = h/L,
        // checked against a fine search.
        let s = catenary_sag(400.0, 40.0, 1000.0);
        let search = (0..=40000)
            .map(|i| catenary_deflection(400.0, 40.0, 1000.0, i as f64 * 0.01))
            .fold(0.0, f64::max);
        assert!((s - search).abs() < 1e-6, "{s} {search}");
        for (h, c) in [(0.0, 1000.0), (40.0, 1500.0), (-60.0, 800.0)] {
            let back = fit_parameter(400.0, h, catenary_sag(400.0, h, c)).unwrap();
            assert!((back - c).abs() < 1e-6 * c, "{back} {c}");
        }
        assert!(fit_parameter(400.0, 0.0, 0.0).is_none());
    }

    /// A span shedding alone, its tension held (invented numbers): the
    /// iced wire on a catenary c_i = 1000 m over a level 400 m span, the
    /// iced load twice the bare one: the bare wire on c_b = 2000 m, the
    /// rise at mid-span 1000 (cosh 0.2 − 1) − 2000 (cosh 0.1 − 1) =
    /// 10.059 m (the parabola's D_i (1 − w_b/w_i) = 10.033 m), none at
    /// the ends.
    #[test]
    fn rise_of_one_span_by_hand() {
        let c = 1000.0f64;
        let pts: Vec<P3> = (0..=40)
            .map(|k| {
                let x = 10.0 * k as f64;
                [x, 0.0, 30.0 - catenary_deflection(400.0, 0.0, c, x)]
            })
            .collect();
        let sag = c * ((200.0 / c).cosh() - 1.0);
        let rise = rise_held(&pts, sag, 2.0);
        let by_hand = 1000.0 * (0.2f64.cosh() - 1.0) - 2000.0 * (0.1f64.cosh() - 1.0);
        assert!((rise[20] - by_hand).abs() < 1e-6, "{} {by_hand}", rise[20]);
        assert!((by_hand - 10.0585).abs() < 1e-3);
        assert!(rise[0].abs() < 1e-9 && rise[40].abs() < 1e-9);
        // A ratio of 1 (nothing shed): no rise.
        assert!(rise_held(&pts, sag, 1.0).iter().all(|r| r.abs() < 1e-9));
    }

    /// The jump against the wire above (invented line): two wires of one
    /// span, the lower 6 m below the upper, both with a 10 m sag (in
    /// parabola); a rise of 4 m at mid-span (a parabola too) and a factor
    /// 1.25: the lower wire 5 m higher at mid-span, the clearance there
    /// 6 − 5 = 1 m; a required 1.5 m not kept, 0.8 m kept; the clearance
    /// before about 6 m; to the surfaces less both radii (the jumped wire's bare
    /// one).
    #[test]
    fn jump_against_the_wire_above_by_hand() {
        let upper = wire("U", 0.0, 36.0, 10.0);
        let lower = wire("L", 0.0, 30.0, 10.0);
        let rise: Vec<P3> = lower
            .points
            .iter()
            .map(|p| {
                let t = p[0] / 400.0;
                [0.0, 0.0, 16.0 * t * (1.0 - t)]
            })
            .collect();
        let j = JumpWire {
            wire: lower.clone(),
            rise,
            bare_radius: 0.0,
        };
        let rule = IceSheddingRule {
            factor: 1.25,
            distance: Requirement::Fixed(1.5),
            ..IceSheddingRule::blank("invented")
        };
        let budget = Budget::new();
        let mut run = budget.start();
        let (rows, drawn, _, _) = check_spans(
            0,
            &rule,
            std::slice::from_ref(&j),
            &[upper.clone(), lower.clone()],
            &mut run,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!((r.section.as_str(), r.other.as_str()), ("L", "U"));
        assert!((r.rise - 4.0).abs() < 1e-12 && (r.jump - 5.0).abs() < 1e-12);
        // Before: two parabolas 6 m apart vertically are closest where
        // they are steepest, square to the first 10 m piece (its slope
        // 40 · 0.025 · 0.975 / 10 = 0.0975): 6 / √(1 + 0.0975²).
        let before = 6.0 / (1.0 + 0.0975f64.powi(2)).sqrt();
        assert!((r.before - before).abs() < 1e-9, "{r:?}");
        // After: 1 m at mid-span (the pieces either side of it level to
        // within a micrometre).
        assert!((r.after - 1.0).abs() < 1e-5, "{r:?}");
        assert!((r.at - 0.5).abs() < 1e-4);
        assert!(!r.passes() && (r.margin() + 0.5).abs() < 1e-5);
        assert!(drawn[0].short);
        let loose = IceSheddingRule {
            distance: Requirement::Fixed(0.8),
            ..rule.clone()
        };
        let (rows, _, _, _) = check_spans(
            0,
            &loose,
            std::slice::from_ref(&j),
            std::slice::from_ref(&upper),
            &mut run,
        )
        .unwrap();
        assert!(rows[0].passes());
        // Radii: the upper wire iced 15 mm, the lower bare 10 mm, 2 mm of
        // polyline error each: 1 − 0.015 − 0.010 − 0.004 m.
        let mut iced_upper = upper.clone();
        iced_upper.surface_radius = 0.015;
        iced_upper.polyline_error = 0.002;
        let mut lw = j.clone();
        lw.wire.surface_radius = 0.02;
        lw.wire.polyline_error = 0.002;
        lw.bare_radius = 0.01;
        let (rows, _, _, _) = check_spans(0, &rule, &[lw], &[iced_upper], &mut run).unwrap();
        assert!(
            (rows[0].after - (1.0 - 0.029)).abs() < 1e-5,
            "{:?}",
            rows[0]
        );
        assert!((rows[0].before - (before - 0.039)).abs() < 1e-9);
        // A wire of a span sharing no structure: not paired.
        let mut other = upper.clone();
        other.ends = vec!["T3:1:U".into(), "T4:1:U".into()];
        let (rows, _, unchanged, _) =
            check_spans(0, &rule, std::slice::from_ref(&j), &[other], &mut run).unwrap();
        assert!(rows.is_empty() && unchanged == [0, 0]);
        // Exit clause.
        let none = Budget::new().max_iterations(0);
        let mut stopped = none.start();
        assert!(check_spans(0, &rule, &[j], &[upper], &mut stopped).is_err());
    }

    /// The neighbouring spans (decided 2026-12-06; invented line): the
    /// jumping span T1–T2 as above (a 10 m sag, a 16 t(1 − t) m rise) with
    /// k = 3: the jumped wire 30 + 8 t(1 − t) m, 32 m at mid-span. A wire
    /// of the next span T2–T3 reaching back over the jumping span (an
    /// angle structure: level at 34 m from x = 200 to 600 m, straight
    /// above) is paired — before, the jumping wire's end (400, 0, 30) is
    /// nearest, 4 m; after, its mid-span at x = 200 m, 2 m. A wire of the
    /// next span leaving the shared structure (from (400, 0, 33) on) is
    /// not listed: its closest place stays at the structure, 3 m before
    /// and microns less after — counted; with 3.5 m required it is
    /// counted as closer than required already as iced. The same
    /// section's next span is never paired.
    #[test]
    fn the_neighbouring_spans_wires_are_paired() {
        let lower = wire("L", 0.0, 30.0, 10.0);
        let rise: Vec<P3> = lower
            .points
            .iter()
            .map(|p| {
                let t = p[0] / 400.0;
                [0.0, 0.0, 16.0 * t * (1.0 - t)]
            })
            .collect();
        let j = JumpWire {
            wire: lower.clone(),
            rise,
            bare_radius: 0.0,
        };
        let rule = IceSheddingRule {
            factor: 3.0,
            distance: Requirement::Fixed(1.0),
            ..IceSheddingRule::blank("invented")
        };
        let straight = |section: &str, from: P3, to: P3| Wire {
            points: (0..=40)
                .map(|k| {
                    let t = k as f64 / 40.0;
                    [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * t)
                })
                .collect(),
            ends: vec![format!("T2:1:{section}"), format!("T3:1:{section}")],
            ..wire(section, 0.0, 0.0, 0.0)
        };
        let back = straight("B", [200.0, 0.0, 34.0], [600.0, 0.0, 34.0]);
        let away = straight("A", [400.0, 0.0, 33.0], [800.0, 0.0, 33.0]);
        let own = straight("L", [400.0, 0.0, 30.0], [800.0, 0.0, 30.0]);
        let budget = Budget::new();
        let mut run = budget.start();
        let (rows, _, unchanged, _) = check_spans(
            0,
            &rule,
            std::slice::from_ref(&j),
            &[back.clone(), away.clone(), own],
            &mut run,
        )
        .unwrap();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(unchanged, [1, 0]);
        let strict = IceSheddingRule {
            distance: Requirement::Fixed(3.5),
            ..rule.clone()
        };
        let (failing, _, counted, _) = check_spans(
            0,
            &strict,
            std::slice::from_ref(&j),
            &[back, away],
            &mut run,
        )
        .unwrap();
        assert_eq!((failing.len(), counted), (1, [1, 1]), "{failing:?}");
        assert!(!failing[0].passes());
        let r = &rows[0];
        assert_eq!((r.other.as_str(), r.other_span), ("B", 0));
        assert!((r.before - 4.0).abs() < 1e-9, "{r:?}");
        assert!((r.after - 2.0).abs() < 1e-9 && r.passes(), "{r:?}");
        assert!(r.at.abs() < 0.51 && r.at > 0.49, "{r:?}");
    }

    /// Every span shedding: the rise towards the bare polyline at the same
    /// fraction of the span.
    #[test]
    fn rise_to_the_bare_wire() {
        let iced = wire("A", 0.0, 30.0, 10.0).points;
        let bare = wire("A", 0.5, 30.0, 7.0).points;
        let r = rise_to(&iced, &bare);
        assert!((r[20][2] - 3.0).abs() < 1e-9 && (r[20][1] - 0.5).abs() < 1e-12);
        assert!(r[0][2].abs() < 1e-12);
    }

    /// A rule file with ice shedding rules reads and writes them back;
    /// the distance is required, the factor defaults to 2.25 with one
    /// span shedding, to 2 with every span.
    #[test]
    fn ice_shedding_rules_in_a_rule_file() {
        let text = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"i\"\n\
            [[ice_shedding_rule]]\nname = \"drop\"\ncases = [\"glaze*\"]\nfactor = 1.2\n\
            distance = \"1.5 m\"\n\
            [[ice_shedding_rule]]\nname = \"all\"\nbare = \"cold\"\nshedding = \"all\"\n\
            factor = 1.0\ndistance = { by_voltage = [[110, \"1 m\"], [400, \"2.5 m\"]] }\n\
            pair_voltage = \"sum\"\ntargets = { circuits = [\"North\"] }\n";
        let set = RuleSet::parse(text).unwrap();
        assert_eq!(set.ice_shedding_rules.len(), 2);
        let (a, b) = (&set.ice_shedding_rules[0], &set.ice_shedding_rules[1]);
        assert_eq!(
            (a.factor, a.shedding, a.bare.as_deref()),
            (1.2, Shedding::One, None)
        );
        assert!(a.applies("glaze ice") && !a.applies("everyday"));
        assert_eq!(b.shedding, Shedding::All);
        assert_eq!(b.pair_voltage, PairVoltage::Sum);
        assert_eq!(b.distance.at_or_last(220.0), 2.5);
        assert!(set.is_for(crate::rules::PresetCheck::IceShedding));
        let back = RuleSet::parse(&set.to_toml()).unwrap();
        assert_eq!(back.ice_shedding_rules, set.ice_shedding_rules);
        // No factor given: the default of the spans shedding.
        let none = RuleSet::parse(
            "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\nname = \"d\"\n\
             distance = \"1 m\"\n",
        )
        .unwrap();
        assert_eq!(none.ice_shedding_rules[0].factor, DEFAULT_FACTOR);
        assert_eq!((DEFAULT_FACTOR, DEFAULT_FACTOR_ALL), (2.25, 2.0));
        let every = RuleSet::parse(
            "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\nname = \"d\"\n\
             distance = \"1 m\"\nshedding = \"all\"\n",
        )
        .unwrap();
        assert_eq!(every.ice_shedding_rules[0].factor, DEFAULT_FACTOR_ALL);
        // One written in a rule stays, the 2 of rules kept from before too,
        // and says so; a larger one says nothing.
        let own = |factor: f64| {
            factor_note(&IceSheddingRule {
                factor,
                ..none.ice_shedding_rules[0].clone()
            })
        };
        let old = own(2.0).unwrap();
        assert!(old.starts_with("NOT ON THE SAFE SIDE: ") && old.contains("factor 2 is smaller"));
        assert_eq!(own(2.4), None);
        assert!(none.ice_shedding_rules[0].problem().is_none());
        for bad in [
            "factor = 0.0\ndistance = \"1 m\"",
            "factor = 1.0",
            "factor = 1.0\ndistance = \"0 m\"",
            "factor = 1.0\ndistance = \"1 m\"\nshedding = \"some\"",
            "factor = 1.0\ndistance = \"1 m\"\nmethod = \"by hand\"",
            "distance = \"1 m\"\ndamping = { percent = 1.0, source = \"a book\" }",
            "distance = \"1 m\"\nmethod = \"dynamic\"\ndamping = { percent = 1.0, source = \" \" }",
            "distance = \"1 m\"\nmethod = \"dynamic\"\ndamping = { percent = 100.0, source = \"a book\" }",
            "distance = \"1 m\"\nmethod = \"dynamic\"\ndamping = { percent = 1.0 }",
        ] {
            let r = RuleSet::parse(&format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\nname = \"x\"\n{bad}\n"
            ));
            assert!(r.is_err(), "{bad}");
        }
    }

    /// On the example line (S1 and S2 side by side in spans T1–T5), glaze
    /// ice: a span shedding alone rises by about D_i (1 − w_b/w_i) at
    /// mid-span (the parabola's, within 1 % on the catenary); every span
    /// of S1 paired with S2's span; the bare case solved for `all` rises
    /// less (the tension drops).
    #[test]
    fn on_the_example_line() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let cases = ohl_weather::WeatherCases::load(
            &root.join("examples/synthetic-line/weather-cases.ohlwc"),
        )
        .unwrap()
        .cases;
        let rules = vec![
            IceSheddingRule {
                cases: vec!["glaze ice".into()],
                factor: 1.0,
                distance: Requirement::Fixed(0.5),
                targets: TensionTargets {
                    wire_types: vec![],
                    systems: vec![],
                    circuits: vec!["Example 1".into()],
                },
                ..IceSheddingRule::blank("one, invented")
            },
            IceSheddingRule {
                cases: vec!["glaze ice".into()],
                shedding: Shedding::All,
                factor: 1.0,
                distance: Requirement::Fixed(0.5),
                targets: TensionTargets {
                    wire_types: vec![],
                    systems: vec![],
                    circuits: vec!["Example 1".into()],
                },
                ..IceSheddingRule::blank("all, invented")
            },
        ];
        let (plan, notes) = solves(&rules, &cases, cases.len());
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(plan.len(), 2, "glaze ice and glaze ice without ice");
        let shapes: Vec<Vec<SectionShape>> = plan
            .iter()
            .map(|(c, _)| {
                ohl_line::solve::solve_line(&line, &library, c)
                    .into_iter()
                    .map(Result::unwrap)
                    .collect()
            })
            .collect();
        let solved: Vec<Solved<'_>> = plan
            .iter()
            .zip(&shapes)
            .map(|((c, k), s)| (c, *k, s.as_slice()))
            .collect();
        let report = check(
            &line,
            &library,
            &rules,
            &cases,
            cases.len(),
            &solved,
            &Default::default(),
            None,
            None,
            &Budget::new(),
        )
        .unwrap();
        // S1 and S2 (circuit Example 1) four spans each, each paired with
        // the other: 8 rows per rule; every span shedding, the strings
        // swing (the line solved bare), so the jumped wires leave their
        // iced ends and the neighbouring spans' wires near each shared
        // structure come a little closer: 8 more rows (2026-12-06).
        let one: Vec<&IceSheddingRow> = report.rows.iter().filter(|r| r.rule == 0).collect();
        let all: Vec<&IceSheddingRow> = report.rows.iter().filter(|r| r.rule == 1).collect();
        assert_eq!((one.len(), all.len()), (8, 16), "{:?}", report.notes);
        assert!(
            report
                .rows
                .windows(2)
                .all(|w| w[0].margin() <= w[1].margin())
        );
        let glaze = cases.iter().find(|c| c.name == "glaze ice").unwrap();
        let cable = library.get(&line.sections[0].cable).unwrap();
        let wi = glaze
            .wire_load(cable.diameter, cable.weight())
            .vertical
            .si();
        let wb = cable.weight().si();
        let iced = &shapes[0][0].spans[0];
        let r = one
            .iter()
            .find(|r| r.section == "S1" && r.span == 0)
            .unwrap();
        let parabola = iced.sag * (1.0 - wb / wi);
        assert!(
            (r.rise - parabola).abs() < 0.01 * parabola,
            "{} {parabola}",
            r.rise
        );
        let a = all
            .iter()
            .find(|r| r.section == "S1" && r.span == 0)
            .unwrap();
        assert!(a.rise < r.rise, "{} {}", a.rise, r.rise);
        assert!(a.rise > 0.0);
        assert_eq!(a.bare, "glaze ice without ice");
        assert!(report.jumped.len() == 16);
        let csv = report.csv(&rules, &line);
        assert_eq!(csv.lines().count(), 1 + 24);
        // A factor of one's own: every span shedding is told what it
        // multiplies, one span alone that it is smaller than the default.
        let on = |name: &str, notes: &[String]| -> Vec<String> {
            notes
                .iter()
                .filter(|n| n.contains(name) && n.contains("rebound factor"))
                .cloned()
                .collect()
        };
        let small = on("one, invented", &report.notes);
        assert_eq!(small.len(), 1, "{small:?}");
        assert!(small[0].contains("your rebound factor 1 is smaller than 2.25"));
        let own = on("all, invented", &report.notes);
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].contains("your rebound factor 1 multiplies"));
        assert!(own[0].contains("SAFE SIDE where the spans of a section are unequal"));
        assert!(own[0].contains("up to 16.7 times") && own[0].contains("\"dynamic\""));
        // The defaults: said not on the safe side, by the spans shedding
        // (2026-12-27; before, "an upper bound from mechanics"); every
        // jump is that times its rise, the rises as with the factor 1.
        let twice: Vec<IceSheddingRule> = rules
            .iter()
            .cloned()
            .map(|r| IceSheddingRule {
                factor: r.shedding.default_factor(),
                ..r
            })
            .collect();
        let default = check(
            &line,
            &library,
            &twice,
            &cases,
            cases.len(),
            &solved,
            &Default::default(),
            None,
            None,
            &Budget::new(),
        )
        .unwrap();
        let (one, all) = (
            on("one, invented", &default.notes),
            on("all, invented", &default.notes),
        );
        assert_eq!((one.len(), all.len()), (1, 1), "{:?}", default.notes);
        for n in [&one[0], &all[0]] {
            assert!(n.starts_with("NOT ON THE SAFE SIDE"), "{n}");
            assert!(!n.contains("upper bound"), "{n}");
        }
        // One span alone is no safer way (2026-12-29): over time is.
        assert!(all[0].contains("4.1 times") && all[0].contains("16.7 times"));
        assert!(
            all[0].contains("\"dynamic\"") && !all[0].contains("one span"),
            "{all:?}"
        );
        assert!(one[0].contains("(small)") && one[0].contains("2.10 times"));
        assert!(!one[0].contains("16.7") && !one[0].contains("every span"));
        // S1 and S2 have spans of 300 to 330 m: one span alone does not stand
        // for every span there, said once whatever the factor.
        for notes in [&report.notes, &default.notes] {
            let uneven: Vec<_> = notes
                .iter()
                .filter(|n| n.contains("does not stand"))
                .collect();
            assert_eq!(uneven.len(), 1, "{notes:?}");
            assert!(uneven[0].starts_with("NOT ON THE SAFE SIDE: \"one, invented\""));
            assert!(uneven[0].contains("S1, S2 (the most: ") && !uneven[0].contains("S3"));
            assert!(uneven[0].contains("spans of 300 to 330 m"), "{uneven:?}");
        }
        for r in &report.rows {
            let d = default
                .rows
                .iter()
                .find(|d| {
                    (d.rule, &d.section, d.span) == (r.rule, &r.section, r.span)
                        && (&d.other, d.other_span) == (&r.other, r.other_span)
                })
                .unwrap();
            let k = rules[r.rule].shedding.default_factor();
            assert_eq!((d.rise, d.jump), (r.rise, k * r.rise));
        }
        assert!(csv.starts_with(
            "rule,case,bare_case,section,span,from_structure,to_structure,other_section,\
             other_span,other_from_structure,other_to_structure,factor,"
        ));
    }

    /// Local ice of factor 2 on every span: every distance and rise is that
    /// of the case with twice the ice, a span shedding alone too (before
    /// 2026-12-22 its rise was that of the case's own ice, too small).
    #[test]
    fn local_ice_jumps_as_the_heavier_case() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let glaze = ohl_weather::WeatherCases::load(
            &root.join("examples/synthetic-line/weather-cases.ohlwc"),
        )
        .unwrap()
        .cases
        .into_iter()
        .find(|c| c.name == "glaze ice")
        .unwrap();
        let rule = |shedding| IceSheddingRule {
            cases: vec!["glaze ice".into()],
            shedding,
            distance: Requirement::Fixed(0.5),
            ..IceSheddingRule::blank("invented")
        };
        let run = |line: &Line, case: &WeatherCase, shedding| {
            let (rules, cases) = (vec![rule(shedding)], vec![case.clone()]);
            let (plan, _) = solves(&rules, &cases, 1);
            let shapes: Vec<Vec<SectionShape>> = plan
                .iter()
                .map(|(c, _)| {
                    ohl_line::solve::solve_line(line, &library, c)
                        .into_iter()
                        .map(Result::unwrap)
                        .collect()
                })
                .collect();
            let solved: Vec<Solved<'_>> = plan
                .iter()
                .zip(&shapes)
                .map(|((c, k), s)| (c, *k, s.as_slice()))
                .collect();
            let report = check(
                line,
                &library,
                &rules,
                &cases,
                1,
                &solved,
                &Default::default(),
                None,
                None,
                &Budget::new(),
            )
            .unwrap();
            assert!(!report.rows.is_empty());
            report
                .rows
                .iter()
                .map(|r| (r.rise, r.margin()))
                .collect::<Vec<_>>()
        };
        let mut local = line.clone();
        for s in &mut local.sections {
            s.ice_factors = (0..s.points.len() - 1)
                .map(|span| ohl_line::SpanWind { span, factor: 2.0 })
                .collect();
        }
        for shedding in [Shedding::One, Shedding::All] {
            let taken = run(&local, &glaze, shedding);
            let heavier = run(&line, &glaze.with_ice_factor(2.0), shedding);
            assert_eq!(taken.len(), heavier.len());
            for (a, b) in taken.iter().zip(&heavier) {
                assert!(
                    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                    "{shedding:?}: {a:?} {b:?}"
                );
            }
        }
        // One span alone rises higher with more ice.
        let most = |v: Vec<(f64, f64)>| v.into_iter().map(|r| r.0).fold(0.0, f64::max);
        let (more, less) = (
            most(run(&local, &glaze, Shedding::One)),
            most(run(&line, &glaze, Shedding::One)),
        );
        assert!(more > 1.1 * less, "{more} {less}");
    }
}
