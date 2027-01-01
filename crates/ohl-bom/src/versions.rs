// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Which version of its structure type and of its insulator assemblies a
//! structure is counted as, on a line whose routes hold library sets of their
//! own ([`ohl_line::route_libraries`]): the one it is drawn and resolved with,
//! as the wires are counted. Every bill takes it from here: the bill of
//! materials, the bill of parts, the structures' lists on the plan sheets.
//!
//! A version is counted under its own id (`TYPE__VERSION`). A cost file or a
//! parts library is asked for that id first and for the model's entry
//! where it does not have it, which is said.

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::route_libraries::entry_of;
use ohl_line::{Line, Structure};
use ohl_loads::route_types::TypeVersions;

/// The versions the structures of a line are counted as.
pub(crate) struct Versions<'a> {
    line: &'a Line,
    types: TypeVersions,
    /// The library set of each structure.
    sets: BTreeMap<&'a str, usize>,
}

impl<'a> Versions<'a> {
    /// Those of `line`.
    ///
    /// Expected cost: none on a line whose routes all take the model's
    /// library; else a pass over its structures and routes.
    pub(crate) fn of(line: &'a Line) -> Self {
        let mut sets = BTreeMap::new();
        if line.has_route_libraries() {
            let of = line.structure_routes();
            let set = |s: &'a Structure| (s.id.as_str(), line.structure_library(&s.id, &of));
            sets = line.structures.iter().map(set).collect();
        }
        Self {
            line,
            types: TypeVersions::of(line),
            sets,
        }
    }

    /// The type `s` is counted as.
    pub(crate) fn type_of(&self, s: &Structure) -> Option<String> {
        self.types.type_of(s).map(str::to_owned)
    }

    /// The id assembly `name` strung on `s` is counted under (a string given
    /// as geometry has no versions: its own).
    pub(crate) fn insulator(&self, s: &Structure, name: String) -> String {
        let version = (self.sets.get(s.id.as_str()))
            .and_then(|&k| (self.line.route_libraries).qualified(k, "insulators", &name));
        version.map(str::to_owned).unwrap_or(name)
    }
}

/// A structure on routes whose library sets hold different versions of what
/// it is built from: it is one structure, and only one of them is right for
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Several {
    /// The structure's id.
    pub structure: String,
    /// The version it is counted as, and whose it is.
    pub counted: String,
    /// The others.
    pub others: Vec<String>,
}

/// The structures of `line` of several versions of their type or of an
/// insulator assembly. Empty where every structure has one.
///
/// Expected cost: none without library sets of the routes' own; else a pass
/// over the structures.
pub fn several(line: &Line) -> Vec<Several> {
    let libs = &line.route_libraries;
    if libs.sets.is_empty() {
        return Vec::new();
    }
    let of = line.structure_routes();
    (line.structures_of_several_versions(&of))
        .into_iter()
        .map(|(at, sets)| {
            let s = &line.structures[at];
            let drawn = line.structure_library(&s.id, &of);
            // The entries that are not alike in every set.
            let mut entries: BTreeSet<(&str, &str)> = BTreeSet::new();
            entries.extend(s.structure_type.iter().map(|t| ("structures", t.as_str())));
            let strung = s.strings.iter().filter_map(|x| x.insulator.as_deref());
            entries.extend(strung.map(|i| ("insulators", i)));
            entries.retain(|(kind, id)| {
                let of_sets = sets.iter().map(|&k| libs.qualified(k, kind, id));
                of_sets.collect::<BTreeSet<_>>().len() > 1
            });
            let words = |k: usize| {
                let held = |(kind, id): &(&str, &str)| {
                    libs.qualified(k, kind, id).unwrap_or(id).to_owned()
                };
                let held: Vec<String> = entries.iter().map(held).collect();
                format!("{} ({})", held.join(", "), libs.words(k))
            };
            Several {
                structure: s.id.clone(),
                counted: words(drawn),
                others: (sets.iter().filter(|&&k| k != drawn).map(|&k| words(k))).collect(),
            }
        })
        .collect()
}

/// How the note of [`several`] begins, after the structure it is about in the
/// bill of parts.
pub const SEVERAL: &str = "NOT ON THE SAFE SIDE: counted as one of several versions";

/// What is left out, why it matters and what to do.
const WHY: &str = "Left out: what the other versions are built from. Why it can be unsafe: the \
                   wrong steel or strings are ordered. To make it safe: pin the routes meeting \
                   there to one release (Versions, Routes), then make the bill again";

impl Several {
    /// `T5 as type-02__abc (the library set of route B), not type-02 (the
    /// model's library)`.
    fn words(&self) -> String {
        let Self {
            structure,
            counted,
            others,
        } = self;
        format!("{structure} as {counted}, not {}", others.join(" or "))
    }

    /// The note of this structure alone.
    pub fn note(&self) -> String {
        format!(
            "{}: {SEVERAL}, the one it is drawn with: as {}, not {}. {WHY}",
            self.structure,
            self.counted,
            self.others.join(" or ")
        )
    }
}

/// The one note of a bill for the structures of `line` of several versions,
/// every one named (none: there is none).
pub fn several_note(line: &Line) -> Option<String> {
    let of = several(line);
    if of.is_empty() {
        return None;
    }
    let each: Vec<String> = of.iter().map(Several::words).collect();
    Some(format!(
        "{SEVERAL}, the one they are drawn with: {} structure(s) on routes whose library sets \
         hold different versions of their type or insulator assemblies: {}. {WHY}",
        of.len(),
        each.join("; ")
    ))
}

/// The note of [`several`] for a table on a sheet, short (none: there is
/// none).
pub fn several_short(line: &Line) -> Option<String> {
    const MOST: usize = 5;
    let of = several(line);
    if of.is_empty() {
        return None;
    }
    let ids: Vec<&str> = (of.iter().take(MOST).map(|s| s.structure.as_str())).collect();
    let more = match of.len().saturating_sub(MOST) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    Some(format!("{SEVERAL}: {}{more}", ids.join(", ")))
}

/// Whether `note` of a bill is about the versions of structures and insulator
/// assemblies, for a bill that shows neither.
pub fn is_of_structures(note: &str) -> bool {
    note.contains(SEVERAL) || note.contains(PRICED)
}

/// What the note on a version priced as the model's says.
const PRICED: &str = "the cost file has no price of its own for it";

/// The note on `version` ("structure type X__V") priced as the model's entry.
pub(crate) fn priced_note(what: &str, version: &str) -> String {
    format!(
        "{what} {version}: {PRICED}, priced as {}",
        entry_of(version)
    )
}

/// What `find` has under `id`, a version's own id, else under the entry it is
/// a version of; whether it is the entry's.
pub(crate) fn first_own<'a, T>(
    id: &str,
    find: impl Fn(&str) -> Option<&'a T>,
) -> Option<(&'a T, bool)> {
    find(id).map(|t| (t, false)).or_else(|| {
        let entry = entry_of(id);
        (entry != id)
            .then(|| find(entry))
            .flatten()
            .map(|t| (t, true))
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};

    use super::*;
    use crate::parts::{PartsLibrary, parts_bill};
    use crate::{CostData, CostEstimate, bill_of_materials};

    const VERSION: &str = "type-02__weaker1";
    const ASSEMBLY: &str = "glass__longer12";

    /// The example line, `T2` (on `t2`) and `T4` (on `t4`) of one type and with
    /// one assembly by its library entry; the routes `own` take a set with
    /// another version of both (none: no set).
    fn line(t2: &[&str], t4: &[&str], own: &[&str]) -> Line {
        let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
        let types = ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).unwrap();
        let none = ohl_structures::InsulatorLibrary::default();
        let mut line = line.resolve(&types, &none).unwrap();
        for (id, on) in [("T2", t2), ("T4", t4)] {
            let s = line.structures.iter_mut().find(|s| s.id == id).unwrap();
            s.routes = on.iter().map(|r| (*r).to_owned()).collect();
            for x in &mut s.strings {
                x.insulator = Some("glass".into());
            }
        }
        let entry = |id: &str, version: &str| [(id.to_owned(), version.to_owned())].into();
        let set = RouteLibrary {
            routes: own.iter().map(|r| (*r).to_owned()).collect(),
            entries: [
                ("structures".to_owned(), entry("type-02", VERSION)),
                ("insulators".to_owned(), entry("glass", ASSEMBLY)),
            ]
            .into(),
            words: String::new(),
        };
        line.route_libraries = std::sync::Arc::new(RouteLibraries {
            sets: (!own.is_empty()).then_some(set).into_iter().collect(),
            ..RouteLibraries::default()
        });
        line
    }

    fn bom(line: &Line) -> crate::Bom {
        let wires = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
        let library = ohl_cables::Library::load(&wires).unwrap();
        bill_of_materials(line, &library, &Default::default())
    }

    type Counted<'a> = (Vec<(&'a str, Vec<&'a str>)>, Vec<(&'a str, usize)>);

    /// The structures of the type and its versions, and how many of the
    /// assembly's: by id.
    fn counted(b: &crate::Bom) -> Counted<'_> {
        (
            (b.structures.iter())
                .filter_map(|s| Some((s.structure_type.as_deref()?, s)))
                .filter(|(t, _)| t.starts_with("type-02"))
                .map(|(t, s)| (t, s.ids.iter().map(String::as_str).collect()))
                .collect(),
            (b.insulators.iter())
                .filter(|i| i.id.starts_with("glass"))
                .map(|i| (i.id.as_str(), i.count))
                .collect(),
        )
    }

    /// A route's release has a line of its own in the bill; a structure on
    /// routes of two releases is counted once, as it is drawn, in red.
    #[test]
    fn a_line_a_version_and_the_structures_of_several_named() {
        let b = bom(&line(&["main"], &["branch"], &["branch"]));
        assert_eq!(
            counted(&b),
            (
                vec![("type-02", vec!["T2"]), (VERSION, vec!["T4"])],
                vec![("glass", 2), (ASSEMBLY, 2)]
            )
        );
        assert!(
            b.notes.iter().all(|n| !is_of_structures(n)),
            "{:?}",
            b.notes
        );
        let both = line(&["main"], &["main", "branch"], &["branch"]);
        let b = bom(&both);
        assert_eq!(counted(&b).0[1], (VERSION, vec!["T4"]));
        assert_eq!(b.structures.iter().map(|s| s.count).sum::<usize>(), 7);
        let said = &b.notes[0];
        assert!(said.starts_with(SEVERAL) && said.contains("1 structure(s)"));
        assert!(
            said.contains(
                "T4 as glass__longer12, type-02__weaker1 (the library set of route branch), not \
                 glass, type-02 (the model's library)"
            ),
            "{said}"
        );
        assert!(several_short(&both).unwrap().ends_with("versions: T4"));
    }

    /// One version everywhere, the model's or a release's: what is counted is
    /// the same, and nothing is said.
    #[test]
    fn one_version_is_counted_as_ever() {
        let all = ["main", "branch"];
        let plain = bom(&line(&["main"], &all, &[]));
        assert_eq!(
            counted(&plain),
            (vec![("type-02", vec!["T2", "T4"])], vec![("glass", 4)])
        );
        let mut of_a_release = bom(&line(&["main"], &all, &all));
        for s in &mut of_a_release.structures {
            if s.structure_type.as_deref() == Some(VERSION) {
                s.structure_type = Some("type-02".into());
            }
        }
        for i in &mut of_a_release.insulators {
            if i.id == ASSEMBLY {
                i.id = "glass".into();
            }
        }
        assert_eq!(of_a_release, plain);
    }

    /// A release's version without a price or parts of its own takes the
    /// model's, and that is said; with its own, those.
    #[test]
    fn prices_and_parts_of_a_version() {
        let (plain, own) = (
            line(&["main"], &["branch"], &[]),
            line(&["main"], &["branch"], &["branch"]),
        );
        let cost = |more: &str| {
            let text = "format = \"ohl-cost\"\nversion = 3\ncurrency = \"X\"\n[[structure]]\n\
                        type = \"type-02\"\nprice = 100.0\n[[insulator]]\nid = \"glass\"\n\
                        price = 1.0\n";
            CostData::from_toml(&format!("{text}{more}")).unwrap()
        };
        let model_alone = cost("");
        let (a, b) = (
            CostEstimate::new(bom(&plain), Some(&model_alone)),
            CostEstimate::new(bom(&own), Some(&model_alone)),
        );
        assert_eq!((a.total, b.total), (204.0, 204.0));
        assert!(!a.bom.notes.iter().any(|n| is_of_structures(n)));
        let said = b.bom.notes.iter().filter(|n| is_of_structures(n));
        assert_eq!(said.count(), 2, "{:?}", b.bom.notes);
        let both = cost(&format!(
            "[[structure]]\ntype = \"{VERSION}\"\nprice = 130.0\n"
        ));
        assert_eq!(CostEstimate::new(bom(&own), Some(&both)).total, 234.0);

        let parts = |more: &str| {
            let text = "format = \"ohl-parts\"\nversion = 1\n\
                        [[part]]\nid = \"A\"\ndescription = \"a\"\nunit = \"pcs\"\n\
                        [[part]]\nid = \"B\"\ndescription = \"b\"\nunit = \"pcs\"\n\
                        [[structure_type]]\ntype = \"type-02\"\n\
                        items = [{ part = \"A\", quantity = 1 }]\n";
            PartsLibrary::from_texts(&[("p.ohlparts".into(), format!("{text}{more}"))]).unwrap()
        };
        let of = |b: &crate::parts::PartsBill, part: &str| {
            (b.totals.iter())
                .find(|t| t.part == part)
                .map(|t| t.quantity)
        };
        let red = |b: &crate::parts::PartsBill| -> Vec<String> {
            (b.notes.iter().map(|n| n.text.clone()))
                .filter(|n| n.contains("NOT ON THE SAFE SIDE"))
                .collect()
        };
        let model_alone = parts("");
        assert!(red(&parts_bill(&plain, &model_alone)).is_empty());
        let b = parts_bill(&own, &model_alone);
        assert_eq!(of(&b, "A"), Some(2.0));
        assert_eq!(red(&b).len(), 1);
        assert!(red(&b)[0].contains("type-02__weaker1: not in the parts library, counted with"));
        let row = b.rows.iter().find(|r| r.structure == "T4").unwrap();
        assert_eq!(row.structure_type.as_deref(), Some(VERSION));
        // (Compared with another line by the model's entry.)
        assert_eq!(row.source_key, "structure type type-02");
        let b = parts_bill(
            &own,
            &parts(&format!(
                "[[structure_type]]\ntype = \"{VERSION}\"\nitems = [{{ part = \"B\", quantity = 3 }}]\n"
            )),
        );
        assert_eq!((of(&b, "A"), of(&b, "B")), (Some(1.0), Some(3.0)));
        assert!(red(&b).is_empty());
        // The structure of several: its own note, in its route's bill too.
        let both = line(&["main"], &["main", "branch"], &["branch"]);
        let b = parts_bill(&both, &model_alone);
        let several = |b: &crate::parts::PartsBill| {
            (b.notes.iter())
                .filter(|n| n.text.contains(SEVERAL))
                .map(|n| n.structure.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(several(&b), [Some("T4".to_owned())]);
        assert_eq!(several(&b.for_route(&both, "main")).len(), 1);
        assert!(several(&b.for_structures(&["T2".into()])).is_empty());
    }

    /// Two lines' bills of parts, one with a route on a release of its own: its
    /// structure is of another type, from one version to the other. Nothing is
    /// said where both versions are listed with the same parts; with a version
    /// not listed they are not known to be the same.
    #[test]
    fn a_release_taken_by_a_route_is_another_type() {
        use crate::parts_status::{Action, DifferenceBill, Status, Tolerance, difference};
        let parts = |version: &str| {
            let text = "format = \"ohl-parts\"\nversion = 1\n\
                        [[part]]\nid = \"A\"\ndescription = \"a\"\nunit = \"pcs\"\n\
                        [[part]]\nid = \"B\"\ndescription = \"b\"\nunit = \"pcs\"\n\
                        [[structure_type]]\ntype = \"type-02\"\n\
                        items = [{ part = \"A\", quantity = 1 }]\n";
            let own = match version {
                "" => String::new(),
                items => format!("[[structure_type]]\ntype = \"{VERSION}\"\nitems = [{items}]\n"),
            };
            PartsLibrary::from_texts(&[("p.ohlparts".into(), format!("{text}{own}"))]).unwrap()
        };
        let (plain, own) = (
            line(&["main"], &["branch"], &[]),
            line(&["main"], &["branch"], &["branch"]),
        );
        let compared = |a: &Line, b: &Line, version: &str| {
            let library = parts(version);
            let (p, q) = (parts_bill(a, &library), parts_bill(b, &library));
            difference(a, &p, b, &q, "main", Tolerance::default())
        };
        let changed = |d: &DifferenceBill| -> Vec<String> {
            (d.structures.iter())
                .filter(|s| s.status != Status::Existing)
                .map(|s| format!("{} {}", s.structure, s.words(d.tolerance)))
                .collect()
        };
        let sum = |d: &DifferenceBill, action| -> Vec<(String, f64)> {
            (d.totals.iter().filter(|t| t.action == action))
                .map(|t| (t.part.clone(), t.quantity))
                .collect()
        };
        let (a, b) = ("A".to_owned(), "B".to_owned());
        let d = compared(&own, &plain, "{ part = \"B\", quantity = 3 }");
        let words = format!("T4 type changed: type-02 ➡ {VERSION}");
        assert_eq!(changed(&d), [words.as_str()]);
        assert_eq!(sum(&d, Action::Order), [(b.clone(), 3.0)]);
        assert_eq!(sum(&d, Action::Dismantle), [(a.clone(), 1.0)]);
        // The other way round.
        let d = compared(&plain, &own, "{ part = \"B\", quantity = 3 }");
        assert_eq!(
            changed(&d),
            [format!("T4 type changed: {VERSION} ➡ type-02")]
        );
        assert_eq!(sum(&d, Action::Order), [(a.clone(), 1.0)]);
        // The same parts: nothing; more of one: another type.
        let d = compared(&own, &plain, "{ part = \"A\", quantity = 1 }");
        assert!(changed(&d).is_empty(), "{:?}", changed(&d));
        assert!(d.structures.iter().all(|s| s.before == s.after));
        assert!(sum(&d, Action::Order).is_empty() && sum(&d, Action::Dismantle).is_empty());
        let d = compared(&own, &plain, "{ part = \"A\", quantity = 2 }");
        assert_eq!(changed(&d), [words.as_str()]);
        // Not listed: counted with the model's parts, and that is not known.
        let d = compared(&own, &plain, "");
        assert_eq!(changed(&d), [words]);
        assert_eq!(sum(&d, Action::Order), [(a, 1.0)]);
        // One release on both: nothing.
        assert!(changed(&compared(&own, &own, "")).is_empty());
    }

    /// The tables in CSV carry the bill's notes under their rows, each in one
    /// cell that begins with `# `: the wires' table not those on structures.
    #[test]
    fn the_tables_end_with_their_notes() {
        let cost = CostData::from_toml(
            "format = \"ohl-cost\"\nversion = 3\ncurrency = \"X\"\n[[structure]]\n\
             type = \"type-02\"\nprice = 100.0\n",
        )
        .unwrap();
        let both = line(&["main"], &["main", "branch"], &["branch"]);
        let e = CostEstimate::new(bom(&both), Some(&cost));
        let split = |csv: &str| -> (Vec<String>, String) {
            let (notes, rows): (Vec<&str>, Vec<&str>) =
                (csv.lines()).partition(|l| l.starts_with("# ") || l.starts_with("\"# "));
            // (Last: no row under a note.)
            assert!(csv.ends_with(&format!("{}\n", notes.join("\n"))), "{csv}");
            (
                rows.iter().map(|r| (*r).to_owned()).collect(),
                notes.join("\n"),
            )
        };
        let (rows, notes) = split(&e.csv());
        assert_eq!(rows.len(), 1 + e.lines.len() + 1);
        assert!(notes.contains(SEVERAL) && notes.contains(PRICED), "{notes}");
        assert!(notes.contains("not in the total: ") && notes.contains(crate::CUT_LENGTHS_NOTE));
        let (rows, notes) = split(&e.bom.wires_csv());
        assert!(rows.iter().all(|r| r.split(',').count() == 18));
        assert!(!is_of_structures(&notes) && notes.contains(crate::CUT_LENGTHS_NOTE));
    }
}
