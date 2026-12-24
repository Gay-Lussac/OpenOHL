// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The files kept beside a structure file for each placed structure of its
//! type: the loads typed by hand and the made load cases are of one
//! structure, whatever its id; those of a version before 2026-12-24 are
//! found, and never taken by two.

use std::path::{Path, PathBuf};

use ohl_structure_link::made_cases::MadeCases;
use ohl_structure_link::placed_loads::{keep_typed, typed_file, typed_values};
use ohl_structure_loads::{
    At, Override, made_cases_path, older_made_cases_path, older_overrides_path, overrides_path,
};

#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ohl-typed-loads-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    temp_dirs::removed_at_end(&dir);
    dir
}

fn typed(force: f64) -> Vec<Override> {
    vec![Override {
        case: "wind".into(),
        load: None,
        at: At::Point,
        label: "A1".into(),
        force: [force, 0.0, 0.0],
    }]
}

/// A file as a version before 2026-12-24 wrote it.
fn of_before(at: &Path, force: f64) {
    std::fs::write(at, Override::table(&typed(force)).to_csv()).unwrap();
}

/// What is typed for one structure is not in another whose id differs in a
/// character a file name does not take.
#[test]
fn loads_typed_for_one_are_not_anothers() {
    let file = scratch("apart").join("type-02.ohls");
    let none: &[String] = &[];
    keep_typed(&file, Some("T1/2"), Some(none), &typed(1000.0)).unwrap();
    for other in ["T1.2", "T1_2", "t1/2", "T12"] {
        let read = typed_values(&file, Some(other), Some(none)).unwrap();
        assert!(read.is_empty(), "{other}: {read:?}");
    }
    keep_typed(&file, Some("T1.2"), Some(none), &typed(5.0)).unwrap();
    let of = |id: &str| typed_values(&file, Some(id), Some(none)).unwrap();
    assert_eq!(of("T1/2"), typed(1000.0));
    assert_eq!(of("T1.2"), typed(5.0));
    // One copied by hand to another's name says whose it is.
    let (from, to) = (
        overrides_path(&file, Some("T1/2")),
        overrides_path(&file, Some("T3")),
    );
    std::fs::copy(from, to).unwrap();
    let why = typed_values(&file, Some("T3"), Some(none)).unwrap_err();
    assert!(why.contains("T1/2") && why.contains("T3"), "{why}");
}

/// A file of before is found by the one structure it can be of; where it
/// can be of two it is taken by neither, both are named, and saving one's
/// own leaves it.
#[test]
fn a_file_of_before_is_never_taken_by_two() {
    let file = scratch("before").join("type-02.ohls");
    let older = older_overrides_path(&file, "T1/2").unwrap();
    of_before(&older, 700.0);
    assert_eq!(typed_file(&file, Some("T1/2")), older);
    assert_eq!(
        typed_values(&file, Some("T1/2"), Some(&[])).unwrap(),
        typed(700.0)
    );
    let two = |id: &str, other: &str| {
        let alike = [other.to_owned()];
        let why = typed_values(&file, Some(id), Some(&alike)).unwrap_err();
        assert!(why.contains(id) && why.contains(other), "{why}");
        assert!(why.contains("NONE"), "{why}");
    };
    two("T1/2", "T1.2");
    two("T1.2", "T1/2");
    // Opened without the line: nobody can say.
    assert!(typed_values(&file, Some("T1/2"), None).is_err());
    // T1/2 saved: its own; T1.2 still told.
    keep_typed(&file, Some("T1/2"), Some(&["T1.2".into()]), &typed(1.0)).unwrap();
    let read = typed_values(&file, Some("T1/2"), Some(&["T1.2".into()]));
    assert_eq!(read.unwrap(), typed(1.0));
    two("T1.2", "T1/2");
    assert!(older.exists());
}

/// Ids that differ in capitals alone: the file of before has the name one of
/// them still writes. It goes aside, nothing typed is lost.
#[test]
fn capitals_alone_do_not_share_a_file() {
    let file = scratch("capitals").join("type-02.ohls");
    let at = overrides_path(&file, Some("T7A"));
    of_before(&at, 300.0);
    let alike = |id: &str| [id.to_owned()];
    assert!(typed_values(&file, Some("T7A"), Some(&alike("t7a"))).is_err());
    keep_typed(&file, Some("T7A"), Some(&alike("t7a")), &typed(2.0)).unwrap();
    let of = |id: &str, other: &str| typed_values(&file, Some(id), Some(&alike(other)));
    assert_eq!(of("T7A", "t7a").unwrap(), typed(2.0));
    assert!(of("t7a", "T7A").unwrap_err().contains("T7A"));
    keep_typed(&file, Some("t7a"), Some(&alike("T7A")), &[]).unwrap();
    assert!(of("t7a", "T7A").unwrap().is_empty());
    assert_eq!(of("T7A", "t7a").unwrap(), typed(2.0));
    // Alone in the line, the file of before is its own.
    let other = overrides_path(&file, Some("T8"));
    of_before(&other, 4.0);
    assert_eq!(
        typed_values(&file, Some("T8"), Some(&[])).unwrap(),
        typed(4.0)
    );
}

/// The made load cases say whose they are: those of before are found by
/// that structure alone.
#[test]
fn made_cases_are_read_by_their_own_structure() {
    let file = scratch("made").join("type-02.ohls");
    let mut made = MadeCases::parse(MADE).unwrap();
    assert_eq!(made.structure, "T1/2");
    let older = older_made_cases_path(&file, "T1/2").unwrap();
    made.save(&older).unwrap();
    let of = |id: &str| MadeCases::of_placed(&file, id).unwrap();
    assert_eq!(of("T1/2").as_ref(), Some(&made));
    assert_eq!(MadeCases::file_of(&file, "T1/2"), older);
    assert_eq!(of("T1.2"), None);
    assert_eq!(
        MadeCases::file_of(&file, "T1.2"),
        made_cases_path(&file, "T1.2")
    );
    made.notes = vec!["made again".into()];
    made.save(&made_cases_path(&file, "T1/2")).unwrap();
    assert_eq!(of("T1/2"), Some(made.clone()));
    made.save(&made_cases_path(&file, "T3")).unwrap();
    let why = MadeCases::of_placed(&file, "T3").unwrap_err();
    assert!(why.contains("T1/2"), "{why}");
}

/// Made load cases as kept, without a case (invented).
const MADE: &str = r#"
format = "ohl-made-load-cases"
version = 1
structure = "T1/2"
sent = "0000000000000000"

[made_by]
plugin = "invented"
version = "1"
hash = "00"
code = "an invented code"

[entries]
kind = "suspension"
"#;
