//! The structures' **local conditions** (factors on the wind and the ice
//! of their spans, 2026-11-03) in the commands: taken as the desktop
//! app's **Use local conditions** does, or said to be left out — NOT ON
//! THE SAFE SIDE where a factor above 1 is (2026-12-22). A span's own local
//! wind and ice always count.

use ohl_line::Line;
use ohl_line::local::{LocalConditions, Purpose, localized};
use ohl_weather::WeatherCase;

/// How to have them taken by a check with a rule file.
pub(crate) const TO_TAKE: &str = "To take them, give --local, or `local = true` under [check] in \
                                  the rule file (Use local conditions in OHL-Design)";

/// How to have them taken by a command without a rule file.
pub(crate) const TO_TAKE_FLAG: &str =
    "To take them, give --local (Use local conditions in OHL-Design)";

/// Whether they are asked for: `flag` (`--local`) or the rule file's
/// `[check] local`.
pub(crate) fn asked(flag: bool, set: &ohl_clearance::rules::RuleSet) -> bool {
    flag || set.check.as_ref().is_some_and(|c| c.local)
}

/// The wind a purpose takes, in words (as the windows say it).
fn wind_words(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Strength => "wind for strength",
        Purpose::Clearance => "wind for clearances",
    }
}

/// The factors of `l` that a check for `purpose` in cases with wind
/// (`wind`) and ice (`ice`) would take: the wind's, the wire ice's.
fn factors(l: &LocalConditions, purpose: Purpose, wind: bool, ice: bool) -> [Option<f64>; 2] {
    let w = match purpose {
        Purpose::Strength => l.wind_static,
        Purpose::Clearance => l.wind_clearance,
    };
    [w.filter(|_| wind), l.wire_ice.filter(|_| ice)]
}

/// The line a command computes `cases` on: with `ticked` its structures'
/// local wind for `purpose` and wire ice on their spans
/// ([`ohl_line::local::localized`], as the window), else as it is; and
/// what to say about it (nothing where no structure gives a factor these
/// cases would take). `to_take`: how to have them taken, a sentence.
pub(crate) fn conditions(
    line: Line,
    purpose: Purpose,
    cases: &[WeatherCase],
    ticked: bool,
    to_take: &str,
) -> (Line, Vec<String>) {
    let wind = cases.iter().any(|c| c.wind_pressure.si() > 0.0);
    let ice = cases.iter().any(WeatherCase::has_ice);
    let given: Vec<[Option<f64>; 2]> = line
        .structures
        .iter()
        .map(|s| factors(&s.local, purpose, wind, ice))
        .filter(|f| f.iter().any(Option::is_some))
        .collect();
    let (n, words) = (given.len(), wind_words(purpose));
    let mut notes = Vec::new();
    let line = if ticked {
        notes.push(if n == 0 {
            "local conditions asked: no structure gives a wind or ice factor for these weather \
             cases, taken as written"
                .to_owned()
        } else {
            format!(
                "local conditions taken ({words}, wire ice): {n} structure(s), spans {}",
                line.solver.local_spans.as_str()
            )
        });
        localized(&line, purpose)
    } else {
        if n > 0 {
            let largest = given
                .iter()
                .flatten()
                .flatten()
                .fold(1.0_f64, |a, f| a.max(*f));
            let safe = if largest > 1.0 {
                format!(
                    "NOT ON THE SAFE SIDE (local conditions not taken): a structure's local wind \
                     or ice factor is above 1 (the largest {largest}), its spans carry more than \
                     the weather cases as written. "
                )
            } else {
                String::new()
            };
            notes.push(format!(
                "{safe}local conditions not taken ({words}, wire ice), {n} structure(s) give \
                 some. {to_take}"
            ));
        }
        line
    };
    notes.extend(low(&line, wind, ice));
    (line, notes)
}

/// [`conditions`] of a command that never takes them: what to say.
pub(crate) fn ignored(
    line: &Line,
    purpose: Purpose,
    cases: &[WeatherCase],
    to_take: &str,
) -> Vec<String> {
    conditions(line.clone(), purpose, cases, false, to_take).1
}

/// The spans of the line computed on that take less than the case.
fn low(line: &Line, wind: bool, ice: bool) -> Vec<String> {
    let mut notes = Vec::new();
    for (what, load, pick, on) in [
        ("wind", "wind", 0, wind),
        ("ice", "ice or snow on the wires", 1, ice),
    ] {
        if !on {
            continue;
        }
        let factors = line
            .sections
            .iter()
            .flat_map(|s| [&s.wind_factors, &s.ice_factors][pick].iter())
            .map(|f| f.factor)
            .filter(|f| *f < 1.0);
        let (n, least) = factors.fold((0, 1.0_f64), |(n, l), f| (n + 1, l.min(f)));
        if n > 0 {
            notes.push(format!(
                "NOT ON THE SAFE SIDE (local {what}): a factor below 1 on {n} span(s), the \
                 smallest {least}: they take less than the weather case's {load}. Unsafe if the \
                 shelter is not there for every direction and season, or is lost, or if the \
                 design code allows no less than the case. Safe where a study of the site gives \
                 the factor and the code allows it"
            ));
        }
    }
    notes
}
