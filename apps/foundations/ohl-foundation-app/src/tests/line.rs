// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The table of a line, driven as a user would, on an invented line of
//! fourteen structures: what cannot be run says why, a run gives what the
//! panel gives, a result of another foundation, line or program is never
//! shown as one of now, a damaged or newer results file is not taken and not
//! lost.

use ohl_foundation_link::RIGID;
use ohl_foundation_link::open::Point;
use ohl_foundation_model::corner::Corners;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_ui::{Question, Times, in_brief};
use ohl_structure_link::JointOptions;
use ohl_structure_link::line_file::{
    LINE_FILE_SUFFIX, LineFile, LineHead, Wanted, older_path, write,
};
use ohl_structure_link::line_inputs::{LineFiles, LineInputs, structure_file};
use ohl_structure_loads::{PlacedFoundation, PlacedTerrain};

use super::*;
use crate::line::kept::{self, CameTo, Kept};
use crate::line::look::plugin_folders;
use crate::line::{LineTable, State};
use crate::opened::{Libraries, read_once};

/// The structures of the invented line.
const N: usize = 14;

/// The invented line's text: a straight line of `n` structures, a dead end
/// every [`N`] of them, lattice towers of one type between, two conductors.
fn line_text(n: usize) -> String {
    let ends = |k: usize| k.is_multiple_of(N - 1);
    let structures: Vec<serde_json::Value> = (0..n)
        .map(|k| {
            // (Invented heights: gentle hills.)
            let z = 500.0 + 6.0 * ((k * 5) % 7) as f64;
            serde_json::json!({
                "id": format!("T{}", k + 1),
                "position": [300.0 * k as f64 + 10.0 * ((k * 3) % 4) as f64, 0.0, z],
                "orientation_deg": -90.0,
                "type": if ends(k) { "type-01" } else { "type-02" },
            })
        })
        .collect();
    let section = |from: usize, id: &str, phase: &str, set: u32| {
        let points: Vec<serde_json::Value> = (from..from + N)
            .map(|k| serde_json::json!({"structure": format!("T{}", k + 1), "set": set}))
            .collect();
        serde_json::json!({
            "id": format!("{id}{}", from / (N - 1) + 1), "cable": "acsr-drake-26-7", "circuit_name": "Example 1",
            "phase_label": phase, "bundle": 1, "points": points,
            "stringing": {"kind": "tension", "horizontal_tension": 25000.0, "temperature": 15.0},
        })
    };
    let sections: Vec<serde_json::Value> = (0..n - 1)
        .step_by(N - 1)
        .flat_map(|k| [section(k, "A", "L1", 1), section(k, "B", "L2", 11)])
        .collect();
    let from =
        std::fs::read_to_string(examples().join("synthetic-line/synthetic-line-typed.ohl.json"));
    let from: serde_json::Value = serde_json::from_str(&from.unwrap()).unwrap();
    serde_json::json!({
        "format": from["format"], "version": from["version"],
        "name": "Invented line", "crs": "local (invented)",
        "structures": structures,
        "sections": sections,
    })
    .to_string()
}

struct Line {
    dir: PathBuf,
    file: PathBuf,
    inputs: LineInputs,
    loads: ohl_structure_link::StructureCaseLoads,
    wanted: Vec<Wanted>,
}

impl Line {
    fn structures(&self) -> PathBuf {
        self.dir.join("Structures")
    }

    fn results(&self) -> PathBuf {
        self.dir.join("line.foundation-results.json")
    }

    /// Written as OHL-Design writes it.
    fn write(&self) {
        let head = LineHead {
            line: "Invented line".into(),
            of: format!("{} structures, the whole line", self.wanted.len()),
            written: "2026-12-24".into(),
            by: "OHL-Design 0.0.4 (a test)".into(),
            source: self.dir.join("line.ohl.json"),
            results: self.results(),
            ..LineHead::default()
        };
        let token = ohl_core::budget::CancelToken::new();
        write(
            &self.file,
            head,
            &self.inputs,
            &self.loads,
            &self.wanted,
            &token,
            &|_| {},
        )
        .unwrap()
        .unwrap();
    }
}

/// The invented line written as OHL-Design does it, in a folder of its own.
fn line(tag: &str) -> Line {
    line_of(tag, N)
}

/// As [`line`], of `n` structures.
fn line_of(tag: &str, n: usize) -> Line {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-foundation-line-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    let ex = examples().join("synthetic-line");
    let structures = dir.join("Structures");
    copy(&ex.join("Structures"), &structures);
    for (folder, extension) in [("Foundations", "ohlfo"), ("Grounds", "ohlgr")] {
        std::fs::create_dir_all(structures.join(folder)).unwrap();
        for f in ohl_core::files::files_with_extension(&examples().join("foundations"), extension) {
            std::fs::copy(&f, structures.join(folder).join(f.file_name().unwrap())).unwrap();
        }
    }
    let source = dir.join("line.ohl.json");
    std::fs::write(&source, line_text(n)).unwrap();
    let read = LineInputs::load(&LineFiles {
        line: source,
        name: "Invented line".into(),
        cables: examples().join("../libraries/cables"),
        structures: structures.clone(),
        insulators: ex.join("Insulators"),
        sections: None,
        weather: ex.join("weather-cases.ohlwc"),
        load_cases: ex.join("load-cases.ohllc"),
        local: false,
    })
    .unwrap();
    let mut inputs = read.inputs;
    for (k, s) in inputs.line.structures.iter().enumerate() {
        // Invented: most on pads in gravel, some tied, some in clay; T5's
        // ground is in no file, T9 has none, T12 is not confirmed.
        let foundation = if k % 4 == 2 {
            "pad-2.4-tied"
        } else {
            "pad-2.8"
        };
        let ground = match k {
            4 => Some("sand"),
            8 => None,
            _ if k % 3 == 0 => Some("clay"),
            _ => Some("gravel"),
        };
        let stands = PlacedFoundation {
            foundation_type: Some(foundation.into()),
            ground: ground.map(Into::into),
            confirmed: ![8, 11].contains(&k),
            at: s.position,
            crs: Some("local (invented)".into()),
            right_deg: Some(s.orientation_deg),
            surface: None,
            terrain: None,
        };
        inputs.foundations.insert(s.id.clone(), stands);
    }
    let loads = inputs.compute().unwrap();
    let wanted = (inputs.line.structures.iter())
        .map(|s| {
            let (t, f) = structure_file(&inputs.line, Some(&read.types), &s.id);
            (s.id.clone(), t, f)
        })
        .collect();
    let l = Line {
        file: structures.join(format!("Invented line{LINE_FILE_SUFFIX}")),
        dir,
        inputs,
        loads,
        wanted,
    };
    l.write();
    l
}

type H = Harness<'static, FoundationsApp>;

fn open_line(file: &Path) -> H {
    let mut builder = Harness::builder()
        .with_size(egui::vec2(1500.0, 900.0))
        .with_max_steps(8);
    if ohl_render::headless_device().is_ok() {
        builder = builder.wgpu();
    }
    let file = file.to_path_buf();
    let mut h = builder.build_eframe(move |cc| {
        let mut app = FoundationsApp::new(cc.wgpu_render_state.clone(), None);
        app.started.dry_run = Some(Vec::new());
        app.open_chosen(file);
        app
    });
    until(&mut h, "looked at", |h| {
        table(h).is_looked() || matches!(table(h).file, Some(Err(_)))
    });
    h
}

fn table(h: &H) -> &LineTable {
    h.state().table.as_ref().unwrap()
}

fn table_mut(h: &mut H) -> &mut LineTable {
    h.state_mut().table.as_mut().unwrap()
}

fn index(h: &H, id: &str) -> usize {
    table(h).line().unwrap().find(id).unwrap()
}

fn state(h: &H, id: &str) -> State {
    table(h).state(index(h, id))
}

fn not_ready<'a>(h: &'a H, id: &str) -> &'a str {
    table(h).not_ready(index(h, id)).unwrap_or_default()
}

/// `ids` ticked and run.
fn run(h: &mut H, ids: &[&str]) {
    table_mut(h).ticked = ids.iter().map(|i| (*i).to_owned()).collect();
    h.run_steps(2);
    h.get_by_label(&format!("3 Run ({})", ids.len())).click();
    h.run_steps(2);
    until(h, "run", |h| !table(h).running());
}

/// What the files are is looked at again until `done`.
fn looked(h: &mut H, what: &str, done: impl Fn(&H) -> bool) {
    until(h, what, |h| table(h).is_looked() && done(h));
}

/// The search along a structure's slope moves the run's bar before the structure
/// is done, and it runs to its end.
#[test]
fn a_run_with_the_slope_says_how_far_it_is() {
    let l = line("slope");
    let mut h = open_line(&l.file);
    let which = [index(&h, "T2")];
    let before = table(&h).estimate(&which, &Times::default()).0;
    table_mut(&mut h).asked.slope = true;
    looked(&mut h, "asked", |_| true);
    let estimate = table(&h).estimate(&which, &Times::default()).0;
    assert!(estimate > before + 1.0, "{estimate} {before}");
    let ctx = h.ctx.clone();
    table_mut(&mut h).run(&which, &Times::default(), &ctx);
    let (mut seen, mut last) = (false, 0.0);
    let until = std::time::Instant::now() + Duration::from_secs(600);
    while table(&h).running() && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
        if let Some((share, words)) = table(&h).searched() {
            assert!(share >= last && share <= 1.0, "{share} after {last}");
            last = share;
            // Before it is done, while its slope is searched.
            seen |= share > 0.0 && words.iter().any(|w| w.starts_with("T2: "));
        }
        h.step();
    }
    assert!(seen, "{last}");
    assert_eq!(state(&h, "T2"), State::Current(CameTo::Calculated));
    let said = table(&h).kept["T2"].slope.clone().unwrap().0;
    assert!(
        said.contains("F = ") && !said.contains("not finished"),
        "{said}"
    );
}

#[test]
fn a_line_is_shown_run_and_found_out_of_date() {
    let l = line("run");
    let with_plugin = with_plugin(&l.structures()) && with_wind();
    let mut h = open_line(&l.file);
    let head = table_mut(&mut h).counted();
    assert!(head.starts_with("14 structures: "), "{head}");
    assert!(head.contains("Ground not confirmed: 2"), "{head}");
    // Why some cannot be run: the dead ends have no design, T5's ground no
    // file, T9 none.
    assert!(
        not_ready(&h, "T1").contains("level 3"),
        "{}",
        not_ready(&h, "T1")
    );
    assert!(
        not_ready(&h, "T5").contains("sand"),
        "{}",
        not_ready(&h, "T5")
    );
    assert!(not_ready(&h, "T9").contains("names no ground"));
    assert_eq!(not_ready(&h, "T2"), "");
    assert_eq!(state(&h, "T2"), State::NotRun);

    // Calculated without a design code: as the functions the panel calls give
    // it, from the structure's own line-values.
    run(&mut h, &["T2", "T3", "T4"]);
    for id in ["T2", "T3", "T4"] {
        assert_eq!(state(&h, id), State::Current(CameTo::Calculated), "{id}");
    }
    let f = LineFile::open(&l.file).unwrap();
    let k = f.find("T3").unwrap();
    let place = crate::line::look::place_of(&f, &f.places[k]).unwrap();
    let mut values = l.inputs.placed_values(&l.loads, "T3", "Invented line");
    values.others.clear();
    let read = read_once(&place, &Libraries::of(&place), values.at_needed_version()).unwrap();
    let text = |at: &str| std::fs::read_to_string(l.structures().join(at)).unwrap();
    let tied = text("Foundations/pad-with-tie-beams.ohlfo");
    let brief = in_brief(
        Question {
            structure: read.taken(place.dir(), JointOptions::default()),
            foundation: FoundationType::parse(&tied).unwrap(),
            ground: GroundProfile::parse(&text("Grounds/gravel.ohlgr")).unwrap(),
            profiles: read.profiles().clone(),
            feet: None,
            feet_give: false,
            slope: None,
            norm: None,
            folders: plugin_folders(&l.structures().join("Foundations/x"), &place),
        },
        &ohl_core::budget::CancelToken::new(),
    )
    .unwrap()
    .unwrap();
    let g = brief.governs.unwrap();
    let kept = table(&h).kept["T3"].clone();
    assert_eq!(
        (&kept.part, &kept.case, kept.ratio),
        (&g.part, &g.case, g.ratio)
    );
    assert!(kept.ratio.is_some_and(|r| r > 0.0), "{kept:?}");
    // Each different thing once, what keeps it from passing apart and first; of T12 the
    // ground nobody confirmed too.
    let o = &brief.open;
    assert_eq!(
        (kept.to_settle, kept.not_safe, kept.of_methods),
        (o.gaps.len(), o.not_safe().count(), o.method.len())
    );
    assert!(
        kept.of_methods > 0 && kept.to_settle < 12,
        "{:#?}",
        o.lists(false)
    );
    assert_eq!(kept.open.here.len(), kept.not_safe, "one list in the file");
    // In its file, for the next time.
    assert_eq!(kept::read(&l.results()).unwrap()["T3"], kept);

    // T3's foundation is another one: only T3 counts no more, its ratio is
    // not shown, and it says why.
    let file = l.structures().join("Foundations/pad-with-tie-beams.ohlfo");
    std::fs::write(&file, format!("{tied}\n# looked over\n")).unwrap();
    looked(&mut h, "T3 changed", |h| {
        state(h, "T3") != State::Current(CameTo::Calculated)
    });
    assert_eq!(
        state(&h, "T3"),
        State::Changed(vec!["the foundation".into()])
    );
    assert!(table(&h).current(index(&h, "T3")).is_none());
    assert_eq!(state(&h, "T4"), State::Current(CameTo::Calculated));
    h.run_steps(2);
    assert!(has(&h, "changed since: the foundation"));
    // Written back as it was, and it counts again.
    std::fs::write(&file, &tied).unwrap();
    looked(&mut h, "T3 as before", |h| {
        state(h, "T3") == State::Current(CameTo::Calculated)
    });

    if with_plugin {
        // A design code asked: what was calculated without counts no more.
        table_mut(&mut h).asked.norm = Some(APART.into());
        looked(&mut h, "asked", |_| true);
        assert_eq!(
            state(&h, "T3"),
            State::Changed(vec!["the design code asked".into()])
        );
        let ids: Vec<String> = (2..N).map(|k| format!("T{k}")).collect();
        let ids: Vec<&str> = (ids.iter().map(String::as_str))
            .filter(|i| !["T5", "T9", "T13"].contains(i))
            .collect();
        run(&mut h, &ids);
        for id in &ids {
            let s = state(&h, id);
            assert!(
                matches!(s, State::Current(c) if ![CameTo::Failed, CameTo::Calculated].contains(&c)),
                "{id}: {s:?} {:?}",
                table(&h).kept[*id]
            );
        }
        // One of them on another ground since, for the picture too.
        let at = l.structures().join("Grounds/clay.ohlgr");
        let clay = std::fs::read_to_string(&at).unwrap();
        std::fs::write(&at, format!("{clay}\n# read again\n")).unwrap();
        looked(&mut h, "the clay changed", |h| {
            state(h, "T4") == State::Changed(vec!["the ground".into()])
        });
        table_mut(&mut h).ticked = ["T4", "T7", "T10"].map(String::from).into();
        table_mut(&mut h).picked = Some("T3".into());
        h.run_steps(4);
        screen_shot(&mut h, "line-table");
    }

    // The largest first, those that do not count last; the filter.
    h.get_by_label("Used").click();
    h.run_steps(2);
    h.get_by_label("Used \u{23f6}").click();
    h.run_steps(2);
    let sorted = table_mut(&mut h).shown_ids();
    let ratio = |id: &String| {
        let t = table(&h);
        t.current(t.line().unwrap().find(id).unwrap())
            .and_then(|k| k.ratio)
    };
    let ratios: Vec<Option<f64>> = sorted.iter().map(ratio).collect();
    assert!(ratios[0].is_some() && ratios[N - 1].is_none(), "{ratios:?}");
    assert!(ratios.windows(2).all(|w| w[0] >= w[1]), "{ratios:?}");
    table_mut(&mut h).search = "T1".into();
    assert_eq!(table_mut(&mut h).shown_ids().len(), 6);
    table_mut(&mut h).search.clear();
    table_mut(&mut h).show = crate::line::Show::NotReady;
    let mut out = table_mut(&mut h).shown_ids();
    out.sort();
    assert_eq!(out, ["T1", "T14", "T5", "T9"]);

    // OHL-Design says that the line is another one: no result counts.
    std::fs::write(older_path(&l.file), "the line").unwrap();
    looked(&mut h, "an older line", |h| table(h).older.is_some());
    for k in 0..N {
        assert!(!matches!(table(&h).state(k), State::Current(_)));
    }
    h.run_steps(2);
    assert!(has(
        &h,
        "The line changed since (the line): no result counts"
    ));
    // Written again from the line, the same loads: they count again.
    l.write();
    looked(&mut h, "of the line again", |h| table(h).older.is_none());
    assert!(matches!(state(&h, "T3"), State::Current(_)));
}

/// The report written into `to`, as the button does once a file is chosen.
fn report(h: &mut H, to: &Path) -> String {
    std::fs::remove_file(to).ok();
    let ctx = h.ctx.clone();
    table_mut(h).write_report(to.to_path_buf(), &Times::default(), &ctx);
    until(h, "reported", |h| !table(h).report.is_going_on());
    std::fs::read_to_string(to).unwrap_or_default()
}

/// The report of the whole line: every structure in a row, one out of date
/// said so without its number, what is open once with its structures; behind
/// it the full reports of the ticked ones, run for it.
#[test]
fn the_line_in_a_report() {
    let l = line("report");
    let mut h = open_line(&l.file);
    run(&mut h, &["T2", "T3", "T4", "T12"]);
    let to = l.dir.join("report.html");
    let row = |html: &str, id: &str| -> String {
        let from = html
            .find(&format!("<td>{id} ("))
            .unwrap_or_else(|| panic!("no row {id}"));
        let from = html[..from].rfind("<tr").unwrap();
        html[from..].split("</tr>").next().unwrap().to_owned()
    };
    let used = |h: &H, id: &str| format!("{:.2}</td>", table(h).kept[id].ratio.unwrap());

    // T3's foundation is written a moment before: the table has not looked
    // since, the report has.
    let tied = l.structures().join("Foundations/pad-with-tie-beams.ohlfo");
    let before = std::fs::read_to_string(&tied).unwrap();
    std::fs::write(&tied, format!("{before}\n# looked over\n")).unwrap();
    assert!(matches!(state(&h, "T3"), State::Current(_)));
    let html = report(&mut h, &to);
    assert_eq!(
        table(&h).status,
        Some((format!("Report written: {}", to.display()), false))
    );
    assert!(crate::help::OPENED.lock().unwrap().contains(&to));
    let says = |html: &str, what: &str| assert!(html.contains(what), "{what} not in {html}");
    says(&html, "Foundations of a line \u{2014} Invented line");
    says(
        &html,
        "<p>14 structures, the whole line: 3 run, with a result that counts; 1 out of \
         date; 10 not run. Of those without a result that counts 4 cannot be run.",
    );
    for k in 1..=N {
        assert_eq!(html.matches(&format!("<td>T{k} (")).count(), 1, "T{k}");
    }
    let t2 = row(&html, "T2");
    assert!(t2.contains(&used(&h, "T2")), "{t2}");
    assert!(
        t2.contains("no verdict: calculated, no design code"),
        "{t2}"
    );
    let t3 = row(&html, "T3");
    assert!(t3.starts_with("<tr class=\"open\">"), "{t3}");
    assert!(
        t3.contains("OUT OF DATE, no verdict") && t3.contains("another one since: the foundation"),
        "{t3}"
    );
    assert!(!t3.contains(&used(&h, "T3")), "{t3}");
    assert!(row(&html, "T9").contains("it cannot be: the line names no ground"));
    // Once each, with whom.
    says(&html, "out of date, another one since: the foundation [T3]");
    let confirm = "the ground gravel is not confirmed for this structure";
    assert_eq!(html.matches(confirm).count(), 1);
    says(&html, "then confirm it [T12]");
    says(&html, " [T2, T4, T12]</li>");
    says(
        &html,
        "Foundations: Structures/Foundations/pad-footing.ohlfo",
    );
    says(&html, "OHL-Foundations ");
    assert!(!html.contains("Full reports behind the table"));

    // With the full ones of T3, which is run for it, and T5, which cannot be.
    table_mut(&mut h).ticked = ["T3", "T5"].map(String::from).into();
    table_mut(&mut h).report.full = true;
    h.run_steps(2);
    assert!(has(&h, "1 ticked cannot be run: no full report of them"));
    let (pages, seconds) = table(&h).report_estimate(&Times::default());
    assert!(pages > 8.0 && seconds > 0.0);
    let html = report(&mut h, &to);
    assert_eq!(state(&h, "T3"), State::Current(CameTo::Calculated));
    assert!(row(&html, "T3").contains(&used(&h, "T3")));
    assert_eq!(html.matches("<h2>T3: Foundation calculation").count(), 1);
    assert_eq!(html.matches("<h2>To be confirmed on site</h2>").count(), 1);
    says(&html, "<p>Of T3.</p>");
    // Loads missing on every member are listed once, not by each method.
    let of = |(at, _): (usize, &str)| html[at.saturating_sub(400)..at + 300].to_owned();
    let lacking: Vec<String> = html.match_indices("member m100: ").map(of).collect();
    assert_eq!(lacking.len(), 1, "{lacking:#?}");
    says(&html, "None: no verdict: not run, it cannot be: ");

    // Stopped: no file, and what is run stays.
    std::fs::remove_file(&to).unwrap();
    let ctx = h.ctx.clone();
    table_mut(&mut h).write_report(to.clone(), &Times::default(), &ctx);
    table(&h).stop();
    until(&mut h, "stopped", |h| !table(h).report.is_going_on());
    assert!(!to.exists());
    let (said, _) = table(&h).status.clone().unwrap();
    assert!(said.contains("no report is written"), "{said}");

    // Of a line that is another one by now nothing counts.
    table_mut(&mut h).report.full = false;
    std::fs::write(older_path(&l.file), "the line").unwrap();
    let html = report(&mut h, &to);
    says(&html, ": 0 run, with a result that counts; 4 out of date");
    says(
        &html,
        "The line changed since its file was written (the line)",
    );
    assert!(!html.contains(&used(&h, "T2")));
}

/// With a design code the report says its verdict, and which plugin gave it.
#[test]
fn the_report_says_who_judged() {
    let l = line("judged");
    if !with_plugin(&l.structures()) || !with_wind() {
        return;
    }
    let mut h = open_line(&l.file);
    table_mut(&mut h).asked.norm = Some(APART.into());
    looked(&mut h, "asked", |_| true);
    let ids: Vec<String> = (2..N).map(|k| format!("T{k}")).collect();
    let ids: Vec<&str> = (ids.iter().map(String::as_str))
        .filter(|i| !["T5", "T9", "T13"].contains(i))
        .collect();
    run(&mut h, &ids);
    table_mut(&mut h).ticked = ["T4", "T7"].map(String::from).into();
    table_mut(&mut h).report.full = true;
    h.run_steps(3);
    screen_shot(&mut h, "line-report-row");
    let html = report(&mut h, &l.dir.join("report.html"));
    let by = table(&h).kept["T2"].judged_by.clone().unwrap();
    assert!(by.contains("plugin foundation-check-example "), "{by}");
    let by = ohl_document::esc(&format!("Judged by: {by}"));
    assert_eq!(html.matches(&by).count(), 1);
    for id in ids {
        let words = &table(&h).kept[id].words;
        assert!(html.contains(&ohl_document::esc(words)), "{id}: {words}");
    }
    // That the feet do not move: once, of the methods, though the check says
    // it of its results too.
    let rigid = ohl_document::without_marks(RIGID, &ohl_document::Typed::default());
    let said = |all: &[Point]| all.iter().filter(|p| p.text == rigid).count();
    let open = &table(&h).kept["T2"].open;
    assert_eq!((said(&open.here), said(&open.method)), (0, 1));
    // The notes' marks of Markdown are not printed, in the full reports
    // behind the table neither.
    for (note, page) in [
        ("*The feet give*", "(The feet give)"),
        ("`[footing.fill]`", "[footing.fill]"),
        ("`dug_away_to`", "dug_away_to"),
    ] {
        assert!(html.contains(page) && !html.contains(note), "{note}");
    }
    assert!(!html.contains('`'));
    if let Some(dir) = std::env::var_os("OHL_RENDER_PNG") {
        std::fs::write(Path::new(&dir).join("line-report.html"), &html).unwrap();
    }
}

#[test]
fn a_structure_is_opened_from_the_table_and_back() {
    let l = line("open");
    let mut h = open_line(&l.file);
    table_mut(&mut h).picked = Some("T2".into());
    h.run_steps(2);
    h.get_by_label("Open this structure").click();
    h.run_steps(2);
    until(&mut h, "read", is_read);
    assert!(!h.state().table_shown);
    let o = h.state().opened.as_ref().unwrap();
    assert_eq!(o.title(), "type-02 at T2");
    assert_eq!(o.not_ready(), None);
    let of = o.of_line().unwrap();
    assert_eq!(of.foundation.as_deref(), Some("pad-2.8"));
    assert!(o.choice().why_not.unwrap().contains("OHL-Design"));
    // What the others of the line stand on is offered for a copy, with them.
    new(&mut h, 0);
    click(&mut h, "Start from a copy\u{2026}");
    assert!(has(&h, "under T3, T7, T11"));
    click(&mut h, "Cancel");
    // OHL-Structure cannot take its loads from the table: said.
    h.state_mut().open_structure();
    let (said, error) = h.state().message.clone().unwrap();
    assert!(error && said.contains("from OHL-Design"), "{said}");
    assert!(h.state().started.dry_run.as_ref().unwrap().is_empty());
    // Back, the table as it was.
    h.get_by_label("Line Invented line").click();
    h.run_steps(2);
    assert!(h.state().table_shown);
    assert_eq!(table(&h).picked.as_deref(), Some("T2"));
    // A structure of no line: the table goes.
    h.state_mut()
        .open(on_its_own(&l.structures().join("type-02.ohls")));
    assert!(h.state().table.is_none());
}

/// A file written while its structures are run: nobody can say of which of
/// the two a result is, so there is none, also when the file is written back.
#[test]
fn a_file_written_during_a_run_leaves_no_result() {
    let l = line("meanwhile");
    let mut h = open_line(&l.file);
    table_mut(&mut h).ticked = ["T2".to_owned()].into();
    // (The table has looked; the ground is written before it looks again.)
    let at = l.structures().join("Grounds/gravel.ohlgr");
    let gravel = std::fs::read_to_string(&at).unwrap();
    std::fs::write(
        &at,
        format!(
            "{gravel}
# meanwhile
"
        ),
    )
    .unwrap();
    let ctx = h.ctx.clone();
    table_mut(&mut h).run(&[1], &Times::default(), &ctx);
    assert!(table(&h).running());
    until(&mut h, "run", |h| !table(h).running());
    let kept = table(&h).kept["T2"].clone();
    assert_eq!(kept.came_to, CameTo::Failed);
    assert!(kept.words.contains("written while it was run"), "{kept:?}");
    std::fs::write(&at, &gravel).unwrap();
    looked(&mut h, "written back", |h| {
        state(h, "T2") == State::Current(CameTo::Failed)
    });
}

fn size_of_file(at: &Path) -> f64 {
    std::fs::metadata(at).unwrap().len() as f64 / 1e6
}

/// How long a line of thousands takes, by hand (`--ignored --nocapture`):
/// written, opened, looked at, drawn, a thousand of it run.
#[test]
#[ignore = "a measurement"]
fn a_line_of_thousands_measured() {
    let n = 5 * 40 * (N - 1) + 1;
    let at = std::time::Instant::now();
    let l = line_of("thousands", n);
    let with_plugin = with_plugin(&l.structures());
    println!("{n} structures solved and written: {:.1?}", at.elapsed());
    let at = std::time::Instant::now();
    l.write();
    println!("written: {:.1?}", at.elapsed());
    let size = std::fs::metadata(&l.file).unwrap().len();
    println!("{:.1} MB", size as f64 / 1e6);
    let at = std::time::Instant::now();
    LineFile::open(&l.file).unwrap();
    println!("opened: {:.1?}", at.elapsed());
    let mut looker = crate::line::look::Looker::default();
    let f = LineFile::open(&l.file).unwrap();
    for _ in 0..2 {
        let at = std::time::Instant::now();
        looker.look(&f, &kept::Asked::default());
        println!("looked at: {:.1?}", at.elapsed());
    }
    let mut h = open_line(&l.file);
    let at = std::time::Instant::now();
    h.run_steps(100);
    println!("a frame: {:.1?}", at.elapsed() / 100);
    table_mut(&mut h).ticked = (2..1102).map(|k| format!("T{k}")).collect();
    for norm in [None, with_plugin.then(|| APART.to_owned())] {
        table_mut(&mut h).asked.norm = norm.clone();
        looked(&mut h, "asked", |_| true);
        let (which, _) = table(&h).to_run();
        let estimate = table(&h).estimate(&which, h.state().panel.settings.times());
        let ctx = h.ctx.clone();
        let at = std::time::Instant::now();
        table_mut(&mut h).run(&which, &Times::default(), &ctx);
        while table(&h).running() {
            std::thread::sleep(Duration::from_millis(20));
            h.step();
        }
        let took = at.elapsed();
        println!(
            "{} run with {norm:?}: {took:.1?}, estimated {estimate:?}",
            which.len()
        );
        println!("results: {:.1} MB", size_of_file(&l.results()));
        for full in [0, 100] {
            table_mut(&mut h).report.full = full > 0;
            table_mut(&mut h).ticked = (2..2 + full).map(|k| format!("T{k}")).collect();
            let estimate = table(&h).report_estimate(h.state().panel.settings.times());
            let to = l.dir.join(format!("report-{full}.html"));
            let at = std::time::Instant::now();
            report(&mut h, &to);
            println!(
                "report with {full} full ones: {:.1?}, {:.1} MB, estimated {estimate:?}",
                at.elapsed(),
                size_of_file(&to)
            );
            if let Some(dir) = std::env::var_os("OHL_RENDER_PNG") {
                let name = format!("report-{full}-{}.html", norm.is_some());
                std::fs::copy(&to, Path::new(&dir).join(name)).unwrap();
            }
        }
        table_mut(&mut h).ticked = (2..1102).map(|k| format!("T{k}")).collect();
    }
}

#[test]
fn a_results_file_that_does_not_read_is_put_aside() {
    let l = line("aside");
    let newer = r#"{"format":"ohl-line-foundation-results","version":5,"line":"x","results":{}}"#;
    std::fs::write(l.results(), newer).unwrap();
    let mut h = open_line(&l.file);
    let said = table(&h).kept_problem.clone().unwrap();
    assert!(said.contains("version 5 is newer"), "{said}");
    assert!(table(&h).kept.is_empty());
    // The dead ends are ticked too: said, not run.
    table_mut(&mut h).ticked = ["T1", "T2"].map(String::from).into();
    h.run_steps(2);
    assert!(has(&h, "1 ticked cannot be run"));
    h.get_by_label("3 Run (1)").click();
    h.run_steps(2);
    until(&mut h, "run", |h| !table(h).running());
    let aside = l.dir.join("line.foundation-results.json.aside-1");
    assert_eq!(std::fs::read_to_string(&aside).unwrap(), newer);
    assert_eq!(kept::read(&l.results()).unwrap().len(), 1);
    let (status, error) = table(&h).status.clone().unwrap();
    assert!(!error && status.contains("aside-1"), "{status}");

    // Damaged, or of another program: nothing taken.
    let text = std::fs::read_to_string(l.results()).unwrap();
    std::fs::write(l.results(), &text[..text.len() / 2]).unwrap();
    assert!(kept::read(&l.results()).unwrap_err().contains("damaged"));
    std::fs::write(l.results(), "{}").unwrap();
    assert!(kept::read(&l.results()).is_err());
}

/// On feet that give a slab is run as any other foundation, and estimated as
/// the one body it is.
#[test]
fn a_slab_gives_in_the_table() {
    let l = line("slab");
    let of = |name: &str| l.structures().join("Foundations").join(name);
    let pad = std::fs::read_to_string(of("pad-footing.ohlfo")).unwrap();
    let slab = (pad.replace("[footing", "[slab").replace("2.8 m", "9 m"))
        .replace("id = \"pad-2.8\"", "id = \"pad-2.4-tied\"");
    std::fs::write(of("pad-with-tie-beams.ohlfo"), slab).unwrap();
    let mut h = open_line(&l.file);
    table_mut(&mut h).asked.feet_give = true;
    looked(&mut h, "asked", |h| {
        table(h).now[index(h, "T3")].size.states > 0
    });
    let states = |id: &str| table(&h).now[index(&h, id)].size.states;
    // (T4 stands in clay without a highest stiffness.)
    assert_eq!([states("T3"), states("T4")], [1, 15]);
    assert_eq!(not_ready(&h, "T3"), "");
    run(&mut h, &["T3"]);
    let kept = &table(&h).kept["T3"];
    assert_eq!(state(&h, "T3"), State::Current(CameTo::Calculated));
    assert!(kept.ratio.is_some_and(|r| r > 0.0), "{kept:?}");
}

/// Of a structure whose beams are its footing the table and the report say
/// corner; what is said of its corners and of another's pads is two things.
#[test]
fn a_line_says_corner_of_beams_and_pad_of_pads() {
    let l = line("corner");
    let of = |name: &str| l.structures().join("Foundations").join(name);
    let frame = std::fs::read_to_string(of("closed-frame-with-bars.ohlfo")).unwrap();
    let frame = frame.replace("id = \"frame-2.4-bars\"", "id = \"pad-2.4-tied\"");
    std::fs::write(of("pad-with-tie-beams.ohlfo"), frame).unwrap();
    std::fs::remove_file(of("closed-frame-with-bars.ohlfo")).unwrap();
    let stub = std::fs::read_to_string(of("pad-with-stub.ohlfo")).unwrap();
    std::fs::remove_file(of("pad-with-stub.ohlfo")).unwrap();
    let stub = stub.replace("id = \"pad-2.8-stub\"", "id = \"pad-2.8\"");
    std::fs::write(of("pad-footing.ohlfo"), stub).unwrap();
    let mut h = open_line(&l.file);
    assert_eq!([not_ready(&h, "T2"), not_ready(&h, "T3")], ["", ""]);
    run(&mut h, &["T2", "T3"]);
    let corner = |t: &str| Corners::when(true).said(t);
    let kept = &table(&h).kept["T3"].open;
    let all = || (kept.gaps.iter().chain(&kept.here)).chain(&kept.method);
    assert!(all().any(|p| p.text.contains("corner")));
    for p in all() {
        for t in [&p.text].into_iter().chain(&p.methods).chain(&p.more) {
            assert_eq!(corner(t), *t);
        }
    }
    let html = report(&mut h, &l.dir.join("report.html"));
    let said = |t: &str| {
        let at = html.find(t).unwrap_or_else(|| panic!("not said: {t}"));
        let end = at + html[at..].find("</li>").unwrap();
        html[at..end].to_owned()
    };
    // (Both of the methods inside the concrete.)
    for (what, id) in [("the pad", "[T2]"), ("the corner", "[T3]")] {
        let line = said(&format!("nearer to the edge than {what} is high"));
        assert!(line.ends_with(id), "{line}");
        assert!(!line.contains("other numbers"), "{line}");
    }
}

/// A foundation for the ticked structures: handed over with what the line said,
/// for those alone that stand on something else; nothing changes here before
/// OHL-Design has answered, and an answer that never comes is said.
#[test]
fn a_foundation_is_chosen_for_the_ticked() {
    use ohl_foundation_model::choice::Choices;
    use ohl_structure_link::line_file::{Answer, StandOn, choices_path};
    let l = line("choose");
    let mut h = open_line(&l.file);
    looked(&mut h, "offered", |h| {
        !table(h).choose.offered[0].is_empty()
    });
    let ids = |h: &H, k: usize| -> Vec<String> {
        let all = &table(h).choose.offered[k];
        all.iter().map(|n| n.id.clone()).collect()
    };
    assert!(ids(&h, 1).contains(&"gravel".to_owned()));
    let says = |h: &H, id: &str| {
        let f = table(h).line().unwrap().clone();
        f.places[f.find(id).unwrap()]
            .foundation
            .clone()
            .unwrap_or_default()
    };
    let last = says(&h, "T3").foundation_type.unwrap();
    let other = ids(&h, 0).into_iter().find(|i| *i != last).unwrap();
    table_mut(&mut h).ticked = ["T2", "T3", "T12"].map(String::from).into();
    h.run_steps(2);
    assert!(is_disabled(&h, "Use for them (0)"));
    table_mut(&mut h).choose.foundation = Some(other.clone());
    let all = table(&h).choices();
    let t3 = all.iter().find(|c| c.structure == "T3").unwrap().clone();
    assert_eq!(t3.instead_of.foundation.as_ref(), Some(&last));
    // (Its ground is the same, and as confirmed as it was.)
    assert_eq!(t3.stands_on.ground, t3.instead_of.ground);
    assert_eq!(t3.stands_on.confirmed, t3.instead_of.confirmed);
    // Another ground is not the one confirmed; confirmed, where it stands.
    table_mut(&mut h).choose.ground = Some("gravel".into());
    let of = |h: &H, id: &str| table(h).choices().into_iter().find(|c| c.structure == id);
    let t12 = of(&h, "T12").unwrap();
    assert!(!t12.stands_on.confirmed && t12.at.is_none());
    table_mut(&mut h).choose.confirmed = Some(true);
    let t12 = of(&h, "T12").unwrap();
    assert!(t12.stands_on.confirmed && t12.at == Some(says(&h, "T12").at));
    let n = table(&h).choices().len();
    h.run_steps(2);
    screen_shot(&mut h, "line-choose");
    h.get_by_label(&format!("Use for them ({n})")).click();
    h.run_steps(2);
    let to = choices_path(&l.file);
    let given = Choices::load(&to).unwrap().unwrap();
    assert_eq!(given.choice.len(), n);
    assert_eq!(says(&h, "T3").foundation_type, Some(last));
    // OHL-Design takes T3's and not T12's.
    std::fs::remove_file(&to).unwrap();
    let mut now = says(&h, "T3");
    now.foundation_type = Some(other.clone());
    let answer = Answer {
        made: given.made,
        taken: vec!["T3".into()],
        refused: [("T12".into(), "the line says something else".into())].into(),
    };
    StandOn::new([("T3".into(), now)].into(), Some(answer))
        .write(&l.file)
        .unwrap();
    until(&mut h, "answered", |h| !table(h).is_handed());
    assert_eq!(says(&h, "T3").foundation_type, Some(other));
    let (said, not_all) = table(&h).choose.said.clone().unwrap();
    assert!(
        not_all && said.starts_with("Taken by the line for T3"),
        "{said}"
    );
    assert!(said.contains("Not for T12: the line says something else"));
    h.run_steps(2);
    assert!(has(&h, "Not for 1 (hover: which and why)"));
    // Nobody there: said, and taken back.
    table_mut(&mut h).ticked = ["T2".to_owned()].into();
    table_mut(&mut h).use_for_ticked();
    assert!(to.exists());
    until(&mut h, "given up", |h| !table(h).is_handed());
    assert!(!to.exists());
    assert!(
        table(&h)
            .choose
            .said
            .as_ref()
            .unwrap()
            .0
            .contains("nothing is changed")
    );
}

/// A result counts only with every part the same; each part that is another
/// one, or cannot be read, is named.
/// The load cases a plugin made, and that plugin replaced by another build of
/// it (2026-12-24: the result stayed current until it was run again, and the
/// run then refused the cases): the loads are others; the first build there
/// again, they are those of before.
#[test]
fn another_build_of_the_plugin_that_made_the_loads_is_seen() {
    use ohl_structure_link::made_cases::{
        MADE_CASES_FILE_FORMAT, MADE_CASES_FILE_VERSION, MadeBy, MadeCases, MadeEntries,
    };
    let l = line("build");
    let file = LineFile::open(&l.file).unwrap();
    let k = file.find("T3").unwrap();
    let place = crate::line::look::place_of(&file, &file.places[k]).unwrap();
    let made = MadeCases {
        format: MADE_CASES_FILE_FORMAT.into(),
        version: MADE_CASES_FILE_VERSION,
        structure: "T3".into(),
        sent: String::new(),
        notes: Vec::new(),
        replaces: Vec::new(),
        lapsed: None,
        made_by: MadeBy {
            plugin: "invented-code".into(),
            ..MadeBy::default()
        },
        entries: MadeEntries::default(),
        confirmed: None,
        cases: Vec::new(),
    };
    made.save(&made_cases_path(&place.file, "T3")).unwrap();
    let mut looker = crate::line::look::Looker::default();
    let mut loads = |id: &str| {
        let k = file.find(id).unwrap();
        let mut now = looker.look_at(&file, k..k + 1, &kept::Asked::default());
        now.remove(0).prints.loads
    };
    let (none, other) = (loads("T3"), loads("T4"));
    let plugin = place.dir().join("Plugins/invented-code");
    std::fs::create_dir_all(&plugin).unwrap();
    let from = examples().join("../plugins/examples/structure-load-cases-example");
    let manifest = std::fs::read_to_string(ohl_plugins::manifest_path(&from)).unwrap();
    std::fs::write(
        ohl_plugins::manifest_path(&plugin),
        manifest.replacen("structure-load-cases-example", "invented-code", 1),
    )
    .unwrap();
    let first = loads("T3");
    assert_ne!(first, none, "the plugin is there now");
    let more = plugin.join("data");
    std::fs::create_dir_all(&more).unwrap();
    std::fs::write(more.join("table.txt"), "invented").unwrap();
    assert_ne!(loads("T3"), first, "another build");
    std::fs::remove_dir_all(&more).unwrap();
    assert_eq!(loads("T3"), first, "the first one again");
    assert_eq!(loads("T4"), other, "it made none for T4");
}

#[test]
fn every_part_of_a_result_is_compared() {
    let of = |x: &str| kept::Prints {
        loads: format!("l{x}"),
        structure: format!("s{x}"),
        libraries: format!("b{x}"),
        place: format!("p{x}"),
        foundation: format!("f{x}"),
        named: None,
        ground: format!("g{x}"),
        check: format!("c{x}"),
        program: format!("v{x}"),
    };
    let asked = kept::Asked {
        norm: Some("n".into()),
        feet_give: false,
        slope: false,
    };
    let k = Kept::of(Err("why".into()), &asked, of("1"), "2026-12-24");
    assert_eq!(k.changed(&of("1"), &asked), Vec::<String>::new());
    assert_eq!(k.changed(&of("2"), &asked).len(), 8);
    let one = kept::Prints {
        program: "v2".into(),
        ..of("1")
    };
    let said = k.changed(&one, &asked);
    assert!(
        said.len() == 1 && said[0].contains("the program"),
        "{said:?}"
    );
    // Of a foundation that names entries, which of them; its own file too.
    let of_library = |file: &str, a: &str, b: &str| kept::Prints {
        foundation: format!("{file}{a}{b}"),
        named: Some(kept::Named {
            file: file.into(),
            entries: [("concrete a", a), ("micropile b", b)]
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .into(),
        }),
        ..of("1")
    };
    let with = Kept {
        of: of_library("f", "1", "1"),
        ..k.clone()
    };
    assert!(with.changed(&of_library("f", "1", "1"), &asked).is_empty());
    let said = with.changed(&of_library("f", "2", "1"), &asked);
    assert_eq!(said, ["concrete a of the library"]);
    let said = with.changed(&of_library("g", "2", "1"), &asked);
    assert_eq!(said, ["the foundation"]);
    // (No print is no match, not even of none.)
    let none = kept::Prints {
        ground: String::new(),
        ..of("1")
    };
    let unread = Kept {
        of: none.clone(),
        ..k.clone()
    };
    assert_eq!(unread.changed(&none, &asked), ["the ground"]);
    let give = kept::Asked {
        feet_give: true,
        ..asked.clone()
    };
    assert_eq!(k.changed(&of("1"), &give), ["whether the feet give"]);
}

/// The terrain round a structure changes its result where the slope as a whole
/// was asked for, and no other; the run looks at the slope on it.
#[test]
fn another_terrain_is_another_result_of_the_slope() {
    let mut l = line("terrain");
    let falls = |more: f64| {
        PlacedTerrain::new(2.0, 40, &[2.8; 81 * 81], move |[right, _]| {
            Some(-0.1 * right - more * (right - 20.0).clamp(0.0, 5.0))
        })
    };
    let mut looker = crate::line::look::Looker::default();
    let mut places = |l: &Line, slope: bool| {
        l.write();
        let file = LineFile::open(&l.file).unwrap();
        let k = file.find("T2").unwrap();
        let asked = kept::Asked {
            slope,
            ..kept::Asked::default()
        };
        let mut now = looker.look_at(&file, k..k + 1, &asked);
        now.remove(0).prints.place
    };
    let none = [false, true].map(|slope| places(&l, slope));
    assert_eq!(none[0], none[1], "nothing to read: as before");
    let mut on = |more: f64| {
        l.inputs.foundations.get_mut("T2").unwrap().terrain = Some(falls(more));
        [false, true].map(|slope| places(&l, slope))
    };
    let (even, bank) = (on(0.0), on(0.6));
    assert_eq!((&even[0], &bank[0]), (&none[0], &none[0]));
    assert!(even[1] != none[1] && bank[1] != even[1]);

    let mut h = open_line(&l.file);
    table_mut(&mut h).asked.slope = true;
    looked(&mut h, "asked", |_| true);
    run(&mut h, &["T2"]);
    let said = table(&h).kept["T2"].slope.clone();
    let said = said.map(|s| s.0).unwrap_or_default();
    assert!(said.contains("F = "), "{said}");
    assert_eq!(state(&h, "T2"), State::Current(CameTo::Calculated));
    l.inputs.foundations.get_mut("T2").unwrap().terrain = Some(falls(0.0));
    l.write();
    looked(&mut h, "out of date", |h| {
        state(h, "T2") != State::Current(CameTo::Calculated)
    });
}

/// A string of 5 kN without a wire beside the conductor's own at A1 of T3
/// (2026-12-27; before, the line sent nothing of it): the feet together carry
/// it, times each case's vertical factor, and nothing else changes in the sum.
#[test]
fn a_string_without_a_wire_reaches_the_feet() {
    let mut l = line("bare-string");
    let on_the_feet = |l: &Line, loads: &ohl_structure_link::StructureCaseLoads| {
        let f = LineFile::open(&l.file).unwrap();
        let place = crate::line::look::place_of(&f, &f.places[f.find("T3").unwrap()]).unwrap();
        let mut values = l.inputs.placed_values(loads, "T3", "Invented line");
        values.others.clear();
        let read = read_once(&place, &Libraries::of(&place), values.at_needed_version()).unwrap();
        let s = read.taken(place.dir(), JointOptions::default());
        let ohl_foundation_ui::Loads::Table {
            table,
            recipes,
            line,
        } = &s.loads
        else {
            panic!("no plugin made its cases")
        };
        let ask = ohl_foundation_link::Ask {
            text: &s.text,
            dir: s.dir.as_deref(),
            sections: &s.sections,
            table: Some(table),
            behind: Some(ohl_foundation_link::Behind {
                recipes,
                line: line.as_deref(),
            }),
            made: None,
            extension: s.extension.as_deref(),
            case: None,
            options: s.options,
            stands: Default::default(),
            software: "test",
        };
        let budget = ohl_foundation_link::default_budget();
        let out = ohl_foundation_link::support_loads(&ask, &budget).unwrap();
        assert!(out.failed.is_empty(), "{:?}", out.failed);
        out.cases
    };
    let before = on_the_feet(&l, &l.loads);
    let t3 = l.inputs.line.structures.iter_mut().find(|s| s.id == "T3");
    let t3 = t3.unwrap();
    let mut wire = t3.wires[0].clone();
    (wire.label, wire.set, wire.weight) = ("W9".into(), None, 0.0);
    let mut string = t3.strings.iter().find(|s| s.top == "A1").unwrap().clone();
    (string.label, string.wire) = ("S9".into(), "W9".into());
    (string.weight, string.wind_area) = (5000.0, 0.0);
    t3.wires.push(wire);
    t3.strings.push(string);
    let loads = l.inputs.compute().unwrap();
    let after = on_the_feet(&l, &loads);
    assert!(before.len() == after.len() && before.len() >= 3);
    for (b, a) in before.iter().zip(&after) {
        // (The line's cases, "wind (line)" where the type has one of the name;
        // of the type's own, one takes the line's ice.)
        let name = a.case.split(" (").next().unwrap();
        let of_the_line = l.inputs.load_cases.iter().find(|c| c.name == name);
        let factor = match (of_the_line, name) {
            (Some(c), _) => c.vertical,
            (None, "ice, unbalanced") => 1.3,
            (None, _) => 0.0,
        };
        let more: [f64; 3] = std::array::from_fn(|k| {
            let sum = |c: &ohl_foundation_model::loads::CaseLoads| {
                c.feet.iter().map(|f| f.force[k]).sum::<f64>()
            };
            sum(a) - sum(b)
        });
        for (k, (b, a)) in b.feet.iter().zip(&a.feet).enumerate() {
            eprintln!("foot {k}: {:.0?} N, now {:.0?} N", b.force, a.force);
        }
        eprintln!("{}: {more:.1?} N more on the feet", a.case);
        assert!((more[2] + 5000.0 * factor).abs() < 1.0, "{more:?}");
        assert!(more[0].abs() < 1.0 && more[1].abs() < 1.0, "{more:?}");
    }
}
