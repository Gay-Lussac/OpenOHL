// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The foundation and the ground of a structure (decided 2026-12-23) through
//! a project's edits: set, changed, taken away and undone without a section
//! to solve again; kept by a rename, a move and a replacement; merged from
//! two sides; the files of the two kinds changed without an engineering
//! impact. Every name and number here is INVENTED (the synthetic example
//! line).

use std::path::Path;

use ohl_line::{GroundConfirmed, Line, StructureFoundation};
use ohl_session::versions::{Choices, Side, diff};
use ohl_session::{Applied, Command, Kind, Session};

#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn project(name: &str) -> Session {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-stands-on-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/synthetic-line/synthetic-line.ohl.json");
    let mut s = Session::open(&dir.join("p.ohl")).unwrap();
    s.import(&Line::load(&line).unwrap(), "ana").unwrap();
    s
}

fn link(foundation: &str, ground: &str) -> StructureFoundation {
    StructureFoundation {
        foundation_type: Some(foundation.into()),
        ground: Some(ground.into()),
        confirmed: None,
    }
}

/// `link`, its ground confirmed where structure `id` stands.
fn confirmed(s: &Session, id: &str, foundation: &str, ground: &str) -> StructureFoundation {
    StructureFoundation {
        confirmed: Some(GroundConfirmed {
            ground: ground.into(),
            at: s.line().structure(id).unwrap().position,
        }),
        ..link(foundation, ground)
    }
}

fn of(s: &Session, id: &str) -> Option<StructureFoundation> {
    let x = s.line().structure(id).unwrap();
    x.foundation.as_deref().cloned()
}

/// Structure `id` put again standing on `f`.
fn stand(s: &mut Session, id: &str, f: Option<StructureFoundation>) -> Applied {
    let mut x = s.line().structure(id).unwrap().clone();
    x.foundation = f.map(Box::new);
    s.apply(
        "ana",
        Command::Put {
            kind: Kind::Structure,
            id: id.into(),
            value: serde_json::to_value(&x).unwrap(),
            ord: None,
        },
    )
    .unwrap()
}

#[test]
fn set_changed_taken_away_and_undone_solves_nothing_again() {
    let mut s = project("edits");
    let plain = s.line().to_json();
    let one = confirmed(&s, "T3", "pad-2.8", "BH-3");
    for f in [Some(one.clone()), Some(link("pad-3.4", "BH-4")), None] {
        let a = stand(&mut s, "T3", f.clone());
        assert_eq!(a.objects, [(Kind::Structure, "T3".to_owned())]);
        assert!(a.sections.is_empty(), "{:?}", a.sections);
        assert_eq!(of(&s, "T3"), f);
    }
    assert_eq!(s.line().to_json(), plain);
    // Undone step by step: each as it was, nothing solved again.
    for f in [Some(link("pad-3.4", "BH-4")), Some(one), None] {
        assert!(s.undo("ana").unwrap().sections.is_empty());
        assert_eq!(of(&s, "T3"), f);
    }
    assert_eq!(s.line().to_json(), plain);
}

#[test]
fn kept_by_a_rename_a_move_and_a_replacement() {
    let mut s = project("kept");
    let f = confirmed(&s, "T6", "pad-2.8", "BH-3");
    stand(&mut s, "T6", Some(f.clone()));
    let rename = Command::Rename {
        kind: Kind::Structure,
        id: "T6".into(),
        new_id: "T60".into(),
    };
    s.apply("ana", rename).unwrap();
    assert_eq!(of(&s, "T60"), Some(f.clone()));
    // Moved: the link stays, and with it where it was confirmed (so that it
    // is seen to be another place).
    let old = s.line().structure("T60").unwrap().position;
    let mv = Command::MoveStructure {
        id: "T60".into(),
        position: [old[0] + 30.0, old[1], old[2]],
    };
    s.apply("ana", mv).unwrap();
    assert_eq!(of(&s, "T60"), Some(f.clone()));
    // Replaced: the old one's, unless the new one says another.
    let mut new = s.line().structure("T60").unwrap().clone();
    new.foundation = None;
    let plan = s.replacement("T60", &new, &[], &[], &[]).unwrap();
    assert_eq!(plan.structure.foundation.as_deref(), Some(&f));
    new.foundation = Some(Box::new(link("pad-3.4", "BH-4")));
    let plan = s.replacement("T60", &new, &[], &[], &[]).unwrap();
    assert_eq!(plan.structure.foundation, new.foundation);
}

#[test]
fn both_sides_of_a_merge_are_kept() {
    let mut s = project("merge");
    let first = confirmed(&s, "T3", "pad-2.8", "BH-3");
    stand(&mut s, "T3", Some(first.clone()));
    s.commit("ana", "stands on something").unwrap();
    s.create_branch("ana", "alt", None).unwrap();
    // One side another foundation, the other another ground: both, and the
    // ground is not confirmed.
    s.checkout("ana", "alt").unwrap();
    let mut other = first.clone();
    other.foundation_type = Some("pad-3.4".into());
    stand(&mut s, "T3", Some(other));
    s.commit("ana", "a bigger pad").unwrap();
    s.checkout("ana", "main").unwrap();
    let mut ours = first.clone();
    ours.ground = Some("BH-4".into());
    stand(&mut s, "T3", Some(ours));
    s.commit("ana", "another ground").unwrap();
    s.merge("ana", "alt", None, &Choices::new()).unwrap();
    let merged = of(&s, "T3").unwrap();
    assert_eq!(merged.foundation_type.as_deref(), Some("pad-3.4"));
    assert_eq!(merged.ground.as_deref(), Some("BH-4"));
    assert_eq!(merged.confirmed_at(), None);
}

/// One side confirmed it again elsewhere, the other took the confirmation
/// away: whichever is chosen for the place, half a confirmation confirms
/// nothing, and the line still reads.
#[test]
fn half_a_confirmation_from_a_merge_confirms_nothing() {
    for side in [Side::Ours, Side::Theirs] {
        let mut s = project(&format!("half-{side:?}"));
        let first = confirmed(&s, "T3", "pad-2.8", "BH-3");
        stand(&mut s, "T3", Some(first.clone()));
        s.commit("ana", "confirmed").unwrap();
        s.create_branch("ana", "alt", None).unwrap();
        s.checkout("ana", "alt").unwrap();
        stand(&mut s, "T3", Some(link("pad-2.8", "BH-3")));
        s.commit("ana", "not confirmed").unwrap();
        s.checkout("ana", "main").unwrap();
        let mut again = first.clone();
        again.confirmed.as_mut().unwrap().at[0] += 5.0;
        stand(&mut s, "T3", Some(again));
        s.commit("ana", "confirmed again").unwrap();
        let choices: Choices = [("structure:T3/foundation.confirmed.at".to_owned(), side)].into();
        let choices = match s.merge_plan("alt", &choices).unwrap().conflicts.first() {
            Some(c) => [(c.key.clone(), side)].into(),
            None => choices,
        };
        s.merge("ana", "alt", None, &choices).unwrap();
        assert_eq!(of(&s, "T3"), Some(link("pad-2.8", "BH-3")), "{side:?}");
    }
}

/// A foundation's or a ground's file changed: no wire is solved for it.
#[test]
fn their_files_have_no_impact_on_the_line() {
    let mut s = project("impact");
    let cables = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
    let cables = ohl_cables::Library::load(&cables).unwrap();
    let still = ohl_core::units::Temperature::from_celsius(15.0);
    let case = ohl_weather::WeatherCase::still("15 °C", still);
    let options = ohl_session::impact::ImpactOptions {
        case: &case,
        cases: std::slice::from_ref(&case),
        fallback_cables: Some(&cables),
        route_entries: [&[]; 2],
        ground: None,
        max_sections: 50,
        time_limit: std::time::Duration::from_secs(30),
    };
    let before = s.working_state().unwrap();
    for (kind, file) in [
        ("foundations", "pad.ohlfo"),
        ("grounds", "bh-3.ohlgr"),
        ("foundation-parts", "a.ohlfparts"),
    ] {
        s.put_library_file("ana", kind, file, "id = \"x\"\n")
            .unwrap();
    }
    stand(&mut s, "T3", Some(link("x", "x")));
    let after = s.working_state().unwrap();
    let d = diff(&before, &after);
    assert_eq!((d.libraries.len(), d.objects.len()), (3, 1));
    let none = ohl_session::impact::engineering_impact(&before, &after, &d, &options);
    assert!(none.sections.is_empty() && none.skipped == 0);
    // Another library's file still counts for every section.
    s.put_library_file("ana", "rules", "r.ohlcr", "# one\n")
        .unwrap();
    let after = s.working_state().unwrap();
    let d = diff(&before, &after);
    let all = ohl_session::impact::engineering_impact(&before, &after, &d, &options);
    assert_eq!(all.sections.len(), s.line().sections.len());
}
