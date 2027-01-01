// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line --clearance-route` and `--clearance-alignment` solve only the
//! sections and jumpers chosen, with what their solution reads, and the
//! others near enough to be compared with them (2026-12-30; before, the whole
//! line, those chosen compared with each other only). What is found is the
//! same to the byte. The table of clearances and every line printed on them:
//! as in the same run asked for the viewer (`--html`), which shows every
//! section and so solves the whole line. And the table's rows: those of the
//! whole line without a choice in which a wire chosen takes part. On the synthetic example line and an invented country,
//! with what joins sections in a solve: a string and a spacer shared, jumpers
//! between towers, tapped, taut and pulling, a set of parameters per route.

use std::collections::BTreeSet;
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

/// `line` ([`twin`]) with a string of T3 that two routes' wires hang on: the
/// twin's first wire is held there by a string of its own under that of the
/// main route's, not on U3 (and no spacer: none on such a section yet).
fn string_shared(line: &Line) -> Line {
    changed(line, |v| {
        let t3 = object(v, "structures", "T3");
        let mut at = t3["wires"][0]["position"].clone();
        at[2] = json!(at[2].as_f64().unwrap() - 3.0);
        let list = |t3: &mut Value, of: &str, one: Value| {
            t3[of].as_array_mut().unwrap().push(one);
        };
        list(
            t3,
            "wires",
            json!({"label": "W21", "position": at, "set": 21}),
        );
        list(
            t3,
            "strings",
            json!({"label": "S21", "top": "W1", "wire": "W21", "length": 3.0, "weight": 300.0}),
        );
        object(v, "sections", "U-S1")["points"][2] = json!({"structure": "T3", "set": 21});
        v["spacers"] = json!([]);
    })
}

/// `line` ([`twin`]) with a post on T3 that gives way under load, and two
/// jumpers on it: one to the twin's wire, one to the main route's.
fn post_shared(line: &Line) -> Line {
    changed(line, |v| {
        let t3 = object(v, "structures", "T3");
        for (of, one) in [
            (
                "points",
                json!({"label": "A31", "position": [640.2, -10.0, 521.0]}),
            ),
            (
                "wires",
                json!({"label": "W31", "position": [640.2, -10.0, 522.5], "set": 31}),
            ),
            (
                "strings",
                json!({"label": "P31", "top": "A31", "wire": "W31", "length": 1.5,
                    "angle_deg": 180.0, "weight": 300.0, "stiffness": 5e7, "post": true,
                    "deflection": {"by": 0.05, "under": 1000.0}}),
            ),
        ] {
            t3[of].as_array_mut().unwrap().push(one);
        }
        let to_post = |id: &str, from: &str, length: f64| {
            json!({
                "id": id, "cable": "acsr-drake-26-7",
                "from": {"structure": from, "set": 1}, "to": {"structure": "T3", "set": 31},
                "length": length, "temperature": 15.0
            })
        };
        v["jumpers"] = json!([to_post("J-twin", "U3", 13.0), to_post("J-main", "T3", 9.0)]);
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

/// The fields of a row of a table.
fn fields(row: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in row.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(String::new()),
            _ => out.last_mut().unwrap().push(c),
        }
    }
    out
}

/// The sections and jumpers of `line` that `choice` takes.
fn chosen(line: &Line, choice: &[&str]) -> (BTreeSet<String>, BTreeSet<String>) {
    let ids = |option: &str| -> Vec<String> {
        let of = choice.windows(2).filter(|w| w[0] == option);
        of.map(|w| w[1].to_owned()).collect()
    };
    line.wires_on(&ids("--clearance-route"), &ids("--clearance-alignment"))
}

/// The clearances of `table` in which a wire of `line` on the routes and
/// alignments of `choice` takes part; without a choice every one.
fn taking_part(line: &Line, choice: &[&str], table: &str) -> Vec<String> {
    let every = !choice.iter().any(|a| a.starts_with("--clearance-"));
    let (sections, jumpers) = chosen(line, choice);
    // (An envelope's: "S1 span 0", "jumper:J1, other shape".)
    let takes = |wire: &str| {
        let wire = wire.split(" span ").next().unwrap();
        let wire = wire.split(", other shape").next().unwrap();
        match wire.strip_prefix("jumper:") {
            Some(j) => jumpers.contains(j),
            None => sections.contains(wire),
        }
    };
    (table.lines().skip(1))
        .filter(|r| !r.starts_with("not checked,"))
        .filter(|r| {
            let f = fields(r);
            every || takes(&f[3]) || takes(&f[7])
        })
        .map(str::to_owned)
        .collect()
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
    /// found, and the rows of the whole line without a choice in which a wire
    /// chosen takes part; what the first printed.
    fn same(&self, what: &str, line: &Line, choice: &[&str]) -> Ran {
        std::fs::remove_file(self.at("c.csv")).ok();
        let own = self.run(line, choice);
        let page = self.at("v.html");
        let whole = self.run(line, &[choice, &["--html", &page]].concat());
        assert!(own.table.lines().count() > 10, "{what}: {}", own.table);
        if same_table(what, &own, &whole) == 0 {
            assert_eq!(own.status, whole.status, "{what}");
        }
        let mut all = choice.to_vec();
        while let Some(k) = all.iter().position(|a| a.starts_with("--clearance-")) {
            all.drain(k..k + 2);
        }
        let all = self.run(line, &all);
        let (mine, of_all) = (
            taking_part(line, &[], &own.table),
            taking_part(line, choice, &all.table),
        );
        for (a, b) in mine.iter().zip(&of_all) {
            assert_eq!(a, b, "{what}: not the whole line's row");
        }
        assert_eq!(mine.len(), of_all.len(), "{what}");
        let (sections, _) = chosen(line, choice);
        let words = "only the routes and alignments chosen are ";
        assert_eq!(
            own.said.matches(words).count(),
            usize::from(sections.len() < line.sections.len()),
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
    let ran = runs.same("apart", &far, &[&on_ground[..], &["main"]].concat());
    let words = "note: only the routes and alignments chosen are listed and checked, on the whole \
                 line solved, which they need: 2 sections and 0 jumpers; compared with 1 section \
                 and 0 jumpers of the line's others, all those with a wire that can come within \
                 14.0 m of them (the rules between the wires of one line). The line's other 1 \
                 section is neither listed nor checked.";
    assert!(ran.said.contains(words), "{}", ran.said);
    assert!(
        ran.said.contains("solved 2 of 2 sections chosen in"),
        "{}",
        ran.said
    );
    assert!(!ran.said.contains("\n  S3 "), "{}", ran.said);
    // (The wires compared with them too.)
    let creep = "section(s) S1, S2, S3 computed in the initial condition";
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
    runs.same("by its alignment", &far, &alignment);
    // Every section on the route: nothing left out.
    runs.same("the example", &line(), &route("main"));
    // The branch hangs at the main route's tower, joined by a jumper that
    // reads the others: every section solved, the branch's checked.
    runs.same("the branch", &line(), &route("branch"));

    // Beside the main route.
    let two = twin(14.0);
    for id in ["main", "branch", "twin"] {
        runs.same(&format!("twin, {id}"), &two, &route(id));
    }
    for (what, loads) in [("a jumper", None), ("a jumper pulling", Some("pull"))] {
        let joined = with_jumper(&two, between(), loads);
        for id in ["main", "branch", "twin"] {
            runs.same(&format!("{what}, {id}"), &joined, &route(id));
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
            runs.same(&format!("{what}, {id}"), &joined, &route(id));
        }
    }

    // A string and a post that wires of two routes hang on: what the twin's
    // wires do there is the main route's doing too, which is not chosen.
    let tighter = |v: &mut Value| {
        object(v, "sections", "S1")["stringing"]["horizontal_tension"] = json!(35000.0);
    };
    let longer = |v: &mut Value| object(v, "jumpers", "J-main")["length"] = json!(12.0);
    type Change<'a> = &'a dyn Fn(&mut Value);
    for (what, joined, other, change) in [
        ("a string", string_shared(&two), "S1", &tighter as Change),
        ("a post", post_shared(&two), "J-main", &longer as Change),
    ] {
        runs.same(&format!("{what} shared, main"), &joined, &route("main"));
        let ran = runs.same(&format!("{what} shared, twin"), &joined, &route("twin"));
        let (sections, jumpers) = chosen(&joined, &route("twin"));
        assert!(!sections.contains(other) && !jumpers.contains(other));
        // The chosen wires' clearances to the rest.
        let free = |ran: &Ran| -> Vec<String> {
            let of = |f: &str| f.strip_prefix("jumper:").unwrap_or(f) == other;
            let rows = ran.table.lines().skip(1).map(|r| (r, fields(r)));
            rows.filter(|(_, f)| f.len() > 7 && !of(&f[3]) && !of(&f[7]))
                .map(|(r, _)| r.to_owned())
                .collect()
        };
        let changed = runs.run(&changed(&joined, change), &route("twin"));
        assert_ne!(free(&ran), free(&changed), "{what}: nothing shared");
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
    let ran = runs.same("two sets", &own, &route("twin"));
    assert!(ran.said.contains("checked again under"), "{}", ran.said);
    runs.same("two sets, main", &own, &route("main"));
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
        assert_eq!(same_table(&format!("{more:?}"), &own, &every), 0);
    }
    let text = std::fs::read_to_string(&spans).unwrap();
    assert!(text.contains("U-S1") && text.contains("S3"), "{text}");
    // Without a rule the choice is of nothing: the tables of the whole line.
    let none = runs.run(&two, &["--clearance-route", "main", "--clearance", "7"]);
    assert!(none.said.contains("sections"), "{}", none.said);

    // The twin's wires and the branch's can come within the 9 m of the rules
    // and the 5 m they look farther: compared, and said once; those of the twin
    // 2 km away are not solved.
    let near = "; compared with 3 sections and 0 jumpers of the line's others, all those with a \
                wire that can come within 14.0 m of them";
    assert_eq!(own.said.matches(near).count(), 1, "{}", own.said);
    let pairs = |t: &str, other: &str| {
        let rows = t.lines().map(fields);
        rows.filter(|f| f.get(7).is_some_and(|o| o == other))
            .count()
    };
    assert!(pairs(&own.table, "U-S1") > 0, "{}", own.table);
    // The twin's wires, joined by a spacer, do not solve by the ruling span,
    // which one of the rules asks for: said where they are near.
    assert!(own.said.contains("U-S1 by "), "{}", own.said);
    assert!(own.said.contains("NOT ALL CHECKED"), "{}", own.said);
    let far = runs.run(&twin(2000.0), &route);
    assert!(!far.said.contains("NOT ALL CHECKED"), "{}", far.said);
    let branch = "; compared with 1 section and 0 jumpers of the line's others";
    assert!(far.said.contains(branch), "{}", far.said);
    assert!(!far.table.contains("U-S1"), "{}", far.table);
    let mut alone = twin(2000.0);
    alone.sections.retain(|s| s.id != "S3");
    let alone = runs.run(&alone, &route);
    let none = "; no other wire of the line can come within 14.0 m of them";
    assert!(alone.said.contains(none), "{}", alone.said);
}

/// A section near those chosen that does not solve: not all checked; one of
/// those chosen beside it as before.
#[test]
fn a_wire_beside_those_chosen_that_does_not_solve_is_said() {
    let runs = Runs::new("beside");
    let rules = runs.at("r.ohlr");
    let route = ["--rules", &rules, "--clearance-route", "main"];
    let broken = |off: f64| {
        changed(&twin(off), |v| {
            // (Strung so slack that it does not solve.)
            object(v, "sections", "U-S1")["stringing"]["horizontal_tension"] = json!(100.0);
            v["spacers"] = json!([]);
        })
    };
    let near = runs.run(&broken(14.0), &route);
    let said = "\"everyday\": section U-S1, to compare the wires chosen with: not solved: ";
    assert_eq!(near.said.matches(said).count(), 1, "{}", near.said);
    assert!(near.said.contains("NOT ALL CHECKED"), "{}", near.said);
    assert!(
        near.table.contains("section U-S1, to compare"),
        "{}",
        near.table
    );
    let far = runs.run(&broken(2000.0), &route);
    assert!(!far.said.contains("U-S1"), "{}", far.said);
    assert!(!far.said.contains("NOT ALL CHECKED"), "{}", far.said);
}
