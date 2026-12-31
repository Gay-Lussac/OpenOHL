// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The dynamic method on the example line.

use super::*;
use crate::ice_shedding::{Failed, IceSheddingRule, SIDEWAYS_NOTE, Shedding, check_told, solves};
use crate::not_checked::left_out;
use crate::rules::{Requirement, RuleSet};
use ohl_line::condition::Calculation;
use ohl_line::objects::{LineObject, Shape};
use ohl_line::{SpanPlace, SpanPoint};

struct Example {
    line: Line,
    library: ohl_cables::Library,
    cases: Vec<WeatherCase>,
    /// Sections taken out of the solves, and those said to have failed.
    missing: Vec<&'static str>,
    failed: Vec<Failed>,
}

fn example() -> Example {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/synthetic-line");
    Example {
        line: Line::load(&example.join("synthetic-line.ohl.json")).unwrap(),
        library: ohl_cables::Library::load(&root.join("libraries/cables")).unwrap(),
        cases: ohl_weather::WeatherCases::load(&example.join("weather-cases.ohlwc"))
            .unwrap()
            .cases,
        missing: Vec::new(),
        failed: Vec::new(),
    }
}

/// A rule of this method on the glaze ice, `distance` m asked.
fn rule(name: &str, distance: f64) -> IceSheddingRule {
    IceSheddingRule {
        cases: vec!["glaze ice".into()],
        method: Method::Dynamic,
        distance: Requirement::Fixed(distance),
        ..IceSheddingRule::blank(name)
    }
}

impl Example {
    /// Checks `rules` on the sections `keep`; what `then` makes of it.
    fn check<T>(
        &self,
        rules: &[IceSheddingRule],
        keep: &[&str],
        budget: &Budget,
        then: impl FnOnce(&Ask<'_>, Result<IceSheddingReport, String>) -> T,
    ) -> T {
        let (plan, notes) = solves(rules, &self.cases, self.cases.len());
        assert!(notes.is_empty(), "{notes:?}");
        let shapes: Vec<Vec<SectionShape>> = plan
            .iter()
            .map(|(c, k)| {
                let line = crate::calculation::line_for(&self.line, *k);
                ohl_line::solve::solve_line(&line, &self.library, c)
                    .into_iter()
                    .map(Result::unwrap)
                    .filter(|s| !self.missing.contains(&s.section.as_str()))
                    .collect()
            })
            .collect();
        let solved: Vec<_> = plan
            .iter()
            .zip(&shapes)
            .map(|((c, k), s)| (c, *k, s.as_slice()))
            .collect();
        let keep: BTreeSet<String> = keep.iter().map(|k| (*k).to_owned()).collect();
        let ask = Ask {
            line: &self.line,
            library: &self.library,
            rules,
            cases: &self.cases,
            checked: self.cases.len(),
            solved: &solved,
            failed: &self.failed,
            filter: &Default::default(),
            keep: Some(&keep),
            targets: None,
        };
        let report = check_told(&ask, &Progress::default(), budget);
        then(&ask, report)
    }
}

/// For each distance the worst of the calculations is taken, and the row
/// says which: found again here by making each calculation alone. Not
/// always the same one, and never every span only.
#[test]
fn the_worst_of_the_calculations_is_taken() {
    let e = example();
    let rules = [rule("over time", 1.0)];
    e.check(&rules, &["S2"], &Budget::new(), |ask, report| {
        let report = report.unwrap();
        for n in &report.notes {
            println!("{n}");
        }
        assert_eq!(left_out(&report.notes), 0);
        let mut notes = Vec::new();
        let groups = groups(ask, &mut notes);
        let tasks = tasks(ask, &groups, &mut notes);
        let [t] = &tasks[..] else {
            panic!("one section")
        };
        let words: Vec<String> = t.shed.iter().map(Shed::words).collect();
        assert_eq!(
            words,
            [
                "span 1 alone",
                "span 2 alone",
                "span 3 alone",
                "span 4 alone",
                "every span"
            ]
        );
        let alone: Vec<Jump> = t
            .shed
            .iter()
            .map(|s| calculate(ask, t, s, &Budget::new()).unwrap().jump)
            .collect();
        let mut won = BTreeSet::new();
        for r in &report.rows {
            let when = r.over_time.as_ref().unwrap();
            let k = t
                .pairs
                .iter()
                .position(|p| {
                    let o = &t.group.wires[p.other];
                    (p.span, &o.section, o.span) == (r.span, &r.other, r.other_span)
                })
                .unwrap();
            let own = |s: &Shed| {
                let w = &t.group.wires[t.pairs[k].wire];
                if s.spans.contains(&r.span) {
                    t.cable.diameter.si() / 2.0 + w.polyline_error
                } else {
                    w.outer_radius()
                }
            };
            let other = t.group.wires[t.pairs[k].other].outer_radius();
            let each: Vec<f64> = alone
                .iter()
                .zip(&t.shed)
                .map(|(j, s)| (j.nearest[k].distance - own(s) - other).max(0.0))
                .collect();
            println!(
                "{} {} to {} {}: {:.3} before {:.3}, {} at {:.2} s; {each:.3?}",
                r.section,
                r.span + 1,
                r.other,
                r.other_span + 1,
                r.after,
                r.before,
                when.shed.words(),
                when.time
            );
            let least = each.iter().copied().fold(f64::INFINITY, f64::min);
            assert_eq!(r.after, least);
            assert_eq!(
                each[t.shed.iter().position(|s| *s == when.shed).unwrap()],
                least
            );
            assert!(r.after <= r.before);
            won.insert(when.shed.words());
        }
        assert!(report.rows.iter().filter(|r| r.other == "S1").count() >= 4);
        assert!(won.len() > 1, "{won:?}");
        // The heights and pulls: the largest of each.
        let [s] = &report.over_time[..] else {
            panic!("one section")
        };
        assert_eq!(
            (s.spans.len(), s.strings.len(), s.calculated.len()),
            (4, 5, 5)
        );
        for m in &s.spans {
            let most = |of: &dyn Fn(&Jump) -> f64| alone.iter().map(of).fold(0.0, f64::max);
            assert_eq!(m.rise.value, most(&|j| j.spans[m.span].rise));
            let pull = m.pull.as_ref().unwrap();
            assert_eq!(pull.value, most(&|j| j.spans[m.span].pull.unwrap().0));
            assert_eq!(
                m.rise.when.shed.words(),
                format!("span {} alone", m.span + 1)
            );
        }
        for m in &s.strings {
            let (force, pull) = (m.force.unwrap(), m.pull.as_ref().unwrap());
            let size = (force[0].powi(2) + force[1].powi(2) + force[2].powi(2)).sqrt();
            assert!((size - pull.value).abs() < 1e-6 * size);
            assert!(pull.value >= m.iced);
        }
        // The envelope drawn reaches the greatest height.
        for d in &report.jumped {
            let top = |p: &[P3]| p.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
            let iced = &t
                .group
                .wires
                .iter()
                .find(|w| w.section == "S2" && w.span == d.span);
            assert!(top(&d.points) >= top(&iced.unwrap().points) - 0.05);
        }
        assert_eq!(report.jumped.len(), 4);
        // Where each comes nearest: the wire beside it in its own span (S1)
        // and each distance too short, the wire at that moment as near to
        // the other as the row says.
        let mut looks_safe = 0;
        let near = report.jumped.iter().flat_map(|d| &d.nearest);
        let short = near.clone().filter(|n| !n.passes()).count();
        assert_eq!(short, report.failures().count());
        for d in &report.jumped {
            let own = |n: &ComesNearest| (n.other.as_str(), n.other_span) == ("S1", d.span);
            assert!(d.nearest.iter().any(own), "{:?}", d.nearest);
        }
        for (d, n) in (report.jumped.iter()).flat_map(|d| d.nearest.iter().map(move |n| (d, n))) {
            assert!(report.rows.iter().any(|r| {
                (r.span, r.after, r.points, &r.other, r.other_span)
                    == (d.span, n.after, n.places, &n.other, n.other_span)
                    && Some(&n.when) == r.over_time.as_ref()
            }));
            let other = (t.group.wires.iter())
                .find(|w| (&w.section, w.span) == (&n.other, n.other_span))
                .unwrap();
            let to = |p: &[P3]| {
                let axes = super::super::polyline_distance(p, &other.points).unwrap().0;
                axes - t.cable.diameter.si() / 2.0 - other.outer_radius()
            };
            println!(
                "{} {} to {}: nearest {:.3} m, its shape {:.3} m, the greatest heights {:.3} m",
                d.section,
                d.span + 1,
                n.other,
                n.after,
                to(&n.points),
                to(&d.points)
            );
            assert!((to(&n.points) - n.after).abs() < 0.1);
            looks_safe += usize::from(to(&d.points) > n.after + 1.0);
        }
        // The greatest heights alone do not show it.
        assert!(looks_safe > 0);
    });
}

/// Before anything is solved: the same jumps as after it, and about the
/// same time.
#[test]
fn what_is_expected_before_the_line_is_solved() {
    let e = example();
    let mut rules = vec![rule("over time", 0.5), rule("again", 1.0)];
    let one = |keep: &[&str]| {
        e.check(
            &rules,
            keep,
            &Budget::new().time_limit(Duration::ZERO),
            |ask, _| {
                let unsolved = Ask {
                    solved: &[],
                    ..*ask
                };
                (expected(&unsolved), planned(ask))
            },
        )
    };
    for keep in [&["S1", "S2", "S3"][..], &["S3"]] {
        let (Some(before), Some(after)) = one(keep) else {
            panic!("nothing planned")
        };
        println!("{}\n{}", before.words(), after.words());
        assert_eq!(
            (before.sections, before.calculations),
            (after.sections, after.calculations)
        );
        for (a, b) in before.seconds.iter().zip(after.seconds) {
            assert!((0.5..2.0).contains(&(a / b)), "{before:?} {after:?}");
        }
    }
    // The simplified method calculates none.
    for r in &mut rules {
        r.method = Method::Simplified;
    }
    let none = e.check(&rules, &["S3"], &Budget::new(), |ask, _| expected(ask));
    assert_eq!(none, None);
}

/// The simplified rules beside a dynamic one, and a file without one, give
/// what they gave before to the last digit; their report as saved holds no
/// word of the other method, and one saved before is read.
#[test]
fn the_simplified_rules_stay_as_they_are() {
    let mut e = example();
    // The branch jumper of then (longer since 2026-12-31): S1 carries it.
    e.line.jumpers[0].sag = Some(1.5);
    let simplified = |shedding| IceSheddingRule {
        method: Method::Simplified,
        shedding,
        // (The default of then; since 2026-12-30 2.25 with one span.)
        factor: 2.0,
        ..rule("simplified", 0.5)
    };
    let old = [simplified(Shedding::One), simplified(Shedding::All)];
    let keep = ["S1", "S2", "S3"];
    let alone = e.check(&old, &keep, &Budget::new(), |_, r| r.unwrap());
    let mut both = old.to_vec();
    both.push(rule("over time", 0.5));
    let mixed = e.check(&both, &["S3"], &Budget::new(), |_, r| r.unwrap());
    let same: Vec<_> = mixed.rows.iter().filter(|r| r.rule < 2).collect();
    assert!(!same.is_empty() && mixed.rows.iter().any(|r| r.rule == 2));
    for r in same {
        let was = alone.rows.iter().find(|a| {
            (a.rule, &a.section, a.span, &a.other, a.other_span)
                == (r.rule, &r.section, r.span, &r.other, r.other_span)
        });
        assert_eq!(was, Some(r));
    }
    // As the check gave them before this method was there (2026-12-27).
    for (r, was) in alone.rows.iter().zip(BEFORE) {
        for (now, was) in [r.rise, r.jump, r.before, r.after].into_iter().zip(was) {
            // (The last digits are the machine's.)
            assert!((now - was).abs() <= 1e-12 * was.abs(), "{now} {was}");
        }
    }
    let text = serde_json::to_string(&alone).unwrap();
    assert!(
        ["over_time", "\"shed\"", "\"nearest\""]
            .iter()
            .all(|w| !text.contains(w))
    );
    assert_eq!(
        serde_json::from_str::<IceSheddingReport>(&text).unwrap(),
        alone
    );
    let text = serde_json::to_string(&mixed).unwrap();
    assert_eq!(
        serde_json::from_str::<IceSheddingReport>(&text).unwrap(),
        mixed
    );
    // The columns: the same, and two more only with a jump over time.
    let (a, b) = (alone.csv(&old, &e.line), mixed.csv(&both, &e.line));
    assert!(
        a.lines()
            .next()
            .unwrap()
            .ends_with("other_x,other_y,other_z")
    );
    assert!(b.lines().next().unwrap().ends_with("other_z,shed,time_s"));
    let columns = |t: &str| -> Vec<usize> { t.lines().map(|l| l.split(',').count()).collect() };
    assert!(columns(&a).iter().all(|n| *n == 26));
    assert!(columns(&b).iter().all(|n| *n == 28), "{b}");
    assert!(b.contains("alone,"));
}

/// The first three rows of the simplified rules: rise, jump, before, after.
const BEFORE: [[f64; 4]; 3] = [
    [
        0.9763025387634343,
        1.9526050775268686,
        1.470746384707585,
        1.3481095630162128,
    ],
    [
        3.392501895376049,
        6.785003790752098,
        1.470746384707585,
        1.35462276017081,
    ],
    [
        0.9763025387634343,
        1.9526050775268686,
        1.7112673554816247,
        1.605093052385727,
    ],
];

/// A section this calculation does not take has no row, and the check says
/// so: never all checked. The others are checked all the same.
#[test]
fn a_refused_section_is_never_all_checked() {
    let mut e = example();
    let s = e.line.sections.iter_mut().find(|s| s.id == "S2").unwrap();
    s.calculation = Calculation::INITIAL_RS;
    let rules = [rule("over time", 0.01)];
    let report = e.check(&rules, &["S2", "S3"], &Budget::new(), |_, r| r.unwrap());
    assert!(!report.rows.is_empty() && report.rows.iter().all(|r| r.section == "S3"));
    assert_eq!(left_out(&report.notes), 1, "{:?}", report.notes);
    let n = report.notes.iter().find(|n| n.starts_with(MARK)).unwrap();
    println!("{n}");
    assert!(n.contains("section S2") && n.contains("ruling span"));
    assert!(n.contains("span 1 alone, span 2 alone") && n.contains("every span"));
    assert!(n.contains("No distance of this section was checked"));
    let [a, b] = &report.over_time[..] else {
        panic!("{:?}", report.over_time)
    };
    assert!(a.spans.is_empty() && a.calculated.iter().all(|c| c.no_result.is_some()));
    assert!(b.spans.len() == 2 && b.calculated.iter().all(|c| c.no_result.is_none()));
}

/// A section strung so slack that its solve loses some of its wire has no
/// distance: it hangs higher in it than it does (2026-12-30: calculated, and
/// checked). With the simplified solve of its blocks, which keeps the wire,
/// that is not why.
#[test]
fn a_section_that_lost_wire_is_not_checked() {
    let mut e = example();
    e.line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    let rules = [rule("over time", 0.01)];
    let lost = |e: &Example| {
        let report = e.check(&rules, &["S1", "S3"], &Budget::new(), |_, r| r.unwrap());
        let said = (report.notes.iter())
            .find(|n| n.starts_with(MARK) && n.contains(" of wire are missing"))
            .cloned();
        (said, report)
    };
    let (said, report) = lost(&e);
    let said = said.unwrap_or_else(|| panic!("{:?}", report.notes));
    assert!(said.contains("section S1"), "{said}");
    assert!(!report.rows.is_empty() && report.rows.iter().all(|r| r.section == "S3"));
    e.line.solver.blocks = ohl_line::InTheBlocks::EqualH;
    assert_eq!(lost(&e).0, None);
}

/// The time limit leaves what is not calculated named and not checked;
/// Stop ends the check with no result.
#[test]
fn the_time_limit_and_stop() {
    let e = example();
    let rules = [rule("over time", 0.01)];
    let none = Budget::new().time_limit(Duration::ZERO);
    let report = e.check(&rules, &["S3"], &none, |ask, _| {
        // (The simplified part ends with it; the jumps alone are asked.)
        let mut report = IceSheddingReport::default();
        check(ask, &mut report, &Progress::default(), &none).unwrap();
        report
    });
    assert!(report.rows.is_empty());
    assert_eq!(left_out(&report.notes), 1, "{:?}", report.notes);
    assert!(report.notes[0].contains("the time limit of 1 s ran out"));
    let token = CancelToken::new();
    token.cancel();
    let stop = Budget::new().cancel_token(token);
    let r = e.check(&rules, &["S3"], &stop, |_, r| r);
    assert!(r.unwrap_err().contains("ice shedding check stopped"));
    // Within a calculation too.
    let short = Budget::new().time_limit(Duration::from_millis(60));
    let begun = Instant::now();
    let report = e.check(&rules, &["S1", "S2", "S3"], &short, |_, r| r.unwrap());
    assert!(left_out(&report.notes) > 0);
    assert!(begun.elapsed() < Duration::from_secs(60));
}

/// The same on one core as on many, to the last digit; and what is planned
/// is what is done.
#[test]
fn the_same_on_one_core_as_on_many() {
    let e = example();
    let rules = [rule("over time", 0.5)];
    let many = e.check(&rules, &["S3"], &Budget::new(), |ask, r| {
        let planned = planned(ask).unwrap();
        println!("{}", planned.words());
        assert_eq!((planned.sections, planned.calculations), (1, 3));
        assert!(planned.seconds[0] > 0.0 && planned.seconds[1] > planned.seconds[0]);
        let progress = Progress::default();
        assert!(progress.now().is_none());
        assert_eq!(check_told(ask, &progress, &Budget::new()), r);
        let now = progress.now().unwrap();
        assert_eq!((now.done, now.total, now.share), (3, 3, 1.0));
        assert_eq!(now.words(), "3 of 3 jumps over time");
        r.unwrap()
    });
    ohl_core::parallel::leave_free(10_000);
    let one = e.check(&rules, &["S3"], &Budget::new(), |_, r| r.unwrap());
    ohl_core::parallel::leave_free(0);
    assert_eq!(format!("{one:?}"), format!("{many:?}"));
}

/// The objects of a span that carry ice are calculated with it fallen and
/// with it left on them; a span without ice sheds none.
#[test]
fn what_sheds_in_each_calculation() {
    let e = example();
    let glaze = e.cases.iter().find(|c| c.name == "glaze ice").unwrap();
    let cable = e.library.get("acsr-drake-26-7").unwrap();
    let mut s = e
        .line
        .sections
        .iter()
        .find(|s| s.id == "S2")
        .unwrap()
        .clone();
    let of = |s: &Section| -> Vec<String> {
        patterns(s, cable, glaze, 4)
            .iter()
            .map(Shed::words)
            .collect()
    };
    s.span_points = vec![SpanPoint {
        label: "B".into(),
        span: 2,
        at: SpanPlace::at_fraction(0.5),
        object: Some(LineObject::body(50.0, Shape::Sphere { diameter: 0.6 })),
        ..Default::default()
    }];
    assert_eq!(
        of(&s)[4..],
        [
            "every span",
            "span 3 alone (the objects keep their ice)",
            "every span (the objects keep their ice)"
        ]
    );
    s.span_points.clear();
    s.ice_factors = vec![ohl_line::SpanWind {
        span: 0,
        factor: 0.0,
    }];
    assert_eq!(
        of(&s),
        [
            "span 2 alone",
            "span 3 alone",
            "span 4 alone",
            "spans 2, 3, 4"
        ]
    );
    // One span: that one, once.
    s.ice_factors.clear();
    assert_eq!(patterns(&s, cable, glaze, 1).len(), 1);
}

/// The rule in a rule file and back, with a damping of one's own.
#[test]
fn the_method_in_a_rule_file() {
    let text = "format = \"ohl-clearance-rules\"\nversion = 1\n[[ice_shedding_rule]]\n\
        name = \"a\"\nmethod = \"dynamic\"\ndistance = \"1 m\"\n[[ice_shedding_rule]]\n\
        name = \"b\"\nmethod = \"dynamic\"\nfactor = 1.5\ndistance = \"1 m\"\n\
        damping = { percent = 0.7, source = \"a test of ours\" }\n";
    let set = RuleSet::parse(text).unwrap();
    let [a, b] = &set.ice_shedding_rules[..] else {
        panic!("two")
    };
    assert_eq!((a.method, &a.damping), (Method::Dynamic, &None));
    assert_eq!(b.damping.as_ref().unwrap().source, "a test of ours");
    let out = set.to_toml();
    assert!(
        out.contains("method = \"dynamic\"") && out.contains("percent = 0.7,"),
        "{out}"
    );
    assert!(!a.to_toml().contains("factor"), "{out}");
    assert_eq!(
        RuleSet::parse(&out).unwrap().ice_shedding_rules,
        set.ice_shedding_rules
    );
}

/// Times in words.
#[test]
fn times_in_words() {
    assert_eq!(
        [0.2, 40.0, 100.0, 9000.0].map(time_words),
        ["1 s", "40 s", "2 min", "2.5 h"]
    );
}

/// How [`SECONDS`] was found; and what a damping does to the time.
#[test]
#[ignore = "how long each section takes beside what is expected"]
fn how_long_it_takes() {
    let e = example();
    for (id, share) in ["S1", "S2", "S3"]
        .into_iter()
        .flat_map(|id| [0.0, 0.005, 0.02].map(|share| (id, share)))
    {
        let mut rule = rule("t", 0.5);
        rule.damping = (share > 0.0).then(|| Damping {
            share,
            source: "invented".into(),
        });
        let mut all = 0.0;
        e.check(&[rule], &[id], &Budget::new(), |ask, _| {
            let mut n = Vec::new();
            let g = groups(ask, &mut n);
            for t in &tasks(ask, &g, &mut n) {
                for s in &t.shed {
                    let from = Instant::now();
                    let r = calculate(ask, t, s, &Budget::new());
                    let took = from.elapsed().as_secs_f64();
                    all += took;
                    println!(
                        "{id} {}, damping {share}: {took:.2} s, expected {:.2} to {:.2} {}",
                        s.words(),
                        t.seconds[0],
                        t.seconds[1],
                        r.map_or_else(
                            |e| why(&e),
                            |d| {
                                let p = &d.jump.proof;
                                let rise = |s: &ohl_ice_drop::SpanJump| s.rise;
                                let high = d.jump.spans.iter().map(rise).fold(0.0, f64::max);
                                format!(
                                    "{} bars, {} periods, late {:.3} {:.3}, {high:.2} m high",
                                    p.bars, p.periods, p.late, p.late_pull
                                )
                            }
                        )
                    );
                }
            }
        });
        println!("{id}, damping {share}: {all:.2} s in all");
    }
}

/// Both methods and both ways to shed.
fn each_way() -> [IceSheddingRule; 3] {
    let simplified = |shedding| IceSheddingRule {
        method: Method::Simplified,
        shedding,
        ..rule("simplified", 0.01)
    };
    [
        rule("over time", 0.01),
        simplified(Shedding::One),
        simplified(Shedding::All),
    ]
}

/// The notes of a check that say something was not checked.
fn open(report: &IceSheddingReport) -> Vec<&String> {
    let open = report.notes.iter().filter(|n| n.contains("NOT CHECKED"));
    open.collect()
}

/// The swing sideways is said once with the simplified method, whatever
/// its rules, and not with the other one, which follows it.
#[test]
fn the_swing_sideways_is_said_once() {
    let e = example();
    let said = |rules: &[IceSheddingRule]| {
        let r = e.check(rules, &["S3"], &Budget::new(), |_, r| r.unwrap());
        r.notes.iter().filter(|n| *n == SIDEWAYS_NOTE).count()
    };
    let [dynamic, one, all] = each_way();
    assert_eq!(said(&[one.clone(), all.clone()]), 1);
    assert_eq!(said(&[dynamic.clone(), one]), 1);
    assert_eq!(said(&[dynamic]), 0);
    assert!(crate::not_checked::is_warning(SIDEWAYS_NOTE));
    assert!(!SIDEWAYS_NOTE.contains("NOT CHECKED"));
}

/// A bare case that is not there: no jump calculated, not checked, said
/// once for all of the rule's cases.
#[test]
fn a_bare_case_that_is_not_there_is_not_checked() {
    let e = example();
    for rule in each_way() {
        let rule = IceSheddingRule {
            bare: Some("no such case".into()),
            cases: vec![],
            ..rule
        };
        let r = e.check(&[rule], &["S3"], &Budget::new(), |_, r| r.unwrap());
        assert!(r.rows.is_empty());
        let open = open(&r);
        assert!(
            open.len() == 1 && open[0].contains("no such case"),
            "{open:?}"
        );
    }
}

/// A section that was not solved is named: where it should jump, and where
/// it hangs beside one that does; with its reason where one is given.
#[test]
fn a_section_not_solved_is_named() {
    let mut e = example();
    e.missing = vec!["S2"];
    for rule in each_way() {
        // (S3 alone is checked: S2 leaves the same structure.)
        for keep in [&["S2"][..], &["S3"]] {
            let r = e.check(std::slice::from_ref(&rule), keep, &Budget::new(), |_, r| {
                r.unwrap()
            });
            let open = open(&r);
            assert!(!open.is_empty(), "{:?}", r.notes);
            assert!(
                open.iter().all(|n| n.contains("not solved: section S2.")),
                "{open:?}"
            );
        }
    }
    let rules = each_way();
    e.failed = solves(&rules, &e.cases, e.cases.len())
        .0
        .iter()
        .map(|(c, k)| Failed {
            label: crate::calculation::label(&c.name, *k),
            section: "S2".into(),
            why: "a reason".into(),
        })
        .collect();
    let r = e.check(&rules, &["S3"], &Budget::new(), |_, r| r.unwrap());
    let open = open(&r);
    assert_eq!(open.len(), 2, "{open:?}");
    assert!(
        open.iter()
            .all(|n| n.contains("section S2 not solved: a reason"))
    );
}

/// Nothing to measure is not checked; a section alone beside others that
/// are measured is named, no more.
#[test]
fn nothing_to_measure_is_not_checked() {
    let mut e = example();
    e.line.jumpers.clear();
    let s3 = e.line.sections.iter().position(|s| s.id == "S3").unwrap();
    // Its second span by itself, away from the others.
    e.line.sections[s3].points.remove(0);
    for rule in each_way() {
        let r = e.check(
            std::slice::from_ref(&rule),
            &["S1", "S2", "S3"],
            &Budget::new(),
            |_, r| r.unwrap(),
        );
        assert!(!r.rows.is_empty() && open(&r).is_empty(), "{:?}", open(&r));
        let alone: Vec<_> = r
            .notes
            .iter()
            .filter(|n| n.contains("nothing to measure"))
            .collect();
        assert!(
            alone.len() == 1 && alone[0].contains("for S3:"),
            "{alone:?}"
        );
        let r = e.check(
            std::slice::from_ref(&rule),
            &["S3"],
            &Budget::new(),
            |_, r| r.unwrap(),
        );
        assert!(r.rows.is_empty());
        assert!(open(&r).len() == 1 && open(&r)[0].contains("spans of S3 or"));
        // A wire no section has.
        let mut none = rule;
        none.targets.circuits = vec!["no such circuit".into()];
        let r = e.check(&[none], &["S3"], &Budget::new(), |_, r| r.unwrap());
        assert!(open(&r).len() == 1 && open(&r)[0].contains("none of the wires"));
    }
}

/// A section with no ice at all does not jump, and that is said.
#[test]
fn a_section_without_ice_is_named() {
    let mut e = example();
    let s3 = e.line.sections.iter_mut().find(|s| s.id == "S3").unwrap();
    s3.ice_factors = (0..2)
        .map(|span| ohl_line::SpanWind { span, factor: 0.0 })
        .collect();
    let r = e.check(
        &[rule("over time", 0.5)],
        &["S3"],
        &Budget::new(),
        |_, r| r.unwrap(),
    );
    assert!(r.rows.is_empty() && r.over_time.is_empty());
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("section S3: no ice on any")),
        "{:?}",
        r.notes
    );
}
