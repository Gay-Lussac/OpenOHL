//! The structures' **local conditions** (factors on the wind and the ice
//! of their spans, 2026-11-03) in the commands: taken as the desktop
//! app's **Use local conditions** does, or said to be left out — NOT ON
//! THE SAFE SIDE where a factor above 1 is (2026-12-22). A span's own local
//! wind and ice always count.

use ohl_clearance::check_scope::{local_given, local_left, wind_words};
use ohl_line::Line;
use ohl_line::local::{Purpose, localized};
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
    let words = wind_words(purpose);
    let mut notes = Vec::new();
    let line = if ticked {
        let (n, _) = local_given(&line, purpose, cases);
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
        notes.extend(local_left(&line, purpose, cases, to_take));
        line
    };
    (line, notes)
}

/// [`conditions`] of a command that never takes them: what to say.
pub(crate) fn not_taken(
    line: &Line,
    purpose: Purpose,
    cases: &[WeatherCase],
    to_take: &str,
) -> Vec<String> {
    conditions(line.clone(), purpose, cases, false, to_take).1
}

/// [`not_taken`] of a command whose results do not say them, with the
/// spans' own factors below 1 ([`ohl_clearance::solve_notes::low_factors`],
/// 2026-12-25: the fields and the checks say them themselves).
pub(crate) fn ignored(
    line: &Line,
    purpose: Purpose,
    cases: &[WeatherCase],
    to_take: &str,
) -> Vec<String> {
    let mut notes = not_taken(line, purpose, cases, to_take);
    notes.extend(ohl_clearance::solve_notes::low_factors(line));
    notes
}
