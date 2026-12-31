// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl network library status` lists a route pinned to a release whose
//! entries its line lacks, with the command that puts them back; the
//! command, run as printed, does. On a throwaway PostgreSQL cluster
//! (without its binaries the test says so and passes).

use std::path::Path;
use std::process::Command;

use ohl_session::Session;
use ohl_store_pg::Network;
use ohl_store_pg::import::{ImportOptions, import};
use ohl_store_pg::library::LibraryCommand as L;
use ohl_store_pg::rights::RightsCommand as R;
use ohl_store_pg::testing::Cluster;

mod common;
use common::{example, root, text};

/// A route's entries gone, its pin there: found and put back by `program`
/// (`lists`: it lists them too).
fn found_and_put_back(program: &Path, lists: bool) {
    let Some(cluster) = Cluster::start("cli-lost") else {
        return;
    };
    cluster.create_db("net");
    let url = cluster.url("net");
    let file = cluster.scratch().join("line.ohl");
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    Session::open(&file)
        .unwrap()
        .import(&line, "admin")
        .unwrap();
    let net = Network::connect_writer(&url).unwrap();
    import(&net, &file, &ImportOptions::new("L1", "admin")).unwrap();
    let first = R::Bootstrap {
        user: "admin".into(),
    };
    net.rights_command("admin", &first).unwrap();
    let wires =
        std::fs::read_to_string(root().join("libraries/cables/acsr-examples.ohlw")).unwrap();
    let release = |tag: &str, text: String| {
        let kind = "cables".to_owned();
        let put = L::PutFile {
            kind: kind.clone(),
            file: "acsr.ohlw".into(),
            text,
            emergency: true,
        };
        net.library_command("admin", &put).unwrap();
        let (tag, notes) = (tag.to_owned(), String::new());
        let out = L::Release { kind, tag, notes };
        net.library_command("admin", &out).unwrap();
    };
    release("P0", wires.clone());
    release("P1", wires.replace("\"1.094 lbm/ft\"", "\"1.3675 lbm/ft\""));
    drop(net);
    cluster.wait_for_locks_gone("net");
    let ohl = |args: &str| {
        let out = Command::new(program)
            .args(["network", "library"])
            .args(args.split(' '))
            .args(["--database", &url, "--user", "admin"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{args}: {}", text(&out));
        cluster.wait_for_locks_gone("net");
        text(&out)
    };
    ohl("update-pins --line L1 --kind cables --release P0");
    ohl("update-pins --line L1 --route branch --kind cables --release P1");
    let status = || ohl("status");
    assert!(!status().contains("NOT CHECKED"), "{}", status());

    // Gone, as an older program let them go.
    let entries = |lose: bool| {
        let net = Network::connect_writer(&url).unwrap();
        let mut s = Session::open_on(Box::new(net.store("L1").unwrap()), "L1").unwrap();
        let held = s.route_library_entries();
        if lose {
            let gone: Vec<_> = held.iter().map(|e| (e.id(), None)).collect();
            s.library_pins_update_with("admin", &[], &gone, &Default::default(), "lost")
                .unwrap();
            s.clear_stale("admin", "branch").unwrap();
        }
        let stale = s.stale_routes().unwrap().contains_key("branch");
        drop((s, net));
        cluster.wait_for_locks_gone("net");
        (held, stale)
    };
    let (held, _) = entries(true);
    assert_eq!(held.len(), 1);
    assert!(entries(false).0.is_empty());
    let line = "--line L1 --route branch --kind cables --release P1";
    if lists {
        let said = status();
        let want = "NOT CHECKED: route branch is pinned to P1, but its entries are missing (wires)";
        assert!(said.contains(want), "{said}");
        assert!(
            said.contains(&format!("update-pins {line} --user admin")),
            "{said}"
        );
    }
    let said = ohl(&format!("update-pins {line}"));
    println!("{said}");
    let (now, stale) = entries(false);
    assert_eq!(now, held, "{said}");
    assert!(stale, "{said}");
    assert!(!status().contains("NOT CHECKED"));
}

#[test]
fn a_routes_lost_entries_are_listed_and_put_back() {
    found_and_put_back(Path::new(env!("CARGO_BIN_EXE_ohl")), true);
}

/// The same command of another version of the program (`OHL_OTHER`: its
/// path): by hand.
#[test]
#[ignore = "needs another version of the program"]
fn another_version_puts_them_back() {
    let other = std::env::var("OHL_OTHER").expect("OHL_OTHER");
    found_and_put_back(Path::new(&other), false);
}
