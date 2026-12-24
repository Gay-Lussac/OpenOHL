// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The file of all structures of a line ([`ohl_structure_link::line_file`]):
//! each structure's values are those of its own line-values file, a damaged,
//! a newer or a foreign file is refused with why and never read in part, Stop
//! leaves the file before as it was.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use ohl_core::budget::CancelToken;
use ohl_structure_link::StructureCaseLoads;
use ohl_structure_link::line_file::{
    Answer, LINE_FILE_SUFFIX, LineFile, LineHead, StandOn, Wanted, is_line_file, name_of,
    older_path, stand_on_path, values_at, write, written_since,
};
use ohl_structure_link::line_inputs::{LineFiles, LineInputs, structure_file};
use ohl_structure_loads::PlacedFoundation;

#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The synthetic line, solved, with something to stand on for T2.
struct Solved {
    inputs: LineInputs,
    loads: StructureCaseLoads,
    wanted: Vec<Wanted>,
}

fn solved() -> Solved {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let ex = root.join("examples/synthetic-line");
    let read = LineInputs::load(&LineFiles {
        line: ex.join("synthetic-line-typed.ohl.json"),
        name: "example".into(),
        cables: root.join("libraries/cables"),
        structures: ex.join("Structures"),
        insulators: ex.join("Insulators"),
        sections: None,
        weather: ex.join("weather-cases.ohlwc"),
        load_cases: ex.join("load-cases.ohllc"),
        local: false,
    })
    .unwrap();
    let mut inputs = read.inputs;
    inputs.foundations.insert(
        "T2".into(),
        PlacedFoundation {
            foundation_type: Some("pad-2.8".into()),
            ground: Some("gravel".into()),
            confirmed: true,
            at: [310.0, 0.0, 505.0],
            ..PlacedFoundation::default()
        },
    );
    let loads = inputs.compute().unwrap();
    let mut wanted: Vec<Wanted> = (inputs.line.structures.iter())
        .map(|s| {
            let (t, f) = structure_file(&inputs.line, Some(&read.types), &s.id);
            (s.id.clone(), t, f)
        })
        .collect();
    wanted[4].2 = Err("no file read".into());
    Solved {
        inputs,
        loads,
        wanted,
    }
}

fn folder(tag: &str) -> PathBuf {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-line-file-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn head() -> LineHead {
    LineHead {
        line: "example".into(),
        of: "7 structures, the whole line".into(),
        ..LineHead::default()
    }
}

#[test]
fn each_structure_has_the_values_of_its_own_file() {
    let s = solved();
    let path = folder("values").join(format!("example{LINE_FILE_SUFFIX}"));
    assert!(is_line_file(&path) && name_of(&path) == "example");
    let heard = AtomicUsize::new(0);
    std::fs::write(older_path(&path), "the line").unwrap();
    let at = |n: usize| heard.store(n, Ordering::Relaxed);
    let token = CancelToken::new();
    write(&path, head(), &s.inputs, &s.loads, &s.wanted, &token, &at)
        .unwrap()
        .unwrap();
    assert_eq!(heard.load(Ordering::Relaxed), 7);
    // (It is of the line as it is: what was said of the one before is gone.)
    assert!(!older_path(&path).exists());

    let f = LineFile::open(&path).unwrap();
    assert_eq!(f.places.len(), 7);
    for (k, p) in f.places.iter().enumerate() {
        let mut own =
            (s.inputs.placed_values(&s.loads, &p.structure, "example")).at_needed_version();
        own.others.clear();
        let own = own.at_needed_version();
        let read = f.values(k).unwrap();
        assert_eq!(read, own, "{}", p.structure);
        assert!(read.same_loads(&own));
        assert_eq!(p.cases, own.library_cases.len());
        assert_eq!(values_at(&path, Some(&p.structure)).unwrap(), own);
        // (The whole line's loads are not told apart by the filter only.)
        assert!(!own.library_cases.is_empty(), "{}", p.structure);
    }
    let t2 = &f.places[f.find("T2").unwrap()];
    assert_eq!(t2.foundation, s.inputs.foundations.get("T2").cloned());
    assert_eq!(f.places[4].no_file.as_deref(), Some("no file read"));
    assert!(
        values_at(&path, Some("T99"))
            .unwrap_err()
            .contains("no structure T99")
    );

    // What it stands on by now is said beside it: the loads are the same, the
    // terrain stays the file's; written anew, the file says it itself.
    let mut now = t2.foundation.clone().unwrap();
    now.foundation_type = Some("pad-4".into());
    let answer = Answer {
        made: 7,
        taken: vec!["T2".into()],
        ..Answer::default()
    };
    StandOn::new([("T2".into(), now.clone())].into(), Some(answer.clone()))
        .write(&path)
        .unwrap();
    let by_now = LineFile::open(&path).unwrap();
    let k = by_now.find("T2").unwrap();
    assert_eq!(by_now.places[k].foundation.as_ref(), Some(&now));
    assert_eq!(by_now.places[k].loads, t2.loads);
    assert_eq!(by_now.values(k).unwrap().foundation, Some(now));
    assert_eq!(by_now.answer, Some(answer));
    std::fs::write(stand_on_path(&path), "{").unwrap();
    assert!(LineFile::open(&path).unwrap_err().contains("stand-on"));
    write(&path, head(), &s.inputs, &s.loads, &s.wanted, &token, &at)
        .unwrap()
        .unwrap();
    assert_eq!(LineFile::open(&path).unwrap(), f);

    // The same line gives the same prints; another load at one structure
    // another print there and nowhere else.
    let again = path.with_file_name(format!("again{LINE_FILE_SUFFIX}"));
    let mut loads = s.loads.clone();
    write(
        &again,
        head(),
        &s.inputs,
        &loads,
        &s.wanted,
        &token,
        &|_| {},
    )
    .unwrap()
    .unwrap();
    let prints = |f: &LineFile| f.places.iter().map(|p| p.loads.clone()).collect::<Vec<_>>();
    assert_eq!(prints(&LineFile::open(&again).unwrap()), prints(&f));
    let l = (loads.library[0].loads.iter_mut())
        .find(|l| l.structure == "T4")
        .unwrap();
    l.local[2] += 1.0;
    l.factored[2] += 1.0;
    write(
        &again,
        head(),
        &s.inputs,
        &loads,
        &s.wanted,
        &token,
        &|_| {},
    )
    .unwrap()
    .unwrap();
    let other = prints(&LineFile::open(&again).unwrap());
    let differ: Vec<&str> = (f.places.iter().zip(&other))
        .filter(|(p, o)| p.loads != **o)
        .map(|(p, _)| p.structure.as_str())
        .collect();
    assert_eq!(differ, ["T4"]);
}

#[test]
fn a_damaged_a_newer_or_a_foreign_file_is_refused() {
    let s = solved();
    let path = folder("damaged").join(format!("example{LINE_FILE_SUFFIX}"));
    let token = CancelToken::new();
    write(
        &path,
        head(),
        &s.inputs,
        &s.loads,
        &s.wanted,
        &token,
        &|_| {},
    )
    .unwrap()
    .unwrap();
    let whole = std::fs::read(&path).unwrap();
    // Cut off anywhere: nothing of it.
    for keep in [0, 40, whole.len() / 2, whole.len() - 1] {
        std::fs::write(&path, &whole[..keep]).unwrap();
        let e = LineFile::open(&path).unwrap_err();
        assert!(e.contains("damaged"), "{keep}: {e}");
        assert!(e.contains("open the table from OHL-Design again"), "{e}");
    }
    // A figure changed in one structure's values: that structure says so,
    // the others read.
    let text = String::from_utf8(whole.clone()).unwrap();
    let f = {
        std::fs::write(&path, &whole).unwrap();
        LineFile::open(&path).unwrap()
    };
    let line = text.lines().nth(2).unwrap();
    let k = line.rfind(|c: char| c.is_ascii_digit()).unwrap();
    let mut other = line.to_owned();
    let digit = if &line[k..=k] == "1" { "2" } else { "1" };
    other.replace_range(k..=k, digit);
    std::fs::write(&path, text.replacen(line, &other, 1)).unwrap();
    assert!(f.values(0).unwrap_err().contains("damaged"));
    assert!(f.values(1).is_ok());
    // A newer version, whatever else it says.
    std::fs::write(
        &path,
        "{\"format\":\"ohl-line-structures\",\"version\":2,\"new\":1}\n",
    )
    .unwrap();
    let e = LineFile::open(&path).unwrap_err();
    assert!(e.contains("version 2 is newer"), "{e}");
    std::fs::write(&path, "{\"format\":\"something\",\"version\":1}\n").unwrap();
    assert!(
        LineFile::open(&path)
            .unwrap_err()
            .contains("not the structures of a line")
    );

    // Stopped: the file before stays, nothing is left beside it.
    std::fs::write(&path, &whole).unwrap();
    let stopped = CancelToken::new();
    stopped.cancel();
    let r = write(
        &path,
        head(),
        &s.inputs,
        &s.loads,
        &s.wanted,
        &stopped,
        &|_| {},
    );
    assert_eq!(r, Ok(None));
    assert_eq!(std::fs::read(&path).unwrap(), whole);
    let left = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
    assert_eq!(left, 1);
}

#[test]
fn a_line_written_after_its_file_is_noticed() {
    let dir = folder("since");
    let (file, source) = (dir.join("a"), dir.join("p.ohl"));
    std::fs::write(&source, "p").unwrap();
    std::fs::write(&file, "a").unwrap();
    let at = |p: &Path, after: u64| {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + after);
        let f = std::fs::File::options().append(true).open(p).unwrap();
        f.set_modified(t).unwrap();
        t
    };
    at(&source, 0);
    at(&file, 10);
    assert_eq!(written_since(&file, &source), None);
    let t = at(&source, 20);
    assert_eq!(written_since(&file, &source), Some(t));
    // (A project's last changes stand in the file beside it.)
    at(&source, 0);
    let beside = dir.join("p.ohl-wal");
    std::fs::write(&beside, "w").unwrap();
    let t = at(&beside, 30);
    assert_eq!(written_since(&file, &source), Some(t));
}
