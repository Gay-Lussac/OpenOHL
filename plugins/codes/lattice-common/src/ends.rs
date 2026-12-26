// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A member's two ends as both codes take them (from both plugins'
//! capacities, 2026-12-25): the bolts at an end, the holes assumed until
//! they are known, which end governs and how it is named. What the bolts,
//! the net section and the plies resist is each code's own.

use crate::capacity::proved_planes;
use crate::model::{
    Bolts, Condition, EndBolts, EndDesign, Grade, MemberDesign, Onto, OntoLeg, Section,
};

/// The grades of the end's bolts and of the member's where both are known
/// and differ: the member's strengths are not the end's (2026-12-26).
pub fn other_grade(own: &EndBolts, member: Option<&Bolts>) -> Option<(Grade, Grade)> {
    let (a, b) = (own.grade?, member?.grade?);
    (a != b).then_some((a, b))
}

/// How the words begin that say an end's bolts are not checked in shear.
pub const NO_SHEAR: &str = "bolt shear not checked";

/// (Equal but for the rounding: 6.8 for 5.6 by SIA 263.)
fn reaches(have: f64, need: f64) -> bool {
    have >= need * (1.0 - 1e-9)
}

/// The `member`'s f_ub as a lower bound of that of the end's bolts `own`,
/// Pa (2026-12-26): these name a grade that is not the member's, and give no
/// f_ub; by their grade ([`Grade::ultimate`]) it is at least the member's.
/// With it each code works out what the end's bolts carry, with their own
/// diameter, area and factor: a smaller bolt of a higher grade, and one of
/// the same f_ub with a smaller factor (SIA 263: 5.8 on 5.6), get less than
/// one of the member's.
fn lower_ultimate(own: &EndBolts, member: Option<&Bolts>) -> Option<f64> {
    let (grade, theirs) = (own.grade?, member?);
    if own.ultimate.is_some() || theirs.grade == Some(grade) {
        return None;
    }
    let taken = theirs.ultimate?;
    reaches(grade.ultimate()?, taken).then_some(taken)
}

/// Whether the `member`'s shear capacity is a lower bound for the end's
/// bolts `own` of its `diameter`, of another grade than theirs, or theirs
/// not known, and without a strength of their own (2026-12-26): by the code
/// one of them carries at least that (`one`: what the code gives one bolt in
/// one plane from its diameter, grade and strengths, the threads in the
/// plane; its f_ub by its grade), and its f_ub is not smaller either.
fn lower_capacity(
    own: &EndBolts,
    diameter: f64,
    member: Option<&Bolts>,
    one: impl Fn(&Bolts) -> Option<f64>,
) -> bool {
    let (Some(m), Some(grade), None) = (member, own.grade, own.ultimate) else {
        return false;
    };
    let Some(ultimate) = grade.ultimate() else {
        return false;
    };
    let ends = Bolts {
        diameter,
        hole: None,
        count: 1,
        shear_planes: 1,
        shear_capacity: None,
        ultimate: Some(ultimate),
        holes: None,
        grade: Some(grade),
    };
    let members = Bolts {
        count: 1,
        shear_planes: 1,
        ..*m
    };
    m.ultimate.is_none_or(|u| reaches(ultimate, u))
        && matches!((one(&ends), one(&members)), (Some(have), Some(need)) if reaches(have, need))
}

/// What is said of the strength of the end's bolts `own`, merged with the
/// `member`'s to `b`: not given and the member's for another grade (not
/// checked, or `kept` as a lower bound), or the member's taken for a bolt
/// that may be another.
fn strength_note(own: &EndBolts, member: Option<&Bolts>, b: &Bolts, kept: bool) -> Option<String> {
    let m = member?;
    let shank = own.shear_capacity_shank.is_some() && own.threads_in_shear == Some(false);
    if let (true, Some(g)) = (kept, own.grade) {
        let what = if shank || own.shear_capacity.is_some() {
            "f_u"
        } else {
            "strength"
        };
        let theirs = m.grade.map_or(String::new(), |g| format!("{} ", g.name()));
        return Some(format!(
            "{what} of the end's {} bolts not given: that of the member's {theirs}bolts kept as a \
             lower bound (by their grade the end's have at least that, taken with their own size \
             and factor)",
            g.name()
        ));
    }
    if let Some((end, theirs)) = other_grade(own, member) {
        let (end, theirs) = (end.name(), theirs.name());
        if (m.ultimate.is_some() || m.shear_capacity.is_some())
            && !shank
            && b.shear_capacity.is_none()
            && b.ultimate.is_none()
        {
            return Some(format!(
                "bolt shear not checked: the end's {end} bolts give no strength, and the member's \
                 is for {theirs} bolts — a weaker bolt carries less; name a library bolt that gives \
                 its strength, or set the member's bolt grade"
            ));
        }
        return (m.shear_capacity.is_some() && own.shear_capacity.is_none() && !shank).then(|| {
            format!(
                "the member's shear capacity is for {theirs} bolts: not taken for the end's {end}"
            )
        });
    }
    if own.ultimate.is_some()
        || own.shear_capacity.is_some()
        || shank
        || (b.ultimate.is_none() && b.shear_capacity.is_none())
    {
        return None;
    }
    let size = (b.diameter - m.diameter).abs() >= 1e-9;
    let (end, theirs) = (b.diameter * 1e3, m.diameter * 1e3);
    match (own.grade, m.grade) {
        (None, _) if size => Some(format!(
            "strength and grade of the end's {end:.0} mm bolts not given: the strength of the \
             member's {theirs:.0} mm bolts taken, not checked that these have it — a weaker bolt \
             carries less; name a library bolt that gives its strength, or give the end's `grade`"
        )),
        (Some(g), None) => Some(format!(
            "strength of the end's {} bolts not given: the member's taken, whose grade is not \
             given, not checked that these have it — a weaker bolt carries less; name a library \
             bolt that gives its strength",
            g.name()
        )),
        _ => None,
    }
}

/// The bolts at one end: what the end's connection gives over the
/// member's (a hole, shear capacity of the member's only for bolts of the
/// same diameter; its strengths not where both grades are known and
/// differ, but where they are a lower bound: [`lower_ultimate`],
/// [`lower_capacity`], 2026-12-26); with the library's shear capacity with the threads
/// out of the shear plane and whether the threads are in it. `one`: what
/// the code gives one bolt in shear, one plane, N.
pub fn end_bolts(
    d: &MemberDesign,
    end: Option<&EndDesign>,
    one: impl Fn(&Bolts) -> Option<f64>,
    notes: &mut Vec<String>,
) -> Option<(Bolts, Option<f64>, Option<bool>)> {
    let layout = end.and_then(|e| e.holes);
    let member = d.bolts.map(|mut b| {
        if layout.is_some() {
            b.holes = layout;
        }
        (b, None, None)
    });
    let Some(e) = end else {
        return member;
    };
    if e.continuous {
        notes.push("continuous through the joint: no connection to check".into());
        return None;
    }
    let Some(own) = e.bolts else {
        if let Some(k) = &e.kind
            && k != "bolted"
        {
            notes.push(format!("{k}: no bolts, the connection not checked"));
            return None;
        }
        return member;
    };
    // A bolt in no library: the member's; said by [`missing_bolts`], its
    // number by [`fewer_bolts`].
    let Some(diameter) = own.diameter else {
        let (mut b, _, _) = member?;
        if other_grade(&own, d.bolts.as_ref()).is_some() {
            b.shear_capacity = None;
            b.ultimate = None;
            b.grade = own.grade;
        }
        notes.extend(strength_note(&own, d.bolts.as_ref(), &b, false));
        return Some((b, None, None));
    };
    // The member's strengths, but not for bolts of another grade which may
    // carry less: its f_ub as a lower bound by their grade, its capacity as
    // one by the code.
    let member = d.bolts;
    let lent = member.filter(|_| other_grade(&own, member.as_ref()).is_none());
    let lower = lower_ultimate(&own, member.as_ref());
    let capacity = member
        .filter(|b| (b.diameter - diameter).abs() < 1e-9)
        .and_then(|b| b.shear_capacity);
    let graded = own.grade.is_some() && own.grade != member.and_then(|b| b.grade);
    let covered =
        graded && capacity.is_some() && lower_capacity(&own, diameter, member.as_ref(), one);
    let kept = lower.is_some() || covered && own.shear_capacity.is_none();
    let same = d.bolts.filter(|b| (b.diameter - diameter).abs() < 1e-9);
    let b = Bolts {
        diameter,
        hole: own.hole.or(same.and_then(|b| b.hole)),
        count: own.count,
        shear_planes: {
            let worked = e.planes.as_ref();
            if let (Some(g), Some((w, why))) = (own.shear_planes, worked)
                && g != *w
            {
                notes.push(format!("shear planes: {g} given ({w} worked out: {why})"));
            }
            // A splice's covers, and two planes the plies prove (two
            // plates, a plate in a built-up member's gap: O49 stage 1b,
            // 2026-11-27, OpenOHL's `member_ends::proved_planes`), count
            // over the member's design data (they are the end's own); a
            // lap's one plane only where nothing else says (as before: the
            // member's, else 1). The member's differing: said.
            let proved = worked.filter(|w| proved_planes(e.onto.as_ref(), w.0));
            if let (None, Some((w, why)), Some(m)) = (own.shear_planes, proved, d.bolts)
                && m.shear_planes != *w
            {
                notes.push(format!(
                    "shear planes: {} in the member's design data, {w} worked out ({why}): the \
                     worked out taken",
                    m.shear_planes
                ));
            }
            own.shear_planes
                .or(proved.map(|w| w.0))
                .or(d.bolts.map(|b| b.shear_planes))
                .or(worked.map(|w| w.0))
                .unwrap_or(1)
        },
        // (A capacity not shown to be a lower bound: the f_ub that is one
        // before it.)
        shear_capacity: own
            .shear_capacity
            .or(capacity.filter(|_| covered || lent.is_some() && lower.is_none())),
        ultimate: own.ultimate.or(lower).or(lent.and_then(|b| b.ultimate)),
        holes: layout.or(d.bolts.and_then(|b| b.holes)),
        grade: own.grade.or(same.and_then(|b| b.grade)),
    };
    notes.extend(strength_note(&own, d.bolts.as_ref(), &b, kept));
    Some((b, own.shear_capacity_shank, own.threads_in_shear))
}

/// The bolts of an end that gives bolts without a diameter (a bolt in no
/// library), where the end is checked as bolted.
fn bolts_without_size(end: Option<&EndDesign>) -> Option<(&EndDesign, EndBolts)> {
    let e = end.filter(|e| !e.continuous)?;
    let own = e.bolts.filter(|b| b.diameter.is_none())?;
    Some((e, own))
}

/// The member's data with the smaller number of bolts, and of shear
/// planes, of the two given for an end whose bolt has no diameter: the
/// member's bolts are taken there ([`end_bolts`]), but the end gives its
/// own number (2026-12-26; before, it was left out). The end is checked
/// with it and with the member's own, the weaker counts
/// ([`EndCapacity::weaker`]): fewer bolts can carry more where the pattern
/// is shorter. None: the member's own number is the smaller, or nothing is
/// missing.
pub fn fewer_bolts(d: &MemberDesign, end: Option<&EndDesign>) -> Option<MemberDesign> {
    let (_, own) = bolts_without_size(end)?;
    let mut bolts = d.bolts?;
    if own.count > 0 {
        bolts.count = bolts.count.min(own.count);
    }
    if let Some(planes) = own.shear_planes {
        bolts.shear_planes = bolts.shear_planes.min(planes);
    }
    (Some(bolts) != d.bolts).then(|| MemberDesign {
        bolts: Some(bolts),
        ..d.clone()
    })
}

/// What is said, not on the safe side, of each end whose bolt has no
/// diameter (in no library): the bolt, the end's joint, what is taken.
pub fn missing_bolts(d: &MemberDesign, joints: &[String; 2]) -> Vec<String> {
    (0..2)
        .filter_map(|end| missing_bolt(d, d.ends[end].as_ref(), &joints[end]))
        .collect()
}

fn missing_bolt(d: &MemberDesign, end: Option<&EndDesign>, joint: &str) -> Option<String> {
    let (e, own) = bolts_without_size(end)?;
    let which = match &e.bolt {
        Some(b) => format!("bolt {b} at {joint} is in no bolt library"),
        None => format!("the bolts at {joint} have no diameter"),
    };
    let give = "add it to a bolt library, or give the end's `diameter`";
    Some(match d.bolts {
        Some(b) => format!(
            "{which}: its size and strength not checked, the member's {:.0} mm bolts taken for \
             it{} — a smaller or weaker bolt carries less; {give}",
            b.diameter * 1e3,
            if own.count > 0 && own.count != b.count {
                format!(
                    " with the smaller number of the two ({} at this end, {} in the member's data)",
                    own.count, b.count
                )
            } else {
                String::new()
            }
        ),
        None => format!(
            "{which} and the member's data gives no bolts: this connection not checked; {give}"
        ),
    })
}

/// The bolt taken for the holes of a member end whose data gives no bolts
/// or holes when no end of the member gives one either (O19 stage 5, the
/// decision of 2026-11-23, built 2026-11-24): a 20 mm bolt, m — the
/// program's default, not a code's (a common lattice-tower bolt; a larger
/// one is said not on the safe side with the member).
pub const DEFAULT_BOLT: f64 = 0.020;

/// The legs of an angle section that each take a bolt hole where the data
/// gives none, and their thickness, m: a single angle 2, two angles back
/// to back or in a star 4, four in a cross 8; none for another shape (no
/// leg to put a hole in: the gross section, said).
pub fn leg_holes(s: &Section) -> Option<(u32, f64)> {
    use ohl_sections::Shape;
    match s.profile.as_ref()?.shape {
        Shape::EqualAngle { t, .. } | Shape::UnequalAngle { t, .. } => Some((2, t)),
        Shape::DoubleAngle { t, .. } | Shape::StarAngle { t, .. } => Some((4, t)),
        Shape::CrossAngle { t, .. } => Some((8, t)),
        _ => None,
    }
}

/// The holes in one section of an end with bolts `b`: given, else one in
/// each leg of an angle section ([`leg_holes`]) and one in another shape
/// (2026-12-26; before, one in all), said in `notes`. Still too few where
/// a wide leg has two gauge lines: said not on the safe side, but not of a
/// single bolt (it cannot be on two lines) or where the section's own
/// tension resistance is given (no net section is taken then).
pub fn section_holes(s: &Section, b: &Bolts, notes: &mut Vec<String>) -> u32 {
    if let Some(n) = b.holes {
        return n;
    }
    let legs = leg_holes(s).map(|l| l.0);
    notes.push(match legs {
        Some(n) => format!("a hole in each leg ({n} in one section)"),
        None => "one hole per section".into(),
    });
    if b.count != 1 && s.tension.is_none() {
        notes.push(format!(
            "{} not checked: the number of holes in one section is not given, and more of them \
             lower the tension it carries — give the bolts' `holes` or the end's `gauge_lines`",
            if legs.is_some() {
                "two gauge lines in a wide leg"
            } else {
                "more than one hole in a section"
            }
        ));
    }
    legs.unwrap_or(1)
}

/// The legs of a single angle, m: (long, short); none for another shape.
pub fn angle_legs(s: &Section) -> Option<(f64, f64)> {
    match s.profile.as_ref()?.shape {
        ohl_sections::Shape::EqualAngle { h, .. } => Some((h, h)),
        ohl_sections::Shape::UnequalAngle { h, b, .. } => Some((h.max(b), h.min(b))),
        _ => None,
    }
}

/// An end known not to be bolted: continuous, welded, seated.
pub fn unbolted(end: Option<&EndDesign>) -> bool {
    end.is_some_and(|e| e.continuous || e.kind.as_deref().is_some_and(|k| k != "bolted"))
}

/// A member's typical bolt (its diameter and hole, m) for an end without
/// bolts or holes in its data: the first end whose connection gives bolts.
pub fn typical_bolt(d: &MemberDesign) -> Option<(f64, Option<f64>)> {
    (0..2).find_map(|end| {
        end_bolts(d, d.ends[end].as_ref(), |_| None, &mut Vec::new())
            .map(|(b, _, _)| (b.diameter, b.hole))
    })
}

/// A code's hole for a bolt whose hole is not given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandardHole {
    /// Its diameter, m.
    pub hole: f64,
    /// Where it comes from, after a comma: "its standard hole (4.1)".
    pub words: &'static str,
}

/// The hole taken in each leg of an angle whose end gives no bolts or holes
/// until the bolts are known (O19 stage 5, the decision of 2026-11-23: as a
/// tower program takes it, on the safe side; before, the gross section):
/// the member's `typical` bolt (its other end's, data), else OpenOHL's
/// default bolt for the member (2026-11-26), else [`DEFAULT_BOLT`]; the
/// hole not given, the code's (`standard`, by the bolt's diameter;
/// `default_words`: the words of [`DEFAULT_BOLT`]'s). Returns the bolt's
/// diameter, its hole, m, and whose it is in words.
pub fn assumed_hole(
    d: &MemberDesign,
    typical: Option<(f64, Option<f64>)>,
    standard: impl Fn(f64) -> StandardHole,
    default_words: &str,
) -> (f64, f64, String) {
    let sent = d.default_bolt.as_ref();
    if let Some((dia, hole)) = typical {
        return (
            dia,
            hole.unwrap_or_else(|| standard(dia).hole),
            format!("the member's other end's {:.0} mm bolt", dia * 1e3),
        );
    }
    if let Some(b) = sent
        && let Some(dia) = b.diameter
    {
        let (hole, words) = match b.hole {
            Some(h) => (h, String::new()),
            None => {
                let s = standard(dia);
                (s.hole, format!(", {}", s.words))
            }
        };
        return (
            dia,
            hole,
            format!("OpenOHL's default bolt, {}{words}", b.why),
        );
    }
    (
        DEFAULT_BOLT,
        standard(DEFAULT_BOLT).hole,
        format!(
            "a {:.0} mm bolt, the program's default (not the code's), and {default_words}{}",
            DEFAULT_BOLT * 1e3,
            sent.map(|b| format!("; no default bolt from OpenOHL: {}", b.why))
                .unwrap_or_default()
        ),
    )
}

/// The note of an [`assumed_hole`] `hole` (m) in each of `legs` legs.
pub fn assumed_hole_note(hole: f64, legs: u32, whose: &str) -> String {
    format!(
        "no bolts or holes given: a {:.1} mm hole in each leg ({legs} in the section; {whose}) \
         until the bolts are known",
        hole * 1e3
    )
}

/// What is said of the leg of member `o` a member bolts onto whose ultimate
/// strength is not known.
pub fn leg_not_checked(o: &OntoLeg) -> String {
    format!(
        "bearing on {}'s leg not checked (no ultimate strength of its steel)",
        o.id
    )
}

/// The plies a built-up member's bolts bear on at member level (O19
/// stage 5, the decision of 2026-11-23, built 2026-11-24): all of
/// them (`plies`) where the end bolts onto a plate of known thickness —
/// the plate between, whose own bearing the joint checks take — else one
/// ply's thickness `t` (m) as the plate between, said not on the safe side
/// (a thinner plate bears less), as a tower program takes it.
pub fn plies_in_bearing(
    plies: f64,
    t: f64,
    end: Option<&EndDesign>,
    notes: &mut Vec<String>,
) -> f64 {
    let plate = end.is_some_and(|e| e.onto == Some(Onto::Plate) && e.onto_thickness.is_some());
    if plies <= 1.0 || plate {
        return plies;
    }
    notes.push(format!(
        "bearing on the plate between the {plies:.0} plies not checked (no plate defined at the \
         end): taken as one ply's {:.0} mm, a thinner plate bears less",
        t * 1e3
    ));
    1.0
}

/// One end's connection as a code's check gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct EndCapacity {
    /// The bolts' shear, N.
    pub shear: Option<f64>,
    /// Bearing, N.
    pub bearing: Option<f64>,
    /// The tension capacity at this end and what governs it.
    pub tension: (f64, String),
}

impl EndCapacity {
    /// The end whose section carries `section` in tension: the lower of it,
    /// the bolts' shear and bearing.
    pub fn new(shear: Option<f64>, bearing: Option<f64>, section: (f64, String)) -> Self {
        let mut tension = section;
        for (v, what) in [(shear, "bolt shear"), (bearing, "bearing")] {
            if let Some(v) = v
                && v < tension.0
            {
                tension = (v, what.to_owned());
            }
        }
        Self {
            shear,
            bearing,
            tension,
        }
    }

    /// The weaker of two ways to take the same end, each part by itself.
    pub fn weaker(self, other: Self) -> Self {
        let least = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Self {
            shear: least(self.shear, other.shear),
            bearing: least(self.bearing, other.bearing),
            tension: if other.tension.0 < self.tension.0 {
                other.tension
            } else {
                self.tension
            },
        }
    }
}

/// The notes of `more` that `notes` does not have yet, added to it.
pub fn add_notes(notes: &mut Vec<String>, more: Vec<String>) {
    for n in more {
        if !notes.contains(&n) {
            notes.push(n);
        }
    }
}

/// Both ends of a member: the weaker governs, named by its joint (`joints`)
/// where the ends differ (alike — no connection data, or the same
/// capacities at both —: as one).
#[derive(Debug, Clone, Copy)]
pub struct BothEnds<'a> {
    /// The ends.
    pub ends: [&'a EndCapacity; 2],
    /// Their joints.
    pub joints: &'a [String; 2],
}

impl BothEnds<'_> {
    fn name(&self, what: &str, end: usize) -> String {
        if self.ends[0] == self.ends[1] {
            what.to_owned()
        } else {
            format!("{what} at {}", self.joints[end])
        }
    }

    /// The compression capacity: the member's `column`, or the weaker end's
    /// bolts.
    pub fn compression(&self, column: (f64, String)) -> (f64, String) {
        let mut out = column;
        for (end, c) in self.ends.iter().enumerate() {
            for (v, what) in [(c.shear, "bolt shear"), (c.bearing, "bearing")] {
                if let Some(v) = v
                    && v < out.0
                {
                    out = (v, self.name(what, end));
                }
            }
        }
        out
    }

    /// The tension capacity: the weaker end's; `allowable`, the section's
    /// given one, in its place.
    pub fn tension(&self, allowable: Option<f64>) -> (f64, String) {
        if let Some(t) = allowable {
            return (t, "allowable".to_owned());
        }
        let mut out = (f64::INFINITY, String::new());
        for (end, c) in self.ends.iter().enumerate() {
            if c.tension.0 < out.0 {
                out = (c.tension.0, self.name(&c.tension.1, end));
            }
        }
        out
    }
}

/// The notes of both ends, each once, one of one end only named by its
/// joint.
pub fn notes_of_both(notes: [&[String]; 2], joints: &[String; 2]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for end in 0..2 {
        for n in notes[end] {
            let n = if notes[1 - end].contains(n) {
                n.clone()
            } else {
                format!("{n} at {}", joints[end])
            };
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// A member's end at `joint` in words: its `conditions`, its bolt and what
/// OpenOHL says of its data (a bolt in no library, capacities dropped for
/// another grade); no connection given, said.
pub fn end_words(joint: &str, conditions: &str, end: Option<&EndDesign>) -> String {
    let mut line = format!("{joint} {conditions}");
    match end {
        Some(e) => {
            if let Some(b) = &e.bolt {
                line.push_str(&format!(", bolt {b}"));
            }
            for n in &e.notes {
                line.push_str(&format!(", {n}"));
            }
        }
        None => line.push_str(", no connection given"),
    }
    line
}

/// A condition of an end in words (`yes` or `no`) with where it comes from.
pub fn condition_words(c: &Condition, yes: &str, no: &str) -> String {
    let word = match c.value {
        Some(true) => yes.to_owned(),
        Some(false) => no.to_owned(),
        None => format!("{yes} at one end"),
    };
    match &c.why {
        Some(w) => format!("{word} ({}: {w})", c.source.words()),
        None => format!("{word} ({})", c.source.words()),
    }
}
