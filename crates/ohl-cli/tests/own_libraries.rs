// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A project's own wire, insulator assembly or structure type of the same
//! name as a shipped one (or one beside the file) but of other values: every
//! command reads the project's own. Read from the wrong place, nothing would
//! fail and the results would be another library's (until 2026-12-31 that was
//! so for `ohl thermal`, `staking`, `bom`, `spot` and `structures points`).

use std::path::{Path, PathBuf};

use ohl_session::Session;
use ohl_session::country::RouteEntry;

mod common;
use common::{example, ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const KINDS: [&str; 3] = ["cables", "structures", "insulators"];
const FILES: [&str; 3] = [
    "acsr-examples.ohlw",
    "type-02.ohls",
    "example-suspension.ohli",
];

/// `text` with every `old` as `new`, which must be there.
fn with(text: &str, old: &str, new: &str) -> String {
    assert!(text.contains(old), "{old} not in the file");
    text.replace(old, new)
}

/// The folders of a test: `beside/Structures` with the example's types, its
/// type-02 hanging its wires on the shipped assembly; `own/KIND` with the
/// same names and other values (INVENTED); `KIND.ohl` a project of the typed
/// example line holding only its own files of that kind.
struct Setup {
    dir: PathBuf,
    /// The own file of each kind.
    own: [String; 3],
}

impl Drop for Setup {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

impl Setup {
    fn new(tag: &str) -> Self {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-cli-own-{tag}-{}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        let shipped = |kind: &str, file: &str| root().join("libraries").join(kind).join(file);
        let hung = with(
            &read(example("Structures/type-02.ohls")),
            "length = \"3.500 m\"\nweight = \"900.0 N\"",
            "insulator = \"example-220-i\"",
        );
        let own = [
            // 25 % heavier.
            with(
                &read(shipped("cables", FILES[0])),
                "\"1.094 lbm/ft\"",
                "\"1.3675 lbm/ft\"",
            ),
            // Its arms 2 m lower, a foot 0.5 m further out.
            {
                let t = with(&hung, "\"0 m\", \"30 m\"]", "\"0 m\", \"28 m\"]");
                let (from, to) = foot(&t);
                with(&t, &from, &to)
            },
            // 1.5 m longer.
            with(
                &read(shipped("insulators", FILES[2])),
                "length = \"2.8 m\"",
                "length = \"4.3 m\"",
            ),
        ];
        let beside = dir.join("Structures");
        std::fs::create_dir_all(&beside).unwrap();
        for e in std::fs::read_dir(example("Structures")).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                std::fs::copy(e.path(), beside.join(e.file_name())).unwrap();
            }
        }
        std::fs::write(beside.join(FILES[1]), &hung).unwrap();
        let line = ohl_line::Line::load(&example("synthetic-line-typed.ohl.json")).unwrap();
        for (k, kind) in KINDS.iter().enumerate() {
            // The other files of the kind with it: a kind held is read from
            // the project alone.
            let folder = dir.join("own").join(kind);
            std::fs::create_dir_all(&folder).unwrap();
            if *kind == "structures" {
                for e in std::fs::read_dir(&beside).unwrap() {
                    let e = e.unwrap();
                    std::fs::copy(e.path(), folder.join(e.file_name())).unwrap();
                }
            }
            std::fs::write(folder.join(FILES[k]), &own[k]).unwrap();
            let mut s = Session::open(&dir.join(format!("{kind}.ohl"))).unwrap();
            s.import(&line, "ana").unwrap();
            for e in std::fs::read_dir(&folder).unwrap() {
                let e = e.unwrap();
                let name = e.file_name().into_string().unwrap();
                let kind = if name.ends_with(".ohls") || k != 1 {
                    kind
                } else {
                    continue;
                };
                s.put_library_file("ana", kind, &name, &read(e.path()))
                    .unwrap();
            }
        }
        Self { dir, own }
    }

    /// Projects of the line with a wire library: `model.ohl` the shipped one,
    /// `heavy.ohl` the own; `main.ohl` and `branch.ohl` the shipped one, that
    /// route holding the own version of the wire.
    fn projects_of_two_versions(&self) {
        let shipped = std::fs::read_to_string(self.other("cables").join(FILES[0])).unwrap();
        let line = ohl_line::Line::load(&example("synthetic-line-typed.ohl.json")).unwrap();
        let project = |name: &str, wires: &str| {
            let mut p = Session::open(&self.dir.join(format!("{name}.ohl"))).unwrap();
            p.import(&line, "ana").unwrap();
            p.put_library_file("ana", "cables", FILES[0], wires)
                .unwrap();
            p
        };
        project("model", &shipped);
        project("heavy", &self.own[0]);
        for route in ["main", "branch"] {
            let entry = RouteEntry {
                kind: "cables".into(),
                file: FILES[0].into(),
                entry: "acsr-drake-26-7".into(),
                version: "0123456789abcdef".into(),
                text: self.own[0].clone(),
                routes: vec![route.into()],
            };
            let own = [(entry.id(), Some(entry))];
            project(route, &shipped)
                .library_pins_update_with("ana", &[], &own, &Default::default(), "pins")
                .unwrap();
        }
    }

    /// The folder of the files the project does not hold: the shipped ones,
    /// the types beside the project.
    fn other(&self, kind: &str) -> PathBuf {
        match kind {
            "structures" => self.dir.join("Structures"),
            _ => root().join("libraries").join(kind),
        }
    }

    /// `ohl` with `args` (`P`: the project of `kind`, `E/`: the example's
    /// folder, `OUT`: the table written) and what it wrote; for no table,
    /// what it printed from `from` on.
    fn run(&self, args: &str, kind: &str, given: Option<(&str, &Path)>) -> (String, String) {
        let ex = example("").display().to_string();
        let mut a: Vec<String> = args
            .split(' ')
            .map(|w| match w {
                "P" => format!("{kind}.ohl"),
                "OUT" => "out.csv".into(),
                w => match w.strip_prefix("E/") {
                    Some(f) => format!("{ex}{f}"),
                    None => w.replace('_', " "),
                },
            })
            .collect();
        if let Some((option, folder)) = given {
            a.extend([option.to_owned(), folder.display().to_string()]);
        }
        let out = self.dir.join("out.csv");
        std::fs::remove_file(&out).ok();
        let a: Vec<&str> = a.iter().map(String::as_str).collect();
        let r = ohl_in(&self.dir, &a);
        let said = text(&r);
        assert!(r.status.code().is_some_and(|c| c != 2), "{a:?}: {said}");
        assert!(!said.contains("error"), "{a:?}: {said}");
        let table = std::fs::read_to_string(&out).unwrap_or_else(|_| {
            let from = said.find("matched to the joints").expect(&said);
            said[from..].split("\n\n").next().unwrap().to_owned()
        });
        (table, said)
    }

    /// `args` on the project of each of `kinds` reads that project's own
    /// file: the same table as with the folder of the own files given, and
    /// not the one with the other files.
    fn reads_its_own(&self, args: &str, kinds: &[(&str, &str)]) {
        for (kind, option) in kinds {
            let (own, said) = self.run(args, kind, None);
            let folder = self.dir.join("own").join(kind);
            let (truth, _) = self.run(args, kind, Some((option, &folder)));
            let (other, over) = self.run(args, kind, Some((option, &self.other(kind))));
            assert_ne!(truth, other, "{args}: {kind}: the values do not show");
            assert_eq!(own, truth, "{args}: {kind}: {said}");
            // The option taken instead of the project's own is said.
            let note = format!(
                "note: {kind}: {} taken, not the project's own",
                self.other(kind).display()
            );
            assert_eq!(over.matches(&note).count(), 1, "{args}: {kind}: {over}");
            assert!(
                !said.contains("not the project's own"),
                "{args}: {kind}: {said}"
            );
        }
    }
}

/// A foot of the type and the same 0.5 m further out, as written.
fn foot(text: &str) -> (String, String) {
    let at = text.find("id = \"L0A\"\n").expect("the foot");
    let line = text[at..].lines().nth(1).unwrap();
    let x: f64 = line
        .split('"')
        .nth(1)
        .unwrap()
        .trim_end_matches(" m")
        .parse()
        .unwrap();
    let first = format!("\"{}\"", line.split('"').nth(1).unwrap());
    let moved = line.replacen(&first, &format!("\"{} m\"", x + 0.5 * x.signum()), 1);
    let head = "id = \"L0A\"\n";
    (format!("{head}{line}"), format!("{head}{moved}"))
}

const WIRE: (&str, &str) = ("cables", "--library");
const TYPE: (&str, &str) = ("structures", "--structures");
const ASSEMBLY: (&str, &str) = ("insulators", "--insulators");

/// The conductor temperatures the ground clearance allows (the case that was
/// silent: a limit of a lighter wire, a shorter string or higher arms is too
/// high).
#[test]
fn the_temperature_limits_are_those_of_the_projects_own_libraries() {
    let s = Setup::new("thermal");
    let on = "P --weather E/weather-cases.ohlwc --terrain E/synthetic-survey.csv";
    let kinds = [WIRE, TYPE, ASSEMBLY];
    s.reads_its_own(
        &format!("thermal clearance-limit {on} --case max_temperature --clearance 9 --csv OUT"),
        &kinds,
    );
    s.reads_its_own(
        &format!(
            "thermal clearance-check {on} --case max_temperature --clearance 5 \
             --ambient E/thermal-ambient.ohlta --current 1200 --csv OUT"
        ),
        &kinds,
    );
    std::fs::write(
        s.dir.join("r.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Invented\"\n\n[[rule]]\n\
         name = \"Ground\"\ntarget = \"ground\"\nvertical = \"9 m\"\n",
    )
    .unwrap();
    s.reads_its_own(
        &format!("report thermal-limit {on} --case max_temperature --rules r.ohlr --csv OUT"),
        &kinds,
    );
}

/// The feet staked, the wire lengths of the bill, the structures proposed
/// and the joints matched.
#[test]
fn staking_the_bill_the_spotting_and_the_points_read_the_projects_own() {
    let s = Setup::new("others");
    s.reads_its_own("staking P --feet-csv OUT", &[TYPE]);
    s.reads_its_own("bom P --wires-csv OUT", &[WIRE, TYPE, ASSEMBLY]);
    s.reads_its_own(
        "spot P --route main --terrain E/synthetic-survey.csv --cost E/unit-costs.ohlcost \
         --wire-type acsr-drake-26-7 --tension 20 --clearance 7 --step 10 --max-span 450 \
         --pin 310:type-02 --report OUT",
        &[WIRE, ("structures", "--types"), ASSEMBLY],
    );
    s.reads_its_own("structures points P --structure T5 --to type-02", &[TYPE]);
}

/// `ohl project apply --solve` on a wire only the project has.
#[test]
fn a_command_is_solved_on_the_projects_own_wires() {
    let s = Setup::new("solve");
    let project = s.dir.join("own-wire.ohl");
    let line = std::fs::read_to_string(example("synthetic-line.ohl.json")).unwrap();
    let rename = |t: &str| with(t, "acsr-drake-26-7", "invented-wire");
    let mut session = Session::open(&project).unwrap();
    session
        .import(&ohl_line::Line::from_json(&rename(&line)).unwrap(), "ana")
        .unwrap();
    session
        .put_library_file("ana", "cables", FILES[0], &rename(&s.own[0]))
        .unwrap();
    drop(session);
    let out = ohl_in(
        &s.dir,
        &[
            "project",
            "apply",
            "own-wire.ohl",
            "--user",
            "ana",
            "--solve",
            "{\"op\": \"move_structure\", \"id\": \"T4\", \"position\": [945.0, 52.1, 510.0]}",
        ],
    );
    let said = text(&out);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("full solve of 3 sections"), "{said}");
    assert!(!said.contains("not solved"), "{said}");
    // And on the project's own structure types and assemblies.
    for kind in KINDS {
        let command = "{\"op\": \"move_structure\", \"id\": \"T4\", \
                       \"position\": [945.0, 52.1, 510.0]}";
        let project = format!("{kind}.ohl");
        let args = [
            "project", "apply", &project, "--user", "ana", "--solve", command,
        ];
        let said = text(&ohl_in(&s.dir, &args));
        assert!(said.contains("full solve of 3 sections"), "{kind}: {said}");
        assert!(!said.contains("not solved"), "{kind}: {said}");
        assert!(!said.contains("fail to solve"), "{kind}: {said}");
    }
    // The first structure on a type put by the command itself.
    let typed = std::fs::read_to_string(example("synthetic-line-typed.ohl.json")).unwrap();
    let typed = ohl_line::Line::from_json(&typed).unwrap();
    let plain = s.dir.join("plain.ohl");
    let mut session = Session::open(&plain).unwrap();
    session
        .import(&ohl_line::Line::from_json(&line).unwrap(), "ana")
        .unwrap();
    for file in std::fs::read_dir(s.other("structures")).unwrap() {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        if name.ends_with(".ohls") {
            let text = std::fs::read_to_string(file.path()).unwrap();
            session
                .put_library_file("ana", "structures", &name, &text)
                .unwrap();
        }
    }
    drop(session);
    let command = serde_json::json!({
        "op": "put", "kind": "structure", "id": "T4",
        "value": typed.structure("T4").unwrap(),
    });
    let args = [
        "project",
        "apply",
        "plain.ohl",
        "--user",
        "ana",
        "--solve",
        &command.to_string(),
    ];
    let said = text(&ohl_in(&s.dir, &args));
    assert!(said.contains("full solve of 3 sections"), "{said}");
    assert!(!said.contains("solved without"), "{said}");
    assert!(!said.contains("not solved"), "{said}");
}

/// `ohl project apply --solve` with a command that puts a library file: solved
/// on what it holds then (before 2027-01-01, on the libraries as they were
/// before the command), alone and in one change with an edit of the line.
#[test]
fn a_command_that_changes_a_library_is_solved_on_it() {
    let s = Setup::new("solve-library");
    let line = std::fs::read_to_string(example("synthetic-line.ohl.json")).unwrap();
    let rename = |t: &str| with(t, "acsr-drake-26-7", "invented-wire");
    let put = serde_json::json!({
        "op": "put", "kind": "library", "id": format!("cables/{}", FILES[0]),
        "value": {
            "id": format!("cables/{}", FILES[0]), "kind": "cables", "name": FILES[0],
            "text": rename(&s.own[0]),
        },
    });
    let moved = serde_json::json!({
        "op": "move_structure", "id": "T4", "position": [945.0, 52.1, 510.0],
    });
    let both = serde_json::json!({"op": "batch", "commands": [moved, put]});
    for (name, command, fails) in [
        ("moved", &moved, true),
        ("put", &put, false),
        ("both", &both, false),
    ] {
        let file = format!("{name}.ohl");
        let mut session = Session::open(&s.dir.join(&file)).unwrap();
        session
            .import(&ohl_line::Line::from_json(&rename(&line)).unwrap(), "ana")
            .unwrap();
        drop(session);
        let command = command.to_string();
        let args = [
            "project", "apply", &file, "--user", "ana", "--solve", &command,
        ];
        let out = ohl_in(&s.dir, &args);
        let said = text(&out);
        assert!(out.status.success(), "{name}: {said}");
        assert_eq!(said.contains("not solved"), fails, "{name}: {said}");
        assert_eq!(said.contains("a library changed"), !fails, "{name}: {said}");
    }
}

/// A route on a wire of its own version (the same name, 25 % heavier): the
/// limits of its sections are those of that wire, the others' the model's;
/// structures are proposed along it on that wire.
#[test]
fn a_routes_own_version_of_a_wire_is_read() {
    let s = Setup::new("route");
    s.projects_of_two_versions();
    let limits = |project: &str| {
        let (table, _) = s.run(
            "thermal clearance-limit P --weather E/weather-cases.ohlwc --case max_temperature \
             --terrain E/synthetic-survey.csv --clearance 9 --csv OUT",
            project,
            None,
        );
        // (The version read is named with the wire.)
        let table = table.replace("__0123456789ab", "");
        let rows: Vec<String> = table.lines().map(str::to_owned).collect();
        assert_eq!(rows.len(), 4, "{table}");
        rows
    };
    let (model, heavy) = (limits("model"), limits("heavy"));
    let (main, branch) = (limits("main"), limits("branch"));
    // S1 and S2 on the main route, S3 on the branch.
    assert_ne!(model[1], heavy[1]);
    assert_eq!(main[1..3], heavy[1..3]);
    // (Their clearances 1 mm apart: the branch's jumper hangs from T3 too.)
    let limit = |row: &str| row.split(',').take(4).collect::<Vec<_>>().join(",");
    for k in 1..3 {
        assert_eq!(limit(&branch[k]), limit(&model[k]));
    }

    let proposed = |project: &str| {
        s.run(
            "spot P --route main --terrain E/synthetic-survey.csv --cost E/unit-costs.ohlcost \
             --wire-type acsr-drake-26-7 --tension 20 --clearance 7 --step 10 --max-span 450 \
             --report OUT",
            project,
            None,
        )
        .0
    };
    let (model, heavy) = (proposed("model"), proposed("heavy"));
    assert_ne!(model, heavy);
    assert_eq!(proposed("main"), heavy);
    assert_eq!(proposed("branch"), model);
}

/// Another line beside this one: the example line 20 m to the north
/// (`this.ohl.json`), and the folder `both` whose libraries hold the shipped
/// entries and the own ones, these under names of their own (`…-own`).
fn beside_another(s: &Setup) {
    let mut line = ohl_line::Line::load(&example("synthetic-line-typed.ohl.json")).unwrap();
    line.name = "this".into();
    for x in &mut line.structures {
        x.position[1] += 20.0;
    }
    for p in &mut line.alignment_points {
        p.position[1] += 20.0;
    }
    std::fs::write(s.dir.join("this.ohl.json"), line.to_json()).unwrap();
    for (k, kind) in KINDS.iter().enumerate() {
        let to = s.dir.join("both").join(kind);
        std::fs::create_dir_all(&to).unwrap();
        for e in std::fs::read_dir(s.other(kind)).unwrap() {
            let e = e.unwrap();
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
        let id = IDS[k];
        let named = with(
            &s.own[k],
            &format!("id = \"{id}\""),
            &format!("id = \"{id}-own\""),
        );
        // (One entry of the file: the others are there under their names.)
        let named = match named.match_indices("[[cable]]").nth(1) {
            Some((end, _)) => named[..end].to_owned(),
            None => named,
        };
        std::fs::write(to.join(format!("own-{}", FILES[k])), named).unwrap();
    }
    // (The type of the own assembly.)
    let hung = std::fs::read_to_string(s.other("structures").join(FILES[1])).unwrap();
    let hung = with(&hung, "\"example-220-i\"", "\"example-220-i-own\"");
    let hung = with(&hung, "id = \"type-02\"", "id = \"type-02-long\"");
    std::fs::write(s.dir.join("both/structures/long.ohls"), hung).unwrap();
}

const IDS: [&str; 3] = ["acsr-drake-26-7", "type-02", "example-220-i"];

/// Another project's line is solved with that project's own libraries: the
/// clearances to it are those to the same line on the entries of the same
/// values under names of their own. (Until 2026-12-31 this line's libraries
/// were taken: a heavier wire of the project crossing above hung too high.)
#[test]
fn another_projects_line_is_solved_on_its_own_libraries() {
    let s = Setup::new("other-line");
    beside_another(&s);
    std::fs::write(
        s.dir.join("r.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Invented\"\n\n[[rule]]\n\
         name = \"Others\"\ntarget = \"other_lines\"\nradial = \"60 m\"\n",
    )
    .unwrap();
    let text = std::fs::read_to_string(example("synthetic-line-typed.ohl.json")).unwrap();
    std::fs::write(s.dir.join("other.ohl.json"), &text).unwrap();
    let both = "--library both/cables --structures both/structures --insulators both/insulators";
    let line = "line this.ohl.json --rules r.ohlr --weather E/weather-cases.ohlwc \
                --case max_temperature --clearance-csv OUT --other-line";
    let report = "report wires this.ohl.json --rules r.ohlr --weather E/weather-cases.ohlwc \
                  --case max_temperature --csv OUT --other-line";
    for command in [line, report] {
        let to = |other: &str| s.run(&format!("{command} {other}"), "", None);
        let shipped = to(&format!("other.ohl.json {both}")).0;
        assert!(shipped.lines().count() > 5, "{shipped}");
        for (k, kind) in KINDS.iter().enumerate() {
            let (from, own) = match k {
                2 => (IDS[1], "type-02-long".to_owned()),
                _ => (IDS[k], format!("{}-own", IDS[k])),
            };
            let named = with(&text, &format!("\"{from}\""), &format!("\"{own}\""));
            std::fs::write(s.dir.join("named.ohl.json"), named).unwrap();
            let truth = to(&format!("named.ohl.json {both}")).0;
            assert_ne!(truth, shipped, "{kind}: the values do not show");
            let (read, said) = to(&format!("{kind}.ohl"));
            assert_eq!(read, truth, "{command} {kind}.ohl: {said}");
            let source = format!("{kind}: the project's");
            assert!(said.contains(&source), "{said}");
            // An option is this line's: the project's own stay.
            let (read, said) = to(&format!("{kind}.ohl {both}"));
            assert_eq!(read, truth, "{command} {kind}.ohl {both}: {said}");
        }
    }

    // A route's own version of the wire in the other project.
    s.projects_of_two_versions();
    let rows = |other: &str, section: &str| -> Vec<String> {
        let (table, _) = s.run(&format!("{line} {other}.ohl"), "", None);
        let to = format!(":{section},");
        let rows: Vec<String> = (table.lines())
            .filter(|l| l.contains(&to))
            .map(str::to_owned)
            .collect();
        assert!(!rows.is_empty(), "{to}: {table}");
        rows
    };
    assert_ne!(rows("model", "S2"), rows("heavy", "S2"));
    assert_eq!(rows("main", "S2"), rows("heavy", "S2"));
    assert_eq!(rows("branch", "S2"), rows("model", "S2"));
}

/// Another project whose own libraries do not hold what its line names is not
/// checked against, whatever this line's or the shipped libraries hold.
#[test]
fn another_project_without_its_entries_is_not_checked() {
    let s = Setup::new("other-missing");
    beside_another(&s);
    std::fs::write(
        s.dir.join("r.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"Invented\"\n\n[[rule]]\n\
         name = \"Others\"\ntarget = \"other_lines\"\nradial = \"1 m\"\n",
    )
    .unwrap();
    let args = "line this.ohl.json --rules r.ohlr --clearance-csv OUT --other-line";
    let (_, said) = s.run(&format!("{args} cables.ohl"), "", None);
    assert!(!said.contains("NOT CHECKED"), "{said}");
    let to_other = "(invented coordinates):S";
    let line = ohl_line::Line::load(&example("synthetic-line-typed.ohl.json")).unwrap();
    for (k, kind) in KINDS.iter().enumerate() {
        let name = format!("no-{kind}");
        let mut p = Session::open(&s.dir.join(format!("{name}.ohl"))).unwrap();
        p.import(&line, "ana").unwrap();
        let own = s.own[k].replace(&format!("\"{}\"", IDS[k]), "\"another-one\"");
        p.put_library_file("ana", kind, FILES[k], &own).unwrap();
        drop(p);
        let (table, said) = s.run(&format!("{args} {name}.ohl"), "", None);
        let note = format!("NOT CHECKED, NOT ON THE SAFE SIDE: the line of {name}.ohl");
        assert!(said.contains(&note), "{kind}: {said}");
        // (Its one file of types lacks the line's first type too.)
        let lacks = ["acsr-drake-26-7", "\"type-01\"", "example-220-i"][k];
        let read = said.split(&note).nth(1).unwrap();
        assert!(read.contains(lacks), "{kind}: {said}");
        assert!(!table.contains(to_other), "{kind}: {table}");
        // The other project beside it is still checked.
        let (table, said) = s.run(
            &format!("{args} {name}.ohl --other-line cables.ohl"),
            "",
            None,
        );
        assert!(said.contains(&note), "{kind}: {said}");
        assert!(table.contains(to_other), "{kind}: {table}");
    }
}
