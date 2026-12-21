// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Panels of a generator made ordinary members** (2026-12-21): from a level
//! up, what a legs-and-panels generator made is from then on as if made by
//! hand; the generator keeps its panels below. Names, sections, groups and
//! joint details stay: only `made_by` goes, and the generator's own rows of
//! those panels.
//!
//! A generator's panels stand on each other from the feet up and its names
//! count them, so only those from a level to its top can be given up without
//! renaming the others. Whether what it keeps is the same as before is looked
//! at, not assumed ([`generate`] on what is left against what is there): where
//! it is not, one panel more is given up, in the end all of it. Any other
//! generator (an arm, a peak, a copied face) can be given up as a whole only.

use std::path::Path;

use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{DocumentMut, Item};

use crate::body::{Kind, drop_generator, generators, set_generator};
use crate::generators::{Frustum, SAME, generate};

/// What was made ordinary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandedOver {
    /// The joints.
    pub joints: Vec<String>,
    /// The members.
    pub members: Vec<String>,
    /// What it means, a sentence per generator.
    pub words: Vec<String>,
}

/// What generator `id` made from level `z` up made ordinary joints and members
/// of `doc` (its structure: `t`). Err: no such generator, or the file does not
/// read after it.
pub fn hand_over(
    doc: &mut DocumentMut,
    t: &StructureType,
    id: &str,
    z: f64,
) -> Result<HandedOver, String> {
    let mut out = HandedOver::default();
    let gens = generators(t)?;
    let g = gens.iter().find(|g| g.id == id);
    // How many of its panels it can keep, and what it is with them.
    let kept = g.and_then(|g| {
        let Kind::Panels(p) = &g.kind else {
            return None;
        };
        let fr = Frustum::new(t, p);
        let below = p.panels.iter().filter(|x| x.top <= z + SAME).count();
        (1..=below).rev().find_map(|n| {
            let mut less = p.clone();
            less.panels.truncate(n);
            // (To the micrometre: rounded to the millimetre, its next build
            // would move joints.)
            less.waist = fr
                .width(p.panels[n - 1].top)
                .map(|w| (w * 1e6).round() / 1e6);
            let g = crate::Generator {
                kind: Kind::Panels(less),
                ..g.clone()
            };
            makes_what_is_there(t, &g).then_some((n, p.panels.len(), fr.levels[n], g))
        })
    });
    let (joints, members) = match &kept {
        Some((.., g)) => {
            let b = generate(t, g)?;
            (
                b.joints.into_iter().map(|j| j.id).collect::<Vec<_>>(),
                b.members.into_iter().map(|m| m.id).collect::<Vec<_>>(),
            )
        }
        None => (Vec::new(), Vec::new()),
    };
    let before = (out.joints.len(), out.members.len());
    give_up(doc, "node", id, &joints, &mut out.joints);
    give_up(doc, "member", id, &members, &mut out.members);
    let (j, m) = (out.joints.len() - before.0, out.members.len() - before.1);
    let what = format!("{m} member(s) and {j} joint(s)");
    out.words.push(match kept {
        Some((n, all, level, g)) => {
            set_generator(doc, &g);
            if let Kind::Panels(p) = &g.kind
                && let Some(x) = crate::edits::entry(doc, "generator", "id", id)
            {
                let w = p.waist.map(|w| format!("{w} m"));
                x["waist"] = if w[0] == w[1] {
                    toml_edit::value(w[0].as_str())
                } else {
                    toml_edit::value(toml_edit::Array::from_iter(w.iter()))
                };
            }
            format!(
                "The panels of generator {id} from {level:.2} m up ({} of {all}) become ordinary: \
                 {what} keep their names, sections and joint details, but no longer follow the \
                 generator's form (heights, widths, bracing). Its {n} panel(s) below still do",
                all - n
            )
        }
        None => {
            drop_generator(doc, id);
            format!(
                "Generator {id} can only be given up as a whole: {what} keep their names, \
                 sections and joint details, but no longer follow its form"
            )
        }
    });
    // Another generator that would now build something else, or nothing: given
    // up too, or its next build would change the structure without a word.
    loop {
        let now = StructureType::parse(Path::new("structure.ohls"), &doc.to_string())
            .map_err(|e| e.message)?;
        let other = generators(&now)?
            .into_iter()
            .find(|g| g.id != id && generate(t, g) != generate(&now, g));
        let Some(o) = other else { break };
        give_up(doc, "node", &o.id, &[], &mut out.joints);
        give_up(doc, "member", &o.id, &[], &mut out.members);
        drop_generator(doc, &o.id);
        out.words.push(format!(
            "Generator {} is built on {id} and is given up as a whole with it: what it made \
             stays, as ordinary joints and members",
            o.id
        ));
    }
    Ok(out)
}

/// Every joint and member generator `g` makes is in `t` just so, made by it.
fn makes_what_is_there(t: &StructureType, g: &crate::Generator) -> bool {
    let Ok(b) = generate(t, g) else {
        return false;
    };
    let mine = |m: &Option<String>| m.as_deref() == Some(g.id.as_str());
    b.joints.iter().all(|j| {
        t.nodes.iter().any(|n| {
            n.id == j.id
                && mine(&n.made_by)
                && (0..3).all(|k| (n.point[k].si() - j.at[k]).abs() <= 1e-6)
        })
    }) && b.members.iter().all(|m| {
        t.members
            .iter()
            .any(|x| x.id == m.id && mine(&x.made_by) && x.nodes == m.nodes)
    })
}

/// The `made_by = id` of the rows `key` taken away, but of those in `keep`.
fn give_up(doc: &mut DocumentMut, key: &str, id: &str, keep: &[String], out: &mut Vec<String>) {
    let Some(a) = doc.get_mut(key).and_then(Item::as_array_of_tables_mut) else {
        return;
    };
    for x in a.iter_mut() {
        let name = x.get("id").and_then(Item::as_str).unwrap_or("").to_owned();
        if x.get("made_by").and_then(Item::as_str) == Some(id) && !keep.contains(&name) {
            x.remove("made_by");
            out.push(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Bracing, Generator, Panel, Panels, Peak, Plan, Redundants};

    fn read(doc: &DocumentMut) -> StructureType {
        StructureType::parse(Path::new("s.ohls"), &doc.to_string()).unwrap()
    }

    /// A body of three panels, redundants in them, and a peak on it.
    fn body(top: Bracing) -> DocumentMut {
        let mut doc: DocumentMut = "id = \"B\"\nname = \"b\"\nkind = \"lattice\"\nversion = 7\n"
            .parse()
            .unwrap();
        let panel = |top: f64, bracing| Panel {
            top,
            bracing,
            horizontal: true,
            redundants: Redundants::One,
            ..Default::default()
        };
        let g = Generator {
            id: "body".into(),
            kind: Kind::Panels(Panels {
                bottom: Some(0.0),
                feet: [4.0, 4.0],
                waist: [1.0, 1.0],
                panels: vec![
                    panel(4.0, Bracing::X),
                    panel(7.0, Bracing::X),
                    panel(9.0, top),
                ],
                plan_auto: Plan::None,
            }),
        };
        let t = read(&doc);
        crate::apply(&mut doc, &t, &g).unwrap();
        let t = read(&doc);
        let g = Generator {
            id: "peak".into(),
            kind: Kind::Peak(Peak {
                points: Vec::new(),
                height: 2.0,
            }),
        };
        crate::apply(&mut doc, &t, &g).unwrap();
        doc
    }

    /// The panels from the level up are ordinary; the generator builds the
    /// others again to the same, and changes none given up.
    #[test]
    fn the_panels_above_become_ordinary_and_those_below_stay() {
        let was = body(Bracing::X);
        let t = read(&was);
        let mut doc = was.clone();
        let h = hand_over(&mut doc, &t, "body", 4.0).unwrap();
        assert!(h.words[0].contains("(2 of 3)"), "{:?}", h.words);
        assert_eq!(h.words.len(), 1, "{:?}", h.words);
        let now = read(&doc);
        let plain = |t: &StructureType| {
            let mut t = t.clone();
            t.nodes.iter_mut().for_each(|n| n.made_by = None);
            t.members.iter_mut().for_each(|m| m.made_by = None);
            (t.nodes, t.members)
        };
        assert_eq!(plain(&now), plain(&t));
        let of = |t: &StructureType, id: &str| {
            t.members
                .iter()
                .filter(|m| m.made_by.as_deref() == Some(id))
                .count()
        };
        assert!(of(&now, "body") > 0 && of(&now, "body") < of(&t, "body"));
        assert_eq!(of(&now, "peak"), 4);
        // Built again, all of them: nothing moves.
        crate::rebuild_all(&mut doc, &now).unwrap();
        assert_eq!(plain(&read(&doc)), plain(&now));
    }

    /// What is given up goes on where the panel kept would change with it: a
    /// diamond gives the level under it joints of its own.
    #[test]
    fn a_panel_that_would_change_is_given_up_too() {
        let was = body(Bracing::Diamond);
        let t = read(&was);
        let mut doc = was.clone();
        let h = hand_over(&mut doc, &t, "body", 7.0).unwrap();
        assert!(h.words[0].contains("(2 of 3)"), "{:?}", h.words);
        // From the lowest panel, or one that is no body: as a whole.
        let mut doc = was.clone();
        let h = hand_over(&mut doc, &t, "body", 0.0).unwrap();
        assert!(h.words[0].contains("only be given up as a whole"));
        assert!(
            read(&doc)
                .members
                .iter()
                .all(|m| { m.made_by.as_deref() != Some("body") })
        );
        let h = hand_over(&mut was.clone(), &t, "peak", 9.0).unwrap();
        // (A diamond's middles are joints of the top too.)
        assert_eq!((h.members.len(), h.joints.len()), (8, 1));
    }
}
