// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The check takes its conditions from the joints (stage 4.1 and 4.2 of
//! the joint details, 2026-11-02): each end's eccentricity and restraint
//! given, the member's, worked out or assumed; the connection's capacity
//! at each end, the weaker governing; a library bolt's strengths; a tower
//! without connections checked as before. Values by hand.
//!
//! Moved from the core's tests (`ohl_structures_fe::member_ends_tests`)
//! when ASCE 10-97 moved into its bundled plugin (2026-11-18): the
//! capacities are now the plugin's (`asce10`, asked without a load case
//! as Member details asks), the same values and words.

use ohl_sections::SectionLibrary;
use ohl_structures::bolts::BoltLibrary;

use ohl_structures_fe::design::Ends;
use ohl_structures_fe::member_ends::{Source, end_conditions};
use ohl_structures_fe::model::Model;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// ASCE 10-97's effective slenderness (curves 1–6), by hand for the
/// expected values.
fn effective_slenderness(l_r: f64, eccentricity: Ends, restraint: Ends) -> f64 {
    if l_r <= 120.0 {
        match eccentricity {
            Ends::None => l_r,
            Ends::OneEnd => 30.0 + 0.75 * l_r,
            Ends::BothEnds => 60.0 + 0.5 * l_r,
        }
    } else {
        match restraint {
            Ends::None => l_r,
            Ends::OneEnd => 28.6 + 0.762 * l_r,
            Ends::BothEnds => 46.2 + 0.615 * l_r,
        }
    }
}

/// A member's capacities as the core's ASCE 10-97 code gave them (the
/// record `asce10::Capacity` before 2026-11-18), from the plugin's: its
/// notes are the assumptions of both (compression and tension, each once),
/// its `joints: …` and `limit: …` notes apart.
#[derive(Debug, Clone, PartialEq)]
struct Capacity {
    compression: Option<(f64, String)>,
    tension: Option<(f64, String)>,
    kl_r: Option<f64>,
    compression_assumed: Vec<String>,
    tension_assumed: Vec<String>,
    limit: Option<String>,
    joints: Vec<String>,
}

/// Member `idx`'s capacities by ASCE 10-97, the bundled plugin `asce10`
/// (the model's default method), asked without a load case.
fn capacity(m: &Model, idx: usize) -> Capacity {
    let model = ohl_member_check::find(m.clone(), None).expect("the bundled plugin asce10");
    let id = &model.members[idx].id;
    let given = ohl_member_check::capacities(&model).expect("checked");
    let g = given.iter().find(|g| &g.id == id).expect("a result");
    let by = |name: &str| {
        g.capacities
            .iter()
            .find(|c| c.0 == name)
            .map(|c| (c.1, c.2.clone()))
    };
    let mut assumed = Vec::new();
    let mut joints = Vec::new();
    let mut limit = None;
    for n in &g.notes {
        if let Some(j) = n.strip_prefix("joints: ") {
            joints.push(j.to_owned());
        } else if let Some(l) = n.strip_prefix("limit: ") {
            limit = Some(l.to_owned());
        } else {
            assumed.push(n.clone());
        }
    }
    Capacity {
        compression: by("compression"),
        tension: by("tension"),
        kl_r: by("slenderness").map(|c| c.0),
        compression_assumed: assumed.clone(),
        tension_assumed: assumed,
        limit,
        joints,
    }
}

/// A leg in two members (sections "L", 20 cm²) N1–N2–N3 and a diagonal
/// D1 (section "D", 10 cm², 6 mm) from N4 to N2: 5 m long, r_v 1.414 cm,
/// L/r 353.6 (above 120: the restraint curves). Steel f_y 355, f_u 510
/// MPa. D1's own design data: two bolts of 16 mm, 60 kN per plane, a
/// hole of 17.5 mm, one per section, the long leg bolted, 6 mm thick.
const TOWER: &str = r#"
[[material]]
id = "steel"
elasticity = "210 GPa"
yield = "355 MPa"
ultimate = "510 MPa"

[[section]]
id = "L"
material = "steel"
area = "20 cm2"
iy = "200 cm4"
iz = "200 cm4"
i_min = "80 cm4"

[[section]]
id = "D"
material = "steel"
area = "10 cm2"
iy = "50 cm4"
iz = "50 cm4"
i_min = "20 cm4"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "0 m", "4 m"]

[[node]]
id = "N3"
point = ["0 m", "0 m", "8 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["3 m", "0 m", "0 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "L"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "L"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "D"
[member.design]
class = "bracing"
length_ratios = [1, 1, 1]
thickness = "6 mm"
connected_leg = "long"
bolts = { diameter = "16 mm", hole = "17.5 mm", count = 2, shear_capacity = "60 kN", holes = 1 }
"#;

/// D1's L/r: 5 m over r_v = √(20 cm⁴ / 10 cm²).
fn l_r() -> f64 {
    5.0 / (20e-8f64 / 10e-4).sqrt()
}

fn model(extra: &str, bolts: &BoltLibrary) -> Model {
    Model::from_structure_type_with_joint_details(
        &format!("{TOWER}{extra}"),
        &SectionLibrary::default(),
        bolts,
        None,
    )
    .unwrap()
}

const D1: usize = 2;

/// Euler's column capacity of D1 at `kl_r`, N (KL/r above C_c), with the
/// standard's own E, 200 GPa (since 2026-12-24; the steel's 210 before).
fn column(kl_r: f64) -> f64 {
    std::f64::consts::PI.powi(2) * 200e9 / (kl_r * kl_r) * 10e-4
}

/// Two bolts into the leg at N2 only (its stiffness I/L five times D1's,
/// the only member it holds there; ASCE 10-97 C3.7.4 (b)): restrained
/// there, worked out; the end at N4 (no connection) not restrained,
/// assumed; eccentric at both (one leg bolted at N2, worked out; N4
/// assumed). KL/r by curve 5 (one end restrained): 28.6 + 0.762 L/r.
#[test]
fn a_connection_at_one_end_only() {
    let m = model(
        "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nbolts = { count = 2, diameter = \"16 mm\" }\n",
        &BoltLibrary::default(),
    );
    let e = end_conditions(&m, D1);
    assert_eq!(e.connected, [false, true]);
    assert_eq!(e.restrained[1].value, Some(true));
    assert_eq!(e.restrained[1].source, Source::WorkedOut);
    assert_eq!(
        e.restrained[1].why.as_deref(),
        Some("2 bolts onto L2 (I/L 5.00 of those it holds)")
    );
    assert_eq!(e.restrained[0].source, Source::Assumed);
    assert_eq!(e.restrained[0].value, Some(false));
    assert_eq!(e.eccentric[1].source, Source::WorkedOut);
    assert_eq!(e.eccentric[0].source, Source::Assumed);
    assert_eq!(
        (e.eccentricity, e.restraint),
        (Ends::BothEnds, Ends::OneEnd)
    );
    let c = capacity(&m, D1);
    let kl_r = 28.6 + 0.762 * l_r();
    assert!((c.kl_r.unwrap() - kl_r).abs() < 1e-9, "{c:?}");
    assert!((c.compression.as_ref().unwrap().0 - column(kl_r)).abs() < 1e-6);
    // Said: what came from the joints, what was assumed (one end each).
    assert!(
        c.compression_assumed
            .contains(&"eccentric at N4".to_owned())
    );
    assert!(
        c.compression_assumed
            .contains(&"not restrained at N4".to_owned())
    );
    assert!(
        c.joints.iter().any(|j| j.starts_with(
            "N2 eccentric (worked out: one leg bolted), restrained (worked out: 2 bolts onto L2 (I/L 5.00 of those it holds))"
        )),
        "{:?}",
        c.joints
    );
    assert!(
        c.joints
            .iter()
            .any(|j| j.contains("N4") && j.contains("no connection given"))
    );
    // Without the connection: no restraint (assumed, both ends), L/r.
    let m = model("", &BoltLibrary::default());
    let c = capacity(&m, D1);
    assert!((c.kl_r.unwrap() - l_r()).abs() < 1e-9);
    assert!(
        c.compression_assumed
            .contains(&"no end restraint".to_owned())
    );
    assert!(c.joints.is_empty());
}

/// Given values win, then the member's flags; the member's "one end"
/// is the end the other end's given value leaves.
#[test]
fn given_then_the_members_then_worked_out() {
    let at_n2 = "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nbolts = { count = 2, diameter = \"16 mm\" }\n";
    let m = model(
        &format!("{at_n2}eccentric = false\nrestrained = false\n"),
        &BoltLibrary::default(),
    );
    let e = end_conditions(&m, D1);
    assert_eq!(e.eccentric[1].source, Source::Given);
    assert_eq!((e.eccentricity, e.restraint), (Ends::OneEnd, Ends::None));
    // The member: one end restrained; N2 not (given), so N4.
    let text = format!("{TOWER}{at_n2}restrained = false\n").replace(
        "thickness = \"6 mm\"",
        "thickness = \"6 mm\"\nend_restraint = \"one_end\"",
    );
    let m = Model::from_structure_type_with_joint_details(
        &text,
        &SectionLibrary::default(),
        &BoltLibrary::default(),
        None,
    )
    .unwrap();
    let e = end_conditions(&m, D1);
    assert_eq!(e.restrained[0].value, Some(true));
    assert_eq!(e.restrained[0].source, Source::Member);
    assert_eq!(e.restraint, Ends::OneEnd);
    let c = capacity(&m, D1);
    let kl_r = effective_slenderness(l_r(), Ends::BothEnds, Ends::OneEnd);
    assert!((c.kl_r.unwrap() - kl_r).abs() < 1e-9);
}

/// One bolt at N2, two at N4 (the member's): the bolt shear at N2, 60 kN,
/// governs the tension (N4: 120 kN; bearing 1.5 × 510 MPa × 16 mm × 6 mm
/// = 73.44 kN per bolt; the net section (10 cm² − (17.5 + 1.6) mm × 6 mm) ×
/// 355 MPa × 0.9 = 282.9 kN, holes punched), named by its end.
#[test]
fn the_weaker_end_governs() {
    let m = model(
        "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nbolts = { count = 1, diameter = \"16 mm\" }\n",
        &BoltLibrary::default(),
    );
    let c = capacity(&m, D1);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 60e3).abs() < 1e-6, "{t}");
    assert_eq!(what, "bolt shear at N2");
    // One bolt: not restrained at N2, worked out.
    let e = end_conditions(&m, D1);
    assert_eq!(e.restrained[1].why.as_deref(), Some("one bolt"));
    // Both ends with two bolts: the bearing of two, 146.9 kN, above the
    // shear: 120 kN, no end named (the ends alike).
    let m = model("", &BoltLibrary::default());
    let (t, what) = capacity(&m, D1).tension.unwrap();
    assert!((t - 120e3).abs() < 1e-6);
    assert_eq!(what, "bolt shear");
    // Two gauge lines at N2: two holes in its section, the net section
    // (10 cm² − 2 × (17.5 + 1.6) mm × 6 mm) × 355 MPa × 0.9 = 246.3 kN (the
    // holes punched, 3.10.1) — above the bolts, so the shear still governs;
    // the net section itself by hand.
    let net = (10e-4 - 2.0 * (0.0175 + 0.0016) * 0.006) * 355e6 * 0.9;
    let m = model(
        "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nbolts = { count = 4, diameter = \"16 mm\" }\ngauge_lines = 2\n",
        &BoltLibrary::default(),
    );
    let c = capacity(&m, D1);
    assert_eq!(c.tension.as_ref().unwrap().1, "bolt shear at N4");
    let m2 = {
        let mut m2 = m.clone();
        m2.members[D1].design.bolts.as_mut().unwrap().shear_capacity = Some(1e6);
        m2.members[D1].design.ends[1]
            .as_mut()
            .unwrap()
            .bolts
            .as_mut()
            .unwrap()
            .count = 40;
        m2.members[D1].design.bolts.as_mut().unwrap().count = 40;
        m2
    };
    let (t, what) = capacity(&m2, D1).tension.unwrap();
    assert!((t - net).abs() < 1e-6, "{t} {what}");
    assert_eq!(what, "net section at N2");
}

/// A bolt of the library: its shear capacity per plane with the threads
/// out of the plane (89 kN for X17-example) when the connection says so,
/// else with the threads in (71 kN); the member's at the other end.
#[test]
fn a_library_bolt_gives_its_strength() {
    let lib = BoltLibrary::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/bolts/example-bolts.ohlb"),
    )
    .unwrap();
    let conn = |threads: &str| {
        format!(
            "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nbolts = {{ count = 1, bolt = \"X17-example\"{threads} }}\n"
        )
    };
    let shank = lib
        .get("X17-example")
        .unwrap()
        .shear_capacity_shank
        .unwrap()
        .si();
    let threads = lib.get("X17-example").unwrap().shear_capacity.unwrap().si();
    let m = model(&conn(", threads_in_shear = false"), &lib);
    let c = capacity(&m, D1);
    let (t, what) = c.tension.clone().unwrap();
    // Bearing of one 17 mm bolt: 1.5 × 510 MPa × 17 mm × 6 mm = 78.03 kN.
    let bearing = 1.5 * 510e6 * 0.017 * 0.006;
    assert!((t - shank.min(bearing)).abs() < 1e-6, "{t} {what}");
    assert!(c.joints.iter().any(|j| j.contains("bolt X17-example")));
    let m = model(&conn(""), &lib);
    let (t, what) = capacity(&m, D1).tension.unwrap();
    assert!((t - threads.min(bearing)).abs() < 1e-6, "{t}");
    assert_eq!(what, "bolt shear at N2");
    // Not in the library: said, as not on the safe side; the member's bolts
    // at that end with the end's own number, one of 60 kN (since 2026-12-26;
    // the member's two, 120 kN, before).
    let m = model(&conn(""), &BoltLibrary::default());
    let c = capacity(&m, D1);
    assert!(c.joints.iter().any(|j| j.contains("in no bolt library")));
    let (t, what) = c.tension.unwrap();
    assert!((t - 60e3).abs() < 1e-6, "{t} {what}");
    assert_eq!(what, "bolt shear at N2");
    assert!(
        c.tension_assumed.iter().any(|n| n
            .contains("bolt X17-example at N2 is in no bolt library")
            && n.contains("not checked")),
        "{:?}",
        c.tension_assumed
    );
}

/// A tower without connections is checked exactly as before: a connection
/// leading nowhere changes nothing, and a connection that gives what the
/// member gives (its flags kept) the capacities and assumptions not
/// either (only the joints' note).
#[test]
fn without_connections_as_before() {
    let flags = |t: &str| {
        t.replace(
            "thickness = \"6 mm\"",
            "thickness = \"6 mm\"\nend_eccentricity = \"both_ends\"\nend_restraint = \"none\"",
        )
    };
    let lib = BoltLibrary::default();
    let base = Model::from_structure_type_with_joint_details(
        &flags(TOWER),
        &SectionLibrary::default(),
        &lib,
        None,
    )
    .unwrap();
    let before = capacity(&base, D1);
    // By hand: KL/r = L/r (no restraint), Euler; tension the bolts' shear.
    assert!((before.kl_r.unwrap() - l_r()).abs() < 1e-9);
    assert!((before.compression.as_ref().unwrap().0 - column(l_r())).abs() < 1e-6);
    assert!(before.joints.is_empty());
    let nowhere = format!(
        "{}[[connection]]\nmember = \"X9\"\njoint = \"N2\"\nrestrained = true\n",
        flags(TOWER)
    );
    let m = Model::from_structure_type_with_joint_details(
        &nowhere,
        &SectionLibrary::default(),
        &lib,
        None,
    )
    .unwrap();
    assert_eq!(capacity(&m, D1), before);
    let same = format!(
        "{}[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nleg = \"long\"\n",
        flags(TOWER)
    );
    let m = Model::from_structure_type_with_joint_details(
        &same,
        &SectionLibrary::default(),
        &lib,
        None,
    )
    .unwrap();
    let mut after = capacity(&m, D1);
    assert!(!after.joints.is_empty());
    after.joints.clear();
    assert_eq!(after, before);
}

/// A whole structure file of [`TOWER`]: D1's end at N2 with one library
/// bolt, shifted 20 mm onto L1, and (`all`) a connection for every other
/// member end too — level 4; `option`: its `joint_details` line.
fn file(option: &str, all: bool) -> String {
    let mut t = format!(
        "id = \"t\"\nname = \"t\"\nkind = \"lattice\"\n{option}\n{TOWER}[[connection]]\n\
         member = \"D1\"\njoint = \"N2\"\nonto = \"L1\"\nshift = \"20 mm\"\n\
         bolts = {{ count = 1, bolt = \"X17-example\" }}\n"
    );
    if all {
        for (m, j) in [
            ("D1", "N4"),
            ("L1", "N1"),
            ("L1", "N2"),
            ("L2", "N2"),
            ("L2", "N3"),
        ] {
            t.push_str(&format!(
                "[[connection]]\nmember = \"{m}\"\njoint = \"{j}\"\n"
            ));
        }
    }
    t
}

/// The calculation's model takes the joint details only when the file
/// asks for them at level 4 (decided 2026-11-11). Off (the default): the
/// model and every member's capacity are those of the same file without
/// its connections. On at level 4: the connections read (the bolt, the
/// shift as an end offset). On at level 3 (an end without its joint
/// detail): not applied, the simple form, and said.
#[test]
fn the_joint_details_are_taken_only_when_asked_for_at_level_4() {
    use ohl_structures_fe::model::JointUse;
    let lib = BoltLibrary::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/bolts/example-bolts.ohlb"),
    )
    .unwrap();
    let read = |t: &str| {
        Model::from_structure_type_with_bolts(t, &SectionLibrary::default(), &lib, None).unwrap()
    };
    let capacities =
        |m: &Model| -> Vec<_> { (0..m.members.len()).map(|k| capacity(m, k)).collect() };
    // No connections: nothing to say.
    let bare_text = file("", true)
        .split("[[connection]]")
        .next()
        .unwrap()
        .to_owned();
    let bare = read(&bare_text);
    assert_eq!(bare.joint_use, JointUse::NoDetails);
    assert_eq!(bare.joint_use.note(), None);
    // Off, at level 4: as without connections, said.
    let off = read(&file("", true));
    assert_eq!(off.joint_use, JointUse::Simple);
    assert!(off.joint_use.note().unwrap().contains("simple form"));
    assert_eq!(off.members, bare.members);
    assert_eq!(capacities(&off), capacities(&bare));
    assert!(off.members.iter().all(|m| m.design.ends == [None, None]));
    assert!(off.members.iter().all(|m| m.offsets == [[0.0; 3]; 2]));
    assert_eq!(
        read(&file("joint_details = false", true)).members,
        bare.members
    );
    // On, at level 4: taken — as the model with the joint details read.
    let on = read(&file("joint_details = true", true));
    assert_eq!(on.joint_use, JointUse::Taken);
    assert!(on.joint_use.note().unwrap().contains("joint details taken"));
    let aid = Model::from_structure_type_with_joint_details(
        &file("", true),
        &SectionLibrary::default(),
        &lib,
        None,
    )
    .unwrap();
    assert_eq!(on.members, aid.members);
    let e = on.members[D1].design.ends[1].as_ref().unwrap();
    assert!((e.bolts.unwrap().diameter.unwrap() - 0.017).abs() < 1e-12);
    assert!(on.members[D1].offsets[1].iter().any(|v| v.abs() > 1e-6));
    assert_ne!(capacities(&on)[D1], capacities(&bare)[D1]);
    // On, at level 3 (five ends without a joint detail): not applied.
    let early = read(&file("joint_details = true", false));
    let JointUse::NotApplied(why) = &early.joint_use else {
        panic!("{:?}", early.joint_use);
    };
    assert!(
        why.contains("not taken") && why.contains("5 member end(s)") && why.contains("simple form"),
        "{why}"
    );
    assert_eq!(early.joint_use.note().as_deref(), Some(why.as_str()));
    assert_eq!(early.members, bare.members);
    assert_eq!(capacities(&early), capacities(&bare));
}

/// A structure file's bolts are looked up in `Bolts/` beside it when it
/// is read from its path (its joint details asked for, at level 4).
#[test]
fn the_bolts_beside_the_file() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-bolts-beside-{}", std::process::id())),
    );
    std::fs::create_dir_all(dir.join("Bolts")).unwrap();
    std::fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libraries/bolts/example-bolts.ohlb"),
        dir.join("Bolts/example-bolts.ohlb"),
    )
    .unwrap();
    let path = dir.join("t.ohls");
    std::fs::write(&path, file("joint_details = true", true)).unwrap();
    let m = Model::load_with(&path, &SectionLibrary::default()).unwrap();
    let e = m.members[D1].design.ends[1].as_ref().unwrap();
    assert!((e.bolts.unwrap().diameter.unwrap() - 0.017).abs() < 1e-12);
    assert!(e.notes.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// ASCE 10-97 3.7.4.5 and C3.7.4: two bolts onto a gusset plate only do
/// not restrain the end; two bolts onto a member restrain it only when
/// its stiffness I/L is at least the sum of those it holds there (C3.7.4
/// (b)): a leg of I_min 80 cm⁴ over 4 m (20 cm³) holds D1 (20 cm⁴ / 5 m =
/// 4 cm³), but not a D1 of 120 cm⁴ (24 cm³).
#[test]
fn restraint_by_plate_and_by_stiffness() {
    let m = model(
        "[[plate]]\nid = \"G1\"\njoint = \"N2\"\nthickness = \"10 mm\"\n\
         [[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"G1\"\n\
         bolts = { count = 3, diameter = \"16 mm\" }\n",
        &BoltLibrary::default(),
    );
    let e = end_conditions(&m, D1);
    assert_eq!(e.restrained[1].value, Some(false));
    assert_eq!(e.restrained[1].source, Source::WorkedOut);
    assert_eq!(
        e.restrained[1].why.as_deref(),
        Some("3 bolts onto plate G1 only")
    );
    let conn = "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\n\
                bolts = { count = 2, diameter = \"16 mm\" }\n";
    let mut m = model(conn, &BoltLibrary::default());
    assert_eq!(end_conditions(&m, D1).restrained[1].value, Some(true));
    // Worked out by the I/L rule, which cannot know the case or the
    // plane: said, not on the safe side (2026-11-08; D1's L/r above 120).
    let c = capacity(&m, D1);
    assert!(
        c.compression_assumed
            .iter()
            .any(|n| n.starts_with("restraint at N2 by the I/L rule") && n.contains("not checked")),
        "{:?}",
        c.compression_assumed
    );
    let d = m.members[D1].section;
    m.sections[d].i_min = 120e-8;
    let e = end_conditions(&m, D1);
    assert_eq!(e.restrained[1].value, Some(false));
    assert_eq!(
        e.restrained[1].why.as_deref(),
        Some("2 bolts onto L2 (I/L 0.83 of those it holds)")
    );
}

/// A splice at N2 with covers on both faces of the long leg: two shear
/// planes per bolt, worked out (over the member's design data); one cover:
/// one; given on the bolts: as given, the difference said.
#[test]
fn a_splice_gives_its_shear_planes() {
    use ohl_structures_fe::design::Onto;
    let splice = |covers: &str, planes: &str| {
        format!(
            "[[splice]]\nid = \"S1\"\njoint = \"N2\"\nmembers = [\"D1\", \"L1\"]\n{covers}\
             [[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"S1\"\nleg = \"long\"\n\
             bolts = {{ count = 2, diameter = \"16 mm\"{planes} }}\n"
        )
    };
    let outer = "[[splice.cover]]\nface = \"outer\"\nleg = \"long\"\nthickness = \"8 mm\"\n";
    let inner = "[[splice.cover]]\nface = \"inner\"\nleg = \"long\"\nthickness = \"6 mm\"\n";
    let planes = |m: &Model| {
        let d = &m.members[D1].design;
        let mut notes = Vec::new();
        let b = ohl_structures_fe::member_ends::end_bolts(d, d.ends[1].as_ref(), &mut notes)
            .unwrap()
            .0;
        (b.shear_planes, notes)
    };
    let m = model(
        &splice(&format!("{outer}{inner}"), ""),
        &BoltLibrary::default(),
    );
    let end = m.members[D1].design.ends[1].as_ref().unwrap();
    match end.onto.as_ref().unwrap() {
        Onto::Splice { planes, covers, .. } => {
            assert_eq!(*planes, 2);
            assert!((covers - 0.014).abs() < 1e-12);
        }
        o => panic!("{o:?}"),
    }
    assert_eq!(planes(&m).0, 2);
    let m = model(&splice(outer, ""), &BoltLibrary::default());
    assert_eq!(planes(&m).0, 1);
    let m = model(
        &splice(&format!("{outer}{inner}"), ", shear_planes = 1"),
        &BoltLibrary::default(),
    );
    let (n, notes) = planes(&m);
    assert_eq!(n, 1);
    assert!(
        notes
            .iter()
            .any(|x| x == "shear planes: 1 given (2 worked out: 2 covers on the leg)"),
        "{notes:?}"
    );
}

/// L1 runs on into L2 through N2 (given on L1 only): both ends are one
/// part — concentric, worked out; the restraint not (assumed: none, on
/// the safe side); no connection checked there;
/// the diagonal given continuous onto the leg (not in line) computes as
/// bolted, said.
#[test]
fn a_continuous_leg_has_no_connection_at_the_joint() {
    let m = model(
        "[[connection]]\nmember = \"L1\"\njoint = \"N2\"\nkind = \"continuous\"\nonto = \"L2\"\n\
         [[connection]]\nmember = \"D1\"\njoint = \"N2\"\nkind = \"continuous\"\nonto = \"L1\"\n",
        &BoltLibrary::default(),
    );
    let (l1, l2) = (0, 1);
    assert_eq!(
        m.members[l1].design.ends[1].as_ref().unwrap().continuous,
        Some(l2)
    );
    assert_eq!(
        m.members[l2].design.ends[0].as_ref().unwrap().continuous,
        Some(l1)
    );
    let e = end_conditions(&m, l2);
    assert_eq!(e.eccentric[0].value, Some(false));
    assert_eq!(e.eccentric[0].why.as_deref(), Some("continuous into L1"));
    assert_eq!(e.eccentric[0].source, Source::WorkedOut);
    assert_ne!(e.restrained[0].source, Source::WorkedOut);
    let mut notes = Vec::new();
    let d = &m.members[l1].design;
    assert!(ohl_structures_fe::member_ends::end_bolts(d, d.ends[1].as_ref(), &mut notes).is_none());
    assert_eq!(
        notes,
        ["continuous through the joint: no connection to check"]
    );
    let d1 = m.members[D1].design.ends[1].as_ref().unwrap();
    assert_eq!(d1.kind, None);
    assert!(d1.continuous.is_none());
    assert!(
        d1.notes
            .iter()
            .any(|n| n.starts_with("continuous: not one part (D1 and L1 turn")),
        "{:?}",
        d1.notes
    );
}

/// D1 bolted onto L1 at N2, L1's leg 4 mm (thinner than D1's 6 mm): the
/// bearing on L1's leg governs, 2 × 1.5 × 510 MPa × 16 mm × 4 mm = 97.92
/// kN (ASCE 10-97 4.4), below the bolts' 120 kN and D1's own 146.88 kN.
#[test]
fn the_bolts_bear_on_the_thinner_leg_they_bolt_onto() {
    let mut m = model(
        "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"L1\"\n\
         bolts = { count = 2, diameter = \"16 mm\" }\n",
        &BoltLibrary::default(),
    );
    m.members[0].design.thickness = Some(0.004);
    let c = capacity(&m, D1);
    let (t, what) = c.tension.clone().unwrap();
    assert!((t - 2.0 * 1.5 * 510e6 * 0.016 * 0.004).abs() < 1e-6, "{t}");
    assert_eq!(what, "bearing at N2");
    // L1 as thick as D1: D1's own bearing, as before.
    m.members[0].design.thickness = Some(0.006);
    let (_, what) = capacity(&m, D1).tension.unwrap();
    assert_eq!(what, "bolt shear");
}

/// Both legs bolted (2026-11-05): each gauge line has a hole on each leg,
/// so one gauge line makes two holes in the section; bolt places count
/// the lines across each leg.
#[test]
fn both_legs_bolted_hole_each_leg() {
    let holes = |extra: &str| {
        let m = model(
            &format!(
                "[[connection]]\nmember = \"D1\"\njoint = \"N2\"\nleg = \"both\"\n\
                 bolts = {{ count = 4, diameter = \"16 mm\" }}\n{extra}"
            ),
            &BoltLibrary::default(),
        );
        m.members[D1].design.ends[1].as_ref().unwrap().holes
    };
    assert_eq!(holes("gauge_lines = 1\n"), Some(2));
    assert_eq!(
        holes(
            "bolt_points = [[\"30 mm\", \"30 mm\"], [\"80 mm\", \"30 mm\"]]\n\
             other_leg_points = [[\"30 mm\", \"25 mm\"], [\"80 mm\", \"40 mm\"]]\n"
        ),
        Some(3)
    );
}

/// O49 stage 1b / L33 (2026-11-27): D1's end at N2 between plate G1 (its
/// `onto`) and plate G2 on the other face of its long leg, G2 held by two
/// bolts of its own through a packing into G1: two shear planes per bolt,
/// worked out from the plies, over the member's design data (said). Bolt
/// shear at N2 2 × 60 kN × 2 = 240 kN; the bearing of its two bolts on
/// its 6 mm leg, 2 × 1.5 × 510 MPa × 16 mm × 6 mm = 146.88 kN, then
/// governs (by hand) — with one plate the bolts' 120 kN did. G2 without
/// bolts of its own carries no force: one plane, said. The end at N4
/// has four bolts (240 kN): it does not govern.
#[test]
fn two_plates_give_two_shear_planes() {
    let file = |held: &str| {
        format!(
            "[[plate]]\nid = \"G1\"\njoint = \"N2\"\nthickness = \"8 mm\"\n\
             [[plate]]\nid = \"G2\"\njoint = \"N2\"\nthickness = \"8 mm\"\n\
             [plate.paired]\nplate = \"G1\"\nmember = \"D1\"\n{held}\
             [[connection]]\nmember = \"D1\"\njoint = \"N2\"\nonto = \"G1\"\nleg = \"long\"\n\
             bolts = {{ count = 2, diameter = \"16 mm\" }}\n\
             [[connection]]\nmember = \"D1\"\njoint = \"N4\"\nbolts = {{ count = 4, diameter = \"16 mm\" }}\n"
        )
    };
    let held = "bolts = { count = 2, diameter = \"16 mm\" }\n\
                bolt_points = [[\"0.1 m\", \"0.03 m\"], [\"0.15 m\", \"0.03 m\"]]\n";
    let m = model(&file(held), &BoltLibrary::default());
    let d = &m.members[D1].design;
    let end = d.ends[1].as_ref().unwrap();
    let (n, why) = end.planes.clone().unwrap();
    assert_eq!(n, 2);
    assert!(why.starts_with("between plates G1 and G2"), "{why}");
    let mut notes = Vec::new();
    let b = ohl_structures_fe::member_ends::end_bolts(d, Some(end), &mut notes)
        .unwrap()
        .0;
    assert_eq!(b.shear_planes, 2);
    assert!(
        notes
            .iter()
            .any(|x| x.starts_with("shear planes: 1 in the member's design data, 2 worked out")),
        "{notes:?}"
    );
    let (t, what) = capacity(&m, D1).tension.unwrap();
    let bearing = 2.0 * 1.5 * 510e6 * 0.016 * 0.006;
    assert!((t - bearing).abs() < 1e-6, "{t} {what}");
    assert_eq!(what, "bearing at N2");
    // G2 not held: one plane, said; the bolts' 120 kN govern again.
    let m = model(&file(""), &BoltLibrary::default());
    let end = m.members[D1].design.ends[1].as_ref().unwrap();
    let (n, why) = end.planes.clone().unwrap();
    assert_eq!(n, 1);
    assert!(why.contains("G2 on its other face has no bolts"), "{why}");
    let (t, what) = capacity(&m, D1).tension.unwrap();
    assert!((t - 120e3).abs() < 1e-6, "{t} {what}");
    assert_eq!(what, "bolt shear at N2");
}

/// O49 stage 1b: two angles back to back on both faces of a plate filling
/// their gap (within 2 mm thinner, SIA 263 7.4.1.2) — two planes; since
/// 2026-12-05 (O44 L34, question 55) a plate thicker than the gap too:
/// the end is astride it, its angles as far apart as the plate at the
/// joint. A thinner plate (packings needed), both legs bolted, or onto a
/// member — one; never more planes than the plies prove.
#[test]
fn a_plate_in_a_built_up_gap_gives_two_planes() {
    use ohl_structures_fe::design::Onto;
    use ohl_structures_fe::member_ends::{Through, worked_planes};
    let plate = |t: f64| Onto::Plate {
        id: "G1".into(),
        thickness: t,
    };
    let gap = |g: f64, both: bool| Through {
        paired: None,
        gap: Some(g),
        both_legs: both,
    };
    let n = |o: &Onto, t: Through| worked_planes(Some(o), None, t).unwrap().0;
    assert_eq!(n(&plate(0.010), gap(0.010, false)), 2);
    assert_eq!(n(&plate(0.009), gap(0.010, false)), 2);
    assert_eq!(n(&plate(0.007), gap(0.010, false)), 1);
    assert_eq!(n(&plate(0.012), gap(0.010, false)), 2);
    assert_eq!(n(&plate(0.0101), gap(0.010, false)), 2);
    assert_eq!(n(&plate(0.0079), gap(0.010, false)), 1);
    assert_eq!(n(&plate(0.012), gap(0.010, true)), 1);
    let why = worked_planes(Some(&plate(0.012)), None, gap(0.010, false))
        .unwrap()
        .1;
    assert!(why.contains("thicker than their 10 mm gap"), "{why}");
    assert!(why.contains("angle, plate, angle"), "{why}");
    let why = worked_planes(Some(&plate(0.010)), None, gap(0.010, false))
        .unwrap()
        .1;
    assert!(why.contains("10 mm in their 10 mm gap"), "{why}");
    assert_eq!(n(&plate(0.010), gap(0.010, true)), 1);
    assert_eq!(n(&Onto::Member(0), gap(0.010, false)), 1);
    assert_eq!(n(&plate(0.010), Through::default()), 1);
}

/// O44 L34, question 55 (decided 2026-12-05), by hand through a file: a
/// built-up bracing D2 (two angles 60 x 60 x 6 back to back, 10 mm apart;
/// one plane and two bolts in its design data) bolted by one leg onto a
/// 12 mm gusset G1 at N2 — astride it, its angles 12 mm apart at the
/// joint. The plies are angle (6 mm), gusset (12 mm), angle (6 mm): a
/// bolt through them is cut in two planes, so one bolt's shear is 2 x the
/// capacity per plane (60 kN) = 120 kN, twice the design data's 60 kN —
/// the worked out planes taken over the data, said. A 6 mm gusset in the
/// same 10 mm gap (4 mm thinner: packings, not counted) stays one plane,
/// the data's.
#[test]
fn a_built_up_end_astride_a_gusset_thicker_than_its_gap_has_two_planes() {
    let lib = SectionLibrary::parse(
        "[[material]]\nid = \"steel\"\nelasticity = \"210 GPa\"\nshear_modulus = \"81 GPa\"\n\
         density = \"7850 kg/m3\"\nyield = \"355 MPa\"\nultimate = \"510 MPa\"\n\
         [[section]]\nid = \"2L\"\nshape = \"double_angle\"\nmaterial = \"steel\"\n\
         h = \"60 mm\"\nb = \"60 mm\"\nt = \"6 mm\"\nr = \"8 mm\"\ngap = \"10 mm\"\n",
    )
    .unwrap();
    let model = |t: &str| {
        Model::from_structure_type_with_joint_details(
            &format!(
                "{TOWER}[[member]]\nid = \"D2\"\nnodes = [\"N4\", \"N2\"]\nsection = \"2L\"\n\
                 [member.design]\nclass = \"bracing\"\nthickness = \"6 mm\"\n\
                 bolts = {{ diameter = \"16 mm\", hole = \"17.5 mm\", count = 2, \
                 shear_capacity = \"60 kN\", holes = 1 }}\n\
                 [[plate]]\nid = \"G1\"\njoint = \"N2\"\nthickness = \"{t}\"\n\
                 [[connection]]\nmember = \"D2\"\njoint = \"N2\"\nonto = \"G1\"\nleg = \"long\"\n\
                 bolts = {{ count = 2, diameter = \"16 mm\" }}\n"
            ),
            &lib,
            &BoltLibrary::default(),
            None,
        )
        .unwrap()
    };
    let m = model("12 mm");
    let idx = m.members.iter().position(|x| x.id == "D2").unwrap();
    let d = &m.members[idx].design;
    let end = d.ends[1].as_ref().unwrap();
    let (n, why) = end.planes.clone().unwrap();
    assert_eq!(n, 2, "{why}");
    assert!(
        why.starts_with("its two angles astride plate G1 (12 mm, thicker than their 10 mm gap"),
        "{why}"
    );
    let mut notes = Vec::new();
    let b = ohl_structures_fe::member_ends::end_bolts(d, Some(end), &mut notes)
        .unwrap()
        .0;
    assert_eq!(b.shear_planes, 2);
    assert!(
        notes
            .iter()
            .any(|x| x.starts_with("shear planes: 1 in the member's design data, 2 worked out")),
        "{notes:?}"
    );
    let (per_bolt, _, count) =
        ohl_structures_fe::member_ends::bolt_shear_per_bolt(d, Some(end)).unwrap();
    assert!((per_bolt - 2.0 * 60e3).abs() < 1e-6, "{per_bolt}");
    assert_eq!(count, 2);
    // 6 mm in the 10 mm gap: packings, one plane worked out (not proved),
    // the design data's one taken.
    let m = model("6 mm");
    let d = &m.members[idx].design;
    let end = d.ends[1].as_ref().unwrap();
    assert_eq!(end.planes.clone().unwrap().0, 1);
    let (per_bolt, _, _) =
        ohl_structures_fe::member_ends::bolt_shear_per_bolt(d, Some(end)).unwrap();
    assert!((per_bolt - 60e3).abs() < 1e-6, "{per_bolt}");
}

/// The tower with four bolts M16 8.8 of 60 kN and 800 MPa in D1's data,
/// 12 mm thick (so that the bolts' shear governs), and `at_n2` its bolts at
/// N2, by the code `code`.
fn graded(code: &str, member: &str, at_n2: &str, lib: &BoltLibrary) -> (Model, Capacity) {
    let member = if member.is_empty() {
        "shear_capacity = \"60 kN\", ultimate = \"800 MPa\", grade = \"8.8\""
    } else {
        member
    };
    let tower = TOWER
        .replace("thickness = \"6 mm\"", "thickness = \"12 mm\"")
        .replace(
            "count = 2, shear_capacity = \"60 kN\"",
            &format!("count = 4, {member}"),
        );
    assert!(tower.contains(member), "the tower's bolts as expected");
    let m = Model::from_structure_type_with_joint_details(
        &format!(
            "[analysis]\ncapacity = \"{code}\"\n{tower}[[connection]]\nmember = \"D1\"\n\
             joint = \"N2\"\nbolts = {{ {at_n2} }}\n"
        ),
        &SectionLibrary::default(),
        lib,
        None,
    )
    .unwrap();
    let c = capacity(&m, D1);
    (m, c)
}

const ASCE: &str = "asce10-97";
const SIA: &str = "sia263-2013";

/// One bolt's shear, N, by hand: ASCE 10-97 4.3.2, 0.62 f_ub, SIA 263 Table
/// 16, `k` f_ub over γ_M2 1.25, both on 0.6 of the gross area.
fn one_bolt(code: &str, d: f64, fub: f64, k: f64) -> f64 {
    let area = 0.6 * std::f64::consts::PI * d * d / 4.0;
    if code == ASCE {
        0.62 * fub * area
    } else {
        k * fub * area / 1.25
    }
}

fn library_bolt(grade: &str, more: &str) -> BoltLibrary {
    let grade = if grade.is_empty() {
        String::new()
    } else {
        format!("grade = \"{grade}\"\n")
    };
    BoltLibrary::parse(&format!(
        "format = \"ohl-bolts\"\nversion = 1\n[[bolt]]\nid = \"L16\"\ndiameter = \"16 mm\"\n\
         {grade}{more}"
    ))
    .unwrap()
}

/// Bolts of another grade at an end without a strength of their own
/// (2026-12-26, fault A): the member's is not theirs. A 5.6 bolt at N2 of a
/// member with 8.8 ones, of the same and of another diameter: its shear is
/// not checked, said not on the safe side with both grades and what to
/// give; before, the 8.8's 60 kN (M16) or 800 MPa (M20) counted for it.
#[test]
fn another_grade_does_not_take_the_members_strength() {
    for code in [ASCE, SIA] {
        for bolts in [
            "count = 1, diameter = \"16 mm\", grade = \"5.6\"",
            "count = 1, diameter = \"20 mm\", grade = \"5.6\"",
        ] {
            let (_, c) = graded(code, "", bolts, &BoltLibrary::default());
            let (_, what) = c.tension.clone().unwrap();
            assert_ne!(what, "bolt shear at N2", "{code} {bolts}");
            let said: Vec<_> = c
                .tension_assumed
                .iter()
                .filter(|n| n.starts_with("bolt shear not checked"))
                .collect();
            assert_eq!(said.len(), 1, "{code}: {:?}", c.tension_assumed);
            assert!(
                said[0].contains("the end's 5.6 bolts give no strength")
                    && said[0].contains("for 8.8 bolts")
                    && said[0].contains("name a library bolt")
                    && said[0].contains("N2"),
                "{}",
                said[0]
            );
        }
    }
}

/// The member's strength kept as a lower bound for an end's bolts of
/// another grade without a strength of their own (2026-12-26): the member's
/// f_ub, where by their grade theirs is at least that, with the end's own
/// diameter and factor; or its capacity at the same diameter, where by the
/// code one of them carries at least that. By hand the shear of one bolt,
/// 0.62 or `k` f_ub A_s. So a smaller bolt of a higher grade, and by SIA 263
/// 5.8 on 5.6 (the same f_ub, 0.5 for 0.6), get their own smaller shear.
#[test]
fn a_stronger_bolt_keeps_the_members_strength_as_a_lower_bound() {
    let fub = |g: &str, u: u32| format!("ultimate = \"{u} MPa\", grade = \"{g}\"");
    let cap = |g: &str, c: u32| format!("shear_capacity = \"{c} kN\", grade = \"{g}\"");
    // (Code, the member's strength, the end's bolt, its shear by hand: none
    // not checked.)
    let given = |code: &str, v: f64| if code == ASCE { v } else { v / 1.25 };
    let mut cases = Vec::new();
    for code in [ASCE, SIA] {
        let one = |d: f64, u: f64, k: f64| Some(one_bolt(code, d, u, k));
        cases.extend([
            (
                code,
                fub("5.6", 500),
                "16 mm",
                "8.8",
                one(0.016, 500e6, 0.6),
            ),
            (
                code,
                fub("5.6", 500),
                "20 mm",
                "8.8",
                one(0.020, 500e6, 0.6),
            ),
            (
                code,
                fub("8.8", 800),
                "16 mm",
                "10.9",
                one(0.016, 800e6, 0.5),
            ),
            (
                code,
                fub("5.6", 500),
                "16 mm",
                "6.8",
                one(0.016, 500e6, 0.5),
            ),
            // A smaller bolt of a higher grade: its own area.
            (
                code,
                fub("5.6", 500),
                "12 mm",
                "8.8",
                one(0.012, 500e6, 0.6),
            ),
            // The member's capacity more than the code gives an 8.8 M16
            // (below), its f_ub a lower bound all the same.
            (
                code,
                format!("{}, ultimate = \"500 MPa\"", cap("5.6", 65)),
                "16 mm",
                "8.8",
                one(0.016, 500e6, 0.6),
            ),
            (code, fub("5.6", 500), "16 mm", "4.6", None),
            (code, fub("8.8", 800), "20 mm", "5.6", None),
            // The first number the same, the strength written with the
            // member's grade higher than it.
            (code, fub("4.8", 800), "16 mm", "5.6", None),
            // A grade of no table here.
            (code, fub("5.6", 500), "16 mm", "9.8", None),
            // By a capacity: an 8.8 M16 gives 59.8 kN by ASCE 10-97,
            // 57.9 kN by SIA 263 (before 1.25).
            (
                code,
                cap("5.6", 38),
                "16 mm",
                "8.8",
                Some(given(code, 38e3)),
            ),
            (code, cap("5.6", 65), "16 mm", "8.8", None),
            (code, cap("5.6", 38), "20 mm", "8.8", None),
        ]);
    }
    cases.push((
        ASCE,
        fub("5.6", 500),
        "16 mm",
        "5.8",
        Some(one_bolt(ASCE, 0.016, 500e6, 0.0)),
    ));
    cases.push((
        SIA,
        fub("5.6", 500),
        "16 mm",
        "5.8",
        Some(one_bolt(SIA, 0.016, 500e6, 0.5)),
    ));
    for (code, member, d, grade, by_hand) in cases {
        let at_n2 = format!("count = 1, diameter = \"{d}\", grade = \"{grade}\"");
        let (_, c) = graded(code, &member, &at_n2, &BoltLibrary::default());
        let (t, what) = c.tension.clone().unwrap();
        let says = |w: &str| c.tension_assumed.iter().any(|n| n.contains(w));
        let case = format!(
            "{code} {member} {at_n2}: {t} {what} {:?}",
            c.tension_assumed
        );
        match by_hand {
            Some(v) => {
                assert!(
                    (t - v).abs() < 1.0 && what == "bolt shear at N2",
                    "{v} {case}"
                );
                assert!(
                    says("kept as a lower bound") && !says("bolt shear not checked"),
                    "{case}"
                );
            }
            None => assert!(
                what != "bolt shear at N2"
                    && says("bolt shear not checked: the end's")
                    && !says("lower bound"),
                "{case}"
            ),
        }
    }
    // A library's own shear capacity and no f_ub: the capacity is the
    // bolt's, the f_ub for the bearing the member's.
    let (_, c) = graded(
        ASCE,
        &fub("5.6", 500),
        "count = 1, bolt = \"L16\"",
        &library_bolt("8.8", "shear_capacity = \"62 kN\"\n"),
    );
    assert!((c.tension.clone().unwrap().0 - 62e3).abs() < 1.0);
    assert!(
        (c.tension_assumed.iter()).any(|n| n.starts_with("f_u of the end's 8.8 bolts not given")),
        "{:?}",
        c.tension_assumed
    );
}

/// Bolts at an end with a library's grade and no strength, on a member whose
/// bolts give a strength and no grade (2026-12-26): the member's is taken as
/// before; said as a lower bound where the grade shows that they carry at
/// least as much, else as not checked, so not on the safe side.
#[test]
fn a_strength_without_a_grade_taken_for_a_graded_bolt_is_said() {
    for code in [ASCE, SIA] {
        for (grade, k, below) in [("10.9", 0.5, true), ("5.6", 0.6, false)] {
            let (_, c) = graded(
                code,
                "ultimate = \"800 MPa\"",
                "count = 1, bolt = \"L16\"",
                &library_bolt(grade, ""),
            );
            let (t, _) = c.tension.clone().unwrap();
            assert!((t - one_bolt(code, 0.016, 800e6, k)).abs() < 1.0, "{t}");
            let said: Vec<_> = (c.tension_assumed.iter())
                .filter(|n| n.starts_with(&format!("strength of the end's {grade} bolts")))
                .collect();
            assert_eq!(said.len(), 1, "{:?}", c.tension_assumed);
            assert_eq!(said[0].contains("lower bound"), below, "{}", said[0]);
            assert_eq!(said[0].contains("not checked"), !below, "{}", said[0]);
        }
    }
}

/// An end's library bolt with a shear capacity, but no f_ub (2026-12-26):
/// ASCE 10-97's bearing (4.4) takes the member's bolts'. Of another diameter
/// without a grade, or of a grade below it on a member whose bolts name none,
/// that is not on the safe side, said; SIA 263's bearing takes no f_ub.
#[test]
fn a_bolts_f_u_not_given_beside_its_capacity_is_said() {
    let member = "ultimate = \"800 MPa\"";
    for code in [ASCE, SIA] {
        for (size, grade, weaker) in [
            (20, "", true),
            (16, "", false),
            (16, "5.6", true),
            (16, "10.9", false),
        ] {
            let grade = match grade {
                "" => String::new(),
                g => format!("grade = \"{g}\"\n"),
            };
            let library = BoltLibrary::parse(&format!(
                "format = \"ohl-bolts\"\nversion = 1\n[[bolt]]\nid = \"L\"\n\
                 diameter = \"{size} mm\"\n{grade}\
                 shear_capacity = \"62 kN\"\n"
            ))
            .unwrap();
            let (_, c) = graded(code, member, "count = 1, bolt = \"L\"", &library);
            let said = (c.tension_assumed.iter())
                .filter(|n| n.starts_with("bearing by the bolts' own f_u not checked"))
                .count();
            assert_eq!(
                said,
                usize::from(weaker && code == ASCE),
                "{code} {size} {grade} {:?}",
                c.tension_assumed
            );
        }
    }
}

/// The same with the member's shear capacity alone, no f_ub and no grade
/// (2026-12-26): taken as before for a library's 5.6 of the same diameter,
/// now said as not checked (before, not a word); for an 8.8, which by the
/// code carries more than 38 kN, as a lower bound.
#[test]
fn a_capacity_without_a_grade_taken_for_a_graded_bolt_is_said() {
    for code in [ASCE, SIA] {
        for (grade, below) in [("8.8", true), ("5.6", false)] {
            let (_, c) = graded(
                code,
                "shear_capacity = \"38 kN\"",
                "count = 1, bolt = \"L16\"",
                &library_bolt(grade, ""),
            );
            let shear = if code == ASCE { 38e3 } else { 38e3 / 1.25 };
            assert!((c.tension.clone().unwrap().0 - shear).abs() < 1.0);
            let said: Vec<_> = (c.tension_assumed.iter())
                .filter(|n| n.starts_with(&format!("strength of the end's {grade} bolts")))
                .collect();
            assert_eq!(said.len(), 1, "{:?}", c.tension_assumed);
            assert_eq!(said[0].contains("lower bound"), below, "{}", said[0]);
            assert_eq!(said[0].contains("not checked"), !below, "{}", said[0]);
        }
    }
}

/// The same grade, or none of the end's own (2026-12-26): the member's
/// strength as before. Of the same diameter nothing is said; another
/// diameter without a grade says whose strength it is, as not checked, so
/// not on the safe side; the same grade typed
/// with another diameter keeps its factor by SIA 263 (0.6, before 0.5: the
/// typed grade was not read).
#[test]
fn the_same_grade_or_none_takes_the_members_strength() {
    let given = |code: &str| if code == ASCE { 60e3 } else { 60e3 / 1.25 };
    for code in [ASCE, SIA] {
        let taken = |c: &Capacity| {
            c.tension_assumed.iter().any(|n| {
                n.starts_with("strength and grade of the end's 20 mm bolts not given")
                    && n.contains("not checked")
                    && n.contains("name a library bolt")
            })
        };
        let cases = [
            ("diameter = \"16 mm\"", given(code), false),
            ("diameter = \"16 mm\", grade = \"8.8\"", given(code), false),
            (
                "diameter = \"20 mm\"",
                one_bolt(code, 0.02, 800e6, 0.5),
                true,
            ),
            (
                "diameter = \"20 mm\", grade = \"8.8\"",
                one_bolt(code, 0.02, 800e6, 0.6),
                false,
            ),
        ];
        for (bolts, shear, said) in cases {
            let (_, c) = graded(
                code,
                "",
                &format!("count = 1, {bolts}"),
                &BoltLibrary::default(),
            );
            let (t, what) = c.tension.clone().unwrap();
            assert!(
                (t - shear).abs() < 1.0,
                "{code} {bolts}: {t} {what} {shear}"
            );
            assert_eq!(what, "bolt shear at N2");
            assert_eq!(taken(&c), said, "{code} {bolts}: {:?}", c.tension_assumed);
        }
    }
}

/// An end's own strength with its own grade (2026-12-26, fault B): a library
/// M16 of 1000 MPa without a grade, 10.9 typed, on a member with 8.8 ones:
/// SIA 263's factor 0.5 (before 0.6, the member's 8.8), and the member's
/// 60 kN, an 8.8 bolt's, not taken for it (said). A library bolt's own grade
/// before the typed one, said.
#[test]
fn an_ends_own_strength_with_its_own_grade() {
    let strength = "ultimate = \"1000 MPa\"\n";
    let bolts = |g: &str| format!("count = 1, bolt = \"L16\", grade = \"{g}\"");
    let no_capacity = "ultimate = \"800 MPa\", grade = \"8.8\"";
    for code in [ASCE, SIA] {
        let shear = one_bolt(code, 0.016, 1000e6, 0.5);
        for (member, dropped) in [(no_capacity, false), ("", true)] {
            let (_, c) = graded(code, member, &bolts("10.9"), &library_bolt("", strength));
            let (t, what) = c.tension.clone().unwrap();
            assert!((t - shear).abs() < 1.0, "{code}: {t} {what} {shear}");
            assert_eq!(
                c.tension_assumed
                    .iter()
                    .any(|n| n
                        .starts_with("the member's shear capacity is for 8.8 bolts: not taken")),
                dropped,
                "{:?}",
                c.tension_assumed
            );
        }
        let lib = library_bolt("10.9", strength);
        let (_, c) = graded(code, no_capacity, &bolts("8.8"), &lib);
        let (t, _) = c.tension.clone().unwrap();
        assert!((t - shear).abs() < 1.0, "{code}: {t} {shear}");
        assert!(
            c.joints
                .iter()
                .any(|j| j.contains("grade 8.8 typed, the library's 10.9 kept")),
            "{:?}",
            c.joints
        );
    }
}

/// A grade typed at an end whose strength is the member's, which names no
/// grade (2026-12-26): not used, said. SIA 263's 0.6 is for the strength of
/// a 5.6 or 8.8 bolt, and whose 800 MPa it is is not known: 0.5 as before.
#[test]
fn a_typed_grade_without_a_strength_of_a_known_grade_is_not_used() {
    let (_, c) = graded(
        SIA,
        "ultimate = \"800 MPa\"",
        "count = 1, diameter = \"20 mm\", grade = \"5.6\"",
        &BoltLibrary::default(),
    );
    let (t, _) = c.tension.clone().unwrap();
    assert!((t - one_bolt(SIA, 0.02, 800e6, 0.5)).abs() < 1.0, "{t}");
    assert!(
        c.joints
            .iter()
            .any(|j| j.contains("grade 5.6 typed without a strength")),
        "{:?}",
        c.joints
    );
}

/// ASCE 10-97's bearing takes the lower of the steel's and the bolt's f_u
/// (4.4): the member's 8.8 bolts' 800 MPa do not stand for an end's 4.6
/// one (2026-12-26). By the member's steel then, said as not checked.
#[test]
fn bearing_by_the_bolts_own_strength_not_known() {
    let (_, c) = graded(
        ASCE,
        "ultimate = \"800 MPa\", grade = \"8.8\"",
        "count = 1, diameter = \"16 mm\", grade = \"4.6\"",
        &BoltLibrary::default(),
    );
    let (t, what) = c.tension.clone().unwrap();
    // The other end's four 8.8 bolts: 4 x 0.62 x 800 x 0.6 A = 239 kN; at
    // N2 1.5 x 510 MPa x 16 mm x 12 mm = 146.9 kN, by the bolt's own
    // 400 MPa 115.2 kN.
    assert!((t - 1.5 * 510e6 * 0.016 * 0.012).abs() < 1.0, "{t} {what}");
    assert!(
        c.tension_assumed
            .iter()
            .any(|n| n.starts_with("bearing by the bolts' own f_u not checked")),
        "{:?}",
        c.tension_assumed
    );
}

/// The grade set on a member's bolts (Design > Bolt grade...) drops the
/// strength of a library bolt whose typed grade is another (2026-12-26;
/// before, the typed grade was not read and the library's 75 kN stayed).
#[test]
fn a_set_grade_drops_the_strength_of_another_typed_one() {
    let lib = library_bolt("", "shear_capacity = \"75 kN\"\n");
    let tower = TOWER.replace("id = \"D1\"\n", "id = \"D1\"\nbolt_grade = \"8.8\"\n");
    let m = Model::from_structure_type_with_joint_details(
        &format!(
            "{tower}[[bolt_grade]]\ngrade = \"8.8\"\nultimate = \"800 MPa\"\n\
             source = \"invented\"\n\
             [[connection]]\nmember = \"D1\"\njoint = \"N2\"\n\
             bolts = {{ count = 1, bolt = \"L16\", grade = \"10.9\" }}\n"
        ),
        &SectionLibrary::default(),
        &lib,
        None,
    )
    .unwrap();
    let e = m.members[D1].design.ends[1].as_ref().unwrap();
    let b = e.bolts.unwrap();
    assert_eq!((b.shear_capacity, b.ultimate), (None, Some(800e6)));
    assert!(
        e.notes
            .iter()
            .any(|n| n.contains("given for another grade")),
        "{:?}",
        e.notes
    );
}

/// The core's own merged bolts (2026-12-26, faults A and C; the joints'
/// checks and the minimum distances take them): a bolt in no library stands
/// for no more bolts and shear planes than the end gives, said with the
/// bolt; its strength not of another grade; without bolts in the member's
/// data, that the connection is not checked. The minimum distances take the
/// larger number of planes: a bolt that can pass more needs more room.
#[test]
fn the_cores_bolts_of_an_end_in_no_library() {
    use ohl_structures_fe::member_ends::end_bolts;
    let two_planes = "shear_planes = 2, shear_capacity = \"60 kN\", ultimate = \"800 MPa\", \
                      grade = \"8.8\"";
    let at = |bolts: &str| {
        let (m, _) = graded(ASCE, two_planes, bolts, &BoltLibrary::default());
        let d = &m.members[D1].design;
        let mut notes = Vec::new();
        let b = end_bolts(d, d.ends[1].as_ref(), &mut notes).unwrap().0;
        (m, b, notes)
    };
    let (m, b, notes) = at("count = 1, bolt = \"M99\", shear_planes = 1");
    assert_eq!((b.count, b.shear_planes), (1, 1));
    assert_eq!((b.shear_capacity, b.ultimate), (Some(60e3), Some(800e6)));
    assert!(
        notes
            .iter()
            .any(|n| n.contains("bolt M99") && n.contains("not checked") && n.contains("add it")),
        "{notes:?}"
    );
    let basis = ohl_structures_fe::bolt_rules::basis(&m, D1, 1, Some(80e3), None).unwrap();
    assert_eq!(basis.bolts.unwrap().shear_planes, 2);
    assert!((basis.analysis.unwrap() - 80e3).abs() < 1e-6);
    // More at the end than in the member's data: the member's.
    let (_, b, _) = at("count = 6, bolt = \"M99\", shear_planes = 3");
    assert_eq!((b.count, b.shear_planes), (4, 2));
    // Another grade typed: no strength.
    let (_, b, notes) = at("count = 1, bolt = \"M99\", grade = \"5.6\"");
    assert_eq!((b.shear_capacity, b.ultimate), (None, None));
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("bolt shear not checked")),
        "{notes:?}"
    );
    // And with a diameter of its own.
    let (_, b, _) = at("count = 1, diameter = \"16 mm\", grade = \"5.6\"");
    assert_eq!((b.shear_capacity, b.ultimate), (None, None));
    assert_eq!(b.hole, Some(0.0175));
    // No bolts in the member's data.
    let bare = TOWER
        .lines()
        .filter(|l| !l.starts_with("bolts = "))
        .collect::<Vec<_>>();
    let m = Model::from_structure_type_with_joint_details(
        &format!(
            "{}\n[[connection]]\nmember = \"D1\"\njoint = \"N2\"\n\
             bolts = {{ count = 1, bolt = \"M99\" }}\n",
            bare.join("\n")
        ),
        &SectionLibrary::default(),
        &BoltLibrary::default(),
        None,
    )
    .unwrap();
    let d = &m.members[D1].design;
    let mut notes = Vec::new();
    assert!(end_bolts(d, d.ends[1].as_ref(), &mut notes).is_none());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("bolt M99") && n.contains("this connection not checked")),
        "{notes:?}"
    );
}
