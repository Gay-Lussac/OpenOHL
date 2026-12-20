// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The session's reads of a whole line, timed on a project of one's own
//! (a country): opening, the working state, a first commit, a branch, an
//! edit committed on it, a version switch, a merge plan and a merge, the
//! line written whole as a file (`export`).
//!
//! ```bash
//! OHL_BENCH_FILE=/path/to/a/copy.ohl cargo test --profile bench-fast -p ohl-session country_session_benchmark -- --ignored --nocapture
//! ```
//!
//! The project is changed (a revision, a branch, a merge): give it a copy.

use super::*;
use crate::versions::{Choices, MAIN};
use std::path::PathBuf;
use std::time::Instant;

fn timed<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    println!("  {what}: {:.3} s", t.elapsed().as_secs_f64());
    out
}

#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture and OHL_BENCH_FILE"]
fn country_session_benchmark() {
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    let path = PathBuf::from(file);
    let mut s = timed("opened", || Session::open(&path).unwrap());
    println!("  objects: {}", s.objects.len());
    let user = s
        .users()
        .unwrap()
        .into_iter()
        .find(|(_, r)| *r == Role::Admin)
        .map(|(u, _)| u)
        .expect("an admin");
    timed("the working state", || s.working_state().unwrap());
    timed("the line written whole (export)", || s.export());
    timed("a first commit", || s.commit(&user, "first").unwrap());
    timed("a branch made", || {
        s.create_branch(&user, "b", None).unwrap()
    });
    timed("switched to the branch", || s.checkout(&user, "b").unwrap());
    // One structure turned on the branch, committed.
    let mut st = s.line().structures[0].clone();
    st.orientation_deg += 1.0;
    timed("a structure turned", || {
        s.apply(
            &user,
            Command::Put {
                kind: Kind::Structure,
                id: st.id.clone(),
                value: serde_json::to_value(&st).unwrap(),
                ord: None,
            },
        )
        .unwrap()
    });
    timed("the edit committed", || s.commit(&user, "turned").unwrap());
    timed("switched back to main", || s.checkout(&user, MAIN).unwrap());
    // Main diverging: another structure turned, so the merge is three-way.
    let mut other = s.line().structures[1].clone();
    other.orientation_deg += 1.0;
    s.apply(
        &user,
        Command::Put {
            kind: Kind::Structure,
            id: other.id.clone(),
            value: serde_json::to_value(&other).unwrap(),
            ord: None,
        },
    )
    .unwrap();
    timed("main's edit committed", || {
        s.commit(&user, "other").unwrap()
    });
    let plan = timed("the merge planned", || {
        s.merge_plan("b", &Choices::new()).unwrap()
    });
    println!(
        "  merge: {:?}, {} conflicts",
        plan.kind,
        plan.conflicts.len()
    );
    timed("merged", || {
        s.merge(&user, "b", None, &Choices::new()).unwrap()
    });
    timed("the status", || s.status().unwrap());
    drop(s);
    let s = timed("opened again", || Session::open(&path).unwrap());
    println!("  structures: {}", s.line().structures.len());
}
