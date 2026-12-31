// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A line with what the structure and insulator libraries give it, for
//! whoever reads a line to solve it: its structures' types, and the weight,
//! stiffness, wind area and ratings of its strings' insulator assemblies.
//! The strings need them without any typed structure too (2026-12-24:
//! several readers took the libraries only when a structure had a type, so
//! that strings naming an assembly were solved without weight and wind).

use std::path::Path;

use ohl_line::Line;
use ohl_structures::{InsulatorLibrary, StructureLibrary};

/// Whether `line` takes anything from the libraries: a structure with a
/// type, or a string that names an insulator assembly.
pub fn needed(line: &Line) -> bool {
    line.structures.iter().any(|s| {
        s.structure_type.is_some()
            || s.strings
                .iter()
                .any(|x| x.insulator.as_deref().is_some_and(|i| !i.is_empty()))
    })
}

/// What a comparison with a revision of an older program takes of the
/// routes' library releases.
pub const RELEASES_NOW: &str = "does not keep the library release each route held: those held \
                                now are taken, a release changed since is not compared";

/// Whether [`RELEASES_NOW`] is to be said of a bill of parts: its side does
/// not keep them, and a route holds a structure type or an insulator of a
/// release of its own.
pub fn releases_said(held: &crate::revision_releases::Releases) -> bool {
    held.now && (held.entries.iter()).any(|e| e.kind == "structures" || e.kind == "insulators")
}

/// The libraries `line` takes: the structure types of the folder
/// `structures` (read only when a structure has one) and the insulator
/// assemblies of `insulators`.
pub fn read(
    line: &Line,
    structures: &Path,
    insulators: &Path,
) -> Result<(StructureLibrary, InsulatorLibrary), String> {
    let types = if line.structures.iter().any(|s| s.structure_type.is_some()) {
        StructureLibrary::load_dir(structures).map_err(|e| e.to_string())?
    } else {
        StructureLibrary::default()
    };
    let assemblies = InsulatorLibrary::load_dir(insulators).map_err(|e| e.to_string())?;
    Ok((types, assemblies))
}

/// `line` resolved with the libraries of the folders when it takes anything
/// from them ([`needed`]), else as it is; the structure types read.
pub fn resolved(
    line: Line,
    structures: &Path,
    insulators: &Path,
) -> Result<(Line, StructureLibrary), String> {
    if !needed(&line) {
        return Ok((line, StructureLibrary::default()));
    }
    let (types, assemblies) = read(&line, structures, insulators)?;
    let line = line
        .resolve(&types, &assemblies)
        .map_err(|e| e.to_string())?;
    Ok((line, types))
}

/// The library entries structures are spotted with along a route that holds
/// versions of its own ([`of_route`]).
pub struct OfRoute {
    /// The structure types, the route's own versions under the ids of the
    /// model's.
    pub types: StructureLibrary,
    /// The insulator assemblies, likewise.
    pub insulators: InsulatorLibrary,
    /// The wire asked for alone, in the route's own version; none: the
    /// model's.
    pub wires: Option<ohl_cables::Library>,
    /// The note to say with the result.
    pub note: String,
}

/// What `line`'s alignment `on` is spotted with when its route holds versions
/// of its own (none: the model's libraries): the types and assemblies of
/// `types` and `insulators`, which hold every version as the engine reads them,
/// and the wire `wire` from the routes' `entries`.
pub fn of_route(
    line: &Line,
    on: &str,
    (types, insulators): (&StructureLibrary, &InsulatorLibrary),
    entries: &[crate::country::RouteEntry],
    wire: &str,
) -> Result<Option<OfRoute>, String> {
    let libs = &line.route_libraries;
    let route = line.alignments.iter().find(|a| a.id == on);
    let k = libs.of_route(route.map_or(on, |a| a.route.as_str()));
    let Some(set) = libs.set(k) else {
        return Ok(None);
    };
    let (types, insulators) = libs.structure_libraries(k, types, insulators);
    let mut wires = None;
    if libs.qualified(k, "cables", wire).is_some() {
        let own = (entries.iter())
            .find(|e| {
                e.kind == "cables"
                    && e.entry == wire
                    && e.routes.iter().any(|r| set.routes.contains(r))
            })
            .ok_or_else(|| format!("wire type {wire}: the route's own version is not there"))?;
        let mut library = ohl_cables::Library::default();
        library
            .add_toml(Path::new(&own.file), &own.text)
            .map_err(|e| e.to_string())?;
        wires = Some(library);
    }
    Ok(Some(OfRoute {
        types: types.into_owned(),
        insulators: insulators.into_owned(),
        wires,
        note: format!("spotted with {}", libs.words(k)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;

    /// The example line, no structure with a type, its T2's string S1
    /// without a weight of its own and naming `assembly` (none: no name).
    fn untyped(assembly: Option<&str>) -> Line {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        assert!(s.structure_type.is_none());
        let x = &mut s.strings[0];
        assert_eq!(x.label, "S1");
        x.weight = 0.0;
        x.insulator = assembly.map(str::to_owned);
        line
    }

    fn weight(line: &Line) -> f64 {
        line.structure("T2").unwrap().strings[0].weight
    }

    /// A line without structure types gives its strings their assemblies'
    /// weight (2026-12-24): read from the folders, by the versions' line (a
    /// project without insulators of its own: the shipped ones) and said
    /// to need the libraries to who draws or checks a part of it.
    #[test]
    fn strings_take_their_assemblies_without_a_structure_type() {
        let none = Path::new("no-such-folder");
        let shipped = ohl_core::files::shipped_library("insulators");
        assert!(!needed(&untyped(None)));
        let line = untyped(Some("example-220-i"));
        assert!(needed(&line));
        let (read, types) = resolved(line.clone(), none, &shipped).unwrap();
        assert!(types.is_empty());
        assert_eq!(weight(&read), 450.0);
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-libraries-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::open(&dir.join("p.ohl")).unwrap();
        s.import(&line, "ana").unwrap();
        assert!(s.any_typed());
        let id = s.commit("ana", "as imported").unwrap().id;
        let state = s.revision_state(&id).unwrap();
        assert_eq!(
            weight(&crate::versions::resolved_line(&state).unwrap()),
            450.0
        );
        // Insulators of its own: only those (another of the same name).
        let text = std::fs::read_to_string(shipped.join("example-suspension.ohli")).unwrap();
        let text = text.replace("weight = \"450 N\"", "weight = \"500 N\"");
        s.put_library_file("ana", "insulators", "own.ohli", &text)
            .unwrap();
        let id = s.commit("ana", "an insulator").unwrap().id;
        let state = s.revision_state(&id).unwrap();
        assert_eq!(
            weight(&crate::versions::resolved_line(&state).unwrap()),
            500.0
        );
    }
}
