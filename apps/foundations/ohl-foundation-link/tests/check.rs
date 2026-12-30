// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A foundation judged by the example plugin
//! (`plugins/examples/foundation-check-example`: invented rules, not a
//! norm).

use std::path::Path;

use ohl_document::notes::{About, Category};
use ohl_foundation_calc::giving::{ON_GIVING, with_law};
use ohl_foundation_calc::{Input, calculate, hold, sections};
use ohl_foundation_link::check::{
    Checked, Norm, Outcome, code, lines, offered, parameters_file, report,
};
use ohl_foundation_link::check_report::{outcome, typed};
use ohl_foundation_link::open::{HERE, Lack, METHOD, NotJudged, Open, Point, open};
use ohl_foundation_link::stands::GIVES;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::Profiles;
use ohl_foundation_model::loads::{
    CaseLoads, FailedCase, Foot, FootLoad, LOADS_FILE_FORMAT, LOADS_FILE_VERSION, SupportLoads,
};
use ohl_foundation_model::parts::Parts;

mod example_plugin;
use example_plugin::{NAME, folder, judged_by};

fn example(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// Four feet 8 m apart; at the first a pull of 80 kN left over: 100 kN from
/// wires and wind less 20 kN of the structure's weight. The others press.
fn loads() -> SupportLoads {
    let up = |z: f64| FootLoad {
        force: [5e3, 0.0, z],
        moment: [0.0; 3],
    };
    let weight = FootLoad {
        force: [0.0, 0.0, -20e3],
        moment: [0.0; 3],
    };
    SupportLoads {
        format: LOADS_FILE_FORMAT.into(),
        version: LOADS_FILE_VERSION,
        software: "test".into(),
        structure: "T1".into(),
        feet: [
            ("a", 0.0, 0.0),
            ("b", 8.0, 0.0),
            ("c", 0.0, 8.0),
            ("d", 8.0, 8.0),
        ]
        .map(|(id, x, y)| Foot {
            id: id.into(),
            position: [x, y, 0.0],
            diameter: None,
            bending_stiffness: None,
        })
        .to_vec(),
        cases: vec![CaseLoads {
            stands: None,
            case: "wind".into(),
            solve: String::new(),
            clause: "E 6".into(),
            own_factor: None,
            feet: vec![up(80e3), up(-120e3), up(-120e3), up(-120e3)],
            of_weight: vec![weight; 4],
            incomplete: Vec::new(),
            notes: Vec::new(),
        }],
        failed: Vec::new(),
        notes: Vec::new(),
    }
}

struct Site {
    foundation: FoundationType,
    ground: GroundProfile,
}

impl Site {
    fn new(foundation: &str, ground: &str) -> Self {
        Self {
            foundation: FoundationType::parse(foundation).unwrap(),
            ground: GroundProfile::parse(ground).unwrap(),
        }
    }

    fn input<'a>(&'a self, loads: &'a SupportLoads) -> Input<'a> {
        Input {
            foundation: &self.foundation,
            ground: &self.ground,
            loads,
            rotation_limit: None,
            software: "test",
        }
    }

    fn check(&self, norm: &Norm, loads: &SupportLoads) -> Checked {
        judged_by(norm, &self.input(loads), None, None)
    }
}

/// Every method of the plugins beside is offered by name, and what is
/// offered is found; the first folder's parameter file is the one read.
#[test]
fn what_is_offered_is_found() {
    let Some(dir) = folder("offered") else { return };
    let other = dir.join("structure");
    std::fs::create_dir_all(other.join("Plugins")).unwrap();
    let folders = [other.as_path(), dir.as_path()];
    let (offered, _) = offered(&folders);
    let ours: Vec<_> = offered.iter().filter(|o| o.plugin == NAME).collect();
    assert!(ours.len() >= 3, "{ours:?}");
    for o in ours {
        assert!(code(&o.dir).unwrap().is_file());
        Norm::find_in(&o.asked, &folders).unwrap();
    }
    assert_eq!(parameters_file(NAME, &folders), None);
    let file = format!("Plugins/{NAME}.toml");
    for f in folders.iter().rev() {
        std::fs::write(f.join(&file), "").unwrap();
        assert_eq!(parameters_file(NAME, &folders), Some(f.join(&file)));
    }
}

fn apart(dir: &Path) -> Norm {
    Norm::find(&format!("{NAME}/example-apart"), dir).unwrap()
}

/// The ratio of a method at foot a of the first situation.
fn ratio(c: &Checked, id: &str) -> f64 {
    let r = c.situations[0].results.as_ref().unwrap();
    let m = r.feet[0].methods.iter().find(|m| m.id == id).unwrap();
    m.cases[0].ratio.unwrap()
}

/// With 1.23 on wires and wind and 1 on the weight the first foot is pulled
/// by 1.23 · 100 − 20 = 103 kN, and the ground has tan φ' / 1.17: the same
/// as those numbers written into the files by hand.
#[test]
fn the_factors_give_what_the_same_numbers_by_hand_give() {
    let Some(dir) = folder("factors") else { return };
    let site = Site::new(&example("pad-footing.ohlfo"), &example("gravel.ohlgr"));
    let loads = loads();
    let c = site.check(&apart(&dir), &loads);
    assert!(c.not_judged.is_empty(), "{:?}", c.not_judged);
    assert_eq!(c.situations.len(), 1, "a footing gets no rotation");
    let mut by_hand = loads.clone();
    let case = &mut by_hand.cases[0];
    case.feet[0].force = [1.23 * 5e3, 0.0, 103e3];
    for f in &mut case.feet[1..] {
        // −120 = −100 − 20.
        f.force = [1.23 * 5e3, 0.0, -143e3];
    }
    let less = |deg: f64| (deg.to_radians().tan() / 1.17).atan().to_degrees();
    let hand = Site::new(
        &example("pad-footing.ohlfo").replace("30 deg", &format!("{} deg", less(30.0))),
        &example("gravel.ohlgr").replace("33 deg", &format!("{} deg", less(33.0))),
    );
    let input = hand.input(&by_hand);
    let r = calculate(&input).unwrap();
    for id in ["uplift", "footing-sliding", "footing-tipping"] {
        let m = r.feet[0].methods.iter().find(|m| m.id == id).unwrap();
        let expected = m.cases[0].ratio.unwrap();
        assert!((ratio(&c, id) / expected - 1.0).abs() < 1e-9, "{id}");
    }
    // The verdict on foot a is that of the worst of them.
    let (m, k) = r.feet[0].governing.unwrap();
    let worst = r.feet[0].methods[m].cases[k].ratio.unwrap();
    let v = (c.verdicts.iter()).find(|v| v.place == "foot a").unwrap();
    assert!((v.usage.unwrap() / worst - 1.0).abs() < 1e-9);
    assert_eq!(v.kept, Some(worst <= 1.0));
    assert_eq!(v.case.as_deref(), Some("wind"));
    // The factors are said: the ground's, the fill's, and that they are on
    // reactions.
    let s = &c.situations[0];
    assert_eq!(s.changes.len(), 2, "{:?}", s.changes);
    assert_eq!((s.cases[0].factor, s.cases[0].weight_factor), (1.23, 1.0));
    assert!(s.notes.iter().any(|n| n.contains("in proportion")));
    // The calculation without factors is not touched.
    let plain = calculate(&site.input(&loads)).unwrap();
    assert!(plain.feet[0].methods[0].cases[0].ratio.unwrap() < ratio(&c, "uplift"));
}

/// On a slope the results the plugin judges have the push of the ground
/// uphill, with the factor on what is no weight; the loads sent to it do not,
/// and it is said.
#[test]
fn the_ground_uphill_is_judged_too_and_named() {
    let Some(dir) = folder("uphill") else { return };
    let falls = "slope = \"6 deg\"\nslope_direction = \"90 deg\"";
    let level = Site::new(&example("pad-footing.ohlfo"), &example("gravel.ohlgr"));
    let mut slope = Site::new(&example("pad-footing.ohlfo"), &example("gravel.ohlgr"));
    let given = GroundProfile::parse(&format!(
        "id = \"G\"\norigin = \"report\"\n{falls}\n[[layer]]\nname = \"a\"\n"
    ))
    .unwrap();
    (slope.ground.slope, slope.ground.slope_direction) = (given.slope, given.slope_direction);
    let loads = loads();
    let said = |c: &Checked| c.not_safe.iter().any(|n| n.contains("the ground uphill"));
    let (on_level, on_slope) = (
        level.check(&apart(&dir), &loads),
        slope.check(&apart(&dir), &loads),
    );
    assert!(said(&on_slope) && !said(&on_level));
    let s = &on_slope.situations[0];
    assert!(
        s.notes
            .iter()
            .any(|n| n.contains("larger of the load case's"))
    );
    let r = s.results.as_ref().unwrap();
    // The other three are pushed downhill by the structure too: 1.23 · both.
    let demand = r.feet[1]
        .methods
        .iter()
        .find(|m| m.id == "footing-sliding")
        .unwrap()
        .cases[0]
        .demand;
    let both = 1.23 * (5e3 + r.from_uphill[1].force);
    assert!((demand.horizontal / both - 1.0).abs() < 1e-9);
    // (A gentler friction angle, the ground's divided: it presses more.)
    let plain = calculate(&slope.input(&loads)).unwrap();
    assert!(plain.from_uphill[1].force < r.from_uphill[1].force);
}

/// A plugin asks for the weight apart and the file does not have it: said,
/// not taken as one factor; a rule without a calculation is still judged.
#[test]
fn the_split_asked_for_and_not_there_is_no_pass() {
    let Some(dir) = folder("split") else { return };
    let site = Site::new(&example("pad-footing.ohlfo"), &example("gravel.ohlgr"));
    let mut loads = loads();
    loads.cases[0].of_weight.clear();
    let c = site.check(&apart(&dir), &loads);
    assert_eq!(c.outcome, Outcome::NotJudged);
    assert!(c.situations[0].results.is_none());
    let said = lines(&c).join("\n");
    assert!(
        said.contains("own weight") && said.contains("do not say") && said.contains("of_weight"),
        "{said}"
    );
    assert_eq!(c.verdicts.len(), 1, "the depth: {:?}", c.verdicts);
    assert_eq!(c.verdicts[0].kept, Some(true));
    // One factor on everything needs no split: 1.23 · 80 kN.
    let whole = Norm::find(&format!("{NAME}/example-whole"), &dir).unwrap();
    let c = site.check(&whole, &loads);
    assert!(c.not_judged.is_empty(), "{:?}", c.not_judged);
    let pull = &c.situations[0].results.as_ref().unwrap().feet[0].methods[0];
    assert!((pull.cases[0].demand.vertical + 1.23 * 80e3).abs() < 1e-6);
}

/// Whatever is open is listed, and the outcome is then no pass.
#[test]
fn what_is_open_is_never_a_pass() {
    let Some(dir) = folder("open") else { return };
    let norm = apart(&dir);
    // (A pad large enough for every rule.)
    let pad = example("pad-footing.ohlfo").replace("2.8 m", "5 m");
    let site = Site::new(&pad, &example("gravel.ohlgr"));
    let mut good = loads();
    for f in &mut good.cases[0].feet {
        f.force = [0.0, 0.0, -120e3];
    }
    let c = site.check(&norm, &good);
    assert_eq!(c.outcome, Outcome::Kept, "{:#?}", lines(&c));
    assert!(c.not_safe[0].starts_with("NOT ON THE SAFE SIDE: EXAMPLE RULES"));
    assert_eq!(outcome(&c), "KEPT, every clause judged");
    // The same with its steel given is no worse by a code that does not look
    // at it, and says what it is not.
    let more = example("pad-with-stub.ohlfo").replace("2.8 m", "5 m");
    let whole = Norm::find(&format!("{NAME}/example-whole"), &dir).unwrap();
    let c = Site::new(&more, &example("gravel.ohlgr")).check(&whole, &good);
    assert_eq!(c.outcome, Outcome::Kept, "{:#?}", lines(&c));
    let said = "KEPT for the ground, every clause judged; not judged by this code: the leg's \
                hold in the concrete, the bars of the chimney, the bars of the pad";
    assert_eq!(outcome(&c), said);
    assert!(lines(&c)[0].ends_with(said), "{}", lines(&c)[0]);
    // The case the rules ask for is not there.
    let mut l = good.clone();
    l.cases[0].clause.clear();
    let c = site.check(&norm, &l);
    assert_eq!(c.outcome, Outcome::NotJudged);
    assert!(
        c.not_judged[0].contains("asked for and not there"),
        "{:?}",
        c.not_judged
    );
    // One the structure has no result for.
    let mut l = good.clone();
    l.failed.push(FailedCase {
        case: "ice".into(),
        why: "did not solve".into(),
    });
    let c = site.check(&norm, &l);
    assert_eq!(c.outcome, Outcome::NotJudged);
    assert!(c.not_judged[0].contains("\"ice\""), "{:?}", c.not_judged);
    // One with loads missing.
    let mut l = good.clone();
    l.cases[0].incomplete.push("the wind has no value".into());
    let c = site.check(&norm, &l);
    assert_eq!(c.outcome, Outcome::NotJudged);
    let v = (c.verdicts.iter()).find(|v| v.place == "foot a").unwrap();
    assert!(v.kept.is_none() && v.words.contains("the wind has no value"));
    // A ground value the calculation needs is missing.
    let bare = example("gravel.ohlgr").replace("friction_angle = \"33 deg\"\n", "");
    let c = Site::new(&pad, &bare).check(&norm, &good);
    assert_eq!(c.outcome, Outcome::NotJudged, "{:#?}", lines(&c));
    // The pull is judged; the ground under the pad stays open, said once.
    let open = |n: &&NotJudged| n.contains("Ground under the pad") && n.contains("friction angle");
    assert_eq!(
        c.not_judged.iter().filter(open).count(),
        1,
        "{:?}",
        c.not_judged
    );
}

/// What the giving of tied feet and of a slab leaves out depends on this
/// foundation and its ground: said as such, none of it lost, with what makes
/// it less.
#[test]
fn what_giving_feet_leave_out_is_of_this_foundation() {
    let ground = example("gravel.ohlgr");
    let tied = Site::new(&example("pad-with-tie-beams.ohlfo"), &ground);
    let slab = example("pad-footing.ohlfo")
        .replace("[footing", "[slab")
        .replace("2.8 m", "12 m");
    let slab = Site::new(&slab, &ground);
    let of = |site: &Site| {
        let mut l = loads();
        for f in &mut l.cases[0].feet {
            f.force = [0.0, 0.0, -120e3];
        }
        let taken = with_law(&site.foundation, &site.ground, &l.feet, |law| law.taken()).unwrap();
        l.notes = (std::iter::once(GIVES).chain(taken))
            .map(str::to_owned)
            .collect();
        l.cases[0].solve = ON_GIVING.into();
        let r = calculate(&site.input(&l)).unwrap();
        let marked: Vec<&String> = (l.notes.iter().chain(&r.not_calculated))
            .filter(|n| n.contains("NOT ON THE SAFE SIDE"))
            .collect();
        let o = open(Some(&r), &l, None);
        for n in marked {
            let once = o.here.iter().filter(|p| p.text == *n).count();
            assert_eq!(once, 1, "{n}\n{:#?}", o.here);
        }
        o
    };
    let says = |o: &Open, words: &str| {
        let all: Vec<&str> = (o.here.iter().map(|p| &*p.text))
            .filter(|t| t.contains(words))
            .collect();
        assert_eq!(all.len(), 1, "{words}: {all:?}");
        all[0].to_owned()
    };
    let margin = says(&of(&tied), "of that force more on every foot");
    assert!(margin.contains("`stiffness_upper`) close to the lowest makes it small"));
    let o = of(&slab);
    says(&o, "how the slab bends is not calculated");
    says(&o, "that the slab bends, and that the ground is softer");
    assert!(!o.here.iter().any(|p| p.text.contains("not given back")));
}

/// What several parts leave out alike is one note, with every part named, and
/// nothing of what they said is lost: a frame of wide beams with its bars, the
/// foundation with the most of them.
#[test]
fn a_frame_with_bars_says_each_thing_it_leaves_out_once() {
    let site = Site::new(
        &example("closed-frame-with-bars.ohlfo"),
        &example("gravel.ohlgr"),
    );
    let mut l = loads();
    for f in &mut l.cases[0].feet {
        f.force = [20e3, 5e3, -400e3];
    }
    let input = site.input(&l);
    let of = |input: &Input| {
        let mut r = calculate(input).unwrap();
        hold::add(&mut r, input, &Profiles::default());
        sections::add(&mut r, input, &Profiles::default());
        r
    };
    let r = of(&input);
    let o = open(Some(&r), &l, None);
    let all: Vec<&Point> = o.here.iter().chain(&o.method).collect();
    for (once, too, parts) in [
        // Weight that helps: of a single foot and of the whole structure.
        ("already off the pull", "asks for where it helps", 2),
        ("feet that do not move", "gets more from its own weight", 0),
        (
            "do not know of each other",
            "depth and the ground beside",
            1,
        ),
        (
            "the stiffness is one number",
            "creeps under a lasting load",
            1,
        ),
        ("mean over the length", "splits along the bars", 4),
        ("uprights that end in the pad", "the pad's own bars", 2),
        ("compared with nothing", "the frame's beams' too", 0),
    ] {
        let of: Vec<&&Point> = all.iter().filter(|p| p.text.contains(once)).collect();
        assert_eq!(of.len(), 1, "{once}: {of:#?}");
        assert!(of[0].text.contains(too), "{too}: {}", of[0].text);
        assert_eq!(of[0].methods.len(), parts, "{once}: {:?}", of[0].methods);
    }
    assert!(o.method.len() <= 28, "{}", o.method.len());
    // On feet that give, their movements are in the structure's calculation:
    // not said that they are left out.
    l.cases[0].solve = ON_GIVING.into();
    let r = of(&site.input(&l));
    let o = open(Some(&r), &l, None);
    let moves = |p: &Point| p.text.contains("gets more from its own weight");
    assert!(!o.here.iter().chain(&o.method).any(moves));
}

/// Values of the library that are invented, typical or assumed: said once with
/// what is not on the safe side here, so in the panel, the table of a line and
/// the report; those of a data sheet are not.
#[test]
fn an_entry_nobody_has_confirmed_is_said() {
    let library = example("FoundationParts/example-parts.ohlfparts");
    let ground = example("gravel.ohlgr");
    for (origin, says) in [
        ("example", Some("FOR NO REAL FOUNDATION")),
        ("typical", Some("typical value, to be confirmed")),
        ("assumed", Some("assumed, to be confirmed")),
        ("maker", None),
    ] {
        let of = library.replace("origin = \"example\"", &format!("origin = \"{origin}\""));
        let parts = Parts::of_files([("a.ohlfparts", of.as_str())]);
        let text = example("pad-on-named-micropiles.ohlfo");
        let site = Site {
            foundation: FoundationType::parse_with(&text, &parts).unwrap(),
            ground: GroundProfile::parse(&ground).unwrap(),
        };
        let l = loads();
        let r = calculate(&site.input(&l)).unwrap();
        let o = open(Some(&r), &l, None);
        let all: Vec<&str> = (o.here.iter().map(|p| &*p.text))
            .filter(|t| t.contains("of the library"))
            .collect();
        assert_eq!(all.len(), usize::from(says.is_some()), "{origin}: {all:?}");
        if let Some(says) = says {
            let entry = "micropile example-pile-180";
            assert!(all[0].contains(says) && all[0].contains(entry), "{all:?}");
        }
    }
}

/// Each different thing is said once, with the feet and the load cases it
/// touches; what keeps it from passing apart from what is only not on the safe
/// side, and that of this foundation apart from what its methods always leave
/// out.
#[test]
fn what_is_open_is_gathered() {
    let Some(dir) = folder("gathered") else {
        return;
    };
    let norm = apart(&dir);
    let pad = example("pad-footing.ohlfo").replace("2.8 m", "5 m");
    let ground = example("gravel.ohlgr");
    let site = Site::new(&pad, &ground);
    let mut good = loads();
    for f in &mut good.cases[0].feet {
        f.force = [0.0, 0.0, -120e3];
    }
    let of = |site: &Site, l: &SupportLoads| {
        let c = site.check(&norm, l);
        let r = calculate(&site.input(l)).unwrap();
        (open(Some(&r), l, Some(&c)), c)
    };
    // Kept: nothing to settle, and what is not on the safe side is said.
    let (o, c) = of(&site, &good);
    assert_eq!(c.outcome, Outcome::Kept);
    assert_eq!(o.gaps, []);
    assert!(o.here.iter().any(|p| p.text.contains("EXAMPLE RULES")));
    assert!(!o.method.is_empty());
    let titles: Vec<&str> = o.lists(true).iter().map(|l| l.0).collect();
    assert_eq!(titles, [HERE, METHOD]);
    let page = |l: &SupportLoads, c: &Checked| {
        let r = calculate(&site.input(l)).unwrap();
        report(&site.input(l), &r, std::slice::from_ref(c), "2026-12-24").html()
    };
    assert!(page(&good, &c).contains("Nothing is left to settle"));
    // What the structure leaves out of its loads: apart, though the results and
    // the check's own say it again.
    let bars = "NOT ON THE SAFE SIDE: 2 bars have no section";
    let miss = "NOT ON THE SAFE SIDE: the forces miss 1.5 kN of the loads";
    let mut l = good.clone();
    l.notes.push(bars.to_owned());
    l.cases[0].notes.push(miss.to_owned());
    let (with, c) = of(&site, &l);
    let of_it: Vec<&str> = with.structure.iter().map(|p| &*p.text).collect();
    assert_eq!(of_it, [bars, miss]);
    assert_eq!((&with.here, &with.method), (&o.here, &o.method));
    let html = page(&l, &c);
    let loads = Category::NotSafe(About::LoadsGiven);
    let told = with.told().into_iter().filter(|(c, _)| *c == loads);
    assert_eq!(
        told.map(|(_, p)| &*p.text).collect::<Vec<_>>(),
        [bars, miss]
    );
    let n = with.told().len() - with.gaps.len();
    assert!(html.contains(&format!(">Not on the safe side ({n})</p>")));
    assert!(html.contains(bars) && html.contains(miss));
    // What the methods always leave out is the same for another pad and other
    // loads; on a slope more is said of this one.
    let other = Site::new(&pad.replace("5 m", "4 m"), &ground);
    let mut less = good.clone();
    less.cases[0].feet[0].force[2] = -90e3;
    assert_eq!(of(&other, &less).0.method, o.method);
    let slope = ground.replace(
        "slope = \"0 deg\"",
        "slope = \"20 deg\"\nslope_direction = \"90 deg\"",
    );
    let steep = of(&Site::new(&pad, &slope), &good).0;
    assert!(steep.here.len() > o.here.len(), "{:#?}", steep.here);

    // Two load cases without a result for the same reason, a third one for
    // another, and one with loads missing at every foot.
    let mut l = good.clone();
    for (case, why) in [
        ("ice 1", "did not solve"),
        ("ice 2", "did not solve"),
        ("cold", "no wire"),
    ] {
        l.failed.push(FailedCase {
            case: case.into(),
            why: why.into(),
        });
    }
    let mut more = l.cases[0].clone();
    more.case = "wind across".into();
    l.cases.push(more);
    for c in &mut l.cases {
        for i in ["member 1", "member 2", "point A"] {
            let of = if i == "point A" { "A" } else { "leg" };
            c.incomplete.push(format!("{i}: no value: {of}"));
        }
        c.incomplete.push("NOT ALL CHECKED: 3 rows".into());
    }
    let (mut o, c) = of(&site, &l);
    assert_eq!(c.outcome, Outcome::NotJudged);
    let find = |what: &str| {
        let all: Vec<_> = o.gaps.iter().filter(|p| p.text.contains(what)).collect();
        assert_eq!(all.len(), 1, "{what}: {:#?}", o.gaps);
        all[0].clone()
    };
    let solve = find("did not solve");
    assert_eq!(solve.lack, Some(Lack::Unsolved));
    assert_eq!(solve.cases, ["ice 1", "ice 2"].map(String::from).into());
    assert_eq!(find("no wire").cases.len(), 1);
    // The loads first, said once for all members and load cases, and not again
    // as not on the safe side by every method.
    let loads = find("loads are missing");
    assert_eq!((loads.cases.len(), &loads), (2, &o.gaps[0]));
    assert!(
        o.line(&loads, true)
            .contains("no value: leg; no value: A (member 1, member 2, point A) [both load cases]"),
        "{}",
        o.line(&loads, true)
    );
    assert!(
        o.line(&loads, false)
            .contains("; and 1 more like it (member 1, ")
    );
    assert!(o.here.iter().all(|p| !p.text.contains("not complete")));
    let said = o.to_settle(&solve, true);
    assert!(
        said.contains("[both load cases]") && said.contains("What to do: look at this"),
        "{said}"
    );
    // The clause it leaves open comes behind, for all four feet once.
    let lacks: Vec<_> = o.gaps.iter().map(|p| p.lack.unwrap()).collect();
    assert_eq!(
        lacks[..3],
        [Lack::Incomplete, Lack::Unsolved, Lack::Unsolved]
    );
    assert!(lacks.contains(&Lack::Clause), "{:#?}", o.gaps);
    assert!(
        o.gaps
            .iter()
            .any(|p| p.feet.len() == 4 && o.at(p, false).starts_with("all 4 feet"))
    );
    assert!(o.gaps.len() < c.not_judged.len() + c.verdicts.len());
    // The files have every single one, in full.
    let file = serde_json::to_value(&c).unwrap();
    let single = file["not_judged"].as_array().unwrap();
    assert_eq!(single.len(), c.not_judged.len());
    assert!(
        single
            .iter()
            .any(|n| n.as_str().unwrap().contains("load case \"ice 1\""))
    );
    let html = page(&l, &c);
    assert!(html.contains(">Not checked (") && !html.contains("Nothing is left to settle"));
    // A ground nobody confirmed is one more, behind the others.
    let n = o.gaps.len();
    o.unconfirmed("gravel");
    assert_eq!(o.gaps.len(), n + 1);
    assert_eq!(o.gaps[n].lack, Some(Lack::Unconfirmed));
}

/// A plugin written before there were frames finds a footing it knows and
/// every rule of its own kept. The beams are listed like every other part it
/// does not judge, with what the footings' shares rest on; the ground below
/// them, if they lie on it, is ground nobody judged: no pass.
#[test]
fn a_plugin_that_does_not_know_frames_says_so() {
    let Some(dir) = folder("frame") else { return };
    let mut good = loads();
    for f in &mut good.cases[0].feet {
        f.force = [0.0, 0.0, -120e3];
    }
    let pad = example("pad-with-tie-beams.ohlfo").replace("2.4 m", "5 m");
    let ground = example("gravel.ohlgr");
    let on_ground = pad.replace("on_ground = false", "on_ground = true");
    for (pad, open) in [(&pad, 0), (&on_ground, 1)] {
        let c = Site::new(pad, &ground).check(&apart(&dir), &good);
        assert!(
            c.verdicts.iter().all(|v| v.kept == Some(true)),
            "{:#?}",
            lines(&c)
        );
        assert_eq!(c.not_judged.len(), open, "{:?}", c.not_judged);
        assert!(
            c.not_judged
                .iter()
                .all(|n| n.contains("under the frame's beams"))
        );
        let ground_only = "KEPT for the ground, every clause judged";
        let came_to = ["NOT JUDGED: something is open, no pass", ground_only];
        let came_to = came_to[usize::from(open == 0)];
        let said = format!("{came_to}; not judged by this code: the beams between the footings");
        assert_eq!(outcome(&c), said);
        assert!(
            c.not_safe
                .iter()
                .any(|n| n.contains("shares of the loads are only right")),
            "{:?}",
            c.not_safe
        );
    }
    // Feet tied two by two, as wide as their beam: that it does not know them
    // is said too.
    let pairs = (example("paired-feet.ohlfo").replace("2.6 m", "5 m")).replace("3.5 m", "2 m");
    let c = Site::new(&pairs, &ground).check(&apart(&dir), &good);
    assert_eq!(c.outcome, Outcome::NotJudged);
    let of = |what: &str| c.not_judged.iter().filter(|n| n.contains(what)).count();
    assert_eq!(
        [of("under the frame's beams"), of("two by two")],
        [1, 1],
        "{:?}",
        c.not_judged
    );
    // A slab is a kind of its own, which it does not take.
    let slab = example("pad-footing.ohlfo")
        .replace("[footing]", "[slab]")
        .replace("[footing.fill]", "[slab.fill]")
        .replace("2.8 m", "10 m");
    let c = Site::new(&slab, &ground).check(&apart(&dir), &good);
    assert_eq!(c.outcome, Outcome::NotJudged);
    assert!(c.not_judged[0].contains("(slab)"), "{:?}", c.not_judged);
}

/// A footing of a frame that holds all it can stands at a ratio of 1 however
/// large the pull: a rule that is content with 1 is no pass.
#[test]
fn a_footing_of_a_frame_at_its_resistance_is_no_pass() {
    let Some(dir) = folder("most") else { return };
    let site = Site::new(
        &example("pad-with-tie-beams.ohlfo"),
        &example("gravel.ohlgr"),
    );
    let at = |up: f64| {
        let mut l = loads();
        l.cases[0].feet[0].force = [0.0, 0.0, up];
        l.cases[0].feet[2].force = [0.0, 0.0, -400e3];
        let c = site.check(&apart(&dir), &l);
        let said = (c.not_judged.iter()).any(|n| n.contains("foot a, \"wind\": the footing holds"));
        (ratio(&c, "uplift"), said, c.outcome)
    };
    let (r, said, _) = at(80e3);
    assert!(r < 0.9 && !said, "{r}");
    let (r, said, outcome) = at(550e3);
    assert!((r - 1.0).abs() < 1e-3 && said, "{r}");
    assert_ne!(outcome, Outcome::Kept);
}

/// A block: failure and rotation, two situations; and the report.
#[test]
fn a_block_is_judged_on_failure_and_rotation() {
    let Some(dir) = folder("block") else { return };
    let site = Site::new(&example("block.ohlfo"), &example("gravel.ohlgr"));
    let mut l = loads();
    l.feet.truncate(1);
    l.cases[0].feet = vec![FootLoad {
        force: [30e3, 0.0, -40e3],
        moment: [0.0, 400e3, 0.0],
    }];
    l.cases[0].of_weight.truncate(1);
    let input = site.input(&l);
    let results = calculate(&input).unwrap();
    let c = judged_by(&apart(&dir), &input, None, None);
    assert_eq!(c.outcome, Outcome::NotKept, "{:#?}", lines(&c));
    assert_eq!(c.situations[1].rotation_limit, Some(0.007));
    let rotation = c.verdicts.iter().find(|v| v.clause == "E 4").unwrap();
    assert_eq!(rotation.situation.as_deref(), Some("rotation"));
    // The factors of the one are not in the other.
    assert!(c.situations[1].changes.is_empty() && c.situations[1].notes.is_empty());
    let html = report(&input, &results, std::slice::from_ref(&c), "2026-12-22").html();
    for text in [
        "Check by Example rules, the structure&#39;s weight apart",
        "NOT KEPT",
        "EXAMPLE RULES, invented",
        "Situation: failure of the ground",
        "E 2 (invented)",
        "no verdict",
    ] {
        let plain = text.replace("&#39;", "'");
        assert!(html.contains(text) || html.contains(&plain), "{text}");
    }
    assert!(!html.contains("no norm plugin"));
    let none = report(&input, &results, &[], "2026-12-22").html();
    assert!(none.contains("no norm plugin"));
}

/// A pole that holds by Broms' formula and by nothing that is in
/// equilibrium, the example's set too shallow: the plugin's failure methods have it, so it is not kept.
#[test]
fn a_pole_without_equilibrium_is_no_pass() {
    let Some(dir) = folder("pole") else { return };
    let site = Site::new(
        &example("pole-in-ground.ohlfo").replace("3.4 m", "2.4 m"),
        &example("gravel.ohlgr"),
    );
    let mut l = loads();
    l.feet.truncate(1);
    l.feet[0].diameter = Some(0.43);
    l.cases[0].feet = vec![FootLoad {
        force: [0.0, 0.0, -20e3],
        moment: [0.0, 130e3, 0.0],
    }];
    l.cases[0].of_weight.truncate(1);
    let c = site.check(&apart(&dir), &l);
    let r = c.situations[0].results.as_ref().unwrap();
    let of = |id: &str| {
        let m = r.feet[0].methods.iter().find(|m| m.id == id).unwrap();
        m.cases[0].ratio.unwrap()
    };
    assert!(of("broms-sand") < 1.0 && of("equilibrium") > 1.0);
    assert_eq!(c.outcome, Outcome::NotKept, "{:#?}", lines(&c));
    let v = c.verdicts.iter().find(|v| v.clause == "E 3").unwrap();
    assert!(v.words.contains("in equilibrium"), "{}", v.words);
}

#[test]
fn a_norm_that_is_not_there_is_named() {
    let Some(dir) = folder("names") else { return };
    let e = |asked: &str| Norm::find(asked, &dir).err().unwrap();
    assert!(e("nothing").contains("\"nothing\" is not installed (looked in: "));
    assert!(e(NAME).contains("several methods"), "{}", e(NAME));
    let other = format!("{NAME}/other");
    assert!(e(&other).contains(
        "no method \"other\" (it gives: example-apart, example-whole, \
                                example-back-on, example-concrete)"
    ));
}

/// The marks of Markdown in the calculator's notes are not printed; those
/// somebody typed into a file stay, in a table and in the middle of a note.
#[test]
fn a_page_has_the_marks_somebody_typed_and_no_others() {
    let ground = example("clay.ohlgr").replace("Stiff clay", "Stiff `slope` *Old* clay");
    let site = Site::new(&example("pad-footing.ohlfo"), &ground);
    let loads = loads();
    let input = site.input(&loads);
    let results = calculate(&input).unwrap();
    let mut doc = report(&input, &results, &[], "2026-12-27");
    let before = doc.html();
    let own = "Stiff `slope` *Old* clay";
    assert!(before.matches('`').count() > 2 * before.matches(own).count());
    doc.take_marks_out(|| typed(&input, None, []));
    let html = doc.html();
    assert!(html.contains(own));
    assert_eq!(html.matches(own).count(), before.matches(own).count());
    assert_eq!(html.matches('`').count(), 2 * html.matches(own).count());
}
