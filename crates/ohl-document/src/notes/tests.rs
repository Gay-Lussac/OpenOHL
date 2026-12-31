// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

fn red(notes: &[&str]) -> Vec<Group> {
    grouped(&notes.iter().map(|n| (Weight::Red, *n)).collect::<Vec<_>>())
}

/// Every note is in one entry, whole, and counted once; the worst first.
#[test]
fn no_note_is_dropped_or_counted_twice() {
    let notes = [
        (Weight::Plain, "A definition"),
        (
            Weight::Red,
            "NOT ON THE SAFE SIDE: the jumpers are left out",
        ),
        (Weight::Warning, "The rule file is old"),
        (Weight::Red, "S1: NOT CHECKED: the wire did not solve"),
        (Weight::Red, "The library does not read"),
        (Weight::Red, "NOT ON THE SAFE SIDE: something quite new"),
        (Weight::Plain, "A definition"),
        (Weight::Red, "NOT CHECKED, NOT ON THE SAFE SIDE: no rule"),
        (Weight::Red, "Structure T19: usage 120 %"),
    ];
    let all = grouped(&notes);
    let said: Vec<(&str, usize)> = (all.iter())
        .map(|g| (g.category.title(), g.count()))
        .collect();
    assert_eq!(
        said,
        [
            ("Errors", 1),
            ("Limits exceeded", 1),
            ("Not checked", 2),
            ("Jumpers", 1),
            ("Other", 1),
            ("Warnings", 1),
            ("Notes", 2),
        ]
    );
    assert_eq!(all.iter().map(Group::count).sum::<usize>(), notes.len());
    for (_, n) in notes {
        assert!(all.iter().flat_map(|g| &g.entries).any(|e| e.text == n));
    }
    // One heading for all that is not on the safe side.
    let heads = headings(&notes);
    let said: Vec<(&str, usize, bool)> = (heads.iter())
        .map(|h| (h.title, h.count(), h.is_red()))
        .collect();
    assert_eq!(
        said,
        [
            ("Errors", 1, true),
            ("Limits exceeded", 1, true),
            ("Not checked", 2, true),
            ("Not on the safe side", 2, true),
            ("Warnings", 1, false),
            ("Notes", 2, false),
        ]
    );
    let types: Vec<bool> = heads.iter().map(Heading::has_types).collect();
    assert_eq!(types, [false, false, false, true, false, false]);
    let under: Vec<Group> = heads.into_iter().flat_map(|h| h.groups).collect();
    assert_eq!(under, all);
    let again = all.last().unwrap().entries[0].same_for();
    assert_eq!(again.as_deref(), Some("Said 2 times"));
}

/// A result over its limit is no error: by its words, whatever the usage of
/// others in it; one that is not checked or not on the safe side stays that.
#[test]
fn what_is_over_its_limit() {
    for (note, category) in [
        (
            "structure T19: usage on every line's loads 120 %",
            Category::Over,
        ),
        ("Structure T1: usage 100 %", Category::Error),
        ("T1: 3 members over 100 % (usage 87 %)", Category::Over),
        (
            "D1 [limit exceeded: KL/r 210 above 200 (3.4)]",
            Category::Over,
        ),
        ("The library does not read: 120 % typed", Category::Error),
        ("NOT CHECKED: a usage of 120 %", Category::NotChecked),
    ] {
        assert_eq!(super::category(note, Weight::Red), category, "{note}");
    }
    // Its heading says that it is over: the short line does not again.
    let n = "LIMIT EXCEEDED: 1 of 6 places over the limit of 5 kV/m: T2–T3 7.363 kV/m";
    assert_eq!(super::category(n, Weight::Red), Category::Over);
    assert_eq!(super::short(n), "1 of 6 places over the limit of 5 kV/m");
    let n = "structure T19: usage 120 %";
    assert_eq!(super::category(n, Weight::Plain), Category::Note);
}

/// The head line's numbers are those of the headings.
#[test]
fn the_counts_are_those_of_the_headings() {
    let notes = [
        "NOT CHECKED, NOT ON THE SAFE SIDE: no rule",
        "NOT ON THE SAFE SIDE: the jumpers are left out",
        "NOT ON THE SAFE SIDE: the wind is left out",
        "A definition",
    ];
    let said = |from: usize, to: usize| counts(&notes[from..to]);
    let (one, two) = ("1 not checked", "2 not on the safe side");
    assert_eq!(said(0, 4), Some(format!("{one}, {two}")));
    assert_eq!(said(0, 1).as_deref(), Some(one));
    assert_eq!(said(1, 3).as_deref(), Some(two));
    assert_eq!(said(3, 4), None);
}

/// A note put together of parts: its short line is of what it says and where;
/// its category may be given.
#[test]
fn a_note_told_in_parts() {
    let what = "NOT ON THE SAFE SIDE: the pad is taken as rigid; it bends";
    let note = Told {
        category: Some(Category::NotSafe(About::Methods)),
        parts: Some(Parts {
            what,
            place: "all 4 feet",
            ..Parts::default()
        }),
        ..Told::new(Weight::Red, "Bearing: the whole of it")
    };
    let open = Told {
        category: Some(Category::NotChecked),
        parts: Some(Parts {
            of: "Sliding on the base",
            what: "no answer: nothing presses on the ground there",
            place: "",
        }),
        ..Told::new(Weight::Red, "Sliding on the base: no answer: …")
    };
    let heads = headings_of(&[note, open]);
    assert_eq!(heads.len(), 2);
    assert_eq!(
        heads[0].groups[0].entries[0].short,
        "Sliding on the base: no answer: nothing presses on the ground there"
    );
    assert_eq!(
        heads[1].groups[0].category.title(),
        "The methods themselves"
    );
    let e = &heads[1].groups[0].entries[0];
    assert_eq!(e.short, "The pad is taken as rigid (all 4 feet)");
    assert_eq!(e.text, "Bearing: the whole of it");
}

/// The same said of other objects is one entry with their names; another
/// number or another word is another note.
#[test]
fn the_same_of_other_objects_is_one_entry() {
    let of = |s: &str| {
        format!(
            "{s}: NOT ON THE SAFE SIDE: the jumpers there are left out, so a distance can be smaller"
        )
    };
    let (a, b, c) = (of("T1"), of("T12"), of("Mast 3"));
    let all = red(&[&a, &b, &c]);
    assert_eq!((all.len(), all[0].entries.len(), all[0].count()), (1, 1, 3));
    let e = &all[0].entries[0];
    assert_eq!((e.text.as_str(), e.name.as_str()), (a.as_str(), "T1"));
    assert_eq!(e.same_for().as_deref(), Some("The same for T12, Mast 3"));
    assert_eq!(
        e.short,
        "T1 and 2 more: the jumpers there are left out, so a distance can be smaller"
    );
    // The whole text of each can be read from the entry.
    for (n, whole) in e.others.iter().zip([&b, &c]) {
        assert_eq!(&e.text.replacen(&e.name, n, 1), whole);
    }
    let two = |a: &str, b: &str| red(&[a, b])[0].entries.len();
    let long = "so that the distance computed there can be smaller than the real one";
    let n = |x: &str| format!("NOT ON THE SAFE SIDE: the wire hangs {x}, {long}");
    assert_eq!(two(&n("lower"), &n("higher")), 2);
    assert_eq!(two(&n("0.5 m"), &n("0.7 m")), 2);
    assert_eq!(two(&n("5"), &n("7")), 2);
    assert_eq!(two(&n("in \"wind\""), &n("in \"ice\"")), 1);
}

/// The short line says what the note is about, for whom, and is no text cut
/// off in the middle.
#[test]
fn short_lines() {
    for (note, line) in [
        (
            "NOT ON THE SAFE SIDE: the simplified method moves a wire up only. Left out: after …",
            "The simplified method moves a wire up only",
        ),
        (
            "S1: NOT CHECKED: 3 pair(s) up to 420 kV beyond the table (it ends at 380 kV): no …",
            "S1: 3 pair(s) up to 420 kV beyond the table",
        ),
        (
            "NOT ON THE SAFE SIDE for the pulls of S1: the wire goes slack for a moment. The …",
            "For the pulls of S1: the wire goes slack for a moment",
        ),
        (
            "NOT ON THE SAFE SIDE (small): \"a: b\": rebound factor 2 is not published. Left …",
            "\"a: b\": rebound factor 2 is not published",
        ),
        (
            "NOT ALL CHECKED: 2 row(s) of load case \"wind: 30°\" without a value left out (no line \
             value, no area, …): the …",
            "2 row(s) of load case \"wind: 30°\" without a value left out: the loads are too low",
        ),
        (
            "member capacities: ASCE 10-97; 40 member(s) with data assumed on the safe side; 261 \
             member(s) NOT ON THE SAFE SIDE: part of their check not done (…)",
            "261 member(s): part of their check not done, their usage may be too low",
        ),
        (
            "Case ice incomplete: section S3 not solved (did not converge) — the line's forces at \
             T2 lack its wires, the values (and the results of the case) are too low; not checked.",
            "Case ice incomplete: the line's forces lack wires that did not solve",
        ),
        (
            "NOT ON THE SAFE SIDE: section(s) S1, S2, S3, S4, S5 are joined to another; …",
            "Section(s) S1, S2 and 3 more are joined to another",
        ),
        (
            "NOT CHECKED: section(s) S1, S2, S3, S4 and S5 are joined to another; …",
            "Section(s) S1, S2 and 3 more are joined to another",
        ),
        (
            "STRINGS WITHOUT A WIND AREA, NOT ON THE SAFE SIDE: the string(s) T1 S1, T1 S11, T2 \
             S1, T2 S11, T4 S1 and 5 more have no wind area and are computed as standing out …",
            "Strings without a wind area: T1 S1, T1 S11 and 8 more",
        ),
        (
            "STRINGS WITHOUT A WEIGHT, NOT ON THE SAFE SIDE: the string(s) T3 S2 have no …",
            "Strings without a weight: T3 S2",
        ),
        (
            "NOT CHECKED: rule \"Ground at 80 °C\": no ground under 4 spans: S1 span 4, …",
            "Rule \"Ground at 80 °C\": no ground under 4 spans",
        ),
        (
            "warning: NOT ON THE SAFE SIDE: the structures rigid in the wire solve — a …",
            "The structures rigid in the wire solve",
        ),
        (
            "• not taken by the groups of 2 structure(s): T2, T3",
            "Not taken by the groups of 2 structure(s)",
        ),
        (
            "• structure L1-T86 and 20 more: shared with line(s) L3 (18 case(s) of every line)",
            "Structure L1-T86 and 20 more: shared with line(s) L3",
        ),
        (
            "They may be stale: the file knows nothing of the network after 2026-12-29 — …",
            "The other lines may be stale: changes on the network since the export are not in them",
        ),
        (
            "\"wind\": not solved: section S1 not solved: no usable solution: 1703 m of its 3085 m \
             of wire are missing in it. The wire solved hangs higher than …",
            "\"wind\": section S1 not solved: 1703 m of its 3085 m of wire are missing in it",
        ),
        (
            "S1: NOT CHECKED: not solved: no usable solution: 1703 m of its 3085 m of wire are \
             missing in it. The wire solved hangs higher than …",
            "S1: not solved: 1703 m of its 3085 m of wire are missing in it",
        ),
        ("NOT CHECKED", "NOT CHECKED"),
    ] {
        assert_eq!(short(note), line);
    }
    let long = "word ".repeat(60);
    assert!(short(&long).ends_with("word…") && short(&long).chars().count() <= SHORT);
}

/// How many jumpers lack their own pull in the loads, and how much.
#[test]
fn jumpers_without_their_own_pull_are_counted() {
    let note = |named: &str| {
        short(&format!(
            "NOT ON THE SAFE SIDE for the loads at the ends of the jumpers below: estimated, … \
             Unsafe: … Safe: \"The jumper's own pull\" (Project › Criteria). {named}"
        ))
    };
    let sized = "Missing at an end, with the ends where they are (less where they give way): \
                 J1: 37.4 kN (3.360 m of wire, in \"ice, still\")";
    let harder = "J8 (in \"wind\": it would pull harder than its wire's rated strength, 140 kN. \
                  Look at its length first)";
    for (named, line) in [
        (sized.to_owned(), ": 1 jumper, up to 37 kN"),
        (
            format!("{sized}, J2: 5.0 kN (2.100 m of wire, in \"a\"). Without a size: {harder}"),
            ": 3 jumpers, up to 37 kN; 1 more than its wire holds",
        ),
        (
            format!(
                "Without a size: J5, J6 (in \"a\": not solved), J7, {harder}. Also: J9, and 4 more"
            ),
            ": 9 jumpers; 2 more than their wires hold",
        ),
        ("J1, J2".to_owned(), ": 2 jumpers"),
    ] {
        assert_eq!(
            note(&named),
            format!("Jumper pull missing in the loads{line}")
        );
    }
}
