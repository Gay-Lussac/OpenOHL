// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A live model: a session whose line is kept solved.
//!
//! Every command, undo, redo or rollback goes through the session and then
//! re-solves only the sections it made dirty ([`SolvedLine::update`]) —
//! what the application does while a user drags a structure.

use std::collections::HashMap;

use ohl_line::Line;
use ohl_line::incremental::{SolvedLine, Update};
use ohl_line::library::ResolveCache;
use ohl_structures::{InsulatorLibrary, StructureLibrary};
use ohl_weather::WeatherCase;

use crate::{Applied, Command, Session, SessionError};

/// A session with its line solved in one weather case.
pub struct Live {
    session: Session,
    library: ohl_cables::Library,
    /// What its structures and strings are read from (none: the line as it is
    /// stored), with those read before.
    types: Option<(StructureLibrary, InsulatorLibrary, ResolveCache)>,
    /// The line with them, as it is solved; `Err`: why they do not fit it.
    line: Option<Result<Line, String>>,
    solved: SolvedLine,
}

impl Live {
    /// Solves the session's line fully once, as it is stored: for a line whose
    /// structures and strings take nothing from the libraries
    /// ([`crate::libraries::needed`]).
    pub fn new(session: Session, library: ohl_cables::Library, case: &WeatherCase) -> Self {
        Self::of(session, library, None, case)
    }

    /// [`Live::new`] with the structure types and insulator assemblies the
    /// line's structures and strings name.
    pub fn with_types(
        session: Session,
        library: ohl_cables::Library,
        (types, insulators): (StructureLibrary, InsulatorLibrary),
        case: &WeatherCase,
    ) -> Self {
        let types = (types, insulators, ResolveCache::default());
        Self::of(session, library, Some(types), case)
    }

    fn of(
        session: Session,
        library: ohl_cables::Library,
        types: Option<(StructureLibrary, InsulatorLibrary, ResolveCache)>,
        case: &WeatherCase,
    ) -> Self {
        let line = resolved(&session, types.as_ref());
        let read = read(&session, line.as_ref());
        let solved = SolvedLine::solve(read, &library, case);
        Self {
            session,
            library,
            types,
            line,
            solved,
        }
    }

    /// With its libraries read again, after a command that changed one: the
    /// line solved fully on them.
    pub fn on_libraries(
        self,
        library: ohl_cables::Library,
        (types, insulators): (StructureLibrary, InsulatorLibrary),
    ) -> Self {
        let case = self.solved.case().clone();
        let types = (types, insulators, ResolveCache::default());
        Self::of(self.session, library, Some(types), &case)
    }

    /// The line as it is solved: with its structure types and assemblies
    /// ([`Live::with_types`]), or, where they do not fit it, as it is stored.
    pub fn line(&self) -> &Line {
        read(&self.session, self.line.as_ref())
    }

    /// Why the line is solved without its structure types and assemblies, if
    /// they do not fit it (the sections on them are not solved).
    pub fn unread(&self) -> Option<&str> {
        self.line.as_ref()?.as_ref().err().map(String::as_str)
    }

    /// The session.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The solutions.
    pub fn solved(&self) -> &SolvedLine {
        &self.solved
    }

    /// The sections without a usable solution, by their ids, each with why:
    /// not solved, or by a solution that is no real wire or lost some of it
    /// ([`ohl_implausible`]). ([`Live::solved`] holds what the solves give.)
    ///
    /// Expected cost: a pass over the solved points; a section strung very
    /// slack besides a copy of the line and its lengths as strung.
    pub fn not_solved(&self) -> Vec<(String, String)> {
        let line = self.line();
        let sections: HashMap<&str, &ohl_line::Section> =
            line.sections.iter().map(|s| (s.id.as_str(), s)).collect();
        let (strung, case) = (ohl_implausible::Strung::of(line), self.solved.case());
        let why = |id: &str, shape| strung.section(sections.get(id)?, &self.library, case, shape);
        (self.solved.results(line).into_iter())
            .filter_map(|(id, r)| match r {
                Ok(shape) => Some((id.to_owned(), why(id, shape)?)),
                Err(e) => Some((id.to_owned(), e.to_string())),
            })
            .collect()
    }

    fn refresh(&mut self, applied: Applied) -> (Applied, Update) {
        self.line = resolved(&self.session, self.types.as_ref());
        let line = read(&self.session, self.line.as_ref());
        let update = self.solved.update(line, &self.library, &applied.sections);
        (applied, update)
    }

    /// Applies a command and re-solves what it touched.
    pub fn apply(
        &mut self,
        user: &str,
        command: Command,
    ) -> Result<(Applied, Update), SessionError> {
        let applied = self.session.apply(user, command)?;
        Ok(self.refresh(applied))
    }

    /// Undoes the user's last command and re-solves what it touched.
    pub fn undo(&mut self, user: &str) -> Result<(Applied, Update), SessionError> {
        let applied = self.session.undo(user)?;
        Ok(self.refresh(applied))
    }

    /// Redoes the user's last undo and re-solves what it touched.
    pub fn redo(&mut self, user: &str) -> Result<(Applied, Update), SessionError> {
        let applied = self.session.redo(user)?;
        Ok(self.refresh(applied))
    }

    /// Admin: reverses a log entry and re-solves what it touched.
    pub fn rollback(&mut self, admin: &str, seq: i64) -> Result<(Applied, Update), SessionError> {
        let applied = self.session.rollback(admin, seq)?;
        Ok(self.refresh(applied))
    }

    /// Admin: back to the state after entry `seq`, re-solving what changed.
    pub fn rollback_after(
        &mut self,
        admin: &str,
        seq: i64,
    ) -> Result<Option<(Applied, Update)>, SessionError> {
        Ok(self
            .session
            .rollback_after(admin, seq)?
            .map(|applied| self.refresh(applied)))
    }
}

/// `session`'s line with its structure types and assemblies.
fn resolved(
    session: &Session,
    types: Option<&(StructureLibrary, InsulatorLibrary, ResolveCache)>,
) -> Option<Result<Line, String>> {
    let (types, insulators, cache) = types?;
    let line = session.line();
    Some((line.resolve_with(types, insulators, Some(cache))).map_err(|e| e.to_string()))
}

/// The line solved: `line` where there is one, else `session`'s as stored.
fn read<'a>(session: &'a Session, line: Option<&'a Result<Line, String>>) -> &'a Line {
    match line {
        Some(Ok(line)) => line,
        _ => session.line(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Role};
    use ohl_core::units::Temperature;
    use ohl_line::jumper::solve_jumpers;
    use ohl_line::solve::solve_line;
    use std::path::Path;

    fn library() -> ohl_cables::Library {
        ohl_cables::Library::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
        )
        .unwrap()
    }

    /// The live solution equals a full solve of the current line.
    fn check(live: &Live) {
        let line = live.line();
        let lib = library();
        let case = live.solved().case();
        let full: Vec<_> = solve_line(line, &lib, case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(live.solved().shapes(line), full);
        let jumpers: Vec<_> = solve_jumpers(line, &lib, case, &full)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(live.solved().jumper_shapes(line), jumpers);
    }

    /// A section strung so slack that its solve loses some of its wire is not
    /// solved (2026-12-30: counted as solved), until it is undone.
    #[test]
    fn a_section_that_lost_wire_is_not_solved() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-live-lost-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let line = Line::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        let mut session = Session::open(&dir.join("p.ohl")).unwrap();
        session.import(&line, "ana").unwrap();
        let case = WeatherCase::still("15", Temperature::from_celsius(15.0));
        let mut live = Live::new(session, library(), &case);
        assert!(live.not_solved().is_empty());
        let mut s1 = line.sections[0].clone();
        s1.stringing = ohl_line::Stringing::tension(2000.0, 15.0);
        let command = Command::Put {
            kind: Kind::Section,
            id: s1.id.clone(),
            value: serde_json::to_value(&s1).unwrap(),
            ord: None,
        };
        live.apply("ana", command).unwrap();
        let not = live.not_solved();
        assert_eq!(not.len(), 1, "{not:?}");
        assert!(
            not[0].0 == "S1" && not[0].1.contains(" of wire are missing"),
            "{not:?}"
        );
        live.undo("ana").unwrap();
        assert!(live.not_solved().is_empty());
    }

    /// A line of structure types is solved with them, after every edit too, a
    /// changed type of a structure among them (2027-01-01: before, no section
    /// on a typed structure was solved).
    #[test]
    fn a_line_of_structure_types_is_solved_with_them() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-live-typed-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ex = root.join("examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
        let types = StructureLibrary::load_dir(&ex.join("Structures")).unwrap();
        let assemblies = InsulatorLibrary::load_dir(&root.join("libraries/insulators")).unwrap();
        let mut session = Session::open(&dir.join("p.ohl")).unwrap();
        session.import(&line, "ana").unwrap();
        let case = WeatherCase::still("15", Temperature::from_celsius(15.0));
        let mut live = Live::with_types(session, library(), (types, assemblies), &case);
        assert_eq!(live.unread(), None);
        assert_eq!(live.solved().shapes(live.line()).len(), 3);
        check(&live);
        let t2 = live.session().line().structure("T2").unwrap().clone();
        let [x, y, z] = t2.position;
        let position = [x + 2.0, y, z];
        let id = t2.id.clone();
        live.apply("ana", Command::MoveStructure { id, position })
            .unwrap();
        check(&live);
        live.undo("ana").unwrap();
        check(&live);
        // A type the library does not hold: said, its sections not solved.
        let mut of_none = t2;
        of_none.structure_type = Some("not-there".into());
        let command = Command::Put {
            kind: Kind::Structure,
            id: of_none.id.clone(),
            value: serde_json::to_value(&of_none).unwrap(),
            ord: None,
        };
        live.apply("ana", command).unwrap();
        assert!(live.unread().is_some_and(|w| w.contains("not-there")));
        assert!(!live.not_solved().is_empty());
        live.undo("ana").unwrap();
        assert_eq!(live.unread(), None);
        check(&live);
    }

    #[test]
    fn every_edit_re_solves_only_what_it_touched() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-live-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.ohl");
        std::fs::remove_file(&path).ok();
        let line = Line::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        let mut session = Session::open(&path).unwrap();
        session.import(&line, "ana").unwrap();
        session.set_user("ana", "ben", Role::Designer).unwrap();
        let start = session.log().unwrap().last().unwrap().seq;
        let case = WeatherCase::still("15", Temperature::from_celsius(15.0));
        let mut live = Live::new(session, library(), &case);
        check(&live);

        // T6 is on the branch only: 1 of 3 sections re-solved.
        let t6 = live.session().line().structure("T6").unwrap().position;
        let (_, u) = live
            .apply(
                "ben",
                Command::MoveStructure {
                    id: "T6".into(),
                    position: [t6[0] + 2.0, t6[1], t6[2]],
                },
            )
            .unwrap();
        assert_eq!((u.solved, u.kept), (1, 2));
        check(&live);
        // T3, the Y pylon, carries all three sections.
        let t3 = live.session().line().structure("T3").unwrap().position;
        let (_, u) = live
            .apply(
                "ana",
                Command::MoveStructure {
                    id: "T3".into(),
                    position: [t3[0], t3[1] + 1.0, t3[2]],
                },
            )
            .unwrap();
        assert_eq!((u.solved, u.kept), (3, 0));
        check(&live);
        // A jumper change re-solves the two sections it hangs its weight
        // on, not the third.
        let mut j = live.session().line().jumpers[0].clone();
        j.sag = Some(2.0);
        let (_, u) = live
            .apply(
                "ben",
                Command::Put {
                    kind: Kind::Jumper,
                    id: j.id.clone(),
                    value: serde_json::to_value(&j).unwrap(),
                    ord: None,
                },
            )
            .unwrap();
        assert_eq!((u.solved, u.kept), (2, 1));
        check(&live);
        // Delete S3 (with its jumper), undo, rollback everything.
        let (_, u) = live
            .apply(
                "ben",
                Command::Delete {
                    kind: Kind::Section,
                    id: "S3".into(),
                    confirm: true,
                },
            )
            .unwrap();
        // (S1 solved again: the jumper gone, its clamp carries less.)
        assert_eq!((u.solved, u.dropped, u.jumpers), (1, 1, 0));
        check(&live);
        let (_, u) = live.undo("ben").unwrap();
        // S3 back, and S1 (its jumper back on its clamp).
        assert_eq!(u.solved, 2);
        check(&live);
        live.rollback_after("ana", start).unwrap();
        check(&live);
        assert_eq!(live.session().export(), line);
    }
}
