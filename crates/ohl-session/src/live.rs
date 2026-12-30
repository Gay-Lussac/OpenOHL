// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A live model: a session whose line is kept solved.
//!
//! Every command, undo, redo or rollback goes through the session and then
//! re-solves only the sections it made dirty ([`SolvedLine::update`]) —
//! what the application does while a user drags a structure.

use std::collections::HashMap;

use ohl_line::incremental::{SolvedLine, Update};
use ohl_weather::WeatherCase;

use crate::{Applied, Command, Session, SessionError};

/// A session with its line solved in one weather case.
pub struct Live {
    session: Session,
    library: ohl_cables::Library,
    solved: SolvedLine,
}

impl Live {
    /// Solves the session's line fully once.
    pub fn new(session: Session, library: ohl_cables::Library, case: &WeatherCase) -> Self {
        let solved = SolvedLine::solve(session.line(), &library, case);
        Self {
            session,
            library,
            solved,
        }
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
        let line = self.session.line();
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
        let update = self
            .solved
            .update(self.session.line(), &self.library, &applied.sections);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Role};
    use ohl_core::units::Temperature;
    use ohl_line::Line;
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
        let line = live.session().line();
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
