// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::path::{Path, PathBuf};

use ohl_line::Line;

use super::*;

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

fn library() -> ohl_cables::Library {
    ohl_cables::Library::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"))
        .unwrap()
}

fn typed_line() -> Line {
    let line = Line::load(&ex().join("synthetic-line-typed.ohl.json")).unwrap();
    let types = ohl_structures::StructureLibrary::load_dir(&ex().join("Structures")).unwrap();
    line.resolve(&types, &ohl_structures::InsulatorLibrary::default())
        .unwrap()
}

fn cost() -> CostData {
    CostData::load(&ex().join("unit-costs.ohlcost")).unwrap()
}

/// The rows of a table in CSV, its header first, without the notes under it.
fn rows_of(csv: &str) -> Vec<&str> {
    (csv.lines())
        .filter(|l| !l.starts_with("# ") && !l.starts_with("\"# "))
        .collect()
}

/// Counts of the synthetic typed line, by hand from the line file: 7
/// structures of 6 types; 13 attachments strung (S1 and S2 through T1–T5,
/// S3 through T3 set 2, T6, T7), of which T1, T5 (2 each), T3 set 2 and T7
/// are strain strings; 6 spans; 10 section spans of a single wire.
#[test]
fn synthetic_line_counts() {
    let bom = bill_of_materials(&typed_line(), &library(), &cost().hardware);
    let count = |t: &str| {
        bom.structures
            .iter()
            .find(|s| s.structure_type.as_deref() == Some(t))
            .map_or(0, |s| s.count)
    };
    assert_eq!(count("type-01"), 1);
    assert_eq!(count("type-02"), 2);
    assert_eq!(
        bom.structures.iter().map(|s| s.count).sum::<usize>(),
        7,
        "{:?}",
        bom.structures
    );
    let insulators: BTreeMap<&str, usize> = bom
        .insulators
        .iter()
        .map(|i| (i.id.as_str(), i.count))
        .collect();
    assert_eq!(
        insulators,
        BTreeMap::from([
            ("string strain 5.025 m", 6),
            ("string suspension 3.500 m", 7)
        ])
    );
    assert_eq!(bom.spans, 6);
    // 2 dampers per wire and span; no bundles, no spacers.
    assert_eq!(
        bom.hardware,
        vec![HardwareCount {
            item: "damper".into(),
            count: 20
        }]
    );
    assert!(bom.notes.is_empty(), "{:?}", bom.notes);
}

/// Structure by structure (a sheet's bill of materials): added up over
/// every structure, the line's structures and insulator assemblies.
#[test]
fn structure_parts_add_up_to_the_bill() {
    let line = typed_line();
    let bom = bill_of_materials(&line, &library(), &cost().hardware);
    let mut notes = Vec::new();
    let parts = structure_parts(&line, &mut notes);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(parts.len(), line.structures.len());
    let mut types: BTreeMap<(Option<String>, Option<String>), usize> = BTreeMap::new();
    let mut insulators: BTreeMap<String, usize> = BTreeMap::new();
    for p in &parts {
        *types
            .entry((p.structure_type.clone(), p.extension.clone()))
            .or_default() += 1;
        for i in &p.insulators {
            *insulators.entry(i.id.clone()).or_default() += i.count;
        }
    }
    let bill_types: BTreeMap<(Option<String>, Option<String>), usize> = bom
        .structures
        .iter()
        .map(|s| ((s.structure_type.clone(), s.extension.clone()), s.count))
        .collect();
    assert_eq!(types, bill_types);
    let bill_insulators: BTreeMap<String, usize> = bom
        .insulators
        .iter()
        .map(|i| (i.id.clone(), i.count))
        .collect();
    assert_eq!(insulators, bill_insulators);
    // T1 holds two strain strings (its two sections end there).
    let t1 = parts.iter().find(|p| p.structure == "T1").unwrap();
    assert_eq!(
        t1.insulators.iter().map(|i| i.count).sum::<usize>(),
        2,
        "{t1:?}"
    );
    // Each assembly's wire points: as many as it counts at most (one
    // wire point may hold two strings), every one a wire of the structure.
    for p in &parts {
        let s = line.structure(&p.structure).unwrap();
        assert!(p.missing.is_empty());
        for i in &p.insulators {
            let wires = &p.holding[&i.id];
            assert!(!wires.is_empty() && wires.len() <= i.count, "{p:?}");
            assert!(wires.iter().all(|w| s.wire(w).is_some()), "{wires:?}");
        }
    }
    // A section point without its wire point: said for its structure.
    let mut broken = line.clone();
    broken.sections[0].points[0].set = 999;
    let mut notes = Vec::new();
    let parts = structure_parts(&broken, &mut notes);
    let first = &broken.sections[0].points[0].structure;
    let p = parts.iter().find(|p| &p.structure == first).unwrap();
    assert_eq!(p.missing, ["999"]);
    assert_eq!(notes.len(), 1, "{notes:?}");
}

/// Wire lengths: S2 is clipped in with given lengths (their sum exactly);
/// S1 is sagged to 25 kN at 15 °C: its cut length is close to the chords
/// plus the parabolic slack 8d²/3c with d = wc²/8H per span, minus the
/// elastic stretch H·L/EA.
#[test]
fn synthetic_line_lengths() {
    let line = typed_line();
    let lib = library();
    let bom = bill_of_materials(&line, &lib, &cost().hardware);
    let s2 = bom.sections.iter().find(|s| s.section == "S2").unwrap();
    assert_eq!(s2.method, "given");
    let given: f64 = 306.074 + 330.73 + 300.741 + 316.129;
    assert!((s2.spans_m.iter().sum::<f64>() - given).abs() < 1e-9);

    let s1 = bom.sections.iter().find(|s| s.section == "S1").unwrap();
    assert_eq!(s1.method, "stringing");
    let cable = lib.get("acsr-drake-26-7").unwrap();
    let (w, ea) = (cable.weight().si(), cable.axial_stiffness().si());
    let h = 25_000.0;
    let section = &line.sections[0];
    let mut hand = 0.0;
    for p in section.points.windows(2) {
        let a = line.wire_point(&p[0]).unwrap().position;
        let b = line.wire_point(&p[1]).unwrap().position;
        let c = dist(a, b);
        let d = w * c * c / (8.0 * h);
        hand += (c + 8.0 * d * d / (3.0 * c)) * (1.0 - h / ea);
    }
    let got: f64 = s1.spans_m.iter().sum();
    // The strain assemblies swing into line with the wire, so the clamps
    // move by centimetres: agree within 0.1 %.
    assert!((got - hand).abs() < 1e-3 * hand, "{got} vs {hand}");

    // Conductors: S1, S2 and S3 (on L1 through the jumper); the jumper by
    // its chord and 3.5 m sag.
    let conductor = bom.cables.iter().find(|c| c.role == "conductor").unwrap();
    assert_eq!(conductor.items, 3);
    let sum: f64 = bom
        .sections
        .iter()
        .map(|s| s.spans_m.iter().sum::<f64>())
        .sum();
    assert!((conductor.length_m - sum).abs() < 1e-9);
    let jumper = bom.cables.iter().find(|c| c.role == "jumper").unwrap();
    let j = &line.jumpers[0];
    let chord = dist(
        line.wire_point(j.from.point().unwrap()).unwrap().position,
        line.wire_point(j.to.point().unwrap()).unwrap().position,
    );
    assert!((jumper.length_m - (chord + 8.0 * 3.5 * 3.5 / (3.0 * chord))).abs() < 1e-9);
}

/// Bundles multiply wire lengths and dampers and get spacers.
#[test]
fn bundles_multiply() {
    let mut line = typed_line();
    line.sections[1].bundle = 2;
    line.sections[1].bundle_spacing = Some(0.4);
    let hw = cost().hardware;
    let bom = bill_of_materials(&line, &library(), &hw);
    let s2 = bom.sections.iter().find(|s| s.section == "S2").unwrap();
    assert_eq!(s2.bundle, 2);
    // Spans of 306, 331, 301, 316 m with a spacer every 70 m: 4 + 4 + 4 + 4.
    let spacers = bom.hardware.iter().find(|h| h.item == "spacer").unwrap();
    assert_eq!(spacers.count, 16);
    let dampers = bom.hardware.iter().find(|h| h.item == "damper").unwrap();
    assert_eq!(dampers.count, 20 + 8);
}

#[test]
fn estimate_prices_and_lists_missing() {
    let line = typed_line();
    let mut c = cost();
    let bom = bill_of_materials(&line, &library(), &c.hardware);
    let e = CostEstimate::new(bom.clone(), Some(&c));
    assert!(e.missing.is_empty(), "{:?}", e.missing);
    // Structures: supply + foundations + erection.
    let structures: f64 = e
        .lines
        .iter()
        .filter(|l| ["structures", "foundations", "erection"].contains(&l.category.as_str()))
        .filter_map(|l| l.amount)
        .sum();
    let by_hand = 30000.0
        + 9000.0
        + 3000.0
        + 2.0 * (14000.0 + 5000.0 + 3000.0)
        + (26000.0 + 8000.0 + 5000.0)
        + (30000.0 + 9000.0 + 3000.0)
        + (12000.0 + 4500.0 + 3000.0)
        + (28000.0 + 8500.0 + 3000.0);
    assert!((structures - by_hand).abs() < 1e-6, "{structures}");
    let fixed = e.lines.iter().find(|l| l.category == "fixed").unwrap();
    assert_eq!(fixed.amount, Some(20000.0));
    let total: f64 = e.lines.iter().filter_map(|l| l.amount).sum();
    assert_eq!(e.total, total);

    c.structures.retain(|s| s.structure_type != "type-05");
    c.cables.clear();
    let e = CostEstimate::new(bom.clone(), Some(&c));
    assert_eq!(
        e.missing,
        vec![
            "structures: type-05".to_owned(),
            "wire: acsr-drake-26-7 (conductor)".to_owned(),
            "wire: acsr-drake-26-7 (jumper)".to_owned()
        ]
    );

    // Outputs: text, CSV (one row per line, a total), JSON.
    let e = CostEstimate::new(bom.clone(), Some(&cost()));
    let text = e.text();
    assert!(
        text.contains("Total:") && text.contains("type-03"),
        "{text}"
    );
    let csv = e.csv();
    let rows = rows_of(&csv);
    assert_eq!(rows.len(), 1 + e.lines.len() + 1);
    assert!(rows.last().unwrap().starts_with("total,"));
    let json = serde_json::to_string(&e).unwrap();
    assert!(json.contains("\"currency\":\"EUR\""));

    // Without a cost file: quantities only.
    let q = CostEstimate::new(bom, None);
    assert!(!q.priced && q.missing.is_empty() && q.total == 0.0);
    assert!(!q.text().contains("Total"));
}

#[test]
fn shipped_example_cost_file_reads() {
    let c = cost();
    assert_eq!(c.currency, "EUR");
    assert_eq!(c.structure_total("type-03", None), Some(39000.0));
}

/// The wire lengths per section (decided 2026-12-02, for grouping them
/// into drums): each section's first and last structure, per wire = the
/// sum of its spans, total = per wire × wires; summed per cable and role
/// in the line's order they give the totals bit for bit (the same sums in
/// the same order); the jumper on its own row; the CSV and text list them.
#[test]
fn lengths_per_section_sum_to_the_totals() {
    let mut line = typed_line();
    line.sections[1].bundle = 2;
    let bom = bill_of_materials(&line, &library(), &cost().hardware);
    assert_eq!(bom.sections.len(), line.sections.len());
    for (s, sec) in bom.sections.iter().zip(&line.sections) {
        assert_eq!(s.section, sec.id);
        assert_eq!(s.from, sec.points.first().unwrap().structure);
        assert_eq!(s.to, sec.points.last().unwrap().structure);
        assert_eq!(s.role, "conductor");
        assert_eq!(
            s.length_per_wire_m.to_bits(),
            s.spans_m.iter().sum::<f64>().to_bits()
        );
        assert_eq!(
            s.length_m.to_bits(),
            (s.length_per_wire_m * f64::from(s.bundle)).to_bits()
        );
    }
    assert_eq!(bom.sections[1].bundle, 2);
    for c in &bom.cables {
        let mut sum = 0.0;
        if c.role == "jumper" {
            for j in bom.jumpers.iter().filter(|j| j.cable == c.cable) {
                sum += j.length_m;
            }
        } else {
            for s in &bom.sections {
                if s.cable == c.cable && s.role == c.role {
                    sum += s.length_m;
                }
            }
        }
        assert_eq!(
            sum.to_bits(),
            c.length_m.to_bits(),
            "{} {}",
            c.cable,
            c.role
        );
    }
    let j = &bom.jumpers[0];
    assert_eq!(j.jumper, line.jumpers[0].id);
    assert_eq!(j.method, "chord and sag");
    assert_eq!(Some(j.from.as_str()), line.jumpers[0].from.structure());

    let csv = bom.wires_csv();
    let mut rows = rows_of(&csv).into_iter();
    assert_eq!(rows.next(), Some(WIRES_CSV_HEADER));
    let rows: Vec<Vec<&str>> = rows.map(|r| r.split(',').collect()).collect();
    assert!(rows.iter().all(|r| r.len() == 18), "{csv}");
    assert_eq!(
        rows.len(),
        bom.sections.len() + bom.jumpers.len() + bom.cables.len()
    );
    let s2 = rows
        .iter()
        .find(|r| r[0] == "section" && r[1] == "S2")
        .unwrap();
    assert_eq!(s2[6], "4");
    assert_eq!(s2[7], "2");
    assert_eq!(s2[11], "given");
    let total = rows
        .iter()
        .find(|r| r[0] == "total" && r[5] == "conductor")
        .unwrap();
    let conductor = bom.cables.iter().find(|c| c.role == "conductor").unwrap();
    assert_eq!(total[9].parse::<f64>().unwrap(), conductor.length_m);

    // No allowance: the order lengths empty.
    assert!(rows.iter().all(|r| r[13].is_empty() && r[14].is_empty()));
    let text = CostEstimate::new(bom.clone(), None).text();
    assert!(text.contains("Wire lengths per section"), "{text}");
    assert!(text.contains(CUT_LENGTHS_NOTE), "{text}");
    assert!(!text.contains("order total m"), "{text}");
    assert!(text.contains(&format!("jumper {}", j.jumper)), "{text}");
}

/// A section that cannot be solved: its chords, marked as an estimate in
/// the CSV and the text.
#[test]
fn chord_lengths_are_flagged_as_an_estimate() {
    let line = typed_line();
    let bom = bill_of_materials(&line, &ohl_cables::Library::default(), &cost().hardware);
    let s1 = bom.sections.iter().find(|s| s.section == "S1").unwrap();
    assert!(s1.estimate());
    let csv = bom.wires_csv();
    let row = csv.lines().find(|r| r.starts_with("section,S1,")).unwrap();
    assert!(row.ends_with(",chord,yes,,,,,"), "{row}");
    assert!(bom.wires_text().contains("chord (estimate)"));
}

fn order(text: &str) -> cost::Order {
    CostData::from_toml(text).unwrap().order
}

/// The shipped wire library with `max_length` given to the example
/// conductor (wire library version 4).
fn library_with_max_length(max: &str) -> ohl_cables::Library {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables");
    let mut lib = ohl_cables::Library::default();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "ohlw") {
            let text = std::fs::read_to_string(&p)
                .unwrap()
                .replace("version = 1\n", "version = 4\n")
                .replace(
                    "id = \"acsr-drake-26-7\"\n",
                    &format!("id = \"acsr-drake-26-7\"\nmax_length = \"{max}\"\n"),
                );
            lib.add_toml(&p, &text).unwrap();
        }
    }
    assert!(lib.skipped().is_empty(), "{:?}", lib.skipped());
    lib
}

/// The stringing allowance (2026-12-02), by hand: per wire, cut × (1 +
/// p / 100) + 2 × tail; a jumper the percentage only; the totals per wire
/// × wires, summed per wire type and role. The cut lengths stay the same
/// bit for bit; without an allowance (an `[order]` with only a drum
/// length) the bill is the same bit for bit as before, no order length.
#[test]
fn order_lengths_by_hand_and_cut_lengths_unchanged() {
    let mut line = typed_line();
    line.sections[1].bundle = 2;
    let hw = cost().hardware;
    let plain = bill_of_materials(&line, &library(), &hw);
    // An [order] without an allowance: nothing added, bit for bit.
    let none = bill_of_materials_ordered(
        &line,
        &library(),
        &hw,
        &order("[[order.cable]]\nid = \"other\"\nmax_length = \"1 km\""),
    );
    assert_eq!(none, plain);
    assert!(none.allowances.is_empty() && none.drums.is_none());
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("order_length") && !json.contains("drums"));

    let o = order("[order]\ntail = \"15 m\"\nallowance_percent = 2.0");
    let bom = bill_of_materials_ordered(&line, &library(), &hw, &o);
    for (a, b) in bom.sections.iter().zip(&plain.sections) {
        assert_eq!(a.length_per_wire_m.to_bits(), b.length_per_wire_m.to_bits());
        assert_eq!(a.length_m.to_bits(), b.length_m.to_bits());
        let per = a.length_per_wire_m * 1.02 + 30.0;
        assert!((a.order_length_per_wire_m.unwrap() - per).abs() < 1e-9);
        assert!((a.order_length_m.unwrap() - per * f64::from(a.bundle)).abs() < 1e-9);
    }
    let s2 = bom.sections.iter().find(|s| s.section == "S2").unwrap();
    assert_eq!(
        s2.order_length_m,
        Some(s2.order_length_per_wire_m.unwrap() * 2.0)
    );
    let j = &bom.jumpers[0];
    assert!((j.order_length_per_wire_m.unwrap() - j.length_per_wire_m * 1.02).abs() < 1e-12);
    for (a, b) in bom.cables.iter().zip(&plain.cables) {
        assert_eq!(a.length_m.to_bits(), b.length_m.to_bits());
    }
    let conductor = bom.cables.iter().find(|c| c.role == "conductor").unwrap();
    let sum: f64 = bom.sections.iter().map(|s| s.order_length_m.unwrap()).sum();
    assert_eq!(conductor.order_length_m, Some(sum));
    assert_eq!(bom.allowances["acsr-drake-26-7"].tail_m, 15.0);

    // The CSV's last two columns, the text's two columns and its note.
    let csv = bom.wires_csv();
    let row = csv.lines().find(|r| r.starts_with("section,S2,")).unwrap();
    let cells: Vec<&str> = row.split(',').collect();
    assert_eq!(
        cells[14].parse::<f64>().unwrap(),
        s2.order_length_m.unwrap()
    );
    let total = csv
        .lines()
        .find(|r| r.starts_with("total,") && r.contains(",conductor,"))
        .unwrap();
    assert_eq!(
        total.split(',').nth(14).unwrap().parse::<f64>().unwrap(),
        sum
    );
    let text = bom.wires_text();
    assert!(text.contains(ORDER_LENGTHS_NOTE), "{text}");
    assert!(text.contains("order total m"), "{text}");
    assert!(
        text.contains("stringing allowance of acsr-drake-26-7: 15 m"),
        "{text}"
    );

    // Priced by the cut length (default), or by the order length.
    let mut c = cost();
    c.order = o.clone();
    let e = CostEstimate::new(bom.clone(), Some(&c));
    let wire = e
        .lines
        .iter()
        .find(|l| l.category == "wire" && l.item == "acsr-drake-26-7 (conductor)")
        .unwrap();
    assert_eq!(wire.quantity, conductor.length_m);
    assert_eq!(wire.order_quantity, Some(sum));
    let stringing = e
        .lines
        .iter()
        .find(|l| l.category == "stringing" && l.item == "acsr-drake-26-7 (conductor)")
        .unwrap();
    assert_eq!(stringing.quantity, conductor.length_m);
    assert_eq!(stringing.order_quantity, Some(sum));
    c.order.price_by_order_length = true;
    let e = CostEstimate::new(bom, Some(&c));
    let wire = e
        .lines
        .iter()
        .find(|l| l.category == "wire" && l.item.starts_with("acsr-drake-26-7 (conductor)"))
        .unwrap();
    assert_eq!(wire.item, "acsr-drake-26-7 (conductor), order length");
    assert_eq!(wire.quantity, sum);
    assert_eq!(wire.amount, Some(sum * 6.2));
}

fn section(id: &str, bundle: u32, per_wire: f64) -> SectionLength {
    SectionLength {
        section: id.into(),
        cable: "w".into(),
        role: "conductor".into(),
        from: String::new(),
        to: String::new(),
        bundle,
        spans_m: vec![per_wire],
        temperature: 15.0,
        method: "given".into(),
        length_per_wire_m: per_wire,
        length_m: per_wire * f64::from(bundle),
        order_length_per_wire_m: None,
        order_length_m: None,
    }
}

/// The drum proposal on an invented case, by hand: drums of 1000 m; A one
/// wire of 600 m, B two wires of 450 m, C one wire of 2300 m (longer than
/// a drum: 1000 + 1000 + 300, two joints, flagged), jumper J 20 m.
/// First-fit decreasing: C 1/3 → drum 1, C 2/3 → drum 2, A → drum 3
/// (spare 400), B wire 1 → drum 4 (450 > 400), B wire 2 → drum 5 (not
/// with B's other wire), C 3/3 → drum 3 (spare 100), J → drum 3 (spare
/// 80). No length changed.
#[test]
fn drum_proposal_by_hand() {
    let sections = vec![
        section("A", 1, 600.0),
        section("B", 2, 450.0),
        section("C", 1, 2300.0),
    ];
    let jumpers = vec![jumper("J", 1, 20.0, None)];
    let o = order("[[order.cable]]\nid = \"w\"\nmax_length = \"1000 m\"");
    let lib = ohl_cables::Library::default();
    let p = drums::propose(&sections, &jumpers, &[], &lib, &o).unwrap();
    assert_eq!(p.limits.len(), 1);
    assert_eq!(p.limits[0].source, "cost file");
    assert_eq!(p.limits[0].lengths, "cut length");
    let on: Vec<String> = p.drums.iter().map(drums::Drum::contents).collect();
    assert_eq!(
        on,
        [
            "C wire 1 piece 1/3",
            "C wire 1 piece 2/3",
            "A wire 1; C wire 1 piece 3/3; jumper J wire 1",
            "B wire 1",
            "B wire 2",
        ]
    );
    let d3 = &p.drums[2];
    assert_eq!((d3.number, d3.used_m, d3.spare_m), (3, 920.0, 80.0));
    assert_eq!((p.drums[0].used_m, p.drums[0].spare_m), (1000.0, 0.0));
    assert_eq!(p.joints.len(), 1);
    assert!(
        p.joints[0].starts_with("section C: its wire 2300.0 m"),
        "{:?}",
        p.joints
    );
    assert!(p.joints[0].contains("3 pieces, 2 joints per wire"));
    // Every metre on a drum, once.
    let on_drums: f64 = p.drums.iter().map(|d| d.used_m).sum();
    assert_eq!(on_drums, 600.0 + 900.0 + 2300.0 + 20.0);
    let csv = p.csv();
    assert_eq!(csv.lines().next(), Some(drums::DRUMS_CSV_HEADER));
    assert_eq!(rows_of(&csv).len(), 1 + 7);
    assert!(csv.contains("\n\"# joint: section C") || csv.contains("\n# joint: section C"));
    assert!(
        csv.lines()
            .any(|r| r == "3,w,1000,section,C,1,3,3,300,920,80,yes,,"),
        "{csv}"
    );
    let text = p.text();
    assert!(text.contains(drums::PROPOSAL_NOTE) && text.contains("joint: section C"));
    // No maximum length anywhere: no proposal.
    assert!(drums::propose(&sections, &jumpers, &[], &lib, &cost::Order::default()).is_none());
}

/// The drum length from the wire library (version 4's `max_length`), by
/// the order lengths with an allowance; the cost file's replaces it for
/// the estimate, said in the output; the lengths unchanged.
#[test]
fn drum_length_from_the_wire_library_or_the_cost_file() {
    let line = typed_line();
    let hw = cost().hardware;
    let lib = library_with_max_length("3 km");
    let plain = bill_of_materials(&line, &library(), &hw);
    let bom = bill_of_materials(&line, &lib, &hw);
    assert_eq!(bom.sections, plain.sections);
    assert_eq!(bom.cables, plain.cables);
    let p = bom.drums.as_ref().unwrap();
    assert_eq!(p.limits[0].source, "wire library");
    assert_eq!(p.limits[0].max_length_m, 3000.0);
    assert!(p.joints.is_empty(), "{:?}", p.joints);
    let pieces: usize = p.drums.iter().map(|d| d.pieces.len()).sum();
    assert_eq!(pieces, bom.sections.len() + bom.jumpers.len());
    let text = CostEstimate::new(bom.clone(), None).text();
    assert!(text.contains("Drum proposal"), "{text}");
    assert!(
        text.contains("(wire library), by the cut lengths"),
        "{text}"
    );

    let o = order(
        "[order]\ntail = \"10 m\"\n[[order.cable]]\nid = \"acsr-drake-26-7\"\nmax_length = \"500 m\"",
    );
    let bom = bill_of_materials_ordered(&line, &lib, &hw, &o);
    let p = bom.drums.as_ref().unwrap();
    assert_eq!(p.limits[0].source, "cost file");
    assert_eq!(p.limits[0].replaced_m, Some(3000.0));
    assert_eq!(p.limits[0].lengths, "order length");
    assert!(!p.joints.is_empty());
    assert!(p.drums.iter().all(|d| d.used_m <= 500.0 + 1e-6));
    let on: f64 = p.drums.iter().map(|d| d.used_m).sum();
    let ordered: f64 = bom.cables.iter().map(|c| c.order_length_m.unwrap()).sum();
    assert!((on - ordered).abs() < 1e-6, "{on} {ordered}");
    assert!(
        p.text()
            .contains("cost file; the wire library's 3000.0 m replaced")
    );
}

/// A jumper of wire type `w`, `per_wire` m per wire; with `overlap` in
/// two halves (no allowance: order length = cut + overlap).
fn jumper(id: &str, bundle: u32, per_wire: f64, overlap: Option<f64>) -> JumperLength {
    let order = overlap.map(|o| per_wire + o);
    JumperLength {
        jumper: id.into(),
        cable: "w".into(),
        from: String::new(),
        to: String::new(),
        bundle,
        method: "given".into(),
        length_per_wire_m: per_wire,
        length_m: per_wire * f64::from(bundle),
        order_length_per_wire_m: order,
        order_length_m: order.map(|o| o * f64::from(bundle)),
        overlap_m: overlap,
        pieces: if overlap.is_some() { 2 } else { 1 },
        piece_length_m: order.map(|o| o / 2.0),
    }
}

/// The synthetic line's jumper given 8.0 m and the cost file's `[order]`.
fn jumper_bom(order_toml: &str, bundle: Option<u32>) -> Bom {
    let mut line = typed_line();
    line.jumpers[0].length = Some(8.0);
    line.jumpers[0].bundle = bundle;
    bill_of_materials_ordered(&line, &library(), &cost().hardware, &order(order_toml))
}

/// Jumpers in two overlapping halves (decided 2026-12-02: "Two halves
/// overlap"), by hand: a jumper of 8.0 m with an overlap of 1.0 m and 0 %
/// → two pieces of 4.5 m, order 9.0 m; with 2 % → (8.0 × 1.02 + 1.0) / 2
/// each; a 2-bundle jumper → four pieces; the cut length unchanged;
/// without an overlap the bill as before bit for bit, one piece, and the
/// note saying so; the drums pack the halves (they may share one).
#[test]
fn jumper_halves_by_hand() {
    let plain = jumper_bom("", None);
    let j = &plain.jumpers[0];
    assert_eq!((j.pieces, j.overlap_m, j.piece_length_m), (1, None, None));
    assert_eq!(j.order_length_per_wire_m, None);
    assert!(plain.jumper_overlaps.is_empty());
    assert_eq!(plain.jumper_notes(), [JUMPERS_ONE_PIECE_NOTE]);
    assert!(plain.wires_text().contains(JUMPERS_ONE_PIECE_NOTE));
    let json = serde_json::to_string(&plain).unwrap();
    assert!(
        !json.contains("overlap") && !json.contains("pieces"),
        "{json}"
    );

    let b = jumper_bom("[order]\njumper_overlap = \"1 m\"", None);
    let j = &b.jumpers[0];
    assert_eq!(j.length_per_wire_m, 8.0);
    assert_eq!(j.length_m, 8.0);
    assert_eq!(j.overlap_m, Some(1.0));
    assert_eq!(j.pieces, 2);
    assert_eq!(j.piece_length_m, Some(4.5));
    assert_eq!(j.order_length_per_wire_m, Some(9.0));
    assert_eq!(j.order_length_m, Some(9.0));
    // No stringing allowance: the sections nothing added, the jumpers'
    // total with the overlap.
    assert!(b.allowances.is_empty());
    assert!(b.sections.iter().all(|s| s.order_length_m.is_none()));
    let jumper_total = b.cables.iter().find(|c| c.role == "jumper").unwrap();
    assert_eq!(jumper_total.order_length_m, Some(9.0));
    assert!(
        b.cables
            .iter()
            .filter(|c| c.role != "jumper")
            .all(|c| c.order_length_m.is_none())
    );
    assert_eq!(b.sections, plain.sections);
    assert_eq!(b.jumper_notes(), [JUMPER_HALVES_NOTE]);
    let csv = b.wires_csv();
    let row = csv.lines().find(|r| r.starts_with("jumper,")).unwrap();
    assert!(row.ends_with(",9,9,1,2,4.5"), "{row}");
    let text = b.wires_text();
    assert!(text.contains("2 × 4.50 m"), "{text}");
    assert!(
        text.contains("jumper halves of acsr-drake-26-7: overlap 1 m"),
        "{text}"
    );
    let json = serde_json::to_string(&b).unwrap();
    assert!(
        json.contains("\"overlap_m\":1.0") && json.contains("\"pieces\":2"),
        "{json}"
    );

    let b = jumper_bom(
        "[order]\njumper_overlap = \"1 m\"\nallowance_percent = 2.0",
        None,
    );
    let j = &b.jumpers[0];
    let half = (8.0 * 1.02 + 1.0) / 2.0;
    assert!((j.piece_length_m.unwrap() - half).abs() < 1e-12);
    assert!((j.order_length_per_wire_m.unwrap() - 2.0 * half).abs() < 1e-12);

    // A 2-bundle jumper: four pieces, its own overlap per wire type.
    let b = jumper_bom(
        "[order]\njumper_overlap = \"2 m\"\n[[order.cable]]\nid = \"acsr-drake-26-7\"\n\
         jumper_overlap = \"1 m\"\nmax_length = \"3 km\"",
        Some(2),
    );
    let j = &b.jumpers[0];
    assert_eq!((j.bundle, j.pieces, j.piece_length_m), (2, 2, Some(4.5)));
    assert_eq!(j.order_length_m, Some(18.0));
    let p = b.drums.as_ref().unwrap();
    let halves: Vec<&drums::DrumPiece> = p
        .drums
        .iter()
        .flat_map(|d| &d.pieces)
        .filter(|x| x.kind == "jumper")
        .collect();
    assert_eq!(halves.len(), 4);
    assert!(halves.iter().all(|x| x.halves && x.length_m == 4.5));
    // Cut on site: all four on one drum, none a joint.
    assert!(halves.iter().all(|x| !x.joint()));
    let on: BTreeSet<usize> = p
        .drums
        .iter()
        .filter(|d| d.pieces.iter().any(|x| x.kind == "jumper"))
        .map(|d| d.number)
        .collect();
    assert_eq!(on.len(), 1);
    assert!(p.notes().contains(&drums::HALVES_NOTE));
    let csv = p.csv();
    assert!(
        csv.lines()
            .any(|r| r.contains(",jumper,J-T3-branch,2,2,2,4.5,") && r.ends_with(",overlap,,")),
        "{csv}"
    );
    assert!(p.text().contains("jumper J-T3-branch wire 2 half 2/2"));
}

/// Three sections of 900 m per wire in a row joined by jumpers J1 (at
/// T2) and J2 (at T3) of 8 m (decided 2026-12-02: "Also if the max length
/// can do multiple sections it's not necessary to have a cut in all
/// jumpers…").
fn three_in_a_row(bundle: u32, overlap: Option<f64>) -> (Vec<SectionLength>, Vec<JumperLength>) {
    let sections = ["A", "B", "C"]
        .iter()
        .map(|id| section(id, bundle, 900.0))
        .collect();
    let jumpers = vec![
        jumper("J1", bundle, 8.0, overlap),
        jumper("J2", bundle, 8.0, overlap),
    ];
    (sections, jumpers)
}

fn row_links() -> Vec<drums::Link> {
    vec![
        drums::Link {
            a: (0, true),
            b: (1, false),
            jumper: Some(0),
            structure: "T2".into(),
        },
        drums::Link {
            a: (1, true),
            b: (2, false),
            jumper: Some(1),
            structure: "T3".into(),
        },
    ]
}

/// By hand: on 3 000 m drums one drum, no cut: 900 + 8 + 900 + 8 + 900 =
/// 2 716 m (with 10 m tails at the chain's two ends only: 2 736 m); on
/// 2 000 m drums two: A–B with J1 (1 808 m) and C, cut at T3 with J2 in
/// two halves of 4.5 m (overlap 1 m), the halves on A–B's drum; cut at
/// every strain structure: three sections and two jumpers as before; a
/// 2-bundle: two drums per chain.
#[test]
fn wires_run_on_through_strain_structures_by_hand() {
    let lib = ohl_cables::Library::default();
    let links = row_links();
    let (sections, jumpers) = three_in_a_row(1, Some(1.0));
    let o = order("[[order.cable]]\nid = \"w\"\nmax_length = \"3000 m\"");
    let p = drums::propose(&sections, &jumpers, &links, &lib, &o).unwrap();
    assert_eq!(p.drums.len(), 1);
    assert_eq!(p.drums[0].contents(), "A–C wire 1 (through T2, T3)");
    assert_eq!(p.drums[0].used_m, 2716.0);
    let x = &p.drums[0].pieces[0];
    assert_eq!(x.sections, ["A", "B", "C"]);
    assert_eq!(x.jumpers, ["J1", "J2"]);
    assert!(p.cuts.is_empty() && p.joints.is_empty());
    assert_eq!(p.notes(), [drums::CHAINS_NOTE]);
    assert_eq!(
        p.csv().lines().nth(1),
        Some("1,w,3000,section,A,1,1,1,2716,2716,284,,C,T2;T3")
    );
    // Tails at the chain's ends only.
    let o = order("[order]\ntail = \"10 m\"\n[[order.cable]]\nid = \"w\"\nmax_length = \"3000 m\"");
    let p = drums::propose(&sections, &jumpers, &links, &lib, &o).unwrap();
    assert_eq!(p.drums.len(), 1);
    assert_eq!(p.drums[0].used_m, 2736.0);

    let o = order("[[order.cable]]\nid = \"w\"\nmax_length = \"2000 m\"");
    let p = drums::propose(&sections, &jumpers, &links, &lib, &o).unwrap();
    let on: Vec<String> = p.drums.iter().map(drums::Drum::contents).collect();
    assert_eq!(
        on,
        [
            "A–B wire 1 (through T2); jumper J2 wire 1 half 1/2; jumper J2 wire 1 half 2/2",
            "C wire 1",
        ]
    );
    assert_eq!(p.drums[0].used_m, 1808.0 + 9.0);
    assert_eq!(
        p.cuts,
        [
            "w: cut at strain structure T3 (jumper J2): A–B with jumper J2 and C would be \
             2716.0 m per wire, longer than the 2000.0 m drum; jumper J2 in two overlapping \
             halves"
        ]
    );
    assert!(p.text().contains("  cut: w: cut at strain structure T3"));
    // Without an overlap the jumper cut there is one piece.
    let (s1, j1) = three_in_a_row(1, None);
    let p1 = drums::propose(&s1, &j1, &links, &lib, &o).unwrap();
    assert_eq!(
        p1.drums[0].contents(),
        "A–B wire 1 (through T2); jumper J2 wire 1"
    );
    assert!(p1.cuts[0].ends_with("; jumper J2 one piece"));

    // Cut at every strain structure (no links): as before.
    let p = drums::propose(&s1, &j1, &[], &lib, &o).unwrap();
    let on: Vec<String> = p.drums.iter().map(drums::Drum::contents).collect();
    assert_eq!(
        on,
        [
            "A wire 1; B wire 1; jumper J1 wire 1; jumper J2 wire 1",
            "C wire 1"
        ]
    );
    assert!(p.cuts.is_empty() && p.notes().is_empty());

    // A 2-bundle: each subconductor its own chain, on its own drum.
    let (s2, j2) = three_in_a_row(2, None);
    let o = order("[[order.cable]]\nid = \"w\"\nmax_length = \"3000 m\"");
    let p = drums::propose(&s2, &j2, &links, &lib, &o).unwrap();
    let on: Vec<String> = p.drums.iter().map(drums::Drum::contents).collect();
    assert_eq!(
        on,
        ["A–C wire 1 (through T2, T3)", "A–C wire 2 (through T2, T3)"]
    );
}

/// A section alone longer than a drum is never chained: full drums and
/// the rest, its joint flagged, the cut at the strain structure listed.
#[test]
fn a_section_longer_than_a_drum_is_not_chained() {
    let lib = ohl_cables::Library::default();
    let sections = vec![
        section("A", 1, 2500.0),
        section("B", 1, 900.0),
        section("C", 1, 900.0),
    ];
    let jumpers = vec![jumper("J1", 1, 8.0, None), jumper("J2", 1, 8.0, None)];
    let o = order("[[order.cable]]\nid = \"w\"\nmax_length = \"2000 m\"");
    let p = drums::propose(&sections, &jumpers, &row_links(), &lib, &o).unwrap();
    let on: Vec<String> = p.drums.iter().map(drums::Drum::contents).collect();
    assert_eq!(
        on,
        [
            "A wire 1 piece 1/2",
            "B–C wire 1 (through T3); jumper J1 wire 1",
            "A wire 1 piece 2/2"
        ]
    );
    assert_eq!(p.joints.len(), 1);
    assert_eq!(
        p.cuts,
        [
            "w: cut at strain structure T2 (jumper J1): section A alone is longer than the \
             2000.0 m drum; jumper J1 one piece"
        ]
    );
}

/// The links of a line (2026-12-02): the synthetic line's jumper joins a
/// wire point S1 passes through (no link); with S1 ending at T3 it joins
/// S1's end to S3's start: one link at T3, and the drums chain them
/// unless the cost file cuts at every strain structure.
#[test]
fn continuations_follow_the_jumpers() {
    let line = typed_line();
    let hw = cost().hardware;
    let bom = bill_of_materials(&line, &library(), &hw);
    assert!(drums::continuations(&line, &bom.sections, &bom.jumpers).is_empty());
    let mut line = typed_line();
    line.sections[0].points.truncate(3);
    let bom = bill_of_materials(&line, &library(), &hw);
    let links = drums::continuations(&line, &bom.sections, &bom.jumpers);
    assert_eq!(
        links,
        [drums::Link {
            a: (2, false),
            b: (0, true),
            jumper: Some(0),
            structure: "T3".into(),
        }]
    );
    let lib = library_with_max_length("5 km");
    let chained = bill_of_materials(&line, &lib, &hw);
    let p = chained.drums.as_ref().unwrap();
    assert!(
        p.drums
            .iter()
            .any(|d| d.contents().contains("S1–S3 wire 1 (through T3)")),
        "{}",
        p.text()
    );
    // The per-section table unchanged.
    assert_eq!(chained.sections, bom.sections);
    assert_eq!(chained.jumpers, bom.jumpers);
    let cut = bill_of_materials_ordered(
        &line,
        &lib,
        &hw,
        &order("[order]\ncut_at_every_strain_structure = true"),
    );
    let p = cut.drums.as_ref().unwrap();
    let pieces: usize = p.drums.iter().map(|d| d.pieces.len()).sum();
    assert_eq!(pieces, cut.sections.len() + cut.jumpers.len());
    assert!(
        p.drums
            .iter()
            .flat_map(|d| &d.pieces)
            .all(|x| x.through.is_empty())
    );
}
