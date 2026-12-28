// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Bill of materials › Parts › **Equipment** (2026-12-27): what is fixed to
//! the line's structures beside their strings (`[[equipment]]` of their
//! types), counted by name and weight ([`ohl_bom::equipment`]). Always of the
//! line as it is: nothing is solved or read for it.

use eframe::egui;
use ohl_bom::equipment::{EquipmentCount, notes};

use crate::check_ui::{Cell, Col, Row};
use crate::model::Model;
use crate::selection::Selection;

/// The page and section of the user guide.
pub const HELP: (&str, &str) = ("user-guide/bom-and-cost", "equipment");

/// What *Show: Equipment* does, on hover.
pub const HOW: &str = "The equipment fixed to the structures (Loads, Equipment, in OHL-Structure), \
counted by name and weight. No parts library needed. Not in the exchange file and not compared \
with another line.";

/// The line, its libraries, the route (none: the whole line), per structure.
type Key = ([u64; 2], Option<String>, bool);

/// The table's part of the window of the bill of parts.
#[derive(Default)]
pub struct EquipmentBill {
    /// What is shown, by what it was counted for; per structure one entry
    /// for each.
    counted: Option<(Key, Vec<EquipmentCount>, Vec<String>)>,
    rows: crate::check_ui::CachedRows<Key>,
}

impl EquipmentBill {
    /// Counted for `route` of the line as it is now (kept until the line, its
    /// types or what is asked for change), and what is said of it.
    pub fn counted(
        &mut self,
        model: &Model,
        route: Option<&str>,
        per_structure: bool,
    ) -> (&[EquipmentCount], &[String]) {
        let key: Key = (
            [model.line_version, model.revisions.libraries],
            route.map(str::to_owned),
            per_structure,
        );
        if self.counted.as_ref().is_none_or(|c| c.0 != key) {
            let on = model.type_index.on_line(&model.line);
            let routes = route.map(|r| (r, model.line.structure_routes()));
            let of: Vec<&ohl_line::Structure> = (model.line.structures.iter())
                .filter(|s| !on.on(&s.id).is_empty())
                .filter(|s| {
                    routes.as_ref().is_none_or(|(r, of)| {
                        of.get(s.id.as_str())
                            .is_some_and(|all| all.iter().any(|x| x == r))
                    })
                })
                .collect();
            let all = on.count(of.iter().copied());
            let said = notes(&all);
            let shown = if per_structure {
                of.iter().flat_map(|s| on.count([*s])).collect()
            } else {
                all
            };
            self.counted = Some((key, shown, said));
        }
        let (_, shown, said) = self.counted.as_ref().expect("made above");
        (shown, said)
    }

    /// The bill; the structures of a row clicked.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        route: Option<&str>,
        per_structure: bool,
    ) -> Option<Vec<Selection>> {
        ui.weak("What is fixed to the structures beside their strings, of the line as it is.")
            .on_hover_text(HOW);
        self.counted(model, route, per_structure);
        let (key, shown, said) = self.counted.as_ref()?;
        if shown.is_empty() {
            ui.label(
                "No structure of the bill has equipment. It is typed in the structure's type: \
                 Loads, Equipment, in OHL-Structure.",
            );
            return None;
        }
        let rows = (self.rows).get_or_build(key.clone(), || rows(shown, per_structure));
        let (id, csv) = if per_structure {
            (
                "equipment-per-structure",
                "bill-of-equipment-per-structure.csv",
            )
        } else {
            ("equipment-totals", "bill-of-equipment.csv")
        };
        let clicked = crate::check_ui::ResultTable::new(id, cols(per_structure))
            .rows_kept(rows)
            .no_filter()
            .csv(csv)
            .below(80.0)
            .ui(ui)
            .and_then(|k| shown.get(k))
            .map(|c| (c.structures.iter().cloned().map(Selection::Structure)).collect());
        ui.separator();
        for n in said {
            ui.label(n);
        }
        clicked
    }
}

fn cols(per_structure: bool) -> Vec<Col> {
    let mut out = vec![
        Col::text("Equipment").tip("Its name; without one its place in the list of its type"),
        Col::num("Weight of one [kN]").tip("With its brackets; -: not given"),
        Col::num("Pieces"),
        Col::num("Weight together [kN]").tip("Not in the mass of any structure's steel"),
    ];
    if per_structure {
        out.insert(0, Col::text("Structure"));
    } else {
        out.push(Col::num("Structures").tip("How many have it (a click selects them)"));
    }
    out
}

fn rows(shown: &[EquipmentCount], per_structure: bool) -> Vec<Row> {
    (shown.iter())
        .map(|c| {
            let kn = |w: Option<f64>| {
                Cell::num(w.map(|w| w / 1000.0), 3).tip(match w {
                    Some(_) => "",
                    None => "Its weight is not given",
                })
            };
            #[allow(clippy::cast_precision_loss)]
            let (n, on) = (c.count as f64, c.structures.len() as f64);
            let mut cells = vec![
                Cell::text(&c.item),
                kn(c.weight_n),
                Cell::num(Some(n), 0),
                kn(c.weight_n.map(|w| w * n)),
            ];
            if per_structure {
                cells.insert(0, Cell::text(c.structures.join(", ")));
            } else {
                cells.push(Cell::num(Some(on), 0).tip(c.structures.join(", ")));
            }
            Row::new(cells, false)
        })
        .collect()
}
