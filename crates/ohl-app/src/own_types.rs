// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure types of a branch shown beside that are not the line worked
//! on's (2027-01-01): its structures drawn as the branch has them, their
//! poles, members and equipment, and said to differ where only these do. The
//! types the two lines share are drawn from the model's bodies.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ohl_line::Line;
use ohl_loads::route_types::TypeVersions;
use ohl_sections::SectionLibrary;
use ohl_structures::{InsulatorLibrary, StructureLibrary, StructureType};
use ohl_structures_fe::drawn::{Bodies, BodyRef};

use crate::model::{Differences, Model, Solved};
use crate::off_thread::Shared;
use crate::type_index::{Placed, TypeIndex};

/// The files a branch's structures are drawn from, where they differ from the
/// line worked on's ([`Model::line_libraries`]).
#[derive(Debug)]
pub struct DrawnFrom {
    /// Its structure types, their poles and models beside them.
    pub types: StructureLibrary,
    /// Its insulators.
    pub insulators: InsulatorLibrary,
    /// The folder of its cross-sections.
    pub sections: PathBuf,
    /// The names of its types' files the line worked on has not, or not so.
    pub changed: BTreeSet<String>,
    /// Whether a pole, a structure model or a cross-section differs.
    pub beside: bool,
}

/// The types of a branch the line worked on has not, or not so.
#[derive(Debug)]
pub struct OwnTypes {
    types: StructureLibrary,
    bodies: Arc<Bodies>,
    index: TypeIndex,
}

/// A structure library and the cross-sections it is read with.
type Read<'a> = (&'a StructureLibrary, &'a SectionLibrary);

/// The ids of the cross-sections and materials that are not the same in both.
fn other_profiles(a: &SectionLibrary, b: &SectionLibrary) -> Vec<String> {
    let either = |x: &SectionLibrary, y: &SectionLibrary| {
        let sections = (x.sections.iter())
            .filter(|s| y.section(&s.id) != Some(s))
            .map(|s| s.id.clone());
        let materials = (x.materials.iter())
            .filter(|m| y.material(&m.id) != Some(m))
            .map(|m| m.id.clone());
        sections.chain(materials).collect::<Vec<_>>()
    };
    [either(a, b), either(b, a)].concat()
}

/// Whether type `a.1` of the one library is type `b.1` of the other but for
/// its id and words: its values, its pole and its structure model the same, on
/// none of the cross-sections `profiles`.
fn same(a: (Read<'_>, &str), b: (Read<'_>, &str), profiles: &[String]) -> bool {
    let (Some(x), Some(y)) = (a.0.0.get(a.1), b.0.0.get(b.1)) else {
        return false;
    };
    let plain = |t: &StructureType| {
        let mut t = t.clone();
        (t.format, t.version, t.source) = (None, None, None);
        for words in [&mut t.id, &mut t.name, &mut t.description] {
            words.clear();
        }
        t
    };
    if plain(x) != plain(y) {
        return false;
    }
    let folder = |of: Read<'_>, id: &str| {
        let file = of.0.path(id).map(Path::to_owned).unwrap_or_default();
        file.parent().map(Path::to_owned).unwrap_or_default()
    };
    let (at, bt) = (folder(a.0, a.1), folder(b.0, b.1));
    let pole = |t: &StructureType, dir: &Path, sections: &SectionLibrary| {
        let only = Err("the pole is only compared");
        format!(
            "{:?}",
            ohl_structures_fe::pole::structure_pole(t, dir, sections, only)
        )
    };
    let model = |t: &StructureType, dir: &Path| {
        let file = ohl_structures::file_beside(dir, t.model.as_deref()?).ok()?;
        std::fs::read_to_string(file).ok()
    };
    let (p, q) = (model(x, &at), model(y, &bt));
    let of_type = || (a.0.0.path(a.1)).and_then(|f| std::fs::read_to_string(f).ok());
    let on = |text: &Option<String>| {
        (text.as_ref()).is_some_and(|t| profiles.iter().any(|p| t.contains(p.as_str())))
    };
    p == q
        && pole(x, &at, a.0.1) == pole(y, &bt, b.0.1)
        && (profiles.is_empty() || !on(&p) && !on(&of_type()))
}

impl OwnTypes {
    /// Those of the branch `line`, its files `from`, where they are not those
    /// of `model`; none when every type it uses is the same.
    ///
    /// Expected cost: once, when the branch is shown: comparing the types it
    /// uses whose files differ (all, on every core, where a pole, a model or a
    /// cross-section does), and the bodies of those that are not the same.
    pub fn of(model: &Model, line: &Line, from: &DrawnFrom) -> Option<Self> {
        let read = |dir: &Path| {
            SectionLibrary::load(dir).unwrap_or_else(|e| {
                log::warn!("cross-section library not read for the drawn members: {e}");
                Default::default()
            })
        };
        let (theirs, sections) = (&from.types, read(&from.sections));
        let none = StructureLibrary::default();
        let ours = model.types.as_ref().map_or(&none, |t| &t.0);
        let our_sections = read(&model.sections_folder());
        let profiles = other_profiles(&sections, &our_sections);
        let versions = TypeVersions::of(line);
        let used: BTreeSet<&str> = (line.structures.iter())
            .filter_map(|s| versions.type_of(s))
            .filter(|id| {
                let file = theirs.path(id).and_then(Path::file_name);
                from.beside || file.is_some_and(|f| from.changed.contains(&*f.to_string_lossy()))
            })
            .collect();
        let used: Vec<&str> = used.into_iter().collect();
        let differ = ohl_core::parallel::map_by_parts(&used, 16, |id| {
            theirs.contains(id)
                && !same(
                    ((theirs, &sections), id),
                    ((ours, &our_sections), id),
                    &profiles,
                )
        });
        let mut types = StructureLibrary::default();
        for (id, _) in used.iter().zip(differ).filter(|(_, d)| *d) {
            if let (Some(t), Some(path)) = (theirs.get(id), theirs.path(id)) {
                // (No id twice: they are of one library.)
                let _ = types.insert(path, t.clone());
            }
        }
        if types.is_empty() {
            return None;
        }
        let mut wanted = crate::model::leg_keys(line);
        wanted.retain(|k| types.contains(&k.0));
        let bodies = Bodies::lean(&types, &sections).with_legs(&types, &sections, &wanted);
        Some(Self {
            bodies: Arc::new(bodies),
            index: TypeIndex::of(&types, &from.insulators),
            types,
        })
    }

    /// Whether type `id` is one of them.
    pub fn has(&self, id: &str) -> bool {
        self.types.contains(id)
    }
}

/// What the structures of a line are drawn from: a branch's own types
/// ([`OwnTypes`]) and solutions, else the model's.
#[derive(Clone, Copy)]
pub struct DrawnWith<'a> {
    /// The model.
    pub model: &'a Model,
    /// The branch's own.
    own: Option<&'a OwnTypes>,
    /// A branch shown beside, not the line worked on.
    beside: bool,
}

impl<'a> DrawnWith<'a> {
    /// For the line worked on.
    pub fn worked_on(model: &'a Model) -> Self {
        Self {
            model,
            own: None,
            beside: false,
        }
    }

    /// For a branch shown beside, of its own types `own`.
    pub fn branch(model: &'a Model, own: Option<&'a OwnTypes>) -> Self {
        Self {
            model,
            own,
            beside: true,
        }
    }

    /// Case `k` as solved for the line drawn, its cases `cases`. A branch is
    /// not solved in "Each section's own case", which is the line worked
    /// on's (2027-01-01: its strings were drawn to the clamps of that line).
    pub fn solved(&self, cases: &'a [Shared<Solved>], k: usize) -> Option<&'a Solved> {
        if self.beside {
            cases.get(k).map(|c| &**c)
        } else {
            self.model.solved(k)
        }
    }

    /// The cases section `section` of the line drawn is drawn in.
    pub fn section_cases(&self, section: &str, case: usize) -> Vec<usize> {
        if self.beside {
            self.model.section_cases_beside(section, case)
        } else {
            self.model.section_cases(section, case)
        }
    }

    fn own(&self, versions: &TypeVersions, st: &ohl_line::Structure) -> Option<&'a OwnTypes> {
        let own = self.own?;
        own.has(versions.type_of(st)?).then_some(own)
    }

    /// The body `st` is drawn with, and whether it is the branch's own. A
    /// branch's never the one of a structure of the same name drawn deflected
    /// ([`crate::model::OTHER_LINE_AS_DRAWN`]).
    pub fn body(
        &self,
        versions: &TypeVersions,
        st: &ohl_line::Structure,
    ) -> (Option<BodyRef<'a>>, bool) {
        let own = self.own(versions, st);
        let bodies: &Bodies = own.map_or(&self.model.bodies, |o| &o.bodies);
        let body = if self.beside {
            crate::scene::type_body(bodies, versions, st)
        } else {
            crate::scene::drawn_body(bodies, versions, st)
        };
        (body, own.is_some())
    }

    /// Whether some type has equipment.
    pub fn has_equipment(&self) -> bool {
        self.model.type_index.has_equipment() || self.own.is_some_and(|o| o.index.has_equipment())
    }

    /// The equipment of `st` where it stands.
    pub fn equipment(
        &self,
        versions: &TypeVersions,
        st: &ohl_line::Structure,
    ) -> Option<Placed<'a>> {
        let index = match self.own(versions, st) {
            Some(own) => &own.index,
            None => &*self.model.type_index,
        };
        index.placed(versions, st)
    }
}

/// What the branch `other` differs in from `ours`
/// ([`Differences::between_with`]), with the structures of its own types
/// `own` that only their pole, model, members or equipment tell apart, and
/// those whose route holds another version of their type.
///
/// Expected cost: that comparison, and a pass over the branch's structures
/// where a type of its own or a route's version is there.
pub fn differences(
    ours: &Line,
    other: &Line,
    cables_changed: &BTreeSet<String>,
    own: Option<&OwnTypes>,
    types: Option<&StructureLibrary>,
) -> Differences {
    let mut out = Differences::between_with(ours, other, cables_changed);
    let (a, b) = (TypeVersions::of(ours), TypeVersions::of(other));
    if own.is_none() && a.is_empty() && b.is_empty() {
        return out;
    }
    let here: HashMap<&str, &ohl_line::Structure> =
        (ours.structures.iter().rev().map(|s| (s.id.as_str(), s))).collect();
    let none = SectionLibrary::default();
    // Two versions of a type holding the same are no difference.
    let mut alike: HashMap<(&str, &str), bool> = HashMap::new();
    for s in &other.structures {
        let (Some(o), Some(theirs)) = (here.get(s.id.as_str()), b.type_of(s)) else {
            continue;
        };
        let differs = match a.type_of(o) {
            Some(t) if t == theirs => own.is_some_and(|w| w.has(theirs)),
            Some(t) => !*alike.entry((t, theirs)).or_insert_with(|| {
                let from = own.map(|w| &w.types).filter(|l| l.contains(theirs));
                let (Some(from), Some(types)) = (from.or(types), types) else {
                    return false;
                };
                same(((types, &none), t), ((from, &none), theirs), &[])
            }),
            None => true,
        };
        if differs {
            out.structures.insert(s.id.clone());
        }
    }
    out
}
