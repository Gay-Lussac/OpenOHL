// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a norm plugin is sent: the ground, the foundation, the loads and
//! the results in the records of the `foundation-check` interface. Nothing
//! is judged or changed here.

use ohl_core::units::{Angle, Area, Force, ForcePerLength, Length, Stress};
use ohl_foundation_calc::Input;
use ohl_foundation_calc::result::{self, Kind, Results, Side};
use ohl_foundation_calc::{framed, movement, slope};
use ohl_foundation_model::foundation::{Anchorage, Contact, Fill, FoundationType, TiedFeet};
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{FootLoad, SupportLoads};
use ohl_foundation_model::origin::{Given, Origin};
use ohl_foundation_model::units::ForcePerVolume;
use ohl_plugins::foundation_check as wit;

use crate::parts;
use crate::profiles::library_yields;

/// An origin as files write it.
fn origin(o: Origin) -> &'static str {
    match o {
        Origin::Test => "test",
        Origin::Report => "report",
        Origin::Records => "records",
        Origin::Map => "map",
        Origin::Typical => "typical",
        Origin::Assumed => "assumed",
    }
}

/// A value with the origin and source of `ground` where it has none.
fn given<T: Copy>(
    v: Option<&Given<T>>,
    si: fn(T) -> f64,
    ground: &GroundProfile,
) -> Option<wit::Given> {
    v.map(|v| wit::Given {
        value: si(v.value),
        origin: origin(v.origin.unwrap_or(ground.origin)).to_owned(),
        source: if v.source.is_empty() {
            ground.source.clone()
        } else {
            v.source.clone()
        },
    })
}

fn site(g: &GroundProfile) -> wit::Site {
    let mut top = 0.0;
    let volume = |v: &Option<Given<ForcePerVolume>>| given(v.as_ref(), ForcePerVolume::si, g);
    let stress = |v: &Option<Given<Stress>>| given(v.as_ref(), Stress::si, g);
    let angle = |v: &Option<Given<Angle>>| given(v.as_ref(), Angle::si, g);
    let length = |v: Option<&Given<Length>>| given(v, Length::si, g);
    let water = g.water.as_ref();
    wit::Site {
        id: g.id.clone(),
        layers: (g.layers.iter())
            .map(|l| {
                let bottom = l.to.map(Length::si);
                let from = std::mem::replace(&mut top, bottom.unwrap_or(f64::INFINITY));
                wit::LayerValues {
                    name: l.name.clone(),
                    top: from,
                    bottom,
                    weight: volume(&l.weight),
                    weight_saturated: volume(&l.weight_saturated),
                    friction_angle: angle(&l.friction_angle),
                    cohesion: stress(&l.cohesion),
                    undrained_strength: stress(&l.undrained_strength),
                    stiffness: stress(&l.stiffness),
                    subgrade_at_two_metres: volume(&l.subgrade_at_2m),
                    subgrade_constant: volume(&l.subgrade_constant),
                    rock_strength: stress(&l.rock_strength),
                    bond_strength: stress(&l.bond_strength),
                }
            })
            .collect(),
        slope: angle(&g.slope),
        slope_direction: angle(&g.slope_direction),
        water: length(water.and_then(|w| w.depth.as_ref())),
        no_water_down_to: length(water.and_then(|w| w.none_down_to.as_ref())),
        floods: water.is_some_and(|w| w.floods),
        not_counted_to: length(g.not_counted_to.as_ref()),
        dug_away_to: length(g.dug_away_to.as_ref()),
        site_checked: g.site_check.is_some(),
    }
}

/// The foundation's measures and words, by the names its file gives them.
fn shape(f: &FoundationType, loads: &SupportLoads) -> wit::Shape {
    let mut values = Vec::new();
    let mut put = |name: &str, unit: &str, v: Option<f64>| {
        if let Some(value) = v {
            values.push(wit::NamedValue {
                name: name.into(),
                symbol: String::new(),
                value,
                unit: unit.into(),
            });
        }
    };
    let mut words: Vec<(String, String)> = Vec::new();
    let mut say = |name: &str, v: Option<&str>| {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            words.push((name.into(), v.into()));
        }
    };
    let contact = |c: Contact| match c {
        Contact::CastAgainstGround => "cast_against_ground",
        Contact::Backfilled => "backfilled",
    };
    let m = |l: Length| Some(l.si());
    let mut kind = "";
    if let Some(e) = &f.embedded {
        kind = "embedded";
        put("depth", "m", m(e.depth));
        let at_ground = loads.feet.first().and_then(|f| f.diameter);
        put("diameter", "m", e.diameter.map(Length::si).or(at_ground));
        put("hole_diameter", "m", e.hole_diameter.map(Length::si));
        say(
            "fill",
            e.fill.map(|f| match f {
                Fill::Excavated => "excavated",
                Fill::Gravel => "gravel",
                Fill::Concrete => "concrete",
            }),
        );
    }
    if let Some(b) = &f.block {
        kind = "block";
        put("length", "m", b.length.map(Length::si));
        put("width", "m", b.width.map(Length::si));
        put("diameter", "m", b.diameter.map(Length::si));
        put("depth", "m", m(b.depth));
        put("above_ground", "m", m(b.above_ground));
        put("socket_depth", "m", b.socket.map(|s| s.depth.si()));
        put("socket_diameter", "m", b.socket.map(|s| s.diameter.si()));
        say("contact", b.contact.map(contact));
    }
    if let Some(p) = f.footing.as_ref().or(f.slab.as_ref()) {
        kind = if f.slab.is_some() { "slab" } else { "footing" };
        put("length", "m", m(p.length));
        put("width", "m", m(p.width));
        put("pad_height", "m", m(p.pad_height));
        put("chimney_width", "m", p.chimney_width.map(Length::si));
        put("chimney_diameter", "m", p.chimney_diameter.map(Length::si));
        put("depth", "m", m(p.depth));
        put("above_ground", "m", m(p.above_ground));
        let fill = p.fill.as_ref();
        put("fill_weight", "N/m³", fill.map(|f| f.weight.value.si()));
        put(
            "fill_weight_saturated",
            "N/m³",
            fill.and_then(|f| Some(f.weight_saturated.as_ref()?.value.si())),
        );
        put(
            "fill_friction_angle",
            "rad",
            fill.map(|f| f.friction_angle.value.si()),
        );
        say("contact", p.contact.map(contact));
        say(
            "anchorage",
            p.held_by().map(|a| match a {
                Anchorage::Stub => "stub",
                Anchorage::BasePlate => "base_plate",
            }),
        );
        say(
            "pad_carries",
            (p.pad_carries == Some(false)).then_some("false"),
        );
        for (k, r) in p.piles.iter().enumerate() {
            let of = |name: &str| format!("pile.{}.{name}", k + 1);
            #[allow(clippy::cast_precision_loss)]
            put(&of("count"), "", Some(r.at.len() as f64));
            for (name, v) in [
                ("length", Some(r.length)),
                ("bond_length", Some(r.bond_length)),
                ("diameter", Some(r.diameter)),
                ("bar_diameter", r.bar_diameter),
                ("bar_outside", r.bar_outside),
                ("bar_inside", r.bar_inside),
                ("casing_diameter", r.casing.map(|c| c.diameter)),
                ("casing_wall", r.casing.map(|c| c.wall)),
                ("casing_length", r.casing.map(|c| c.length)),
            ] {
                put(&of(name), "m", v.map(Length::si));
            }
            put(&of("rake"), "rad", Some(r.rake.si()));
            put(&of("bar_area"), "m²", r.bar_area.map(Area::si));
            for (name, v) in [
                ("bar_yield", r.bar_yield),
                ("bar_tensile", r.bar_tensile),
                ("casing_yield", r.casing.map(|c| c.yields_at)),
                ("elasticity", r.elasticity),
                ("grout_strength", r.grout_strength),
                ("grout_elasticity", r.grout_elasticity),
            ] {
                put(&of(name), "Pa", v.map(Stress::si));
            }
            say(&of("name"), Some(&r.name));
            for (n, l) in r.stated_load.iter().enumerate() {
                let of = |name: &str| of(&format!("stated_load.{}.{name}", n + 1));
                put(&of("pull"), "N", l.pull.map(Force::si));
                put(&of("push"), "N", l.push.map(Force::si));
                say(&of("what"), Some(l.what.word()));
                say(&of("condition"), Some(&l.condition));
                say(&of("source"), Some(&l.source));
            }
            if let Some(t) = &r.tested {
                put(&of("tested_pull"), "N", t.pull.map(Force::si));
                put(&of("tested_push"), "N", t.push.map(Force::si));
                put(
                    &of("tested_stiffness"),
                    "N/m",
                    t.stiffness.map(ForcePerLength::si),
                );
                say(&of("tested_origin"), Some(origin(t.origin)));
                say(&of("tested_source"), Some(&t.source));
            }
        }
    }
    if let Some(r) = &f.frame {
        // (A plugin that does not know the frame still finds a footing: what
        // it must not say then is the check's to see to.)
        put("frame.width", "m", m(r.width));
        put("frame.height", "m", m(r.height));
        put("frame.underside", "m", m(r.underside));
        let elasticity = r.elasticity.as_ref().map(|v| v.value.si());
        put("frame.elasticity", "Pa", elasticity);
        let cracked = r.cracked_share.as_ref().map(|v| v.value);
        put("frame.cracked_share", "", cracked);
        let (words, ties) = match r.tied() {
            TiedFeet::All => ("beams between the four footings", None),
            TiedFeet::Along => (PAIRS, Some("along")),
            TiedFeet::Across => (PAIRS, Some("across")),
        };
        say("frame", Some(words));
        say("frame.ties", ties);
        let on_ground = if r.on_ground { "true" } else { "false" };
        say("frame.on_ground", Some(on_ground));
    }
    if let Some(c) = &f.concrete {
        put("concrete_density", "kg/m³", c.density.map(|d| d.si()));
        put("concrete_elasticity", "Pa", c.elasticity.map(Stress::si));
        put("concrete_strength", "Pa", c.strength.map(Stress::si));
        put(
            "concrete_largest_aggregate",
            "m",
            c.largest_aggregate.map(Length::si),
        );
        say("concrete_class", Some(&c.class));
    }
    if let Some(s) = &f.steel {
        put("steel_density", "kg/m³", s.density.map(|d| d.si()));
        put("steel_elasticity", "Pa", s.elasticity.map(Stress::si));
    }
    for (name, table) in steel_tables(f) {
        steel(&name, &table, &mut put, &mut say);
    }
    // (Where values came from; the values themselves are among the others.)
    for t in &f.taken {
        let of = |name: &str| format!("{}.{name}", t.table());
        say(&of("entry"), Some(&t.id));
        say(&of("entry_origin"), t.origin.map(|o| o.word()));
        say(&of("entry_source"), Some(&t.source));
    }
    wit::Shape {
        id: f.id.clone(),
        kind: kind.into(),
        values,
        words,
    }
}

/// The tables of the steel inside `f`, by their names in its file.
fn steel_tables(f: &FoundationType) -> Vec<(String, toml::Value)> {
    fn table<T: serde::Serialize>(name: &str, t: Option<&T>) -> Option<(String, toml::Value)> {
        // (A table read from a file can always be written again.)
        Some((name.to_owned(), toml::Value::try_from(t?).ok()?))
    }
    let p = f.inside_parts();
    let cage = if p.base == "block" {
        "bars"
    } else {
        "chimney_bars"
    };
    [
        table("stub", p.stub),
        table("base_plate", p.base_plate),
        table(cage, p.cage),
        table("pad_bars", p.pad),
        table("pile_head_bars", p.heads),
        table("frame.bars", p.beams),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Every value of `v` as its file names it ("stub.cleat.1.length"; of a list
/// counted from 1), what is no value as a word. A quantity comes in SI: each of
/// these tables is a length, but the strengths, what a stub's sides hold by and
/// a thread's area.
fn steel(
    name: &str,
    v: &toml::Value,
    put: &mut impl FnMut(&str, &str, Option<f64>),
    say: &mut impl FnMut(&str, Option<&str>),
) {
    match v {
        toml::Value::Table(t) => {
            for (key, v) in t {
                steel(&format!("{name}.{key}"), v, put, say);
            }
        }
        toml::Value::Array(all) => {
            for (k, v) in all.iter().enumerate() {
                steel(&format!("{name}.{}", k + 1), v, put, say);
            }
        }
        #[allow(clippy::cast_precision_loss)]
        toml::Value::Integer(n) => put(name, "", Some(*n as f64)),
        toml::Value::Float(x) => {
            let unit = if name == "stub.bond" || name.ends_with("_strength") {
                "Pa"
            } else if name.ends_with("_area") {
                "m²"
            } else {
                "m"
            };
            put(name, unit, Some(*x));
        }
        toml::Value::String(text) => say(name, Some(text)),
        v => say(name, Some(&v.to_string())),
    }
}

fn foot_loads(feet: &[FootLoad]) -> Vec<wit::FootLoad> {
    feet.iter()
        .map(|f| wit::FootLoad {
            force: f.force.into(),
            moment: f.moment.into(),
        })
        .collect()
}

fn named(v: &result::Value) -> wit::NamedValue {
    wit::NamedValue {
        name: v.name.clone(),
        symbol: v.symbol.clone(),
        value: v.value,
        unit: v.unit.to_owned(),
    }
}

/// What is checked. `results`: a calculation of it, with what is inside it.
/// `profiles`: those of its stub and cleats.
pub fn subject(
    input: &Input,
    results: &Results,
    profiles: &Profiles,
    parameters: &str,
) -> wit::Subject {
    // (A slab has one foot in the results: here too.)
    let one = (input.foundation.slab.as_ref()).and_then(|_| framed::on_one(input.loads).ok());
    let loads = one.as_ref().unwrap_or(input.loads);
    // (Ground that has slipped with the strengths left: the calculator's.)
    let weaker = ohl_foundation_calc::slipped(input.foundation, input.ground);
    let (foundation, ground) =
        (weaker.as_ref()).map_or((input.foundation, input.ground), |w| (&w.0, &w.1));
    wit::Subject {
        structure: loads.structure.clone(),
        feet: loads.feet.iter().map(|f| f.id.clone()).collect(),
        site: site(&ground.as_in_the_middle()),
        shape: {
            let mut s = shape(foundation, input.loads);
            // (Under a name of its own: not what the foundation's file says.)
            let own = library_yields(foundation, profiles).into_iter();
            s.values.extend(own.map(|(of, value)| wit::NamedValue {
                name: format!("{of}.library_yield_strength"),
                symbol: String::new(),
                value,
                unit: "Pa".into(),
            }));
            // (What a situation can ask for by name.)
            let ids = parts::ids(results);
            if !ids.is_empty() {
                s.words.push(("inside_methods".into(), ids.join(" ")));
            }
            // (Only where the user asked for it: it takes its time.)
            if results.slope.is_some() {
                s.words.push(("slope_method".into(), slope::ID.into()));
            }
            s
        },
        cases: (loads.cases.iter())
            .map(|c| wit::FoundationCase {
                name: c.case.clone(),
                solve: c.solve.clone(),
                clause: c.clause.clone(),
                own_factor: c.own_factor,
                complete: c.incomplete.is_empty(),
                feet: foot_loads(&c.feet),
                of_weight: foot_loads(&c.of_weight),
            })
            .collect(),
        failed: loads.failed.iter().map(|f| f.case.clone()).collect(),
        measures: results.measures.iter().map(named).collect(),
        parameters: parameters.to_owned(),
    }
}

fn side(s: Side) -> wit::AssumptionSide {
    match s {
        Side::Safe => wit::AssumptionSide::Safe,
        Side::Neutral => wit::AssumptionSide::Neutral,
        Side::NotSafe => wit::AssumptionSide::NotSafe,
    }
}

/// Said of a load case that a method inside the concrete has no value for,
/// because there is nothing to find.
const PAIRS: &str = "beams between the footings, two by two";

const NOTHING_ACTS: &str = "nothing acts this way in this load case";

fn method(m: &result::MethodResult, cases: &[usize]) -> wit::MethodResult {
    let inside = parts::is_inside(m.id);
    wit::MethodResult {
        id: m.id.into(),
        title: m.title.into(),
        source: m.source.into(),
        kind: match m.kind {
            Kind::Failure => wit::MethodKind::Failure,
            // (Forces have no ratio: nothing in them says that they are held.)
            Kind::Comparison | Kind::Forces => wit::MethodKind::Comparison,
            Kind::Rotation => wit::MethodKind::Rotation,
        },
        missing: m.missing.clone(),
        assumptions: (m.assumptions.iter())
            .map(|a| wit::Assumption {
                text: a.text.clone(),
                side: side(a.side),
            })
            .collect(),
        cases: (m.cases.iter())
            .map(|c| wit::CaseResult {
                load_case: u32::try_from(cases[c.case]).unwrap_or(u32::MAX),
                demand: (c.demand.horizontal, c.demand.moment, c.demand.vertical),
                resistance: c.resistance.map(|[h, m]| (h, m)),
                ratio: c.ratio,
                ratio_without_beside: c.ratio_without_beside,
                no_resistance: c.no_resistance,
                unanswered: c.open.clone(),
                // (What is inside the concrete with what it was found from:
                // the interface has no other place for that. Behind the values,
                // and nothing where there are none.)
                values: (c.values.iter())
                    .chain(m.inputs.iter().filter(|_| inside && !c.values.is_empty()))
                    .map(named)
                    .collect(),
                notes: (c.notes.iter().cloned())
                    .chain(
                        (inside && c.values.is_empty() && c.open.is_none())
                            .then(|| NOTHING_ACTS.to_owned()),
                    )
                    .collect(),
            })
            .collect(),
    }
}

/// How the structure leans, in the results of a foot's own movements: the
/// interface has room for one method of the whole structure only.
fn with_structure(m: &mut wit::MethodResult, of: &result::MethodResult) {
    for (to, c) in m.cases.iter_mut().zip(&of.cases) {
        to.values.extend(c.values.iter().map(|v| wit::NamedValue {
            name: format!("the structure: {}", v.name),
            ..named(v)
        }));
        if let Some(why) = &c.open {
            to.notes.push(format!("the structure: no answer: {why}"));
        }
    }
    for a in &of.assumptions {
        m.assumptions.push(wit::Assumption {
            text: format!("the structure: {}", a.text),
            side: side(a.side),
        });
    }
}

/// The results of situation `k`; `cases`: per load case of theirs its index
/// in the cases sent.
pub fn results(k: usize, r: &Results, cases: &[usize]) -> wit::SituationResult {
    wit::SituationResult {
        situation: u32::try_from(k).unwrap_or(u32::MAX),
        feet: (r.feet.iter())
            .map(|f| wit::FootResult {
                foot: f.foot.clone(),
                methods: (f.methods.iter())
                    .map(|m| {
                        let mut out = method(m, cases);
                        if let Some(of) = r.movement.as_ref().filter(|_| m.id == movement::FOOTING)
                        {
                            with_structure(&mut out, of);
                        }
                        out
                    })
                    // The frame's, with every foot: the same room is missing.
                    .chain(r.frame.iter().map(|m| method(m, cases)))
                    // (A slab's of all legs, with its one place: their titles
                    // say of which.)
                    .chain((r.inside.iter()).flat_map(|i| {
                        let one = r.inside_is_of_one();
                        (i.methods.iter())
                            .filter(move |_| one || i.foot == f.foot)
                            .map(move |m| wit::MethodResult {
                                title: parts::title(m.title, &i.foot, one),
                                ..method(m, cases)
                            })
                    }))
                    .collect(),
            })
            .collect(),
        whole: r.whole.as_ref().map(|m| method(m, cases)),
        not_calculated: r.not_calculated.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the structure leans goes with every foot's movement, and only
    /// with that.
    #[test]
    fn the_structures_movement_goes_with_the_feet() {
        let case = |values: Vec<result::Value>, open: Option<&str>| result::CaseResult {
            case: 0,
            title: "wind".into(),
            clause: String::new(),
            demand: result::Demand {
                horizontal: 0.0,
                moment: 0.0,
                vertical: 0.0,
            },
            resistance: None,
            ratio: None,
            ratio_without_beside: None,
            no_resistance: false,
            open: open.map(str::to_owned),
            values,
            notes: Vec::new(),
            head: None,
            profile: Vec::new(),
            beams: Vec::new(),
            parts: Vec::new(),
            along: Vec::new(),
            base: Vec::new(),
            bent: Vec::new(),
            turned: Vec::new(),
            over: None,
        };
        let method = |id: &'static str, case: result::CaseResult| result::MethodResult {
            id,
            title: id,
            source: "",
            kind: Kind::Rotation,
            assumptions: Vec::new(),
            inputs: Vec::new(),
            missing: Vec::new(),
            governing: None,
            cases: vec![case],
        };
        let lean = result::Value {
            name: "tilt".into(),
            symbol: "tan ω".into(),
            value: 0.002,
            unit: "",
        };
        let r = Results {
            under: Vec::new(),
            format: "",
            version: 1,
            software: String::new(),
            structure: String::new(),
            foundation: String::new(),
            ground: String::new(),
            measures: Vec::new(),
            feet: vec![result::FootResult {
                foot: "a".into(),
                methods: vec![
                    method("uplift", case(Vec::new(), None)),
                    method(movement::FOOTING, case(Vec::new(), None)),
                ],
                lowest: Vec::new(),
                governing: None,
            }],
            whole: None,
            frame: Vec::new(),
            inside: Vec::new(),
            from_uphill: Vec::new(),
            slope: None,
            movement: Some(method(
                movement::STRUCTURE,
                case(vec![lean], Some("foot b: comes out")),
            )),
            notes: Vec::new(),
            not_calculated: Vec::new(),
            to_confirm: Vec::new(),
        };
        let sent = results(0, &r, &[0]);
        let [uplift, moves] = [0, 1].map(|k| &sent.feet[0].methods[k].cases[0]);
        assert!(uplift.values.is_empty() && uplift.notes.is_empty());
        assert_eq!(moves.values[0].name, "the structure: tilt");
        assert_eq!(moves.values[0].symbol, "tan ω");
        assert!(moves.notes[0].contains("no answer: foot b"));
    }

    /// A design code that goes its own way with a pile through the pad finds the
    /// pile's force and moment by their symbols, whatever else stands there,
    /// and why the stress is so high.
    #[test]
    fn a_pile_through_the_pad_is_sent_with_its_force() {
        use ohl_foundation_calc::sections::PAD_PILES;
        use ohl_foundation_model::inside::Profiles;
        use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad};
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |name: &str| {
            std::fs::read_to_string(dir.join("../../../examples/foundations").join(name)).unwrap()
        };
        let foundation = FoundationType::parse(&read("pad-on-micropiles.ohlfo")).unwrap();
        let ground =
            ohl_foundation_model::ground::GroundProfile::parse(&read("clay-over-gravel.ohlgr"));
        let at = [[-4.0, -4.0], [4.0, -4.0], [4.0, 4.0], [-4.0, 4.0]];
        let load = FootLoad {
            force: [45e3, 49e3, -352e3],
            moment: [0.0; 3],
        };
        let loads = SupportLoads {
            format: "ohl-support-loads".into(),
            version: 1,
            software: "test".into(),
            structure: "T1".into(),
            feet: (at.iter().enumerate())
                .map(|(k, [x, y])| Foot {
                    id: format!("F{k}"),
                    position: [*x, *y, 0.3],
                    diameter: None,
                    bending_stiffness: None,
                })
                .collect(),
            cases: vec![CaseLoads {
                stands: None,
                case: "wind".into(),
                solve: String::new(),
                clause: String::new(),
                own_factor: None,
                feet: vec![load; 4],
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes: Vec::new(),
            }],
            failed: Vec::new(),
            notes: Vec::new(),
        };
        let input = ohl_foundation_calc::Input {
            foundation: &foundation,
            ground: &ground.unwrap(),
            loads: &loads,
            rotation_limit: None,
            software: "test",
        };
        let mut r = ohl_foundation_calc::calculate(&input).unwrap();
        ohl_foundation_calc::within::add(&mut r, &input, &Profiles::default(), &[]);
        let sent = results(0, &r, &[0]);
        let own = (r.inside[0].methods.iter())
            .find(|m| m.id == PAD_PILES)
            .unwrap();
        let m = (sent.feet[0].methods.iter())
            .find(|m| m.id == PAD_PILES)
            .unwrap();
        let c = &m.cases[0];
        // (The first is what the method is about.)
        assert_eq!(c.values[0].symbol, "τ");
        for symbol in ["P", "M", "q", "d", "u", "τ_m"] {
            let of: Vec<_> = c.values.iter().filter(|v| v.symbol == symbol).collect();
            assert_eq!(of.len(), 1, "{symbol}: {:?}", c.values);
            assert_eq!(Some(of[0].value), own.cases[0].value(symbol));
        }
        let why = "some of these piles push and others pull";
        assert!(c.notes.iter().any(|n| n.starts_with(why)), "{:?}", c.notes);
    }

    /// Every row of piles is sent, in SI, counted from 1.
    #[test]
    fn piles_are_sent_by_row() {
        let f = FoundationType::parse(
            r#"
            id = "piled"
            [footing]
            length = "2 m"
            width = "2 m"
            pad_height = "0.5 m"
            chimney_width = "0.5 m"
            depth = "1.5 m"
            [[footing.pile]]
            at = [["0.7 m", "0 m"], ["-0.7 m", "0 m"]]
            length = "8 m"
            bond_length = "5 m"
            diameter = "150 mm"
            bar_area = "800 mm2"
            tested = { pull = "300 kN", origin = "test", source = "invented" }
            "#,
        )
        .unwrap();
        let loads = SupportLoads {
            format: String::new(),
            version: 1,
            software: String::new(),
            structure: String::new(),
            feet: Vec::new(),
            cases: Vec::new(),
            failed: Vec::new(),
            notes: Vec::new(),
        };
        let s = shape(&f, &loads);
        let of = |name: &str| s.values.iter().find(|v| v.name == name).map(|v| v.value);
        assert_eq!(of("pile.1.count"), Some(2.0));
        assert_eq!(of("pile.1.bond_length"), Some(5.0));
        assert_eq!(of("pile.1.tested_pull"), Some(300e3));
        assert_eq!(of("pile.1.tested_push"), None);
        assert_eq!(of("pile.2.count"), None);
        assert!(
            s.words
                .contains(&("pile.1.tested_source".into(), "invented".into()))
        );
    }

    /// The steel inside, every value by its name in the file, in SI; a grade
    /// is a word, a number of bars a number.
    #[test]
    fn the_steel_is_sent_as_its_file_names_it() {
        let read = |name: &str| {
            let dir = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../examples/foundations/"
            );
            std::fs::read_to_string(format!("{dir}{name}")).unwrap()
        };
        let example = |name: &str| FoundationType::parse(&read(name));
        let loads = SupportLoads {
            format: String::new(),
            version: 1,
            software: String::new(),
            structure: String::new(),
            feet: Vec::new(),
            cases: Vec::new(),
            failed: Vec::new(),
            notes: Vec::new(),
        };
        let sent = |file: &str, values: &[(&str, f64, &str)], words: &[(&str, &str)]| {
            let s = shape(&example(file).unwrap(), &loads);
            for (name, value, unit) in values {
                let v = s.values.iter().find(|v| v.name == *name);
                let v = v.unwrap_or_else(|| panic!("{name}: {:#?}", s.values));
                assert!((v.value - value).abs() <= 1e-9 * value.abs(), "{v:?}");
                assert_eq!(v.unit, *unit, "{name}");
            }
            for (name, word) in words {
                let there = s.words.iter().any(|(n, w)| n == name && w == word);
                assert!(there, "{name}: {:?}", s.words);
            }
        };
        sent(
            "pad-with-stub.ohlfo",
            &[
                ("stub.length", 1.5, "m"),
                ("stub.cleat.1.number", 3.0, ""),
                ("stub.cleat.1.bolt_diameter", 0.02, "m"),
                ("chimney_bars.cover", 0.05, "m"),
                ("chimney_bars.links.spacing", 0.2, "m"),
                ("pad_bars.above_across.number", 15.0, ""),
                ("concrete_elasticity", 30e9, "Pa"),
                ("steel_elasticity", 200e9, "Pa"),
            ],
            &[
                ("stub.cleat.1.section", "EA-131x12"),
                ("stub.cleat.1.bolt_grade", "8.8"),
                ("chimney_bars.grade", "B500B"),
            ],
        );
        sent(
            "tie-beams-with-bars.ohlfo",
            &[
                ("frame.bars.into", 0.75, "m"),
                ("frame.bars.above.number", 5.0, ""),
            ],
            &[("frame.bars.higher", "along")],
        );
        sent(
            "block-with-anchor-bolts.ohlfo",
            &[
                ("base_plate.bolts.circle", 0.76, "m"),
                ("bars.number", 24.0, ""),
            ],
            &[("base_plate.bolts.end", "plate")],
        );
        // Strengths as they were given, in Pa, the largest aggregate in m; what
        // is not given is not there.
        let text = [
            ("bolt_grade = \"8.8\"", "bolt_yield_strength = \"640 MPa\""),
            ("[concrete]", "largest_aggregate = \"32 mm\""),
            ("[footing.chimney_bars]", "yield_strength = \"500 MPa\""),
            ("[footing.stub]", "yield_strength = \"355 MPa\""),
        ]
        .iter()
        .fold(read("pad-with-stub.ohlfo"), |t, (at, line)| {
            assert_eq!(t.matches(at).count(), 1, "{at}");
            t.replace(at, &format!("{at}\n{line}"))
        });
        let s = shape(&FoundationType::parse(&text).unwrap(), &loads);
        let of = |name: &str| {
            (s.values.iter().find(|v| v.name == name)).map(|v| (v.value, v.unit.as_str()))
        };
        assert_eq!(of("stub.cleat.1.bolt_yield_strength"), Some((640e6, "Pa")));
        assert_eq!(of("stub.yield_strength"), Some((355e6, "Pa")));
        assert_eq!(of("chimney_bars.yield_strength"), Some((500e6, "Pa")));
        assert_eq!(of("concrete_largest_aggregate"), Some((0.032, "m")));
        assert_eq!(of("pad_bars.yield_strength"), None);
    }

    /// The values of an entry go where typed ones go, and where they are from
    /// beside them.
    #[test]
    fn an_entrys_values_are_sent_as_typed_ones() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = dir.join("../../../examples/foundations");
        let loads = SupportLoads {
            format: String::new(),
            version: 1,
            software: String::new(),
            structure: String::new(),
            feet: Vec::new(),
            cases: Vec::new(),
            failed: Vec::new(),
            notes: Vec::new(),
        };
        let of = |name: &str| {
            let f = crate::library::read(&dir.join(name)).unwrap();
            shape(&f, &loads)
        };
        let named = of("pad-on-named-micropiles.ohlfo");
        let typed = of("pad-on-micropiles.ohlfo");
        // (The entry of the concrete says more than was typed.)
        for v in &typed.values {
            let same = |n: &wit::NamedValue| n.name == v.name && n.value == v.value;
            assert!(named.values.iter().any(same), "{}", v.name);
        }
        let word = |name: &str| {
            (named.words.iter())
                .find(|w| w.0 == name)
                .map(|w| w.1.as_str())
        };
        assert_eq!(word("pile.1.entry"), Some("example-pile-180"));
        assert_eq!(word("pile.1.entry_origin"), Some("example"));
        assert_eq!(word("concrete.entry_source"), Some("invented"));
    }
}
