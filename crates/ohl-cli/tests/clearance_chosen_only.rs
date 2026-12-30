// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line --clearance-route` and `--clearance-alignment` solve only the
//! sections and jumpers chosen, with what their solution reads (2026-12-30;
//! before, the whole line). What is found is the same to the byte: the table
//! of clearances, and every line printed on them. Compared with the same run
//! asked for the viewer (`--html`), which shows every section and so solves
//! the whole line. On the synthetic example line and an invented country,
//! with what joins sections in a solve: a string and a spacer shared, jumpers
//! between towers, tapped, taut and pulling, a set of parameters per route.

use std::path::Path;

use ohl_line::Line;
use serde_json::{Value, json};

mod common;
use common::{example, ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// Between the wires of the line, one with its own calculation and one
/// between two cases; the ground where there is one.
const RULES: &str = r#"
format = "ohl-clearance-rules"
version = 1
name = "Invented"

[[rule]]
name = "Wires"
target = "same_line"
radial = "9 m"

[[rule]]
name = "Wires by the ruling span"
target = "same_line"
radial = "9 m"
calculation = "initial-rs"

[[rule]]
name = "Wires in two cases"
target = "same_line"
radial = "9 m"
case_pairs = [["glaze ice", "everyday"]]
"#;

const GROUND: &str = r#"
[[rule]]
name = "Ground"
target = "ground"
vertical = "9 m"
radial = "8 m"
"#;

fn line() -> Line {
    Line::load(&example("synthetic-line.ohl.json")).unwrap()
}

/// `of` with its JSON changed.
fn changed(of: &Line, change: impl FnOnce(&mut Value)) -> Line {
    let mut v = serde_json::to_value(of).unwrap();
    change(&mut v);
    serde_json::from_value(v).unwrap()
}

/// The object `id` of `v`'s list `of`.
fn object<'v>(v: &'v mut Value, of: &str, id: &str) -> &'v mut Value {
    let list = v[of].as_array_mut().unwrap();
    list.iter_mut().find(|o| o["id"] == id).unwrap()
}

/// The branch from its second tower on, without a jumper: nothing joins it to
/// the main route.
fn apart(line: &Line) -> Line {
    let mut line = line.clone();
    let s3 = line.sections.iter_mut().find(|s| s.id == "S3").unwrap();
    s3.points.remove(0);
    line.jumpers.clear();
    line
}

/// [`apart`] with a second row of towers (route "twin") `off` m beside the
/// main route's, its two wires joined by a spacer.
fn twin(off: f64) -> Line {
    changed(&apart(&line()), |v| {
        let mut towers = Vec::new();
        for k in 1..=5 {
            let mut t = object(v, "structures", &format!("T{k}")).clone();
            t["id"] = json!(format!("U{k}"));
            t["routes"] = json!(["twin"]);
            let shift = |y: &mut Value| *y = json!(y.as_f64().unwrap() - off);
            shift(&mut t["position"][1]);
            for list in ["points", "wires"] {
                for p in t[list].as_array_mut().unwrap() {
                    shift(&mut p["position"][1]);
                }
            }
            towers.push(t);
        }
        let mut points = Vec::new();
        for k in [0, 4] {
            points.push(json!({"id": format!("U{k}"), "position": towers[k]["position"]}));
        }
        v["structures"].as_array_mut().unwrap().extend(towers);
        v["alignment_points"].as_array_mut().unwrap().extend(points);
        for id in ["S1", "S2"] {
            let mut s = object(v, "sections", id).clone();
            s["id"] = json!(format!("U-{id}"));
            s["circuit_name"] = json!("Twin");
            for p in s["points"].as_array_mut().unwrap() {
                p["structure"] = json!(p["structure"].as_str().unwrap().replace('T', "U"));
            }
            s["span_points"] = json!([
                {"label": "M", "span": 0, "at": {"fraction": 0.5}},
                {"label": "E", "span": 0, "at": {"fraction": 0.97}, "object": {"kind": "clamp"}}
            ]);
            v["sections"].as_array_mut().unwrap().push(s);
        }
        let route = json!({"id": "twin", "name": "Beside"});
        v["routes"].as_array_mut().unwrap().push(route);
        let on = json!({"id": "twin-a", "name": "Beside", "route": "twin", "points": ["U0", "U4"]});
        v["alignments"].as_array_mut().unwrap().push(on);
        v["spacers"] = json!([{
            "id": "X1", "a": {"section": "U-S1", "point": "M"},
            "b": {"section": "U-S2", "point": "M"}, "weight": 120.0
        }]);
    })
}

/// A jumper between a tower of the twin and one of the main route.
fn between() -> Value {
    json!({
        "id": "J-between", "cable": "acsr-drake-26-7",
        "from": {"structure": "U3", "set": 1}, "to": {"structure": "T3", "set": 1},
        "sag": 1.5, "temperature": 15.0
    })
}

/// `line` with `jumper`, its loads taken as `loads` says.
fn with_jumper(line: &Line, jumper: Value, loads: Option<&str>) -> Line {
    changed(line, |v| {
        if !v["jumpers"].is_array() {
            v["jumpers"] = json!([]);
        }
        v["jumpers"].as_array_mut().unwrap().push(jumper);
        if let Some(loads) = loads {
            v["solver"]["jumper_loads"] = json!(loads);
        }
    })
}

/// What a run printed and wrote.
struct Ran {
    status: Option<i32>,
    said: String,
    table: String,
}

/// The table of `own`, a part of the line solved, is that of `whole`, but for
/// the failures of sections not chosen: they are not looked for. How many
/// those are.
fn same_table(what: &str, own: &Ran, whole: &Ran) -> usize {
    let (mut mine, mut left) = (own.table.lines().peekable(), 0);
    for row in whole.table.lines() {
        if mine.next_if_eq(&row).is_some() {
            continue;
        }
        let of = (row.strip_prefix("not checked,"))
            .filter(|r| r.contains(": not solved: "))
            .and_then(|r| r.split("\"\": ").nth(1))
            .and_then(|r| r.split([' ', ':']).next())
            .unwrap_or_else(|| panic!("{what}: only with the whole line solved: {row}"));
        // (The sections chosen are listed with their tensions.)
        assert!(!own.said.contains(&format!("\n  {of} ")), "{what}: {row}");
        left += 1;
    }
    assert_eq!(mine.next(), None, "{what}: only with the part solved");
    left
}

struct Runs {
    dir: std::path::PathBuf,
}

impl Runs {
    fn new(name: &str) -> Self {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-chosen-{}-{name}", std::process::id())),
        );
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("r.ohlr"), RULES).unwrap();
        std::fs::write(dir.join("g.ohlr"), format!("{RULES}{GROUND}")).unwrap();
        Self { dir }
    }

    fn at(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }

    fn run(&self, line: &Line, more: &[&str]) -> Ran {
        let shown = |p: &Path| p.display().to_string();
        std::fs::write(self.at("l.ohl.json"), line.to_json()).unwrap();
        let mut args = vec!["line".to_owned(), self.at("l.ohl.json")];
        for (option, value) in [
            ("--structures", shown(&example("Structures"))),
            ("--insulators", shown(&example("Insulators"))),
            ("--library", shown(&root().join("libraries/cables"))),
            ("--weather", shown(&example("weather-cases.ohlwc"))),
            ("--clearance-csv", self.at("c.csv")),
        ] {
            args.extend([option.to_owned(), value]);
        }
        args.extend(more.iter().map(|m| (*m).to_owned()));
        let out = ohl(&args);
        let said = String::from_utf8(out.stdout).unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        let table = std::fs::read_to_string(self.at("c.csv"));
        Ran {
            status: out.status.code(),
            table: table.unwrap_or_else(|e| panic!("{e}: {said}\n{err}")),
            said,
        }
    }

    /// `line` with `choice` alone and with every section solved: the same
    /// found; what the first printed. `part`: whether the first solves a part.
    fn same(&self, what: &str, line: &Line, choice: &[&str], part: bool) -> Ran {
        std::fs::remove_file(self.at("c.csv")).ok();
        let own = self.run(line, choice);
        let page = self.at("v.html");
        let whole = self.run(line, &[choice, &["--html", &page]].concat());
        assert!(own.table.lines().count() > 10, "{what}: {}", own.table);
        if same_table(what, &own, &whole) == 0 {
            assert_eq!(own.status, whole.status, "{what}");
        }
        let words = "only the routes and alignments chosen are solved";
        assert_eq!(
            own.said.matches(words).count(),
            usize::from(part),
            "{what}: {}",
            own.said
        );
        assert!(!whole.said.contains(words), "{what}");
        // Every line printed is one of the whole line's run, in its order (but
        // how long it took and how many were solved; the notes, which name the
        // sections solved; the count of what is not checked).
        let own_words = ["note: ", "solved ", "NOT ALL CHECKED: "];
        let its = |l: &&str| !own_words.iter().any(|w| l.starts_with(w)) && !l.contains("ms");
        let mut all = whole.said.lines();
        for l in own.said.lines().filter(its) {
            assert!(
                all.any(|a| a == l),
                "{what}: not in the whole line's run: {l}"
            );
        }
        own
    }
}

#[test]
fn the_routes_chosen_are_found_as_with_the_whole_line_solved() {
    let runs = Runs::new("example");
    let (rules, ground) = (runs.at("r.ohlr"), runs.at("g.ohlr"));
    let survey = example("synthetic-survey.csv").display().to_string();
    let on_ground = [
        "--rules",
        &ground,
        "--terrain",
        &survey,
        "--clearance-route",
    ];
    let route = |id: &'static str| ["--rules", &rules, "--clearance-route", id];

    let far = apart(&line());
    let ran = runs.same("apart", &far, &[&on_ground[..], &["main"]].concat(), true);
    let words = "note: only the routes and alignments chosen are solved: 2 sections and 0 jumpers. \
                 The line's other 1 section is neither listed nor checked.";
    assert!(ran.said.contains(words), "{}", ran.said);
    assert!(
        ran.said.contains("solved 2 of 2 sections chosen in"),
        "{}",
        ran.said
    );
    assert!(!ran.said.contains("\n  S3 "), "{}", ran.said);
    let creep = "section(s) S1, S2 computed in the initial condition";
    assert!(ran.said.contains(creep), "{}", ran.said);
    // No other note is lost.
    let page = runs.at("v.html");
    let more = ["main", "--html", &page];
    let whole = runs.run(&far, &[&on_ground[..], &more].concat());
    // (Up to the first section named: with the whole line more follow.)
    let begin = |l: &str| l.split("S1").next().unwrap_or(l).to_owned();
    let notes: Vec<String> = ran.said.lines().map(begin).collect();
    for l in whole.said.lines().filter(|l| l.starts_with("note: ")) {
        assert!(notes.contains(&begin(l)), "{l}");
    }
    let alignment = ["--rules", &rules, "--clearance-alignment", "main"];
    runs.same("by its alignment", &far, &alignment, true);
    // Every section on the route: nothing left out.
    runs.same("the example", &line(), &route("main"), false);
    // The branch hangs at the main route's tower, joined by a jumper that
    // reads the others: every section solved, the branch's checked.
    runs.same("the branch", &line(), &route("branch"), false);

    // Beside the main route.
    let two = twin(14.0);
    for id in ["main", "branch", "twin"] {
        runs.same(&format!("twin, {id}"), &two, &route(id), true);
    }
    for (what, loads) in [("a jumper", None), ("a jumper pulling", Some("pull"))] {
        let joined = with_jumper(&two, between(), loads);
        for id in ["main", "branch", "twin"] {
            // (Its tower is on the branch too: with the jumper chosen every
            // section is read.)
            let part = id != "branch";
            runs.same(&format!("{what}, {id}"), &joined, &route(id), part);
        }
    }
    let mut taut = between();
    taut.as_object_mut().unwrap().remove("sag");
    taut["length"] = json!(14.2);
    // From the twin's wire some 9 m before its second tower to the main
    // route's, 14 m beside it.
    let mut tapped = between();
    tapped.as_object_mut().unwrap().remove("sag");
    tapped["length"] = json!(20.0);
    tapped["from"] = json!({"tap": {"span": {"section": "U-S1", "point": "E"}}});
    tapped["to"] = json!({"structure": "T2", "set": 1});
    for (what, jumper) in [("taut", taut), ("tapped", tapped)] {
        let joined = with_jumper(&two, jumper, None);
        for id in ["main", "twin"] {
            runs.same(&format!("{what}, {id}"), &joined, &route(id), true);
        }
    }

    // The twin's route under parameters of its own, its towers on the
    // branch's too: its sections under two sets.
    let mut own = two.clone();
    let mut p = own.parameters();
    p.defaults.insulator_stiffness *= 0.25;
    own.routes
        .iter_mut()
        .find(|r| r.id == "twin")
        .unwrap()
        .parameters = Some(p);
    for s in &mut own.structures {
        if s.id.starts_with('U') {
            s.routes = vec!["twin".into(), "branch".into()];
        }
    }
    let ran = runs.same("two sets", &own, &route("twin"), true);
    assert!(ran.said.contains("checked again under"), "{}", ran.said);
    runs.same("two sets, main", &own, &route("main"), true);
}

#[test]
fn a_route_of_a_country_is_found_as_with_all_of_it_solved() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 240,
        extent_scale: 0.15,
        ..Default::default()
    })
    .unwrap();
    let runs = Runs::new("country");
    let rules = runs.at("r.ohlr");
    let ids: Vec<&str> = country.line.routes.iter().map(|r| r.id.as_str()).collect();
    assert!(ids.len() > 1, "{ids:?}");
    for id in ids.iter().take(3) {
        let choice = [
            "--rules",
            &rules,
            "--clearance-route",
            id,
            "--case",
            "everyday",
        ];
        runs.same(
            id,
            &country.line,
            &[&choice[..], &["--case", "glaze ice"]].concat(),
            true,
        );
    }
}

/// What is asked for that shows every section, or joins them, solves them all;
/// and the wires near those chosen but not compared are said.
#[test]
fn what_shows_every_section_solves_every_section() {
    let runs = Runs::new("every");
    let rules = runs.at("r.ohlr");
    let route = ["--rules", &rules, "--clearance-route", "main"];
    let two = twin(14.0);
    let ran = |more: &[&str]| runs.run(&two, &[&route[..], more].concat());
    let own = ran(&[]);
    assert!(
        own.said.contains("solved 2 of 2 sections chosen in"),
        "{}",
        own.said
    );
    let spans = runs.at("spans.csv");
    for more in [&["--spans-csv", &spans][..], &["--calculation-level", "3"]] {
        let every = ran(more);
        assert!(
            every.said.contains("solved 5 of 5 sections in"),
            "{more:?}: {}",
            every.said
        );
        assert!(same_table(&format!("{more:?}"), &own, &every) > 0);
    }
    let text = std::fs::read_to_string(&spans).unwrap();
    assert!(text.contains("U-S1") && text.contains("S3"), "{text}");
    // Without a rule the choice is of nothing: the tables of the whole line.
    let none = runs.run(&two, &["--clearance-route", "main", "--clearance", "7"]);
    assert!(none.said.contains("sections"), "{}", none.said);

    // The twin's wires and the branch's can come within the 9 m of the rules
    // and the 5 m they look farther: said once, and in the table; the twin
    // 2 km away cannot.
    let near = "that can come within 14.0 m of them (S3, U-S1, U-S2)";
    assert_eq!(own.said.matches(near).count(), 1, "{}", own.said);
    assert_eq!(own.table.matches(near).count(), 1);
    assert!(own.said.contains("NOT ALL CHECKED"), "{}", own.said);
    let far = runs.run(&twin(2000.0), &route);
    let branch = "that can come within 14.0 m of them (S3)";
    assert!(far.said.contains(branch), "{}", far.said);
    // Both chosen: compared.
    let both = ran(&["--clearance-route", "twin"]);
    assert!(both.said.contains(branch), "{}", both.said);
    assert!(both.table.contains(",U-S1,"), "{}", both.table);
    let all = ["--clearance-route", "twin", "--clearance-route", "branch"];
    let all = ran(&all);
    assert!(!all.said.contains("that can come within"), "{}", all.said);
}
