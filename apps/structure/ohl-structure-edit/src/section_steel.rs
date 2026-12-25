// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The same profiles in another steel** (2026-12-25; built, in active
//! development, not approved yet): copies of cross-sections of the library
//! whose material is another steel of the library, chosen by each profile's
//! thickness.
//!
//! A steel's yield strength falls with the thickness, so a library has one
//! material per range of thickness (`s235-t16`, `s235-t40`, of one
//! [`grade`](ohl_sections::Material::grade)). A material does not give its
//! range as a value: it is read from the end of its id (`-t40`: up to
//! 40 mm, [`up_to_in_id`]), else typed by the user ([`Entry::up_to`]).
//! A profile takes the entry with the smallest range its thickest plate
//! ([`thickness`]) is in; none: it is refused, never given a steel for
//! thinner plates.

use std::collections::BTreeMap;

use ohl_sections::{Section, SectionLibrary, Shape};
use toml_edit::{DocumentMut, Item, Table};

use crate::section_library::{new_library_text, section_table_of};

/// A material of the steel chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The material's id.
    pub material: String,
    /// Up to which thickness it is given, m (none: not known, no profile
    /// takes it).
    pub up_to: Option<f64>,
}

/// The steels of a library, by the grade their materials name (a material
/// without one: its id), each with its materials' ids.
pub fn steels(lib: &SectionLibrary) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for m in &lib.materials {
        out.entry(lib.grade_key(&m.id).to_owned())
            .or_default()
            .push(m.id.clone());
    }
    out
}

/// Up to which thickness a material is given by the end of its id
/// (`s235-t16`, `S355_T40`), m.
pub fn up_to_in_id(id: &str) -> Option<f64> {
    let digits = id.len() - id.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (rest, mm) = id.split_at(id.len() - digits);
    let rest = rest.strip_suffix(['t', 'T'])?;
    if !rest.ends_with(['-', '_', '.']) {
        return None;
    }
    let mm: f64 = mm.parse().ok()?;
    (mm > 0.0).then_some(mm / 1e3)
}

/// The thickness a profile's steel is chosen by: its thickest plate, a
/// round bar's diameter, m (none: a `general` one, whose plates are not
/// known).
pub fn thickness(shape: &Shape) -> Option<f64> {
    match *shape {
        Shape::EqualAngle { t, .. }
        | Shape::UnequalAngle { t, .. }
        | Shape::RectangularHollow { t, .. }
        | Shape::CircularHollow { t, .. }
        | Shape::PolygonalHollow { t, .. }
        | Shape::DoubleAngle { t, .. }
        | Shape::StarAngle { t, .. }
        | Shape::CrossAngle { t, .. } => Some(t),
        Shape::Channel { tw, tf, .. }
        | Shape::ISection { tw, tf, .. }
        | Shape::DoubleChannel { tw, tf, .. } => Some(tw.max(tf)),
        Shape::RoundBar { d } => Some(d),
        Shape::General { .. } => None,
    }
}

/// A copy to be written.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    /// The cross-section it is of.
    pub of: String,
    /// Its id.
    pub id: String,
    /// Its material.
    pub material: String,
}

/// What the copies would be.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Those that can be written, in the order given.
    pub copies: Vec<Copy>,
    /// The others, each with why not.
    pub refused: Vec<(String, String)>,
}

/// A length in mm, as short as it reads.
fn mm(m: f64) -> String {
    let v = (m * 1e6).round() / 1e3;
    format!("{v} mm")
}

/// The part of an id a steel's key makes (letters, digits, `-`, `_`, `.`).
fn id_part(steel: &str) -> String {
    (steel.trim().chars())
        .map(|c| match c.is_ascii_alphanumeric() || "-_.".contains(c) {
            true => c,
            false => '-',
        })
        .collect()
}

/// `id` with its own steel taken off its end, the new one put on
/// (`L100x10`, `L100x10-s355` → `L100x10-s235`).
fn id_in(id: &str, own: Option<&str>, steel: &str) -> String {
    let base = own
        .and_then(|o| id.strip_suffix(&format!("-{}", id_part(o))))
        .filter(|b| !b.is_empty())
        .unwrap_or(id);
    format!("{base}-{}", id_part(steel))
}

/// The entry of `steel` for a plate `t` thick: the smallest range it is
/// in (two of one range: the lower yield strength, on the safe side).
fn entry_for<'a>(lib: &SectionLibrary, entries: &'a [Entry], t: f64) -> Option<&'a Entry> {
    let fy = |e: &Entry| {
        (lib.material(&e.material))
            .and_then(|m| m.yield_strength)
            .unwrap_or(f64::INFINITY)
    };
    (entries.iter())
        .filter_map(|e| Some((e, e.up_to.filter(|u| t <= u + 1e-9)?)))
        .min_by(|(a, x), (b, y)| x.total_cmp(y).then(fy(a).total_cmp(&fy(b))))
        .map(|(e, _)| e)
}

/// The copies of the cross-sections `picked` (ids of `lib`, the whole
/// library read together) in `steel` with its materials `entries`. Refused,
/// each said: one of that steel already, one thicker than every entry or of
/// a thickness not known, one whose copy is there (the same profile, or an
/// id taken).
pub fn plan(lib: &SectionLibrary, picked: &[String], steel: &str, entries: &[Entry]) -> Plan {
    let mut out = Plan::default();
    let largest = (entries.iter().filter_map(|e| e.up_to))
        .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
    let key = |s: &Section| Some(lib.grade_key(s.material.as_deref()?).to_owned());
    for id in picked {
        let Some(s) = lib.section(id) else {
            continue;
        };
        let own = key(s);
        let made = || -> Result<Copy, String> {
            if own.as_deref() == Some(steel) {
                return Err(format!("is of {steel} already"));
            }
            let t = thickness(&s.shape).ok_or(
                "its thickness is not known (a general cross-section): copy it and choose its \
                 material by hand",
            )?;
            let there = (lib.sections.iter())
                .find(|o| o.shape == s.shape && key(o).as_deref() == Some(steel));
            if let Some(o) = there {
                return Err(format!("is there in {steel} already: {}", o.id));
            }
            let e = entry_for(lib, entries, t).ok_or_else(|| match largest {
                Some(l) => format!("{} thick: {steel} is given up to {} only", mm(t), mm(l)),
                None => format!("up to which thickness {steel} is given is not known: type it"),
            })?;
            let new = id_in(id, own.as_deref(), steel);
            if lib.section(&new).is_some() || out.copies.iter().any(|c| c.id == new) {
                return Err(format!("the id {new} is taken"));
            }
            Ok(Copy {
                of: id.clone(),
                id: new,
                material: e.material.clone(),
            })
        };
        match made() {
            Ok(c) => out.copies.push(c),
            Err(why) => out.refused.push((id.clone(), why)),
        }
    }
    out
}

/// A library file copies are taken from.
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its text.
    pub text: &'a str,
    /// The same read.
    pub doc: &'a DocumentMut,
}

/// The name of the file the copies go into: that of the file they are all
/// from with the steel, else `profiles-<steel>.ohlsec`.
pub fn file_name(sources: &[Source], steel: &str, own: Option<&str>) -> String {
    let stem = match sources {
        [one] => (one.name.rsplit_once('.')).map_or(one.name, |(stem, _)| stem),
        _ => "profiles",
    };
    format!(
        "{}.{}",
        id_in(stem, own, steel),
        ohl_sections::SECTION_FILE_EXTENSION
    )
}

/// The comment lines at the head of a file: where its values are from and
/// under which licence, which the copies keep.
fn head(text: &str) -> String {
    (text.lines())
        .take_while(|l| l.trim().is_empty() || l.starts_with('#'))
        .filter(|l| !l.trim().is_empty())
        .map(|l| format!("{l}\n"))
        .collect()
}

/// The library file `before` (none: a new one) with `copies` at its end:
/// each the table of its cross-section in its file (dimensions, properties
/// given, comments) with the new id, name, material and a word on what it is
/// a copy of. The head comment of each file they are from comes along once.
pub fn write(
    before: Option<&str>,
    sources: &[Source],
    copies: &[Copy],
    steel: &str,
) -> Result<String, String> {
    let new;
    let before = match before {
        Some(t) => t,
        None => {
            new = new_library_text(&format!("Profiles in {steel}"));
            &new
        }
    };
    let mut doc: DocumentMut = before.parse().map_err(|e| format!("not TOML: {e}"))?;
    let version = |d: &DocumentMut| d.get("version").and_then(Item::as_integer).unwrap_or(1);
    let needed = sources.iter().map(|s| version(s.doc)).max().unwrap_or(1);
    if version(&doc) < needed {
        doc["version"] = toml_edit::value(needed);
    }
    if doc.get("section").is_none() {
        doc.insert("section", Item::ArrayOfTables(Default::default()));
    }
    let into = (doc.get_mut("section"))
        .and_then(Item::as_array_of_tables_mut)
        .ok_or("[section] is not a list of tables")?;
    let mut headed: Vec<&str> = Vec::new();
    for c in copies {
        let (source, table) = (sources.iter())
            .find_map(|s| Some((s, section_table_of(s.doc, &c.of)?)))
            .ok_or_else(|| format!("no cross-section \"{}\"", c.of))?;
        let mut t = Table::new();
        for (k, v) in table.iter() {
            t.insert(k, v.clone());
        }
        let text = |k: &str| table.get(k).and_then(Item::as_str).unwrap_or("");
        let name = match text("name") {
            "" => String::new(),
            n => format!("{n}, {steel}"),
        };
        let about = match text("description") {
            "" => format!("{} in {steel}", c.of),
            d => format!("{} in {steel}; {d}", c.of),
        };
        t.insert("id", toml_edit::value(&c.id));
        if !name.is_empty() {
            t.insert("name", toml_edit::value(name));
        }
        t.insert("description", toml_edit::value(about));
        t.insert("material", toml_edit::value(&c.material));
        let own = (table.decor().prefix())
            .and_then(|p| p.as_str())
            .map(str::trim)
            .unwrap_or_default();
        let mut prefix = "\n".to_owned();
        if !headed.contains(&source.name) {
            headed.push(source.name);
            let head = head(source.text);
            if !head.is_empty() && !before.contains(&head) {
                prefix += &format!("# Copied from {}, whose head says:\n{head}\n", source.name);
            }
        }
        // (The first table of a file has the file's head before it only
        // where nothing else is: not said twice.)
        if !own.is_empty() && !head(source.text).contains(own) {
            prefix += &format!("{own}\n");
        }
        t.decor_mut().set_prefix(prefix);
        into.push(t);
    }
    let after = doc.to_string();
    SectionLibrary::parse(&after).map_err(|e| crate::section_library::short_error(&e))?;
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEELS: &str =
        include_str!("../../../../libraries/start/sections/european-steels.ohlsec");
    const ANGLES: &str =
        include_str!("../../../../libraries/start/sections/european-equal-angles.ohlsec");
    const CHANNELS: &str =
        include_str!("../../../../libraries/start/sections/european-channels.ohlsec");

    fn all(texts: &[&str]) -> SectionLibrary {
        let mut lib = SectionLibrary::default();
        for t in texts {
            let left_out = lib.merge(SectionLibrary::parse(t).unwrap());
            assert!(left_out.is_empty(), "{left_out:?}");
        }
        lib
    }

    fn entries(lib: &SectionLibrary, steel: &str) -> Vec<Entry> {
        (steels(lib)[steel].iter())
            .map(|m| Entry {
                material: m.clone(),
                up_to: up_to_in_id(m),
            })
            .collect()
    }

    fn ids(lib: &SectionLibrary) -> Vec<String> {
        lib.sections.iter().map(|s| s.id.clone()).collect()
    }

    #[test]
    fn a_range_is_read_from_the_id() {
        assert_eq!(up_to_in_id("s235-t16"), Some(0.016));
        assert_eq!(up_to_in_id("S355J2_T40"), Some(0.040));
        for none in ["S355", "cast16", "t16", "s235-t", "s235-16", "s235-t0"] {
            assert_eq!(up_to_in_id(none), None, "{none}");
        }
    }

    /// The whole file of the equal angles in S235: each with the steel's
    /// entry for its thickness, everything else as it was, the sources and
    /// licences kept; done again, nothing is doubled.
    #[test]
    fn a_file_of_angles_in_another_steel() {
        let lib = all(&[STEELS, ANGLES]);
        let p = plan(&lib, &ids(&lib), "s235", &entries(&lib, "s235"));
        assert!(p.refused.is_empty(), "{:?}", p.refused);
        assert_eq!(p.copies.len(), 55);
        let doc: DocumentMut = ANGLES.parse().unwrap();
        let sources = [Source {
            name: "european-equal-angles.ohlsec",
            text: ANGLES,
            doc: &doc,
        }];
        let name = file_name(&sources, "s235", Some("s355"));
        assert_eq!(name, "european-equal-angles-s235.ohlsec");
        let text = write(None, &sources, &p.copies, "s235").unwrap();
        assert_eq!(text.matches("LGPL-2.1-or-later").count(), 1, "{text:.900}");
        let made = SectionLibrary::parse(&text).unwrap();
        assert_eq!(made.sections[0].id, "L20x3-s235");
        let (mut thin, mut thick) = (0, 0);
        for (new, old) in made.sections.iter().zip(&lib.sections) {
            assert_eq!(new.id, format!("{}-s235", old.id));
            assert_eq!((&new.shape, &new.given), (&old.shape, &old.given));
            assert!(new.description.contains(&old.description));
            let t = thickness(&old.shape).unwrap();
            let steel = match t > 0.016 + 1e-9 {
                true => "s235-t40",
                false => "s235-t16",
            };
            assert_eq!(new.material.as_deref(), Some(steel), "{}", new.id);
            match t > 0.016 + 1e-9 {
                true => thick += 1,
                false => thin += 1,
            }
        }
        assert!(thin > 0 && thick > 0, "{thin} {thick}");
        // Read together with the others: no id twice.
        let lib = all(&[STEELS, ANGLES, &text]);
        let again = plan(&lib, &ids(&lib)[..55], "s235", &entries(&lib, "s235"));
        assert!(again.copies.is_empty());
        assert!(again.refused[0].1.contains("already: L20x3-s235"));
        // From a copy into a third steel: its own steel is not kept in the id.
        let third = plan(&lib, &["L20x3-s235".into()], "s275", &entries(&lib, "s275"));
        assert_eq!(third.copies[0].id, "L20x3-s275");
        // Back to the first: there under its own id.
        let back = plan(&lib, &["L20x3-s235".into()], "s355", &entries(&lib, "s355"));
        assert_eq!(back.refused[0].1, "is there in s355 already: L20x3");
    }

    /// Over the last range, an unknown range, an unknown thickness, an id
    /// taken: refused for that profile, the others written; a channel by
    /// its flange; added to a file that is there.
    #[test]
    fn what_fits_no_entry_is_refused_and_said() {
        let own = "format = \"ohl-sections\"\nversion = 3\n\
            [[material]]\nid = \"mild\"\nelasticity = \"210 GPa\"\nyield = \"200 MPa\"\n\
            [[section]]\nid = \"BAR60\"\nshape = \"round_bar\"\nd = \"60 mm\"\n\
            material = \"mild\"\n\
            [[section]]\nid = \"ANY\"\nshape = \"general\"\nh = \"50 mm\"\nb = \"50 mm\"\n\
            area = \"500 mm2\"\niy = \"10 cm4\"\niz = \"10 cm4\"\nmaterial = \"mild\"\n\
            # drawing 12\n\
            [[section]]\nid = \"P17\"\nshape = \"equal_angle\"\nh = \"150 mm\"\nt = \"17 mm\"\n\
            material = \"mild\"\n\
            [[section]]\nid = \"P5\"\nshape = \"equal_angle\"\nh = \"50 mm\"\nt = \"5 mm\"\n\
            material = \"mild\"\n\
            [[section]]\nid = \"P5-s235\"\nshape = \"equal_angle\"\nh = \"51 mm\"\nt = \"5 mm\"\n\
            material = \"mild\"\n";
        let lib = all(&[STEELS, own, CHANNELS]);
        let picked: Vec<String> = ["BAR60", "ANY", "P17", "P5", "UPE400"]
            .map(str::to_owned)
            .into();
        let p = plan(&lib, &picked, "s235", &entries(&lib, "s235"));
        let made: Vec<_> = (p.copies.iter())
            .map(|c| (c.id.as_str(), c.material.as_str()))
            .collect();
        // (UPE 400: web 13.5 mm, flange 18 mm.)
        assert_eq!(
            made,
            [("P17-s235", "s235-t40"), ("UPE400-s235", "s235-t40")]
        );
        let why = |id: &str| &p.refused.iter().find(|r| r.0 == id).unwrap().1;
        assert_eq!(why("BAR60"), "60 mm thick: s235 is given up to 40 mm only");
        assert!(why("ANY").contains("not known"));
        assert_eq!(why("P5"), "the id P5-s235 is taken");
        // A steel whose range is not known: none, until it is typed.
        let unknown = entries(&lib, "mild");
        assert_eq!(unknown[0].up_to, None);
        let p = plan(&lib, &["UPE400".into()], "mild", &unknown);
        assert!(p.copies.is_empty() && p.refused[0].1.contains("type it"));
        let typed = [Entry {
            up_to: Some(0.018),
            ..unknown[0].clone()
        }];
        let p = plan(&lib, &["UPE400".into()], "mild", &typed);
        assert_eq!(p.copies[0].id, "UPE400-mild");
        // Two sources into one file that is there.
        let docs: Vec<DocumentMut> = [own, CHANNELS].map(|t| t.parse().unwrap()).into();
        let sources = [
            Source {
                name: "own.ohlsec",
                text: own,
                doc: &docs[0],
            },
            Source {
                name: "european-channels.ohlsec",
                text: CHANNELS,
                doc: &docs[1],
            },
        ];
        assert_eq!(file_name(&sources, "s235", None), "profiles-s235.ohlsec");
        let there = "# mine\nformat = \"ohl-sections\"\nversion = 1\n\
                     [[section]]\nid = \"Z\"\nshape = \"round_bar\"\nd = \"9 mm\"\n";
        let copies = plan(&lib, &picked, "s235", &entries(&lib, "s235")).copies;
        let text = write(Some(there), &sources, &copies, "s235").unwrap();
        assert!(text.starts_with("# mine") && text.contains("version = 3"));
        assert!(text.contains("# drawing 12") && text.contains("LGPL-2.1-or-later"));
        let read = SectionLibrary::parse(&text).unwrap();
        assert_eq!(ids(&read), ["Z", "P17-s235", "UPE400-s235"]);
    }
}
