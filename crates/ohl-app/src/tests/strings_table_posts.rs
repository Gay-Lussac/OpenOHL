// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A post insulator's exit angle, exit direction and deflection in the
//! Strings table, and the deflection in the Insulator assemblies table
//! (2026-12-30). Every value INVENTED.

use super::strings_deleted_assembly::{POST, assemblies, on_assemblies, project};
use super::strings_table_library::{applied, string};
use crate::tables::{TableKind, TablePage};
use ohl_structures::insulators::PostDeflection;

const K: TableKind = TableKind::Strings;
const KEY: &str = "T2\tS1";

/// The entry's deflection is shown dimmed and stays the entry's; the clamp's
/// direction typed is the string's own, which is then a post itself.
#[test]
fn an_exit_direction_typed_leaves_the_deflection_its_entrys() {
    let m = project("table-post-exit", &assemblies(), on_assemblies);
    let rows = K.rows(&m, 0);
    let row = rows.iter().find(|r| r.key == KEY).unwrap();
    for (column, shown) in [
        ("deflection mm", "25"),
        ("deflection load N", "5000"),
        ("exit direction °", ""),
    ] {
        let c = K.column(column);
        assert_eq!(row.cells[c].trim_end_matches(".00"), shown, "{column}");
        assert_eq!(row.defaulted[c], !shown.is_empty(), "{column}");
    }
    let line = applied(
        &m,
        &[
            (KEY, "exit direction °", "-90"),
            (KEY, "exit angle °", "-15"),
        ],
    )
    .unwrap();
    let x = string(&line, KEY);
    assert_eq!(x.insulator.as_deref(), Some(POST));
    assert_eq!(
        (x.post, x.exit_direction_deg, x.exit_angle_deg),
        (true, Some(270.0), Some(-15.0))
    );
    assert_eq!(x.deflection, None);
    let (types, library) = m.types.as_ref().unwrap();
    let line = line.resolve(types, library).unwrap();
    let (by, under) = (0.025, 5000.0);
    assert_eq!(
        string(&line, KEY).deflection,
        Some(PostDeflection { by, under })
    );
}

/// The deflection typed is the string's own: both values, on a post only;
/// emptied, it goes.
#[test]
fn a_deflection_typed_takes_both_values() {
    let m = project("table-post-deflection", &assemblies(), on_assemblies);
    let (mm, load) = ("deflection mm", "deflection load N");
    let line = applied(&m, &[(KEY, mm, "30"), (KEY, load, "4000")]).unwrap();
    let given = string(&line, KEY).deflection.unwrap();
    assert!((given.by - 0.03).abs() < 1e-12 && given.under == 4000.0);
    let half = applied(&m, &[(KEY, mm, "30")]).err().unwrap();
    assert!(half.contains("give both or none"), "{half}");
    let hung = applied(&m, &[("T1\tS1", mm, "30"), ("T1\tS1", load, "4000")]);
    assert!(hung.err().unwrap().contains("for a post insulator"));

    let own = |line: &mut ohl_line::Line| {
        on_assemblies(line);
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        let x = s.strings.iter_mut().find(|x| x.label == "S11").unwrap();
        let (by, under) = (0.1 * 0.3, 4000.1);
        x.deflection = Some(PostDeflection { by, under });
    };
    let m = project("table-post-own-deflection", &assemblies(), own);
    let key = "T2\tS11";
    // (Another cell changed: to the bit.)
    let line = applied(&m, &[(key, "weight N", "1500")]).unwrap();
    let (by, under) = (0.1 * 0.3, 4000.1);
    assert_eq!(
        string(&line, key).deflection,
        Some(PostDeflection { by, under })
    );
    let line = applied(&m, &[(key, mm, ""), (key, load, "")]).unwrap();
    assert_eq!(string(&line, key).deflection, None);
}

/// The Insulator assemblies table: changed and emptied, one value alone
/// refused; another cell changed leaves it to the bit.
#[test]
fn the_assemblies_table_changes_a_posts_deflection() {
    let m = project("table-assembly-deflection", &assemblies(), on_assemblies);
    let k = TableKind::Insulators;
    let written = |cells: &[(&str, &str)]| {
        let mut page = TablePage::default();
        let row = page.edits.entry(POST.to_owned()).or_default();
        for (column, text) in cells {
            row.insert(k.column(column), (*text).to_owned());
        }
        let changes = k.changes(&m, 0, &k.rows(&m, 0), &page)?;
        Ok::<_, String>(changes.library[0].1.clone().unwrap())
    };
    let text = written(&[("deflection", "30"), ("deflection load", "4000")]).unwrap();
    assert!(text.contains("under = \"4000 N\""), "{text}");
    let text = written(&[("weight", "1300")]).unwrap();
    assert!(text.contains("by = \"0.025 m\""), "{text}");
    let text = written(&[("deflection", ""), ("deflection load", "")]).unwrap();
    assert!(!text.contains("deflection"), "{text}");
    assert!(written(&[("deflection", "")]).is_err());
    assert!(written(&[("deflection", "0")]).is_err());
}
