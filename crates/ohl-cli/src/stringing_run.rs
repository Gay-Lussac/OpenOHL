// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl stringing`: the stringing chart of chosen sections of a line over
//! a range of temperatures ([`ohl_construction::chart`]), or with
//! `--pull` the clipping offsets of one pull ([`ohl_construction::pull`]);
//! text, CSV and a printable HTML page. `ohl sagtension` keeps its own
//! job files (one section given by its spans); this reads a line or
//! project file.

use std::path::PathBuf;

use clap::Args;
use ohl_construction::chart::{ChartOptions, ChartState, Run, chart, temperatures};
use ohl_construction::pull::{PullOptions, pull};
use ohl_construction::{pick, report};

use crate::analysis_run::{ModelArgs, load_with_structures};
use crate::verdict::Verdict;

/// `ohl stringing`.
#[derive(Args)]
pub struct StringingArgs {
    #[command(flatten)]
    pub model: ModelArgs,
    /// Weather case file (.ohlwc): the cases of the final conditions
    /// (Criteria › Creep-Stretch), needed for the states creep and load.
    #[arg(long)]
    pub weather: Option<PathBuf>,
    /// A section of the chart, by id (repeatable; with --circuit and
    /// --from/--to: every section any of them takes; none: every section).
    #[arg(long)]
    pub section: Vec<String>,
    /// The sections of a circuit, by name (repeatable).
    #[arg(long)]
    pub circuit: Vec<String>,
    /// With --to: the sections strung over the structures from this one
    /// to that one along an alignment holding both.
    #[arg(long, requires = "to")]
    pub from: Option<String>,
    /// See --from.
    #[arg(long, requires = "from")]
    pub to: Option<String>,
    /// Temperatures, °C: FROM:TO:STEP (both ends included).
    #[arg(long, default_value = "-20:80:5", allow_hyphen_values = true)]
    pub temperatures: String,
    /// The states, comma-separated: blocks (initial, in the blocks, as the
    /// section window's Sagging panel), initial, creep, load (as the line
    /// is solved, its condition set to the state).
    #[arg(long, value_delimiter = ',', default_value = "blocks")]
    pub state: Vec<String>,
    /// The numbers of waves timed: two, comma-separated.
    #[arg(long, value_delimiter = ',', default_value = "3,5")]
    pub waves: Vec<u32>,
    /// Threads (sections side by side; default: half the computer's).
    #[arg(long)]
    pub threads: Option<usize>,
    /// Instead of the chart, the clipping offsets of one pull: FIRST or
    /// FIRST..LAST (section ids; the sections between follow the wire
    /// through the blocks at the dead-ends between them).
    #[arg(long)]
    pub pull: Option<String>,
    /// With --pull: the wire's temperature at sagging, °C.
    #[arg(long, requires = "pull", allow_hyphen_values = true)]
    pub sag_temperature: Option<f64>,
    /// With --pull: the wire's temperature at clipping in, °C (default:
    /// the sagging temperature, no offsets).
    #[arg(long, requires = "pull", allow_hyphen_values = true)]
    pub clip_temperature: Option<f64>,
    /// Write the chart or the offsets as CSV here.
    #[arg(long)]
    pub csv: Option<PathBuf>,
    /// Write the chart or the offsets as a printable HTML page here.
    #[arg(long)]
    pub html: Option<PathBuf>,
    /// Do not print the tables (the summary only; for many sections).
    #[arg(long)]
    pub quiet: bool,
}

/// FROM:TO:STEP as temperatures.
fn parse_temperatures(text: &str) -> Result<Vec<f64>, String> {
    let parts: Vec<f64> = text
        .split(':')
        .map(|p| p.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("--temperatures {text}: FROM:TO:STEP, e.g. -20:80:5"))?;
    match parts.as_slice() {
        [t] => Ok(vec![*t]),
        [a, b, s] => temperatures(*a, *b, *s),
        _ => Err(format!(
            "--temperatures {text}: FROM:TO:STEP, e.g. -20:80:5"
        )),
    }
}

/// The sections asked, in the line's order.
fn chosen(a: &StringingArgs, line: &ohl_line::Line) -> Result<Vec<String>, String> {
    for id in &a.section {
        if !line.sections.iter().any(|s| &s.id == id) {
            return Err(format!("no section {id}"));
        }
    }
    let range = match (&a.from, &a.to) {
        (Some(f), Some(t)) => Some(pick::sections_between(line, f, t)?),
        _ => None,
    };
    let all = a.section.is_empty() && a.circuit.is_empty() && range.is_none();
    let ids: Vec<String> = line
        .sections
        .iter()
        .filter(|s| {
            all || a.section.contains(&s.id)
                || a.circuit.contains(&s.circuit_name)
                || range.as_ref().is_some_and(|r| r.contains(&s.id))
        })
        .map(|s| s.id.clone())
        .collect();
    if ids.is_empty() {
        return Err("no section taken (--section, --circuit, --from/--to)".into());
    }
    Ok(ids)
}

/// Writes `text` to `path`, said.
fn write(path: &Option<PathBuf>, text: &str) -> Result<(), String> {
    if let Some(p) = path {
        std::fs::write(p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("wrote {}", p.display());
    }
    Ok(())
}

/// `ohl stringing`. Its [`Verdict`] (2026-12-29): a section or state that
/// could not be made is left out.
pub fn run(a: &StringingArgs) -> Result<Verdict, String> {
    let mut l = load_with_structures(&a.model)?;
    if let Some(w) = &a.weather {
        let set = ohl_weather::WeatherCases::load(w)?;
        crate::reference_run::give_weather(&mut l.line, &set.cases);
    }
    let (line, library) = (&l.line, &l.library);
    let title = if line.name.is_empty() {
        a.model
            .file
            .file_name()
            .map_or("line".into(), |n| n.to_string_lossy().into_owned())
    } else {
        line.name.clone()
    };
    let date = ohl_drawing::today();
    if let Some(p) = &a.pull {
        let (first, last) = match p.split_once("..") {
            Some((f, l)) => (f.trim(), l.trim()),
            None => (p.trim(), p.trim()),
        };
        let sections = pick::pull_chain(line, first, last)?;
        let first_section = line
            .sections
            .iter()
            .find(|s| s.id == first)
            .ok_or_else(|| format!("no section {first}"))?;
        let sag = a
            .sag_temperature
            .unwrap_or_else(|| first_section.stringing.temperature());
        let options = PullOptions {
            sag_temperature: sag,
            clip_temperature: a.clip_temperature.unwrap_or(sag),
        };
        let p = pull(line, library, &sections, &options, None)?;
        print!("{}", report::pull_text(&p));
        write(&a.csv, &report::pull_csv(&p))?;
        write(&a.html, &report::pull_html(&p, &title, &date))?;
        return Ok(Verdict::Kept);
    }
    let states: Vec<ChartState> = a
        .state
        .iter()
        .map(|k| {
            ChartState::parse(k)
                .ok_or_else(|| format!("--state {k}: blocks, initial, creep or load"))
        })
        .collect::<Result<_, _>>()?;
    let waves: [u32; 2] = match a.waves.as_slice() {
        [x, y] if *x > 0 && *y > 0 => [*x, *y],
        _ => return Err("--waves: two numbers above 0, e.g. 3,5".into()),
    };
    let options = ChartOptions {
        temperatures: parse_temperatures(&a.temperatures)?,
        states,
        waves,
    };
    let ids = chosen(a, line)?;
    let threads = a
        .threads
        .unwrap_or_else(ohl_construction::default_threads)
        .max(1);
    println!(
        "{} sections × {} temperatures × {} state(s) on {threads} thread(s)",
        ids.len(),
        options.temperatures.len(),
        options.states.len()
    );
    let t = std::time::Instant::now();
    let c = chart(
        line,
        library,
        &ids,
        &options,
        &Run {
            threads,
            ..Run::default()
        },
    );
    if a.quiet {
        for d in report::chart_definitions(&c) {
            println!("{d}");
        }
        for n in report::chart_not_safe(&c) {
            println!("\n{n}");
        }
    } else {
        print!("{}", report::chart_text(&c));
    }
    let failures = c.failures();
    let made = (c.sections.iter())
        .filter(|s| s.error.is_none() && s.states.iter().all(|p| p.values.is_ok()))
        .count();
    println!(
        "\n{made} sections made in {:.1} s; {} not made or not in every state",
        t.elapsed().as_secs_f64(),
        c.sections.len() - made
    );
    for f in &failures {
        println!("  NOT MADE: {f}");
    }
    write(&a.csv, &report::chart_csv(&c))?;
    write(&a.html, &report::chart_html(&c, &title, &date))?;
    Ok(Verdict::of(0, failures.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperatures_are_read() {
        assert_eq!(parse_temperatures("-20:80:5").unwrap().len(), 21);
        assert_eq!(parse_temperatures("15").unwrap(), vec![15.0]);
        assert!(parse_temperatures("a:b").is_err());
    }

    /// The command on the example line: the chart's CSV and page, and a
    /// pull's.
    #[test]
    fn the_command_writes_the_chart_and_the_pull() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ex = root.join("examples/synthetic-line");
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-stringing-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let args = |extra: &[&str]| {
            let mut v = vec![
                "ohl".to_owned(),
                "stringing".to_owned(),
                ex.join("synthetic-line.ohl.json").display().to_string(),
                "--library".to_owned(),
                root.join("libraries/cables").display().to_string(),
                "--weather".to_owned(),
                ex.join("weather-cases.ohlwc").display().to_string(),
            ];
            v.extend(extra.iter().map(|s| (*s).to_owned()));
            v
        };
        #[derive(clap::Parser)]
        struct Cli {
            #[command(subcommand)]
            command: Sub,
        }
        #[derive(clap::Subcommand)]
        enum Sub {
            Stringing(StringingArgs),
        }
        use clap::Parser as _;
        let csv = dir.join("chart.csv");
        let html = dir.join("chart.html");
        let Sub::Stringing(a) = Cli::parse_from(args(&[
            "--section",
            "S1",
            "--temperatures",
            "0:40:20",
            "--state",
            "blocks,creep",
            "--csv",
            csv.to_str().unwrap(),
            "--html",
            html.to_str().unwrap(),
        ]))
        .command;
        run(&a).unwrap();
        let text = std::fs::read_to_string(&csv).unwrap();
        // 2 states × 3 temperatures × 4 spans.
        assert_eq!(text.lines().count(), 1 + 24, "{text}");
        assert!(
            std::fs::read_to_string(&html)
                .unwrap()
                .contains("Final after creep")
        );
        let pull_csv = dir.join("pull.csv");
        let Sub::Stringing(a) = Cli::parse_from(args(&[
            "--pull",
            "S1",
            "--sag-temperature",
            "15",
            "--clip-temperature",
            "35",
            "--csv",
            pull_csv.to_str().unwrap(),
        ]))
        .command;
        run(&a).unwrap();
        assert_eq!(
            std::fs::read_to_string(&pull_csv).unwrap().lines().count(),
            6
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
