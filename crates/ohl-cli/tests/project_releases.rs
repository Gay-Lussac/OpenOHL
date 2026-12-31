// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What `ohl project revert` and `ohl project merge` print where a route
//! has library releases of its own: they stay, said on a line of its own.

use ohl_session::Session;
use ohl_session::country::RouteEntry;

mod common;
use common::{example, ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const STAY: &str = "\n  The library releases of their own that route branch holds stay as they are \
                    now, not as what is brought in had them\n";

#[test]
fn a_revert_and_a_merge_say_that_the_routes_releases_stay() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-releases-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let project = dir.join("p.ohl");
    let mut s = Session::open(&project).unwrap();
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    s.import(&line, "ana").unwrap();
    // The route `branch` on a wire 25 % heavier than the model's of the
    // same name (INVENTED).
    let wires =
        std::fs::read_to_string(root().join("libraries/cables/acsr-examples.ohlw")).unwrap();
    s.put_library_file("ana", "cables", "acsr-examples.ohlw", &wires)
        .unwrap();
    let entry = RouteEntry {
        kind: "cables".into(),
        file: "acsr-examples.ohlw".into(),
        entry: "acsr-drake-26-7".into(),
        version: "0123456789abcdef".into(),
        text: wires.replace("\"1.094 lbm/ft\"", "\"1.3675 lbm/ft\""),
        routes: vec!["branch".into()],
    };
    let own = [(entry.id(), Some(entry.clone()))];
    s.library_pins_update_with("ana", &[], &own, &Default::default(), "pins")
        .unwrap();
    s.commit("ana", "as imported").unwrap();
    // A branch with a library file more, and a structure moved on main.
    s.create_branch("ana", "alt", None).unwrap();
    s.checkout("ana", "alt").unwrap();
    s.put_library_file("ana", "notes", "of-alt.txt", "INVENTED")
        .unwrap();
    // (Another release of the route there, and another on main.)
    let changed = |s: &mut Session, version: &str| {
        let next = RouteEntry {
            version: version.into(),
            ..entry.clone()
        };
        let entries = [(entry.id(), None), (next.id(), Some(next))];
        s.library_pins_update_with("ana", &[], &entries, &Default::default(), "pins")
            .unwrap();
    };
    changed(&mut s, "aaaaaaaaaaaaaaaa");
    s.commit("ana", "a file more").unwrap();
    s.checkout("ana", "main").unwrap();
    let position = s.line().structure("T2").unwrap().position;
    let id = "T2".to_owned();
    let position = [position[0] + 2.0, position[1], position[2]];
    s.apply("ana", ohl_session::Command::MoveStructure { id, position })
        .unwrap();
    changed(&mut s, "bbbbbbbbbbbbbbbb");
    let moved = s.commit("ana", "T2 moved").unwrap().id;
    let entry = s.route_library_entries().remove(0);
    drop(s);
    let out = ohl_in(&dir, &["project", "diff", "p.ohl", "alt", "main"]);
    let said = text(&out);
    let change = "Route branch: wire acsr-drake-26-7 of file acsr-examples.ohlw, from version \
                  aaaaaaaa to version bbbbbbbb";
    assert!(out.status.success() && said.contains(change), "{said}");
    let out = ohl_in(&dir, &["project", "check-routes", "p.ohl"]);
    let said = text(&out);
    assert!(
        said.contains("3 revisions keep the library releases their routes held"),
        "{said}"
    );

    for (what, name) in [("revert", moved.as_str()), ("merge", "alt")] {
        let out = ohl_in(&dir, &["project", what, "p.ohl", name, "--user", "ana"]);
        let said = text(&out);
        assert!(out.status.success(), "{what}: {said}");
        assert!(said.contains(STAY), "{what}: {said}");
        let s = Session::open(&project).unwrap();
        assert_eq!(s.route_library_entries(), std::slice::from_ref(&entry));
    }
}
