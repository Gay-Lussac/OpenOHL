// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project working-set`: set, shown (the file only read) and taken
//! away again, each user's their own; a route not in the line, a user
//! with no role, both options and a missing file refused, nothing
//! written.

mod common;
use common::{ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn a_working_set_is_set_shown_and_cleared() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-project-working-set-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("line.ohl");
    let line =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let run = |more: &[&str]| {
        let mut args = vec!["project", "working-set", "line.ohl", "--user"];
        args.extend(more);
        let out = ohl_in(&dir, &args);
        (out.status.success(), text(&out))
    };
    // None yet; showing only reads the file.
    let before = std::fs::read(&file).unwrap();
    let (ok, t) = run(&["tester"]);
    assert!(ok, "{t}");
    assert!(t.contains("tester: every route (2), no working set"), "{t}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    // Set: the file keeps it, for this user.
    let (ok, t) = run(&["tester", "--route", "branch"]);
    assert!(ok, "{t}");
    assert!(t.contains("tester: working set of 1 of 2 route(s)"), "{t}");
    assert!(t.contains("  branch"), "{t}");
    let kept = || {
        ohl_session::Session::open_read_only(&file)
            .unwrap()
            .working_set("tester")
            .cloned()
    };
    assert_eq!(kept(), Some(["branch".to_owned()].into()));
    let (ok, t) = run(&["tester"]);
    assert!(ok && t.contains("  branch"), "{t}");
    // Several; --route gives the whole set, not one more.
    let (ok, t) = run(&["tester", "--route", "main", "--route", "branch"]);
    assert!(ok && t.contains("2 of 2"), "{t}");
    let (ok, _) = run(&["tester", "--route", "main"]);
    assert!(ok);
    assert_eq!(kept(), Some(["main".to_owned()].into()));
    // Refused, the set as it was.
    for (args, why) in [
        (&["tester", "--route", "none-such"][..], "none-such"),
        (&["nobody", "--route", "main"], "nobody has no role"),
        (&["nobody"], "nobody has no role"),
        (&["tester", "--route", "main", "--every"], "cannot be used"),
    ] {
        let (ok, t) = run(args);
        assert!(!ok && t.contains(why), "{args:?}: {t}");
    }
    assert_eq!(kept(), Some(["main".to_owned()].into()));
    // Every route again.
    let (ok, t) = run(&["tester", "--every"]);
    assert!(ok && t.contains("every route (2)"), "{t}");
    assert_eq!(kept(), None);
    // A file that is not there is not made.
    let out = ohl_in(
        &dir,
        &["project", "working-set", "other.ohl", "--user", "tester"],
    );
    assert!(!out.status.success());
    assert!(!dir.join("other.ohl").exists());
}
