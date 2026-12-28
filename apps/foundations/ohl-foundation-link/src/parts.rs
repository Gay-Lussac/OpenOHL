// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The parts of a foundation inside its concrete, for a norm plugin: the
//! leg's hold, chimney, pad, block and the beams of a frame.
//!
//! One rule for all of them: **a part no verdict stands for is listed as not
//! judged by this code** ([`judged`]), beside whatever the code says of
//! the ground. A verdict stands for a method of the calculator where its
//! title or its words name that method, by its title or its id, and its
//! situation asked for the method by name: the interface has no other place
//! to say it, and a guess would pass over what a plugin did not look at.
//!
//! **The ground and the micropiles** ([`ground`]): a code may look at the
//! concrete alone. What of them it gives no verdict on is named in the same
//! place, and there it is no pass either: nothing holds without its ground.

use ohl_foundation_calc::result::{Kind, MethodResult, Results};
use ohl_foundation_calc::sections::{BEAM, TITLE};
use ohl_foundation_calc::{framed, slope};
use ohl_foundation_model::foundation::FoundationType;
use ohl_plugins::foundation_check::{Place, Situation, Verdict};

/// What the ids of the methods inside the concrete start with.
const STARTS: [&str; 2] = ["hold-", "section-"];

/// Whether the method `id` is of what is inside the concrete. Such a one is
/// calculated and sent only where a situation names it: one that takes every
/// method is of the ground.
pub(crate) fn is_inside(id: &str) -> bool {
    STARTS.iter().any(|s| id.starts_with(s))
}

/// The ids of the methods inside the concrete that `r` has.
pub(crate) fn ids(r: &Results) -> Vec<&'static str> {
    let mut out = Vec::new();
    let of_feet = r.inside.iter().flat_map(|f| &f.methods);
    for m in of_feet.chain(&r.frame).filter(|m| is_inside(m.id)) {
        if !out.contains(&m.id) {
            out.push(m.id);
        }
    }
    out
}

/// The title a method of `foot` is sent with: that of a slab, one foundation
/// under all legs, says the leg.
pub(crate) fn title(title: &str, foot: &str, slab: bool) -> String {
    if slab {
        format!("{title}, {foot}")
    } else {
        title.to_owned()
    }
}

/// Whether `text` has `name` as a whole ("section-pad" is not in
/// "section-pad-below").
fn has(text: &str, name: &str) -> bool {
    let of_a_name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '-');
    text.match_indices(name).any(|(at, _)| {
        !of_a_name(text[..at].chars().next_back())
            && !of_a_name(text[at + name.len()..].chars().next())
    })
}

/// Whether `text` has the title `name`, other than as the beginning of one of
/// `titles` ("pad: its lower bars" of "pad: its lower bars held beyond the
/// chimney").
fn has_title<'a>(text: &str, name: &str, titles: impl Iterator<Item = &'a str>) -> bool {
    let longer = titles.filter(|t| t.len() > name.len() && t.starts_with(name));
    has(
        &longer.fold(text.to_owned(), |t, l| t.replace(l, "|")),
        name,
    )
}

/// What the slope as a whole is called, which no design code has to judge: it
/// is calculated only where it was asked for.
pub(crate) const SLOPE: &str = "the slope as a whole, with the foundation on it or beside it";

/// The ground, where a code judges nothing of it, or not all.
pub(crate) const GROUND: &str = "the ground under and beside the foundation";

/// The micropiles, the same.
pub(crate) const PILES: &str = "the micropiles, their steel and the ground round them";

/// Whether a verdict in `verdicts` on the place `on` names `m`, by its title
/// or its id. `titles`: of all methods it could mean.
fn names(
    verdicts: &[&Verdict],
    on: &dyn Fn(&Place) -> bool,
    m: &MethodResult,
    titles: &[&str],
) -> bool {
    verdicts.iter().filter(|v| on(&v.place)).any(|v| {
        [&v.title, &v.words]
            .iter()
            .any(|t| has_title(t, m.title, titles.iter().copied()) || has(t, m.id))
    })
}

/// What of the ground and the micropiles no verdict stands for, in words;
/// `r`: the calculation without a factor, `pad`: it is a footing or a slab.
///
/// Of a footing each method is another way to fail and needs a verdict of its
/// own; those of a pole or a block are several answers to one question, and
/// one is enough. The verdicts of a situation stand for every method it asks
/// for (so the interface has it, and what they leave out of its results is
/// said by the check), but:
///
/// - where it asks for parts inside the concrete or for the slope too, only
///   for those they name;
/// - where it limits the rotation they are on that, unless one names a method
///   that says when the ground fails.
///
/// (The ground under a frame's beams has a rule of its own in the check.)
pub(crate) fn ground(r: &Results, pad: bool, done: &[Done], verdicts: &[Verdict]) -> Vec<String> {
    let is = |m: &&MethodResult| m.kind == Kind::Failure && m.id != slope::ID;
    let whole = r.whole.iter().filter(is).map(|m| (None, m));
    let all: Vec<(Option<&str>, &MethodResult)> = (r.feet.iter())
        .flat_map(|f| {
            let its = f.methods.iter().filter(is);
            its.map(|m| (Some(f.foot.as_str()), m))
        })
        .chain(whole)
        .collect();
    let titles: Vec<&str> = all.iter().map(|(_, m)| m.title).collect();
    let stands = |foot: Option<&str>, m: &MethodResult| {
        let on = |p: &Place| match (p, foot) {
            (Place::Foot(at), Some(foot)) => at == foot,
            (Place::EveryFoot, Some(_)) | (Place::WholeStructure, None) => true,
            _ => false,
        };
        done.iter().enumerate().any(|(k, (s, r))| {
            if !s.methods.is_empty() && !s.methods.iter().any(|id| id == m.id) {
                return false;
            }
            let its: Vec<&Verdict> = (verdicts.iter())
                .filter(|v| v.situation.is_some_and(|s| s as usize == k))
                .collect();
            if s.methods.iter().any(|id| is_inside(id) || id == slope::ID) {
                names(&its, &on, m, &titles)
            } else if s.rotation_limit.is_some() {
                let here = all.iter().filter(|(f, _)| *f == foot);
                here.into_iter().any(|(_, m)| names(&its, &on, m, &titles))
            } else {
                // (Not calculated, or no verdict on a foot: said by the check.)
                r.is_none() || !its.is_empty()
            }
        })
    };
    let mut out = Vec::new();
    for (called, piles) in [(GROUND, false), (PILES, true)] {
        let of: Vec<_> = (all.iter())
            .filter(|(_, m)| m.id.starts_with("pile-") == piles)
            .collect();
        let mut left: Vec<&str> = Vec::new();
        for (foot, m) in &of {
            let judged = if pad {
                stands(*foot, m)
            } else {
                of.iter().any(|(f, m)| f == foot && stands(*f, m))
            };
            if !judged && !left.contains(&m.title) {
                left.push(m.title);
            }
        }
        if left.is_empty() {
            continue;
        }
        out.push(if of.iter().all(|(_, m)| left.contains(&m.title)) {
            called.to_owned()
        } else {
            format!("{called} ({})", left.join("; "))
        });
    }
    out
}

/// A part: what it is called, and the methods that are of it.
struct Part {
    called: &'static str,
    /// Of what is inside at the feet: what their ids start with ("" none).
    start: &'static str,
    /// It is the beams of the frame.
    beams: bool,
}

/// Of a slab under all legs: nothing is calculated of it, so no verdict can
/// stand for it. (Of its ground alone a code can say "kept".)
pub(crate) const SLAB: &str = "how the slab bends, its strength and the legs punching through it";

/// What the beams of a frame are called.
pub(crate) const BEAMS: &str = "the beams between the footings";

/// The parts `f` has or `r` found something of.
fn parts(f: &FoundationType, r: &Results) -> Vec<Part> {
    let p = f.inside_parts();
    let there = |start: &str| ids(r).iter().any(|id| id.starts_with(start));
    let mut out = Vec::new();
    let mut add = |there: bool, called, start, beams| {
        if there {
            out.push(Part {
                called,
                start,
                beams,
            });
        }
    };
    let whose = if f.block.is_some() {
        "the pole's hold in the concrete"
    } else {
        "the leg's hold in the concrete"
    };
    let held = p.stub.is_some() || p.base_plate.is_some();
    add(held, whose, "hold-", false);
    if f.block.is_some() {
        add(
            p.cage.is_some(),
            "the bars of the block",
            "section-block",
            false,
        );
    } else {
        let bars = p.cage.is_some();
        let called = if bars {
            "the bars of the chimney"
        } else {
            "the chimney"
        };
        add(
            bars || there("section-chimney"),
            called,
            "section-chimney",
            false,
        );
        let bars = p.pad.is_some();
        let called = if bars {
            "the bars of the pad"
        } else {
            "the pad"
        };
        add(bars || there("section-pad"), called, "section-pad", false);
    }
    add(f.slab.is_some(), SLAB, "", false);
    // (Nothing is calculated of them.)
    add(
        p.heads.is_some(),
        "the rings round the pile heads",
        "",
        false,
    );
    add(f.frame.is_some(), BEAMS, BEAM, true);
    add(r.slope.is_some(), SLOPE, slope::ID, false);
    out
}

/// The slope as a whole at every foot of `r`.
fn of_slope(r: &Results) -> impl Iterator<Item = (&str, &MethodResult)> {
    (r.feet.iter()).flat_map(|f| {
        let its = f.methods.iter().filter(|m| m.id == slope::ID);
        its.map(|m| (f.foot.as_str(), m))
    })
}

/// A situation with what came of it.
pub(crate) type Done<'a> = (&'a Situation, Option<&'a Results>);

/// The parts of `f` inside its concrete that a verdict stands for, and those
/// none does, in words; one looked at in some ways only is in both, with those
/// left out. `r`: the calculation without a factor.
pub(crate) fn judged(
    f: &FoundationType,
    r: &Results,
    done: &[Done],
    verdicts: &[Verdict],
) -> (Vec<String>, Vec<String>) {
    let slab = f.slab.is_some();
    // Whether a verdict of a situation that asked for `id` names it at every
    // foot it is of; one that names it anywhere for the frame's.
    let stands = |id: &str| {
        done.iter().enumerate().any(|(k, (s, r))| {
            let (true, Some(r)) = (s.methods.iter().any(|m| m == id), r) else {
                return false;
            };
            let titles = || {
                let of_feet = r.inside.iter().flat_map(|f| &f.methods);
                of_feet.chain(&r.frame).map(|m| m.title)
            };
            let named = |title: &str, foot: Option<&str>| {
                verdicts.iter().any(|v| {
                    v.situation.is_some_and(|s| s as usize == k)
                        && match (&v.place, foot) {
                            (Place::Foot(at), Some(foot)) => slab || at == foot,
                            (Place::EveryFoot, _) | (_, None) => true,
                            (Place::WholeStructure, Some(_)) => false,
                        }
                        && [&v.title, &v.words]
                            .iter()
                            .any(|t| has_title(t, title, titles()) || (!slab && has(t, id)))
                })
            };
            if let Some(m) = r.frame.iter().find(|m| m.id == id) {
                return named(m.title, None);
            }
            let mut there = false;
            for foot in &r.inside {
                for m in foot.methods.iter().filter(|m| m.id == id) {
                    there = true;
                    if !named(&title(m.title, &foot.foot, slab), Some(&foot.foot)) {
                        return false;
                    }
                }
            }
            for (foot, m) in of_slope(r).filter(|(_, m)| m.id == id) {
                there = true;
                if !named(m.title, Some(foot)) {
                    return false;
                }
            }
            there
        })
    };
    let (mut out, mut none) = (Vec::new(), Vec::new());
    for p in parts(f, r) {
        // (A code can work out the beams from the forces in them itself.)
        if p.beams && stands(framed::FORCES) {
            out.push(p.called.to_owned());
            continue;
        }
        let mut all: Vec<(&str, &str)> = Vec::new();
        let of_feet = r.inside.iter().flat_map(|f| &f.methods);
        let of_slope = of_slope(r).map(|(_, m)| m);
        for m in of_feet.chain(&r.frame).chain(of_slope) {
            // (Tests to compare with are nothing that has to be judged.)
            let its = !p.start.is_empty() && m.id.starts_with(p.start);
            if its && m.kind != Kind::Comparison && !all.contains(&(m.id, m.title)) {
                all.push((m.id, m.title));
            }
        }
        let left: Vec<&str> = (all.iter())
            .filter(|(id, _)| !stands(id))
            .map(|(_, t)| shorter(t))
            .collect();
        if left.len() == all.len() {
            none.push(p.called.to_owned());
            continue;
        }
        out.push(p.called.to_owned());
        if !left.is_empty() {
            none.push(format!("{} ({})", p.called, left.join("; ")));
        }
    }
    (out, none)
}

/// A method's title in a list of its part.
fn shorter(title: &str) -> &str {
    let title = title.strip_prefix(TITLE).unwrap_or(title);
    title.split_once(": ").map_or(title, |(_, t)| t)
}

#[cfg(test)]
mod tests {
    use ohl_foundation_calc::{Input, calculate, within};
    use ohl_foundation_model::ground::GroundProfile;
    use ohl_foundation_model::inside::Profiles;
    use ohl_foundation_model::loads::{CaseLoads, Foot, FootLoad, SupportLoads};

    use super::*;

    #[test]
    fn a_name_is_found_as_a_whole_only() {
        assert!(has("by section-pad: 3 MPa", "section-pad"));
        assert!(has("(section-pad)", "section-pad"));
        assert!(!has("by section-pad-below: 3 MPa", "section-pad"));
        assert!(!has("pads, leg 12", "leg 1"));
        assert!(has("pads, leg 1; and more", "leg 1"));
        assert!(!has("", "leg 1"));
    }

    const PAD: &str = r#"
id = "F"
version = 2
[footing]
length = "3 m"
width = "3 m"
pad_height = "0.5 m"
chimney_width = "0.6 m"
depth = "2 m"
[footing.chimney_bars]
cover = "50 mm"
number = 8
diameter = "20 mm"
[footing.pad_bars]
cover = "50 mm"
below_along = { diameter = "14 mm", number = 15 }
below_across = { diameter = "14 mm", number = 15 }
[concrete]
density = "2400 kg/m3"
elasticity = "30 GPa"
[steel]
elasticity = "200 GPa"
"#;
    const SAND: &str = r#"
id = "G"
origin = "test"
[water]
none_down_to = "9 m"
[[layer]]
name = "Sand"
weight = "19 kN/m3"
friction_angle = "33 deg"
"#;

    fn results(f: &FoundationType) -> Results {
        let load = FootLoad {
            force: [5e3, 0.0, -200e3],
            moment: [0.0; 3],
        };
        let at = [
            ("a1", -3.0, -3.0),
            ("a10", 3.0, -3.0),
            ("a2", 3.0, 3.0),
            ("a3", -3.0, 3.0),
        ];
        let loads = SupportLoads {
            format: String::new(),
            version: 1,
            software: String::new(),
            structure: String::new(),
            feet: at
                .map(|(id, x, y)| Foot {
                    id: id.into(),
                    position: [x, y, 0.0],
                    diameter: None,
                    bending_stiffness: None,
                })
                .to_vec(),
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
        let input = Input {
            foundation: f,
            ground: &GroundProfile::parse(SAND).unwrap(),
            loads: &loads,
            rotation_limit: None,
            software: "test",
        };
        let mut r = calculate(&input).unwrap();
        within::add(&mut r, &input, &Profiles::default(), &[]);
        r
    }

    fn asks(methods: &[&str]) -> Situation {
        Situation {
            name: "inside".into(),
            purpose: "invented".into(),
            cases: Vec::new(),
            ground: Vec::new(),
            rotation_limit: None,
            resistance_divide_by: 1.0,
            methods: methods.iter().map(|m| (*m).to_owned()).collect(),
        }
    }

    fn says(place: Place, words: &str) -> Verdict {
        Verdict {
            clause: "1".into(),
            title: "inside".into(),
            place,
            situation: Some(0),
            load_case: None,
            usage: None,
            fulfilled: Some(true),
            demand: None,
            limit: None,
            unit: String::new(),
            words: words.into(),
            not_safe: None,
        }
    }

    const CHIMNEY: [&str; 4] = [
        "section-chimney",
        "section-chimney-pressed",
        "section-chimney-shear",
        "section-chimney-ends",
    ];

    /// Asked for and not named by a verdict, or named at some feet only, is
    /// not judged; one of several ways left out is named.
    #[test]
    fn only_what_a_verdict_names_is_judged() {
        let f = FoundationType::parse(PAD).unwrap();
        let r = results(&f);
        let s = asks(&CHIMNEY);
        let left = |v: &[Verdict]| judged(&f, &r, &[(&s, Some(&r))], v).1;
        let none = ["the bars of the chimney", "the bars of the pad"];
        assert_eq!(left(&[]), none);
        assert_eq!(left(&[says(Place::EveryFoot, "all is well")]), none);
        // By their ids; the pad was not asked for, and naming it is not enough.
        let all = CHIMNEY.join(", ") + ", section-pad-below";
        assert_eq!(left(&[says(Place::EveryFoot, &all)]), none[1..]);
        assert_eq!(left(&[says(Place::Foot("a1".into()), &all)]), none);
        let each = ["a1", "a10", "a2", "a3"].map(|k| says(Place::Foot(k.into()), &all));
        assert_eq!(left(&each), none[1..]);
        // By one title.
        let one = says(
            Place::EveryFoot,
            "Inside the concrete, chimney: shear, invented",
        );
        assert_eq!(
            left(&[one])[0],
            "the bars of the chimney (its upright bars; pressed; its bars held in the pad)"
        );
        // The title of the ends is not that of the bars, though it begins alike.
        let pad = asks(&["section-pad-below", "section-pad-below-ends"]);
        let words = "Inside the concrete, pad: its lower bars held beyond the chimney";
        let v = [says(Place::EveryFoot, words)];
        let left = judged(&f, &r, &[(&pad, Some(&r))], &v).1;
        assert!(left[1].contains("(its lower bars; "), "{left:?}");
        // A situation without results judges nothing.
        let v = [says(Place::EveryFoot, &all)];
        assert_eq!(judged(&f, &r, &[(&s, None)], &v).1, none);
    }

    /// Of a footing every way to fail needs a verdict: one on the situation
    /// that asks for it; where that one asks for more than the ground, or
    /// limits the rotation, one that names it.
    #[test]
    fn the_ground_needs_its_verdicts() {
        let f = FoundationType::parse(PAD).unwrap();
        let r = results(&f);
        let left = |s: &Situation, v: &[Verdict]| ground(&r, true, &[(s, Some(&r))], v);
        let both = [
            says(Place::EveryFoot, "all is well"),
            says(Place::WholeStructure, "all is well"),
        ];
        assert!(left(&asks(&[]), &both).is_empty());
        // The concrete alone, one way to fail alone, nothing at all.
        assert_eq!(left(&asks(&CHIMNEY), &both), [GROUND]);
        assert_eq!(ground(&r, true, &[], &[]), [GROUND]);
        let one = left(&asks(&["footing-bearing"]), &both);
        let titles = "(Pulled up: weight and friction on upright sides; Sliding on the base; \
                      Tipping over of the single footing; The structure as a whole, tipping over \
                      its feet)";
        assert_eq!(one, [format!("{GROUND} {titles}")]);
        // Asked for with the concrete, and named by nobody or by id.
        let all = [
            "uplift",
            "footing-bearing",
            "footing-sliding",
            "footing-tipping",
            "whole-uplift",
        ];
        let mixed = asks(&[&all[..], &CHIMNEY].concat());
        let chimney = says(Place::EveryFoot, "section-chimney is well");
        assert_eq!(left(&mixed, &[chimney]), [GROUND]);
        let named = [
            says(Place::EveryFoot, &all.join(", ")),
            says(Place::WholeStructure, all[4]),
        ];
        assert!(left(&mixed, &named).is_empty());
        assert_eq!(left(&mixed, &named[..1]).len(), 1);
        // A limit on the rotation says nothing of when the ground fails.
        let turns = Situation {
            rotation_limit: Some(0.01),
            ..asks(&[])
        };
        assert_eq!(left(&turns, &both), [GROUND]);
        // One of a pole's answers is enough, at every foot it stands on.
        let one = left_of_one(&["footing-bearing"], &r, &both);
        assert!(one.is_empty(), "{one:?}");
    }

    /// The same results taken as those of a pole or a block.
    fn left_of_one(methods: &[&str], r: &Results, v: &[Verdict]) -> Vec<String> {
        let mut r = r.clone();
        r.whole = None;
        ground(&r, false, &[(&asks(methods), Some(&r))], v)
    }

    /// The micropiles are named apart: their hold in the ground says nothing
    /// of their steel.
    #[test]
    fn the_micropiles_need_their_verdicts() {
        let text = include_str!("../../../../examples/foundations/pad-on-micropiles.ohlfo");
        let f = FoundationType::parse(text).unwrap();
        let r = results(&f);
        let left = |methods: &[&str]| {
            let v = [
                says(Place::EveryFoot, ""),
                says(Place::WholeStructure, "all is well"),
            ];
            ground(&r, true, &[(&asks(methods), Some(&r))], &v)
        };
        assert!(left(&[]).is_empty());
        let bond = left(&["pile-bond"]);
        let piles = bond.last().unwrap();
        assert!(piles.starts_with(&format!("{PILES} (")), "{bond:?}");
        for title in ["steel and grout", "buckling", "bending together"] {
            assert!(piles.contains(title), "{piles}");
        }
        assert!(!piles.contains("what the ground holds"), "{piles}");
        assert_eq!(left(&CHIMNEY).last().unwrap(), PILES);
    }

    /// A slab is one foundation with a chimney under each leg: a verdict
    /// stands for that of the leg it names.
    #[test]
    fn the_chimneys_of_a_slab_are_told_apart() {
        let text = PAD.replace("[footing", "[slab").replace("3 m", "9 m");
        let f = FoundationType::parse(&text).unwrap();
        let r = results(&f);
        assert!(r.inside_is_of_one() && r.inside.len() == 4);
        let s = asks(&CHIMNEY);
        let named = |feet: &[&str]| -> Vec<Verdict> {
            let at = || Place::Foot(r.feet[0].foot.clone());
            let of = |foot: &&str| {
                let all = &r.inside[0].methods;
                let titles: Vec<String> = all.iter().map(|m| title(m.title, foot, true)).collect();
                says(at(), &titles.join("; "))
            };
            feet.iter().map(of).collect()
        };
        let part = |v: &[Verdict]| judged(&f, &r, &[(&s, Some(&r))], v).0;
        assert!(part(&named(&["a10", "a2", "a3"])).is_empty());
        // How it bends no verdict stands for, whatever it names.
        let mut all = named(&["a1", "a10", "a2", "a3"]);
        all.push(says(Place::EveryFoot, SLAB));
        let left = judged(&f, &r, &[(&s, Some(&r))], &all).1;
        assert_eq!(left, ["the bars of the pad", SLAB]);
        assert_eq!(
            part(&named(&["a1", "a10", "a2", "a3"])),
            ["the bars of the chimney"]
        );
    }
}
