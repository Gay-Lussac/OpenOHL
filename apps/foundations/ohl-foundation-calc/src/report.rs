// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The report of a calculation, one printable HTML page (`ohl-document`):
//! what was calculated, every input with where it is from, every method
//! with its source and assumptions, what is not calculated, what has to be
//! confirmed at the site. No verdict.

use std::collections::{BTreeMap, BTreeSet};

use ohl_core::units::Length;
use ohl_document::limit::{pair, pair_least, shown_least};
use ohl_document::{Block, Column, Document, Table};
use ohl_foundation_model::boreholes::Borehole;
use ohl_foundation_model::foundation::{Anchorage, Contact, Fill, PitFill, TiedFeet};
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::loads::FootLoad;
use ohl_foundation_model::origin::{Given, Origin};
use ohl_foundation_model::parts::Taken;
use ohl_foundation_model::piles::PileRow;

use crate::Input;
use crate::column::Under;
use crate::feet::Places;
pub use crate::footings::HARDLY;
use crate::footings::PULLS;
use crate::result::{
    BeamForces, CaseResult, FootResult, Kind, MethodResult, NOT_COMPLETE, OverPlan, Results, Side,
    Value,
};
use crate::slope::FACTORS;
use crate::{hold, movement, sections, slab, slope};

/// Said at the top of every report and result.
pub const NO_DESIGN_CODE: &str = "Calculated, no design code: the ratios are demand \
                               over the resistance a published method gives, without a factor on \
                               loads, ground or resistance except those already in the inputs; \
                               they are no verdict.";

/// The heads of the columns of feet, and of beams by the feet they are between.
pub(crate) const FOOT: &str = "Foot";
const BEAM: &str = "Beam";

/// How a note begins that says what is not on the safe side.
pub(crate) const UNSAFE: &str = "NOT ON THE SAFE SIDE";

/// A value in the unit it is read in, and by how much its own unit is
/// divided for it.
fn read_in(v: &Value) -> (f64, f64, &'static str) {
    let (by, unit) = match v.unit {
        "N" => (1e3, "kN"),
        "N·m" => (1e3, "kN·m"),
        "N·m/m" => (1e3, "kN·m/m"),
        "Pa" if v.value.abs() >= 1e6 => (1e6, "MPa"),
        "Pa" => (1e3, "kPa"),
        "N/m" => (1e3, "kN/m"),
        "N/m²" => (1e3, "kN/m²"),
        "N·m²" => (1e6, "MN·m²"),
        "N/m³" if v.value.abs() >= 1e6 => (1e6, "MN/m³"),
        "N/m³" => (1e3, "kN/m³"),
        "rad" => return (v.value.to_degrees(), 1.0_f64.to_radians(), "°"),
        "m" if v.value != 0.0 && v.value.abs() < 0.1 => {
            return (v.value * 1e3, 1e-3, "mm");
        }
        u => (1.0, u),
    };
    (v.value / by, by, unit)
}

/// How many digits after the point `x` is read with.
fn digits(x: f64) -> usize {
    match x.abs() {
        a if a < 0.1 => 5,
        a if a < 10.0 => 3,
        _ => 1,
    }
}

/// A value with the unit it is read in.
pub fn shown(v: &Value) -> String {
    let (x, _, unit) = read_in(v);
    let factor = v.unit.is_empty() && FACTORS.contains(&v.symbol.as_str());
    let text = match x == 0.0 {
        true => "0".to_owned(),
        false if factor => shown_least(x, 1.0, digits(x)),
        false => format!("{x:.*}", digits(x)),
    };
    format!("{text} {unit}").trim_end().to_owned()
}

/// A value and its limit beside each other, each as [`shown`] writes it;
/// where the limit is not held and that would hide it, both in the value's
/// unit with as many digits more as show which is larger
/// ([`ohl_document::limit`]).
pub fn shown_beside(value: &Value, limit: &Value, held: bool) -> [String; 2] {
    let plain = [value, limit].map(shown);
    let (x, by, unit) = read_in(value);
    let back = |text: &str, v: &Value| {
        let number = text.split(' ').next().and_then(|t| t.parse::<f64>().ok());
        number.unwrap_or(f64::NAN) * read_in(v).1
    };
    let over = value.value > limit.value;
    let [v, l] = [back(&plain[0], value), back(&plain[1], limit)];
    // (1000.0 kPa are 1.000 MPa, however they are rounded when read back.)
    let apart = 1e-9 * limit.value.abs();
    let says = if over { v > l + apart } else { v < l - apart };
    if held || says || value.value.total_cmp(&limit.value).is_eq() {
        return plain;
    }
    let pair = match over {
        true => pair,
        false => pair_least,
    };
    pair(x, limit.value / by, digits(x)).map(|t| format!("{t} {unit}").trim_end().to_owned())
}

/// A ratio in words of numbers; never a verdict.
pub fn ratio(c: &CaseResult) -> String {
    if c.no_resistance {
        "no resistance".into()
    } else if c.open.is_some() {
        "no answer".into()
    } else {
        let without = (c.ratio_without_beside)
            .map(|r| format!(" ({} without the ground beside it)", beside_one(r)))
            .unwrap_or_default();
        (c.ratio).map_or("–".into(), |r| format!("{}{without}", beside_one(r)))
    }
}

/// A demand over what there is for it: one above 1 never reads 1.00.
pub fn beside_one(ratio: f64) -> String {
    ohl_document::limit::shown(ratio, Some(1.0), 2)
}

/// A given value in the unit it is read in: files are kept in SI, and
/// nobody reads an angle in rad or a steel's strength in Pa.
fn read(v: &impl std::fmt::Display) -> String {
    let text = v.to_string();
    let Some((x, unit)) =
        (text.split_once(' ')).and_then(|(n, u)| Some((n.parse::<f64>().ok()?, u)))
    else {
        return text;
    };
    let (x, unit) = match unit {
        "rad" => (x.to_degrees(), "°"),
        "Pa" if x.abs() >= 1e9 => (x / 1e9, "GPa"),
        "Pa" if x.abs() >= 1e6 => (x / 1e6, "MPa"),
        "Pa" => (x / 1e3, "kPa"),
        "N" => (x / 1e3, "kN"),
        "N/m" => (x / 1e3, "kN/m"),
        "m" if x != 0.0 && x.abs() < 0.3 => (x * 1e3, "mm"),
        "m²" if x.abs() < 0.01 => (x * 1e6, "mm²"),
        u => (x, u),
    };
    let short = format!("{x:.4}");
    format!(
        "{} {unit}",
        short.trim_end_matches('0').trim_end_matches('.')
    )
}

fn given_row<T: std::fmt::Display>(
    table: &mut Table,
    at: &str,
    what: &str,
    v: Option<&Given<T>>,
    ground: &GroundProfile,
) {
    let cells = match v {
        Some(v) => {
            let own = if v.source.is_empty() {
                &ground.source
            } else {
                &v.source
            };
            vec![
                at.to_owned(),
                what.to_owned(),
                read(&v.value),
                v.origin.unwrap_or(ground.origin).words().to_owned(),
                own.clone(),
            ]
        }
        None => vec![
            at.to_owned(),
            what.to_owned(),
            "not given".into(),
            String::new(),
            String::new(),
        ],
    };
    table.row(cells);
}

fn ground_table(g: &GroundProfile) -> Table {
    let mut t = Table::new(
        ["Layer", "Value", "Given", "Origin", "Source"]
            .map(Column::text)
            .to_vec(),
    );
    let site = "Site";
    given_row(&mut t, site, "slope of the surface", g.slope.as_ref(), g);
    if g.slope_direction.is_some() {
        let way = g.slope_direction.as_ref();
        given_row(&mut t, site, "falls to, from the line ahead", way, g);
    }
    for (what, far) in [
        ("level downhill before it falls away", &g.level_beside),
        ("level uphill before it rises", &g.level_uphill),
    ] {
        if far.is_some() {
            given_row(&mut t, site, what, far.as_ref(), g);
        }
    }
    if let Some(s) = &g.surface {
        let lengths = [s.uphill, s.downhill].map(|l| l.map(|l| read(&l)).unwrap_or_default());
        let points: Vec<String> = (s.points.iter())
            .map(|p| format!("{}, {}", p[0], p[1]))
            .collect();
        t.row(vec![
            site.into(),
            "surface along its fall".into(),
            match points.is_empty() {
                true => format!("even, {} uphill and {} downhill", lengths[0], lengths[1]),
                false => format!("how far, how high: {}", points.join("; ")),
            },
            s.origin.unwrap_or(g.origin).words().into(),
            match s.source.as_str() {
                "" => g.source.clone(),
                own => own.to_owned(),
            },
        ]);
    }
    if let Some(r) = g.relief.as_ref().filter(|_| g.surface.is_none()) {
        t.row(vec![
            site.into(),
            "surface for the slope as a whole".into(),
            format!("the terrain, {:.0} m to each side", r.reach()),
            Origin::Map.words().into(),
            "the line's terrain".into(),
        ]);
    }
    if g.not_counted_to.is_some() {
        given_row(
            &mut t,
            site,
            "not counted on down to",
            g.not_counted_to.as_ref(),
            g,
        );
    }
    if g.dug_away_to.is_some() {
        let dug = g.dug_away_to.as_ref();
        given_row(&mut t, site, "may be dug away beside down to", dug, g);
    }
    if g.borders_within.is_some() {
        let near = g.borders_within.as_ref();
        given_row(
            &mut t,
            site,
            "borders of its layers known to within",
            near,
            g,
        );
    }
    if g.strength_left.is_some() {
        let left = g.strength_left.as_ref();
        given_row(
            &mut t,
            site,
            "share of its strength left after a slip",
            left,
            g,
        );
    }
    let water = g.water.as_ref();
    let none = water.and_then(|w| w.none_down_to.as_ref());
    if !g.boreholes.is_empty() {
        // (Said with them.)
    } else if none.is_some() {
        given_row(&mut t, site, "no groundwater found down to", none, g);
    } else {
        let depth = water.and_then(|w| w.depth.as_ref());
        given_row(&mut t, site, "groundwater at", depth, g);
    }
    for (what, v) in [
        (
            "slope of the groundwater",
            water.and_then(|w| w.slope.as_ref()),
        ),
        (
            "it falls to, from the line ahead",
            water.and_then(|w| w.slope_direction.as_ref()),
        ),
    ] {
        if v.is_some() {
            given_row(&mut t, site, what, v, g);
        }
    }
    if water.is_some_and(|w| w.floods) {
        t.row(vec![
            site.into(),
            "frequent floods".into(),
            "yes".into(),
            g.origin.words().into(),
            g.source.clone(),
        ]);
    }
    let mut top = 0.0;
    for l in &g.layers {
        let at = match l.to {
            Some(to) => {
                let s = format!("{}, {top:.2} to {:.2} m", l.name, to.si());
                top = to.si();
                s
            }
            None if !g.boreholes.is_empty() => l.name.clone(),
            None => format!("{}, from {top:.2} m", l.name),
        };
        for (what, v) in [
            ("slope of its underside", &l.slope),
            ("it falls to, from the line ahead", &l.slope_direction),
        ] {
            if v.is_some() {
                given_row(&mut t, &at, what, v.as_ref(), g);
            }
        }
        given_row(&mut t, &at, "weight per volume", l.weight.as_ref(), g);
        given_row(
            &mut t,
            &at,
            "saturated weight",
            l.weight_saturated.as_ref(),
            g,
        );
        given_row(
            &mut t,
            &at,
            "friction angle φ'",
            l.friction_angle.as_ref(),
            g,
        );
        given_row(&mut t, &at, "cohesion c'", l.cohesion.as_ref(), g);
        let cu = l.undrained_strength.as_ref();
        given_row(&mut t, &at, "undrained shear strength c_u", cu, g);
        if l.stiffness.is_some() {
            let what = "stiffness in one-dimensional compression";
            given_row(&mut t, &at, what, l.stiffness.as_ref(), g);
        }
        if l.stiffness_upper.is_some() {
            let what = "the highest stiffness to be expected, for the frame";
            given_row(&mut t, &at, what, l.stiffness_upper.as_ref(), g);
        }
        if l.poisson_ratio.is_some() {
            given_row(&mut t, &at, "Poisson's ratio", l.poisson_ratio.as_ref(), g);
        }
        let (what, modulus) = match &l.subgrade_constant {
            Some(c) => ("subgrade modulus at every depth", Some(c)),
            None => ("subgrade modulus at 2 m", l.subgrade_at_2m.as_ref()),
        };
        given_row(&mut t, &at, what, modulus, g);
        if l.bond_strength.is_some() {
            let bond = l.bond_strength.as_ref();
            given_row(&mut t, &at, "bond strength on a micropile", bond, g);
        }
    }
    t
}

/// The boreholes, one a column; none: it has none.
fn boreholes_table(g: &GroundProfile) -> Option<Table> {
    type Said<'a> = Box<dyn Fn(&Borehole) -> String + 'a>;
    if g.boreholes.is_empty() {
        return None;
    }
    let mut head = vec![Column::text("Borehole")];
    head.extend(g.boreholes.iter().map(|b| Column::text(b.name.clone())));
    let mut t = Table::new(head);
    let m = |v: Option<Length>| v.map_or("\u{2013}".into(), |v| format!("{:.2}", v.si()));
    let place = |b: &Borehole| match (b.position, b.at) {
        (Some([e, n]), _) => format!("{e:.1}, {n:.1}"),
        (_, Some([r, a])) => format!("{r:.1} right, {a:.1} ahead"),
        _ => String::new(),
    };
    let mut rows: Vec<(String, Said)> = vec![
        ("Place [m]".into(), Box::new(place)),
        (
            "Height of the surface [m]".into(),
            Box::new(|b| m(b.surface)),
        ),
    ];
    for l in &g.layers {
        let of = |b: &Borehole| {
            let there = b.layers.iter().position(|f| f.name == l.name);
            match there {
                Some(k) if k + 1 == b.layers.len() => {
                    format!("{}, not gone through", m(Some(b.layers[k].to)))
                }
                Some(k) => m(Some(b.layers[k].to)),
                None => "\u{2013}".into(),
            }
        };
        rows.push((format!("{} down to [m]", l.name), Box::new(of)));
    }
    let water = |b: &Borehole| match (b.water, b.no_water_to) {
        (Some(w), _) => m(Some(w)),
        (_, Some(d)) => format!("none down to {}", m(Some(d))),
        _ => "not given".into(),
    };
    let origin = |b: &Borehole| b.origin.unwrap_or(g.origin).words().into();
    let source = |b: &Borehole| match b.source.as_str() {
        "" => g.source.clone(),
        own => own.to_owned(),
    };
    rows.push(("Groundwater at [m]".into(), Box::new(water)));
    rows.push(("Date".into(), Box::new(|b| b.date.clone())));
    rows.push(("Origin".into(), Box::new(origin)));
    rows.push(("Source".into(), Box::new(source)));
    for (what, of) in rows {
        let mut row = vec![what];
        row.extend(g.boreholes.iter().map(of));
        t.row(row);
    }
    Some(t)
}

/// The ground under each foot, where it is not the same under all; none: it
/// is.
fn columns_table(g: &GroundProfile, under: &[Under]) -> Option<Table> {
    if under.is_empty() {
        return None;
    }
    let mut head = vec![Column::text(FOOT)];
    head.extend(
        (g.layers.iter().enumerate())
            .map(|(k, l)| Column::text(format!("{} {} [m]", k + 1, l.name))),
    );
    head.push(Column::text("Groundwater at [m]"));
    head.push(Column::text("Stands higher than given by [m]"));
    let holes = !g.boreholes.is_empty();
    if holes {
        head.push(Column::text("Taken"));
    }
    let mut t = Table::new(head);
    for u in under {
        let mut row = vec![u.foot.clone()];
        let mut top = 0.0;
        row.extend(u.to.iter().map(|to| match to {
            Some(to) if to - top < 1e-9 => "not there".into(),
            Some(to) => format!("{:.2} to {to:.2}", std::mem::replace(&mut top, *to)),
            None => format!("from {top:.2}"),
        }));
        row.resize(1 + g.layers.len(), "not counted".into());
        row.push(u.water.map_or("\u{2013}".into(), |w| format!("{w:.2}")));
        row.push(format!("{:.2}", u.higher));
        if holes {
            row.push(u.between.clone());
        }
        t.row(row);
    }
    Some(t)
}

fn stands_against(c: Option<Contact>) -> &'static str {
    match c {
        Some(Contact::CastAgainstGround) => "the ground, cast against it",
        Some(Contact::Backfilled) => "a pit filled again",
        None => "not given",
    }
}

fn foundation_table(input: &Input) -> Table {
    let f = input.foundation;
    let mut t = Table::new(vec![Column::text("Foundation"), Column::text("Given")]);
    let mut row = |what: &str, v: Option<String>| {
        if let Some(v) = v {
            t.row(vec![what.into(), v]);
        }
    };
    let text = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    row("id", Some(f.id.clone()));
    row("name", text(&f.name));
    row("source", text(&f.source));
    if let Some(e) = &f.embedded {
        row("kind", Some("pole set in the ground".into()));
        row("depth", Some(e.depth.to_string()));
        row(
            "pole's diameter in the ground",
            Some(
                e.diameter
                    .map_or("as the structure's at the ground line".into(), |d| {
                        d.to_string()
                    }),
            ),
        );
        row("hole's diameter", e.hole_diameter.map(|d| d.to_string()));
        row(
            "fill",
            e.fill.map(|f| {
                match f {
                    Fill::Excavated => "the ground dug out",
                    Fill::Gravel => "gravel",
                    Fill::Concrete => "concrete",
                }
                .to_owned()
            }),
        );
        let stiffness: Vec<String> = (e.bending_stiffness.iter())
            .map(|s| format!("{} at {}", s.value, s.at))
            .collect();
        row(
            "bending stiffness of the pole",
            Some(if stiffness.is_empty() {
                "as the structure's at the ground line".into()
            } else {
                stiffness.join(", ")
            }),
        );
    }
    if let Some(b) = &f.block {
        row("kind", Some("block".into()));
        row("length along the line", b.length.map(|d| d.to_string()));
        row("width across the line", b.width.map(|d| d.to_string()));
        row("diameter", b.diameter.map(|d| d.to_string()));
        row("depth", Some(b.depth.to_string()));
        row("above the surface", Some(b.above_ground.to_string()));
        row(
            "the sides stand against",
            Some(stands_against(b.contact).into()),
        );
        row(
            "socket",
            b.socket
                .map(|s| format!("{} deep, {} wide", s.depth, s.diameter)),
        );
    }
    if let Some(p) = f.footing.as_ref().or(f.slab.as_ref()) {
        let kind = match (&f.slab, &f.frame) {
            (None, Some(b)) if f.by_its_beams() => match b.tied() {
                TiedFeet::All => "wide beams from foot to foot, a chimney on each of the corners",
                _ => "wide beams that tie the feet two by two, a chimney on each of the corners",
            },
            (Some(_), _) => "one slab under all legs, a chimney under each",
            (None, Some(b)) if b.tied() != TiedFeet::All => {
                "footing under each leg, a pad with a chimney, tied two by two by beams"
            }
            (None, Some(_)) => {
                "footing under each leg, a pad with a chimney, tied to a frame by beams"
            }
            (None, None) => "footing under each leg: a pad with a chimney",
        };
        row("kind", Some(kind.into()));
        row("pad along the line", Some(p.length.to_string()));
        row("pad across the line", Some(p.width.to_string()));
        row("pad's height", Some(p.pad_height.to_string()));
        row("chimney, square", p.chimney_width.map(|d| d.to_string()));
        row("chimney, round", p.chimney_diameter.map(|d| d.to_string()));
        row("depth", Some(p.depth.to_string()));
        row("above the surface", Some(p.above_ground.to_string()));
        row(
            "the pad stands against",
            Some(stands_against(p.contact).into()),
        );
        row(
            "the leg is held by",
            p.held_by().map(|a| {
                match a {
                    Anchorage::Stub => "a stub in the concrete",
                    Anchorage::BasePlate => "a base plate on anchor bolts",
                }
                .to_owned()
            }),
        );
        let fill = p.fill.as_ref();
        let given = |v: String, o: Option<Origin>, f: &PitFill| {
            format!("{v} ({})", o.unwrap_or(f.origin).words())
        };
        row(
            "fill of the pit, weight",
            Some(fill.map_or("not given".into(), |f| {
                given(f.weight.value.to_string(), f.weight.origin, f)
            })),
        );
        row(
            "fill of the pit, saturated weight",
            fill.and_then(|f| {
                let v = f.weight_saturated.as_ref()?;
                Some(given(read(&v.value), v.origin, f))
            }),
        );
        row(
            "fill of the pit, friction angle φ'",
            Some(fill.map_or("not given".into(), |f| {
                let v = &f.friction_angle;
                given(read(&v.value), v.origin, f)
            })),
        );
        row(
            "source of the fill's values",
            fill.and_then(|f| text(&f.source)),
        );
        if p.pad_carries == Some(false) {
            row("ground under the pad", Some("not counted on".into()));
        }
        for (k, r) in p.piles.iter().enumerate() {
            row(&format!("micropiles, {}", r.title(k)), Some(piles(r)));
        }
    }
    if let Some(r) = &f.frame {
        row(
            "the beams tie",
            match r.tied() {
                TiedFeet::All => None,
                TiedFeet::Along => Some("the feet along the line, two by two".into()),
                TiedFeet::Across => Some("the feet across the line, two by two".into()),
            },
        );
        row(
            "beams, width and height",
            Some(format!("{} × {}", r.width, r.height)),
        );
        row("underside of the beams", Some(r.underside.to_string()));
        let on = if r.on_ground {
            "ground that carries"
        } else {
            "nothing that carries: a gap or soft fill"
        };
        row("below the beams", Some(on.into()));
        let given =
            |v: String, o: Option<Origin>| format!("{v} ({})", o.unwrap_or(r.origin).words());
        row(
            "elasticity of the beams' concrete",
            Some(
                (r.elasticity.as_ref())
                    .map_or("not given".into(), |v| given(read(&v.value), v.origin)),
            ),
        );
        row(
            "share of their stiffness left once cracked",
            Some(
                (r.cracked_share.as_ref())
                    .map_or("not given".into(), |v| given(v.value.to_string(), v.origin)),
            ),
        );
        row("source of the frame's values", text(&r.source));
    }
    if let Some(c) = &f.concrete {
        row("density of the concrete", c.density.map(|d| d.to_string()));
        row("class of the concrete", text(&c.class));
    }
    t
}

/// The entries of the library the foundation names.
fn parts_table(taken: &[Taken]) -> Option<Table> {
    let mut t = Table::new(
        [
            "For",
            "Entry",
            "Values taken",
            "Not taken",
            "Origin",
            "Source",
        ]
        .map(Column::text)
        .to_vec(),
    );
    for e in taken {
        let mut name = format!("{} {}", e.list.words(), e.id);
        if !e.name.is_empty() {
            name += &format!(", {}", e.name);
        }
        t.row(vec![
            e.place(),
            format!("{name} ({})", e.file),
            e.values_in_words(),
            e.otherwise().join("; "),
            e.origin.map_or("", |o| o.words()).to_owned(),
            e.source.clone(),
        ]);
    }
    (!taken.is_empty()).then_some(t)
}

/// A row of micropiles in words.
fn piles(r: &PileRow) -> String {
    let mut out = vec![
        format!(
            "{} at {} (across, along the line, under the leg ahead on the right)",
            r.at.len(),
            (r.at.iter())
                .map(|p| format!("{}, {}", read(&p[0]), read(&p[1])))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        match r.towards {
            Some(t) => format!(
                "raked {} towards {} from the line ahead",
                read(&r.rake),
                read(&t)
            ),
            None => "upright".into(),
        },
        format!(
            "{} long, the lowest {} bonded, hole {}",
            read(&r.length),
            read(&r.bond_length),
            read(&r.diameter)
        ),
        match (r.bar_diameter, r.bar_area) {
            (Some(d), _) => format!("bar {}", read(&d)),
            (_, a) => format!("bar {}", a.map_or(String::new(), |a| read(&a))),
        },
    ];
    let mut say = |what: &str, v: Option<String>| out.extend(v.map(|v| format!("{what} {v}")));
    say("its yield strength", r.bar_yield.map(|v| read(&v)));
    say("its tensile strength", r.bar_tensile.map(|v| read(&v)));
    for l in &r.stated_load {
        let loads = [("pulled", l.pull), ("pushed", l.push)];
        let loads: Vec<String> = (loads.iter())
            .filter_map(|(way, v)| Some(format!("{} {way}", read(&(*v)?))))
            .collect();
        let of: Vec<&str> = [l.condition.as_str(), l.source.as_str()]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect();
        let of = if of.is_empty() {
            String::new()
        } else {
            format!(" ({})", of.join(", "))
        };
        // (For comparison: which of them counts is a design code's to say.)
        say(
            &format!("stated {} load", l.what.word()),
            Some(format!("{}{of}", loads.join(", "))),
        );
    }
    say(
        "casing",
        r.casing.map(|c| {
            format!(
                "{} × {}, {} long, yield strength {}",
                read(&c.diameter),
                read(&c.wall),
                read(&c.length),
                read(&c.yields_at)
            )
        }),
    );
    say("elasticity of the steel", r.elasticity.map(|v| read(&v)));
    say("strength of the grout", r.grout_strength.map(|v| read(&v)));
    say(
        "elasticity of the grout",
        r.grout_elasticity.map(|v| read(&v)),
    );
    if let Some(t) = &r.tested {
        let held: Vec<String> = [
            t.pull.map(|v| format!("held {} pulled", read(&v))),
            t.push.map(|v| format!("held {} pushed", read(&v))),
            t.stiffness.map(|v| format!("stiffness {}", read(&v))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let source = if t.source.is_empty() {
            String::new()
        } else {
            format!(", {}", t.source)
        };
        out.push(format!(
            "load test: {} ({}{source})",
            held.join(", "),
            t.origin.words()
        ));
    }
    out.join("; ")
}

/// Which load cases a report has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LoadCases {
    /// All of them.
    #[default]
    All,
    /// Of each method the one that governs, and each one where the demand is
    /// above the limit or the method has no answer; of a method that compares
    /// with nothing, those with the largest and the smallest of each value.
    Governing,
}

impl LoadCases {
    /// Whether the report has case `k` of `m`.
    pub(crate) fn has(self, m: &MethodResult, k: usize) -> bool {
        let c = &m.cases[k];
        self == Self::All
            || m.governing == Some(k)
            || c.no_resistance
            || c.open.is_some()
            || c.ratio.is_some_and(|r| r > 1.0)
            || m.cases.iter().all(|c| c.ratio.is_none()) && utmost(m, k)
    }

    /// The load cases it has of any of `methods`, by their place in the loads.
    fn of<'a>(self, methods: impl Iterator<Item = &'a MethodResult>) -> BTreeSet<usize> {
        methods
            .flat_map(|m| {
                let all = (0..m.cases.len()).filter(move |k| self.has(m, *k));
                all.map(move |k| m.cases[k].case)
            })
            .collect()
    }
}

/// The part of a value by which two are no different ones: a depth found step
/// by step comes out some 1e-8 apart for loads that differ in size only. No
/// report shows as many digits.
const ALIKE: f64 = 1e-6;

/// Whether a value of case `k` of `m` is the largest or the smallest of all its
/// cases; of several alike the first. Alike is what differs by less than
/// [`ALIKE`]: a value every case shares names one case, not two at random.
fn utmost(m: &MethodResult, k: usize) -> bool {
    m.cases[k].values.iter().any(|v| {
        let of = |c: &CaseResult| {
            let mut all = c.values.iter();
            let same = all.find(|o| (&o.symbol, &o.name) == (&v.symbol, &v.name));
            same.map(|o| o.value)
        };
        let first = |sign: f64| {
            let all = || (m.cases.iter().enumerate()).filter_map(|(j, c)| Some((j, sign * of(c)?)));
            let most = all().map(|(_, o)| o).fold(f64::NEG_INFINITY, f64::max);
            all()
                .find(|(_, o)| *o >= most - ALIKE * most.abs())
                .map(|(j, _)| j)
        };
        first(1.0) == Some(k) || first(-1.0) == Some(k)
    })
}

fn loads_table(input: &Input, r: &Results, has: impl Fn(usize) -> bool) -> Table {
    let mut t = Table::new(vec![
        Column::text("Load case"),
        Column::text(FOOT),
        Column::text("Clause"),
        Column::num("Fx (kN)"),
        Column::num("Fy (kN)"),
        Column::num("Fz (kN)"),
        Column::num("Mx (kN·m)"),
        Column::num("My (kN·m)"),
        Column::num("Mz (kN·m)"),
        Column::text("Complete"),
    ]);
    for (_, c) in (input.loads.cases.iter().enumerate()).filter(|(k, _)| has(*k)) {
        for (f, foot) in c.feet.iter().zip(&input.loads.feet) {
            let mut cells = vec![c.title(), foot.id.clone(), c.clause.clone()];
            cells.extend(
                f.force
                    .iter()
                    .chain(&f.moment)
                    .map(|v| format!("{:.2}", v / 1e3)),
            );
            cells.push(match c.incomplete.len() {
                0 => "yes".into(),
                1 => format!("NO: {}", c.incomplete[0]),
                n => format!("NO: {n} missing, below"),
            });
            t.row(cells);
        }
    }
    // The ground's own, apart from the structure's.
    for p in &r.from_uphill {
        let mut cells = vec![
            "every one: the ground uphill, beside them".into(),
            p.foot.clone(),
            String::new(),
        ];
        cells.extend(match p.way {
            Some(_) => {
                let l = p.load(&FootLoad::default(), 1.0);
                (l.force.iter())
                    .chain(&l.moment)
                    .map(|v| format!("{:.2}", v / 1e3))
                    .collect()
            }
            None => vec![format!("{:.2} as the case pushes", p.force / 1e3); 1]
                .into_iter()
                .chain(std::iter::repeat_n("–".into(), 5))
                .collect::<Vec<String>>(),
        });
        cells.push("yes".into());
        t.row(cells);
    }
    t
}

/// "name symbol = value" of each.
pub(crate) fn values(v: &[Value]) -> String {
    v.iter()
        .map(|v| {
            if v.symbol.is_empty() {
                format!("{} {}", v.name, shown(v))
            } else {
                format!("{} {} = {}", v.name, v.symbol, shown(v))
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Over the loads that are missing.
const MISSING: &str = "Loads that are missing";

/// The loads missing in the load cases, those with the same ones together.
fn missing_loads(doc: &mut Document, input: &Input) {
    let mut by: Vec<(&[String], Vec<String>)> = Vec::new();
    for c in input
        .loads
        .cases
        .iter()
        .filter(|c| !c.incomplete.is_empty())
    {
        match by.iter_mut().find(|(all, _)| *all == c.incomplete) {
            Some((_, cases)) => cases.push(c.title()),
            None => by.push((&c.incomplete, vec![c.title()])),
        }
    }
    if by.is_empty() {
        return;
    }
    doc.h2(MISSING);
    for (all, cases) in by {
        doc.para(format!(
            "NOT ON THE SAFE SIDE: the forces are too low by them; safe once each has its value. \
             In {}: {}.",
            cases.join("; "),
            all.join("; ")
        ));
    }
}

fn method(doc: &mut Document, m: &MethodResult, which: LoadCases, places: &Places) {
    doc.h3(m.title);
    doc.note(format!("Source: {}.", m.source));
    if !m.missing.is_empty() {
        doc.para(format!("Not calculated: {}.", m.missing.join("; ")));
        return;
    }
    if !m.inputs.is_empty() {
        doc.para(format!("Values taken: {}.", values(&m.inputs)));
    }
    let mut t = Table::new(vec![
        Column::text("Load case"),
        Column::num("Demand H (kN)"),
        Column::num("M (kN·m)"),
        Column::num("Push down (kN)"),
        Column::num("Limit H (kN)"),
        Column::num("M (kN·m)"),
        Column::num("Demand / limit"),
        Column::text("Values between"),
    ]);
    for (k, c) in (m.cases.iter().enumerate()).filter(|(k, _)| which.has(m, *k)) {
        let kn = |v: f64| format!("{:.2}", v / 1e3);
        let limit = c.resistance.map_or(["–".into(), "–".into()], |r| r.map(kn));
        let [h, moment] = limit;
        let mut title = c.title.clone();
        if m.governing == Some(k) {
            title += " (governs)";
        }
        t.row(vec![
            title,
            kn(c.demand.horizontal),
            kn(c.demand.moment),
            kn(c.demand.vertical),
            h,
            moment,
            ratio(c),
            values(&c.values),
        ]);
    }
    doc.table(t);
    if let Some(c) = m.governing.map(|k| &m.cases[k])
        && !c.profile.is_empty()
    {
        profile(doc, c);
    }
    if let Some(c) = m.governing.map(|k| &m.cases[k])
        && !c.beams.is_empty()
    {
        frame(doc, c, places);
    }
    if let Some(over) = m.governing.and_then(|k| m.cases[k].over.as_ref()) {
        doc.figure(
            over_plan(over, places),
            "The largest bending moments of the slab at every place of it under the case named \
             governing, whichever state of the ground they are from, seen from above; the line runs \
             up the page, the chimneys are grey. The circle marks the largest of each. They are for \
             seeing where bars are needed: nothing here says that fewer do elsewhere.",
        );
    }
    // (Of the load cases left out too: each thing once, with the first one it
    // is said of.)
    let mut once: BTreeMap<&str, usize> = BTreeMap::new();
    if which == LoadCases::Governing {
        for n in (m.cases.iter()).flat_map(|c| c.open.iter().chain(&c.notes)) {
            *once.entry(n).or_default() += 1;
        }
    }
    let mut said: BTreeSet<&str> = BTreeSet::new();
    let notes: Vec<String> = m
        .cases
        .iter()
        .flat_map(|c| {
            // (Loads missing on every member: the first here, all of them once
            // for all methods.)
            let lacks = |n: &&String| n.starts_with(NOT_COMPLETE);
            let more = c.notes.iter().filter(lacks).count().saturating_sub(1);
            let others = c.notes.iter().filter(move |n| !lacks(n));
            let first = c.notes.iter().find(lacks);
            let mut out = Vec::new();
            for n in c.open.iter().chain(first).chain(others) {
                if which == LoadCases::Governing && !said.insert(n) {
                    continue;
                }
                let and = match more {
                    k if k > 0 && lacks(&n) => {
                        format!(" (and {k} more missing in it: \"{MISSING}\")")
                    }
                    _ => String::new(),
                };
                let title = match once.get(n.as_str()) {
                    Some(2) => format!("{} and 1 more load case", c.title),
                    Some(k) if *k > 2 => format!("{} and {} more load cases", c.title, k - 1),
                    _ => c.title.clone(),
                };
                out.push(match n.strip_prefix("NOT ON THE SAFE SIDE: ") {
                    Some(rest) => format!("NOT ON THE SAFE SIDE: {title}: {rest}{and}"),
                    None => format!("{title}: {n}"),
                });
            }
            out
        })
        .collect();
    if !notes.is_empty() {
        doc.list(notes);
    }
    assumed(doc, m);
}

/// What a method assumes.
pub(crate) fn assumed(doc: &mut Document, m: &MethodResult) {
    doc.para("What it assumes:");
    let said = |side: Side| match side {
        Side::Safe => " (safe side)",
        _ => "",
    };
    doc.list(
        m.assumptions
            .iter()
            .map(|a| format!("{}{}", a.text, said(a.side)))
            .collect(),
    );
}

/// A pole's values by depth for a report, each as its size with the sign
/// of the way the head goes: shift (mm), rotation (mrad), moment (kN·m),
/// horizontal force (kN), pressure and the most the ground carries (kPa).
fn by_depth(c: &CaseResult) -> Vec<(f64, [f64; 5], Option<f64>)> {
    let head = c.profile[0].shift;
    let signed = |v: [f64; 2], way: [f64; 2]| {
        let along = v[0] * way[0] + v[1] * way[1];
        v[0].hypot(v[1])
            .copysign(if along < 0.0 { -1.0 } else { 1.0 })
    };
    // (About x and y: a head going to (x, y) turns about (−y, x).)
    let turned = [-head[1], head[0]];
    (c.profile.iter())
        .map(|s| {
            let values = [
                signed(s.shift, head) * 1e3,
                signed(s.rotation, turned) * 1e3,
                signed(s.moment, turned) / 1e3,
                signed(s.shear, head) / 1e3,
                s.pressure / 1e3,
            ];
            (s.depth, values, s.carried.map(|p| p / 1e3))
        })
        .collect()
}

/// The pole by depth under one case: drawn, and as a table; its stiffness.
fn profile(doc: &mut Document, c: &CaseResult) {
    let rows = by_depth(c);
    doc.figure(
        curves(&rows),
        "The pole in the ground under the case named governing: shift, bending moment, \
         horizontal force in it, and the pressure on the ground (dashed: the most it carries).",
    );
    let mut t = Table::new(vec![
        Column::num("Depth below the surface (m)"),
        Column::num("Shift (mm)"),
        Column::num("Rotation (mrad)"),
        Column::num("Moment (kN·m)"),
        Column::num("Horizontal force (kN)"),
        Column::num("Pressure on the ground (kPa)"),
        Column::num("Most the ground carries (kPa)"),
    ]);
    // (Every second depth: the drawing and the results have them all.)
    for (depth, values, carried) in rows.iter().step_by(2) {
        let mut cells = vec![format!("{depth:.2}")];
        // ("-0.00" is 0.)
        cells.extend(values.map(|v| format!("{:.2}", (v * 100.0).round() / 100.0 + 0.0)));
        cells.push(carried.map_or("–".into(), |p| format!("{p:.1}")));
        t.row(cells);
    }
    doc.table(t);
    if let Some(h) = &c.head {
        doc.para(format!(
            "Stiffness at the surface under this load case (push down {:.1} kN), for a structure \
             standing on it: force = {:.4e} N/m × shift {:+.4e} N × rotation; moment = {:.4e} N × \
             shift {:+.4e} N·m × rotation (the moment and the rotation positive where they tip \
             the pole the way the force pushes).",
            h.down / 1e3,
            h.stiffness.force_per_shift,
            h.stiffness.force_per_lean,
            h.stiffness.force_per_lean,
            h.stiffness.moment_per_lean,
        ));
    }
}

/// The beams of a frame under one case: their moments drawn, and by place.
fn frame(doc: &mut Document, c: &CaseResult, places: &Places) {
    doc.figure(
        around(&c.beams, places),
        "Bending moments of the frame's beams under the case named governing, on the side that is \
         stretched (kN·m): the four beams one after the other round the frame, between their \
         footings (grey).",
    );
    let mut t = Table::new(vec![
        Column::text(BEAM),
        Column::num("Axial force, pulled above 0 (kN)"),
        Column::num("Twisting moment (kN·m)"),
        Column::num("Level shear force (kN)"),
        Column::num("Place from the first footing (m)"),
        Column::num("Bending moment, underside stretched above 0 (kN·m)"),
        Column::num("Shear force (kN)"),
        Column::num("Level bending moment (kN·m)"),
        Column::num("Pressure of the ground per metre (kN/m)"),
    ]);
    // ("-0.00" is 0.)
    let kn = |v: f64| format!("{:.2}", (v / 10.0).round() / 100.0 + 0.0);
    for b in &c.beams {
        for (k, s) in b.stations.iter().enumerate() {
            let once = |text: String| if k == 0 { text } else { String::new() };
            t.row(vec![
                once(b.feet.join("–")),
                once(kn(b.axial)),
                once(kn(b.twist)),
                once(kn(b.level_shear)),
                format!("{:.2}", s.at),
                kn(s.moment),
                kn(s.shear),
                kn(s.level),
                kn(s.presses),
            ]);
        }
    }
    doc.table(t);
}

/// The moments of a frame's beams, the frame laid out in one line.
fn around(beams: &[BeamForces], places: &Places) -> String {
    const WIDE: f64 = 170.0;
    const PAD: f64 = 18.0;
    const HIGH: f64 = 90.0;
    const AXIS: f64 = 118.0;
    let most = (beams.iter().flat_map(|b| &b.stations))
        .map(|s| s.moment.abs())
        .fold(1e-9, f64::max);
    let mut out = "<svg viewBox=\"0 0 850 246\" width=\"100%\" style=\"max-width:850px\" \
                   font-family=\"sans-serif\" font-size=\"11\">"
        .to_owned();
    // Round the frame: the third and the fourth beam run back.
    for (k, b) in beams.iter().enumerate() {
        let back = k >= 2;
        #[allow(clippy::cast_precision_loss)]
        let left = 40.0 + k as f64 * (WIDE + PAD);
        let x = |at: f64| {
            let share = at / b.length.max(1e-9);
            left + PAD + (if back { 1.0 - share } else { share }) * WIDE
        };
        // (On the side that is stretched: below the axis for an underside.)
        let y = |m: f64| AXIS + m / most * HIGH;
        let mut points: Vec<(f64, f64)> = (b.stations.iter())
            .map(|s| (x(s.at), y(s.moment)))
            .collect();
        points.insert(0, (x(0.0), AXIS));
        points.push((x(b.length), AXIS));
        let points: Vec<String> = (points.iter())
            .map(|(x, y)| format!("{x:.1},{y:.1}"))
            .collect();
        out += &format!(
            "<polygon points=\"{}\" fill=\"#1f5fa8\" fill-opacity=\"0.18\" stroke=\"#1f5fa8\" \
             stroke-width=\"1.5\"/>",
            points.join(" ")
        );
        out += &format!(
            "<line x1=\"{:.1}\" y1=\"{AXIS}\" x2=\"{:.1}\" y2=\"{AXIS}\" stroke=\"#333\" \
             stroke-width=\"2\"/>",
            left + PAD,
            left + PAD + WIDE
        );
        let feet = if back { [1, 0] } else { [0, 1] };
        for (at, foot) in [(left, feet[0]), (left + PAD + WIDE, feet[1])] {
            out += &format!(
                "<rect x=\"{at:.1}\" y=\"{:.1}\" width=\"{PAD}\" height=\"12\" fill=\"#bbb\"/>",
                AXIS - 6.0
            );
            if at == left || k == 3 {
                // (Its id, and where it stands below.)
                let id = &b.feet[foot];
                let place = places.of_foot(id).unwrap_or_default();
                for (y, text) in [(228, id.as_str()), (242, place)] {
                    out += &format!(
                        "<text x=\"{:.1}\" y=\"{y}\" text-anchor=\"middle\">{}</text>",
                        at + PAD / 2.0,
                        escaped(text)
                    );
                }
            }
        }
        for s in [b.stations.first(), b.stations.last()]
            .into_iter()
            .flatten()
        {
            let below = s.moment > 0.0;
            let inside = (s.at > 0.0) == back;
            out += &format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{}\">{:.0}</text>",
                x(s.at) + if inside { 2.0 } else { -2.0 },
                y(s.moment) + if below { 11.0 } else { -4.0 },
                if inside { "start" } else { "end" },
                s.moment.abs() / 1e3
            );
        }
    }
    out + "</svg>"
}

/// A slab's moments over its plan: what stretches its underside across and
/// along the line, and its top the same, in fifths of the largest of all.
fn over_plan(over: &OverPlan, places: &Places) -> String {
    const WIDE: f64 = 196.0;
    const TOP: f64 = 36.0;
    // One colour, light to dark; the lightest is nearly none.
    const BANDS: [&str; 5] = ["#edf3fa", "#c3d8ee", "#8db5dd", "#4a86c0", "#1a4f87"];
    const NAMES: [&str; 4] = [
        "m+x: underside, across",
        "m+y: underside, along",
        "m−x: top, across",
        "m−y: top, along",
    ];
    let [xs, ys] = &over.lines;
    let ends = |l: &[f64]| [l[0], l[l.len() - 1]];
    let ([left, right], [behind, ahead]) = (ends(xs), ends(ys));
    let scale = WIDE / (right - left).max(ahead - behind);
    let high = (ahead - behind) * scale;
    let largest = (over.moments.iter().flatten().flatten()).fold(0.0_f64, |a, v| a.max(*v));
    if largest <= 0.0 {
        return String::new();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let band = |v: f64| ((v / largest * 5.0) as usize).min(4);
    let mut out = format!(
        "<svg viewBox=\"0 0 850 {:.0}\" width=\"100%\" style=\"max-width:850px\" \
         font-family=\"sans-serif\" font-size=\"11\">",
        TOP + high + 44.0
    );
    let rows = ys.len() - 1;
    for (k, of) in over.moments.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let from = 4.0 + k as f64 * (WIDE + 18.0);
        let x = |v: f64| from + (v - left) * scale;
        let y = |v: f64| TOP + (ahead - v) * scale;
        out += &format!("<text x=\"{from:.1}\" y=\"12\">{}</text>", NAMES[k]);
        let mut most: Option<(f64, [f64; 2])> = None;
        let of = |i: usize, j: usize| of.get(i * rows + j).copied().flatten();
        for j in 0..rows {
            // (Neighbours of one colour are drawn as one.)
            let mut i = 0;
            while i + 1 < xs.len() {
                let first = i;
                let colour = of(i, j).map(band);
                while i + 1 < xs.len() && of(i, j).map(band) == colour {
                    if let Some(v) = of(i, j).filter(|v| most.is_none_or(|m| *v > m.0)) {
                        let middle = |l: &[f64], k: usize| f64::midpoint(l[k], l[k + 1]);
                        most = Some((v, [middle(xs, i), middle(ys, j)]));
                    }
                    i += 1;
                }
                let Some(colour) = colour else { continue };
                // (A hair wider, for no gaps between them.)
                out += &format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{}\"/>",
                    x(xs[first]),
                    y(ys[j + 1]),
                    (xs[i] - xs[first]) * scale + 0.2,
                    (ys[j + 1] - ys[j]) * scale + 0.2,
                    BANDS[colour]
                );
            }
        }
        out += &format!(
            "<rect x=\"{from:.1}\" y=\"{TOP}\" width=\"{:.1}\" height=\"{high:.1}\" fill=\"none\" \
             stroke=\"#333\"/>",
            (right - left) * scale
        );
        for (id, at, half) in &over.chimneys {
            out += &format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#bbb\" \
                 stroke=\"#333\"/>",
                x(at[0] - half),
                y(at[1] + half),
                2.0 * half * scale,
                2.0 * half * scale
            );
            // (Named once, where they stand in the first.)
            if k == 0 {
                let place = places
                    .of_foot(id)
                    .map(|p| format!("<title>{}</title>", escaped(p)));
                out += &format!(
                    "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}{}</text>",
                    x(at[0]),
                    y(at[1]) + 4.0,
                    escaped(id),
                    place.unwrap_or_default()
                );
            }
        }
        if let Some((v, at)) = most.filter(|m| m.0 > 0.0) {
            out += &format!(
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\" fill=\"none\" stroke=\"#d1495b\" \
                 stroke-width=\"2\"/><text x=\"{from:.1}\" y=\"27\" fill=\"#666\">up to {:.1} \
                 kN·m/m</text>",
                x(at[0]),
                y(at[1]),
                v / 1e3
            );
        }
    }
    for (k, colour) in BANDS.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let (from, k) = (4.0 + k as f64 * 128.0, k as f64);
        let y = TOP + high + 18.0;
        out += &format!(
            "<rect x=\"{from:.1}\" y=\"{y:.1}\" width=\"14\" height=\"12\" fill=\"{colour}\" \
             stroke=\"#999\"/><text x=\"{:.1}\" y=\"{:.1}\">{:.0} to {:.0} kN·m/m</text>",
            from + 19.0,
            y + 10.0,
            k / 5.0 * largest / 1e3,
            (k + 1.0) / 5.0 * largest / 1e3
        );
    }
    out + "</svg>"
}

/// A foot's name inside a drawing.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// Which loads each part of a foundation with a frame is held against.
const LOADS_OF_A_FRAME: [&str; 4] = [
    "The loads of the legs, as the structure gives them, all four of a load case together: the \
     calculation of the frame and the forces in its beams; the structure as a whole, tipping over \
     its feet (what the beams carry from one footing to another cancels there).",
    "Each footing's share, what the frame leaves it: pulled up, the ground under the pad, sliding, \
     tipping over of the single footing. Their \"Demand\" is that share, taken at the surface.",
    "The movements of the frame calculated as one: settlement, rise and tilt of each footing, and \
     the tilt of the structure on them.",
    "The load of its own leg: the chimney and how the leg is held in it, which are not calculated \
     here.",
];

/// Four drawings side by side over the same depth.
fn curves(rows: &[(f64, [f64; 5], Option<f64>)]) -> String {
    const WIDE: f64 = 170.0;
    const HIGH: f64 = 260.0;
    const TOP: f64 = 34.0;
    let deepest = rows.last().map_or(1.0, |r| r.0).max(1e-9);
    let y = |depth: f64| TOP + depth / deepest * HIGH;
    let mut out = format!(
        "<svg viewBox=\"0 0 {:.0} {:.0}\" width=\"100%\" style=\"max-width:760px\" \
         font-family=\"sans-serif\" font-size=\"11\">",
        4.0 * WIDE + 40.0,
        TOP + HIGH + 24.0
    );
    let line = |x: &dyn Fn(f64) -> f64, points: Vec<(f64, f64)>, style: &str| {
        let at: Vec<String> = (points.iter())
            .map(|(v, depth)| format!("{:.1},{:.1}", x(*v), y(*depth)))
            .collect();
        format!(
            "<polyline points=\"{}\" fill=\"none\" {style}/>",
            at.join(" ")
        )
    };
    for (k, (name, of)) in [
        ("Shift (mm)", 0),
        ("Moment (kN·m)", 2),
        ("Horizontal force (kN)", 3),
        ("Pressure (kPa)", 4),
    ]
    .into_iter()
    .enumerate()
    {
        #[allow(clippy::cast_precision_loss)]
        let left = 40.0 + k as f64 * WIDE;
        let values: Vec<(f64, f64)> = rows.iter().map(|r| (r.1[of], r.0)).collect();
        // (What the ground carries is drawn as far as the pressure's scale.)
        let low = values.iter().fold(0.0_f64, |a, v| a.min(v.0));
        let high = values.iter().fold(0.0_f64, |a, v| a.max(v.0));
        let span = (high - low).max(1e-9);
        let x = |v: f64| left + (v - low) / span * (WIDE - 24.0);
        out += &format!(
            "<text x=\"{left:.1}\" y=\"12\">{name}</text>\
             <text x=\"{left:.1}\" y=\"26\" fill=\"#666\">{low:.1} to {high:.1}</text>"
        );
        out += &line(
            &x,
            vec![(0.0, 0.0), (0.0, deepest)],
            "stroke=\"#999\" stroke-width=\"1\"",
        );
        out += &line(&x, values, "stroke=\"#1f5fa8\" stroke-width=\"2\"");
        if of == 4 {
            let carried = (rows.iter())
                .map_while(|r| r.2.filter(|p| *p <= high).map(|p| (p, r.0)))
                .collect();
            out += &line(
                &x,
                carried,
                "stroke=\"#555\" stroke-width=\"1.5\" stroke-dasharray=\"5 3\"",
            );
        }
    }
    for (depth, _, _) in [rows.first(), rows.last()].into_iter().flatten() {
        out += &format!(
            "<text x=\"2\" y=\"{:.1}\">{depth:.2} m</text>",
            y(*depth) + 4.0
        );
    }
    out + "</svg>"
}

/// One line per method for the summary.
pub fn summary(r: &Results) -> Vec<String> {
    let mut out = Vec::new();
    let several = r.feet.len() > 1;
    // What is said of several feet, once, with where.
    let mut said: Vec<(String, Vec<String>)> = Vec::new();
    let mut say = |foot: &str, case: &str, text: &str| {
        let place = if several {
            format!("foot {foot}, {case}")
        } else {
            case.to_owned()
        };
        match said.iter_mut().find(|(t, _)| t == text) {
            Some((_, places)) => places.push(place),
            None => said.push((text.to_owned(), vec![place])),
        }
    };
    for f in &r.feet {
        let at = if several {
            format!("foot {}: ", f.foot)
        } else {
            String::new()
        };
        for m in &f.methods {
            let what = match m.kind {
                Kind::Failure => "failure",
                Kind::Comparison => "for comparison",
                Kind::Rotation => "rotation",
                Kind::Forces => "forces",
            };
            let Some(c) = m.governing.map(|k| &m.cases[k]) else {
                out.push(format!(
                    "{at}{} ({what}): not calculated: {}",
                    m.title,
                    m.missing.join("; ")
                ));
                continue;
            };
            let mut line = format!("{at}{} ({what}): {}: ", m.title, c.title);
            let tan = (m.kind == Kind::Rotation)
                .then(|| c.value("tan α"))
                .flatten();
            if let Some(tan) = tan {
                line += &format!("tan α = {tan:.5} ({:.2}°), ", tan.atan().to_degrees());
            }
            line += &match (m.kind, tan) {
                (Kind::Rotation, Some(_)) if c.ratio.is_none() && !c.no_resistance => {
                    "no largest rotation given".to_owned()
                }
                (Kind::Rotation, None) => format!("no rotation found, {}", ratio(c)),
                _ => format!("demand / limit {}", ratio(c)),
            };
            out.push(line);
            // What makes these numbers too small belongs beside them.
            for n in c.notes.iter().filter(|n| n.starts_with(UNSAFE)) {
                let n = format!("{at}{}: {n}", m.title);
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        if let Some((m, c)) = f.governing {
            let (m, c) = (&f.methods[m], &f.methods[m].cases[c]);
            out.push(format!(
                "{at}governs: {}, {}, demand / resistance {}",
                m.title,
                c.title,
                with_open(f, c)
            ));
            out.extend(disagree(f).map(|d| format!("{at}{d}")));
            // A ratio above 1 there does not mean what it does elsewhere.
            if c.notes.iter().any(|n| n == PULLS) {
                say(&f.foot, &c.title, PULLS);
            }
        } else if !f.methods.is_empty() {
            // (Only what is inside the concrete was asked for.)
            out.push(format!("{at}no failure method could be calculated"));
        }
        // What no method answers is not hidden by the one that governs.
        for (k, c) in f.methods.iter().flat_map(|m| &m.cases).enumerate() {
            if let Some(why) = &c.open
                && !(f.methods.iter().flat_map(|m| &m.cases).take(k))
                    .any(|b| b.open.as_ref() == Some(why))
            {
                say(&f.foot, &c.title, why);
            }
        }
    }
    out.extend((said.iter()).map(|(text, places)| format!("{}: {text}", places.join("; "))));
    out.extend(hardly_presses(r));
    if let Some(m) = &r.whole {
        out.push(match m.governing.map(|k| &m.cases[k]) {
            Some(c) => format!("{}: {}: demand / limit {}", m.title, c.title, ratio(c)),
            None => format!("{}: not calculated: {}", m.title, m.missing.join("; ")),
        });
    }
    if let Some(m) = &r.movement {
        out.extend(leans(r, m));
    }
    for m in &r.frame {
        if m.id.starts_with(sections::BEAM) || (m.id.starts_with(slab::OF) && m.id != slab::ID) {
            out.push(hold::report::line(m));
            continue;
        }
        out.push(match m.governing.map(|k| &m.cases[k]) {
            Some(c) if m.kind == Kind::Forces => {
                let of = |symbol: &str| (c.values.iter()).find(|v| v.symbol == symbol);
                let said = match m.id == slab::ID {
                    true => ["m+x", "m+y", "m−x", "m−y", "q"],
                    false => ["M+", "M−", "V", "N+", "N−"],
                };
                let said = said.into_iter().filter_map(of);
                let said: Vec<String> = said.map(|v| format!("{} {}", v.name, shown(v))).collect();
                let none = c.open.as_ref().map(|w| format!("no answer: {w}"));
                let said = none.unwrap_or_else(|| said.join("; "));
                format!("{}: {}: {said}", m.title, c.title)
            }
            Some(c) => format!("{}: {}: demand / limit {}", m.title, c.title, ratio(c)),
            None => format!("{}: not calculated: {}", m.title, m.missing.join("; ")),
        });
    }
    out.extend(hold::report::summary(&r.inside));
    out
}

/// How the structure `m` leans, and how far its feet settle and rise, each
/// at its most.
fn leans(r: &Results, m: &MethodResult) -> Vec<String> {
    if !m.missing.is_empty() {
        let missing = m.missing.join("; ");
        return vec![format!("{}: not calculated: {missing}", m.title)];
    }
    let mut out = Vec::new();
    let most = |of: &dyn Fn(&CaseResult) -> Option<f64>| {
        (m.cases.iter())
            .filter_map(|c| Some((of(c)?, &c.title)))
            .reduce(|a, b| if b.0 > a.0 { b } else { a })
    };
    if let Some((tan, case)) = most(&CaseResult::tilt) {
        let degrees = tan.atan().to_degrees();
        out.push(format!(
            "{}: {case}: tan ω = {tan:.5} ({degrees:.2}°)",
            m.title
        ));
    }
    if let Some((d, case)) = most(&|c| c.value("Δs")) {
        let mm = 1e3 * d;
        out.push(format!(
            "largest difference between two feet: {mm:.1} mm, {case}"
        ));
    }
    let feet = || {
        (r.feet.iter()).flat_map(|f| {
            let cases = (f.methods.iter())
                .filter(|m| m.id == movement::FOOTING)
                .flat_map(|m| &m.cases);
            cases.filter_map(move |c| Some((c.value("s")?, &f.foot, &c.title)))
        })
    };
    for (does, sign) in [("settles", 1.0), ("rises", -1.0)] {
        let most = feet().reduce(|a, b| if sign * b.0 > sign * a.0 { b } else { a });
        if let Some((s, foot, case)) = most.filter(|m| sign * m.0 > 0.0) {
            let mm = 1e3 * s.abs();
            out.push(format!("foot {foot} {does} by {mm:.1} mm, {case}"));
        }
    }
    // What has no answer is not hidden by what has one.
    let open = |c: &&CaseResult| c.open.is_some();
    if let Some(c) = m.cases.iter().find(open) {
        let why = c.open.as_deref().unwrap_or_default();
        out.push(format!("{}: {}: no answer: {why}", m.title, c.title));
    }
    out
}

/// The ratio of `c`, the case that governs the foot, and the failure methods
/// without an answer for it: they are not hidden by the one that has.
pub fn with_open(f: &FootResult, c: &CaseResult) -> String {
    match f.open_beside(c.case).as_slice() {
        [] => ratio(c),
        open => format!("{}; no answer: {}", ratio(c), open.join(", ")),
    }
}

/// The feet whose ratio is above 1 because their leg's pull leaves little to
/// press on the base ([`HARDLY`]), with why and what helps; none: there are
/// none.
pub fn hardly_presses(r: &Results) -> Option<String> {
    let several = r.feet.len() > 1;
    let mut feet = Vec::new();
    for f in &r.feet {
        let all = (f.methods.iter()).flat_map(|m| m.cases.iter().map(move |c| (m, c)));
        let of: Vec<_> = all
            .filter(|(_, c)| c.notes.iter().any(|n| n == HARDLY))
            .collect();
        let worst = (of.iter()).max_by(|a, b| {
            let [a, b] = [a, b].map(|(_, c)| c.ratio.unwrap_or(0.0));
            a.total_cmp(&b)
        });
        let Some((_, worst)) = worst else { continue };
        let here = of.iter().filter(|(_, c)| c.case == worst.case);
        let ratios: Vec<String> = here
            .map(|(m, c)| format!("{} {}", m.title, ratio(c)))
            .collect();
        let mut said = format!("\"{}\": {}", worst.title, ratios.join(", "));
        if let Some(down) = worst.value("N") {
            said += &format!(", {:.1} kN press there", down / 1e3);
        }
        let cases: std::collections::BTreeSet<usize> = of.iter().map(|(_, c)| c.case).collect();
        said += &match cases.len() - 1 {
            0 => String::new(),
            1 => ", and so in 1 more load case".into(),
            n => format!(", and so in {n} more load cases"),
        };
        feet.push(match several {
            true => format!("foot {}, {said}", f.foot),
            false => said,
        });
    }
    let (what, why) = HARDLY.split_once(": ")?;
    (!feet.is_empty()).then(|| format!("{what}: {}. There {why}", feet.join("; ")))
}

/// Where the methods do not agree on whether the ground holds a load case,
/// with what each finds; none: they do.
pub fn disagree(f: &FootResult) -> Option<String> {
    let all = f.disagree();
    let (c, holds, not) = all.first()?;
    let of = |which: &[usize]| {
        (which.iter().map(|k| &f.methods[*k]))
            .map(|m| format!("{} ({})", m.title, ratio(&m.cases[*c])))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let more = match all.len() - 1 {
        0 => String::new(),
        1 => "; so in 1 more load case".into(),
        n => format!("; so in {n} more load cases"),
    };
    Some(format!(
        "the methods do not agree on whether the ground holds \"{}\": it does by {}; it does not \
         by {}. The worst counts{more}",
        f.methods[holds[0]].cases[*c].title,
        of(holds),
        of(not)
    ))
}

/// Per load case the resistance of every failure method, and of a method of
/// the rotation that finds no equilibrium; the lowest named.
fn lowest_table(f: &FootResult, which: LoadCases) -> Option<Table> {
    let failure: Vec<&MethodResult> = (f.methods.iter())
        .filter(|m| {
            !m.cases.is_empty()
                && (m.kind == Kind::Failure || m.cases.iter().any(|c| m.gives_way(c)))
        })
        .collect();
    let first = failure.first()?;
    let mut columns = vec![Column::text("Load case")];
    columns.extend(failure.iter().map(|m| Column::num(m.title)));
    columns.push(Column::text("Lowest resistance, which counts"));
    let mut t = Table::new(columns);
    let has = which.of(f.methods.iter());
    for (k, c) in (first.cases.iter().enumerate()).filter(|(_, c)| has.contains(&c.case)) {
        let mut row = vec![c.title.clone()];
        row.extend(failure.iter().map(|m| {
            let c = &m.cases[k];
            if m.kind == Kind::Failure || m.gives_way(c) {
                ratio(c)
            } else {
                "\u{2013}".into()
            }
        }));
        row.push(f.lowest[k].map_or(String::new(), |m| f.methods[m].title.to_owned()));
        t.row(row);
    }
    Some(t)
}

/// The report. `date` as it is printed.
pub fn document(input: &Input, r: &Results, date: &str) -> Document {
    let mut doc = begin(r, date);
    doc.para(NO_DESIGN_CODE);
    calculation(&mut doc, input, r, LoadCases::All, &[]);
    doc
}

/// The report with its title, nothing in it yet.
pub fn begin(r: &Results, date: &str) -> Document {
    let title = format!("{} on {}", r.foundation, r.ground);
    Document::new("Foundation calculation", &title, date)
}

/// The calculation in the report: summary, inputs, methods; with the load
/// cases `which`, and the loads of those named in `also`.
pub fn calculation(
    doc: &mut Document,
    input: &Input,
    r: &Results,
    which: LoadCases,
    also: &[&str],
) {
    let (from, places) = (doc.blocks.len(), places_of(input));
    let methods = || {
        (r.feet.iter().flat_map(|f| &f.methods))
            .chain(r.together())
            .chain(r.inside.iter().flat_map(|f| &f.methods))
    };
    let used = which.of(methods());
    let all = &input.loads.cases;
    let has = |k: usize| {
        which == LoadCases::All || used.contains(&k) || also.iter().any(|t| *t == all[k].title())
    };
    doc.h2("Summary");
    if which == LoadCases::Governing {
        let shown = (0..all.len()).filter(|k| has(*k)).count();
        doc.para(format!(
            "Governing load cases only: every method was calculated for all {} load cases. Shown \
             of each method is the one that governs, and each one where the demand is above the \
             limit or the method has no answer; of forces compared with nothing, those with the \
             largest and the smallest of each. Of the loads, those of these {shown} load cases. \
             The rest is left out here, not in the calculation.",
            all.len(),
        ));
    }
    doc.para(format!(
        "Structure {}, foundation {}, ground {}; loads by {}; calculated by {}.",
        r.structure, r.foundation, r.ground, input.loads.software, r.software
    ));
    doc.list(summary(r));
    doc.para(format!("Measures: {}.", values(&r.measures)));
    if !r.notes.is_empty() {
        doc.list(r.notes.clone());
    }
    doc.h2("To be confirmed on site");
    if r.to_confirm.is_empty() {
        doc.para(
            "Nothing: every value is from a test, a report or records, and the site was checked.",
        );
    } else {
        doc.list(r.to_confirm.clone());
    }
    doc.h2("Not calculated");
    doc.list(r.not_calculated.clone());
    doc.h2("Inputs");
    doc.table(foundation_table(input));
    if let Some(t) = parts_table(&input.foundation.taken) {
        doc.table(t);
        doc.note(
            "What the foundation took from the library of parts. Where it says a value itself, its \
             own counts.",
        );
    }
    doc.table(ground_table(input.ground));
    if let Some(t) = boreholes_table(input.ground) {
        doc.table(t);
        doc.note(
            "Depths below the surface at each borehole. A layer that is not named in one is not \
             there, or lies below its end.",
        );
    }
    if let Some(t) = columns_table(input.ground, &r.under) {
        doc.table(t);
        doc.note(
            "The ground straight below each foot, from its own surface: the layers from one depth \
             to the other, the water, and how much more the foot stands above its surface than \
             given for the foundation.",
        );
    }
    if let Some(c) = &input.ground.site_check {
        doc.para(format!("Checked on site by {}, {}.", c.by, c.date));
    }
    let origin: Origin = input.ground.origin;
    doc.note(format!(
        "Ground {}: {} {}",
        input.ground.id,
        origin.words(),
        input.ground.source
    ));
    if let Some(l) = input.rotation_limit {
        doc.para(format!(
            "Largest rotation: tan α = {} ({}).",
            l.tan, l.source
        ));
    }
    doc.table(loads_table(input, r, has));
    doc.note(
        "Loads on the foundation at the foot, factored as the structure was solved for them; x \
         right of the line, y ahead, z up.",
    );
    missing_loads(doc, input);
    if input.foundation.frame.is_some() {
        doc.h2("Which loads are used where");
        doc.list(LOADS_OF_A_FRAME.map(str::to_owned).to_vec());
    }
    for f in &r.feet {
        doc.h2(format!("Methods, foot {}", f.foot));
        if let Some(t) = lowest_table(f, which) {
            doc.para(
                "Demand over resistance by each failure method; the lowest resistance counts.",
            );
            doc.table(t);
        }
        for m in &f.methods {
            method(doc, m, which, &places);
        }
    }
    if let Some(s) = &r.slope {
        slope::said::section(doc, s, input.loads);
    }
    if r.together().next().is_some() {
        doc.h2("The structure with all its feet");
        for m in r.together() {
            method(doc, m, which, &places);
        }
    }
    hold::report::section(doc, &r.inside, which);
    with_places(&mut doc.blocks[from..], &places);
}

/// How the words about `input` are shown.
pub fn places_of(input: &Input) -> Places {
    Places::on(input.foundation, input.ground, input.loads)
}

/// Every foot named in `blocks` of a report with where it stands, in the words
/// and in the columns of feet: the results have the ids alone.
///
/// Expected cost: the length of the words times the number of feet.
pub fn with_places(blocks: &mut [Block], places: &Places) {
    let say = |t: &mut String| *t = places.said(t);
    for b in blocks {
        match b {
            Block::Heading(_, t) | Block::Para(t) | Block::Note(t) | Block::Verdict(_, t) => say(t),
            Block::Figure { caption, .. } => say(caption),
            Block::List(all) => all.iter_mut().for_each(say),
            Block::Noted(all) => all.iter_mut().for_each(|(_, t)| say(t)),
            Block::Table(t) => {
                let feet: Vec<bool> = (t.columns.iter())
                    .map(|c| [FOOT, BEAM].contains(&c.name.as_str()))
                    .collect();
                t.columns.iter_mut().for_each(|c| say(&mut c.name));
                for (cell, of_feet) in t.rows.iter_mut().flat_map(|r| r.0.iter_mut().zip(&feet)) {
                    match of_feet {
                        true => *cell = places.cell(cell),
                        false => say(cell),
                    }
                }
            }
            Block::Pre(_) | Block::Part(..) | Block::Contents(_) | Block::PageBreak => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use ohl_core::units::{Angle, Area, Length, Stress};

    use super::*;

    #[test]
    fn given_values_are_read_in_their_units() {
        assert_eq!(read(&"28 deg".parse::<Angle>().unwrap()), "28 °");
        assert_eq!(read(&"500 MPa".parse::<Stress>().unwrap()), "500 MPa");
        assert_eq!(read(&"170 kPa".parse::<Stress>().unwrap()), "170 kPa");
        assert_eq!(read(&"40 mm".parse::<Length>().unwrap()), "40 mm");
        assert_eq!(read(&"11 m".parse::<Length>().unwrap()), "11 m");
        assert_eq!(read(&"800 mm2".parse::<Area>().unwrap()), "800 mm²");
        assert_eq!(read(&"60.0 MN/m³"), "60 MN/m³");
    }

    /// A ratio over 1, an F below it and a demand over what is allowed never
    /// read as the limit; what holds is written as alone.
    #[test]
    fn what_is_not_held_never_reads_as_the_limit() {
        assert_eq!(
            [0.996, 1.0, 1.004, 1.42].map(beside_one),
            ["1.00", "1.00", "1.004", "1.42"]
        );
        let of = |value: f64, unit: &'static str| Value {
            name: String::new(),
            symbol: String::new(),
            value,
            unit,
        };
        let f = |value| Value {
            symbol: "F".into(),
            ..of(value, "")
        };
        assert_eq!([1.0, 0.9996].map(|x| shown(&f(x))), ["1.000", "0.9996"]);
        for (value, limit, unit, want) in [
            // Said already: each with its own digits.
            (12_340.0, 9_500.0, "N", ["12.3 kN", "9.500 kN"]),
            (100_020.0, 100_000.0, "N", ["100.02 kN", "100.00 kN"]),
            (
                1_000_040.0,
                1_000_000.0,
                "Pa",
                ["1.00004 MPa", "1.00000 MPa"],
            ),
            // In one unit where the two are on either side of a megapascal.
            (1_000_000.0, 999_990.0, "Pa", ["1.00000 MPa", "0.99999 MPa"]),
            // To be at least the limit.
            (0.999_96, 1.0, "", ["0.99996", "1.00000"]),
        ] {
            let [v, l] = [value, limit].map(|x| of(x, unit));
            assert_eq!(shown_beside(&v, &l, false), want);
            assert_eq!(shown_beside(&v, &l, true), [&v, &l].map(shown));
        }
        let same = of(1e5, "Pa");
        assert_eq!(
            shown_beside(&same, &same, false),
            ["100.0 kPa", "100.0 kPa"]
        );
    }
}
