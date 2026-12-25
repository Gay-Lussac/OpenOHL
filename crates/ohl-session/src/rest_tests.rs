// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project lines at rest ([`crate::lines`]): nothing of them in memory,
//! made again when asked for, the same.

use std::time::Duration;

use super::*;
use crate::in_place_tests::{Rng, command, rich, settings_command};
use crate::trees::Side;
use crate::versions::{Choices, MAIN};

type Keys = BTreeSet<(Kind, String)>;

/// A project of split trees (as a network's models), its main line
/// committed, and the branches `p0`, `p1` and `p2`.
fn with_branches(name: &str) -> Session {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-rest-{}-{name}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ohl");
    std::fs::remove_file(&path).ok();
    let mut s = Session::open(&path).unwrap();
    s.set_split_trees(true);
    s.import(&rich(), "ana").unwrap();
    s.commit("ana", "first").unwrap();
    for k in 0..3 {
        s.create_line("ana", &format!("p{k}"), MAIN).unwrap();
    }
    s
}

/// Something done on `line`, refused or not.
fn act(s: &mut Session, line: &str, rng: &mut Rng) {
    let done = s.with_line(line, |s| {
        match rng.below(14) {
            0 => s.undo("ana").map(|_| ()),
            1 => s.redo("ana").map(|_| ()),
            2..=4 => s.commit("ana", "work").map(|_| ()),
            5 => {
                let c = settings_command(s, rng);
                s.apply("ana", c).map(|_| ())
            }
            6 => {
                let text = (rng.below(4) > 0).then(|| format!("x = {}", rng.below(3)));
                let changes = vec![("cables".to_owned(), "pin.ohlw".to_owned(), text)];
                s.library_pins_update("ana", &changes, &BTreeMap::new(), "pins")
                    .map(|_| ())
            }
            7 => {
                // The defaults: a line whose settings are its own.
                let mut d = s.line().defaults;
                d.jumper_stiffness_factor = 0.5 + 0.1 * rng.below(3) as f64;
                let c = s.defaults_command(d);
                s.apply("ana", c).map(|_| ())
            }
            8 => {
                let from = ["main", "p0", "p1", "p2"][rng.below(4)];
                let plan = s.bring_in_plan(from, &Choices::new())?;
                let choices = (plan.0.iter())
                    .map(|c| (c.key.clone(), crate::versions::Side::Theirs))
                    .collect();
                s.bring_in("ana", from, &choices).map(|_| ())
            }
            _ => {
                let c = command(s, rng);
                s.apply("ana", c).map(|_| ())
            }
        }
    });
    // (Many are refused: then nothing changed.)
    drop(done);
}

/// What is told of line `name` without a word on whether it is in memory.
#[derive(Debug, PartialEq)]
struct Told {
    uncommitted: bool,
    /// Against its last revision, and against the main line's.
    differs: Vec<(crate::trees::Changed, usize)>,
    among: BTreeMap<(Kind, String), Object>,
}

fn told(s: &Session, name: &str, keys: &Keys) -> Told {
    let rest = s.at_rest(name);
    let trees = [name, MAIN].map(|l| {
        let rev = s.branch_revision(l).unwrap().unwrap();
        s.revision(&rev).unwrap().tree
    });
    let differs = trees
        .iter()
        .map(|t| {
            let d = if rest {
                s.differs_at_rest(t, name).unwrap()
            } else {
                s.differs(Side::Stored(t), Side::Line(name)).unwrap()
            };
            (d.objects, d.libraries.len())
        })
        .collect();
    let out = Told {
        differs,
        among: s.objects_among(name, keys).unwrap(),
        uncommitted: s.has_uncommitted(name).unwrap(),
    };
    assert_eq!(s.at_rest(name), rest, "{name}: not opened by a question");
    out
}

/// Random work on branches and the main line; after each step every branch
/// let go of: what is asked of it at rest is told the same, and it is made
/// again the same, object by object, with its versions, line and indexes.
#[test]
fn a_line_at_rest_is_made_again_the_same() {
    let (mut copied, mut whole) = (0, 0);
    for seed in 1..=6u64 {
        let mut s = with_branches(&format!("same-{seed}"));
        let mut rng = Rng(seed * 104_729);
        for n in 0..60 {
            let line = ["main", "p0", "p1", "p2"][rng.below(4)];
            act(&mut s, line, &mut rng);
            let at = format!("seed {seed}, step {n} on {line}");
            // Objects of the main line, half of them no branch changed,
            // and what the branches have of their own.
            let mut keys: Keys = (s.object_keys())
                .filter(|k| k.0 != Kind::Library)
                .step_by(1 + rng.below(9))
                .cloned()
                .collect();
            keys.insert((Kind::Structure, "nowhere".into()));
            let names = ["p0", "p1", "p2"];
            for name in names {
                let own = s.own_rows_for_tests(name);
                keys.extend(own.into_iter().filter(|k| k.0 != Kind::Library));
            }
            let before = names.map(|name| {
                let o = s.other(name).unwrap();
                let state = (o.objects.clone(), o.line.clone(), o.spatial.clone());
                (state, told(&s, name, &keys))
            });
            s.rest_lines(Duration::ZERO, 0).unwrap();
            assert_eq!(s.lines_awake(), 1, "{at}: the main line alone");
            for (name, (state, was)) in names.into_iter().zip(before) {
                assert!(s.at_rest(name));
                let now = told(&s, name, &keys);
                assert!(now == was, "{at}: {name} at rest: {now:?}\n{was:?}");
                let o = s.other(name).unwrap();
                assert!(o.objects == state.0, "{at}: {name}'s objects");
                assert!(o.line == state.1, "{at}: {name}'s line");
                assert!(o.spatial == state.2, "{at}: {name}'s index entries");
                match &o.index {
                    Some(i) => {
                        copied += 1;
                        assert!(
                            **i == ohl_line::index::LineIndex::of(&o.line),
                            "{at}: {name}'s reference index"
                        );
                    }
                    None => whole += 1,
                }
            }
        }
        s.check_kept().unwrap();
    }
    // Both ways met: from the main line's, and read whole.
    assert!(
        copied > 200 && whole > 200,
        "{copied} copied, {whole} whole"
    );
}

/// Which lines stay in memory: the main line, the current one, the last
/// worked on; not one only read. A project file's all stay.
#[test]
fn a_line_only_read_or_long_unused_is_let_go() {
    let mut s = with_branches("which");
    let hour = Duration::from_secs(3600);
    s.rest_lines(hour, 16).unwrap();
    assert_eq!(s.lines_awake(), 1);
    // Read: in memory until the next look.
    s.line_named("p0").unwrap();
    assert_eq!(s.lines_awake(), 2);
    assert_eq!(s.rest_lines(hour, 16).unwrap(), 1);
    // Worked on: they stay, the last ones where there are too many.
    for name in ["p0", "p1", "p2"] {
        s.with_line(name, |_| Ok(())).unwrap();
    }
    assert_eq!(s.rest_lines(hour, 16).unwrap(), 0);
    assert_eq!(s.rest_lines(hour, 2).unwrap(), 1);
    assert!(s.at_rest("p0") && !s.at_rest("p1") && !s.at_rest("p2"));
    // The main line stays while another is the current one.
    s.select_line("p1").unwrap();
    assert_eq!(s.rest_lines(Duration::ZERO, 0).unwrap(), 1);
    assert!(!s.at_rest(MAIN) && !s.at_rest("p1") && s.at_rest("p2"));
    assert!(s.is_line("p2") && s.lines().unwrap().len() == 4);
    // Not within a unit of work.
    s.unit(|s| {
        assert_eq!(s.rest_lines(Duration::ZERO, 0)?, 0);
        Ok(())
    })
    .unwrap();
    s.set_split_trees(false);
    assert_eq!(s.rest_lines(Duration::ZERO, 0).unwrap(), 0);
}

/// A unit of work that failed on a branch at rest leaves it as it was.
#[test]
fn a_failed_unit_on_a_line_at_rest_leaves_it_as_it_was() {
    let mut s = with_branches("unit");
    s.rest_lines(Duration::ZERO, 0).unwrap();
    let mut rng = Rng(77);
    let was = s.other("p1").unwrap().objects.clone();
    s.rest_lines(Duration::ZERO, 0).unwrap();
    for _ in 0..20 {
        let failed = s.atomically(|s| {
            s.with_line("p1", |s| {
                for _ in 0..3 {
                    let c = command(s, &mut rng);
                    s.apply("ana", c).ok();
                }
                Ok(())
            })?;
            Err::<(), _>(refused("at the end"))
        });
        assert!(failed.is_err());
        assert!(s.other("p1").unwrap().objects == was);
        s.rest_lines(Duration::ZERO, 0).unwrap();
        assert!(s.other("p1").unwrap().objects == was);
    }
}
