// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The automatic joint layout run on a structure file (2026-11-18, stages
//! 3 and 4): the engine's plans ([`crate::joint_layout`]) written into the
//! file, the plates made, what was set marked *automatic*, and the layout
//! following later changes.
//!
//! **The record.** What the layout set is listed in one `[[generator]]`
//! of kind `joint_layout` (read by the structure application only, as the
//! body generators; the core passes it through): its settings, the joints
//! laid out, each automatic value (`ends`: member, joint, the fields;
//! `members`: a roll; `made`: a plate it made and its fields), the ends
//! whose bolts are *provisional*, the joints left for a hand detail with
//! why. The values themselves stay where they always were (`cut`,
//! `shift`, `onto`, `bolts`, `[[plate]]`): the analysis, the exports and
//! the core read them as before. A file without the record reads as
//! before.
//!
//! **A run.** For the joints asked: the automatic values taken out (and
//! the ones given by hand too when *Replace values given by hand*), the
//! members lying off what they bolt onto turned flat, each joint planned
//! from that; the joints that fit written into the file as it was (their
//! old automatic values replaced, hand values kept), the others left
//! exactly as they were, with why. Then the joint details again and the
//! clash check: a joint laid out whose members, bolts or plates run into
//! anything is taken back and listed with the clash. The same file and
//! settings give the same result: a run again changes nothing.
//!
//! **Following.** An edit that touches a laid-out joint (a member's
//! section, roll or bolts, a plate's thickness or material, a value at an
//! end, a joint moved, the record's settings) lays that joint out again
//! in the same undo step ([`follow`]): an automatic value the edit changed
//! becomes the user's (kept); no fit: the edit kept, the joint's layout
//! kept, the joint listed for a hand detail with why, said in the edit's
//! message.

use std::collections::{BTreeMap, BTreeSet};

use ohl_sections::SectionLibrary;
use ohl_structure_edit::connection_edits::{self, FieldValue};
use ohl_structures::bolts::BoltLibrary;
use ohl_structures::connections::{TypeConnection, TypePlate};
use ohl_structures::{LibraryItem, StructureType};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

use crate::joint_layout::{
    BoltArea, Join, JoinKind, JointPlan, LayoutSettings, Onto, Reach, flat_turns,
};
use crate::joint_order::JointOrder;
use crate::joints::{JointDetails, joint_details_at};
use crate::whole_roll::{EndTurn, RollWay, whole_roll};
use ohl_core::geometry::vec3::{add as add3, dot as dot3, scale as scale3, sub as sub3};

/// The record's id and kind.
pub const RECORD_ID: &str = "joint-layout";
/// The record's kind (`ohl_structure_edit::body::JOINT_LAYOUT_KIND`).
pub const RECORD_KIND: &str = ohl_structure_edit::body::JOINT_LAYOUT_KIND;

/// The record's mark of a plate made in its member's own plane, welded to
/// a flat plate (`made`; the layout's step 4, 2026-11-19): the joint details
/// seat its member on the plate's outline, lifted along the flat plate's
/// normal ([`crate::joints`]).
pub const OWN_PLANE: &str = "own_plane";

/// The record's mark of a bent plate's flat in its members' plane (`made`,
/// with [`OWN_PLANE`]; J2b, 2026-11-19): its `[plate.bend]` the layout's
/// (one changed by hand since is kept, the user's).
pub const BENT: &str = "bend";

/// The record's mark of a plate's own bolts onto the member it lies on that
/// the layout gave (`made`; a bent plate's flat on the flange, J2b): the
/// plate is then also listed among the provisional bolts as (plate, joint).
pub const HOLD: &str = "leg_bolts";
/// The record's mark of a level plate's own bolts onto its second holder
/// (L20, `[plate.also_bolts]`).
pub const ALSO: &str = "also_bolts";

/// The record's mark of a plate in its member's own plane welded to the
/// flat plate (`made`, with [`OWN_PLANE`]; L20 item 2) that puts its
/// member's axis more than the plate's thickness farther out of the flange
/// than a flat plate would — or (L28) bent once from it putting the axis
/// that far out of or nearer the flange: "axis_out=23.4", that offset's
/// size in millimetres —
/// carried into the analysis by the estimated eccentricities
/// ([`crate::eccentricities`]); without them the analysis says NOT ON THE
/// SAFE SIDE for such ends.
pub const OWN_OUT: &str = "axis_out=";

/// The record's mark of a splice the layout made (`made`, with `cover`
/// and the covers' thickness as written; step 1c, 2026-11-19).
pub const SPLICE: &str = "splice";

/// The record's mark of a plate whose outline stops short of the work
/// point (`made`; L2's follow-up, 2026-11-20): the joint details draw it
/// round its members' legs from the flange's toe over their bolts and the
/// flange under them ([`crate::joints`]), and the run writes that outline.
pub const SHORT: &str = "short";

/// The record's mark of a member end whose `onto` was given by hand and
/// kept by the layout (`ends`, "onto=D4"; O44 L2's follow-up, 2026-11-20):
/// the end laid out onto that member, or onto a plate the layout made on
/// it. The value written is the layout's (the plate's id where it goes onto
/// one); taking the run's values out puts the hand value back (unless
/// values given by hand are replaced), so a run again keeps it.
pub const ONTO_HAND: &str = "onto=";

/// An end's mark in the record: lapped onto the flange it bolts onto (O44
/// L34, lap first, [`crate::EndPlan::lapped`]) — slid along its own axis so
/// that its bolts land there, its `cut` then possibly below 0. A mark only:
/// no field of the file.
pub const LAP: &str = "lap";

/// Said in the run's note of a member turned to lie flat at its first end
/// bottom up, then out, though it lay flat at another (O44 L34,
/// decision 20, [`LayoutSettings::first_end_flat`]).
pub const FIRST_END_NOTE: &str = "turned from the end it lay flat at to lie flat at";

/// An end's mark in the record: bolted flat though its leg lies a few
/// degrees off the flange it bolts onto, pulled in by its bolts (O44 L34,
/// decision 5, [`crate::EndPlan::pulled`]) — "pulled_flat=3.4",
/// that angle in degrees. The joint details draw such an end lying flat
/// ([`crate::joints`]). A mark only: no field of the file.
pub const PULLED: &str = "pulled_flat=";

/// `f` is a mark the drawing alone reads — how an end or a plate lies —, no
/// value the layout gave. An end or a plate with no other mark is **given by
/// hand** (2026-12-21: a joint's detail copied onto another, which lies as
/// the one it was copied from): a run or an edit leaves it, marks and all,
/// unless values given by hand are replaced.
pub(crate) fn drawn_only(f: &str) -> bool {
    f == "gauge"
        || f == LAP
        || f == OWN_PLANE
        || f == SHORT
        || f.starts_with(PULLED)
        || f.starts_with(OWN_OUT)
}

/// The `onto` given by hand at member `m`'s end at joint `j` before a run
/// (the file `t`, its record `record`): the record's [`ONTO_HAND`] mark,
/// else the file's value where the record does not take it as the
/// layout's.
pub(crate) fn hand_onto(
    t: &StructureType,
    record: &LayoutRecord,
    m: &str,
    j: &str,
) -> Option<String> {
    let fields = record.ends.get(&(m.to_owned(), j.to_owned()));
    if let Some(h) = fields.and_then(|f| f.iter().find_map(|x| x.strip_prefix(ONTO_HAND))) {
        return Some(h.to_owned());
    }
    if fields.is_some_and(|f| f.contains("onto")) {
        return None;
    }
    t.connection(m, j).and_then(|c| c.onto.clone())
}

/// The fields of a member end the layout sets.
pub const END_FIELDS: [&str; 10] = [
    "cut",
    "shift",
    "onto",
    "bolts",
    "gauge_lines",
    "preset",
    "kind",
    "face",
    "shares_bolt",
    "stacked_on",
];

/// What the layout set in a file, and its settings.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutRecord {
    /// The settings of the last run (none: no run yet).
    pub settings: Option<RecordSettings>,
    /// The joints laid out.
    pub joints: BTreeSet<String>,
    /// Each member end's automatic fields: (member, joint) → fields.
    pub ends: BTreeMap<(String, String), BTreeSet<String>>,
    /// Members turned flat by the layout (their roll automatic) and the
    /// roll each had before, as written (empty: none; a run again starts
    /// from exactly it).
    pub rolled: BTreeMap<String, String>,
    /// The plates the layout made: id → its joint and its automatic
    /// fields (`thickness`, `welded_to`).
    pub made: BTreeMap<String, (String, BTreeSet<String>)>,
    /// The member ends whose bolts are provisional (the layout's).
    pub provisional: BTreeSet<(String, String)>,
    /// The joints that need a hand detail, with why (left by a run, or no
    /// longer fitting after an edit).
    pub hand: BTreeMap<String, String>,
    /// Members turned by Orient angles ([`crate::orient_angles`]): the
    /// roll each had before (as written) and as what (a leg or chord, a
    /// plan member).
    pub oriented: BTreeMap<String, (String, crate::OrientKind)>,
    /// O44 L19: the turns Orient angles set from the joints' planes
    /// ([`crate::plane_rolls`]) and not weighed yet: member → the roll it
    /// had before the turn and the roll written with it (both as written),
    /// its run's kind (`leg`, `chord`, `bracing`) and its run (the run's
    /// first member). The next layout run weighs each run's turn over every
    /// joint its members reach and keeps it only where that lays out better
    /// ([`crate::weighed_turns`]); the rows go with that run.
    pub plane_turns: BTreeMap<String, PlaneTurnRow>,
    /// O44 L25: the members weighed for an end whose outstanding leg points
    /// into the flange ([`crate::flange_turns`]): member → its roll before
    /// and with the turn, the kind (half or a quarter turn applied, a turn
    /// offered, neither helping) and the words. A turn applied keeps its
    /// roll in later runs (never turned again); a row still current is not
    /// weighed again; Lay out joints applies an offered turn when ticked.
    pub flange_turns: BTreeMap<String, crate::flange_turns::FlangeTurnRow>,
    /// O44 L28: the members whose turn L20 item 2's far-out welded plates
    /// change, decided with and without them ([`crate::own_turns`]): member
    /// → its roll before the run, the roll chosen with them and without
    /// them, which was kept and the words. The roll without them kept is
    /// held by later runs (never turned again); a row still current is not
    /// decided again.
    pub own_turns: BTreeMap<String, crate::own_turns::OwnTurnRow>,
    /// The option **estimated eccentricities** (O45, decided 2026-11-19;
    /// `estimated_eccentricities = true`, written only when on): at level
    /// 3 the analysis takes the member ends' eccentricities the layout's
    /// planner estimates ([`crate::eccentricities`]); off by default.
    pub estimated: bool,
    /// O44 L24: the code plugin's detailing practice the last run took, as
    /// it answered it (`[generator.practice]` with `source =
    /// "plugin:<plugin>/<method>"`; [`LayoutRecord::plugin_practice`]); the
    /// structure's own is its file's `[layout_practice]`. None: none.
    pub practice: Option<toml::Table>,
}

/// A turn from the joints' planes not weighed yet (O44 L19, the layout
/// record's `plane_turns`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaneTurnRow {
    /// The roll before the turn, as written (empty: none).
    pub before: String,
    /// The roll written with the turn, as written (the row counts only
    /// while the member's roll is still exactly this).
    pub with: String,
    /// Its run's kind (`leg`, `chord`, `bracing`).
    pub kind: String,
    /// Its run (the run's first member).
    pub run: String,
}

/// The settings a run is made with, as the record keeps them.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordSettings {
    /// The gap between steel, m.
    pub gap: f64,
    /// The longest pull-back, m.
    pub pull_back: f64,
    /// The shift limit, m.
    pub shift_limit: f64,
    /// The plates of a joint welded together.
    pub welded: bool,
    /// The bolt picked (a library bolt) and its diameter, m.
    pub bolt: Option<(Option<String>, f64)>,
    /// The connection preset for each member class, by name.
    pub presets: BTreeMap<String, String>,
}

/// The bolt area of connection preset `name` (its fields as a
/// connection's): its bolts (count, a library bolt or a diameter), gauge
/// lines, gauges, pitch and end distance. None: no bolts in it.
pub fn preset_area(name: &str, fields: &Table, bolts: &BoltLibrary) -> Option<BoltArea> {
    let len = |v: Option<&Item>| {
        v.and_then(Item::as_str)
            .and_then(|s| s.parse::<ohl_core::units::Length>().ok())
            .map(|l| l.si())
    };
    let b = fields.get("bolts")?;
    let get = |k: &str| -> Option<&Item> { b.get(k) };
    let count = get("count").and_then(Item::as_integer)? as u32;
    let bolt = get("bolt").and_then(Item::as_str).map(str::to_owned);
    let lib = bolt.as_deref().and_then(|id| bolts.get(id));
    let diameter = len(get("diameter")).or(lib.map(|l| l.diameter.si()))?;
    let lines = fields
        .get("gauge_lines")
        .and_then(Item::as_integer)
        .unwrap_or(1)
        .max(1) as u32;
    let gauges = fields
        .get("gauges")
        .and_then(Item::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str()?.parse::<ohl_core::units::Length>().ok())
                .map(|l| l.si())
                .collect()
        })
        .unwrap_or_default();
    Some(BoltArea {
        from: format!("preset {name}"),
        preset: Some(name.to_owned()),
        count,
        lines,
        bolt,
        diameter,
        flats: lib.and_then(|l| l.drawn()[0]),
        gauges,
        pitch: len(fields.get("pitch")),
        end: len(fields.get("end_distance")),
    })
}

/// The engine's presets by class and the fields to write, from the
/// presets named by class (`by_class`: class → name) among `all` (name,
/// fields).
pub fn presets_by_class(
    by_class: &BTreeMap<String, String>,
    all: &[(String, Table)],
    bolts: &BoltLibrary,
) -> (BTreeMap<String, BoltArea>, BTreeMap<String, Table>) {
    let mut areas = BTreeMap::new();
    let mut fields = BTreeMap::new();
    for (class, name) in by_class {
        if let Some((_, f)) = all.iter().find(|(n, _)| n == name)
            && let Some(a) = preset_area(name, f, bolts)
        {
            areas.insert(class.clone(), a);
            fields.insert(class.clone(), f.clone());
        }
    }
    (areas, fields)
}

impl RecordSettings {
    /// As the engine takes them (the presets are the application's).
    pub fn layout(&self, presets: BTreeMap<String, BoltArea>) -> LayoutSettings {
        LayoutSettings {
            gap: self.gap,
            pull_back: self.pull_back,
            shift_limit: self.shift_limit,
            presets,
            bolt: self
                .bolt
                .clone()
                .map(|(id, d)| BoltArea::picked(id, d, None)),
            welded: self.welded,
            // The structure file's, taken by the run.
            defaults: Default::default(),
            ..Default::default()
        }
    }

    /// From the engine's settings.
    pub fn of(s: &LayoutSettings) -> Self {
        Self {
            gap: s.gap,
            pull_back: s.pull_back,
            shift_limit: s.shift_limit,
            welded: s.welded,
            bolt: s.bolt.as_ref().map(|b| (b.bolt.clone(), b.diameter)),
            presets: s
                .presets
                .iter()
                .filter_map(|(c, a)| a.preset.clone().map(|n| (c.clone(), n)))
                .collect(),
        }
    }
}

impl LayoutRecord {
    /// The offset a plate the layout made in its member's own plane puts
    /// that member's axis farther out of the flange than a flat plate would
    /// (its `OWN_OUT` mark), m — plate `id`; none: no such mark (within a
    /// plate's thickness, or no such plate).
    pub fn own_out(&self, id: &str) -> Option<f64> {
        self.made.get(id).and_then(|(_, marks)| {
            marks
                .iter()
                .find_map(|m| m.strip_prefix(OWN_OUT))
                .and_then(|v| v.parse::<f64>().ok())
                .map(|mm| mm / 1000.0)
        })
    }

    /// The record of structure `t` (empty: none).
    pub fn of(t: &StructureType) -> Self {
        t.generators
            .iter()
            .find(|g| g.get("kind").and_then(toml::Value::as_str) == Some(RECORD_KIND))
            .map(Self::from_table)
            .unwrap_or_default()
    }

    fn from_table(g: &toml::Table) -> Self {
        let len = |k: &str| {
            g.get(k)
                .and_then(toml::Value::as_str)
                .and_then(|s| s.parse::<ohl_core::units::Length>().ok())
                .map(|l| l.si())
        };
        let rows = |k: &str| -> Vec<Vec<String>> {
            g.get(k)
                .and_then(toml::Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|r| {
                            r.as_array().map(|r| {
                                r.iter()
                                    .filter_map(|v| v.as_str().map(str::to_owned))
                                    .collect()
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let words = |k: &str| -> BTreeSet<String> {
            g.get(k)
                .and_then(toml::Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let settings = match (len("gap"), len("pull_back"), len("shift_limit")) {
            (Some(gap), Some(pull_back), Some(shift_limit)) => Some(RecordSettings {
                gap,
                pull_back,
                shift_limit,
                welded: g.get("plates").and_then(toml::Value::as_str) == Some("welded"),
                presets: rows("presets")
                    .into_iter()
                    .filter(|r| r.len() == 2)
                    .map(|r| (r[0].clone(), r[1].clone()))
                    .collect(),
                bolt: len("bolt_diameter").map(|d| {
                    (
                        g.get("bolt")
                            .and_then(toml::Value::as_str)
                            .map(str::to_owned),
                        d,
                    )
                }),
            }),
            _ => None,
        };
        let mut r = Self {
            settings,
            joints: words("joints"),
            rolled: rows("rolled")
                .into_iter()
                .filter(|r| r.len() == 2)
                .map(|r| (r[0].clone(), r[1].clone()))
                .collect(),
            estimated: g
                .get(crate::eccentricities::OPTION_KEY)
                .and_then(toml::Value::as_bool)
                == Some(true),
            practice: g.get("practice").and_then(toml::Value::as_table).cloned(),
            ..Default::default()
        };
        for row in rows("ends") {
            if row.len() >= 2 {
                r.ends.insert(
                    (row[0].clone(), row[1].clone()),
                    row[2..].iter().cloned().collect(),
                );
            }
        }
        for row in rows("made") {
            if row.len() >= 2 {
                r.made.insert(
                    row[0].clone(),
                    (row[1].clone(), row[2..].iter().cloned().collect()),
                );
            }
        }
        for row in rows("provisional") {
            if row.len() == 2 {
                r.provisional.insert((row[0].clone(), row[1].clone()));
            }
        }
        for row in rows("hand") {
            if row.len() == 2 {
                r.hand.insert(row[0].clone(), row[1].clone());
            }
        }
        for row in rows("plane_turns") {
            if row.len() == 5 {
                r.plane_turns.insert(
                    row[0].clone(),
                    PlaneTurnRow {
                        before: row[1].clone(),
                        with: row[2].clone(),
                        kind: row[3].clone(),
                        run: row[4].clone(),
                    },
                );
            }
        }
        for row in rows("oriented") {
            if row.len() == 3
                && let Some(k) = crate::OrientKind::parse(&row[2])
            {
                r.oriented.insert(row[0].clone(), (row[1].clone(), k));
            }
        }
        for row in rows("own_turns") {
            if row.len() == 6 {
                r.own_turns.insert(
                    row[0].clone(),
                    crate::own_turns::OwnTurnRow {
                        before: row[1].clone(),
                        with: row[2].clone(),
                        without: row[3].clone(),
                        kind: row[4].clone(),
                        words: row[5].clone(),
                    },
                );
            }
        }
        for row in rows("flange_turns") {
            if row.len() == 5 {
                r.flange_turns.insert(
                    row[0].clone(),
                    crate::flange_turns::FlangeTurnRow {
                        before: row[1].clone(),
                        with: row[2].clone(),
                        kind: row[3].clone(),
                        words: row[4].clone(),
                    },
                );
            }
        }
        r
    }

    /// Nothing recorded.
    pub fn is_empty(&self) -> bool {
        self.joints.is_empty()
            && self.ends.is_empty()
            && self.made.is_empty()
            && self.rolled.is_empty()
            && self.hand.is_empty()
            && self.oriented.is_empty()
            && self.plane_turns.is_empty()
            && self.flange_turns.is_empty()
            && self.own_turns.is_empty()
            && self.provisional.is_empty()
    }

    /// Written into `doc` (replacing the record there; none when empty).
    pub fn write(&self, doc: &mut DocumentMut) {
        let keep: Vec<Table> = doc
            .get("generator")
            .and_then(Item::as_array_of_tables)
            .map(|a| {
                a.iter()
                    .filter(|t| t.get("kind").and_then(Item::as_str) != Some(RECORD_KIND))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        doc.remove("generator");
        let mut a = ArrayOfTables::new();
        for t in keep {
            a.push(t);
        }
        if !self.is_empty() || self.settings.is_some() || self.estimated || self.practice.is_some()
        {
            let mut t = Table::new();
            t.insert("id", toml_edit::value(RECORD_ID));
            t.insert("kind", toml_edit::value(RECORD_KIND));
            if self.estimated {
                t.insert(crate::eccentricities::OPTION_KEY, toml_edit::value(true));
            }
            if let Some(s) = &self.settings {
                t.insert("gap", toml_edit::value(crate::mm_text(s.gap)));
                t.insert("pull_back", toml_edit::value(crate::mm_text(s.pull_back)));
                t.insert(
                    "shift_limit",
                    toml_edit::value(crate::mm_text(s.shift_limit)),
                );
                t.insert(
                    "plates",
                    toml_edit::value(if s.welded { "welded" } else { "bolted" }),
                );
                if let Some((id, d)) = &s.bolt {
                    if let Some(id) = id {
                        t.insert("bolt", toml_edit::value(id.as_str()));
                    }
                    t.insert("bolt_diameter", toml_edit::value(crate::mm_text(*d)));
                }
            }
            let presets: Vec<Vec<String>> = self
                .settings
                .iter()
                .flat_map(|s| &s.presets)
                .map(|(c, n)| vec![c.clone(), n.clone()])
                .collect();
            let list = |items: Vec<Vec<String>>| -> Item {
                let mut out = Array::new();
                for row in items {
                    let v: Value = if row.len() == 1 {
                        Value::from(row[0].as_str())
                    } else {
                        let mut r = Array::new();
                        for x in row {
                            r.push(x);
                        }
                        Value::Array(r)
                    };
                    out.push_formatted(v.decorated("\n  ", ""));
                }
                out.set_trailing("\n");
                out.set_trailing_comma(true);
                Item::Value(Value::Array(out))
            };
            let one = |s: &BTreeSet<String>| s.iter().map(|x| vec![x.clone()]).collect();
            if !presets.is_empty() {
                t.insert("presets", list(presets));
            }
            if !self.joints.is_empty() {
                t.insert("joints", list(one(&self.joints)));
            }
            if !self.ends.is_empty() {
                t.insert(
                    "ends",
                    list(
                        self.ends
                            .iter()
                            .map(|((m, j), f)| {
                                let mut r = vec![m.clone(), j.clone()];
                                r.extend(f.iter().cloned());
                                r
                            })
                            .collect(),
                    ),
                );
            }
            if !self.rolled.is_empty() {
                t.insert(
                    "rolled",
                    list(
                        self.rolled
                            .iter()
                            .map(|(m, r)| vec![m.clone(), r.clone()])
                            .collect(),
                    ),
                );
            }
            if !self.made.is_empty() {
                t.insert(
                    "made",
                    list(
                        self.made
                            .iter()
                            .map(|(id, (j, f))| {
                                let mut r = vec![id.clone(), j.clone()];
                                r.extend(f.iter().cloned());
                                r
                            })
                            .collect(),
                    ),
                );
            }
            if !self.provisional.is_empty() {
                t.insert(
                    "provisional",
                    list(
                        self.provisional
                            .iter()
                            .map(|(m, j)| vec![m.clone(), j.clone(), String::new()])
                            .map(|mut r| {
                                r.pop();
                                r
                            })
                            .collect(),
                    ),
                );
            }
            if !self.hand.is_empty() {
                t.insert(
                    "hand",
                    list(
                        self.hand
                            .iter()
                            .map(|(j, w)| vec![j.clone(), w.clone()])
                            .collect(),
                    ),
                );
            }
            if !self.oriented.is_empty() {
                t.insert(
                    "oriented",
                    list(
                        self.oriented
                            .iter()
                            .map(|(m, (r, k))| vec![m.clone(), r.clone(), k.as_str().to_owned()])
                            .collect(),
                    ),
                );
            }
            if !self.plane_turns.is_empty() {
                t.insert(
                    "plane_turns",
                    list(
                        self.plane_turns
                            .iter()
                            .map(|(m, r)| {
                                vec![
                                    m.clone(),
                                    r.before.clone(),
                                    r.with.clone(),
                                    r.kind.clone(),
                                    r.run.clone(),
                                ]
                            })
                            .collect(),
                    ),
                );
            }
            if !self.flange_turns.is_empty() {
                t.insert(
                    "flange_turns",
                    list(
                        self.flange_turns
                            .iter()
                            .map(|(m, r)| {
                                vec![
                                    m.clone(),
                                    r.before.clone(),
                                    r.with.clone(),
                                    r.kind.clone(),
                                    r.words.clone(),
                                ]
                            })
                            .collect(),
                    ),
                );
            }
            if !self.own_turns.is_empty() {
                t.insert(
                    "own_turns",
                    list(
                        self.own_turns
                            .iter()
                            .map(|(m, r)| {
                                vec![
                                    m.clone(),
                                    r.before.clone(),
                                    r.with.clone(),
                                    r.without.clone(),
                                    r.kind.clone(),
                                    r.words.clone(),
                                ]
                            })
                            .collect(),
                    ),
                );
            }
            if let Some(p) = &self.practice {
                t.insert("practice", practice_item(p));
            }
            a.push(t);
        }
        if !a.is_empty() {
            doc.insert("generator", Item::ArrayOfTables(a));
        }
    }
}

/// The record's `practice` table (`[generator.practice]`) as `toml_edit`
/// writes it: a table with its sub-tables (`faces`, `limits`, `plates`,
/// `bolts`).
fn practice_item(p: &toml::Table) -> Item {
    // Built afresh (no positions from another document): written after
    // the record's own keys, its sub-tables after it.
    fn value(v: &toml::Value) -> Value {
        match v {
            toml::Value::String(s) => Value::from(s.as_str()),
            toml::Value::Integer(i) => Value::from(*i),
            toml::Value::Float(f) => Value::from(*f),
            toml::Value::Boolean(b) => Value::from(*b),
            toml::Value::Datetime(d) => Value::from(d.to_string()),
            toml::Value::Array(a) => Value::Array(a.iter().map(value).collect()),
            toml::Value::Table(t) => {
                let mut x = toml_edit::InlineTable::new();
                for (k, v) in t {
                    x.insert(k, value(v));
                }
                Value::InlineTable(x)
            }
        }
    }
    fn table(p: &toml::Table) -> Table {
        let mut t = Table::new();
        for (k, v) in p {
            match v {
                toml::Value::Table(sub) => {
                    t.insert(k, Item::Table(table(sub)));
                }
                other => {
                    t.insert(k, Item::Value(value(other)));
                }
            }
        }
        t
    }
    Item::Table(table(p))
}

impl LayoutRecord {
    /// O44 L24: the code plugin's detailing practice the last run took, as
    /// it answered it (the record's `[generator.practice]`, `source =
    /// "plugin:<plugin>/<method>"`). None: none, or a table without such a
    /// source.
    pub fn plugin_practice(&self) -> Option<crate::practice::PluginAnswer> {
        let t = self.practice.as_ref()?;
        let crate::practice::PracticeSource::Plugin { plugin, method } = t
            .get("source")
            .and_then(toml::Value::as_str)
            .and_then(crate::practice::PracticeSource::parse)?
        else {
            return None;
        };
        let mut table = t.clone();
        table.remove("source");
        Some(crate::practice::PluginAnswer {
            plugin,
            method,
            table,
        })
    }

    /// The record's plugin practice set to `p` (none: none), as a run
    /// writes it.
    pub fn set_practice(&mut self, p: Option<&crate::practice::PluginAnswer>) {
        self.practice = p.map(|p| {
            let mut t = p.table.clone();
            t.insert(
                "source".into(),
                toml::Value::from(format!("plugin:{}/{}", p.plugin, p.method)),
            );
            t
        });
    }

    /// O44 L24: the detailing practice in force for structure `t` as this
    /// record knows it — the file's own `[layout_practice]` over the
    /// plugin's practice the last run took, value by value
    /// ([`crate::practice::in_force`]): for an edit's follow and the
    /// estimated eccentricities, which ask no plugin.
    pub fn practice_of(
        &self,
        t: &StructureType,
    ) -> Result<Option<crate::practice::RecordedPractice>, String> {
        crate::practice::in_force(t.layout_practice.as_ref(), self.plugin_practice().as_ref())
    }

    /// The engine's settings `s` with [`Self::practice_of`] applied; one
    /// refused: `s` with the default practice, the refusal kept for the
    /// run's notes.
    pub fn with_practice(&self, t: &StructureType, s: LayoutSettings) -> LayoutSettings {
        crate::practice::with_given(s, &self.practice_of(t))
    }
}

/// Table `t` and every table nested in it without a place in the file
/// (O44 L29): written where its parent is, in its order — a sub-table keeping
/// the place it was read at could be written before its own entry of an
/// array of tables.
fn unplace(t: &mut toml_edit::Table) {
    t.set_position(None);
    for (_, item) in t.iter_mut() {
        match item {
            Item::Table(x) => unplace(x),
            Item::ArrayOfTables(a) => {
                for x in a.iter_mut() {
                    unplace(x);
                }
            }
            _ => {}
        }
    }
}

/// The member ends of structure `t` whose bolts are provisional (the
/// layout's, until the code step chooses bolts): a tower with any stays at
/// level 3 for the joint details (decided 2026-11-18, question 6) — read by
/// the core since the third round
/// ([`ohl_structures::StructureType::provisional_bolts`], so that every
/// application and the command line give level 3).
pub fn provisional_bolts(t: &StructureType) -> Vec<(String, String)> {
    t.provisional_bolts()
}

/// One joint's outcome of a run.
#[derive(Debug, Clone, PartialEq)]
pub struct JointOutcome {
    /// The joint.
    pub joint: String,
    /// Its plan (as the engine made it).
    pub plan: JointPlan,
    /// Laid out and written (false: left as it was).
    pub written: bool,
    /// Why it was left for a hand detail (the plan's, or a clash after).
    pub hand: Vec<String>,
    /// The members turned flat for it.
    pub turned: Vec<String>,
    /// The plates written for it (ids).
    pub plates: Vec<String>,
}

impl JointOutcome {
    /// Laid out whole: written, and nothing said against it — no end left
    /// for a hand detail and (O44 L34, [`crate::not_whole`]) no plate that
    /// nothing holds, no clash left.
    pub fn whole(&self) -> bool {
        self.written && self.hand.is_empty()
    }

    /// Its reasons that are member ends left for a hand detail (the
    /// plan's, or a clash after writing): `hand` without what the look at
    /// the joint as written found (O44 L34: a plate that nothing holds, a
    /// clash left).
    pub fn ends_left(&self) -> Vec<&String> {
        self.hand
            .iter()
            .filter(|w| {
                !w.starts_with(crate::not_whole::NOT_HELD)
                    && !w.starts_with(crate::not_whole::CLASH_LEFT)
            })
            .collect()
    }
}

/// A run of the layout on a structure file.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutRun {
    /// The file after (the same text when nothing changed).
    pub text: String,
    /// Each joint asked, in the file's order.
    pub joints: Vec<JointOutcome>,
    /// Clashes at the joints asked before and after (before: 0 in a
    /// follow, [`follow`], which does not say them).
    pub clashes: (usize, usize),
    /// Notes on the run (members turned, rolls refused).
    pub notes: Vec<String>,
    /// How long it took, s.
    pub seconds: f64,
    /// The pieces in line through the joints asked that are not one part
    /// (O44 J9, D15): proposed `continuous` for the user to confirm
    /// ([`crate::in_line::confirm`]), or not and why. Never written by
    /// the run: until confirmed each piece ends at the joint (on the safe
    /// side).
    pub in_line: Vec<crate::InLine>,
    /// The leg splices proposed at the joints asked (O44 J7): pieces in
    /// line of other sections, both of a leg, proposed spliced for the
    /// user to confirm ([`crate::leg_splices::confirm`]), or not and why
    /// (the same section: [`crate::InLine::splice_bolts`] among
    /// `in_line`). Never written by the run: until confirmed each piece
    /// ends at the joint (on the safe side).
    pub splices: Vec<crate::LegSplice>,
    /// The leg pieces at the joints asked whose joints say they are turned
    /// about their axis (O44 L11, [`crate::leg_roll`]): proposed, never
    /// applied by the run (Joint details' Solve the clashes offers the turn
    /// with its effect).
    pub leg_rolls: Vec<crate::LegRoll>,
    /// O44 L19: the turns weighed by this run (from the joints' planes set
    /// by Orient angles, [`LayoutRecord::plane_turns`]): each kept only
    /// where every joint its members reach is laid out better, else taken
    /// back and offered ([`crate::weighed_turns`]); empty: none weighed.
    pub weighed: Vec<crate::weighed_turns::WeighedTurn>,
    /// O44 L30: the joints Solve the clashes after the run solved
    /// ([`LayoutSettings::solve_left`], [`crate::solve_pass`]), each with
    /// what it changed (turns and moves marked); empty: off, or none.
    pub solved: Vec<crate::solve_pass::SolvedJoint>,
    /// O44 L34 (decision 16): what an earlier layout left at the joints
    /// this run leaves (not written) — its plates and the member ends
    /// whose values it set ([`crate::earlier_layout`]); empty: none.
    pub earlier: Vec<crate::earlier_layout::EarlierLeft>,
    /// Whether [`LayoutRun::earlier`] was taken out of [`LayoutRun::text`]
    /// ([`LayoutSettings::take_out_left`], or
    /// [`crate::earlier_layout::take_out`] since); false: kept, as before.
    pub earlier_out: bool,
}

impl LayoutRun {
    /// The joints laid out (written).
    pub fn laid_out(&self) -> impl Iterator<Item = &JointOutcome> {
        self.joints.iter().filter(|j| j.written)
    }

    /// The joints left for a hand detail.
    pub fn for_hand(&self) -> impl Iterator<Item = &JointOutcome> {
        self.joints.iter().filter(|j| !j.hand.is_empty())
    }
}

/// What a run is asked to do.
#[derive(Debug, Clone)]
pub struct RunAsk<'a> {
    /// The section library.
    pub library: &'a SectionLibrary,
    /// The bolt library.
    pub bolts: &'a BoltLibrary,
    /// The settings.
    pub settings: &'a LayoutSettings,
    /// The presets' fields by class (written for an end given a preset's
    /// bolts): class → (name, fields as a connection's).
    pub preset_fields: BTreeMap<String, Table>,
    /// The joints to lay out (none: every joint).
    pub joints: Option<BTreeSet<String>>,
    /// Values given by hand replaced too.
    pub replace_hand: bool,
}

/// The layout run on `text` (a structure file) as `ask` says. O44 L19: the
/// turns from the joints' planes Orient angles set and the record lists
/// ([`LayoutRecord::plane_turns`]) weighed first, each kept only where
/// every joint it reaches is laid out better
/// ([`crate::weighed_turns::weigh_turns`], [`LayoutSettings::weigh_turns`]).
/// O44 L25: then the members left with an end whose outstanding leg points
/// into the flange laid out turned by half a turn and a quarter turn,
/// weighed so too ([`crate::flange_turns`], [`LayoutSettings::flange_half`],
/// [`LayoutSettings::flange_quarter`]). O44 L28: before those, each turn
/// the far-out welded plates (L20 item 2) change decided with and without
/// them over every joint its member reaches ([`crate::own_turns`],
/// [`LayoutSettings::own_turns_weighed`]).
pub fn lay_out(text: &str, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    lay_out_loads(text, ask, None)
}

/// [`lay_out`] with the forces of its two-plate step (L33,
/// [`crate::two_plates::after_run`]) from `loads` (none: the file's own load
/// cases).
pub fn lay_out_loads(
    text: &str,
    ask: &RunAsk<'_>,
    loads: Option<&crate::two_plates::Loads<'_>>,
) -> Result<LayoutRun, String> {
    // (O44 L34, question 56) The parts' turns as one last round.
    if ask.settings.one_part_kept && ask.settings.one_part_together {
        return parts_last_round(text, ask, loads);
    }
    lay_out_loads_with(text, ask, loads)
}

/// [`lay_out_loads`]'s work.
fn lay_out_loads_with(
    text: &str,
    ask: &RunAsk<'_>,
    loads: Option<&crate::two_plates::Loads<'_>>,
) -> Result<LayoutRun, String> {
    // (The run's repeated work kept while it lasts: [`crate::memo`].)
    let _kept = crate::memo::Scope::enter();
    // (L34, decisions 29 and 30) The names onto a level flange a few
    // degrees out of the plan's plane weighed member-wide first: the run
    // then made with those kept only.
    let weighed_near = crate::level_weighed::settle(text, ask)?;
    let near_ask;
    let (ask, near_note) = match &weighed_near {
        Some((s, note)) => {
            near_ask = RunAsk {
                settings: s,
                ..ask.clone()
            };
            (&near_ask, Some(note.clone()))
        }
        None => (ask, None),
    };
    // (L24) A detailing practice refused: said in the run's notes (the
    // default used).
    let mut run = lay_out_turns(text, ask)?;
    run.notes.extend(near_note);
    // (O49 stage 3) A bigger member where a joint needs room, where asked.
    let on = ask.settings.bigger_members;
    run = crate::bigger_members::after_run(run, ask, loads, &lay_out_turns, on)?;
    // (L34, decision 23) A plate's thickness by the checks where load
    // cases exist: the joints concerned laid out again.
    run = crate::plate_by_checks::after_run(run, ask, loads, &lay_out_turns)?;
    // (L30) Solve the clashes after the run at the joints it left not
    // whole, where asked.
    if ask.settings.solve_left {
        run = crate::solve_pass::after_run(run, ask)?;
    }
    // (L33) A second plate where an end fails by the bolt shear at it.
    run = crate::two_plates::after_run(run, ask, loads)?;
    // (L34 step 1) Honest counts: a joint written with a plate that nothing
    // holds or with a clash left is not whole — looked at last, as written.
    run = crate::not_whole::after_run(run, ask)?;
    // (L34, question 77) The crossing bolts where two runs cross, where
    // asked: written, said, the joints not counted whole.
    run = crate::crossing_bolt::after_run(run, ask)?;
    // (L34, decision 16) What an earlier layout left at the joints this
    // run leaves: listed; taken out where asked, said.
    run = crate::earlier_layout::after_run(run, ask)?;
    if let Some(n) = &ask.settings.practice_refused {
        run.notes.insert(0, n.clone());
    }
    // (L29) The plates the practice's thickness rules made thicker: said.
    let thicker = run
        .laid_out()
        .flat_map(|o| &o.plan.notes)
        .filter(|n| n.contains(crate::practice::THICKER_MARK))
        .count();
    if let Some(n) = crate::practice::thicker_run_note(thicker) {
        run.notes.push(n);
    }
    // (L29, L24's decision 4) The run's own gap, pull-back and
    // shift where they go beyond the practice given: said, kept.
    if let Some(n) = crate::practice::beyond_note(ask.settings) {
        run.notes.push(n);
    }
    Ok(run)
}

/// (O44 L34, question 56, decided 2026-12-05: "Ok with recommendations")
/// [`LayoutSettings::one_part_together`] made right. The run **without**
/// the parts' turns first; what it writes at each joint is the floor
/// (the ends laid out, the clashes left, whole or not). Then the parts'
/// turns as **one last round** on the file it wrote: only the joints of
/// the parts a turn may help (a piece lying off and not turned alone, or
/// left where half a turn may clear it) planned again (a run asked for
/// those joints, the parts' turns on — the rest of the file as the first
/// run wrote it); a part whose turn leaves a joint of its pieces below
/// the floor (fewer ends, more clashes, or no longer whole) is taken back
/// and the round made again on the joints of the parts it turned, less
/// those taken back — at most [`PART_ROUNDS`] rounds,
/// else the first run as it is. No joint is written worse than without
/// the rule. Each said in the run's notes.
fn parts_last_round(
    text: &str,
    ask: &RunAsk<'_>,
    loads: Option<&crate::two_plates::Loads<'_>>,
) -> Result<LayoutRun, String> {
    // (Both runs share the repeated work: [`crate::memo`].)
    let _kept = crate::memo::Scope::enter();
    let off = LayoutSettings {
        one_part_together: false,
        ..ask.settings.clone()
    };
    let r0 = lay_out_loads_with(
        text,
        &RunAsk {
            settings: &off,
            ..ask.clone()
        },
        loads,
    )?;
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), &r0.text)
        .map_err(|e| e.message)?;
    let parts = parts_of(&t);
    let nodes: BTreeMap<&str, &[String; 2]> = t
        .members
        .iter()
        .map(|m| (m.id.as_str(), &m.nodes))
        .collect();
    let asked = |j: &String| ask.joints.as_ref().is_none_or(|a| a.contains(j));
    // The parts a turn of the whole part may help, by the words the run's
    // own turns answer: a piece said to lie off what it bolts onto and not
    // turned alone (one part), or left at a joint for what a half turn may
    // clear ([`half_turn_asked`]) — only their joints are planned again.
    let left: BTreeSet<&str> = r0
        .notes
        .iter()
        .filter(|n| n.contains("not turned alone"))
        .filter_map(|n| {
            n.split_once(": lies off what it bolts onto")
                .map(|(m, _)| m)
        })
        .chain(
            r0.joints
                .iter()
                .flat_map(|o| o.plan.hand.iter())
                .filter_map(|h| h.split_once(": "))
                .filter(|(_, why)| half_turn_asked(why, ask.settings))
                .map(|(m, _)| m),
        )
        .collect();
    let mut cands: Vec<&Vec<String>> = parts
        .iter()
        .filter(|p| p.iter().any(|m| left.contains(m.as_str())))
        .collect();
    let joints_of = |ps: &[&Vec<String>]| -> BTreeSet<String> {
        ps.iter()
            .flat_map(|p| p.iter())
            .filter_map(|m| nodes.get(m.as_str()))
            .flat_map(|n| n.iter())
            .filter(|j| asked(j))
            .cloned()
            .collect()
    };
    let floor: BTreeMap<&str, (usize, usize, bool)> = r0
        .joints
        .iter()
        .map(|o| (o.joint.as_str(), part_floor_of(o)))
        .collect();
    let roll0: BTreeMap<&str, String> = t
        .members
        .iter()
        .map(|m| (m.id.as_str(), format!("{:?}", m.roll)))
        .collect();
    // (Those given taken back already, then those this round takes back.)
    let mut back: Vec<String> = ask.settings.parts_not_turned.clone();
    let given = back.len();
    // (O44 L34, question 62, [`LayoutSettings::parts_turn_first`]) Each
    // candidate part's turn found first ([`parts_found`]): the round lays
    // out again only the joints of the parts that would be turned.
    let mut first_note = None;
    if ask.settings.parts_turn_first && !cands.is_empty() {
        let found = parts_found(&r0.text, ask, &joints_of(&cands), &back)?;
        let n = cands.len();
        cands.retain(|p| p.iter().any(|m| found.contains(m)));
        first_note = Some(format!(
            "the parts' turns found first (O44 L34, question 62): {} of {n} candidate part(s) \
             would be {PART_TURNED}; only their joints laid out again",
            cands.len()
        ));
    }
    for _ in 0..PART_ROUNDS {
        if cands.is_empty() {
            break;
        }
        let targets = joints_of(&cands);
        let on = LayoutSettings {
            one_part_together: true,
            parts_not_turned: back.clone(),
            ..ask.settings.clone()
        };
        let r1 = lay_out_loads_with(
            &r0.text,
            &RunAsk {
                settings: &on,
                joints: Some(targets.clone()),
                ..ask.clone()
            },
            loads,
        )?;
        let t1 = StructureType::parse(std::path::Path::new("structure.ohls"), &r1.text)
            .map_err(|e| e.message)?;
        let turned: Vec<&Vec<String>> = cands
            .iter()
            .copied()
            .filter(|p| {
                p.iter().any(|m| {
                    t1.members
                        .iter()
                        .find(|x| &x.id == m)
                        .map(|x| format!("{:?}", x.roll))
                        != roll0.get(m.as_str()).cloned()
                })
            })
            .collect();
        if turned.is_empty() {
            break;
        }
        let worse: Vec<&String> = r1
            .joints
            .iter()
            .filter(|o| {
                let (e0, c0, w0) = floor
                    .get(o.joint.as_str())
                    .copied()
                    .unwrap_or((0, 0, false));
                let (e1, c1, w1) = part_floor_of(o);
                e1 < e0 || c1 > c0 || (w0 && !w1)
            })
            .map(|o| &o.joint)
            .collect();
        if worse.is_empty() {
            let mut merged = parts_merged(r0, r1, &turned);
            merged.notes.extend(first_note);
            return Ok(merged);
        }
        // The turned parts with a piece at a joint below the floor: taken
        // back; none (the joints planned again otherwise): the round made
        // again on the turned parts' joints only.
        let blamed: Vec<&Vec<String>> = turned
            .iter()
            .copied()
            .filter(|p| {
                p.iter().any(|m| {
                    nodes
                        .get(m.as_str())
                        .is_some_and(|n| n.iter().any(|j| worse.contains(&j)))
                })
            })
            .collect();
        if blamed.is_empty() {
            cands = turned;
            continue;
        }
        for p in &blamed {
            back.extend(p.iter().cloned());
        }
        // (The parts the round did not turn would not be turned again on
        // the same file: the next round tries those it turned, less the
        // ones taken back.)
        cands = turned.into_iter().filter(|p| !blamed.contains(p)).collect();
    }
    let mut r0 = r0;
    r0.notes.extend(first_note);
    if back.len() > given {
        r0.notes.push(format!(
            "parts {PART_NOT_TURNED} in the last round (a joint of their pieces below what the run \
             without the parts' turns wrote): {}",
            back[given..].join(", ")
        ));
    }
    Ok(r0)
}

/// (O44 L34, question 62, decided 2026-12-06: "go ahead") The parts'
/// turns of the last round found first, on `text` (the file the run
/// without the parts' turns wrote) at `joints` (the candidate parts'):
/// the run's own turn choice made with the parts' turns on and the parts
/// in `back` taken back, as far as the half turns — each part's one roll
/// from its pieces' ends in detail (no plan), a part's turn refused where
/// a joint of its pieces is planned with fewer ends, a part's half turn
/// weighed on the plans of `joints` — and stopped there: no clash round,
/// no writing, none of the run's later steps. The pieces of the parts it
/// turns. A part it does not turn is not turned by the round either
/// ([`parts_last_round`] then lays out only the joints of the parts it
/// turns); the round itself decides again, on its own plans, which of
/// those it keeps.
fn parts_found(
    text: &str,
    ask: &RunAsk<'_>,
    joints: &BTreeSet<String>,
    back: &[String],
) -> Result<BTreeSet<String>, String> {
    let on = LayoutSettings {
        one_part_together: true,
        parts_not_turned: back.to_vec(),
        ..ask.settings.clone()
    };
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let doc0: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    let found = std::cell::RefCell::new(BTreeSet::new());
    lay_out_once(
        &t,
        LayoutRecord::of(&t),
        doc0,
        &RunAsk {
            settings: &on,
            joints: Some(joints.clone()),
            ..ask.clone()
        },
        (true, false),
        std::time::Instant::now(),
        false,
        Some(&found),
    )?;
    Ok(found.into_inner())
}

/// The rounds [`parts_last_round`] makes at most before it keeps the run
/// without the parts' turns.
const PART_ROUNDS: usize = 3;

/// Whether an end left for a hand detail `why` is one the run tries half a
/// turn more for: on a flange's inner face, or its outstanding leg towards
/// the flange (step 4, 2026-11-19); with the clash-aware plan (L2 (c),
/// 2026-11-20), an end left for what it or its plate would run into.
fn half_turn_asked(why: &str, settings: &LayoutSettings) -> bool {
    let inner = why.contains("runs towards the angle's other leg")
        || why.contains("do not all land on the inner face")
        || why.contains("its outstanding leg points towards the flange");
    let clash = settings.clash_tries
        && settings.exact_plan
        && (why.contains("the plate would run into") || why.contains("mm pulled back to clear"));
    inner || clash
}

/// What a joint's outcome gives the floor of [`parts_last_round`]: the
/// ends laid out (none where not written), the clashes left (said), and
/// whether it is whole.
pub(crate) fn part_floor_of(o: &JointOutcome) -> (usize, usize, bool) {
    (
        if o.written { o.plan.ends.len() } else { 0 },
        o.hand
            .iter()
            .filter(|h| h.starts_with(crate::not_whole::CLASH_LEFT))
            .count(),
        o.whole(),
    )
}

/// The parts of several pieces in `t`: the members its connections join
/// as one part through a joint (`kind = "continuous"` onto a member),
/// each part's pieces sorted.
fn parts_of(t: &StructureType) -> Vec<Vec<String>> {
    let mut parts: Vec<BTreeSet<String>> = Vec::new();
    for c in &t.connections {
        let Some(o) = c.onto.as_ref() else { continue };
        if c.kind != Some(ohl_structures::connections::ConnectionKind::Continuous)
            || !t.members.iter().any(|m| &m.id == o)
        {
            continue;
        }
        let a = parts.iter().position(|p| p.contains(&c.member));
        let b = parts.iter().position(|p| p.contains(o));
        match (a, b) {
            (Some(x), Some(y)) if x != y => {
                let moved = std::mem::take(&mut parts[y]);
                parts[x].extend(moved);
            }
            (Some(_), Some(_)) => {}
            (Some(x), None) => {
                parts[x].insert(o.clone());
            }
            (None, Some(y)) => {
                parts[y].insert(c.member.clone());
            }
            (None, None) => parts.push([c.member.clone(), o.clone()].into()),
        }
    }
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(|p| p.into_iter().collect())
        .collect()
}

/// The run without the parts' turns `r0` with the last round's `r1` (its
/// joints planned again, `turned` the parts it turned): `r1`'s file, its
/// joints in place of `r0`'s, the parts' notes added.
fn parts_merged(mut r0: LayoutRun, r1: LayoutRun, turned: &[&Vec<String>]) -> LayoutRun {
    let again: BTreeMap<&str, &JointOutcome> =
        r1.joints.iter().map(|o| (o.joint.as_str(), o)).collect();
    for o in &mut r0.joints {
        if let Some(n) = again.get(o.joint.as_str()) {
            *o = (*n).clone();
        }
    }
    r0.notes.extend(
        r1.notes
            .iter()
            .filter(|n| n.contains(PART_TURNED) || n.contains(PART_NOT_TURNED))
            .cloned(),
    );
    r0.notes.push(format!(
        "the parts' turns made as a last round after the run without them (O44 L34, question \
         56): {} part(s) {PART_TURNED}, {} joint(s) planned again, none below what that run wrote",
        turned.len(),
        r1.joints.len()
    ));
    r0.clashes.1 = (r0.clashes.1 + r1.clashes.1).saturating_sub(r1.clashes.0);
    r0.text = r1.text;
    r0.seconds += r1.seconds;
    r0
}

/// [`lay_out`]'s work.
fn lay_out_turns(text: &str, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    if ask.settings.weigh_turns && text.contains("plane_turns") {
        let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
            .map_err(|e| e.message)?;
        let cands = crate::weighed_turns::candidates_for(&t, ask.joints.as_ref());
        if !cands.is_empty() {
            return crate::weighed_turns::weigh_turns(text, &cands, ask);
        }
    }
    // (Speed only, O44 L35, 2026-12-06.) L28's first step — the tower
    // laid out from the same text with the turns chosen without the
    // far-out welded plates — worked out beside the first layout on the
    // machine's cores ([`crate::memo::beside`]): each reads only the text
    // and its settings, the same layouts as one after the other.
    let (r0, without) = if crate::own_turns::asked(ask.settings) && crate::memo::threads() > 1 {
        let without_s = crate::own_turns::without_settings(ask.settings);
        let without_ask = RunAsk {
            settings: &without_s,
            ..ask.clone()
        };
        let (rb, r0) = crate::memo::beside(
            || lay_out_plain(text, &without_ask),
            || lay_out_plain(text, ask),
        );
        (r0?, Some(rb))
    } else {
        (lay_out_plain(text, ask)?, None)
    };
    crate::own_turns::weigh_own_then_flange(text, r0, &[], ask, without).map(|x| x.0)
}

/// [`lay_out`] without weighing the turns the record lists: the file's
/// rolls as they are.
pub(crate) fn lay_out_plain(text: &str, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    if ask.settings.chord_turns {
        return chord_turned(text, ask);
    }
    lay_out_with(text, ask, true)
}

/// L12 (off by default, [`LayoutSettings::chord_turns`]): the run with
/// the chords whose joints say they are turned turned first (as Orient
/// angles turns a chord, before the members' own turns). In rounds: the
/// chords flagged on the run's result so far ([`chord_groups`]) all turned
/// and the run made again; each kept where its joints lay out more ends,
/// or as many on fewer plates, none fewer at any of them (planned again
/// with only those until each still helps); the next round from that
/// result, until no chord flagged there helps — so that a run again on the
/// result mostly finds nothing more to turn (measured: not on every tower,
/// the bracing turned after a chord may say another turn). The turns kept
/// said in the notes;
/// none kept: the run without them.
fn chord_turned(text: &str, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    use crate::other_face::helps;
    let plain_settings = LayoutSettings {
        chord_turns: false,
        ..ask.settings.clone()
    };
    let plain = RunAsk {
        library: ask.library,
        bolts: ask.bolts,
        settings: &plain_settings,
        preset_fields: ask.preset_fields.clone(),
        joints: ask.joints.clone(),
        replace_hand: ask.replace_hand,
    };
    let r0 = lay_out_with(text, &plain, true)?;
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let record = LayoutRecord::of(&t);
    let targets: BTreeSet<String> = ask
        .joints
        .clone()
        .unwrap_or_else(|| t.nodes.iter().map(|n| n.id.clone()).collect());
    let may = |m: &str| -> bool {
        let Some(x) = t.members.iter().find(|x| x.id == m) else {
            return false;
        };
        let automatic = record.rolled.contains_key(m) || record.oriented.contains_key(m);
        !(x.roll.is_some() && !automatic && !ask.replace_hand)
    };
    // The input with the turns `cum` (degrees, per member) added.
    let turned_text = |cum: &BTreeMap<String, f64>| -> Result<String, String> {
        let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
        for (m, turn) in cum {
            let now = t
                .members
                .iter()
                .find(|x| &x.id == m)
                .map_or(0.0, ohl_structure_edit::edits::member_roll);
            let mut deg = now.to_degrees() + turn;
            while deg > 180.0 {
                deg -= 360.0;
            }
            while deg <= -180.0 {
                deg += 360.0;
            }
            let deg = (deg * 100.0).round() / 100.0;
            ohl_structure_edit::edits::set_member_roll(&mut doc, m, deg.to_radians());
        }
        Ok(doc.to_string())
    };
    let counts = |r: &LayoutRun, js: &[&str]| -> Vec<(usize, usize)> {
        js.iter()
            .map(|j| {
                r.joints.iter().find(|o| o.joint == *j).map_or((0, 0), |o| {
                    if o.written {
                        (o.plan.ends.len(), o.plates.len())
                    } else {
                        (0, 0)
                    }
                })
            })
            .collect()
    };
    let joints_of = |g: &ChordGroup| -> Vec<String> {
        let mut js: Vec<String> = g
            .members
            .iter()
            .filter_map(|m| t.members.iter().find(|x| &x.id == m))
            .flat_map(|x| x.nodes.iter())
            .filter(|j| targets.contains(*j))
            .cloned()
            .collect();
        js.sort_unstable();
        js.dedup();
        js
    };
    let sums = |g: &ChordGroup, r: &LayoutRun| -> Vec<(usize, usize)> {
        let js = joints_of(g);
        let js: Vec<&str> = js.iter().map(String::as_str).collect();
        counts(r, &js)
    };
    let mut cum: BTreeMap<String, f64> = BTreeMap::new();
    let mut base = r0;
    let mut words = Vec::new();
    let mut seconds = base.seconds;
    for _ in 0..CHORD_ROUNDS {
        let d = crate::joint_details(&base.text, ask.library, ask.bolts)?;
        let groups = chord_groups(&d, &targets, &may);
        if groups.is_empty() {
            break;
        }
        let with = |set: &BTreeSet<usize>| {
            let mut c = cum.clone();
            for &k in set {
                for m in &groups[k].members {
                    *c.entry(m.clone()).or_insert(0.0) += groups[k].turn;
                }
            }
            c
        };
        let all: BTreeSet<usize> = (0..groups.len()).collect();
        let mut r = lay_out_with(&turned_text(&with(&all))?, &plain, true)?;
        seconds += r.seconds;
        let mut set: BTreeSet<usize> = all
            .iter()
            .copied()
            .filter(|&k| helps(&sums(&groups[k], &base), &sums(&groups[k], &r)))
            .collect();
        let mut confirmed = set == all;
        for _ in 0..FACE_ROUNDS {
            if set.is_empty() || confirmed {
                break;
            }
            r = lay_out_with(&turned_text(&with(&set))?, &plain, true)?;
            seconds += r.seconds;
            let keep: BTreeSet<usize> = set
                .iter()
                .copied()
                .filter(|&k| helps(&sums(&groups[k], &base), &sums(&groups[k], &r)))
                .collect();
            if keep == set {
                confirmed = true;
            } else {
                set = keep;
            }
        }
        if set.is_empty() || !confirmed {
            break;
        }
        for &k in &set {
            let g = &groups[k];
            let total =
                |v: Vec<(usize, usize)>| v.iter().fold((0, 0), |(e, p), (x, y)| (e + x, p + y));
            let (e0, p0) = total(sums(g, &base));
            let (e1, p1) = total(sums(g, &r));
            words.push(format!(
                "{}: its joints lay out {e1} ends on {p1} plates (before {e0} on {p0}); its \
                 roll written turned (a chord's roll: Orient angles' — the user decides)",
                g.words
            ));
        }
        cum = with(&set);
        base = r;
    }
    base.notes.extend(words);
    base.seconds = seconds;
    Ok(base)
}

/// L12: the most rounds [`chord_turned`] makes (the program's bound).
const CHORD_ROUNDS: usize = 4;

/// [`lay_out`] with the joints in detail from the whole file, never from
/// the file cut down to what they read (`reduce`): the same
/// result, slower on a large tower; for the comparison of the two.
#[doc(hidden)]
pub fn lay_out_whole(text: &str, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    crate::not_whole::after_run(lay_out_with(text, ask, false)?, ask)
}

/// [`lay_out`]; `cut`: a few joints of a large tower in detail from the
/// file cut down to what they read (the same details, much quicker).
fn lay_out_with(text: &str, ask: &RunAsk<'_>, cut: bool) -> Result<LayoutRun, String> {
    let start = std::time::Instant::now();
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let doc0: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    lay_out_read(
        &t,
        LayoutRecord::of(&t),
        doc0,
        ask,
        (cut, true),
        start,
        false,
    )
}

/// The layout's planner **relaxed** (O45 A1, decided 2026-11-19): the
/// joints asked planned as a run plans them — the automatic values taken
/// out, the members turned flat where that helps, each joint searched —
/// and nothing written: no clash rounds, the file's text unchanged, every
/// outcome `written = false` with its plan as the planner made it (the
/// planned shift kept even where a run would not write the joint). The
/// estimated eccentricities read these plans
/// ([`crate::eccentricities::estimate`]); never shown as a laid-out joint.
/// Deterministic: the same file and settings give the same plans.
pub fn plan_relaxed(text: &str, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    let _kept = crate::memo::Scope::enter();
    let start = std::time::Instant::now();
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let doc0: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    lay_out_read(
        &t,
        LayoutRecord::of(&t),
        doc0,
        ask,
        (true, false),
        start,
        true,
    )
}

/// [`lay_out_with`] on the file read already: `t` as the structure (its
/// layout record `record`, which may be newer than `t`'s), `doc0` as the
/// text (the same file, with `record`).
fn lay_out_read(
    t: &StructureType,
    record: LayoutRecord,
    doc0: DocumentMut,
    ask: &RunAsk<'_>,
    // Cut down ([`lay_out_with`]); the clashes before counted (a follow
    // does not say them).
    (cut, count): (bool, bool),
    start: std::time::Instant,
    // The planner relaxed ([`plan_relaxed`]): planned, nothing written.
    relaxed: bool,
) -> Result<LayoutRun, String> {
    lay_out_once(t, record, doc0, ask, (cut, count), start, relaxed, None)
}

/// [`lay_out_read`]'s work.
#[allow(clippy::too_many_arguments)]
fn lay_out_once(
    t: &StructureType,
    record: LayoutRecord,
    doc0: DocumentMut,
    ask: &RunAsk<'_>,
    (cut, count): (bool, bool),
    start: std::time::Instant,
    relaxed: bool,
    // (O44 L34, question 62, [`parts_found`]) Only the parts' turns found:
    // the pieces of the parts turned put here once the half turns are
    // weighed, nothing written.
    dry: Option<&std::cell::RefCell<BTreeSet<String>>>,
) -> Result<LayoutRun, String> {
    // The structure's default minimum bolt distances (third round,
    // 2026-11-18): for the ends' pitch and end distance not given and the
    // edge distance where no code gives one.
    let settings = LayoutSettings {
        defaults: t.default_bolt_minimums.unwrap_or_default(),
        ..ask.settings.clone()
    };
    let targets: BTreeSet<String> = match &ask.joints {
        Some(j) => j.clone(),
        None => t.nodes.iter().map(|n| n.id.clone()).collect(),
    };
    // J9 (D15): the pieces in line not one part, proposed or not (said,
    // never written by the run).
    let in_line = crate::in_line::in_line_pieces(t, Some(&targets));
    // L1 (a, c): the tower's joints bottom up, then out (its body, arms and
    // top from the legs' lines).
    let order = if settings.bottom_up {
        crate::joint_order::joint_order(t)
    } else {
        JointOrder::default()
    };
    // L1's guard (the joints planned as today, and those L1 changed).
    let guard = std::cell::RefCell::new(Guard::default());
    // The members at the joints asked and their other joints (their ends
    // there: flat or not, laid out or not).
    let members_here: BTreeMap<&str, &[String; 2]> = t
        .members
        .iter()
        .filter(|m| m.nodes.iter().any(|n| targets.contains(n)))
        .map(|m| (m.id.as_str(), &m.nodes))
        .collect();
    let around: BTreeSet<String> = members_here
        .values()
        .flat_map(|n| n.iter().cloned())
        .chain(targets.iter().cloned())
        .collect();
    // The joints `joints` in detail from the file cut down to what they
    // read, when that is quicker ([`crate::reduce`]; the members kept
    // found once: the run changes no member's joints, and what an end
    // bolts onto stays at its joint).
    let keep_for = |joints: &BTreeSet<String>| {
        if !cut {
            return None;
        }
        let k = crate::reduce::members_for(&doc0, joints);
        crate::reduce::worth(&doc0, &k).then_some(k)
    };
    let keep_targets = keep_for(&targets);
    let keep_around = keep_for(&around);
    let text_of = |doc: &DocumentMut, keep: &Option<BTreeSet<String>>| -> String {
        keep.as_ref().map_or_else(
            || doc.to_string(),
            |k| crate::reduce::cut_down(doc, k).to_string(),
        )
    };
    // 1. The automatic values (and hand ones when replaced) taken out (of
    // the file cut down to the joints and their neighbours when it is).
    let mut planning = match &keep_around {
        Some(k) => crate::reduce::cut_down(&doc0, k),
        None => doc0.clone(),
    };
    let hand_plates = strip(&mut planning, t, &record, &targets, ask.replace_hand);

    // (A few of them: from the file cut down to what those read.)
    let at = |doc: &DocumentMut, only: Option<&BTreeSet<String>>| {
        let some;
        let keep = match only {
            Some(o) => {
                some = keep_for(o);
                &some
            }
            None => &keep_targets,
        };
        joint_details_at(
            &text_of(doc, keep),
            ask.library,
            ask.bolts,
            Some(only.unwrap_or(&targets)),
        )
    };
    let clashes_before = if count {
        count_clashes(&at(&doc0, None)?, &targets)
    } else {
        0
    };
    // An end of `m` laid out at a joint not asked (with its roll now).
    let laid_elsewhere = |m: &str| -> Option<&str> {
        record
            .ends
            .keys()
            .find(|(x, j)| x == m && !targets.contains(j))
            .map(|(_, j)| j.as_str())
    };
    // The members the layout turned before, at the joints asked: back to
    // the roll they had (a run again starts from the same) — unless an end
    // of theirs not asked is laid out with that turn: it still helps
    // there, kept (decided 2026-11-18: turned only where it helps).
    let mut restored: BTreeMap<String, String> = BTreeMap::new();
    let mut held: BTreeSet<String> = BTreeSet::new();
    for (m, r) in &record.rolled {
        if !members_here.contains_key(m.as_str()) {
            continue;
        }
        if laid_elsewhere(m).is_some() {
            held.insert(m.clone());
        } else {
            restored.insert(m.clone(), r.clone());
        }
    }
    // (Speed only, 2026-11-28: the members found by id once for the rolls
    // set one after another, here and below.)
    let members_of = ohl_structure_edit::edits::Members::of(&planning);
    for (m, r) in &restored {
        members_of.put_roll(&mut planning, m, r);
    }
    // O44 L25: a member turned for its outstanding leg pointing into the
    // flange (weighed over every joint it reaches): its roll kept, never
    // turned again by the run.
    for (m, r) in &record.flange_turns {
        if r.applied() && members_here.contains_key(m.as_str()) && r.current(t, &record.rolled, m) {
            held.insert(m.clone());
        }
    }
    // O44 L28: a member whose turn chosen without L20 item 2's far-out
    // welded plates was kept (decided with and without them): its roll
    // kept, never turned again by the run.
    for (m, r) in &record.own_turns {
        if r.held() && members_here.contains_key(m.as_str()) && r.current(t, m) {
            held.insert(m.clone());
        }
    }

    // (Its model gives the code's edge distances when no member turns.)
    let (mut around_details, mut around_model) = crate::joints::joint_details_and_model(
        &text_of(&planning, &keep_around),
        ask.library,
        ask.bolts,
        Some(&around),
    )?;
    // J7: the leg splices proposed (said, never written by the run), from
    // the joints as planned (the layout's own values taken out).
    let splices = crate::leg_splices::leg_splices(&around_details, t, Some(&targets));
    // L11: the leg pieces their joints say are turned (proposed, never
    // applied; said in the notes).
    let leg_rolls: Vec<crate::LegRoll> = crate::leg_rolls(&around_details)
        .into_iter()
        .filter(|r| r.flagged() && r.estimates.iter().any(|e| targets.contains(&e.joint)))
        .collect();
    // The ends bolting onto nothing named, at the joints asked: the member
    // running through the joint named in the planning copy (as the layout
    // writes it), so that their leg bolted and the turn laying it flat are
    // those on that member; then the joints in detail again.
    // First (the layout's step 1) the members in line through each joint
    // joined: one part, or the smaller nested in the bigger.
    let mut named = false;
    let mut conns = connection_edits::Connections::of(&planning);
    let mut joins: BTreeMap<String, Vec<Join>> = BTreeMap::new();
    let mut taken = ids_in(&planning);
    // L8: the ends the run names what they bolt onto in the planning copy
    // (member, joint), with what the copy gave before (none: nothing) — a
    // name written only where the end is laid out.
    let mut run_named: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    // L13: those of them named by the plane their axis lies in, onto a
    // member ending at the joint (weighed after writing: the as-drawn pass
    // plans their joint again without them).
    let mut plane_named: BTreeSet<(String, String)> = BTreeSet::new();
    // L34 (decision 29): those of them named onto a level flange a few
    // degrees out of the plan's plane ([`LayoutSettings::level_near`]):
    // such an end asks of its member's roll only that tolerance.
    let mut near_named: BTreeSet<(String, String)> = BTreeSet::new();
    for j in around_details
        .joints
        .iter()
        .filter(|j| targets.contains(&j.id))
    {
        // One part only where the file then reads them so (in line within
        // 1°, the same section, roll and reference: the core's rule).
        let js: Vec<Join> = crate::joint_layout::joins_of(j)
            .into_iter()
            .filter(|x| {
                x.how != JoinKind::Continuous
                    || t.continuous_problem(&x.member, &x.onto, &j.id).is_none()
            })
            .collect();
        for x in &js {
            write_join(&mut planning, &mut conns, &j.id, x, &mut taken);
            named = true;
        }
        let joined: BTreeSet<&str> = js.iter().map(|x| x.member.as_str()).collect();
        for (m, host, by_plane) in crate::joint_layout::named_hosts(
            j,
            settings.plane_hosts,
            settings.level_plates,
            (
                settings.level_near,
                &settings.level_near_not,
                settings.level_side,
            ),
            settings.end_in_line,
        ) {
            let in_line_here = js.iter().any(|x| x.member == m || x.onto == m);
            if in_line_here || joined.contains(m.as_str()) {
                continue;
            }
            if by_plane {
                plane_named.insert((m.clone(), j.id.clone()));
                if crate::joint_layout::axis_out_of(j, &m, &host) > crate::joints::FLAT_OFF {
                    near_named.insert((m.clone(), j.id.clone()));
                }
            }
            run_named
                .entry((m.clone(), j.id.clone()))
                .or_insert_with(|| onto_in(&planning, &m, &j.id));
            let _ = conns.set(
                &mut planning,
                &m,
                &j.id,
                "onto",
                Some(&FieldValue::Word(host)),
            );
            named = true;
        }
        if !js.is_empty() {
            joins.insert(j.id.clone(), js);
        }
    }
    // The members joined as one part are not turned (their rolls stay
    // alike).
    let mut one_part: BTreeSet<String> = joins
        .values()
        .flatten()
        .filter(|x| x.how == JoinKind::Continuous)
        .flat_map(|x| [x.member.clone(), x.onto.clone()])
        .collect();
    // (O44 L34, [`LayoutSettings::one_part_kept`]) And the pieces given
    // one part in the file, as the joints in detail read them (the rolls
    // of the run before taken back above): one piece of steel is not
    // turned on one side of a joint alone.
    let mut given_one: BTreeMap<String, (String, String)> = BTreeMap::new();
    if settings.one_part_kept {
        for j in &around_details.joints {
            for a in &j.arrivals {
                if let Some(o) = &a.continuous {
                    for (m, with) in [(&a.member, o), (o, &a.member)] {
                        if one_part.insert(m.clone()) {
                            given_one.insert(m.clone(), (with.clone(), j.id.clone()));
                        }
                    }
                }
            }
        }
    }
    // (O44 L34, question 51, [`LayoutSettings::one_part_together`]) The
    // parts of several pieces — given one part in the file or joined so by
    // this run —, each turned as a whole or not at all: each part's pieces,
    // each piece's part, and each piece's sense along its part (1: drawn
    // the way the part's first piece is; -1: the other way, so that the
    // same turn of the steel is the opposite turn of its roll).
    let mut parts: Vec<Vec<String>> = Vec::new();
    let mut part_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut part_signs: BTreeMap<String, f64> = BTreeMap::new();
    if settings.one_part_kept && settings.one_part_together {
        let mut pairs: Vec<(String, String)> = joins
            .values()
            .flatten()
            .filter(|x| x.how == JoinKind::Continuous)
            .map(|x| (x.member.clone(), x.onto.clone()))
            .collect();
        for j in &around_details.joints {
            for a in &j.arrivals {
                if let Some(o) = &a.continuous {
                    pairs.push((a.member.clone(), o.clone()));
                }
            }
        }
        for (a, b) in pairs {
            match (part_of.get(&a).copied(), part_of.get(&b).copied()) {
                (Some(x), Some(y)) if x != y => {
                    let moved = std::mem::take(&mut parts[y]);
                    for m in &moved {
                        part_of.insert(m.clone(), x);
                    }
                    parts[x].extend(moved);
                }
                (Some(_), Some(_)) => {}
                (Some(x), None) => {
                    parts[x].push(b.clone());
                    part_of.insert(b, x);
                }
                (None, Some(y)) => {
                    parts[y].push(a.clone());
                    part_of.insert(a, y);
                }
                (None, None) => {
                    part_of.insert(a.clone(), parts.len());
                    part_of.insert(b.clone(), parts.len());
                    parts.push(vec![a, b]);
                }
            }
        }
        let axis = |m: &str| -> Option<[f64; 3]> {
            let n = members_here.get(m)?;
            Some(sub3(
                around_details.joint(&n[1])?.position,
                around_details.joint(&n[0])?.position,
            ))
        };
        for p in &mut parts {
            p.sort();
            let first = p.first().and_then(|m| axis(m));
            for m in p.iter() {
                let against = first.zip(axis(m)).is_some_and(|(a, b)| dot3(a, b) < 0.0);
                part_signs.insert(m.clone(), if against { -1.0 } else { 1.0 });
            }
        }
    }
    if named {
        (around_details, around_model) = crate::joints::joint_details_and_model(
            &text_of(&planning, &keep_around),
            ask.library,
            ask.bolts,
            Some(&around),
        )?;
    }
    // (The planning copy as it now is; L1 d may still name what an end
    // bolts onto in it.)
    let planning = std::cell::RefCell::new(planning);
    // Each member's direction (as it leaves its first joint in detail).
    let mut dir_of: BTreeMap<String, [f64; 3]> = BTreeMap::new();
    for j in &around_details.joints {
        for a in &j.arrivals {
            dir_of.entry(a.member.clone()).or_insert(a.direction);
        }
    }
    // 2. The members lying off what they bolt onto: a turn that lays them
    // flat — one roll for the whole member, every end within the flatness
    // allowed (those at joints not asked too: a turn never spoils an end
    // that was flat; J3, [`crate::whole_roll`]); a roll given by hand kept
    // unless replaced, a leg's or chord's turned to the tower's faces
    // (Orient angles) always. Class by class (decided 2026-11-19: "start
    // with aligning the main legs then diagonals and finally secondary
    // braces with redundant members being last"): the legs and chords are
    // not turned to suit what bolts onto them; then the diagonals, the
    // secondary bracing (horizontals, plan and hip members, and the members
    // of no known class), the redundants — each class's turns found with
    // the classes before it turned.
    let mut notes = Vec::new();
    let member = |m: &str| t.members.iter().find(|x| x.id == m);
    // A member's roll before this run (as written; radians).
    let roll_text = |m: &str| -> String {
        restored.get(m).cloned().unwrap_or_else(|| {
            member(m)
                .and_then(|x| x.roll.as_deref())
                .map(|v| match v {
                    toml::Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default()
        })
    };
    let roll_of = |m: &str| -> f64 {
        let text = roll_text(m);
        if text.is_empty() {
            return 0.0;
        }
        toml::Value::String(text)
            .try_into::<ohl_core::units::Angle>()
            .map_or(0.0, |a| a.radians())
    };
    // Each member's class in the decided order (its class and how it
    // lies; a plan or hip member turned by Orient angles with the
    // secondary bracing).
    let class_of = |m: &str| -> u8 {
        if record
            .oriented
            .get(m)
            .is_some_and(|(_, k)| *k == crate::OrientKind::Plan)
        {
            return crate::joint_layout::ClassRank::Secondary as u8;
        }
        let class = member(m)
            .and_then(|x| x.design.as_ref())
            .and_then(|d| d.get("class"))
            .and_then(toml::Value::as_str);
        let dir = dir_of.get(m).copied().unwrap_or([0.0, 0.0, 1.0]);
        crate::joint_layout::class_rank(class, dir) as u8
    };
    // (O44 L34, question 51) Whether part `g` may be turned as a whole:
    // every piece of it a member the run may turn — met at a joint asked,
    // not held, no end laid out at a joint not asked, not a leg or chord,
    // its roll not given by hand unless those are replaced — and drawn
    // the same way along the part (the file reads pieces as one part
    // where their rolls are the same: a piece drawn the other way would
    // need the opposite turn of its roll, and the part is left as it is).
    let part_free = |g: usize| -> bool {
        parts[g].iter().all(|p| {
            let automatic = record.rolled.contains_key(p) || record.oriented.contains_key(p);
            let by_hand = member(p).is_some_and(|x| x.roll.is_some()) && !automatic;
            members_here.contains_key(p.as_str())
                && part_signs.get(p).is_some_and(|s| *s > 0.0)
                && !held.contains(p)
                && !settings.parts_not_turned.contains(p)
                && laid_elsewhere(p).is_none()
                && class_of(p) != crate::joint_layout::ClassRank::Leg as u8
                && !record
                    .oriented
                    .get(p)
                    .is_some_and(|(_, k)| *k == crate::OrientKind::Chord)
                && (!by_hand || ask.replace_hand)
        })
    };
    // The parts looked at (each once, at the stage of the piece first
    // asked), and those turned.
    let mut part_seen: BTreeSet<usize> = BTreeSet::new();
    let mut part_turned: BTreeSet<usize> = BTreeSet::new();
    // (O44 L34, question 51) A turned part's joints with the ends planned
    // there without its turn: the turn is taken back where a joint is
    // written with fewer; the parts so taken back.
    let mut part_floor: BTreeMap<usize, Vec<(String, usize)>> = BTreeMap::new();
    let mut part_worse: BTreeMap<usize, String> = BTreeMap::new();
    let mut turned: BTreeMap<String, f64> = BTreeMap::new();
    let mut unknown_class: BTreeSet<String> = BTreeSet::new();
    // (L13: a name by the plane taken back below.)
    let mut plane_back = false;
    // L13: a member turned with an end named by its plane: its turn without
    // that end (none: not turned).
    let mut plane_alt: BTreeMap<String, Option<f64>> = BTreeMap::new();
    let mut stage_details: Option<JointDetails> = None;
    let mut changed = false;
    for stage in [
        crate::joint_layout::ClassRank::Diagonal,
        crate::joint_layout::ClassRank::Secondary,
        crate::joint_layout::ClassRank::Redundant,
    ] {
        let stage = stage as u8;
        // The joints in detail with the classes before turned (none
        // turned yet: as they are).
        if changed {
            changed = false;
            let mut d = planning.borrow().clone();
            for (m, turn) in &turned {
                members_of.set_roll(&mut d, m, roll_of(m) + turn);
            }
            stage_details = Some(
                crate::joints::joint_details_and_model(
                    &text_of(&d, &keep_around),
                    ask.library,
                    ask.bolts,
                    Some(&around),
                )?
                .0,
            );
        }
        let details = stage_details.as_ref().unwrap_or(&around_details);
        let mut asked: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut part_asked: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
        for j in details.joints.iter().filter(|j| targets.contains(&j.id)) {
            for (m, _) in flat_turns(j) {
                // (O44 L34, question 51) A piece of a part: the part asked
                // as a whole, at the stage of this piece's class.
                if let Some(&g) = part_of.get(&m) {
                    if class_of(&m) == stage && !part_seen.contains(&g) {
                        let e = part_asked.entry(g).or_default();
                        if !e.iter().any(|(x, y)| x == &m && y == &j.id) {
                            e.push((m.clone(), j.id.clone()));
                        }
                    }
                    continue;
                }
                // (O44 L34) One part with another in the file: not turned
                // alone, said (once).
                if let Some((with, at)) = given_one.get(&m)
                    && !held.contains(&m)
                    && !turned.contains_key(&m)
                    && class_of(&m) == stage
                {
                    let note = format!(
                        "{m}: lies off what it bolts onto at {}; one part with {with} through \
                         {at}: not turned alone (one piece of steel has one roll)",
                        j.id
                    );
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
                if held.contains(&m)
                    || one_part.contains(&m)
                    || turned.contains_key(&m)
                    || asked.get(&m).is_some_and(|x| x.contains(&j.id))
                {
                    continue;
                }
                let class = class_of(&m);
                if class != stage && class != crate::joint_layout::ClassRank::Leg as u8 {
                    continue;
                }
                if class == crate::joint_layout::ClassRank::Leg as u8 {
                    // Once, with the first class.
                    if stage == crate::joint_layout::ClassRank::Diagonal as u8 {
                        notes.push(format!(
                            "{m}: lies off what it bolts onto at {}; a leg or chord (turned to \
                             the tower's faces by Orient angles, not to suit what bolts onto \
                             it): kept",
                            j.id
                        ));
                    }
                    continue;
                }
                if record
                    .oriented
                    .get(&m)
                    .is_some_and(|(_, k)| *k == crate::OrientKind::Chord)
                {
                    notes.push(format!(
                        "{m}: lies off what it bolts onto at {}; a leg or chord turned to the \
                         tower's faces (Orient angles): kept",
                        j.id
                    ));
                    continue;
                }
                let automatic = record.rolled.contains_key(&m) || record.oriented.contains_key(&m);
                let by_hand = member(&m).is_some_and(|x| x.roll.is_some()) && !automatic;
                if by_hand && !ask.replace_hand {
                    notes.push(format!(
                        "{m}: lies off what it bolts onto at {}, its roll given by hand kept",
                        j.id
                    ));
                    continue;
                }
                if member(&m)
                    .and_then(|x| x.design.as_ref())
                    .and_then(|d| d.get("class"))
                    .is_none()
                {
                    unknown_class.insert(m.clone());
                }
                asked.entry(m).or_default().push(j.id.clone());
            }
        }
        // (O44 L34, question 51) Each part asked: one turn for all its
        // pieces, weighed over every end of every piece as a member's is
        // over its two — every end within the flatness allowed, else not
        // turned (the ends asked first: the reference of a half turn).
        for (g, at) in std::mem::take(&mut part_asked) {
            part_seen.insert(g);
            let pieces = &parts[g];
            if !part_free(g) {
                if pieces
                    .iter()
                    .any(|p| part_signs.get(p).is_some_and(|s| *s < 0.0))
                {
                    notes.push(format!(
                        "{}: one part; its pieces are drawn in opposite senses along it: \
                         {PART_NOT_TURNED} (draw them the same way, first joint to second)",
                        pieces.join(" and ")
                    ));
                }
                for (m, j) in &at {
                    if let Some((with, through)) = given_one.get(m) {
                        let note = format!(
                            "{m}: lies off what it bolts onto at {j}; one part with {with} through \
                             {through}: not turned alone (one piece of steel has one roll)"
                        );
                        if !notes.contains(&note) {
                            notes.push(note);
                        }
                    }
                }
                continue;
            }
            let names = pieces.join(" and ");
            let mut all: Vec<(String, EndTurn)> = Vec::new();
            let mut seen: BTreeSet<&String> = BTreeSet::new();
            for j in at
                .iter()
                .map(|(_, j)| j)
                .chain(details.joints.iter().map(|j| &j.id))
            {
                if !seen.insert(j) {
                    continue;
                }
                let Some(d) = details.joint(j) else { continue };
                for a in &d.arrivals {
                    if a.continuous.is_some() || !pieces.contains(&a.member) {
                        continue;
                    }
                    if let Some(f) = a.flat {
                        let sign = part_signs.get(&a.member).copied().unwrap_or(1.0);
                        all.push((
                            format!("{} at {j}", a.member),
                            EndTurn {
                                turn: sign * f.turn,
                                either_leg: either_leg(a),
                            },
                        ));
                    }
                }
            }
            if all.is_empty() {
                continue;
            }
            let turns: Vec<EndTurn> = all.iter().map(|(_, e)| *e).collect();
            let list = all
                .iter()
                .map(|(w, x)| format!("{w} {:.1}°", x.turn.to_degrees()))
                .collect::<Vec<_>>()
                .join(", ");
            let Some((mid, way)) = whole_roll(&turns, settings.flat_off) else {
                notes.push(format!(
                    "{names}: one part; lies off what it bolts onto by different turns ({list}): \
                     {PART_NOT_TURNED} (one roll for the whole part: the turn would spoil another \
                     end)"
                ));
                continue;
            };
            let deg = mid.to_degrees();
            if deg.abs() < 0.005 {
                continue;
            }
            notes.push(format!(
                "{names}: one part, {PART_TURNED} by {deg:.2}° (one roll for the whole part lays \
                 its ends flat{}: {list})",
                if way == RollWay::LegChanges {
                    ", the leg bolted changing between them"
                } else {
                    ""
                }
            ));
            for p in pieces {
                let sign = part_signs.get(p).copied().unwrap_or(1.0);
                turned.insert(p.clone(), sign * deg.to_radians());
            }
            part_turned.insert(g);
            changed = true;
        }
        for (m, ends) in &asked {
            // Its turns at all its ends (those flat already too: the turn
            // keeps them flat), the end asked first; one roll for the whole
            // member: every end within the flatness allowed, the same legs
            // bolted first, else (an equal-leg angle) its leg bolted
            // changing between its ends; any turn, the smallest that does.
            let end_turn = |j: &str| -> Option<EndTurn> {
                let a = details.joint(j)?.arrivals.iter().find(|a| &a.member == m)?;
                let f = a.flat?;
                Some(EndTurn {
                    turn: f.turn,
                    either_leg: either_leg(a),
                })
            };
            let mut all: Vec<(String, EndTurn)> = Vec::new();
            for j in ends.iter().chain(details.joints.iter().map(|j| &j.id)) {
                if all.iter().any(|(x, _)| x == j) {
                    continue;
                }
                if let Some(e) = end_turn(j) {
                    all.push((j.clone(), e));
                }
            }
            if all.is_empty() {
                continue;
            }
            let mut turns: Vec<EndTurn> = all.iter().map(|(_, e)| *e).collect();
            let mut whole = whole_roll(&turns, settings.flat_off);
            // L34 (decision 29): an end named onto a level flange a few
            // degrees out of the plan's plane asks nothing of the roll
            // beyond that tolerance — the member's other ends decide it
            // (all its ends so named: the middle of their turns, its leg
            // level), the end then bolted flat or on a plate bent by what
            // is left. A turn farther from it than the tolerance: the
            // name taken back, as L13's.
            if whole.is_none() && settings.level_near > settings.flat_off {
                let is_near = |j: &String| near_named.contains(&(m.clone(), j.clone()));
                if all.iter().any(|(j, _)| is_near(j)) {
                    let rest: Vec<EndTurn> = all
                        .iter()
                        .filter(|(j, _)| !is_near(j))
                        .map(|(_, e)| *e)
                        .collect();
                    let cand = if rest.is_empty() {
                        whole_roll(&turns, settings.level_near)
                    } else {
                        whole_roll(&rest, settings.flat_off)
                    };
                    whole = cand.filter(|(x, _)| {
                        all.iter().filter(|(j, _)| is_near(j)).all(|(_, e)| {
                            let at = EndTurn {
                                turn: *x,
                                either_leg: false,
                            };
                            whole_roll(&[at, *e], settings.level_near).is_some()
                        })
                    });
                }
            }
            // L13: a name by the plane its axis lies in (onto a member
            // ending at the joint) whose turn no one roll gives with its
            // member's other ends is taken back (today's choice there):
            // it never costs the member's other ends their turn.
            if whole.is_none() {
                let back: Vec<String> = all
                    .iter()
                    .filter(|(j, _)| plane_named.contains(&(m.clone(), j.clone())))
                    .map(|(j, _)| j.clone())
                    .collect();
                if !back.is_empty() {
                    let mut doc = planning.borrow_mut();
                    let mut c = connection_edits::Connections::of(&doc);
                    for j in &back {
                        let key = (m.clone(), j.clone());
                        plane_named.remove(&key);
                        let plain = run_named.remove(&key).flatten();
                        let _ = c.set(&mut doc, m, j, "onto", plain.map(FieldValue::Word).as_ref());
                        plane_back = true;
                    }
                    drop(doc);
                    changed = true;
                    all.retain(|(j, _)| !back.contains(j));
                    if all.is_empty() {
                        continue;
                    }
                    turns = all.iter().map(|(_, e)| *e).collect();
                    whole = whole_roll(&turns, settings.flat_off);
                }
            }
            // L1 (a), bottom up, then out (decided 2026-11-19: "More things
            // align on the body from the bottom up and then less at the
            // mast ends"): no one roll lays every end flat and none lies
            // flat now — the member turned to lie flat at its end first in
            // that order; its other ends as they come (step 4's welded
            // plate or a hand detail). A turn never spoils an end that was
            // flat (tried: turning to the first end whatever the others
            // laid out fewer joints whole on the real towers), and is kept
            // only where it helps (below).
            if whole.is_none()
                && settings.bottom_up
                && laid_elsewhere(m).is_none()
                && all.iter().all(|(j, _)| {
                    details
                        .joint(j)
                        .and_then(|j| j.arrivals.iter().find(|a| &a.member == m))
                        .and_then(|a| a.flat)
                        .is_some_and(|f| f.off > settings.flat_off)
                })
                && let Some((j0, e0)) = all
                    .iter()
                    .min_by_key(|(j, _)| (order.rank_of(j), j.clone()))
            {
                let turn = ((e0.turn.to_degrees() * 100.0).round() / 100.0).to_radians();
                notes.push(format!(
                    "{m}: no one roll lays all its ends flat ({}): turned to lie flat at {j0}, its \
                     end first bottom up, then out; its others as they come",
                    all.iter()
                        .map(|(j, x)| format!("{j} {:.1}°", x.turn.to_degrees()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                turned.insert(m.clone(), turn);
                changed = true;
                continue;
            }
            // (O44 L34, decision 20 of 2026-11-29: one end flat, a construction
            // with plates at the other, "mostly from the feet up to the
            // arm's end") No one roll lays every end flat and it lies flat
            // now at an end that is not its first in that order: turned to
            // lie flat at its first end (the setting; off by default: see
            // it) — said; a turn that helps none of its joints is not made
            // (below), as for every turn.
            if whole.is_none()
                && settings.bottom_up
                && settings.first_end_flat
                && laid_elsewhere(m).is_none()
                && let Some((j0, e0)) = all
                    .iter()
                    .min_by_key(|(j, _)| (order.rank_of(j), j.clone()))
                && details
                    .joint(j0)
                    .and_then(|j| j.arrivals.iter().find(|a| &a.member == m))
                    .and_then(|a| a.flat)
                    .is_some_and(|f| f.off > settings.flat_off)
            {
                let turn = ((e0.turn.to_degrees() * 100.0).round() / 100.0).to_radians();
                notes.push(format!(
                    "{m}: no one roll lays all its ends flat ({}): {FIRST_END_NOTE} {j0}, its end \
                     first bottom up, then out (it lay flat at another end; decision 20: \
                     one end flat, mostly from the feet up to the arm's end) — its others as \
                     they come: a twist of a few degrees bolted flat, else a plate or a hand \
                     detail",
                    all.iter()
                        .map(|(j, x)| format!("{j} {:.1}°", x.turn.to_degrees()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                turned.insert(m.clone(), turn);
                changed = true;
                continue;
            }
            let Some((mid, way)) = whole else {
                notes.push(format!(
                    "{m}: lies off what it bolts onto at {}, by different turns (one roll for \
                     the whole member: the turn would spoil the other end{}): not turned",
                    all.iter()
                        .map(|(j, x)| format!("{j} ({:.1}°)", x.turn.to_degrees()))
                        .collect::<Vec<_>>()
                        .join(" and "),
                    if turns.iter().any(|e| e.either_leg) {
                        ", whichever leg is bolted"
                    } else {
                        ""
                    }
                ));
                continue;
            };
            let mid = mid.to_degrees();
            if way == RollWay::LegChanges {
                notes.push(format!(
                    "{m}: one roll for the whole member lays both its ends flat with its leg \
                     bolted changing between them (an equal-leg angle; {})",
                    all.iter()
                        .map(|(j, x)| format!("{j} {:.1}°", x.turn.to_degrees()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if mid.abs() >= 0.005
                && let Some(j) = laid_elsewhere(m)
            {
                notes.push(format!(
                    "{m}: not turned: its end at {j} is laid out (not asked) with its roll now"
                ));
                continue;
            }
            // L13: its turn without its ends named by their plane (none:
            // not turned) — what the as-drawn pass plans it with when it
            // takes such a name back (the joint planned as without it).
            if all
                .iter()
                .any(|(j, _)| plane_named.contains(&(m.clone(), j.clone())))
            {
                let rest: Vec<EndTurn> = all
                    .iter()
                    .filter(|(j, _)| !plane_named.contains(&(m.clone(), j.clone())))
                    .map(|(_, e)| *e)
                    .collect();
                let alt = if rest.is_empty() {
                    None
                } else {
                    whole_roll(&rest, settings.flat_off)
                        .map(|(x, _)| ((x.to_degrees() * 100.0).round() / 100.0).to_radians())
                };
                plane_alt.insert(m.clone(), alt);
            }
            turned.insert(m.clone(), mid.to_radians());
            changed = true;
        }
    }
    for m in &unknown_class {
        notes.push(format!(
            "{m}: no class given: turned with the secondary bracing (after the diagonals, \
             before the redundants)"
        ));
    }
    if plane_back {
        (around_details, around_model) = crate::joints::joint_details_and_model(
            &text_of(&planning.borrow(), &keep_around),
            ask.library,
            ask.bolts,
            Some(&around),
        )?;
    }
    // The joints asked in detail with `turns` (their model: the code's edge
    // distances), each planned.
    // (`s`: the settings planned with — the half turns' check without the
    // bent plates, J2b.)
    // (`g`: the guard the plans are told to — a scratch one for a plan only
    // weighed, L10.)
    let planned_in = |turns: &BTreeMap<&String, f64>,
                      s: &LayoutSettings,
                      g: &std::cell::RefCell<Guard>|
     -> Result<Planned, String> {
        let mut d = planning.borrow().clone();
        for (m, turn) in turns {
            members_of.set_roll(&mut d, m, roll_of(m) + turn);
        }
        let (details, model) = crate::joints::joint_details_and_model(
            &text_of(&d, &keep_targets),
            ask.library,
            ask.bolts,
            Some(&targets),
        )?;
        let plans = plans_of(&details, model.as_ref(), &targets, s, &joins, &order, g);
        Ok((details, model, plans))
    };
    let planned_with =
        |turns: &BTreeMap<&String, f64>, s: &LayoutSettings| planned_in(turns, s, &guard);
    // The half turns are checked as before the bent plates (the decided
    // order: a member flat on the flange or a flat plate before a bent
    // plate); their plans then made again with them.
    // (L16: the turns — the half turns here, L10's other faces below —
    // weighed on plans without the plates between a built-up member's
    // angles, as before L15: the newest step never changes a member's
    // roll; the plans are made with them afterwards.)
    // (L28: L20 item 2's far-out welded plates left out too where the
    // run is asked to choose the turns without them — the second layout of
    // [`crate::own_turns`].)
    // (L34, decision 31, [`LayoutSettings::built_up_weighed`]: nor with
    // the holding bolts of a plate on a built-up member's angle — measured
    // on private towers, most joints the rule lost had no such plate: a
    // member meeting them was turned otherwise, on plans that counted an
    // end on such a plate as laid out.)
    let turn_s = LayoutSettings {
        between_plates: false,
        built_up_holds: settings.built_up_holds && !settings.built_up_weighed,
        own_offset_analysed: settings.own_offset_analysed && !settings.turns_without_own,
        // (O44 L34, question 41 (b)'s second step,
        // [`LayoutSettings::turns_without_growth`]) nor with a plate grown
        // for its holding bolts by the two rules of (b).
        hold_grown_wide: settings.hold_grown_wide && !settings.turns_without_growth,
        short_grown: settings.short_grown && !settings.turns_without_growth,
        ..settings.clone()
    };
    let flat_only = LayoutSettings {
        bent_plates: false,
        ..turn_s.clone()
    };
    let with_bent = |p: Planned| -> Planned {
        if !settings.bent_plates {
            return p;
        }
        let plans = plans_of(
            &p.0,
            p.1.as_ref(),
            &targets,
            &turn_s,
            &joins,
            &order,
            &guard,
        );
        (p.0, p.1, plans)
    };
    // 2b. A half turn where an end lies on the inner face of what it bolts
    // onto and cannot be laid out there (it runs towards the angle's other
    // leg, or its bolts miss the flange): its outstanding leg to the other
    // side, so that it lies on the outer face (an X-brace's diagonals: one
    // on the outer faces of the legs, the other on their inner faces, back
    // to back where they cross). Also where an end no roll lays flat has
    // its leg bolted facing away from the face its welded plate would lie
    // on (step 4, 2026-11-19: its outstanding leg towards the flange).
    // Kept for a member only when more of its ends are planned laid out
    // with it and its joints no worse; the rest as for any turn (tuning on
    // real towers, 2026-11-18).
    let mut first: Option<Planned>;
    {
        let plan_flat = |turned: &BTreeMap<String, f64>| {
            let turns: BTreeMap<&String, f64> = turned.iter().map(|(m, x)| (m, *x)).collect();
            planned_with(&turns, &flat_only)
        };
        let mut base = plan_flat(&turned)?;
        // (O44 L34, question 51) A part turned as a whole keeps its turn
        // only where no joint of any of its pieces is planned with fewer
        // ends laid out than without the parts' turns; else every piece
        // keeps its roll, said.
        if !part_turned.is_empty() {
            let mut without = turned.clone();
            for g in &part_turned {
                for m in &parts[*g] {
                    without.remove(m);
                }
            }
            let base0 = plan_flat(&without)?;
            let ends_at = |plans: &[(String, JointPlan)], j: &String| {
                plans
                    .iter()
                    .find(|(x, _)| x == j)
                    .map_or(0, |(_, q)| q.ends.len())
            };
            let mut refused: Vec<(usize, String)> = Vec::new();
            for g in &part_turned {
                let js: BTreeSet<&String> = parts[*g]
                    .iter()
                    .flat_map(|m| members_here[m.as_str()].iter())
                    .collect();
                if let Some(j) = js
                    .iter()
                    .find(|j| ends_at(&base.2, j) < ends_at(&base0.2, j))
                {
                    refused.push((*g, (*j).clone()));
                }
            }
            for (g, j) in &refused {
                let names = parts[*g].join(" and ");
                let said = format!("{names}: one part, {PART_TURNED} by");
                notes.retain(|n| !n.starts_with(&said));
                notes.push(format!(
                    "{names}: one part, {PART_NOT_TURNED}: {j} would be laid out with fewer \
                     ends with the turn; its roll as before"
                ));
                for m in &parts[*g] {
                    turned.remove(m);
                }
                part_turned.remove(g);
            }
            if !refused.is_empty() {
                base = plan_flat(&turned)?;
            }
            // (The floor with the bent plates: what the joints would
            // get without the parts' turns.)
            let floor0 = if settings.bent_plates && !part_turned.is_empty() {
                plans_of(
                    &base0.0,
                    base0.1.as_ref(),
                    &targets,
                    &turn_s,
                    &joins,
                    &order,
                    &guard,
                )
            } else {
                base0.2
            };
            for g in &part_turned {
                let js: BTreeSet<&String> = parts[*g]
                    .iter()
                    .flat_map(|m| members_here[m.as_str()].iter())
                    .collect();
                part_floor.insert(
                    *g,
                    js.into_iter()
                        .map(|j| (j.clone(), ends_at(&floor0, j)))
                        .collect(),
                );
            }
        }
        let mut flips: BTreeSet<String> = BTreeSet::new();
        let mut part_flips: BTreeSet<usize> = BTreeSet::new();
        for (_, p) in &base.2 {
            for h in &p.hand {
                let Some((m, why)) = h.split_once(": ") else {
                    continue;
                };
                if !half_turn_asked(why, &settings)
                    || held.contains(m)
                    || !members_here.contains_key(m)
                {
                    continue;
                }
                // (O44 L34, question 51) A piece of a part: the part's
                // half turn weighed as a whole, below.
                if one_part.contains(m) {
                    if let Some(&g) = part_of.get(m)
                        && part_free(g)
                    {
                        part_flips.insert(g);
                    }
                    continue;
                }
                if record
                    .oriented
                    .get(m)
                    .is_some_and(|(_, k)| *k == crate::OrientKind::Chord)
                    || class_of(m) == crate::joint_layout::ClassRank::Leg as u8
                {
                    continue;
                }
                let automatic = record.rolled.contains_key(m) || record.oriented.contains_key(m);
                let by_hand = member(m).is_some_and(|x| x.roll.is_some()) && !automatic;
                if (by_hand && !ask.replace_hand) || laid_elsewhere(m).is_some() {
                    continue;
                }
                flips.insert(m.to_owned());
            }
        }
        let mut chosen: BTreeSet<String> = BTreeSet::new();
        // Half a turn more, as written: degrees to a hundredth.
        let half = |x: f64| {
            let mut d = x.to_degrees() + 180.0;
            if d > 180.0 {
                d -= 360.0;
            }
            ((d * 100.0).round() / 100.0).to_radians()
        };
        // Ends laid out (planned) of member `m`, and at its joints.
        let count = |plans: &[(String, JointPlan)], m: &str| -> (usize, usize) {
            let joints = &members_here[m];
            plans
                .iter()
                .filter(|(j, _)| joints.contains(j))
                .fold((0, 0), |(own, all), (_, p)| {
                    (
                        own + usize::from(p.ends.iter().any(|e| e.member == m)),
                        all + p.ends.len(),
                    )
                })
        };
        let mut flipped: Option<Planned> = None;
        let mut chosen_parts: BTreeSet<usize> = BTreeSet::new();
        if !flips.is_empty() || !part_flips.is_empty() {
            let mut with = turned.clone();
            for m in flips
                .iter()
                .chain(part_flips.iter().flat_map(|g| parts[*g].iter()))
            {
                let x = with.get(m).copied().unwrap_or(0.0);
                with.insert(m.clone(), half(x));
            }
            let turns: BTreeMap<&String, f64> = with.iter().map(|(m, x)| (m, *x)).collect();
            let p = planned_with(&turns, &flat_only)?;
            for m in &flips {
                let (own0, all0) = count(&base.2, m);
                let (own1, all1) = count(&p.2, m);
                if own1 > own0 && all1 >= all0 {
                    chosen.insert(m.clone());
                }
            }
            // (O44 L34, question 51) A part's half turn: kept where more
            // of its pieces' ends are planned laid out and no joint of any
            // piece lays out fewer ends.
            let ends_at = |plans: &[(String, JointPlan)], j: &String| {
                plans
                    .iter()
                    .find(|(x, _)| x == j)
                    .map_or(0, |(_, q)| q.ends.len())
            };
            for g in &part_flips {
                let (own0, own1) = parts[*g].iter().fold((0, 0), |(a, b), m| {
                    (a + count(&base.2, m).0, b + count(&p.2, m).0)
                });
                let js: BTreeSet<&String> = parts[*g]
                    .iter()
                    .flat_map(|m| members_here[m.as_str()].iter())
                    .collect();
                if own1 > own0 && js.iter().all(|j| ends_at(&p.2, j) >= ends_at(&base.2, j)) {
                    chosen_parts.insert(*g);
                }
            }
            for m in &chosen {
                let x = turned.get(m).copied().unwrap_or(0.0);
                turned.insert(m.clone(), half(x));
            }
            let floor1 = if settings.bent_plates
                && chosen_parts.iter().any(|g| !part_floor.contains_key(g))
            {
                Some(plans_of(
                    &base.0,
                    base.1.as_ref(),
                    &targets,
                    &turn_s,
                    &joins,
                    &order,
                    &guard,
                ))
            } else {
                None
            };
            for g in &chosen_parts {
                for m in &parts[*g] {
                    let x = turned.get(m).copied().unwrap_or(0.0);
                    turned.insert(m.clone(), half(x));
                }
                part_turned.insert(*g);
                part_floor.entry(*g).or_insert_with(|| {
                    let js: BTreeSet<&String> = parts[*g]
                        .iter()
                        .flat_map(|m| members_here[m.as_str()].iter())
                        .collect();
                    js.into_iter()
                        .map(|j| (j.clone(), ends_at(floor1.as_deref().unwrap_or(&base.2), j)))
                        .collect()
                });
                notes.push(format!(
                    "{}: one part, {PART_TURNED} half a turn (more of its ends laid out on the \
                     flange's other face, no joint of it with fewer)",
                    parts[*g].join(" and ")
                ));
            }
            flipped = Some(p);
        }
        // L3b (2026-11-20): an equal-leg angle the half turn did not help,
        // left at an end at most [`crate::BEND_SMALL_MAX`] off its flange
        // with its outstanding leg towards the flange — its other leg
        // bolted instead (a quarter turn: the leg mirrored about the heel,
        // its outstanding leg the other way, so that a plate bent by as
        // much can take that end; an end lying flat stays flat, the other
        // leg on its flange), the quarter turn that turns that end's
        // outstanding leg away from its flange. Kept as the half turns are.
        let mut mirrors: BTreeMap<String, f64> = BTreeMap::new();
        if settings.bend_facing && settings.small_bends {
            for (jid, p) in &base.2 {
                let Some(j) = base.0.joint(jid) else { continue };
                for h in &p.hand {
                    let Some((m, why)) = h.split_once(": ") else {
                        continue;
                    };
                    if !flips.contains(m)
                        || chosen.contains(m)
                        || mirrors.contains_key(m)
                        || !why.contains("its outstanding leg points towards the flange")
                    {
                        continue;
                    }
                    let Some(a) = j.arrivals.iter().find(|a| a.member == m) else {
                        continue;
                    };
                    let equal_legs = members_here[m].iter().all(|jj| {
                        base.0.joint(jj).is_none_or(|x| {
                            x.arrivals.iter().filter(|b| b.member == m).all(either_leg)
                        })
                    });
                    if !equal_legs || !a.flat.is_some_and(|f| f.off <= settings.bend_small_max) {
                        continue;
                    }
                    let q = [std::f64::consts::FRAC_PI_2, -std::f64::consts::FRAC_PI_2]
                        .into_iter()
                        .find(|q| {
                            crate::joint_layout::turned_end(j, a, *q, true, settings.flat_off)
                                .is_some_and(|(off, takes)| takes && off <= settings.bend_small_max)
                        });
                    if let Some(q) = q {
                        mirrors.insert(m.to_owned(), q);
                    }
                }
            }
        }
        let mut mirrored: BTreeSet<String> = BTreeSet::new();
        let mut mirror_plan: Option<Planned> = None;
        if !mirrors.is_empty() {
            // A quarter turn more, as written: degrees to a hundredth.
            let quarter = |x: f64, q: f64| {
                let mut d = (x + q).to_degrees();
                while d > 180.0 {
                    d -= 360.0;
                }
                while d <= -180.0 {
                    d += 360.0;
                }
                ((d * 100.0).round() / 100.0).to_radians()
            };
            let mut with = turned.clone();
            for (m, q) in &mirrors {
                let x = with.get(m).copied().unwrap_or(0.0);
                with.insert(m.clone(), quarter(x, *q));
            }
            let turns: BTreeMap<&String, f64> = with.iter().map(|(m, x)| (m, *x)).collect();
            let p = planned_with(&turns, &flat_only)?;
            for m in mirrors.keys() {
                let (own0, all0) = count(&base.2, m);
                let (own1, all1) = count(&p.2, m);
                if own1 > own0 && all1 >= all0 {
                    mirrored.insert(m.clone());
                }
            }
            for m in &mirrored {
                let x = turned.get(m).copied().unwrap_or(0.0);
                turned.insert(m.clone(), quarter(x, mirrors[m]));
            }
            if mirrored.len() == mirrors.len() {
                mirror_plan = Some(p);
            }
        }
        // The plan with the turns as now chosen, where one made has them.
        // (O44 L34, question 62) The parts' turns found: their pieces
        // given, nothing planned further, nothing written.
        if let Some(found) = dry {
            found
                .borrow_mut()
                .extend(part_turned.iter().flat_map(|g| parts[*g].iter().cloned()));
            return Ok(LayoutRun {
                text: doc0.to_string(),
                joints: Vec::new(),
                clashes: (0, 0),
                notes,
                seconds: start.elapsed().as_secs_f64(),
                in_line: Vec::new(),
                splices: Vec::new(),
                leg_rolls: Vec::new(),
                weighed: Vec::new(),
                solved: Vec::new(),
                earlier: Vec::new(),
                earlier_out: false,
            });
        }
        first = if !mirrored.is_empty() {
            mirror_plan.map(with_bent)
        } else if chosen.is_empty() && chosen_parts.is_empty() {
            Some(with_bent(base))
        } else if chosen == flips && chosen_parts == part_flips {
            flipped.map(with_bent)
        } else {
            None
        };
        // 2c. L10 (the idea of 2026-11-21, from photographs of real
        // towers: the horizontals on the outer face of a leg's flange, the
        // diagonal on its inner face, meeting at one point without a
        // plate): where two or more ends on one face of a leg's flange go
        // onto a plate, or one is left for want of room beside another,
        // one of them half a turn — onto the flange's other face
        // ([`crate::other_face`]). Weighed on the whole plan (with the bent
        // plates): kept for a member only where its joints lay out more
        // ends, or as many on fewer plates, and none fewer at any of them;
        // applied only where its leg then lies no farther from the work
        // point across the flange than now at every end so asked (the
        // analysis leaves every such seat out, the outer face's as the
        // inner's: nothing more left out than before) — else proposed in
        // the notes with the bending that offset would add.
        if settings.other_face {
            let turns: BTreeMap<&String, f64> = turned.iter().map(|(m, x)| (m, *x)).collect();
            let base = match first.take() {
                Some(p) => p,
                None => planned_with(&turns, &turn_s)?,
            };
            let may_turn = |m: &str| -> bool {
                // (One part with another, given or joined — as planned: its
                // roll stays alike with its partner's.)
                if held.contains(m)
                    || one_part.contains(m)
                    || members_here.get(m).is_some_and(|n| {
                        n.iter().any(|j| {
                            base.0.joint(j).is_some_and(|d| {
                                d.arrivals
                                    .iter()
                                    .any(|a| a.member == m && a.continuous.is_some())
                            })
                        })
                    })
                    || chosen.contains(m)
                    || mirrored.contains(m)
                    || !members_here.contains_key(m)
                    || laid_elsewhere(m).is_some()
                    || class_of(m) == crate::joint_layout::ClassRank::Leg as u8
                    || record
                        .oriented
                        .get(m)
                        .is_some_and(|(_, k)| *k == crate::OrientKind::Chord)
                {
                    return false;
                }
                let automatic = record.rolled.contains_key(m) || record.oriented.contains_key(m);
                let by_hand = member(m).is_some_and(|x| x.roll.is_some()) && !automatic;
                !by_hand || ask.replace_hand
            };
            let host_class = |m: &str| -> u8 {
                if record
                    .oriented
                    .get(m)
                    .is_some_and(|(_, k)| *k == crate::OrientKind::Chord)
                {
                    crate::joint_layout::ClassRank::Leg as u8
                } else {
                    class_of(m)
                }
            };
            let tries = crate::other_face::face_tries(
                &base.2,
                &base.0,
                &crate::other_face::MemberAsk {
                    may_turn: &may_turn,
                    class: &host_class,
                },
                settings.face_pattern,
                settings.shared_bolt && settings.lap_first,
            );
            let (kept, words, plan) =
                other_faces(&tries, &base, &turned, &members_here, &targets, &|t| {
                    let scratch = std::cell::RefCell::new(Guard {
                        changed: BTreeMap::new(),
                        plain: guard.borrow().plain.clone(),
                        l11: BTreeMap::new(),
                        no_l11: guard.borrow().no_l11.clone(),
                        between: BTreeMap::new(),
                        no_between: guard.borrow().no_between.clone(),
                        named: guard.borrow().named.clone(),
                        between_tried: BTreeMap::new(),
                        between_kept: guard.borrow().between_kept.clone(),
                        level: BTreeMap::new(),
                        no_level: guard.borrow().no_level.clone(),
                        before_plain: BTreeMap::new(),
                        plain_names: BTreeMap::new(),
                        unplain: guard.borrow().unplain.clone(),
                        lap: BTreeMap::new(),
                        no_lap: guard.borrow().no_lap.clone(),
                        lap_tried: BTreeMap::new(),
                        lap_kept: guard.borrow().lap_kept.clone(),
                        built: BTreeMap::new(),
                        no_built: guard.borrow().no_built.clone(),
                        built_tried: BTreeMap::new(),
                        built_kept: guard.borrow().built_kept.clone(),
                        grown: BTreeMap::new(),
                        no_grown: guard.borrow().no_grown.clone(),
                        grown_tried: BTreeMap::new(),
                        grown_kept: guard.borrow().grown_kept.clone(),
                        back_in: BTreeMap::new(),
                        no_back_in: guard.borrow().no_back_in.clone(),
                        back_in_tried: BTreeMap::new(),
                        back_in_kept: guard.borrow().back_in_kept.clone(),
                        turned: BTreeMap::new(),
                        no_turned: guard.borrow().no_turned.clone(),
                        turned_tried: BTreeMap::new(),
                        turned_kept: guard.borrow().turned_kept.clone(),
                    });
                    let turns: BTreeMap<&String, f64> = t.iter().map(|(m, x)| (m, *x)).collect();
                    let p = planned_in(&turns, &turn_s, &scratch)?;
                    Ok((p, scratch.into_inner()))
                })?;
            notes.extend(words);
            match plan {
                Some((p, g)) => {
                    for m in &kept {
                        let x = turned.get(m).copied().unwrap_or(0.0);
                        turned.insert(m.clone(), half(x));
                    }
                    // (As if planned with the run's guard: L16, its entries
                    // of these joints replaced, those of L15's plates
                    // between too — before, left out.)
                    {
                        let mut m = guard.borrow_mut();
                        for (j, _) in &p.2 {
                            if !m.named.contains(j) {
                                m.changed.remove(j);
                            }
                            m.l11.remove(j);
                            m.between.remove(j);
                        }
                        m.changed.extend(g.changed);
                        m.l11.extend(g.l11);
                        m.between.extend(g.between);
                    }
                    first = Some(p);
                }
                None => first = Some(base),
            }
        }
    }
    // (L1 d: what each end bolted onto before, at the joints where it
    // changed.)
    let mut onto_back: BTreeMap<String, Vec<(String, Option<String>)>> = BTreeMap::new();
    // (L16: the names that help a joint's plan without the plates between
    // only — written into the planning copy when the guard plans it so,
    // taken out again if it is planned with them once more.)
    let mut nb_names: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    // L1 (d), decided 2026-11-19: what an end bolts onto chosen in the
    // search — for an end the plans leave for a hand detail, the other
    // members it could bolt onto tried too (today's rule's choice first:
    // it stays where the others lay out no more of the joint's ends), at
    // most [`ONTO_TRIES`] passes, each the next member for every such end.
    // (L16: the plans so far made without the plates between — made again
    // with them.)
    if turn_s.between_plates != settings.between_plates {
        first = None;
    }
    // (Not for the planner relaxed: without writing, no clash rounds to
    // judge by.)
    if settings.onto_search && !relaxed {
        let turns: BTreeMap<&String, f64> = turned.iter().map(|(m, x)| (m, *x)).collect();
        let base = match first.take() {
            Some(p) => p,
            None => planned_with(&turns, &settings)?,
        };
        let mut plans: BTreeMap<String, JointPlan> = base.2.iter().cloned().collect();
        // L16: the joints planned onto a plate between a built-up member's
        // angles (L15) also planned without them — the plan the run's guard
        // falls back to — and their ends left there searched too, so that
        // the fallback is planned with the members it bolts onto as before
        // L15 (an end the plate between lays out is otherwise never
        // searched, and the plan without it then leaves it).
        let no_between = LayoutSettings {
            between_plates: false,
            once_per_kind: false,
            ..settings.clone()
        };
        let with_between: BTreeSet<String> = plans
            .iter()
            .filter(|(_, p)| {
                settings.between_plates
                    && p.notes
                        .iter()
                        .any(|n| n.contains(crate::joint_layout::BETWEEN_NOTE))
            })
            .map(|(j, _)| j.clone())
            .collect();
        let mut plans_nb: BTreeMap<String, JointPlan> = if with_between.is_empty() {
            BTreeMap::new()
        } else {
            plans_of(
                &base.0,
                base.1.as_ref(),
                &with_between,
                &no_between,
                &joins,
                &order,
                &std::cell::RefCell::new(Guard::default()),
            )
            .into_iter()
            .collect()
        };
        // (What an end bolts onto given by hand is kept, unless replaced.)
        let hand_onto = |m: &str, j: &str| {
            !ask.replace_hand
                && t.connection(m, j).is_some_and(|c| c.onto.is_some())
                && !record
                    .ends
                    .get(&(m.to_owned(), j.to_owned()))
                    .is_some_and(|f| f.contains("onto"))
        };
        let mut tried: BTreeSet<(String, String, String)> = BTreeSet::new();
        let mut done: BTreeSet<String> = BTreeSet::new();
        let mut accepted = false;
        // Today's ends at each joint (the guard's measure).
        let base_ends: BTreeMap<String, usize> = base
            .2
            .iter()
            .map(|(j, p)| {
                let n = guard
                    .borrow()
                    .changed
                    .get(j)
                    .copied()
                    .unwrap_or(p.ends.len());
                (j.clone(), n)
            })
            .collect();
        let mut chosen = connection_edits::Connections::of(&planning.borrow());
        // (L16: the ends searched only because the plan without the plates
        // between leaves them — their names only for that plan.)
        let mut nb_only: BTreeSet<(String, String)> = BTreeSet::new();
        for _ in 0..ONTO_TRIES {
            let mut alt: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
            for (jid, p) in &plans {
                let Some(j) = base.0.joint(jid).filter(|_| !done.contains(jid)) else {
                    continue;
                };
                let mut left: Vec<&String> = p.hand_members.iter().collect();
                for m in plans_nb.get(jid).into_iter().flat_map(|q| &q.hand_members) {
                    if !left.contains(&m) {
                        left.push(m);
                        nb_only.insert((jid.clone(), m.clone()));
                    }
                }
                for m in left {
                    let Some(a) = j.arrivals.iter().find(|a| &a.member == m) else {
                        continue;
                    };
                    if hand_onto(m, jid) {
                        continue;
                    }
                    // (Those for the plan without the plates between only
                    // where none of the plan's own is tried.)
                    if nb_only.contains(&(jid.clone(), m.clone()))
                        && alt.get(jid).is_some_and(|l| {
                            l.iter()
                                .any(|(x, _)| !nb_only.contains(&(jid.clone(), x.clone())))
                        })
                    {
                        continue;
                    }
                    let now = a.onto.value.clone();
                    if let Some(h) =
                        crate::joint_layout::onto_candidates(j, a)
                            .into_iter()
                            .find(|h| {
                                now.as_ref() != Some(h)
                                    && !tried.contains(&(jid.clone(), m.clone(), h.clone()))
                            })
                    {
                        tried.insert((jid.clone(), m.clone(), h.clone()));
                        alt.entry(jid.clone()).or_default().push((m.clone(), h));
                    }
                }
            }
            if alt.is_empty() {
                break;
            }
            let mut d = planning.borrow().clone();
            let mut c = connection_edits::Connections::of(&d);
            for (jid, list) in &alt {
                for (m, h) in list {
                    let _ = c.set(&mut d, m, jid, "onto", Some(&FieldValue::Word(h.clone())));
                }
            }
            for (m, turn) in &turns {
                members_of.set_roll(&mut d, m, roll_of(m) + turn);
            }
            let affected: BTreeSet<String> = alt.keys().cloned().collect();
            let (dd, mm) = crate::joints::joint_details_and_model(
                &text_of(&d, &keep_for(&affected)),
                ask.library,
                ask.bolts,
                Some(&affected),
            )?;
            let alone = LayoutSettings {
                once_per_kind: false,
                ..settings.clone()
            };
            let scratch = std::cell::RefCell::new(Guard::default());
            // (L16: those planned with the plates between also without.)
            let affected_nb: BTreeSet<String> = affected
                .iter()
                .filter(|j| plans_nb.contains_key(*j))
                .cloned()
                .collect();
            let mut alt_nb: BTreeMap<String, JointPlan> = if affected_nb.is_empty() {
                BTreeMap::new()
            } else {
                plans_of(
                    &dd,
                    mm.as_ref(),
                    &affected_nb,
                    &no_between,
                    &joins,
                    &order,
                    &std::cell::RefCell::new(Guard::default()),
                )
                .into_iter()
                .collect()
            };
            for (jid, p) in plans_of(
                &dd,
                mm.as_ref(),
                &affected,
                &alone,
                &joins,
                &order,
                &scratch,
            ) {
                // (No end of it left as it is that was not before: an end
                // named onto a member it cannot lie on is not laid out.)
                let names = |l: &[String]| -> BTreeSet<String> {
                    l.iter()
                        .filter_map(|w| w.split_once(": ").map(|x| x.0.to_owned()))
                        .collect()
                };
                let no_more_left =
                    |p: &JointPlan, b: &JointPlan| names(&p.left).is_subset(&names(&b.left));
                // L16: also where the plan without the plates between lays
                // out more ends with the names (the guard's fallback), the
                // plan with them laying out no fewer.
                let p_nb = alt_nb.remove(&jid);
                let helps_nb = match (plans_nb.get(&jid), &p_nb, plans.get(&jid)) {
                    (Some(b_nb), Some(q), Some(b)) => {
                        q.ends.len() > b_nb.ends.len()
                            && no_more_left(q, b_nb)
                            && p.ends.len() >= b.ends.len()
                            && no_more_left(&p, b)
                    }
                    _ => false,
                };
                let only_nb = alt[&jid]
                    .iter()
                    .any(|(m, _)| nb_only.contains(&(jid.clone(), m.clone())));
                let helps = !only_nb
                    && plans
                        .get(&jid)
                        .is_some_and(|b| p.ends.len() > b.ends.len() && no_more_left(&p, b));
                if !helps && helps_nb {
                    // (Kept for the fallback: with the plates between the
                    // joint stays as it was named.)
                    nb_names.insert(jid.clone(), alt[&jid].clone());
                    if let Some(q) = p_nb {
                        plans_nb.insert(jid.clone(), q);
                    }
                    done.insert(jid);
                    continue;
                }
                if let Some(b) = plans.get(&jid)
                    && helps
                {
                    if let Some(q) = p_nb {
                        plans_nb.insert(jid.clone(), q);
                    }
                    // For the guard: today's ends there, and what each end
                    // bolted onto in the planning copy (none: not named).
                    let j0 = base.0.joint(&jid);
                    let back: Vec<(String, Option<String>)> = alt[&jid]
                        .iter()
                        .map(|(m, _)| {
                            let was = j0
                                .and_then(|j| j.arrivals.iter().find(|a| &a.member == m))
                                .filter(|a| a.onto.source == crate::joints::Source::Given)
                                .and_then(|a| a.onto.value.clone());
                            (m.clone(), was)
                        })
                        .collect();
                    let n = base_ends.get(&jid).copied().unwrap_or(b.ends.len());
                    onto_back.insert(jid.clone(), back);
                    guard.borrow_mut().changed.insert(jid.clone(), n);
                    guard.borrow_mut().named.insert(jid.clone());
                    for (m, h) in &alt[&jid] {
                        run_named
                            .entry((m.clone(), jid.clone()))
                            .or_insert_with(|| onto_in(&planning.borrow(), m, &jid));
                        let _ = chosen.set(
                            &mut planning.borrow_mut(),
                            m,
                            &jid,
                            "onto",
                            Some(&FieldValue::Word(h.clone())),
                        );
                    }
                    plans.insert(jid.clone(), p);
                    done.insert(jid);
                    accepted = true;
                }
            }
        }
        if accepted {
            (around_details, around_model) = crate::joints::joint_details_and_model(
                &text_of(&planning.borrow(), &keep_around),
                ask.library,
                ask.bolts,
                Some(&around),
            )?;
            first = Some(planned_with(&turns, &settings)?);
        } else {
            first = Some(base);
        }
    }
    // 3.–4. Each joint planned with the turns and written; a turned member
    // none of whose joints is laid out with the turn is not turned (its
    // roll as before), and the joints planned again without it — until
    // every turn left helps.
    // (The decided order of the classes: of two members in one clash the
    // later class left first.)
    let class_rank = |m: &str| -> u8 { class_of(m) };
    let mut refused: BTreeSet<String> = BTreeSet::new();
    // The joints as the last pass's clash check left them, and those the
    // turns refused since then touch (checked again).
    let mut memo: BTreeMap<String, Checked> = BTreeMap::new();
    let mut touched: BTreeSet<String> = BTreeSet::new();
    let mut joint_members: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (m, nodes) in &members_here {
        for n in nodes.iter() {
            joint_members.entry(n.as_str()).or_default().push(m);
        }
    }
    // L8: the joints planned as drawn in the pass before (their ends and
    // plates laid out as named, and the names taken out), and those done.
    type Names = Vec<(String, Option<String>)>;
    type Laid = (usize, usize, BTreeSet<String>);
    let mut as_drawn: BTreeMap<String, (Laid, Names)> = BTreeMap::new();
    // O44 L34 (decision 29, question 41): per such joint, why its plan with
    // the names did not lay those members out (the plan's own words for
    // each, or a clash after writing; none: laid out there) — said in the
    // note where the plan as drawn is kept, which otherwise hides it.
    let mut as_drawn_why: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // L13: the turns the as-drawn pass changed with a name by the plane
    // taken out, per joint (member, its turn with the name), to put back
    // when the joint is not better without; and the changes to make to the
    // turns before the next pass.
    let mut as_drawn_turns: BTreeMap<String, Vec<(String, Option<f64>)>> = BTreeMap::new();
    let mut pending_turns: Vec<(String, Option<f64>)> = Vec::new();
    let mut as_drawn_done: BTreeSet<String> = BTreeSet::new();
    let mut as_drawn_passes = 0;
    let mut as_drawn_plan: Option<Planned> = None;
    // L17: the members whose turn, refused after writing, was tried with
    // their joints planned without the plates between (once each).
    let mut turn_nb_tried: BTreeSet<String> = BTreeSet::new();
    // O44 L34 (question 24's recommendation, 2026-11-29,
    // [`LayoutSettings::lap_turn_again`]): the members with an end the
    // plans lapped onto its flange that the checks after writing refused
    // (the end then pulled back, put onto a plate or left) with the joints
    // where, and those whose half turn was weighed once more for it (each
    // once).
    let mut lap_refused: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut lap_turn_tried: BTreeSet<String> = BTreeSet::new();
    // O44 L34 (question 68, [`LayoutSettings::turned_whole_first`]): the
    // run as written while it is made again without the turns weighed by
    // whole joints, and the members weighed (each once).
    let mut whole_trial: Option<WholeTrial> = None;
    let mut whole_weighed: BTreeSet<String> = BTreeSet::new();
    // A member's joints and those of the members meeting there (their
    // ends' conditions read each other's): checked again when its turn is
    // taken back or made again.
    let touch_member = |m: &str, touched: &mut BTreeSet<String>| {
        for j in members_here[m].iter() {
            for k in joint_members.get(j.as_str()).into_iter().flatten() {
                touched.extend(
                    members_here[*k]
                        .iter()
                        .filter(|x| targets.contains(*x))
                        .cloned(),
                );
            }
            if targets.contains(j) {
                touched.insert(j.clone());
            }
        }
    };
    // (A member the half turns of step 2b may turn: not held, not one
    // part through a joint, not a chord or a leg, its roll not given by
    // hand unless values given by hand are replaced, not laid out at a
    // joint not asked.)
    let may_half_turn = |m: &str| -> bool {
        if held.contains(m) || one_part.contains(m) || !members_here.contains_key(m) {
            return false;
        }
        if record
            .oriented
            .get(m)
            .is_some_and(|(_, k)| *k == crate::OrientKind::Chord)
            || class_of(m) == crate::joint_layout::ClassRank::Leg as u8
        {
            return false;
        }
        let automatic = record.rolled.contains_key(m) || record.oriented.contains_key(m);
        let by_hand = member(m).is_some_and(|x| x.roll.is_some()) && !automatic;
        !((by_hand && !ask.replace_hand) || laid_elsewhere(m).is_some())
    };
    loop {
        for (m, x) in pending_turns.drain(..) {
            match x {
                Some(x) => {
                    turned.insert(m, x);
                }
                None => {
                    turned.remove(&m);
                }
            }
        }
        let turns: BTreeMap<&String, f64> = turned
            .iter()
            .filter(|(m, _)| !refused.contains(*m))
            .map(|(m, x)| (m, *x))
            .collect();
        let mut turned_at: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for m in turns.keys() {
            for j in members_here[m.as_str()].iter() {
                if targets.contains(j) {
                    turned_at.entry(j.clone()).or_default().push((*m).clone());
                }
            }
        }
        // The joints asked in detail with the turns, each planned (those
        // of the half turns' check when the turns are the same).
        let fresh;
        let held;
        let (details, model, plans) = if let Some(p) = as_drawn_plan.take() {
            // (L8: the joints planned as drawn again, the others as in the
            // pass before.)
            held = p;
            (&held.0, held.1.as_ref(), held.2.clone())
        } else {
            match (turns.is_empty(), refused.is_empty(), &first) {
                (true, _, _) => (
                    &around_details,
                    around_model.as_ref(),
                    plans_of(
                        &around_details,
                        around_model.as_ref(),
                        &targets,
                        &settings,
                        &joins,
                        &order,
                        &guard,
                    ),
                ),
                (false, true, Some(p)) => (&p.0, p.1.as_ref(), p.2.clone()),
                _ => {
                    fresh = planned_with(&turns, &settings)?;
                    (&fresh.0, fresh.1.as_ref(), fresh.2.clone())
                }
            }
        };
        let plans_first = plans.clone();
        let mut outcomes: Vec<JointOutcome> = plans
            .into_iter()
            .map(|(j, plan)| JointOutcome {
                hand: plan.hand.clone(),
                written: false,
                turned: turned_at.get(&j).cloned().unwrap_or_default(),
                plates: Vec::new(),
                joint: j,
                plan,
            })
            .collect();
        // A joint planned again with members left for a hand detail (the
        // clash check's rounds).
        let replan = |joint: &str,
                      except: &BTreeMap<String, String>,
                      floors: &BTreeMap<String, (f64, String)>,
                      plated: &BTreeSet<String>,
                      direct: &BTreeSet<String>|
         -> Option<JointPlan> {
            let j = details.joint(joint)?;
            let edge = edge_rule(model);
            let mut p = crate::joint_layout::plan_joint_ctx(
                j,
                &settings,
                &edge,
                except,
                floors,
                crate::joint_layout::NODE_LIMIT,
                &ctx_of(
                    &settings,
                    &order,
                    joint,
                    (plated, direct),
                    [
                        guard.borrow().plain.contains(joint),
                        guard.borrow().no_l11.contains(joint),
                        guard.borrow().no_between.contains(joint),
                        guard.borrow().no_level.contains(joint),
                        guard.borrow().no_lap.contains(joint),
                        guard.borrow().no_built.contains(joint),
                        guard.borrow().no_grown.contains(joint),
                        guard.borrow().no_back_in.contains(joint),
                        guard.borrow().no_turned.contains(joint),
                    ],
                ),
            );
            p.joins = joins
                .get(joint)
                .into_iter()
                .flatten()
                .filter(|x| !except.contains_key(&x.member) && !except.contains_key(&x.onto))
                .cloned()
                .collect();
            for x in joins.get(joint).into_iter().flatten() {
                for m in [&x.member, &x.onto] {
                    if let Some(why) = except.get(m)
                        && !p.hand_members.contains(m)
                    {
                        p.hand_members.push(m.clone());
                        p.hand.push(format!("{m}: {why}"));
                    }
                }
            }
            Some(p)
        };
        // (Speed only, O44 L35, 2026-12-06.) The plans `replan` will be
        // asked for in a clash round, worked out side by side first: the
        // same plans (each a function of what it is given).
        let warm_replans = |asks: &[ReplanAsk<'_>]| {
            let edge = edge_rule(model);
            let g = guard.borrow();
            let items: Vec<crate::memo::Ask<'_>> = asks
                .iter()
                .filter_map(|&(joint, except, floors, plated, direct)| {
                    Some((
                        details.joint(joint)?,
                        except,
                        floors,
                        ctx_of(
                            &settings,
                            &order,
                            joint,
                            (plated, direct),
                            [
                                g.plain.contains(joint),
                                g.no_l11.contains(joint),
                                g.no_between.contains(joint),
                                g.no_level.contains(joint),
                                g.no_lap.contains(joint),
                                g.no_built.contains(joint),
                                g.no_grown.contains(joint),
                                g.no_back_in.contains(joint),
                                g.no_turned.contains(joint),
                            ],
                        ),
                    ))
                })
                .collect();
            crate::joint_layout::warm_plans_each(
                &items,
                &settings,
                &edge,
                crate::joint_layout::NODE_LIMIT,
            );
        };
        // A turn that helps no joint is not made: the member among the
        // ends laid out at none of its joints — as planned first (nothing
        // written yet), then as written (a joint taken back by the clash
        // check).
        let unhelpful = |outcomes: &[JointOutcome], written: bool| -> Vec<String> {
            turns
                .keys()
                .filter(|m| {
                    // (O44 L34, question 51: a part's turn helps where an
                    // end of any of its pieces is laid out; taken back
                    // for all its pieces together.)
                    let pieces: &[String] = part_of
                        .get(**m)
                        .filter(|g| part_turned.contains(*g))
                        .map_or(std::slice::from_ref(**m), |g| &parts[*g]);
                    !outcomes.iter().any(|o| {
                        (o.written || !written)
                            && o.plan.ends.iter().any(|e| pieces.contains(&e.member))
                    })
                })
                .map(|m| (*m).clone())
                .collect()
        };
        let mut useless = unhelpful(&outcomes, false);
        // Relaxed (O45 A1): the plans with the turns that help, nothing
        // written.
        if relaxed && useless.is_empty() {
            return Ok(LayoutRun {
                text: doc0.to_string(),
                joints: outcomes,
                clashes: (0, 0),
                notes,
                seconds: start.elapsed().as_secs_f64(),
                in_line: in_line.clone(),
                splices: splices.clone(),
                leg_rolls: leg_rolls.clone(),
                weighed: Vec::new(),
                solved: Vec::new(),
                earlier: Vec::new(),
                earlier_out: false,
            });
        }
        let mut done = None;
        let mut wrote = false;
        if useless.is_empty() {
            wrote = true;
            let edge_w = hold_rule(model);
            let written = write_rounds(
                &Rounds {
                    doc0: &doc0,
                    t,
                    record: &record,
                    ask,
                    targets: &targets,
                    restored: &restored,
                    turns: &turns,
                    roll_of: &roll_of,
                    roll_text: &roll_text,
                    hand_plates: &hand_plates,
                    at: &at,
                    replan: &replan,
                    warm_replans: &warm_replans,
                    class_rank: &class_rank,
                    planned: details,
                },
                &mut outcomes,
                &mut memo,
                &targets.difference(&touched).cloned().collect(),
                &edge_w,
            )?;
            drop(edge_w);
            touched.clear();
            useless = unhelpful(&outcomes, true);
            // (O44 L34, question 51) A part's turn is taken back where a
            // joint of its pieces is written with fewer ends than were
            // planned there without the turn.
            for (g, floor) in &part_floor {
                if part_worse.contains_key(g) {
                    continue;
                }
                let worse = floor.iter().find(|(j, n)| {
                    outcomes.iter().any(|o| {
                        &o.joint == j && (if o.written { o.plan.ends.len() } else { 0 }) < *n
                    })
                });
                let Some((j, _)) = worse else {
                    continue;
                };
                let mut any = false;
                for m in &parts[*g] {
                    if turns.contains_key(m) {
                        any = true;
                        if !useless.contains(m) {
                            useless.push(m.clone());
                        }
                    }
                }
                if any {
                    part_worse.insert(*g, j.clone());
                }
            }
            // (O44 L34, question 24) The laps of this pass's plans the
            // checks after writing refused: their members noted.
            if settings.lap_first && settings.lap_turn_again {
                let firsts: BTreeMap<&str, &JointPlan> =
                    plans_first.iter().map(|(j, p)| (j.as_str(), p)).collect();
                for o in &outcomes {
                    let Some(p0) = firsts.get(o.joint.as_str()) else {
                        continue;
                    };
                    for e in p0.ends.iter().filter(|e| e.lapped) {
                        let still = o.written
                            && o.plan.ends.iter().any(|x| x.member == e.member && x.lapped);
                        if !still {
                            lap_refused
                                .entry(e.member.clone())
                                .or_default()
                                .insert(o.joint.clone());
                        }
                    }
                }
            }
            // L1's guard: a joint L1 changed laid out with fewer ends than
            // today's plan of it lays out — planned again as today.
            if useless.is_empty() {
                let mut g = guard.borrow_mut();
                // L15's guard (first: the plan without the plates between
                // tried before the plan as today): a joint its plates between
                // a built-up member's angles changed laid out with fewer ends
                // than its plan without them lays out — planned again without
                // them.
                // (L16: or as many on more plates — the clash rounds' plates
                // added to the plan with the plates between.)
                let outcome = |o: &JointOutcome| {
                    if o.written {
                        (o.plan.ends.len(), o.plan.plates.len())
                    } else {
                        (0, 0)
                    }
                };
                let worse = |(laid, plates): (usize, usize), (n, np): (usize, usize)| {
                    laid < n || (laid == n && plates > np)
                };
                let mut back15: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&alt) = g.between.get(&o.joint) else {
                        continue;
                    };
                    let now = outcome(o);
                    if worse(now, alt)
                        && !g.no_between.contains(&o.joint)
                        && !g.plain.contains(&o.joint)
                        && !g.between_kept.contains(&o.joint)
                    {
                        back15.push(o.joint.clone());
                        // (L16: what it laid out with them, to come back to.)
                        g.between_tried.insert(o.joint.clone(), now);
                    }
                }
                for j in &back15 {
                    g.no_between.insert(j.clone());
                    touched.insert(j.clone());
                    // (L16: the names searched for it so.)
                    if let Some(list) = nb_names.get(j) {
                        let mut doc = planning.borrow_mut();
                        let mut c = connection_edits::Connections::of(&doc);
                        for (m, h) in list {
                            run_named
                                .entry((m.clone(), j.clone()))
                                .or_insert_with(|| onto_in(&doc, m, j));
                            let _ =
                                c.set(&mut doc, m, j, "onto", Some(&FieldValue::Word(h.clone())));
                        }
                    }
                }
                // L16: a joint planned without the plates between that lays
                // out less after writing than it did with them — planned
                // with them again, and kept so (the best plan already
                // known; never a third try).
                let mut kept15: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&with) = g.between_tried.get(&o.joint) else {
                        continue;
                    };
                    if g.no_between.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !g.plain.contains(&o.joint)
                        && worse(outcome(o), with)
                    {
                        kept15.push(o.joint.clone());
                    }
                }
                for j in &kept15 {
                    g.no_between.remove(j);
                    g.between_kept.insert(j.clone());
                    touched.insert(j.clone());
                    if let Some(list) = nb_names.get(j) {
                        let mut doc = planning.borrow_mut();
                        let mut c = connection_edits::Connections::of(&doc);
                        for (m, _) in list {
                            let plain = run_named.get(&(m.clone(), j.clone())).cloned().flatten();
                            let _ =
                                c.set(&mut doc, m, j, "onto", plain.map(FieldValue::Word).as_ref());
                        }
                    }
                }
                // O44 L34 (the lap's joint-level comparison, its way
                // back): a joint the guard planned without the lap first
                // that lays out less after writing than it did with its
                // laps — planned with them again, and kept so (the best
                // plan already known; never a third try). Before the
                // other guards, which leave such a joint alone in this
                // pass: its plan without the laps is given up, not
                // weighed further (L1's guard, taking it for a joint
                // that laid out nothing, planned it as today and left it
                // so — measured on a private tower).
                let mut kept34: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&with) = g.lap_tried.get(&o.joint) else {
                        continue;
                    };
                    if g.no_lap.contains(&o.joint)
                        && !g.plain.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && worse(outcome(o), with)
                    {
                        kept34.push(o.joint.clone());
                    }
                }
                // O44 L34 (decision 31, the guard's way back): a joint the
                // guard planned without the holding bolts of a plate on a
                // built-up member's angle that lays out less after writing
                // than it did with them — planned with them again, and
                // kept so (never a third try).
                let mut kept31: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&with) = g.built_tried.get(&o.joint) else {
                        continue;
                    };
                    if g.no_built.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && worse(outcome(o), with)
                    {
                        kept31.push(o.joint.clone());
                    }
                }
                // O44 L34 (question 64, the guard's way back): a joint the
                // guard planned without the growth of question 41 (b)'s two
                // rules that lays out less after writing than it did with
                // it — planned with it again, and kept so (never a third
                // try).
                let mut kept64: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&with) = g.grown_tried.get(&o.joint) else {
                        continue;
                    };
                    if g.no_grown.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && !kept31.contains(&o.joint)
                        && worse(outcome(o), with)
                    {
                        kept64.push(o.joint.clone());
                    }
                }
                // O44 L34 (question 65, the guard's way back): a joint the
                // guard planned without question 58's seat on a flange's
                // inner face that lays out less after writing than it did
                // with it — planned with it again, and kept so (never a
                // third try).
                let mut kept65: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&with) = g.back_in_tried.get(&o.joint) else {
                        continue;
                    };
                    if g.no_back_in.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && !kept31.contains(&o.joint)
                        && !kept64.contains(&o.joint)
                        && worse(outcome(o), with)
                    {
                        kept65.push(o.joint.clone());
                    }
                }
                // O44 L34 (question 67, the guard's way back): a joint the
                // guard planned without question 66's turned flat that lays
                // out less after writing than it did with it — planned with
                // it again, and kept so (never a third try).
                let mut kept67: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&with) = g.turned_tried.get(&o.joint) else {
                        continue;
                    };
                    if g.no_turned.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && !kept31.contains(&o.joint)
                        && !kept64.contains(&o.joint)
                        && !kept65.contains(&o.joint)
                        && worse(outcome(o), with)
                    {
                        kept67.push(o.joint.clone());
                    }
                }
                let mut back: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&n) = g.changed.get(&o.joint) else {
                        continue;
                    };
                    let laid = if o.written { o.plan.ends.len() } else { 0 };
                    if laid < n
                        && !g.plain.contains(&o.joint)
                        && !g.unplain.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && !kept31.contains(&o.joint)
                        && !kept64.contains(&o.joint)
                        && !kept65.contains(&o.joint)
                        && !kept67.contains(&o.joint)
                    {
                        back.push(o.joint.clone());
                    }
                }
                // O44 L32 (item 2's joints laid out worse, traced): a joint
                // L1's guard planned again as today that then lays out
                // worse than before it (fewer ends, or as many on more
                // plates) — today's plan counted ends the writing could not
                // keep — taken back to its plan before the guard, L1's
                // names again, and not guarded so again.
                let mut unback: Vec<String> = Vec::new();
                if settings.guard_taken_back {
                    for o in &outcomes {
                        let Some(&(n0, p0)) = g.before_plain.get(&o.joint) else {
                            continue;
                        };
                        let now = outcome(o);
                        if g.plain.contains(&o.joint)
                            && worse(now, (n0, p0))
                            && !back.contains(&o.joint)
                            && !back15.contains(&o.joint)
                            && !kept15.contains(&o.joint)
                        {
                            unback.push(o.joint.clone());
                        }
                    }
                    for o in &outcomes {
                        if back.contains(&o.joint) {
                            g.before_plain.insert(o.joint.clone(), outcome(o));
                        }
                    }
                }
                for j in &unback {
                    g.plain.remove(j);
                    g.unplain.insert(j.clone());
                    touched.insert(j.clone());
                    if let Some(list) = g.plain_names.remove(j) {
                        let mut doc = planning.borrow_mut();
                        let mut c = connection_edits::Connections::of(&doc);
                        for (m, h) in list {
                            let _ =
                                c.set(&mut doc, &m, j, "onto", h.map(FieldValue::Word).as_ref());
                        }
                    }
                }
                // L11's guard: a joint its steps changed laid out with fewer
                // ends than its plan without them lays out — planned again
                // without them.
                let mut back11: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&n) = g.l11.get(&o.joint) else {
                        continue;
                    };
                    let laid = if o.written { o.plan.ends.len() } else { 0 };
                    if laid < n
                        && !g.no_l11.contains(&o.joint)
                        && !back.contains(&o.joint)
                        && !unback.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && !kept31.contains(&o.joint)
                        && !kept64.contains(&o.joint)
                        && !kept65.contains(&o.joint)
                        && !kept67.contains(&o.joint)
                    {
                        back11.push(o.joint.clone());
                    }
                }
                for j in &back11 {
                    g.no_l11.insert(j.clone());
                    touched.insert(j.clone());
                }
                // L20's guard: a joint a level plate's bolts onto its second
                // holder, or (item 2) a plate in its member's own plane
                // farther out, changed laid out with fewer ends than its plan
                // without them lays out, or as many on more plates — planned
                // again without them.
                let mut back20: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&(n, np)) = g.level.get(&o.joint) else {
                        continue;
                    };
                    let (laid, plates) = if o.written {
                        (o.plan.ends.len(), o.plates.len())
                    } else {
                        (0, 0)
                    };
                    if (laid < n || (laid == n && plates > np))
                        && !g.no_level.contains(&o.joint)
                        && !back.contains(&o.joint)
                        && !unback.contains(&o.joint)
                        && !back11.contains(&o.joint)
                        && !back15.contains(&o.joint)
                        && !kept15.contains(&o.joint)
                        && !kept34.contains(&o.joint)
                        && !kept31.contains(&o.joint)
                        && !kept64.contains(&o.joint)
                        && !kept65.contains(&o.joint)
                        && !kept67.contains(&o.joint)
                    {
                        back20.push(o.joint.clone());
                    }
                }
                for j in &back20 {
                    g.no_level.insert(j.clone());
                    touched.insert(j.clone());
                }
                // O44 L34's guard (the lap's joint-level comparison,
                // [`LayoutSettings::lap_weighed`]): a joint the lap first
                // changed laid out with fewer ends than its plan without
                // it lays out, or as many on more plates (a lap written
                // and refused by the checks after writing, its end then
                // pulled back or put onto a plate) — planned again without
                // it; what it laid out with its laps kept, to come back
                // to. Last of the guards: a joint another guard plans
                // again in this pass is weighed after that.
                let guarded = |j: &String| {
                    back.contains(j)
                        || unback.contains(j)
                        || back11.contains(j)
                        || back15.contains(j)
                        || kept15.contains(j)
                        || back20.contains(j)
                        || kept34.contains(j)
                        || kept31.contains(j)
                        || kept64.contains(j)
                        || kept65.contains(j)
                        || kept67.contains(j)
                };
                let mut back34: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&alt) = g.lap.get(&o.joint) else {
                        continue;
                    };
                    let now = outcome(o);
                    if worse(now, alt)
                        && !g.no_lap.contains(&o.joint)
                        && !g.plain.contains(&o.joint)
                        && !g.lap_kept.contains(&o.joint)
                        && !guarded(&o.joint)
                    {
                        back34.push(o.joint.clone());
                        g.lap_tried.insert(o.joint.clone(), now);
                    }
                }
                for j in &back34 {
                    g.no_lap.insert(j.clone());
                    touched.insert(j.clone());
                }
                for j in &kept34 {
                    g.no_lap.remove(j);
                    g.lap_kept.insert(j.clone());
                    touched.insert(j.clone());
                }
                // O44 L34's guard on decision 31
                // ([`LayoutSettings::built_up_weighed`]): a joint the
                // holding bolts of a plate on a built-up member's angle
                // changed laid out with fewer ends than its plan without
                // them lays out, or as many on more plates (an end on such
                // a plate running into another part after writing, a plate
                // found held by nothing as written) — planned again
                // without them; what it laid out with them kept, to come
                // back to. After the lap's guard: a joint that one plans
                // again in this pass is weighed after that.
                let mut back31: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&alt) = g.built.get(&o.joint) else {
                        continue;
                    };
                    let now = outcome(o);
                    if worse(now, alt)
                        && !g.no_built.contains(&o.joint)
                        && !g.built_kept.contains(&o.joint)
                        && !guarded(&o.joint)
                        && !back34.contains(&o.joint)
                    {
                        back31.push(o.joint.clone());
                        g.built_tried.insert(o.joint.clone(), now);
                    }
                }
                for j in &back31 {
                    g.no_built.insert(j.clone());
                    touched.insert(j.clone());
                }
                for j in &kept31 {
                    g.no_built.remove(j);
                    g.built_kept.insert(j.clone());
                    touched.insert(j.clone());
                }
                // O44 L34's guard on the growth of question 41 (b)'s two
                // rules (question 64, [`LayoutSettings::grown_weighed`]): a
                // joint a plate grown by them changed laid out with fewer
                // ends than its plan without them lays out, or as many on
                // more plates — planned again without them; what it laid
                // out with them kept, to come back to. Last of the guards:
                // a joint another guard plans again in this pass is weighed
                // after that.
                let mut back64: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&alt) = g.grown.get(&o.joint) else {
                        continue;
                    };
                    let now = outcome(o);
                    if worse(now, alt)
                        && !g.no_grown.contains(&o.joint)
                        && !g.grown_kept.contains(&o.joint)
                        && !guarded(&o.joint)
                        && !back34.contains(&o.joint)
                        && !back31.contains(&o.joint)
                    {
                        back64.push(o.joint.clone());
                        g.grown_tried.insert(o.joint.clone(), now);
                    }
                }
                for j in &back64 {
                    g.no_grown.insert(j.clone());
                    touched.insert(j.clone());
                }
                for j in &kept64 {
                    g.no_grown.remove(j);
                    g.grown_kept.insert(j.clone());
                    touched.insert(j.clone());
                }
                // O44 L34's guard on question 58's seat on a flange's inner
                // face (question 65, [`LayoutSettings::back_in_weighed`]): a
                // joint the seat changed laid out with fewer ends than its
                // plan without it lays out, or as many on more plates —
                // planned again without it; what it laid out with it kept,
                // to come back to. Last of the guards: a joint another guard
                // plans again in this pass is weighed after that.
                let mut back65: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&alt) = g.back_in.get(&o.joint) else {
                        continue;
                    };
                    let now = outcome(o);
                    if worse(now, alt)
                        && !g.no_back_in.contains(&o.joint)
                        && !g.back_in_kept.contains(&o.joint)
                        && !guarded(&o.joint)
                        && !back34.contains(&o.joint)
                        && !back31.contains(&o.joint)
                        && !back64.contains(&o.joint)
                    {
                        back65.push(o.joint.clone());
                        g.back_in_tried.insert(o.joint.clone(), now);
                    }
                }
                for j in &back65 {
                    g.no_back_in.insert(j.clone());
                    touched.insert(j.clone());
                }
                for j in &kept65 {
                    g.no_back_in.remove(j);
                    g.back_in_kept.insert(j.clone());
                    touched.insert(j.clone());
                }
                // O44 L34's guard on question 66's turned flat (question 67,
                // [`LayoutSettings::turned_weighed`]): a joint the turned flat
                // changed laid out with fewer ends than its plan without it
                // lays out, or as many on more plates — planned again without
                // it; what it laid out with it kept, to come back to. Last of
                // the guards: a joint another guard plans again in this pass
                // is weighed after that.
                let mut back67: Vec<String> = Vec::new();
                for o in &outcomes {
                    let Some(&alt) = g.turned.get(&o.joint) else {
                        continue;
                    };
                    let now = outcome(o);
                    if worse(now, alt)
                        && !g.no_turned.contains(&o.joint)
                        && !g.turned_kept.contains(&o.joint)
                        && !guarded(&o.joint)
                        && !back34.contains(&o.joint)
                        && !back31.contains(&o.joint)
                        && !back64.contains(&o.joint)
                        && !back65.contains(&o.joint)
                    {
                        back67.push(o.joint.clone());
                        g.turned_tried.insert(o.joint.clone(), now);
                    }
                }
                for j in &back67 {
                    g.no_turned.insert(j.clone());
                    touched.insert(j.clone());
                }
                for j in &kept67 {
                    g.no_turned.remove(j);
                    g.turned_kept.insert(j.clone());
                    touched.insert(j.clone());
                }
                for j in &back {
                    g.plain.insert(j.clone());
                    touched.insert(j.clone());
                    if let Some(list) = onto_back.remove(j) {
                        let mut doc = planning.borrow_mut();
                        // (O44 L32: L1's names, to come back to.)
                        g.plain_names.insert(
                            j.clone(),
                            list.iter()
                                .map(|(m, _)| (m.clone(), onto_in(&doc, m, j)))
                                .collect(),
                        );
                        let mut c = connection_edits::Connections::of(&doc);
                        for (m, was) in list {
                            let _ =
                                c.set(&mut doc, &m, j, "onto", was.map(FieldValue::Word).as_ref());
                        }
                    }
                }
                if !back.is_empty()
                    || !unback.is_empty()
                    || !back11.is_empty()
                    || !back15.is_empty()
                    || !kept15.is_empty()
                    || !back20.is_empty()
                    || !back34.is_empty()
                    || !kept34.is_empty()
                    || !back31.is_empty()
                    || !kept31.is_empty()
                    || !back64.is_empty()
                    || !kept64.is_empty()
                    || !back65.is_empty()
                    || !kept65.is_empty()
                    || !back67.is_empty()
                    || !kept67.is_empty()
                {
                    drop(g);
                    if settings.onto_search {
                        (around_details, around_model) = crate::joints::joint_details_and_model(
                            &text_of(&planning.borrow(), &keep_around),
                            ask.library,
                            ask.bolts,
                            Some(&around),
                        )?;
                    }
                    first = None;
                    continue;
                }
            }
            // O44 L34 (question 24's recommendation, 2026-11-29): a lap
            // the checks after writing refused, at a joint of a member the
            // half turns of step 2b may turn — the plans that weighed the
            // turns counted the lapped end as laid out, so its half turn
            // (the flange's other face) was never weighed. Weighed once
            // more with the joints planned without the lap first, by step
            // 2b's own rule (more of the member's ends planned laid out
            // with it, its joints no fewer); kept so, the turn is made and
            // the joints planned again (with the lap first, as every
            // the joints where the lap was refused planned **without the
            // lap first** — the run's guard, as for a joint laid out worse
            // with its laps, with its way back: with the laps again where
            // that then lays out less; measured on a private tower, the
            // turned member's end is otherwise lapped and refused again,
            // and the turn taken back as one that helps no joint) — and,
            // as any turn, taken back if no joint of the member is then
            // laid out with it. Each member once.
            if useless.is_empty() && settings.lap_first && settings.lap_turn_again {
                let cands: BTreeSet<String> = lap_refused
                    .keys()
                    .filter(|m| {
                        !lap_turn_tried.contains(*m)
                            && !turned.contains_key(*m)
                            && !refused.contains(*m)
                            && may_half_turn(m)
                    })
                    .cloned()
                    .collect();
                lap_turn_tried.extend(lap_refused.keys().cloned());
                if !cands.is_empty() {
                    let weigh_s = LayoutSettings {
                        lap_first: false,
                        ..flat_only.clone()
                    };
                    let scratch = std::cell::RefCell::new(Guard::default());
                    let base = planned_in(&turns, &weigh_s, &scratch)?;
                    let mut with: BTreeMap<String, f64> =
                        turns.iter().map(|(m, x)| ((*m).clone(), *x)).collect();
                    for m in &cands {
                        with.insert(m.clone(), half_turn_more(0.0));
                    }
                    let with_turns: BTreeMap<&String, f64> =
                        with.iter().map(|(m, x)| (m, *x)).collect();
                    let flipped = planned_in(&with_turns, &weigh_s, &scratch)?;
                    // Ends laid out (planned) of member `m`, and at its
                    // joints (as step 2b counts).
                    let count = |plans: &[(String, JointPlan)], m: &str| -> (usize, usize) {
                        let joints = &members_here[m];
                        plans.iter().filter(|(j, _)| joints.contains(j)).fold(
                            (0, 0),
                            |(own, all), (_, p)| {
                                (
                                    own + usize::from(p.ends.iter().any(|e| e.member == m)),
                                    all + p.ends.len(),
                                )
                            },
                        )
                    };
                    let mut chosen: Vec<String> = Vec::new();
                    for m in &cands {
                        let (own0, all0) = count(&base.2, m);
                        let (own1, all1) = count(&flipped.2, m);
                        if own1 > own0 && all1 >= all0 {
                            notes.push(format!(
                                "{m}: {LAP_TURN_NOTE}: its end lapped onto the flange was \
                                 refused by the checks after writing, and with its joints \
                                 planned without the lap half a turn lays out {own1} of its \
                                 ends instead of {own0} ({all1} ends at its joints instead of \
                                 {all0})"
                            ));
                            chosen.push(m.clone());
                        }
                    }
                    if !chosen.is_empty() {
                        {
                            let mut g = guard.borrow_mut();
                            for j in chosen.iter().flat_map(|m| lap_refused[m].iter()) {
                                if g.no_lap.contains(j)
                                    || g.plain.contains(j)
                                    || g.lap_kept.contains(j)
                                {
                                    continue;
                                }
                                let now =
                                    outcomes.iter().find(|o| &o.joint == j).map_or((0, 0), |o| {
                                        if o.written {
                                            (o.plan.ends.len(), o.plan.plates.len())
                                        } else {
                                            (0, 0)
                                        }
                                    });
                                g.no_lap.insert(j.clone());
                                g.lap_tried.insert(j.clone(), now);
                                touched.insert(j.clone());
                            }
                        }
                        for m in chosen {
                            // Its joints and those of the members meeting
                            // there checked again (as for a turn refused).
                            for j in members_here[m.as_str()].iter() {
                                for k in joint_members.get(j.as_str()).into_iter().flatten() {
                                    touched.extend(
                                        members_here[*k]
                                            .iter()
                                            .filter(|x| targets.contains(*x))
                                            .cloned(),
                                    );
                                }
                                if targets.contains(j) {
                                    touched.insert(j.clone());
                                }
                            }
                            pending_turns.push((m, Some(half_turn_more(0.0))));
                        }
                        first = None;
                        continue;
                    }
                }
            }
            // L8 (L7's proposal 3): a member the run named what it bolts
            // onto in the planning copy but does not lay out is written
            // without the name — drawn elsewhere than planned. Its joint
            // planned once more with the name taken out (the member where
            // the file draws it); kept where it then lays out more ends, or
            // as many on no more plates, else named again (at most
            // [`AS_DRAWN_PASSES`] such passes).
            if useless.is_empty() && settings.as_drawn && !run_named.is_empty() {
                // A joint's ends laid out, its plates and the members it
                // lays out or leaves for a hand detail.
                let laid = |o: &JointOutcome| -> Laid {
                    let (ends, plates) = if o.written {
                        (o.plan.ends.len(), o.plates.len())
                    } else {
                        (0, 0)
                    };
                    let asked = o
                        .plan
                        .ends
                        .iter()
                        .map(|e| e.member.clone())
                        .chain(o.plan.hand_members.iter().cloned())
                        .collect();
                    (ends, plates, asked)
                };
                let mut again = false;
                // (L13: the turns changed in this pass, applied to its plan
                // and before the next.)
                let mut changes: BTreeMap<String, Option<f64>> = BTreeMap::new();
                let joints_of = |m: &str| -> Vec<String> {
                    members_here
                        .get(m)
                        .into_iter()
                        .flat_map(|n| n.iter())
                        .filter(|j| targets.contains(*j))
                        .cloned()
                        .collect()
                };
                let mut doc = planning.borrow_mut();
                let mut c = connection_edits::Connections::of(&doc);
                for (j, (before, names)) in std::mem::take(&mut as_drawn) {
                    let Some(o) = outcomes.iter().find(|o| o.joint == j) else {
                        continue;
                    };
                    let now = laid(o);
                    // (No member it laid out or left for a hand detail now
                    // left as it is, unsaid.)
                    let keep = now.2.is_superset(&before.2)
                        && (now.0 > before.0 || (now.0 == before.0 && now.1 <= before.1));
                    let put_back = as_drawn_turns.remove(&j).unwrap_or_default();
                    let why = as_drawn_why.remove(&j).unwrap_or_default();
                    if keep {
                        let ms: Vec<&str> = names.iter().map(|(m, _)| m.as_str()).collect();
                        notes.push(format!(
                            "{j}: planned with {} where the file draws it (not laid out \
                             there: the run's name for what it bolts onto taken out){}",
                            ms.join(", "),
                            named_why(&why)
                        ));
                        continue;
                    }
                    for (m, v) in names {
                        let _ = c.set(&mut doc, &m, &j, "onto", v.map(FieldValue::Word).as_ref());
                    }
                    for (m, x) in put_back {
                        touched.extend(joints_of(&m));
                        changes.insert(m, x);
                    }
                    touched.insert(j);
                    again = true;
                }
                if as_drawn_passes < AS_DRAWN_PASSES {
                    for o in &outcomes {
                        if as_drawn_done.contains(&o.joint) {
                            continue;
                        }
                        let names: Names = run_named
                            .iter()
                            .filter(|((m, j), plain)| {
                                j == &o.joint
                                    && (!(o.written && o.plan.ends.iter().any(|e| &e.member == m))
                                        || plane_named.contains(&(m.clone(), j.clone())))
                                    && onto_in(&doc, m, j) != **plain
                                    // (The face it lies on given by hand:
                                    // given for the member named, kept so.)
                                    && field_in(&doc, m, j, "face").is_none()
                            })
                            .map(|((m, _), _)| (m.clone(), onto_in(&doc, m, &o.joint)))
                            .collect();
                        if names.is_empty() {
                            continue;
                        }
                        for (m, _) in &names {
                            let plain = run_named[&(m.clone(), o.joint.clone())].clone();
                            let _ = c.set(
                                &mut doc,
                                m,
                                &o.joint,
                                "onto",
                                plain.map(FieldValue::Word).as_ref(),
                            );
                        }
                        // L13: a member named by its plane planned with its
                        // turn without that name (the joint as without it).
                        for (m, _) in &names {
                            if !plane_named.contains(&(m.clone(), o.joint.clone())) {
                                continue;
                            }
                            let Some(alt) = plane_alt.get(m).copied() else {
                                continue;
                            };
                            let now = turned.get(m).copied();
                            if now == alt || changes.contains_key(m) {
                                continue;
                            }
                            as_drawn_turns
                                .entry(o.joint.clone())
                                .or_default()
                                .push((m.clone(), now));
                            touched.extend(joints_of(m));
                            changes.insert(m.clone(), alt);
                        }
                        as_drawn_done.insert(o.joint.clone());
                        as_drawn_why.insert(
                            o.joint.clone(),
                            names
                                .iter()
                                .map(|(m, host)| why_named(o, m, host.as_deref()))
                                .collect(),
                        );
                        as_drawn.insert(o.joint.clone(), (laid(o), names));
                        touched.insert(o.joint.clone());
                        again = true;
                    }
                    as_drawn_passes += 1;
                }
                drop(doc);
                if again {
                    // Only the joints whose names changed planned again
                    // (in detail from the planning copy now, with the
                    // turns); the others as in this pass.
                    let mut d = planning.borrow().clone();
                    for (m, turn) in &turns {
                        if !changes.contains_key(*m) {
                            ohl_structure_edit::edits::set_member_roll(
                                &mut d,
                                m,
                                roll_of(m) + turn,
                            );
                        }
                    }
                    for (m, x) in &changes {
                        ohl_structure_edit::edits::set_member_roll(
                            &mut d,
                            m,
                            roll_of(m) + x.unwrap_or(0.0),
                        );
                    }
                    pending_turns.extend(changes);
                    let (dd, _) = crate::joints::joint_details_and_model(
                        &text_of(&d, &keep_for(&touched)),
                        ask.library,
                        ask.bolts,
                        Some(&touched),
                    )?;
                    let mut ps = plans_first;
                    for (jid, p) in
                        plans_of(&dd, model, &touched, &settings, &joins, &order, &guard)
                    {
                        if let Some(x) = ps.iter_mut().find(|x| x.0 == jid) {
                            x.1 = p;
                        }
                    }
                    let mut merged = details.clone();
                    for jd in dd.joints {
                        if let Some(x) = merged.joints.iter_mut().find(|x| x.id == jd.id) {
                            *x = jd;
                        }
                    }
                    as_drawn_plan = Some((merged, model.cloned(), ps));
                    if turns.is_empty() {
                        (around_details, around_model) = crate::joints::joint_details_and_model(
                            &text_of(&planning.borrow(), &keep_around),
                            ask.library,
                            ask.bolts,
                            Some(&around),
                        )?;
                    }
                    first = None;
                    continue;
                }
            }
            done = Some(written);
        }
        if !useless.is_empty() {
            // L17 (L16's question 2): a turn that helps no joint after
            // writing, where a joint of its member was planned onto a plate
            // between a built-up member's angles (L15) — the turns are
            // weighed without them (L16) — is tried first with those joints
            // planned without them (the run's guard, as for a joint laid out
            // worse with them; planned with them again where that lays out
            // less there), each member once; refused only if it still helps
            // none.
            if wrote && settings.between_plates {
                let mut g = guard.borrow_mut();
                let mut retry: BTreeSet<String> = BTreeSet::new();
                for m in &useless {
                    if turn_nb_tried.contains(m) {
                        continue;
                    }
                    let js: Vec<&String> = members_here[m.as_str()]
                        .iter()
                        .filter(|j| {
                            targets.contains(*j)
                                && !g.no_between.contains(*j)
                                && !g.plain.contains(*j)
                                && !g.between_kept.contains(*j)
                                && outcomes.iter().any(|o| {
                                    &o.joint == *j
                                        && o.plan
                                            .notes
                                            .iter()
                                            .any(|n| n.contains(crate::joint_layout::BETWEEN_NOTE))
                                })
                        })
                        .collect();
                    if js.is_empty() {
                        continue;
                    }
                    turn_nb_tried.insert(m.clone());
                    retry.extend(js.into_iter().cloned());
                }
                if !retry.is_empty() {
                    for j in &retry {
                        let now = outcomes.iter().find(|o| &o.joint == j).map_or((0, 0), |o| {
                            if o.written {
                                (o.plan.ends.len(), o.plan.plates.len())
                            } else {
                                (0, 0)
                            }
                        });
                        g.no_between.insert(j.clone());
                        g.between_tried.insert(j.clone(), now);
                        touched.insert(j.clone());
                        if let Some(list) = nb_names.get(j) {
                            let mut doc = planning.borrow_mut();
                            let mut c = connection_edits::Connections::of(&doc);
                            for (m, h) in list {
                                run_named
                                    .entry((m.clone(), j.clone()))
                                    .or_insert_with(|| onto_in(&doc, m, j));
                                let _ = c.set(
                                    &mut doc,
                                    m,
                                    j,
                                    "onto",
                                    Some(&FieldValue::Word(h.clone())),
                                );
                            }
                        }
                    }
                    drop(g);
                    if settings.onto_search {
                        (around_details, around_model) = crate::joints::joint_details_and_model(
                            &text_of(&planning.borrow(), &keep_around),
                            ask.library,
                            ask.bolts,
                            Some(&around),
                        )?;
                    }
                    first = None;
                    continue;
                }
            }
            for m in useless {
                let at_joints: Vec<&str> = members_here[m.as_str()]
                    .iter()
                    .filter(|j| targets.contains(*j))
                    .map(String::as_str)
                    .collect();
                if let Some(j) = part_of.get(&m).and_then(|g| part_worse.get(g)) {
                    notes.push(format!(
                        "{m}: one part, {PART_NOT_TURNED}: {j} is laid out with fewer ends with \
                         the turn than without; its roll as before"
                    ));
                } else {
                    notes.push(format!(
                        "{m}: not turned: no joint of it is laid out with the turn ({} left for \
                         a hand detail); its roll as before",
                        at_joints.join(" and ")
                    ));
                }
                // Its joints and those of the members meeting there (their
                // ends' conditions read each other's).
                for j in members_here[m.as_str()].iter() {
                    for k in joint_members.get(j.as_str()).into_iter().flatten() {
                        touched.extend(
                            members_here[*k]
                                .iter()
                                .filter(|x| targets.contains(*x))
                                .cloned(),
                        );
                    }
                    if targets.contains(j) {
                        touched.insert(j.clone());
                    }
                }
                refused.insert(m);
            }
            continue;
        }
        let Some((result, after_count)) = done else {
            continue;
        };
        // (The run's notes so far kept apart: the run may be made again,
        // question 68.)
        let mut run_notes = notes.clone();
        for m in restored.keys() {
            if !turns.contains_key(m) {
                run_notes.push(format!(
                    "{m}: its automatic roll taken back (no joint of it laid out with it)"
                ));
            }
        }
        // L13: the ends laid onto a member that ends at the joint (not one
        // part, not running through): that member's own end bolts carry
        // their force too — followed through by the joint checks since L14
        // (`joint_groups::riders`); that member's own steel there not.
        let mut onto_ending: Vec<String> = Vec::new();
        for o in outcomes.iter().filter(|o| o.written) {
            let Some(j) = details.joint(&o.joint) else {
                continue;
            };
            for e in &o.plan.ends {
                let host = match &e.onto {
                    crate::joint_layout::Onto::Member(h) => h.as_str(),
                    crate::joint_layout::Onto::Plate(k) => match o.plan.plates.get(*k) {
                        Some(p) => p.on.as_str(),
                        None => continue,
                    },
                };
                let Some(h) = j.arrivals.iter().find(|a| a.member == host) else {
                    continue;
                };
                let runs = h.continuous.is_some()
                    || j.arrivals.iter().any(|c| {
                        c.member != h.member
                            && crate::joint_layout::angle_between_deg(h.direction, c.direction)
                                > 160.0
                    });
                if !runs && h.class.as_deref() != Some("leg") {
                    onto_ending.push(format!("{} onto {} at {}", e.member, h.member, o.joint));
                }
            }
        }
        if !onto_ending.is_empty() {
            run_notes.push(format!(
                "{} end(s) laid out onto a member that ends at the joint ({}{}): their forces go \
                 through that member's own end bolts, checked so by the joint checks (its end \
                 bolts' group and the bearing under them, L14; since L14's question 2 also that \
                 member's own steel at those bolts and a plate's own checks under them, under the \
                 larger of its own force and the resultant)",
                onto_ending.len(),
                onto_ending
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", "),
                if onto_ending.len() > 5 { ", …" } else { "" }
            ));
        }
        let run = LayoutRun {
            text: result,
            joints: outcomes,
            clashes: (clashes_before, after_count),
            notes: run_notes,
            seconds: start.elapsed().as_secs_f64(),
            in_line: in_line.clone(),
            splices: splices.clone(),
            leg_rolls: leg_rolls.clone(),
            weighed: Vec::new(),
            solved: Vec::new(),
            earlier: Vec::new(),
            earlier_out: false,
        };
        // O44 L34 (question 68, decided 2026-12-09,
        // [`LayoutSettings::turned_whole_first`]): a turn kept for a member
        // one of whose joints counts an end on a turned flat, with a joint
        // of it not whole, weighed by whole joints first over its joints —
        // the run made again with such turns taken back (all at once, each
        // member once); a turn whose member's joints are then whole more
        // often stays taken back, the others are kept: the run as written
        // with them where none is taken back, else made again with only
        // those taken back.
        if settings.turned_whole_first && settings.tilted_over_heel {
            let whole_at = |m: &str| -> usize {
                members_here[m]
                    .iter()
                    .filter(|j| {
                        targets.contains(*j)
                            && run.joints.iter().any(|o| &o.joint == *j && o.whole())
                    })
                    .count()
            };
            if let Some(trial) = whole_trial.take() {
                let back: Vec<(&String, usize, usize)> = trial
                    .with
                    .iter()
                    .filter_map(|(m, &w)| {
                        let without = whole_at(m);
                        (without > w).then_some((m, w, without))
                    })
                    .collect();
                if back.is_empty() {
                    let mut kept = trial.run;
                    kept.notes.push(format!(
                        "{} turn(s) of members with an end on a turned flat at one of their \
                         joints {TURNED_WHOLE_NOTE} (O44 L34, question 68): none taken back",
                        trial.with.len()
                    ));
                    kept.seconds = start.elapsed().as_secs_f64();
                    return Ok(kept);
                }
                notes = trial.notes;
                refused = trial.refused;
                for (m, w, without) in &back {
                    notes.push(format!(
                        "{m}: not turned: {TURNED_WHOLE_NOTE} (O44 L34, question 68), its \
                         joints are whole {without} time(s) without the turn and {w} with it (an \
                         end on a turned flat at one of them); its roll as before"
                    ));
                    refused.insert((*m).clone());
                }
                notes.push(format!(
                    "{} turn(s) of members with an end on a turned flat at one of their joints \
                     {TURNED_WHOLE_NOTE} (O44 L34, question 68): {} taken back",
                    trial.with.len(),
                    back.len()
                ));
                for m in trial.with.keys() {
                    touch_member(m, &mut touched);
                }
                first = None;
                continue;
            }
            let on_turned_flat = |j: &String| {
                run.joints.iter().any(|o| {
                    &o.joint == j
                        && o.written
                        && o.plan
                            .notes
                            .iter()
                            .any(|n| n.contains(crate::joint_layout::TURNED_OVER_NOTE))
                })
            };
            let cands: Vec<String> = turns
                .keys()
                .filter(|m| {
                    let js: Vec<&String> = members_here[m.as_str()]
                        .iter()
                        .filter(|j| targets.contains(*j))
                        .collect();
                    !whole_weighed.contains(**m)
                        && !part_of.get(**m).is_some_and(|g| part_turned.contains(g))
                        && js.iter().any(|j| on_turned_flat(j))
                        && whole_at(m) < js.len()
                })
                .map(|m| (*m).clone())
                .collect();
            if !cands.is_empty() {
                let with = cands.iter().map(|m| (m.clone(), whole_at(m))).collect();
                whole_weighed.extend(cands.iter().cloned());
                let before = refused.clone();
                for m in &cands {
                    touch_member(m, &mut touched);
                    refused.insert(m.clone());
                }
                whole_trial = Some(WholeTrial {
                    run,
                    with,
                    refused: before,
                    notes: notes.clone(),
                });
                continue;
            }
        }
        return Ok(run);
    }
}

/// (O44 L34, question 68, [`LayoutSettings::turned_whole_first`]) The run
/// as written with the turns weighed by whole joints, while it is made
/// again without them: that run, each such member's joints whole with its
/// turn, and the turns refused and the run's notes before.
struct WholeTrial {
    run: LayoutRun,
    with: BTreeMap<String, usize>,
    refused: BTreeSet<String>,
    notes: Vec<String>,
}

/// (O44 L34, question 68) The words for the turns weighed by whole joints
/// first, in the run's notes.
pub(crate) const TURNED_WHOLE_NOTE: &str = "weighed by whole joints first";

/// What [`other_faces`] keeps: the members turned half a turn, the notes,
/// and the plan with exactly those turned and the scratch guard it was
/// planned with (none: nothing kept).
type FacesKept = (Vec<String>, Vec<String>, Option<(Planned, Guard)>);

/// The joints planned with the turns given, and the scratch guard they were
/// planned with ([`other_faces`]).
type PlanTurned<'a> = &'a dyn Fn(&BTreeMap<String, f64>) -> Result<(Planned, Guard), String>;

/// L10: the ends `tries` on their flange's other face weighed against
/// `base` (planned with `turned`): each member half a turn, all at once,
/// then kept where its joints (of `members_here` asked, `targets`) lay out
/// more ends, or as many on fewer plates, none fewer at any of them, and
/// every end of it so moved lies no farther from the work point across the
/// flange than now; planned again with only those until each kept still
/// helps (at most [`FACE_ROUNDS`] plans). Those that help but lie farther
/// out are proposed in the notes. `plan`: the joints planned with the turns
/// given (a scratch guard).
fn other_faces(
    tries: &[crate::other_face::FaceTry],
    base: &Planned,
    turned: &BTreeMap<String, f64>,
    members_here: &BTreeMap<&str, &[String; 2]>,
    targets: &BTreeSet<String>,
    plan: PlanTurned<'_>,
) -> Result<FacesKept, String> {
    use crate::other_face::{counts_at, ends_moved, helps, stress_ratio};
    if tries.is_empty() {
        return Ok((Vec::new(), Vec::new(), None));
    }
    let half = |x: f64| {
        let mut d = x.to_degrees() + 180.0;
        if d > 180.0 {
            d -= 360.0;
        }
        ((d * 100.0).round() / 100.0).to_radians()
    };
    let joints_of = |m: &str| -> Vec<&str> {
        members_here
            .get(m)
            .map(|n| {
                n.iter()
                    .filter(|j| targets.contains(*j))
                    .map(String::as_str)
                    .collect()
            })
            .unwrap_or_default()
    };
    let with = |set: &BTreeSet<String>| -> BTreeMap<String, f64> {
        let mut w = turned.clone();
        for m in set {
            let x = w.get(m).copied().unwrap_or(0.0);
            w.insert(m.clone(), half(x));
        }
        w
    };
    let all: BTreeSet<String> = tries.iter().map(|t| t.member.clone()).collect();
    let (p1, g1) = plan(&with(&all))?;
    let mut words = Vec::new();
    let mut auto: BTreeSet<String> = BTreeSet::new();
    let mm = |v: f64| v.abs() * 1000.0;
    for m in &all {
        let js = joints_of(m);
        let (b, a) = (counts_at(&base.2, &js), counts_at(&p1.2, &js));
        if !helps(&b, &a) {
            continue;
        }
        let moved = ends_moved(m, &js, &base.2, &base.0);
        let farther = moved
            .iter()
            .filter(|x| x.4.abs() > x.3.abs() + 1e-4)
            .max_by(|x, y| (x.4.abs() - x.3.abs()).total_cmp(&(y.4.abs() - y.3.abs())));
        let sum = |v: &[(usize, usize)]| v.iter().fold((0, 0), |(e, p), (x, y)| (e + x, p + y));
        let ((e0, p0), (e1, p1)) = (sum(&b), sum(&a));
        match farther {
            None => {
                auto.insert(m.clone());
            }
            Some((j, host, to_inner, now, then)) => {
                let e = then.abs() - now.abs();
                let ratio = base
                    .0
                    .joint(j)
                    .and_then(|d| d.arrivals.iter().find(|x| &x.member == m))
                    .and_then(|x| stress_ratio(x, e));
                words.push(format!(
                    "{m}: half a turn onto the {} face of {host}'s flange at {j} would lay out \
                     {e1} ends on {p1} plates at its joints (now {e0} on {p0}; planned with the \
                     other faces tried) — proposed, not applied (L10, members on either side of \
                     a leg's flange): its leg {:.0} mm from the work point across the flange \
                     there, now {:.0} mm — {:.0} mm farther{}, not in the analysis",
                    if *to_inner { "inner" } else { "outer" },
                    mm(*then),
                    mm(*now),
                    e * 1000.0,
                    ratio.map_or(String::new(), |r| format!(
                        " (its bending stress e·A/W {r:.2} of its axial stress more)"
                    ))
                ));
            }
        }
    }
    // Planned again with only those kept, until each still helps.
    let mut set = auto;
    let mut last = if set == all { Some((p1, g1)) } else { None };
    for _ in 0..FACE_ROUNDS {
        if set.is_empty() || last.is_some() {
            break;
        }
        let (p, g) = plan(&with(&set))?;
        let keep: BTreeSet<String> = set
            .iter()
            .filter(|m| {
                let js = joints_of(m);
                helps(&counts_at(&base.2, &js), &counts_at(&p.2, &js))
            })
            .cloned()
            .collect();
        if keep == set {
            last = Some((p, g));
        } else {
            set = keep;
        }
    }
    let Some(last) = last.filter(|_| !set.is_empty()) else {
        return Ok((Vec::new(), words, None));
    };
    for m in &set {
        let js = joints_of(m);
        let sum = |v: Vec<(usize, usize)>| v.iter().fold((0, 0), |(e, p), (x, y)| (e + x, p + y));
        let (e0, p0) = sum(counts_at(&base.2, &js));
        let (e1, p1) = sum(counts_at(&last.0.2, &js));
        for (j, host, to_inner, now, then) in ends_moved(m, &js, &base.2, &base.0) {
            words.push(format!(
                "{m}: half a turn onto the {} face of {host}'s flange at {j} (L10, members on \
                 either side of a leg's flange): its joints lay out {e1} ends on {p1} plates \
                 (before {e0} on {p0}); its leg {:.0} mm from the work point across the flange, \
                 before {:.0} mm (no farther: nothing more left out of the analysis)",
                if to_inner { "inner" } else { "outer" },
                mm(then),
                mm(now),
            ));
        }
    }
    Ok((set.into_iter().collect(), words, Some(last)))
}

/// L10: the most plans [`other_faces`] makes to confirm the members it
/// keeps (the program's bound).
const FACE_ROUNDS: usize = 3;

/// L12: a chord's pieces turned together and the turn their joints say
/// (degrees), in words.
struct ChordGroup {
    members: Vec<String>,
    turn: f64,
    words: String,
}

/// L12: the chords of `d` whose joints say they are turned
/// ([`crate::piece_rolls`] of [`crate::joint_classes::chord_pieces`]): the
/// pieces in line turned alike taken together (one chord: every piece
/// named as another's partner, transitively), their flagged pieces' turns
/// all one way within [`crate::leg_roll::SPREAD_DEG`], the chord turned by
/// their middle; only where a flagged estimate lies at a joint asked and
/// `may` turn every piece. Deterministic (the members' order).
fn chord_groups(
    d: &JointDetails,
    targets: &BTreeSet<String>,
    may: &dyn Fn(&str) -> bool,
) -> Vec<ChordGroup> {
    let rolls = crate::piece_rolls(d, &crate::joint_classes::chord_pieces);
    // One chord: the pieces linked as partners.
    let mut root: BTreeMap<String, String> = BTreeMap::new();
    fn find(root: &mut BTreeMap<String, String>, m: &str) -> String {
        let mut x = m.to_owned();
        while let Some(p) = root.get(&x).filter(|p| **p != x) {
            x = p.clone();
        }
        root.insert(m.to_owned(), x.clone());
        x
    }
    for r in &rolls {
        root.entry(r.member.clone())
            .or_insert_with(|| r.member.clone());
        for p in &r.partners {
            root.entry(p.clone()).or_insert_with(|| p.clone());
            let (a, b) = (find(&mut root, &r.member), find(&mut root, p));
            if a != b {
                let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                root.insert(hi, lo);
            }
        }
    }
    let mut chords: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let members: Vec<String> = root.keys().cloned().collect();
    for m in members {
        let r = find(&mut root, &m);
        chords.entry(r).or_default().push(m);
    }
    let mut out = Vec::new();
    for ms in chords.into_values() {
        let flagged: Vec<&crate::LegRoll> = rolls
            .iter()
            .filter(|r| r.flagged() && ms.contains(&r.member))
            .collect();
        if flagged.is_empty()
            || !flagged
                .iter()
                .any(|r| r.estimates.iter().any(|e| targets.contains(&e.joint)))
            || !ms.iter().all(|m| may(m))
        {
            continue;
        }
        let mut turns: Vec<f64> = flagged.iter().filter_map(|r| r.turn).collect();
        turns.sort_by(f64::total_cmp);
        let (lo, hi) = (turns[0], turns[turns.len() - 1]);
        if lo.signum() != hi.signum() || hi - lo > crate::leg_roll::SPREAD_DEG {
            continue;
        }
        let mid = if turns.len() % 2 == 1 {
            turns[turns.len() / 2]
        } else {
            0.5 * (turns[turns.len() / 2 - 1] + turns[turns.len() / 2])
        };
        let turn = (mid * 100.0).round() / 100.0;
        out.push(ChordGroup {
            words: format!(
                "chord {} turned by {turn:+.2}° (L12, a chord turned against its joints: {})",
                ms.join(", "),
                flagged
                    .iter()
                    .map(|r| r.words())
                    .collect::<Vec<_>>()
                    .join("; ")
                    .replace("turn leg piece", "piece")
            ),
            members: ms,
            turn,
        });
    }
    out
}

/// Either leg of `a` may be its leg bolted (J3, [`crate::whole_roll`]): a
/// single equal-leg angle whose leg bolted is not given as both (an
/// equal-leg angle's long and short leg are alike). An unequal angle's leg
/// bolted is its design data: never changed.
fn either_leg(a: &crate::Arrival) -> bool {
    a.other_onto.is_none()
        && a.leg.value != Some(ohl_structures::connections::BoltedLeg::Both)
        && a.profile
            .as_ref()
            .and_then(|p| p.angle)
            .is_some_and(|g| (g.b - g.h).abs() <= 1e-9)
}

/// The joints asked in detail, their model and each one's plan.
type Planned = (
    JointDetails,
    Option<ohl_structures_fe::model::Model>,
    Vec<(String, JointPlan)>,
);

/// The plan of each joint of `details` among `targets` (in its order), the
/// code's edge distances from `model`; `order`: the tower's joints bottom
/// up, then out (L1 a and c); `guard`: the joints planned as today, and
/// those whose plan L1 changed (noted).
fn plans_of(
    details: &JointDetails,
    model: Option<&ohl_structures_fe::model::Model>,
    targets: &BTreeSet<String>,
    settings: &LayoutSettings,
    joins: &BTreeMap<String, Vec<Join>>,
    order: &JointOrder,
    guard: &std::cell::RefCell<Guard>,
) -> Vec<(String, JointPlan)> {
    let edge = edge_rule(model);
    // L1 (a): planned bottom up, then out (the joint a kind is planned at
    // the first of it in that order); listed in the file's order.
    let mut joints: Vec<&crate::JointDetail> = details
        .joints
        .iter()
        .filter(|j| targets.contains(&j.id))
        .collect();
    if settings.bottom_up {
        joints.sort_by_key(|j| order.rank_of(&j.id));
    }
    // Laid out once per kind (J4, [`crate::joint_kinds`]): a joint like
    // one planned before it (the tower's symmetry, a repeated panel; as
    // the planner reads them) takes that plan, mapped — checked after
    // writing in its own place like every joint, planned on its own where
    // it fails there.
    let kinds = if settings.once_per_kind {
        crate::joint_kinds::kinds_in(joints.iter().copied(), true)
    } else {
        BTreeMap::new()
    };
    let mut planned: BTreeMap<String, JointPlan> = BTreeMap::new();
    let mut out: BTreeMap<String, JointPlan> = BTreeMap::new();
    let mut g = guard.borrow_mut();
    let in_plan = settings.more_plates;
    let ctx_with =
        |j: &str, f: [bool; 9]| ctx_of(settings, order, j, (&BTreeSet::new(), &BTreeSet::new()), f);
    // (Speed only, 2026-11-28: the plans the pass below asks for at every
    // joint — its own, and today's for the guard — worked out side by side
    // on the machine's cores first and kept ([`crate::memo::warm`]); the
    // pass itself in its order, as before, finds them. Which joints take a
    // plan of their kind is known without planning: the first of a kind in
    // the order plans.)
    let mut warmed: BTreeMap<(&str, [bool; 9]), crate::memo::Key> = {
        let mut will_plan: BTreeSet<&str> = BTreeSet::new();
        let mut items: Vec<(&crate::JointDetail, Vec<crate::joint_layout::PlanCtx>)> = Vec::new();
        let mut flags: Vec<Vec<[bool; 9]>> = Vec::new();
        for j in &joints {
            let f = [
                g.plain.contains(&j.id),
                g.no_l11.contains(&j.id),
                g.no_between.contains(&j.id),
                g.no_level.contains(&j.id),
                g.no_lap.contains(&j.id),
                g.no_built.contains(&j.id),
                g.no_grown.contains(&j.id),
                g.no_back_in.contains(&j.id),
                g.no_turned.contains(&j.id),
            ];
            let any = f.iter().any(|x| *x) || settings.by_checks.asks_at(&j.id);
            let mapped = !any
                && kinds
                    .get(&j.id)
                    .is_some_and(|l| will_plan.contains(l.of.as_str()));
            let mut fs = Vec::new();
            if !mapped {
                fs.push(f);
                if !any {
                    will_plan.insert(j.id.as_str());
                }
            }
            if in_plan && !f[0] {
                fs.push([true, f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8]]);
            }
            if !fs.is_empty() {
                items.push((*j, fs.iter().map(|f| ctx_with(&j.id, *f)).collect()));
                flags.push(fs);
            }
        }
        let keys = crate::joint_layout::warm_plans(
            &items,
            settings,
            &edge,
            crate::joint_layout::NODE_LIMIT,
        );
        items
            .iter()
            .zip(&flags)
            .zip(keys)
            .flat_map(|(((j, _), fs), ks)| {
                fs.iter()
                    .zip(ks)
                    .map(|(f, k)| ((j.id.as_str(), *f), k))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let flags_of = |id: &str| {
        [
            g.plain.contains(id),
            g.no_l11.contains(id),
            g.no_between.contains(id),
            g.no_level.contains(id),
            g.no_lap.contains(id),
            g.no_built.contains(id),
            g.no_grown.contains(id),
            g.no_back_in.contains(id),
            g.no_turned.contains(id),
        ]
    };
    // (Speed only, O44 L35, 2026-12-06.) First each joint's own plan, in the
    // pass's order (its kind's plan mapped, as before); then the plans the
    // guard asks of those (each a function of the joint's plan and what the
    // run tells it, [`guard_asks`]) worked out side by side and kept; then
    // the pass over the joints as before, which finds them. A joint's own
    // plan reads none of what the guard keeps, so the two loops give what
    // the one did.
    let mut firsts: Vec<JointPlan> = Vec::with_capacity(joints.len());
    for j in &joints {
        let [
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ] = flags_of(&j.id);
        let own = |plain: bool| {
            let f = [
                plain,
                no_l11,
                no_between,
                no_level,
                no_lap,
                no_built,
                no_grown,
                no_back_in,
                no_turned_over,
            ];
            crate::joint_layout::plan_joint_ctx_keyed(
                warmed.get(&(j.id.as_str(), f)).copied(),
                j,
                settings,
                &edge,
                &BTreeMap::new(),
                &BTreeMap::new(),
                crate::joint_layout::NODE_LIMIT,
                &ctx_with(&j.id, f),
            )
        };
        // (L34, decision 23) A joint the checks asked something of is
        // planned on its own, never from its kind's plan.
        let asked = settings.by_checks.asks_at(&j.id);
        let p = match kinds
            .get(&j.id)
            .filter(|_| {
                !plain
                    && !no_l11
                    && !no_between
                    && !no_level
                    && !no_lap
                    && !no_built
                    && !no_grown
                    && !no_back_in
                    && !no_turned_over
                    && !asked
            })
            .and_then(|l| planned.get(&l.of).map(|p| (l, p)))
        {
            Some((l, rep)) => {
                let mut p = crate::joint_kinds::map_plan(rep, l);
                if let Some(of) = joints.iter().find(|x| x.id == l.of) {
                    crate::joint_kinds::map_hold_legs(&mut p, l, of, j);
                }
                p
            }
            None => {
                let p = own(plain);
                if !plain
                    && !no_l11
                    && !no_between
                    && !no_level
                    && !no_lap
                    && !no_built
                    && !no_grown
                    && !no_back_in
                    && !no_turned_over
                    && !asked
                {
                    planned.insert(j.id.clone(), p.clone());
                }
                p
            }
        };
        firsts.push(p);
    }
    {
        let mut items: Vec<(&crate::JointDetail, Vec<crate::joint_layout::PlanCtx>)> = Vec::new();
        let mut flags: Vec<Vec<[bool; 9]>> = Vec::new();
        for (j, p) in joints.iter().zip(&firsts) {
            let fs: Vec<[bool; 9]> = guard_asks(settings, j, p, flags_of(&j.id))
                .into_iter()
                .filter(|f| !warmed.contains_key(&(j.id.as_str(), *f)))
                .collect();
            if !fs.is_empty() {
                items.push((*j, fs.iter().map(|f| ctx_with(&j.id, *f)).collect()));
                flags.push(fs);
            }
        }
        let keys = crate::joint_layout::warm_plans(
            &items,
            settings,
            &edge,
            crate::joint_layout::NODE_LIMIT,
        );
        for (((j, _), fs), ks) in items.iter().zip(&flags).zip(keys) {
            for (f, k) in fs.iter().zip(ks) {
                warmed.insert((j.id.as_str(), *f), k);
            }
        }
    }
    for (j, p) in joints.iter().zip(firsts) {
        // (Read here, not by `flags_of`: the pass below changes the guard.)
        let plain = g.plain.contains(&j.id);
        let no_l11 = g.no_l11.contains(&j.id);
        let no_between = g.no_between.contains(&j.id);
        let no_level = g.no_level.contains(&j.id);
        let no_lap = g.no_lap.contains(&j.id);
        let no_built = g.no_built.contains(&j.id);
        let no_grown = g.no_grown.contains(&j.id);
        let no_back_in = g.no_back_in.contains(&j.id);
        let no_turned_over = g.no_turned.contains(&j.id);
        let own_with9 = |plain: bool,
                         no_l11: bool,
                         no_between: bool,
                         no_level: bool,
                         no_lap: bool,
                         no_built: bool,
                         no_grown: bool,
                         no_back_in: bool,
                         no_turned_over: bool| {
            let f = [
                plain,
                no_l11,
                no_between,
                no_level,
                no_lap,
                no_built,
                no_grown,
                no_back_in,
                no_turned_over,
            ];
            {
                crate::joint_layout::plan_joint_ctx_keyed(
                    warmed.get(&(j.id.as_str(), f)).copied(),
                    j,
                    settings,
                    &edge,
                    &BTreeMap::new(),
                    &BTreeMap::new(),
                    crate::joint_layout::NODE_LIMIT,
                    &ctx_with(&j.id, f),
                )
            }
        };
        let own_with7 = |plain: bool,
                         no_l11: bool,
                         no_between: bool,
                         no_level: bool,
                         no_lap: bool,
                         no_built: bool,
                         no_grown: bool| {
            own_with9(
                plain,
                no_l11,
                no_between,
                no_level,
                no_lap,
                no_built,
                no_grown,
                no_back_in,
                no_turned_over,
            )
        };
        let own_with6 = |plain: bool,
                         no_l11: bool,
                         no_between: bool,
                         no_level: bool,
                         no_lap: bool,
                         no_built: bool| {
            own_with7(
                plain, no_l11, no_between, no_level, no_lap, no_built, no_grown,
            )
        };
        let own_with5 =
            |plain: bool, no_l11: bool, no_between: bool, no_level: bool, no_lap: bool| {
                own_with6(plain, no_l11, no_between, no_level, no_lap, no_built)
            };
        let own_with4 = |plain: bool, no_l11: bool, no_between: bool, no_level: bool| {
            own_with5(plain, no_l11, no_between, no_level, no_lap)
        };
        let own_with3 = |plain: bool, no_l11: bool, no_between: bool| {
            own_with4(plain, no_l11, no_between, no_level)
        };
        let own_with = |plain: bool, no_l11: bool| own_with3(plain, no_l11, no_between);
        let own = |plain: bool| own_with(plain, no_l11);
        let asks = guard_asks(
            settings,
            j,
            &p,
            [
                plain,
                no_l11,
                no_between,
                no_level,
                no_lap,
                no_built,
                no_grown,
                no_back_in,
                no_turned_over,
            ],
        );
        let mut p = p;
        // (L16: an entry of a pass before, planned otherwise — with or
        // without the plates between —, out first: the guard compares with
        // this pass's plans only.)
        if !plain && !no_l11 {
            g.l11.remove(&j.id);
        }
        if in_plan && !plain && !g.named.contains(&j.id) {
            g.changed.remove(&j.id);
        }
        // L11: the plan without its steps, for the guard (only where one of
        // them said something here).
        if asks.contains(&[
            false,
            true,
            no_between,
            no_level,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]) && !plain
            && !no_l11
        {
            let pre = own_with(false, true);
            if pre.ends != p.ends || pre.plates != p.plates {
                g.l11.insert(j.id.clone(), pre.ends.len());
            }
        }
        // L15: the plan without the plates between a built-up member's
        // angles, for the guard (only where an end was planned across a
        // gap).
        // (L16: the entry of a pass before, planned otherwise, out first.)
        if !plain && !no_between {
            g.between.remove(&j.id);
        }
        if asks.contains(&[
            false,
            no_l11,
            true,
            no_level,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]) && !plain
            && !no_between
        {
            let pre = own_with3(false, no_l11, true);
            if pre.ends != p.ends || pre.plates != p.plates {
                g.between
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // L20: the plan without the level plates' bolts onto their second
        // holders, for the guard (only where a plate has them).
        if !plain && !no_level {
            g.level.remove(&j.id);
        }
        if asks.contains(&[
            false,
            no_l11,
            no_between,
            true,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]) && !plain
            && !no_level
        {
            let pre = own_with4(false, no_l11, no_between, true);
            if pre.ends != p.ends || pre.plates != p.plates {
                g.level
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // O44 L34 (the lap's joint-level comparison): the plan without the
        // lap first, for the guard (only where an end is lapped).
        // (The entry of a pass before, planned otherwise, out first.)
        if !plain && !no_lap {
            g.lap.remove(&j.id);
        }
        if asks.contains(&[
            false,
            no_l11,
            no_between,
            no_level,
            true,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]) && !plain
            && !no_lap
        {
            let pre = own_with5(false, no_l11, no_between, no_level, true);
            if pre.ends != p.ends || pre.plates != p.plates {
                g.lap
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // O44 L34 (decision 31, [`LayoutSettings::built_up_weighed`]): the
        // plan without the holding bolts of a plate on a built-up member's
        // angle, for the guard (only where a plate has them).
        // (The entry of a pass before, planned otherwise, out first.)
        // (Also at a joint planned as today, L1's guard: its plan keeps
        // the rule.)
        if !no_built {
            g.built.remove(&j.id);
        }
        if asks.contains(&[
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            true,
            no_grown,
            no_back_in,
            no_turned_over,
        ]) && !no_built
        {
            let pre = own_with6(plain, no_l11, no_between, no_level, no_lap, true);
            if pre.ends != p.ends || pre.plates != p.plates {
                g.built
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // O44 L34 (question 64, [`LayoutSettings::grown_weighed`]): the plan
        // without the growth of question 41 (b)'s two rules, for the guard
        // (only where a plate was grown along its member; also at a joint
        // planned as today, as decision 31's).
        // (The entry of a pass before, planned otherwise, out first.)
        if !no_grown {
            g.grown.remove(&j.id);
        }
        if asks.contains(&[
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            no_built,
            true,
            no_back_in,
            no_turned_over,
        ]) && !no_grown
        {
            let pre = own_with7(plain, no_l11, no_between, no_level, no_lap, no_built, true);
            if pre.ends != p.ends || pre.plates != p.plates {
                g.grown
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // O44 L34 (question 65, [`LayoutSettings::back_in_weighed`]): the
        // plan without question 58's seat on a flange's inner face, for the
        // guard (only where an end was so seated; also at a joint planned as
        // today, as decision 31's).
        // (The entry of a pass before, planned otherwise, out first.)
        if !no_back_in {
            g.back_in.remove(&j.id);
        }
        if asks.contains(&[
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            no_built,
            no_grown,
            true,
            no_turned_over,
        ]) && !no_back_in
        {
            let pre = own_with9(
                plain,
                no_l11,
                no_between,
                no_level,
                no_lap,
                no_built,
                no_grown,
                true,
                no_turned_over,
            );
            if pre.ends != p.ends || pre.plates != p.plates {
                g.back_in
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // O44 L34 (question 67, [`LayoutSettings::turned_weighed`]): the
        // plan without question 66's turned flat, for the guard (only where
        // an end lies on one; also at a joint planned as today, as decision
        // 31's).
        // (The entry of a pass before, planned otherwise, out first.)
        if !no_turned_over {
            g.turned.remove(&j.id);
        }
        if asks.contains(&[
            plain, no_l11, no_between, no_level, no_lap, no_built, no_grown, no_back_in, true,
        ]) && !no_turned_over
        {
            let pre = own_with9(
                plain, no_l11, no_between, no_level, no_lap, no_built, no_grown, no_back_in, true,
            );
            if pre.ends != p.ends || pre.plates != p.plates {
                g.turned
                    .insert(j.id.clone(), (pre.ends.len(), pre.plates.len()));
            }
        }
        // L1 (b, c in the plan): today's plan of the joint, for the guard.
        if in_plan && !plain {
            let today = own(true);
            if today.ends != p.ends || today.plates != p.plates {
                g.changed.insert(j.id.clone(), today.ends.len());
            }
        }
        p.joins = joins.get(&j.id).cloned().unwrap_or_default();
        out.insert(j.id.clone(), p);
    }
    details
        .joints
        .iter()
        .filter_map(|j| out.remove(&j.id).map(|p| (j.id.clone(), p)))
        .collect()
}

/// The plans the run's guard asks of joint `j` whose own plan is `p` (with
/// what the run tells it, `flags`: planned as today, without L11's steps,
/// without the plates between, without the level plates, without the lap
/// first, without the built-up member's holding bolts, without the growth
/// of question 41 (b)'s two rules — [`ctx_of`]): each
/// as those flags, in the order [`plans_of`] asks them — L11, L15, L20,
/// the lap, the built-up member's holds, the growth (O44 L35: worked out side by side
/// before the pass that asks them). Today's plan (L1) is not among them:
/// it is worked out with the joint's own.
fn guard_asks(
    settings: &LayoutSettings,
    j: &crate::JointDetail,
    p: &JointPlan,
    [
        plain,
        no_l11,
        no_between,
        no_level,
        no_lap,
        no_built,
        no_grown,
        no_back_in,
        no_turned_over,
    ]: [bool; 9],
) -> Vec<[bool; 9]> {
    let mut out = Vec::new();
    // L11: the plan without its steps (only where one of them said
    // something here).
    if !plain
        && !no_l11
        && (settings.plate_shift || settings.both_faces)
        && p.notes.iter().any(|n| {
            n.contains("within the longest pull-back")
                || n.contains("both faces of one plate")
                || n.contains("one part, their flanges in one plane")
        })
    {
        out.push([
            false,
            true,
            no_between,
            no_level,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]);
    }
    // L15: the plan without the plates between a built-up member's angles
    // (only where an end was planned across a gap).
    if !plain
        && !no_between
        && settings.between_plates
        && p.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::BETWEEN_NOTE))
    {
        out.push([
            false,
            no_l11,
            true,
            no_level,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]);
    }
    // L20: the plan without the level plates' bolts onto their second
    // holders (only where a plate has them). (Also where a plate's own
    // bolts onto the first holder were laid out on it grown along it, L20:
    // at a joint with three level ends.)
    let level_ends = j
        .arrivals
        .iter()
        .filter(|a| a.direction[2].abs() <= crate::joints::HORIZONTAL_OFF.to_radians().sin())
        .count();
    // (Item 2: where a plate in its member's own plane puts its axis
    // farther out than a plate's thickness.)
    // (L28: a plate bent once putting it more than a plate's thickness
    // out of or nearer the flange too.)
    let far_out = settings.own_offset_analysed
        && p.plates.iter().any(|q| {
            q.own.as_ref().is_some_and(|w| {
                if w.bend.is_some() {
                    w.out_more.abs() > q.thickness + 1e-9
                } else {
                    w.out_more > q.thickness + 1e-9
                }
            })
        });
    if !plain
        && !no_level
        && ((settings.level_plates
            && (p.plates.iter().any(|q| q.also.is_some())
                || (level_ends >= 3 && p.plates.iter().any(|q| q.hold.is_some()))))
            || far_out)
    {
        out.push([
            false,
            no_l11,
            no_between,
            true,
            no_lap,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]);
    }
    // O44 L34 (the lap's joint-level comparison): the plan without the lap
    // first (only where an end is lapped).
    if !plain
        && !no_lap
        && settings.lap_first
        && settings.lap_weighed
        && p.ends.iter().any(|e| e.lapped)
    {
        out.push([
            false,
            no_l11,
            no_between,
            no_level,
            true,
            no_built,
            no_grown,
            no_back_in,
            no_turned_over,
        ]);
    }
    // O44 L34 (decision 31): the plan without the holding bolts of a plate
    // on a built-up member's angle (only where a plate has them; also at a
    // joint planned as today).
    if !no_built
        && settings.built_up_holds
        && settings.built_up_weighed
        && p.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::BUILT_UP_HOLD))
    {
        out.push([
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            true,
            no_grown,
            no_back_in,
            no_turned_over,
        ]);
    }
    // O44 L34 (question 64, [`LayoutSettings::grown_weighed`]): the plan
    // without the growth of question 41 (b)'s two rules (only where a
    // plate was grown along its member; also at a joint planned as today).
    if !no_grown
        && settings.grown_weighed
        && (settings.hold_grown_wide || settings.short_grown)
        && p.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::GROWN_NOTE))
    {
        out.push([
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            no_built,
            true,
            no_back_in,
            no_turned_over,
        ]);
    }
    // O44 L34 (question 65, [`LayoutSettings::back_in_weighed`]): the plan
    // without question 58's seat on a flange's inner face (only where an
    // end was so seated; also at a joint planned as today).
    if !no_back_in
        && settings.back_in_weighed
        && settings.back_to_inner_face
        && p.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::BACK_INNER_NOTE))
    {
        out.push([
            plain,
            no_l11,
            no_between,
            no_level,
            no_lap,
            no_built,
            no_grown,
            true,
            no_turned_over,
        ]);
    }
    // O44 L34 (question 67, [`LayoutSettings::turned_weighed`]): the plan
    // without question 66's turned flat (only where an end lies on one;
    // also at a joint planned as today).
    if !no_turned_over
        && settings.turned_weighed
        && settings.tilted_over_heel
        && p.notes
            .iter()
            .any(|n| n.contains(crate::joint_layout::TURNED_OVER_NOTE))
    {
        out.push([
            plain, no_l11, no_between, no_level, no_lap, no_built, no_grown, no_back_in, true,
        ]);
    }
    out
}

/// What the run tells joint `j`'s plan: the members put onto a plate by the
/// clash rounds (L1 b), those bolted directly instead of on a plate (L2 c),
/// of the tower's body (L1 c), planned as today (the guard).
fn ctx_of(
    settings: &LayoutSettings,
    order: &JointOrder,
    j: &str,
    (plated, direct): (&BTreeSet<String>, &BTreeSet<String>),
    [
        plain,
        no_l11,
        no_between,
        no_level,
        no_lap,
        no_built,
        no_grown,
        no_back_in,
        no_turned_over,
    ]: [bool; 9],
) -> crate::joint_layout::PlanCtx {
    crate::joint_layout::PlanCtx {
        plated: plated.clone(),
        direct: direct.clone(),
        body: settings.direct_first && order.zone_of(j) == crate::Zone::Body,
        plain,
        no_l11,
        no_between,
        no_level,
        no_lap,
        no_built,
        no_grown,
        no_back_in,
        no_turned_over,
        // (L34, decision 23) What the checks asked at this joint.
        thick: settings.by_checks.thick_at(j),
        no_bend: settings.by_checks.no_bend_at(j),
        by_hand: settings.by_checks.by_hand_at(j),
    }
}

/// The run's guard on L1 (decided 2026-11-19, kept only where it helps):
/// the joints whose plan L1's choices changed (b and c in the plan, d's
/// members to bolt onto), with the ends today's plan of each lays out; a
/// joint laid out with fewer ends after the clash rounds is planned again
/// as today ([`Guard::plain`]).
#[derive(Debug, Default)]
struct Guard {
    /// Joint → the ends today's plan lays out there.
    changed: BTreeMap<String, usize>,
    /// The joints planned as today (L1 b and c off in the plan, d's choice
    /// taken back).
    plain: BTreeSet<String>,
    /// L11: the joints whose plan L11's steps changed, with the ends their
    /// plan without them lays out; a joint laid out with fewer ends after
    /// the clash rounds is planned again without them ([`Guard::no_l11`]).
    l11: BTreeMap<String, usize>,
    /// L11: the joints planned without L11's steps.
    no_l11: BTreeSet<String>,
    /// L15: the joints whose plan its plates between a built-up member's
    /// angles changed, with the ends and plates their plan without them
    /// lays out; a joint laid out with fewer ends after the clash rounds —
    /// or (L16) as many on more plates — is planned again without them
    /// ([`Guard::no_between`]).
    between: BTreeMap<String, (usize, usize)>,
    /// L15: the joints planned without the plates between.
    no_between: BTreeSet<String>,
    /// L16: the joints planned without the plates between by the guard,
    /// with the ends and plates they laid out with them after writing.
    between_tried: BTreeMap<String, (usize, usize)>,
    /// L16: the joints planned with the plates between again (without
    /// them they laid out less), no longer guarded so.
    between_kept: BTreeSet<String>,
    /// L16: the joints whose entry in [`Guard::changed`] L1 d's names made
    /// (today's ends before them; kept when the joint is planned again).
    named: BTreeSet<String>,
    /// L20: the joints whose plan a level plate's bolts onto its second
    /// holder, or (item 2) a plate in its member's own plane farther out,
    /// changed, with the ends and plates their plan without them lays out;
    /// a joint laid out with fewer ends after the clash rounds, or as many
    /// on more plates, is planned again without them ([`Guard::no_level`]).
    level: BTreeMap<String, (usize, usize)>,
    /// L20: the joints planned without the level plates' second holders.
    no_level: BTreeSet<String>,
    /// O44 L32: the joints L1's guard planned again as today, with what
    /// they laid out before ([`LayoutSettings::guard_taken_back`]).
    before_plain: BTreeMap<String, (usize, usize)>,
    /// O44 L32: what L1's names were at those joints (member, onto).
    plain_names: BTreeMap<String, Vec<(String, Option<String>)>>,
    /// O44 L32: the joints taken back to their plan before L1's guard
    /// (it laid them out worse), not guarded so again.
    unplain: BTreeSet<String>,
    /// O44 L34 (the lap's joint-level comparison,
    /// [`LayoutSettings::lap_weighed`]): the joints whose plan the lap
    /// first changed, with the ends and plates their plan without it lays
    /// out; a joint laid out with fewer ends after the clash rounds, or as
    /// many on more plates, is planned again without it
    /// ([`Guard::no_lap`]).
    lap: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned without the lap first.
    no_lap: BTreeSet<String>,
    /// O44 L34: the joints planned without the lap first by the guard,
    /// with the ends and plates they laid out with their laps after
    /// writing.
    lap_tried: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned with their laps again (without them
    /// they laid out less), no longer guarded so.
    lap_kept: BTreeSet<String>,
    /// O44 L34 (decision 31, [`LayoutSettings::built_up_weighed`]): the
    /// joints whose plan the holding bolts of a plate on a built-up
    /// member's angle changed, with the ends and plates their plan without
    /// them lays out; a joint laid out with fewer ends after the clash
    /// rounds, or as many on more plates, is planned again without them
    /// ([`Guard::no_built`]).
    built: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned without those holding bolts.
    no_built: BTreeSet<String>,
    /// O44 L34: the joints planned without them by the guard, with the
    /// ends and plates they laid out with them after writing.
    built_tried: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned with them again (without them they
    /// laid out less), no longer guarded so.
    built_kept: BTreeSet<String>,
    /// O44 L34 (question 64, [`LayoutSettings::grown_weighed`]): the
    /// joints whose plan the growth of question 41 (b)'s two rules
    /// changed, with the ends and plates their plan without it lays out; a
    /// joint laid out with fewer ends after the clash rounds, or as many on
    /// more plates, is planned again without it ([`Guard::no_grown`]).
    grown: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned without the growth.
    no_grown: BTreeSet<String>,
    /// O44 L34: the joints planned without the growth by the guard, with
    /// the ends and plates they laid out with it after writing.
    grown_tried: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned with the growth again (without it they
    /// laid out less), no longer guarded so.
    grown_kept: BTreeSet<String>,
    /// O44 L34 (question 65, [`LayoutSettings::back_in_weighed`]): the
    /// joints whose plan question 58's seat on a flange's inner face
    /// changed, with the ends and plates their plan without it lays out; a
    /// joint laid out with fewer ends after the clash rounds, or as many on
    /// more plates, is planned again without it ([`Guard::no_back_in`]).
    back_in: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned without the seat.
    no_back_in: BTreeSet<String>,
    /// O44 L34: the joints planned without the seat by the guard, with the
    /// ends and plates they laid out with it after writing.
    back_in_tried: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned with the seat again (without it they
    /// laid out less), no longer guarded so.
    back_in_kept: BTreeSet<String>,
    /// O44 L34 (question 67, [`LayoutSettings::turned_weighed`]): the
    /// joints whose plan question 66's turned flat changed, with the ends
    /// and plates their plan without it lays out; a joint laid out with
    /// fewer ends after the clash rounds, or as many on more plates, is
    /// planned again without it ([`Guard::no_turned`]).
    turned: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned without the turned flat.
    no_turned: BTreeSet<String>,
    /// O44 L34: the joints planned without the turned flat by the guard,
    /// with the ends and plates they laid out with it after writing.
    turned_tried: BTreeMap<String, (usize, usize)>,
    /// O44 L34: the joints planned with the turned flat again (without it
    /// they laid out less), no longer guarded so.
    turned_kept: BTreeSet<String>,
}

/// Join `x` at joint `j` written into `doc` (its end's `kind` and `onto`,
/// or `face` and `onto`); the fields written.
fn write_join(
    doc: &mut DocumentMut,
    conns: &mut connection_edits::Connections,
    j: &str,
    x: &Join,
    taken: &mut std::collections::HashSet<String>,
) -> (Vec<&'static str>, Option<String>) {
    let (f, v) = match x.how {
        JoinKind::Continuous => ("kind", "continuous"),
        JoinKind::Nested => ("face", "nested"),
        JoinKind::Spliced => {
            // Step 1c: a splice of covers, outer and inner on each leg
            // bolted, both ends onto it (the first free id).
            let id = write_splice(
                doc,
                conns,
                j,
                [&x.member, &x.onto],
                &x.covers,
                x.thickness,
                taken,
            );
            return (vec!["onto"], Some(id));
        }
    };
    let _ = conns.set(doc, &x.member, j, f, Some(&FieldValue::Word(v.into())));
    let _ = conns.set(
        doc,
        &x.member,
        j,
        "onto",
        Some(&FieldValue::Word(x.onto.clone())),
    );
    (vec![f, "onto"], None)
}

/// A `[[splice]]` at joint `j` joining `members` written into `doc`: its
/// covers outer and inner on each of `legs`, `thickness` thick, both ends
/// `onto` it; its id the first free `S1`, `S2`… of `taken` (taken then).
/// Step 1c's, and the leg splices confirmed (O44 J7,
/// [`crate::leg_splices::confirm`]).
pub(crate) fn write_splice(
    doc: &mut DocumentMut,
    conns: &mut connection_edits::Connections,
    j: &str,
    members: [&str; 2],
    legs: &[ohl_structures::connections::CoverLeg],
    thickness: f64,
    taken: &mut std::collections::HashSet<String>,
) -> String {
    let id = (1u64..)
        .map(|n| format!("S{n}"))
        .find(|x| !taken.contains(x))
        .expect("a free id");
    taken.insert(id.clone());
    let mut sp = Table::new();
    sp.insert("id", toml_edit::value(id.as_str()));
    sp.insert("joint", toml_edit::value(j));
    let mut list = Array::new();
    for m in members {
        list.push(m);
    }
    sp.insert("members", toml_edit::value(list));
    let mut covers = ArrayOfTables::new();
    for leg in legs {
        for face in ohl_structures::connections::CoverFace::ALL {
            let mut c = Table::new();
            c.insert("face", toml_edit::value(face.as_str()));
            c.insert("leg", toml_edit::value(leg.as_str()));
            c.insert("thickness", toml_edit::value(crate::mm_text(thickness)));
            covers.push(c);
        }
    }
    sp.insert("cover", Item::ArrayOfTables(covers));
    if doc
        .get("splice")
        .and_then(Item::as_array_of_tables)
        .is_none()
    {
        doc.insert("splice", Item::ArrayOfTables(ArrayOfTables::new()));
    }
    doc["splice"]
        .as_array_of_tables_mut()
        .expect("made above")
        .push(sp);
    for m in members {
        let _ = conns.set(doc, m, j, "onto", Some(&FieldValue::Word(id.clone())));
    }
    id
}

/// Provisional bolts `b` written at member `m`'s end at joint `j` (the
/// bolts' count and bolt or diameter, its gauge lines), as the layout
/// writes an end's that has none.
pub(crate) fn write_bolts(
    doc: &mut DocumentMut,
    conns: &mut connection_edits::Connections,
    m: &str,
    j: &str,
    b: &BoltArea,
) {
    let _ = conns.set(
        doc,
        m,
        j,
        "bolts",
        Some(&FieldValue::Bolts {
            count: b.count,
            bolt: b.bolt.clone(),
            diameter: b.bolt.is_none().then_some(b.diameter),
            hole: None,
            grade: None,
        }),
    );
    let _ = conns.set(doc, m, j, "gauge_lines", Some(&FieldValue::Count(b.lines)));
}

/// The ids in use in `doc` and `t`: its plates', splices' and members'.
pub(crate) fn ids_of(doc: &DocumentMut, t: &StructureType) -> std::collections::HashSet<String> {
    let mut out = ids_in(doc);
    out.extend(t.members.iter().map(|m| m.id.clone()));
    out
}

/// The ids in use in `doc`: its plates', splices' and members'.
fn ids_in(doc: &DocumentMut) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for key in ["plate", "splice", "member"] {
        if let Some(a) = doc.get(key).and_then(Item::as_array_of_tables) {
            out.extend(
                a.iter()
                    .filter_map(|x| x.get("id").and_then(Item::as_str).map(str::to_owned)),
            );
        }
    }
    out
}

/// (O44 L34, question 51, [`crate::LayoutSettings::one_part_together`])
/// The words of the run's note where a part of several pieces is turned as
/// a whole.
pub const PART_TURNED: &str = "turned together";
/// The words of the run's note where no one roll lays every end of a
/// part's pieces flat.
pub const PART_NOT_TURNED: &str = "not turned together";

/// The run's note of a member turned half a turn after its lapped end was
/// refused (O44 L34, question 24; [`crate::LayoutSettings::lap_turn_again`])
/// holds this.
pub const LAP_TURN_NOTE: &str = "turned half a turn after its lap was refused";

/// Half a turn more than the turn `x` (radians), as written: degrees to a
/// hundredth, within (−180°, 180°].
fn half_turn_more(x: f64) -> f64 {
    let mut d = x.to_degrees() + 180.0;
    if d > 180.0 {
        d -= 360.0;
    }
    ((d * 100.0).round() / 100.0).to_radians()
}

/// What the layout made, `id` at a joint, taken out of `doc` and `rec`: a
/// plate; a splice (step 1c) as it made it — one changed by hand since
/// (its covers not those written) is kept, the user's, its members' ends
/// onto it with it. Whether it was taken out.
/// [`take_out_made`] of each of `ids` (those taken out no longer in
/// `w.taken`), `w`'s index of the connections the file's again after it.
/// (Speed only, 2026-11-28: the plates among them taken out of the file in
/// one pass, [`connection_edits::remove_plates`] — the same file as one
/// after another: each removal only takes values and empty connections
/// out, whatever the order; a splice is taken out as before. The index is
/// read again only where a connection was dropped.)
fn take_out_all(doc: &mut DocumentMut, rec: &mut LayoutRecord, ids: &[String], w: &mut Writing) {
    if ids.is_empty() {
        return;
    }
    let before = connection_edits::connection_count(doc);
    let mut plates: Vec<&str> = Vec::new();
    for id in ids {
        // (2026-11-29) A plate's own bolts the layout gave are provisional
        // as (plate, joint): they go with the plate. (Before, a run again
        // that no longer made the plate at its joint — or made it under
        // another number — left the row in the record: the joint's panel
        // still said "provisional bolts" of a plate no longer there.)
        if let Some((j, _)) = rec.made.get(id) {
            rec.provisional.remove(&(id.clone(), j.clone()));
        }
        if rec.made.get(id).is_some_and(|(_, f)| !f.contains(SPLICE)) {
            // (A plate: [`take_out_made`]'s first case.)
            rec.made.remove(id);
            plates.push(id);
            w.taken.remove(id);
        } else if take_out_made(doc, rec, id) {
            w.taken.remove(id);
        }
    }
    connection_edits::remove_plates(doc, &plates);
    w.conns.after_tidy(doc, before);
}

fn take_out_made(doc: &mut DocumentMut, rec: &mut LayoutRecord, id: &str) -> bool {
    let Some((joint, fields)) = rec.made.remove(id) else {
        return false;
    };
    if !fields.contains(SPLICE) {
        connection_edits::remove_plate(doc, id);
        return true;
    }
    let cover = fields
        .iter()
        .find_map(|f| f.strip_prefix("cover "))
        .unwrap_or_default()
        .to_owned();
    let table = doc
        .get("splice")
        .and_then(Item::as_array_of_tables)
        .and_then(|a| {
            a.iter()
                .find(|x| x.get("id").and_then(Item::as_str) == Some(id))
        });
    let intact = table.is_some_and(|x| {
        x.get("cover")
            .and_then(Item::as_array_of_tables)
            .is_some_and(|c| {
                c.iter().all(|c| {
                    c.get("thickness").and_then(Item::as_str) == Some(cover.as_str())
                        && c.iter()
                            .all(|(k, _)| matches!(k, "face" | "leg" | "thickness"))
                })
            })
    });
    if intact {
        connection_edits::remove_splice(doc, id);
        return true;
    }
    // Changed by hand: kept, with its members' ends onto it.
    let members: Vec<String> = table
        .and_then(|x| x.get("members"))
        .and_then(Item::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    for m in members {
        if let Some(f) = rec.ends.get_mut(&(m, joint.clone())) {
            f.remove("onto");
        }
    }
    false
}

/// (O44 L34, question 73) The code's edge and end distances of a plate's
/// own holding bolts through a member: [`edge_rule`]'s for that member end
/// at a thickness (below 0, `joint_layout::PLATE_RULE`: the plate's own,
/// of no member's class, the weakest steel at the joint), the bolts of the
/// diameter given (none: the member's own).
pub(crate) type HoldRule<'a> = &'a dyn Fn(&crate::Arrival, f64, Option<f64>) -> Option<(f64, f64)>;

/// [`HoldRule`] from `model`: the model's members with their bolts' (and
/// their ends' bolts') diameter set to the holding bolts' — and, for a
/// plate's own, no member a redundant — made once per diameter, asked as
/// [`edge_rule`] asks (the weakest steel at the joint for a plate's own);
/// answers kept.
fn hold_rule(
    model: Option<&ohl_structures_fe::model::Model>,
) -> impl Fn(&crate::Arrival, f64, Option<f64>) -> Option<(f64, f64)> + '_ {
    use ohl_structures_fe::model::Model;
    type Pair = (Model, Model);
    type Answers = BTreeMap<(usize, usize, u64, u64), Option<(f64, f64)>>;
    let own = edge_rule(model);
    let by_d: std::cell::RefCell<BTreeMap<u64, std::rc::Rc<Pair>>> =
        std::cell::RefCell::new(BTreeMap::new());
    let answers: std::cell::RefCell<Answers> = std::cell::RefCell::new(BTreeMap::new());
    let index: std::sync::OnceLock<BTreeMap<&str, usize>> = std::sync::OnceLock::new();
    let weakest: std::sync::OnceLock<BTreeMap<usize, f64>> = std::sync::OnceLock::new();
    move |a: &crate::Arrival, thick: f64, d: Option<f64>| -> Option<(f64, f64)> {
        let Some(d) = d else {
            return own(a, thick);
        };
        let m0 = model?;
        let idx = *index
            .get_or_init(|| {
                let mut ix = BTreeMap::new();
                for (k, x) in m0.members.iter().enumerate() {
                    ix.entry(x.id.as_str()).or_insert(k);
                }
                ix
            })
            .get(a.member.as_str())?;
        let key = (idx, a.end, thick.to_bits(), d.to_bits());
        if let Some(r) = answers.borrow().get(&key) {
            return *r;
        }
        let pair = std::rc::Rc::clone(by_d.borrow_mut().entry(d.to_bits()).or_insert_with(|| {
            let mut m = m0.clone();
            for x in &mut m.members {
                if let Some(b) = &mut x.design.bolts {
                    b.diameter = d;
                }
                for e in x.design.ends.iter_mut().flatten() {
                    if let Some(b) = &mut e.bolts {
                        b.diameter = Some(d);
                    }
                }
            }
            let mut plain = m.clone();
            for x in &mut plain.members {
                if x.design.class == Some(ohl_structures_fe::design::MemberClass::Redundant) {
                    x.design.class = None;
                }
            }
            std::rc::Rc::new((m, plain))
        }));
        let fu = (thick < 0.0)
            .then(|| {
                let w = weakest.get_or_init(|| {
                    let mut w = BTreeMap::new();
                    for x in &m0.members {
                        if let Some(u) = m0.sections.get(x.section).and_then(|s| s.ultimate) {
                            for n in [x.i, x.j] {
                                w.entry(n)
                                    .and_modify(|v: &mut f64| *v = v.min(u))
                                    .or_insert(u);
                            }
                        }
                    }
                    w
                });
                let x = &m0.members[idx];
                w.get(&if a.end == 0 { x.i } else { x.j }).copied()
            })
            .flatten();
        let m = if thick < 0.0 { &pair.1 } else { &pair.0 };
        let r = crate::member_view::rules_in(m, idx, a.end, None, Some((thick.abs(), fu)))
            .map(|r| (r.edge, r.end));
        answers.borrow_mut().insert(key, r);
        r
    }
}

/// The code's edge and end distances of a member end's bolts in a part
/// of a thickness, from `model` (none: no model, or no rule). (O44 L34,
/// question 70 (a), `joint_layout::PLATE_RULE`) A thickness below
/// 0 asks for the part as a **plate**: its own rules at that thickness,
/// as the plate's checks take every plate — of no member's class (a
/// redundant's lower minimums are the member's, not the plate's) and, its
/// material not given, of the weakest steel of the members at the joint
/// (the checks take the weakest of those onto the plate, never weaker:
/// on the safe side).
fn edge_rule(
    model: Option<&ohl_structures_fe::model::Model>,
) -> impl Fn(&crate::Arrival, f64) -> Option<(f64, f64)> + Sync + '_ {
    // (The same member end and thickness asked again: the same answer, the
    // code plugin not asked again — a joint's plan asks each many times.
    // Asked from several threads where the plans are worked out side by
    // side, [`crate::memo::warm`].)
    type Answers = std::collections::HashMap<(usize, usize, u64), Option<(f64, f64)>>;
    let index: std::sync::OnceLock<std::collections::HashMap<&str, usize>> =
        std::sync::OnceLock::new();
    let answers: std::sync::RwLock<Answers> = std::sync::RwLock::new(Answers::new());
    // (Question 70 (a)) The model with no member a redundant, for a plate's
    // own rules (made once, when first asked).
    let plain: std::sync::OnceLock<ohl_structures_fe::model::Model> = std::sync::OnceLock::new();
    // The weakest steel's ultimate strength at each node (made once).
    let weakest: std::sync::OnceLock<std::collections::HashMap<usize, f64>> =
        std::sync::OnceLock::new();
    move |a: &crate::Arrival, thick: f64| -> Option<(f64, f64)> {
        let m0 = model?;
        let m = if thick < 0.0 {
            plain.get_or_init(|| {
                let mut p = m0.clone();
                for x in &mut p.members {
                    if x.design.class == Some(ohl_structures_fe::design::MemberClass::Redundant) {
                        x.design.class = None;
                    }
                }
                p
            })
        } else {
            m0
        };
        // (The key keeps the sign: a plate's answer apart from the end's.)
        let asked = thick;
        let thick = thick.abs();
        // (The first member of that id, as before; the plain model's
        // members are the model's, in the same order.)
        let idx = *index
            .get_or_init(|| {
                let mut ix = std::collections::HashMap::new();
                for (k, x) in m0.members.iter().enumerate() {
                    ix.entry(x.id.as_str()).or_insert(k);
                }
                ix
            })
            .get(a.member.as_str())?;
        let key = (idx, a.end, asked.to_bits());
        if let Some(r) = answers.read().ok().and_then(|g| g.get(&key).copied()) {
            return r;
        }
        let fu = (asked < 0.0)
            .then(|| {
                let w = weakest.get_or_init(|| {
                    let mut w = std::collections::HashMap::new();
                    for x in &m0.members {
                        if let Some(u) = m0.sections.get(x.section).and_then(|s| s.ultimate) {
                            for n in [x.i, x.j] {
                                w.entry(n)
                                    .and_modify(|v: &mut f64| *v = v.min(u))
                                    .or_insert(u);
                            }
                        }
                    }
                    w
                });
                let x = &m0.members[idx];
                w.get(&if a.end == 0 { x.i } else { x.j }).copied()
            })
            .flatten();
        let r = crate::member_view::rules_in(m, idx, a.end, None, Some((thick, fu)))
            .map(|r| (r.edge, r.end));
        if let Ok(mut g) = answers.write() {
            g.insert(key, r);
        }
        r
    }
}

/// The joints of a file in detail (those given, else all asked).
type DetailsOf<'a> =
    dyn Fn(&DocumentMut, Option<&BTreeSet<String>>) -> Result<JointDetails, String> + 'a;

/// A joint planned again with the members given left for a hand detail,
/// each with why.
type Replan<'a> = dyn Fn(
        &str,
        &BTreeMap<String, String>,
        &BTreeMap<String, (f64, String)>,
        &BTreeSet<String>,
        &BTreeSet<String>,
    ) -> Option<JointPlan>
    + 'a;

/// [`Replan`]'s plans of several joints (each with its members left for a
/// hand detail, least cuts, members tried on a plate and bolted directly)
/// worked out side by side and kept for the run ([`crate::memo::warm_each`]).
type WarmReplans<'a> = dyn Fn(&[ReplanAsk<'_>]) + 'a;

/// A joint's plan again as [`Replan`] is asked it: the joint, the members
/// left for a hand detail with why, the least cuts, the members tried on a
/// plate and those bolted directly.
type ReplanAsk<'a> = (
    &'a str,
    &'a BTreeMap<String, String>,
    &'a BTreeMap<String, (f64, String)>,
    &'a BTreeSet<String>,
    &'a BTreeSet<String>,
);

/// What [`write_rounds`] writes with.
struct Rounds<'a> {
    doc0: &'a DocumentMut,
    t: &'a StructureType,
    record: &'a LayoutRecord,
    ask: &'a RunAsk<'a>,
    targets: &'a BTreeSet<String>,
    /// The rolls turned before at the joints asked, back as written.
    restored: &'a BTreeMap<String, String>,
    /// This run's turns.
    turns: &'a BTreeMap<&'a String, f64>,
    roll_of: &'a dyn Fn(&str) -> f64,
    roll_text: &'a dyn Fn(&str) -> String,
    hand_plates: &'a [OldPlate],
    /// The joints asked in detail (those given, else all asked).
    at: &'a DetailsOf<'a>,
    /// A joint planned again with members left for a hand detail.
    replan: &'a Replan<'a>,
    /// The plans [`Rounds::replan`] will be asked for (each joint's first
    /// in a round), worked out side by side first (O44 L35).
    warm_replans: &'a WarmReplans<'a>,
    /// A member's class rank (leg, bracing, redundant, other).
    class_rank: &'a dyn Fn(&str) -> u8,
    /// The joints in detail as they were planned (L14).
    planned: &'a JointDetails,
}

/// How many times a joint is planned again without the members whose
/// laid-out parts would clash, before it is taken back whole.
const CLASH_ROUNDS: usize = 6;

/// How many other members an end left for a hand detail is tried onto
/// (L1 d, [`LayoutSettings::onto_search`]): the program's bound on the
/// extra work, not a standard's.
pub const ONTO_TRIES: usize = 2;

/// The words a kept as-drawn plan's note starts its reasons with (O44 L34,
/// decision 29, question 41): what follows says, member by member, why the
/// plan with the run's name for what it bolts onto did not lay it out.
pub const NAMED_WHY: &str = "; with the name — ";

/// Why the plan of a joint with the run's name for what `member` bolts
/// onto (`host`) did not keep it (O44 L34, question 41): the outcome's own
/// words for the member (the plan's, or a clash after writing), or that it
/// was laid out there and the joint was no better for it.
fn why_named(o: &JointOutcome, member: &str, host: Option<&str>) -> String {
    let onto = host.map(|h| format!(" onto {h}")).unwrap_or_default();
    let start = format!("{member}: ");
    let words: Vec<&str> = o
        .hand
        .iter()
        .filter_map(|w| w.strip_prefix(start.as_str()))
        .collect();
    if !words.is_empty() {
        format!("{member}{onto}: {}", words.join("; "))
    } else if o.written && o.plan.ends.iter().any(|e| e.member == member) {
        format!("{member}{onto}: laid out there, the joint no better for it")
    } else if !o.written {
        format!(
            "{member}{onto}: the joint not written{}",
            o.hand
                .first()
                .map(|w| format!(" ({w})"))
                .unwrap_or_default()
        )
    } else {
        format!("{member}{onto}: not laid out there")
    }
}

/// The reasons of [`why_named`] as the end of the as-drawn note (nothing
/// where there are none).
fn named_why(why: &[String]) -> String {
    if why.is_empty() {
        String::new()
    } else {
        format!("{NAMED_WHY}{}", why.join(" | "))
    }
}

/// How many passes of a run take out the names of the members it named
/// but does not lay out (L8, [`LayoutSettings::as_drawn`]): the program's
/// bound on the extra work, not a standard's.
pub const AS_DRAWN_PASSES: usize = 2;

/// What `m`'s end at joint `j` bolts onto as `doc` gives it (none: not
/// given).
fn onto_in(doc: &DocumentMut, m: &str, j: &str) -> Option<String> {
    field_in(doc, m, j, "onto")
}

/// `m`'s end at joint `j`: its field `field` as `doc` gives it (a word).
fn field_in(doc: &DocumentMut, m: &str, j: &str, field: &str) -> Option<String> {
    doc.get("connection")
        .and_then(Item::as_array_of_tables)
        .and_then(|a| {
            a.iter().find(|t| {
                t.get("member").and_then(Item::as_str) == Some(m)
                    && t.get("joint").and_then(Item::as_str) == Some(j)
            })
        })
        .and_then(|t| t.get(field))
        .and_then(Item::as_str)
        .map(str::to_owned)
}

/// How many times an end laid out is pulled back past what it would run
/// into before it is left as it was (J1, 2026-11-19).
const PULLS: usize = 3;

/// A joint of a clash round to plan again ([`write_rounds`]): its place in
/// the outcomes, the clashes said, the ends pulled back, those tried on a
/// plate and bolted directly this round, those tried on a plate before, the
/// ends bolted directly, and the members tried on a plate and bolted
/// directly in all.
struct Pending {
    at: usize,
    bad: Vec<String>,
    pull: BTreeMap<String, (f64, String)>,
    trying: BTreeMap<String, String>,
    dtrying: BTreeMap<String, String>,
    tried: BTreeSet<String>,
    direct_now: BTreeSet<String>,
    pl: BTreeSet<String>,
    dl: BTreeSet<String>,
}

/// The plans of `outcomes` written into the file as it was, with the rolls
/// (those turned before at the joints asked back, this run's turns on
/// them); then the clash check: a joint whose laid-out parts run into
/// anything is planned again without the members in those clashes (left
/// as they were, with the clash; tuning on real towers, 2026-11-18: one
/// member's clash no longer takes the whole joint back), up to
/// [`CLASH_ROUNDS`] times, then taken back whole. The file after and the
/// clashes at the joints asked after.
///
/// `memo`: each joint as an earlier pass of the run left it; a joint of
/// `reuse` planned as then (its members' rolls the same) is taken as then,
/// not checked again (the same joint gives the same check). Updated.
fn write_rounds(
    r: &Rounds<'_>,
    outcomes: &mut [JointOutcome],
    memo: &mut BTreeMap<String, Checked>,
    reuse: &BTreeSet<String>,
    // (O44 L34, question 73) The code's edge and end distances of a plate's
    // holding bolts ([`hold_rule`]).
    edge: HoldRule<'_>,
) -> Result<(String, usize), String> {
    let ask = r.ask;
    let mut take_back: BTreeSet<String> = BTreeSet::new();
    // Each joint's clashes after (the joints asked), and the joints to
    // check in the next round (none: all of them).
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    // The members left at each joint for a clash, with why.
    let mut except: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    // The least cuts the clashes asked for at each joint (J1: an end
    // pulled back past what it ran into before it is left), and how many
    // times each end was so pulled back.
    let mut floors: BTreeMap<String, BTreeMap<String, (f64, String)>> = BTreeMap::new();
    let mut pulls: BTreeMap<(String, String), usize> = BTreeMap::new();
    // L1 (b): the members at each joint put onto a plate for a clash (or a
    // misfit) instead of being pulled back or left.
    let mut plated: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // L2 (c): the members at each joint bolted directly for a clash instead
    // of on their plate.
    let mut directed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // The plates' outlines cut at the heel, by joint and plate (kept while
    // the joint's plan stays).
    let mut outlines: BTreeMap<(String, usize), Vec<[f64; 3]>> = BTreeMap::new();
    // The plans as planned, and the joints taken as an earlier pass left
    // them.
    let planned: Vec<JointPlan> = outcomes.iter().map(|o| o.plan.clone()).collect();
    let mut known: BTreeSet<String> = BTreeSet::new();
    for o in outcomes.iter_mut() {
        let Some(c) = memo
            .get(&o.joint)
            .filter(|c| reuse.contains(&o.joint) && c.planned == o.plan)
        else {
            continue;
        };
        o.plan = c.plan.clone();
        if c.taken_back {
            take_back.insert(o.joint.clone());
            o.hand = c.hand.clone();
        }
        except.insert(o.joint.clone(), c.except.clone());
        floors.insert(o.joint.clone(), c.floors.clone());
        plated.insert(o.joint.clone(), c.plated.clone());
        directed.insert(o.joint.clone(), c.directed.clone());
        for (k, x) in &c.outlines {
            outlines.insert((o.joint.clone(), *k), x.clone());
        }
        counts.insert(o.joint.clone(), c.clashes);
        known.insert(o.joint.clone());
    }
    let mut check: Option<BTreeSet<String>> = (!known.is_empty()).then(|| {
        r.targets
            .iter()
            .filter(|j| !known.contains(*j))
            .cloned()
            .collect()
    });
    let mut round = 0;
    let result = loop {
        let mut doc = r.doc0.clone();
        let mut rec = r.record.clone();
        rec.settings = Some(RecordSettings::of(ask.settings));
        rec.set_practice(
            ask.settings
                .practice
                .as_ref()
                .and_then(|p| p.plugin.as_ref()),
        );
        // The rolls (the members of the joints asked): those turned before
        // back, then the turns of this run.
        // (Speed only, 2026-11-28: the members found by id once.)
        let members_of = ohl_structure_edit::edits::Members::of(&doc);
        for (m, roll) in r.restored {
            members_of.put_roll(&mut doc, m, roll);
            rec.rolled.remove(m);
        }
        for (m, turn) in r.turns {
            members_of.set_roll(&mut doc, m, (r.roll_of)(m) + turn);
            rec.rolled.insert((*m).clone(), (r.roll_text)(m));
        }
        let mut w = Writing::of(&doc, r.t);
        // First the plates the layout made at the joints written or cleared
        // now taken out, so their ids are free (the ids a run gives do not
        // hang on a run before's: a run again identical); then each such
        // joint's old automatic values out and its plan written.
        let going: Vec<String> = rec
            .made
            .iter()
            .filter(|(_, (j, _))| {
                outcomes.iter().any(|o| {
                    &o.joint == j
                        && ((o.plan.laid_out() && !take_back.contains(&o.joint))
                            || (o.plan.ends.is_empty() && o.plan.hand.is_empty()))
                })
            })
            .map(|(id, _)| id.clone())
            .collect();
        take_out_all(&mut doc, &mut rec, &going, &mut w);
        for o in outcomes.iter_mut() {
            o.written = false;
            o.plates.clear();
            if !take_back.contains(&o.joint) {
                o.hand = o.plan.hand.clone();
            }
            if !o.plan.laid_out() || take_back.contains(&o.joint) {
                if o.plan.ends.is_empty() && o.plan.hand.is_empty() {
                    // Nothing to lay out: the old automatic values go.
                    strip_joint(&mut doc, r.t, &mut rec, &o.joint, ask.replace_hand, &mut w);
                    rec.joints.remove(&o.joint);
                    rec.hand.remove(&o.joint);
                } else if !o.hand.is_empty() {
                    rec.hand.insert(o.joint.clone(), o.hand.join("; "));
                }
                continue;
            }
            strip_joint(&mut doc, r.t, &mut rec, &o.joint, ask.replace_hand, &mut w);
            if ask.settings.base_holds
                && let Some(j) = r.planned.joint(&o.joint)
            {
                // L14: the base member's end bolts as a plate's holding
                // bolts, applied to a plan as it is written (the joint in
                // detail as it was planned). L16: what an end left as it is
                // bolts onto as the file written gives it — the joint's old
                // automatic values out (a name the run gave only while
                // planning is not written for it).
                let joint = o.joint.clone();
                let bare = &doc;
                crate::joint_layout::hold_by_base(&mut o.plan, j, &|m| onto_in(bare, m, &joint));
                o.hand = o.plan.hand.clone();
            }
            o.plates = write_plan(
                &mut doc,
                r.t,
                r.record,
                &mut rec,
                &o.plan,
                ask,
                r.hand_plates,
                &mut w,
            );
            o.written = true;
            rec.joints.insert(o.joint.clone());
            if o.plan.hand.is_empty() {
                rec.hand.remove(&o.joint);
            } else {
                rec.hand.insert(o.joint.clone(), o.plan.hand.join("; "));
            }
        }
        w.conns.tidy(&mut doc);
        // The plates' outlines worked out round their bolts, cut at the
        // flange's heel by half the gap (clear of the other face's), written
        // (automatic); those of a joint planned as before as before.
        let heels: Vec<OutlinePass> = outcomes
            .iter()
            .filter(|o| o.written)
            .flat_map(|o| {
                o.plates
                    .iter()
                    .zip(&o.plan.plates)
                    .enumerate()
                    .filter(|(k_, (_, p))| {
                        p.heel.is_some()
                            || p.reach.is_some()
                            || !p.cuts.is_empty()
                            || !p.notches.is_empty()
                            // (O44 L34, question 73) Held by bolts of its
                            // own: written where its drawn outline comes
                            // too near them.
                            || (ask.settings.hold_plate_distances && grows_round_holds(&o.plan, *k_))
                    })
                    .map(|(k, (id, p))| {
                        (
                            (o.joint.clone(), k),
                            id.clone(),
                            p.heel,
                            p.reach.clone(),
                            p.cuts.clone(),
                            p.notches.clone(),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let new: BTreeSet<String> = heels
            .iter()
            .filter(|(key, _, _, _, _, _)| !outlines.contains_key(key))
            .map(|(key, _, _, _, _, _)| key.0.clone())
            .collect();
        if !new.is_empty() {
            // The record first: the drawing reads its marks.
            rec.write(&mut doc);
            let mid = (r.at)(&doc, Some(&new))?;
            for (key, id, heel, reach, cuts, notches) in &heels {
                if outlines.contains_key(key) {
                    continue;
                }
                let Some(p) = mid
                    .joints
                    .iter()
                    .flat_map(|j| &j.plates)
                    .find(|p| &p.id == id)
                else {
                    continue;
                };
                // Step 4: round the seams of the plates welded to it in
                // their members' own planes too, on its side of each.
                let mut outline = p.outline.clone();
                if let Some(rc) = reach {
                    let mut pts = outline.clone();
                    pts.extend(rc.points.iter().copied());
                    let along = sub3(rc.points[1], rc.points[0]);
                    outline = crate::joints::face_hull(&pts, rc.points[0], rc.normal, along, 0.0);
                    for (at, side) in &rc.keep_to {
                        outline = clip3(&outline, |q| dot3(sub3(q, *at), *side) + 1e-9);
                    }
                }
                // (O44 L34, question 73) Round its own holding bolts with
                // the larger of the member's and the plate's distances,
                // every way; a plate drawn round them already so, with
                // nothing else to write: its outline left to the drawing.
                let plan_of = outcomes.iter().find(|o| o.joint == key.0).map(|o| &o.plan);
                if ask.settings.hold_plate_distances
                    && plan_of.is_some_and(|q| grows_round_holds(q, key.1))
                {
                    match round_holds(&outline, p, edge) {
                        Some(grown) => outline = grown,
                        None if heel.is_none()
                            && reach.is_none()
                            && cuts.is_empty()
                            && notches.is_empty() =>
                        {
                            outlines.insert(key.clone(), Vec::new());
                            continue;
                        }
                        None => {}
                    }
                }
                let half = ask.settings.gap / 2.0;
                let mut cut = match heel {
                    Some((heel, across)) => clip3(&outline, |q| {
                        (0..3).map(|k| (q[k] - heel[k]) * across[k]).sum::<f64>() - half
                    }),
                    None => outline,
                };
                // (L2's follow-up a) A short plate cut straight short of
                // what it would still run into.
                for (at, n) in cuts {
                    cut = clip3(&cut, |q| 1e-9 - dot3(sub3(q, *at), *n));
                }
                // (O44 L34, question 41 (a)) Notched round the members
                // standing in its thickness, as planned; a notch the
                // outline as drawn cannot take (it would be a hole or cut
                // it in two) is left out — the clash check after writing
                // then finds the member in the plate and takes the ends
                // back.
                for n in notches {
                    if let Some(q) = crate::notch::bite3(&cut, n) {
                        cut = q;
                    }
                }
                outlines.insert(key.clone(), cut);
            }
        }
        for (key, id, _, _, _, _) in &heels {
            if let Some(cut) = outlines.get(key)
                && cut.len() >= 3
                && connection_edits::set_plate_outline(&mut doc, id, cut).is_ok()
                && let Some(m) = rec.made.get_mut(id)
            {
                m.1.insert("outline".into());
            }
        }
        rec.write(&mut doc);
        if check.as_ref().is_some_and(BTreeSet::is_empty) {
            break doc;
        }
        let after = (r.at)(&doc, check.as_ref())?;
        for j in &after.joints {
            if r.targets.contains(&j.id) {
                counts.insert(j.id.clone(), j.clashes.len());
            }
        }
        let mut next: BTreeSet<String> = BTreeSet::new();
        // (Speed only, O44 L35, 2026-12-06.) The joints to plan again, each
        // with what its first plan again is made of, found first, joint by
        // joint as before; those plans worked out side by side; then each
        // joint planned again in turn, as before (it finds its first plan
        // kept). What a joint is planned again with is its own: the loop in
        // two gives what the one did.
        let mut pending: Vec<Pending> = Vec::new();
        for (oi, o) in outcomes.iter_mut().enumerate().filter(|(_, o)| o.written) {
            if check.as_ref().is_some_and(|c| !c.contains(&o.joint)) {
                continue;
            }
            let Some(j) = after.joint(&o.joint) else {
                continue;
            };
            let laid: BTreeSet<&str> = o
                .plan
                .ends
                .iter()
                .map(|e| e.member.as_str())
                .chain(o.plan.joins.iter().map(|x| x.member.as_str()))
                .chain(
                    o.plan
                        .joins
                        .iter()
                        .filter(|x| x.how == JoinKind::Spliced)
                        .map(|x| x.onto.as_str()),
                )
                .collect();
            // The members laid out a part is of (a plate: those on it; a
            // cover of a splice it made: the two it joins).
            let ours = |x: &crate::ClashPart| -> Vec<String> {
                match x {
                    // (L9, 2026-11-21: a flat plate with plates in their
                    // members' own planes welded to it — nothing bolted on
                    // it, perhaps — is those members' too: before, its
                    // clashes were nobody's and stayed written.) (L21) Its
                    // own holding bolts are the plate's.
                    crate::ClashPart::Plate(id) | crate::ClashPart::PlateBolt { plate: id, .. } => {
                        o.plates
                            .iter()
                            .position(|p| p == id)
                            .map(|k| {
                                let mut m = o.plan.plates[k].members.clone();
                                for q in &o.plan.plates {
                                    if q.own.as_ref().is_some_and(|w| w.welded_to == k) {
                                        m.extend(q.members.iter().cloned());
                                    }
                                }
                                m
                            })
                            .unwrap_or_default()
                    }
                    crate::ClashPart::Cover(id, _) => j
                        .splices
                        .iter()
                        .find(|s| &s.id == id)
                        .and_then(|s| {
                            o.plan.joins.iter().find(|x| {
                                x.how == JoinKind::Spliced
                                    && s.members.contains(&x.member)
                                    && s.members.contains(&x.onto)
                            })
                        })
                        .map(|x| vec![x.member.clone(), x.onto.clone()])
                        .unwrap_or_default(),
                    other => other
                        .member()
                        .filter(|m| laid.contains(m))
                        .map(|m| vec![m.to_owned()])
                        .unwrap_or_default(),
                }
            };
            // A member left for a hand detail is as it was: its clashes
            // are said with it, they do not take the rest back — unless
            // its place is kept free (J2, below).
            let left = |x: &crate::ClashPart| {
                x.member()
                    .is_some_and(|m| o.plan.hand_members.iter().any(|h| h == m))
            };
            // A plate it would make named by where it lies (its id is not
            // kept when the joint is left as it was).
            let name = |x: &crate::ClashPart| match x {
                crate::ClashPart::Plate(id) => o
                    .plates
                    .iter()
                    .position(|p| p == id)
                    .map(|k| format!("a plate on {}", o.plan.plates[k].on))
                    .unwrap_or_else(|| x.words()),
                crate::ClashPart::PlateBolt {
                    plate: id, piece, ..
                } => o
                    .plates
                    .iter()
                    .position(|p| p == id)
                    .map(|k| {
                        format!(
                            "the {} of a holding bolt of a plate on {}",
                            piece.words(),
                            o.plan.plates[k].on
                        )
                    })
                    .unwrap_or_else(|| x.words()),
                other => other.words(),
            };
            let mut bad: Vec<String> = Vec::new();
            let mut out: BTreeMap<String, String> = BTreeMap::new();
            let mut pull: BTreeMap<String, (f64, String)> = BTreeMap::new();
            for c in &j.clashes {
                let (a, b) = (ours(&c.a), ours(&c.b));
                // J2 (2026-11-19): a member left for a hand detail keeps
                // its place: what is laid out may not run into it either.
                // (An end laid out, its steel or bolts: a plate may lie
                // under the member left — its hand detail may bolt it
                // there —, and the members joined first keep theirs.)
                let kept = |x: &crate::ClashPart| {
                    x.member()
                        .is_some_and(|m| o.plan.kept_free.iter().any(|h| h == m))
                };
                let end = |x: &crate::ClashPart| {
                    x.member()
                        .is_some_and(|m| o.plan.ends.iter().any(|e| e.member == m))
                };
                if (a.is_empty() && b.is_empty())
                    || (left(&c.a) && !(end(&c.b) && kept(&c.a)))
                    || (left(&c.b) && !(end(&c.a) && kept(&c.b)))
                {
                    continue;
                }
                let words = format!(
                    "{} and {} would run {:.0} mm into each other",
                    name(&c.a),
                    name(&c.b),
                    (c.depth * 1000.0).max(1.0)
                );
                // Left: the side laid out; of two, a member before a
                // plate's members, then the later class (redundants before
                // bracing), then the larger id.
                let worse = |x: &[String]| {
                    (
                        x.len() == 1,
                        x.iter().map(|m| (r.class_rank)(m)).max().unwrap_or(0),
                        x.iter().max().cloned().unwrap_or_default(),
                    )
                };
                let pick_a = !a.is_empty() && (b.is_empty() || worse(&a) >= worse(&b));
                let side = if pick_a { a } else { b };
                let why = format!("laid out, {words} (left as it was)");
                // J1: first pulled back past what it ran into (a few times,
                // while rounds are left), then left as it was.
                for m in side {
                    let cut = o
                        .plan
                        .ends
                        .iter()
                        .find(|e| e.member == m)
                        .and_then(|e| e.cut);
                    let dir = j
                        .arrivals
                        .iter()
                        .find(|x| x.member == m)
                        .map(|x| x.direction);
                    let n = pulls
                        .get(&(o.joint.clone(), m.clone()))
                        .copied()
                        .unwrap_or(0);
                    match (cut, dir) {
                        (Some(cut), Some(d)) if n < PULLS && round + 2 < CLASH_ROUNDS => {
                            let along = dot3(sub3(c.at, j.position), d);
                            let f = (cut.max(along) + c.depth + ask.settings.gap).max(cut + 0.001);
                            let f = (f * 1000.0 - 1e-9).ceil() / 1000.0;
                            let e = pull.entry(m).or_insert((f, why.clone()));
                            if f > e.0 {
                                *e = (f, why.clone());
                            }
                        }
                        _ => {
                            out.entry(m).or_insert_with(|| why.clone());
                        }
                    }
                }
                bad.push(words);
            }
            // J9 and D16 (2026-11-19): an end laid directly onto a member
            // as that member is written (laid out here, or left as it was:
            // then as the file has it, not as planned) — each bolt's hole
            // within that member's flange and on its steel where it ends at
            // the joint (the joint checks' own rule). Else left as it was
            // too, said, and the joint planned again.
            for e in &o.plan.ends {
                let crate::joint_layout::Onto::Member(h) = &e.onto else {
                    continue;
                };
                if out.contains_key(&e.member) {
                    continue;
                }
                let (Some(a), Some(host)) = (
                    j.arrivals.iter().find(|x| x.member == e.member),
                    j.arrivals.iter().find(|x| &x.member == h),
                ) else {
                    continue;
                };
                if let Some(why) = misfit_on(j, a, host) {
                    let words = format!("{}: {why}", e.member);
                    out.insert(
                        e.member.clone(),
                        format!("laid out, {why} (left as it was)"),
                    );
                    bad.push(words);
                }
            }
            // (2026-11-20, found measuring L1) The holes of the ends laid
            // directly onto a member (or the run it is one part of) not
            // overlapping each other's or those of the other ends onto it
            // as written (an end on its flange's outer face and one on its
            // inner face bolted through the same place) — the joint
            // checks' own rule; else the later end (class, then id) left
            // as it was too, said.
            {
                let run_of = |m: &str| -> String {
                    j.arrivals
                        .iter()
                        .find(|x| x.member == m)
                        .and_then(|x| x.continuous.clone())
                        .map_or_else(|| m.to_owned(), |c| c.min(m.to_owned()))
                };
                let laid: BTreeSet<&str> = o
                    .plan
                    .ends
                    .iter()
                    .filter(|e| matches!(e.onto, Onto::Member(_)))
                    .map(|e| e.member.as_str())
                    .collect();
                let rank = |m: &str| ((r.class_rank)(m), m.to_owned());
                let onto: Vec<&crate::Arrival> = j
                    .arrivals
                    .iter()
                    .filter(|x| {
                        x.onto
                            .value
                            .as_ref()
                            .is_some_and(|h| j.arrivals.iter().any(|y| &y.member == h))
                    })
                    .collect();
                let hole = |x: &crate::Arrival| {
                    x.bolts
                        .value
                        .as_ref()
                        .map_or(0.0, |b| b.hole.unwrap_or(b.diameter))
                };
                for e in onto.iter().filter(|x| laid.contains(x.member.as_str())) {
                    if out.contains_key(&e.member) {
                        continue;
                    }
                    let he = run_of(e.onto.value.as_deref().unwrap_or_default());
                    let clash = onto.iter().find(|x| {
                        x.member != e.member
                            && run_of(x.onto.value.as_deref().unwrap_or_default()) == he
                            && !(laid.contains(x.member.as_str())
                                && rank(&x.member) > rank(&e.member))
                            // (L34) The end it shares its one bolt with, on
                            // the flange's other face: one hole, one bolt.
                            && e.shares.as_ref().is_none_or(|s| s.with != x.member)
                            && e.bolt_points.iter().any(|p| {
                                x.bolt_points
                                    .iter()
                                    .any(|q| holes_overlap(*p, hole(e), *q, hole(x)))
                            })
                    });
                    if let Some(x) = clash {
                        let why = format!("its holes in {he} would overlap those of {}", x.member);
                        out.insert(
                            e.member.clone(),
                            format!("laid out, {why} (left as it was)"),
                        );
                        bad.push(format!("{}: {why}", e.member));
                    }
                }
            }
            // (2026-11-20, found measuring L1) A plate's own bolts onto the
            // member it lies on (a bent plate's flat, J2b) each within its
            // outline and on that member's steel as written — the joint
            // checks' own rules; else the
            // members on the plate (and on what is bent or welded to it)
            // left as they were too, said, and the joint planned again.
            for (k, id) in o.plates.iter().enumerate() {
                let Some(pd) = j.plates.iter().find(|p| &p.id == id) else {
                    continue;
                };
                // (L20: and its own bolts onto a second member, alike.)
                for h in pd.holding_ends() {
                    // (And on that member's steel where it ends at the joint,
                    // past its cut: as for an end bolted onto it.)
                    let start =
                        j.arrivals
                            .iter()
                            .find(|x| x.member == h.member)
                            .and_then(|host| {
                                let ends = host.continuous.is_none()
                                    && !j.arrivals.iter().any(|b| {
                                        b.continuous.as_deref() == Some(host.member.as_str())
                                    });
                                (ends && host.cut.known())
                                    .then(|| (host.cut.value.unwrap_or(0.0), host.direction))
                            });
                    let outside = pd.outline.len() >= 3
                        && h.bolt_points.iter().any(|at| {
                            crate::plate_checks::ray_to_outline(&pd.outline, *at, h.direction)
                                .is_none()
                        });
                    let beyond = start.is_some_and(|(c, d)| {
                        h.bolt_points
                            .iter()
                            .any(|at| dot3(sub3(*at, j.position), d) < c - 0.001)
                    });
                    // (J2b fix, 2026-11-20) Nor through a hole of that member's
                    // own end or of an end bolted onto it (or onto the run it is
                    // one part of), as written — the joint checks' own rule.
                    let hole_of = |x: &crate::Arrival| {
                        x.bolts
                            .value
                            .as_ref()
                            .map_or(0.0, |b| b.hole.unwrap_or(b.diameter))
                    };
                    let run = |m: &str| {
                        m == h.member
                            || j.arrivals.iter().any(|x| {
                                (x.member == h.member && x.continuous.as_deref() == Some(m))
                                    || (x.member == m && x.continuous.as_deref() == Some(&h.member))
                            })
                    };
                    let overlap = j
                        .arrivals
                        .iter()
                        .filter(|x| {
                            x.member == h.member || x.onto.value.as_deref().is_some_and(run)
                        })
                        .find(|x| {
                            // (L34) Its holes taken on the flange's outer
                            // face, also where the plate lies on the inner.
                            x.bolt_points.iter().any(|q| {
                                h.bolt_points.iter().any(|p| {
                                    let p = crate::joints::held_hole(h, *p);
                                    holes_overlap(p, hole_of(h), *q, hole_of(x))
                                })
                            })
                        })
                        .map(|x| x.member.clone());
                    if !outside && !beyond && overlap.is_none() {
                        continue;
                    }
                    let on = o.plan.plates.get(k).map_or("?", |p| p.on.as_str());
                    let why = if outside {
                        format!(
                            "a plate on {on}: its own bolts onto {} would lie outside its outline",
                            h.member
                        )
                    } else if beyond {
                        format!(
                            "a plate on {on}: its own bolts onto {} would lie beyond the end of its \
                         steel (not one part through the joint)",
                            h.member
                        )
                    } else {
                        format!(
                            "a plate on {on}: its own bolts onto {} would overlap the holes of {}",
                            h.member,
                            overlap.as_deref().unwrap_or("?")
                        )
                    };
                    for (i, p) in o.plan.plates.iter().enumerate() {
                        if i == k || p.own.as_ref().is_some_and(|w| w.welded_to == k) {
                            for m in &p.members {
                                out.entry(m.clone())
                                    .or_insert_with(|| format!("laid out, {why} (left as it was)"));
                            }
                        }
                    }
                    bad.push(why);
                    break;
                }
            }
            // (L2, 2026-11-20, found measuring) The bolts of each member on
            // a plate the layout made within the plate's outline as written
            // (a plate in its member's own plane, a bent plate's flat: their
            // outlines laid out in the plan) — the joint checks' own rule;
            // else that member left as it was too, said.
            for id in &o.plates {
                let Some(pd) = j.plates.iter().find(|p| &p.id == id) else {
                    continue;
                };
                if pd.outline.len() < 3 {
                    continue;
                }
                for a in crate::joints::bolted_onto(&j.arrivals, id) {
                    if out.contains_key(&a.member) {
                        continue;
                    }
                    let outside = a.bolt_points.iter().any(|at| {
                        crate::plate_checks::ray_to_outline(&pd.outline, *at, a.direction).is_none()
                    });
                    if outside {
                        let on = o
                            .plates
                            .iter()
                            .position(|p| p == id)
                            .map_or("?", |k| o.plan.plates[k].on.as_str());
                        let why = format!(
                            "its bolts on a plate on {on} would lie outside the plate's outline"
                        );
                        out.insert(
                            a.member.clone(),
                            format!("laid out, {why} (left as it was)"),
                        );
                        bad.push(format!("{}: {why}", a.member));
                    }
                }
                // (L2's follow-up a) A plate stopping short of the work
                // point, cut straight: every bolt on it its end and edge
                // distances from the outline as written (the joint details'
                // words); else the member left as it was, said.
                let short = o
                    .plates
                    .iter()
                    .position(|p| p == id)
                    .is_some_and(|k| o.plan.plates[k].short);
                if short {
                    for note in &pd.notes {
                        let Some(m) = note
                            .split_once(" of ")
                            .and_then(|(_, r)| r.split_once(' '))
                            .map(|(m, _)| m.to_owned())
                            .filter(|_| note.contains("from its edge"))
                        else {
                            continue;
                        };
                        if out.contains_key(&m) {
                            continue;
                        }
                        let why = format!(
                            "its bolts on a plate on {} would lie nearer the plate's edge than \
                             their distances",
                            o.plates
                                .iter()
                                .position(|p| p == id)
                                .map_or("?", |k| o.plan.plates[k].on.as_str())
                        );
                        out.insert(m.clone(), format!("laid out, {why} (left as it was)"));
                        bad.push(format!("{m}: {why}"));
                    }
                }
            }
            // (L2, 2026-11-20, found measuring) A member not laid out here
            // bolting onto one that is: its bolts, where they are, still
            // within that member's flange and on its steel as written (the
            // joint checks' own rule, as for an end laid onto a member left
            // as it was); else the member laid out left as it was, said. (A
            // member left for a hand detail is not asked: its hand detail
            // places its bolts, J2.)
            for x in &j.arrivals {
                if o.plan.ends.iter().any(|e| e.member == x.member)
                    || o.plan.hand_members.contains(&x.member)
                {
                    continue;
                }
                let Some(h) = x.onto.value.as_deref() else {
                    continue;
                };
                if out.contains_key(h) || !o.plan.ends.iter().any(|e| e.member == h) {
                    continue;
                }
                let Some(host) = j.arrivals.iter().find(|a| a.member == h) else {
                    continue;
                };
                if let Some(w) = misfit_on(j, x, host) {
                    let why = format!("{} (as it is) would then not fit onto it: {w}", x.member);
                    out.insert(h.to_owned(), format!("laid out, {why} (left as it was)"));
                    bad.push(format!("{h}: {why}"));
                }
            }
            // O44 L34 step 3 (decision 7,
            // [`LayoutSettings::holds_required`]): a plate this plan made
            // that nothing holds **as written** (the honest count's own
            // look, [`crate::not_whole::unheld`]) is not kept — the ends on
            // it left as they were, said (first tried bolted directly where
            // their bolts land, L2 c below), and the joint planned again.
            if ask.settings.holds_required {
                for u in crate::not_whole::unheld(j) {
                    let Some(k) = u
                        .plates
                        .iter()
                        .find_map(|id| o.plates.iter().position(|p| p == id))
                    else {
                        continue;
                    };
                    let why = format!(
                        "a plate on {} for it would be held by nothing as written (no bolts of \
                         its own onto a member, no member's end bolts holding it, none of the \
                         bolts on it through a flange)",
                        o.plan.plates[k].on
                    );
                    for m in &u.members {
                        if out.contains_key(m) || !o.plan.ends.iter().any(|e| &e.member == m) {
                            continue;
                        }
                        out.insert(m.clone(), format!("laid out, {why} (left as it was)"));
                        bad.push(format!("{m}: {why}"));
                    }
                }
            }
            if bad.is_empty() {
                continue;
            }
            for m in out.keys() {
                pull.remove(m);
            }
            // L1 (b), decided 2026-11-19 ("maybe increase slightly the
            // possibility of having plates"): an end bolted directly that
            // would be left as it was — or pulled back past its longest
            // pull-back — tried on a plate first (once), while a round is
            // left to check it; kept where the plan then lays it out.
            let tried: BTreeSet<String> = plated.get(&o.joint).cloned().unwrap_or_default();
            let direct_now: BTreeSet<String> = o
                .plan
                .ends
                .iter()
                .filter(|e| matches!(e.onto, Onto::Member(_)))
                .map(|e| e.member.clone())
                .collect();
            let may_plate = |m: &str| {
                ask.settings.more_plates
                    && round + 2 < CLASH_ROUNDS
                    && direct_now.contains(m)
                    && !tried.contains(m)
            };
            let mut trying: BTreeMap<String, String> = BTreeMap::new();
            out.retain(|m, why| {
                if may_plate(m) {
                    trying.insert(m.clone(), why.clone());
                    false
                } else {
                    true
                }
            });
            // L2 (c), 2026-11-20: an end on a plate that would be left as it
            // was bolted directly instead where its bolts land (once), while
            // a round is left to check it; kept where the plan lays it out.
            let dtried: BTreeSet<String> = directed.get(&o.joint).cloned().unwrap_or_default();
            let on_plate: BTreeSet<String> = o
                .plan
                .ends
                .iter()
                .filter(|e| matches!(e.onto, Onto::Plate(_)))
                .map(|e| e.member.clone())
                .collect();
            let mut dtrying: BTreeMap<String, String> = BTreeMap::new();
            out.retain(|m, why| {
                if ask.settings.clash_tries
                    && round + 2 < CLASH_ROUNDS
                    && on_plate.contains(m)
                    && !dtried.contains(m)
                {
                    dtrying.insert(m.clone(), why.clone());
                    false
                } else {
                    true
                }
            });
            let mut dl = dtried.clone();
            dl.extend(dtrying.keys().cloned());
            let fl = floors.entry(o.joint.clone()).or_default();
            for (m, f) in &pull {
                *pulls.entry((o.joint.clone(), m.clone())).or_default() += 1;
                fl.insert(m.clone(), f.clone());
            }
            let ex = except.entry(o.joint.clone()).or_default();
            ex.extend(out);
            let mut pl = tried.clone();
            pl.extend(trying.keys().cloned());
            pending.push(Pending {
                at: oi,
                bad,
                pull,
                trying,
                dtrying,
                tried,
                direct_now,
                pl,
                dl,
            });
        }
        if round + 1 < CLASH_ROUNDS && pending.len() > 1 {
            let asks: Vec<_> = pending
                .iter()
                .filter_map(|p| {
                    let j = outcomes[p.at].joint.as_str();
                    Some((j, except.get(j)?, floors.get(j)?, &p.pl, &p.dl))
                })
                .collect();
            (r.warm_replans)(&asks);
        }
        for Pending {
            at,
            bad,
            pull,
            mut trying,
            dtrying,
            tried,
            direct_now,
            mut pl,
            mut dl,
        } in pending
        {
            let o = &mut outcomes[at];
            let may_plate = |m: &str| {
                ask.settings.more_plates
                    && round + 2 < CLASH_ROUNDS
                    && direct_now.contains(m)
                    && !tried.contains(m)
            };
            let fl = floors.entry(o.joint.clone()).or_default();
            let ex = except.entry(o.joint.clone()).or_default();
            let plan_now = |ex: &BTreeMap<String, String>,
                            fl: &BTreeMap<String, (f64, String)>,
                            pl: &BTreeSet<String>,
                            dl: &BTreeSet<String>| {
                (round + 1 < CLASH_ROUNDS)
                    .then(|| (r.replan)(&o.joint, ex, fl, pl, dl))
                    .flatten()
            };
            let mut again = plan_now(ex, fl, &pl, &dl);
            if ask.settings.more_plates {
                let laid = |p: &Option<JointPlan>, m: &str| {
                    p.as_ref()
                        .is_some_and(|p| p.ends.iter().any(|e| e.member == m))
                };
                // Pulled back past its longest pull-back (left by the plan):
                // on a plate instead.
                let lost: Vec<String> = pull
                    .keys()
                    .filter(|m| may_plate(m) && !laid(&again, m))
                    .cloned()
                    .collect();
                if !lost.is_empty() {
                    for m in &lost {
                        if let Some((_, why)) = fl.remove(m) {
                            trying.insert(m.clone(), why);
                        }
                        pl.insert(m.clone());
                    }
                    again = plan_now(ex, fl, &pl, &dl);
                }
                // Not laid out on a plate either: left as it was.
                let failed: Vec<String> = trying
                    .keys()
                    .filter(|m| !laid(&again, m))
                    .cloned()
                    .collect();
                if !failed.is_empty() {
                    for m in &failed {
                        pl.remove(m);
                        ex.insert(m.clone(), trying[m].clone());
                    }
                    again = plan_now(ex, fl, &pl, &dl);
                }
            }
            // (L2 c) Not laid out bolted directly either: left as it was.
            if !dtrying.is_empty() {
                let failed: Vec<String> = dtrying
                    .keys()
                    .filter(|m| {
                        !again
                            .as_ref()
                            .is_some_and(|p| p.ends.iter().any(|e| &e.member == *m))
                    })
                    .cloned()
                    .collect();
                if !failed.is_empty() {
                    for m in &failed {
                        dl.remove(m);
                        ex.insert(m.clone(), dtrying[m].clone());
                    }
                    again = plan_now(ex, fl, &pl, &dl);
                }
            }
            plated.insert(o.joint.clone(), pl);
            directed.insert(o.joint.clone(), dl);
            let again = again.filter(JointPlan::laid_out);
            match again {
                Some(p) => {
                    outlines.retain(|(j, _), _| j != &o.joint);
                    o.plan = p;
                }
                None => {
                    // A splice whose place is not known first (its legs
                    // drawn lapped, as given: often what the rest runs
                    // into).
                    o.hand = o
                        .plan
                        .left
                        .iter()
                        .filter(|w| w.contains(crate::joint_layout::SPLICE_UNKNOWN))
                        .cloned()
                        .chain(bad.into_iter().map(|w| format!("laid out: {w}")))
                        .chain(o.plan.hand.iter().cloned())
                        .collect();
                    take_back.insert(o.joint.clone());
                }
            }
            next.insert(o.joint.clone());
        }
        if next.is_empty() {
            break doc;
        }
        round += 1;
        check = Some(next);
    };
    // The plates, connections and generators written at the end of the
    // file, in that order and each in its list's order (not where an
    // earlier run's text had some of them): the same layout gives the same
    // text (a run again identical).
    let mut result = result;
    for key in ["splice", "plate", "connection", "generator"] {
        if let Some(mut item) = result.remove(key) {
            if let Some(a) = item.as_array_of_tables_mut() {
                for t in a.iter_mut() {
                    // (L29) Their sub-tables too (a plate's `[plate.bend]`,
                    // `[[plate.weld]]`…): with the positions they were read
                    // at, a table after the plates in the file (a
                    // `[layout_practice]` at its end) put them before their
                    // own entry — a file that no longer read.
                    unplace(t);
                }
            }
            result.insert(key, item);
        }
    }
    let after_count = r
        .targets
        .iter()
        .map(|j| counts.get(j).copied().unwrap_or(0))
        .sum();
    for (o, p) in outcomes.iter().zip(planned) {
        memo.insert(
            o.joint.clone(),
            Checked {
                planned: p,
                plan: o.plan.clone(),
                hand: o.hand.clone(),
                taken_back: take_back.contains(&o.joint),
                except: except.get(&o.joint).cloned().unwrap_or_default(),
                floors: floors.get(&o.joint).cloned().unwrap_or_default(),
                plated: plated.get(&o.joint).cloned().unwrap_or_default(),
                directed: directed.get(&o.joint).cloned().unwrap_or_default(),
                outlines: outlines
                    .iter()
                    .filter(|((j, _), _)| j == &o.joint)
                    .map(|((_, k), x)| (*k, x.clone()))
                    .collect(),
                clashes: counts.get(&o.joint).copied().unwrap_or(0),
            },
        );
    }
    Ok((result.to_string(), after_count))
}

/// Two holes (where, their diameters, m) overlapping: nearer than their
/// radii together, but not one hole (within a quarter of the smaller
/// diameter, at least 2 mm) — the joint checks' own rule.
pub(crate) fn holes_overlap(p: [f64; 3], a: f64, q: [f64; 3], b: f64) -> bool {
    let d = sub3(p, q);
    let dist = dot3(d, d).sqrt();
    dist > (0.25 * a.min(b)).max(0.002) && dist < (a + b) / 2.0 - 1e-4
}

/// Why end `a` bolted directly onto `host` at joint `j` (both as written)
/// does not fit, by the joint checks' rule: a hole not within the host's
/// flange, or a bolt beyond its steel where it ends at the joint (not one
/// part through it) and where its steel stops is known; none: it fits.
fn misfit_on(j: &crate::JointDetail, a: &crate::Arrival, host: &crate::Arrival) -> Option<String> {
    let f = crate::joints::host_flange(a, host)?;
    let hole = a
        .bolts
        .value
        .as_ref()
        .map_or(0.0, |b| b.hole.unwrap_or(b.diameter));
    let ends = host.continuous.is_none()
        && !j
            .arrivals
            .iter()
            .any(|b| b.continuous.as_deref() == Some(host.member.as_str()));
    let start = (ends && host.cut.known()).then(|| host.cut.value.unwrap_or(0.0));
    for q in &a.bolt_points {
        let rel = sub3(sub3(*q, j.position), f.heel);
        let g = dot3(rel, f.across);
        if g - hole / 2.0 < -0.001 || g + hole / 2.0 > f.width + 0.001 {
            return Some(format!(
                "its bolt {:.0} mm from {}'s heel as that is written would not lie within its \
                 flange (0 to {:.0} mm)",
                g * 1000.0,
                host.member,
                f.width * 1000.0
            ));
        }
        if let Some(c) = start {
            let s = dot3(sub3(*q, j.position), host.direction);
            if s < c - 0.001 {
                return Some(format!(
                    "its bolt {:.0} mm from the work point would lie beyond the end of {}'s \
                     steel (from {:.0} mm; not one part through the joint)",
                    s * 1000.0,
                    host.member,
                    c * 1000.0
                ));
            }
        }
    }
    None
}

/// A joint as the clash check of a run's pass left it ([`write_rounds`]).
#[derive(Debug, Clone)]
struct Checked {
    /// Its plan as planned.
    planned: JointPlan,
    /// Its plan as written (members left for a clash).
    plan: JointPlan,
    /// Why it needs a hand detail.
    hand: Vec<String>,
    /// Taken back whole.
    taken_back: bool,
    /// The members left for a clash, with why.
    except: BTreeMap<String, String>,
    /// The least cuts its clashes asked for, with why.
    floors: BTreeMap<String, (f64, String)>,
    /// The members its clashes put onto a plate (L1 b).
    plated: BTreeSet<String>,
    /// The members its clashes bolted directly instead of on a plate (L2 c).
    directed: BTreeSet<String>,
    /// Its plates' outlines cut at the heel, by plate.
    outlines: Vec<(usize, Vec<[f64; 3]>)>,
    /// Its clashes after.
    clashes: usize,
}

/// Member `m`'s roll written as `text` (empty: none), exactly.
pub(crate) fn put_roll(doc: &mut DocumentMut, m: &str, text: &str) {
    if let Some(e) = doc
        .get_mut("member")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|a| {
            a.iter_mut()
                .find(|x| x.get("id").and_then(Item::as_str) == Some(m))
        })
    {
        if text.is_empty() {
            e.remove("roll");
        } else {
            e.insert("roll", toml_edit::value(text));
        }
    }
}

/// A flange's heel line: a point on it and across the flange (m, unit).
type HeelLine = ([f64; 3], [f64; 3]);

/// (O44 L34, question 73) Whether plate `k` of `plan` may have its
/// outline grown round its own holding bolts ([`round_holds`]): held by
/// bolts of its own, its outline worked out after writing, and no plate
/// welded to it or bent from it (their seam lies on its outline: grown
/// past it, the plates would no longer meet — measured: the plate's
/// buckling row then failed at every thickness).
fn grows_round_holds(plan: &JointPlan, k: usize) -> bool {
    plan.plates.get(k).is_some_and(|p| {
        p.outline.is_none()
            && (p.hold.is_some() || p.also.is_some())
            && !plan
                .plates
                .iter()
                .any(|q| q.own.as_ref().is_some_and(|o| o.welded_to == k))
    })
}

/// (O44 L34, question 73, `LayoutSettings::hold_plate_distances`) Plate
/// `p`'s outline `outline` (as drawn, structure axes) round its own holding
/// bolts (`[plate.leg_bolts]`, `[plate.also_bolts]`): where one of them lies
/// nearer its edge than the larger of the member's and the plate's own
/// edge and end distances in a plate that thick (`edge`; the plate's
/// asked with `PLATE_RULE`: of no member's class, the weakest steel at the
/// joint), grown by `WRITTEN_ROUND`, the outline round a circle of that radius at each
/// of them (a polygon of 16 sides drawn round it, never inside it), and the
/// whole outline grown by `WRITTEN_ROUND` for writing (each corner by a
/// polygon of 8 sides round it): the plate as written then keeps each
/// distance it kept as drawn, and at least that distance round each holding
/// bolt whichever way its force runs (*on the safe side*). None: no such
/// bolt too near (or no rule, no plane).
pub(crate) fn round_holds(
    outline: &[[f64; 3]],
    p: &crate::joints::PlateDetail,
    edge: HoldRule<'_>,
) -> Option<Vec<[f64; 3]>> {
    use crate::joint_layout::{PLATE_RULE, WRITTEN_ROUND};
    if outline.len() < 3 {
        return None;
    }
    let n = crate::welds::polygon_normal(outline)?;
    let n = scale3(n, 1.0 / dot3(n, n).sqrt());
    let o = outline[0];
    let e = sub3(outline[1], o);
    let u = sub3(e, scale3(n, dot3(e, n)));
    let lu = dot3(u, u).sqrt();
    if lu < 1e-9 {
        return None;
    }
    let u = scale3(u, 1.0 / lu);
    let v = [
        n[1] * u[2] - n[2] * u[1],
        n[2] * u[0] - n[0] * u[2],
        n[0] * u[1] - n[1] * u[0],
    ];
    let flat = |q: [f64; 3]| {
        let d = sub3(q, o);
        [dot3(d, u), dot3(d, v)]
    };
    let poly: Vec<[f64; 2]> = outline.iter().map(|q| flat(*q)).collect();
    let sign = (0..poly.len())
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .signum();
    // How far inside the outline a point is (the least over its edges'
    // lines: the outline as drawn is convex).
    let inside = |q: [f64; 2]| -> f64 {
        (0..poly.len())
            .filter_map(|i| {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = d[0].hypot(d[1]);
                (l > 1e-12).then(|| sign * (d[0] * (q[1] - a[1]) - d[1] * (q[0] - a[0])) / l)
            })
            .fold(f64::INFINITY, f64::min)
    };
    let t = p.thickness;
    let mut rings: Vec<([f64; 2], f64)> = Vec::new();
    for lb in [&p.leg_bolts, &p.also_bolts].into_iter().flatten() {
        let d = lb.bolts.value.as_ref().map(|b| b.diameter);
        let Some(k) = edge(lb, t, d)
            .into_iter()
            .chain(edge(lb, PLATE_RULE * t, d))
            .map(|(e, d)| e.max(d))
            .reduce(f64::max)
        else {
            continue;
        };
        for q in &lb.bolt_points {
            rings.push((flat(*q), k + WRITTEN_ROUND));
        }
    }
    if rings.iter().all(|(q, k)| inside(*q) >= *k - 1e-9) {
        return None;
    }
    let mut pts = Vec::new();
    let ring = |pts: &mut Vec<[f64; 2]>, c: [f64; 2], r: f64, sides: usize| {
        let g = r / (std::f64::consts::PI / sides as f64).cos();
        for i in 0..sides {
            let a = i as f64 * std::f64::consts::TAU / sides as f64;
            pts.push([c[0] + g * a.cos(), c[1] + g * a.sin()]);
        }
    };
    for q in &poly {
        ring(&mut pts, *q, WRITTEN_ROUND, 8);
    }
    for (q, k) in &rings {
        ring(&mut pts, *q, *k, 16);
    }
    Some(
        crate::joint_sheet::hull(pts)
            .into_iter()
            .map(|q| add3(add3(o, scale3(u, q[0])), scale3(v, q[1])))
            .collect(),
    )
}

/// A plate whose outline the run works out after writing: (its joint and
/// index in the plan), its id, the flange's heel line it is cut at, what
/// it must also cover and keep to (step 4).
type OutlinePass = (
    (String, usize),
    String,
    Option<HeelLine>,
    Option<Reach>,
    Vec<([f64; 3], [f64; 3])>,
    // (O44 L34, question 41 (a)) Its notches.
    Vec<Vec<[f64; 3]>>,
);

/// `poly` (planar, 3D) cut to where `f` ≥ 0 (`f` linear).
fn clip3(poly: &[[f64; 3]], f: impl Fn([f64; 3]) -> f64) -> Vec<[f64; 3]> {
    let n = poly.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            let t = fa / (fa - fb);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

fn count_clashes(d: &JointDetails, targets: &BTreeSet<String>) -> usize {
    d.joints
        .iter()
        .filter(|j| targets.contains(&j.id))
        .map(|j| j.clashes.len())
        .sum()
}

/// A plate the layout made before, kept for a run again: its joint, the
/// members on it, its fields given by hand since (thickness, material).
#[derive(Debug, Clone)]
struct OldPlate {
    id: String,
    joint: String,
    members: Vec<String>,
    thickness: Option<f64>,
    material: Option<String>,
    /// Its weld to the flat plate given by hand since (a plate in its
    /// member's own plane, step 4): its size, length and kind.
    weld: Option<ohl_structures::connections::TypeWeld>,
    /// It lay in its member's own plane (step 4).
    own: bool,
    /// Its bend's inside radius given by hand since (a bent plate's flat,
    /// J2b), m.
    bend_radius: Option<f64>,
    /// A bent plate's flat in its members' plane (J2b), not welded.
    bent: bool,
}

/// The automatic values at `targets` taken out of `doc` (for planning);
/// the plates made before, with what was given on them by hand.
fn strip(
    doc: &mut DocumentMut,
    t: &StructureType,
    record: &LayoutRecord,
    targets: &BTreeSet<String>,
    replace_hand: bool,
) -> Vec<OldPlate> {
    let mut rec = record.clone();
    let old: Vec<OldPlate> = old_plates(t, record, targets);
    let mut w = Writing::of(doc, t);
    for j in targets {
        strip_joint(doc, t, &mut rec, j, replace_hand, &mut w);
    }
    w.conns.tidy(doc);
    // The record without them (its marks, `gauge`, read by the drawing).
    rec.write(doc);
    old
}

/// The automatic values at `joints` taken out of the file `text` for good
/// (O44 L34, decision 16: [`crate::earlier_layout`]) — the plates the
/// layout made there and the values it set at the member ends, as a run
/// takes them out before it writes a joint anew ([`strip_joint`]; values
/// given by hand stay, a splice changed by hand since stays) —, the
/// joints no longer among the record's joints laid out; their reasons
/// (the record's `hand`) stay. The file after.
pub(crate) fn take_out_joints(text: &str, joints: &BTreeSet<String>) -> Result<String, String> {
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let mut rec = LayoutRecord::of(&t);
    let mut w = Writing::of(&doc, &t);
    for j in joints {
        strip_joint(&mut doc, &t, &mut rec, j, false, &mut w);
        rec.joints.remove(j);
    }
    w.conns.tidy(&mut doc);
    rec.write(&mut doc);
    Ok(doc.to_string())
}

/// The clashes at the joints `targets` of the file `text` as it is.
pub(crate) fn clashes_at(
    text: &str,
    ask: &RunAsk<'_>,
    targets: &BTreeSet<String>,
) -> Result<usize, String> {
    let d = joint_details_at(text, ask.library, ask.bolts, Some(targets))?;
    Ok(count_clashes(&d, targets))
}

fn old_plates(
    t: &StructureType,
    record: &LayoutRecord,
    targets: &BTreeSet<String>,
) -> Vec<OldPlate> {
    record
        .made
        .iter()
        .filter(|(_, (j, f))| targets.contains(j) && !given_by_hand(f))
        .filter_map(|(id, (j, auto))| {
            let p = t.plates.iter().find(|p| &p.id == id)?;
            let onto = |id: &str| -> Vec<String> {
                t.connections
                    .iter()
                    .filter(|c| &c.joint == j && c.onto.as_deref() == Some(id))
                    .map(|c| c.member.clone())
                    .collect()
            };
            let mut members = onto(id);
            // Nothing bolted onto it (a flat plate with only plates in their
            // members' own planes welded to it, step 4): known by theirs.
            // (A bent plate's flat on the flange, J2b: by those of the flat
            // bent from it.)
            if members.is_empty() {
                for q in t.plates.iter().filter(|q| &q.joint == j && &q.id != id) {
                    if q.welded_ids().contains(&id.as_str())
                        || p.welded_ids().contains(&q.id.as_str())
                        || q.bend.as_ref().is_some_and(|b| &b.to == id)
                    {
                        members.extend(onto(&q.id));
                    }
                }
            }
            let bent = auto.contains(BENT);
            Some(OldPlate {
                id: id.clone(),
                joint: j.clone(),
                members,
                own: auto.contains(OWN_PLANE),
                thickness: (!auto.contains("thickness")).then(|| p.thickness.si()),
                material: p.material.clone(),
                weld: (auto.contains(OWN_PLANE) && !bent && !auto.contains("weld"))
                    .then(|| p.welds.first().cloned())
                    .flatten(),
                bend_radius: p
                    .bend
                    .as_ref()
                    .filter(|_| !bent && auto.contains(OWN_PLANE))
                    .map(|b| b.inner_radius.si()),
                bent: bent || p.bend.is_some(),
            })
        })
        .collect()
}

/// The marks `f` of an end or a plate say only how it lies ([`drawn_only`]):
/// its values are given by hand.
fn given_by_hand(f: &BTreeSet<String>) -> bool {
    !f.is_empty() && f.iter().all(|x| drawn_only(x))
}

/// The automatic values of joint `j` taken out of `doc` and `rec` (and the
/// layout's own fields given by hand too when `replace_hand`).
fn strip_joint(
    doc: &mut DocumentMut,
    t: &StructureType,
    rec: &mut LayoutRecord,
    j: &str,
    replace_hand: bool,
    w: &mut Writing,
) {
    // The plates it made.
    let made: Vec<String> = rec
        .made
        .iter()
        .filter(|(_, (pj, f))| pj == j && (replace_hand || !given_by_hand(f)))
        .map(|(id, _)| id.clone())
        .collect();
    for id in &made {
        // (A plate's own bolts the layout gave: provisional as (plate,
        // joint), J2b.)
        rec.provisional.remove(&(id.clone(), j.to_owned()));
    }
    take_out_all(doc, rec, &made, w);
    for c in t.connections.iter().filter(|c| c.joint == j) {
        let key = (c.member.clone(), c.joint.clone());
        // (Copied onto this joint: given by hand, its provisional bolts
        // still provisional.)
        if !replace_hand && rec.ends.get(&key).is_some_and(given_by_hand) {
            continue;
        }
        let auto = rec.ends.remove(&key).unwrap_or_default();
        let mut go: BTreeSet<&str> = auto.iter().map(String::as_str).collect();
        // Onto a splice not the layout's (given by hand, or a leg splice the
        // user confirmed, O44 J7).
        let confirmed = c.onto.as_deref().is_some_and(|o| {
            !made.iter().any(|m| m == o) && t.splices.iter().any(|s| s.id == o && s.joint == j)
        });
        if replace_hand {
            go.extend(["cut", "shift"]);
            // `onto` given by hand: a member or a plate of the joint —
            // not that of pieces given one part through the joint (J9: what
            // the steel is, the user's, not a layout value), nor a splice's
            // (J7, the same).
            if !(crate::in_line::one_part(c.kind) && !auto.contains("kind")) && !confirmed {
                go.insert("onto");
            }
        }
        for f in go {
            if f == "gauge" || f == LAP || f.starts_with(PULLED) {
                continue;
            }
            // (An `onto` given by hand the layout kept: back to it, unless
            // values given by hand are replaced.)
            if let Some(h) = f.strip_prefix(ONTO_HAND) {
                if !replace_hand {
                    let _ = w.conns.set(
                        doc,
                        &c.member,
                        j,
                        "onto",
                        Some(&FieldValue::Word(h.to_owned())),
                    );
                }
                continue;
            }
            if f == "preset" {
                for k in connection_edits::CARRIED {
                    let _ = w.conns.set(doc, &c.member, j, k, None);
                }
                continue;
            }
            let _ = w.conns.set(doc, &c.member, j, f, None);
        }
        // (The provisional bolts of an end onto a splice the user confirmed,
        // O44 J7: written with it, not the layout's values — kept, and
        // still provisional; an end with nothing of the layout's, copied
        // onto this joint, the same.)
        let kept = confirmed || (auto.is_empty() && !replace_hand);
        if !(kept && !auto.contains("bolts")) {
            rec.provisional.remove(&key);
        }
    }
    // A connection left with nothing in it goes now (as the edit crate's
    // own edits do: where the ones written again then stand in the file
    // does not hang on a run before; a run again identical).
    // (Speed only, 2026-11-28: looked for among the connections a value was
    // cleared in, not among all of the file's.)
    let empty = w.conns.gives_nothing_at(doc, j);
    if empty {
        // (The index is the file's here: moved along, not read again.)
        w.conns.tidy_in_place(doc);
    }
}

/// A file being written: its connections by member and joint, and the ids
/// in use (its plates and members), for many edits in a row (the edit
/// crate's own look each up in the whole file: on a tower of 2 500
/// members most of a run's time).
struct Writing {
    conns: connection_edits::Connections,
    taken: std::collections::HashSet<String>,
}

impl Writing {
    fn of(doc: &DocumentMut, t: &StructureType) -> Self {
        let mut taken = ids_in(doc);
        taken.extend(t.members.iter().map(|m| m.id.clone()));
        Self {
            conns: connection_edits::Connections::of(doc),
            taken,
        }
    }
}

/// Writes plan `p` into `doc` (its old values taken out already): each
/// end's values, the plates; recorded in `rec`. The plates' ids.
#[allow(clippy::too_many_arguments)]
fn write_plan(
    doc: &mut DocumentMut,
    t: &StructureType,
    before: &LayoutRecord,
    rec: &mut LayoutRecord,
    p: &JointPlan,
    ask: &RunAsk<'_>,
    old: &[OldPlate],
    w: &mut Writing,
) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for x in &p.joins {
        let (fields, splice) = write_join(doc, &mut w.conns, &p.joint, x, &mut w.taken);
        let e = rec
            .ends
            .entry((x.member.clone(), p.joint.clone()))
            .or_default();
        e.extend(fields.iter().map(|f| (*f).to_owned()));
        if let Some(id) = splice {
            rec.ends
                .entry((x.onto.clone(), p.joint.clone()))
                .or_default()
                .insert("onto".into());
            rec.made.insert(
                id,
                (
                    p.joint.clone(),
                    BTreeSet::from([
                        SPLICE.to_owned(),
                        format!("cover {}", crate::mm_text(x.thickness)),
                    ]),
                ),
            );
        }
    }
    for (k, pl) in p.plates.iter().enumerate() {
        // The plate made before for (some of) these members: its id and
        // what was given on it by hand (a flat plate with nothing bolted
        // onto it, step 4: by the members of the plates welded to it).
        let mut mine = pl.members.clone();
        if mine.is_empty() {
            for q in p
                .plates
                .iter()
                .filter(|q| q.own.as_ref().is_some_and(|o| o.welded_to == k))
            {
                mine.extend(q.members.iter().cloned());
            }
        }
        let bent = pl.own.as_ref().is_some_and(|o| o.bend.is_some());
        let before = old.iter().find(|o| {
            o.joint == p.joint
                && o.own == pl.own.is_some()
                && (!o.own || o.bent == bent)
                && o.members.iter().any(|m| mine.contains(m))
                && !w.taken.contains(&o.id)
        });
        // Its id kept when something was given on it by hand; else the
        // first free id after G0 (as `edits::next_id`).
        let id = match before.filter(|o| o.thickness.is_some() || o.material.is_some()) {
            Some(o) => o.id.clone(),
            None => (1u64..)
                .map(|n| format!("G{n}"))
                .find(|x| !w.taken.contains(x))
                .expect("a free id"),
        };
        w.taken.insert(id.clone());
        let thickness = before
            .and_then(|o| o.thickness)
            .unwrap_or(pl.thickness)
            .max(0.001);
        let mut x = Table::new();
        x.insert("id", toml_edit::value(id.clone()));
        x.insert("joint", toml_edit::value(p.joint.as_str()));
        x.insert("thickness", toml_edit::value(crate::mm_text(thickness)));
        if let Some(m) = before.and_then(|o| o.material.clone()) {
            x.insert("material", toml_edit::value(m));
        }
        let mut auto: BTreeSet<String> = BTreeSet::new();
        // L2 (2026-11-20): the member whose flange it lies on (a plate in
        // its member's own plane lies on none: it stands on the flat
        // plate), so that it is drawn, seated and checked on that member's
        // flange as planned — not on the joint's leg when that is another
        // member.
        if pl.own.is_none() && ask.settings.plate_on {
            x.insert("on", toml_edit::value(pl.on.as_str()));
            auto.insert("on".into());
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::PLATE_ON_VERSION),
            );
        }
        if before.and_then(|o| o.thickness).is_none() {
            auto.insert("thickness".into());
        }
        // L14: held by the base member's own end bolts (its end laid onto
        // this plate, which lies on its flange).
        if p.ends
            .iter()
            .any(|e| e.member == pl.on && e.onto == Onto::Plate(k))
        {
            x.insert("held_by", toml_edit::value(pl.on.as_str()));
            auto.insert("held_by".into());
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::PLATE_HELD_BY_VERSION),
            );
        }
        // L15: between the angles of the built-up member it is on.
        if pl.between {
            x.insert("between", toml_edit::value(true));
            auto.insert("between".into());
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::PLATE_BETWEEN_VERSION),
            );
        }
        if ask.settings.welded && !ids.is_empty() {
            let mut a = Array::new();
            for w in &ids {
                a.push(w.as_str());
            }
            x.insert("welded_to", Item::Value(Value::Array(a)));
            auto.insert("welded_to".into());
        }
        // A bent plate's flat in its members' plane (J2b): bent from the
        // flat on the flange — its angle, inside radius (one given by hand
        // before kept) and bend line; no weld.
        if let Some((o, b)) = pl
            .own
            .as_ref()
            .and_then(|o| o.bend.as_ref().map(|b| (o, b)))
        {
            let mut bend = Table::new();
            bend.insert("to", toml_edit::value(ids[o.welded_to].as_str()));
            bend.insert(
                "angle",
                toml_edit::value(format!("{} deg", (b.angle * 100.0).round() / 100.0)),
            );
            let radius = before.and_then(|x| x.bend_radius);
            bend.insert(
                "inner_radius",
                toml_edit::value(crate::mm_text(radius.unwrap_or(b.inner_radius))),
            );
            let mut line = Array::new();
            for q in &b.line {
                let mut a = Array::new();
                for v in q {
                    a.push(format!("{:.4} m", v));
                }
                line.push(Value::Array(a));
            }
            bend.insert("line", Item::Value(Value::Array(line)));
            x.insert("bend", Item::Table(bend));
            auto.extend(["outline".into(), OWN_PLANE.into()]);
            if radius.is_none() {
                auto.insert(BENT.into());
            }
            // L28 (L23's question 5): bent once with its member's axis more
            // than the plate's thickness out of (or nearer) the flange: the
            // offset recorded for the analysis, as the welded plate's —
            // its size (taken of either sign there).
            if o.out_more.abs() > pl.thickness + 1e-9 {
                auto.insert(format!("{OWN_OUT}{:.1}", o.out_more.abs() * 1000.0));
            }
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::PLATE_BEND_VERSION),
            );
        } else if let Some(o) = &pl.own {
            // A plate in its member's own plane (step 4): its outline, and
            // its weld to the flat plate (both sides, the throat each side).
            // Its weld: as given by hand on it before (its size, length,
            // kind kept), else the layout's.
            let hand = before.and_then(|b| b.weld.as_ref());
            let mut weld = Table::new();
            weld.insert("to", toml_edit::value(ids[o.welded_to].as_str()));
            match hand {
                Some(h) => {
                    if let Some(v) = h.size {
                        weld.insert("size", toml_edit::value(crate::mm_text(v.si())));
                    }
                    if let Some(v) = h.length {
                        weld.insert("length", toml_edit::value(crate::mm_text(v.si())));
                    }
                    if let Some(k) = h.kind {
                        weld.insert("kind", toml_edit::value(k.as_str()));
                    }
                    if let Some(n) = h.sides {
                        weld.insert("sides", toml_edit::value(i64::from(n)));
                        ohl_structure_edit::edits::raise_version(
                            doc,
                            i64::from(ohl_structures::connections::WELD_SIDES_VERSION),
                        );
                    }
                }
                None => {
                    weld.insert("size", toml_edit::value(crate::mm_text(o.weld_size)));
                    weld.insert("length", toml_edit::value(crate::mm_text(o.weld_length)));
                    // J7b (2026-11-25): welded from both sides, as laid
                    // out — two fillets, the length both together.
                    weld.insert("sides", toml_edit::value(2));
                    ohl_structure_edit::edits::raise_version(
                        doc,
                        i64::from(ohl_structures::connections::WELD_SIDES_VERSION),
                    );
                    auto.insert("weld".into());
                }
            }
            let mut welds = ArrayOfTables::new();
            welds.push(weld);
            x.insert("weld", Item::ArrayOfTables(welds));
            auto.extend(["outline".into(), OWN_PLANE.into()]);
            // L20 item 2: its member's axis more than the plate's thickness
            // farther out of the flange: the offset recorded for the
            // analysis.
            if o.out_more > pl.thickness + 1e-9 {
                auto.insert(format!("{OWN_OUT}{:.1}", o.out_more * 1000.0));
            }
        }
        // A bent plate's flat on the flange (J2b): its own bolts onto the
        // member it lies on (`[plate.leg_bolts]`, as
        // `connection_edits::set_plate_leg_bolts` writes them).
        if let Some(h) = &pl.hold {
            x.insert("leg_bolts", Item::Table(hold_table(h)));
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::PLATE_LEG_BOLTS_VERSION),
            );
            // (L34, question 50 (a)) Naming the angle of a built-up
            // member: structure file version 36.
            if h.angle.is_some() {
                ohl_structure_edit::edits::raise_version(
                    doc,
                    i64::from(ohl_structures::connections::PLATE_LEG_BOLTS_ANGLE_VERSION),
                );
            }
        }
        // L20: a level plate's own bolts onto its second holder
        // (`[plate.also_bolts]`, written as `leg_bolts` is).
        if let Some(h) = &pl.also {
            x.insert("also_bolts", Item::Table(hold_table(h)));
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::PLATE_ALSO_BOLTS_VERSION),
            );
        }
        if doc
            .get("plate")
            .and_then(Item::as_array_of_tables)
            .is_none()
        {
            doc.insert("plate", Item::ArrayOfTables(ArrayOfTables::new()));
        }
        doc["plate"]
            .as_array_of_tables_mut()
            .expect("made above")
            .push(x);
        if let Some(o) = &pl.own {
            let _ = connection_edits::set_plate_outline(doc, &id, &o.outline);
        }
        // A bent plate's flat on the flange (J2b): its outline as laid out,
        // and its own bolts onto that member (provisional).
        if let Some(q) = &pl.outline
            && connection_edits::set_plate_outline(doc, &id, q).is_ok()
        {
            auto.insert("outline".into());
        }
        if pl.hold.is_some() {
            auto.insert(HOLD.into());
        }
        // (L2's follow-up a) Its outline stopping short of the work point:
        // drawn so by the joint details (the record's mark), then written.
        if pl.short {
            auto.insert(SHORT.into());
        }
        if pl.also.is_some() {
            auto.insert(ALSO.into());
        }
        if pl.hold.as_ref().is_some_and(|h| h.provisional)
            || pl.also.as_ref().is_some_and(|h| h.provisional)
        {
            rec.provisional.insert((id.clone(), p.joint.clone()));
        }
        rec.made.insert(id.clone(), (p.joint.clone(), auto));
        ids.push(id);
    }
    for e in &p.ends {
        let key = (e.member.clone(), p.joint.clone());
        let fields = rec.ends.entry(key.clone()).or_default();
        let onto = match &e.onto {
            Onto::Member(m) => m.clone(),
            Onto::Plate(k) => ids[*k].clone(),
        };
        let set = |w: &mut Writing, doc: &mut DocumentMut, f: &str, v: FieldValue| {
            let _ = w.conns.set(doc, &e.member, &p.joint, f, Some(&v));
        };
        set(w, doc, "onto", FieldValue::Word(onto));
        // (L2's follow-up, 2026-11-20) An `onto` given by hand kept: the end
        // laid out onto that member, or onto a plate the layout made on it —
        // the record keeps the hand value, so that a run again starts from it
        // (before, the record took it as the layout's and a run again took
        // it out).
        let hand = (!ask.replace_hand)
            .then(|| hand_onto(t, before, &e.member, &p.joint))
            .flatten()
            .filter(|h| match &e.onto {
                Onto::Member(m) => m == h,
                Onto::Plate(k) => p.plates.get(*k).is_some_and(|q| &q.on == h),
            });
        match hand {
            Some(h) => fields.insert(format!("{ONTO_HAND}{h}")),
            None => fields.insert("onto".into()),
        };
        // Drawn with its gauge line through the work point (the record's
        // mark only: no field of the file).
        if e.on_gauge {
            fields.insert("gauge".into());
        }
        // (L34) Lapped onto the flange it bolts onto: the record's mark
        // only; a cut below 0 (its steel past the work point) is structure
        // file version 32.
        if e.lapped {
            fields.insert(LAP.into());
        }
        // (L34, answer 5) Bolted flat, pulled in: the record's mark with
        // the angle; the joint details draw the end flat.
        if let Some(deg) = e.pulled {
            fields.insert(format!("{PULLED}{deg:.1}"));
        }
        // (L34, decision 2) Its one bolt shared with an end on
        // the flange's other face: the end's `shares_bolt` (structure file
        // version 33), the layout's automatic value as any other.
        if let Some(m) = &e.shared {
            set(w, doc, "shares_bolt", FieldValue::Word(m.clone()));
            fields.insert("shares_bolt".into());
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::SHARED_BOLT_VERSION),
            );
        }
        // (L34, decision 25) Its leg on another end's leg on the same
        // face, one bolt through both and the flange: the end's
        // `stacked_on` (structure file version 35).
        if let Some(m) = &e.stacked {
            set(w, doc, "stacked_on", FieldValue::Word(m.clone()));
            fields.insert("stacked_on".into());
            ohl_structure_edit::edits::raise_version(
                doc,
                i64::from(ohl_structures::connections::STACKED_ON_VERSION),
            );
        }
        if let Some(c) = e.cut {
            set(w, doc, "cut", FieldValue::SignedLength(c));
            fields.insert("cut".into());
            if c < 0.0 {
                ohl_structure_edit::edits::raise_version(
                    doc,
                    i64::from(ohl_structures::connections::CUT_BELOW_ZERO_VERSION),
                );
            }
        }
        if let Some(s) = e.shift {
            if s.abs() >= 5e-5 {
                set(w, doc, "shift", FieldValue::SignedLength(s));
                fields.insert("shift".into());
            } else {
                let _ = w.conns.set(doc, &e.member, &p.joint, "shift", None);
            }
        }
        if let Some(b) = &e.bolts {
            let class = t
                .members
                .iter()
                .find(|m| m.id == e.member)
                .and_then(|m| m.design.as_ref())
                .and_then(|d| d.get("class"))
                .and_then(toml::Value::as_str)
                .map(str::to_owned);
            match (&b.preset, class.and_then(|c| ask.preset_fields.get(&c))) {
                (Some(_), Some(fields_of)) => {
                    connection_edits::put_carried(doc, &e.member, &p.joint, fields_of);
                    fields.insert("preset".into());
                }
                _ => {
                    set(
                        w,
                        doc,
                        "bolts",
                        FieldValue::Bolts {
                            count: b.count,
                            bolt: b.bolt.clone(),
                            diameter: b.bolt.is_none().then_some(b.diameter),
                            hole: None,
                            grade: None,
                        },
                    );
                    set(w, doc, "gauge_lines", FieldValue::Count(b.lines));
                    fields.insert("bolts".into());
                    fields.insert("gauge_lines".into());
                    // (L14) Where they lie given with them (the base
                    // member's end bolts in the plate's provisional bolts'
                    // places).
                    if !b.gauges.is_empty() {
                        set(w, doc, "gauges", FieldValue::Lengths(b.gauges.clone()));
                        fields.insert("gauges".into());
                    }
                    if let Some(x) = b.pitch {
                        set(w, doc, "pitch", FieldValue::Length(x));
                        fields.insert("pitch".into());
                    }
                    if let Some(x) = b.end {
                        set(w, doc, "end_distance", FieldValue::Length(x));
                        fields.insert("end_distance".into());
                    }
                }
            }
            rec.provisional.insert(key.clone());
        }
    }
    ids
}

/// A plate's own bolts onto the member it lies on as the file writes them
/// (`[plate.leg_bolts]`; J2b's bent plate's flat on the flange).
fn hold_table(h: &crate::joint_layout::HoldPlan) -> Table {
    let mut lb = Table::new();
    lb.insert("member", toml_edit::value(h.member.as_str()));
    if let Some(l) = h.leg {
        lb.insert("leg", toml_edit::value(l));
    }
    // (L34, question 50 (a)) The angle of a built-up member, from 1.
    if let Some(k) = h.angle {
        lb.insert("angle", toml_edit::value(i64::from(k)));
    }
    let mut bt = toml_edit::InlineTable::new();
    bt.insert("count", Value::from(h.points.len() as i64));
    if let Some(x) = &h.bolt.bolt {
        bt.insert("bolt", Value::from(x.as_str()));
    }
    bt.insert("diameter", connection_edits::mm(h.bolt.diameter));
    lb.insert("bolts", Item::Value(Value::InlineTable(bt)));
    let mut a = Array::new();
    for p in &h.points {
        let mut q = Array::new();
        q.push(connection_edits::mm(p[0]));
        q.push(connection_edits::mm(p[1]));
        a.push(Value::Array(q));
    }
    lb.insert("bolt_points", Item::Value(Value::Array(a)));
    lb
}

/// The joints an edit from `before` to `after` touches: a member changed
/// (its section, roll, orientation, design data, joints), a value at an
/// end, a plate, a joint moved (and the joints of its members), the
/// layout's settings (every joint laid out).
pub fn touched(before: &StructureType, after: &StructureType) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let pos = |t: &StructureType| -> BTreeMap<String, [f64; 3]> {
        t.nodes
            .iter()
            .map(|n| (n.id.clone(), n.point.map(|v| v.si())))
            .collect()
    };
    let (p0, p1) = (pos(before), pos(after));
    let mut moved: BTreeSet<String> = BTreeSet::new();
    for (id, a) in &p1 {
        if p0.get(id) != Some(a) {
            moved.insert(id.clone());
        }
    }
    for id in p0.keys() {
        if !p1.contains_key(id) {
            moved.insert(id.clone());
        }
    }
    // Compared as read (not as text: quick on a large tower).
    fn members(t: &StructureType) -> BTreeMap<String, &ohl_structures::structures::TypeMember> {
        t.members.iter().map(|m| (m.id.clone(), m)).collect()
    }
    let (m0, m1) = (members(before), members(after));
    for t in [before, after] {
        for m in &t.members {
            let changed = m0.get(&m.id) != m1.get(&m.id);
            if changed || m.nodes.iter().any(|n| moved.contains(n)) {
                out.extend(m.nodes.iter().cloned());
            }
        }
    }
    out.extend(moved);
    fn conns(t: &StructureType) -> BTreeMap<(String, String), &TypeConnection> {
        t.connections
            .iter()
            .map(|c| ((c.member.clone(), c.joint.clone()), c))
            .collect()
    }
    let (c0, c1) = (conns(before), conns(after));
    for k in c0.keys().chain(c1.keys()) {
        if c0.get(k) != c1.get(k) {
            out.insert(k.1.clone());
        }
    }
    fn plates(t: &StructureType) -> BTreeMap<String, (String, &TypePlate)> {
        t.plates
            .iter()
            .map(|p| (p.id.clone(), (p.joint.clone(), p)))
            .collect()
    }
    let (q0, q1) = (plates(before), plates(after));
    for k in q0.keys().chain(q1.keys()) {
        if q0.get(k) != q1.get(k) {
            for x in [q0.get(k), q1.get(k)].into_iter().flatten() {
                out.insert(x.0.clone());
            }
        }
    }
    // A splice (its covers, step 1c): its joint.
    let splices = |t: &StructureType| -> BTreeMap<String, (String, String)> {
        t.splices
            .iter()
            .map(|s| (s.id.clone(), (s.joint.clone(), format!("{s:?}"))))
            .collect()
    };
    let (s0, s1) = (splices(before), splices(after));
    for k in s0.keys().chain(s1.keys()) {
        if s0.get(k) != s1.get(k) {
            for x in [s0.get(k), s1.get(k)].into_iter().flatten() {
                out.insert(x.0.clone());
            }
        }
    }
    let (r0, r1) = (LayoutRecord::of(before), LayoutRecord::of(after));
    if r0.settings != r1.settings {
        out.extend(r1.joints.iter().cloned());
    }
    out
}

/// What [`follow`] made of an edit.
#[derive(Debug, Clone, PartialEq)]
pub struct Followed {
    /// The file after (the edit and the joints laid out again).
    pub text: String,
    /// In words, for the edit's message.
    pub message: String,
    /// The joints laid out again.
    pub again: Vec<String>,
    /// The joints that no longer fit (their layout kept), with why.
    pub misfits: Vec<(String, String)>,
}

/// The layout following an edit from `before` to `after` (structure
/// files): the laid-out joints it touches laid out again (hand values
/// kept; an automatic value the edit changed becomes the user's). None:
/// no layout in the file, or no laid-out joint touched.
pub fn follow(
    before: &str,
    after: &str,
    library: &SectionLibrary,
    bolts: &BoltLibrary,
    presets: &[(String, Table)],
) -> Option<Followed> {
    follow_with(before, after, library, bolts, presets, true)
}

/// [`follow`] with the joints in detail from the whole file
/// ([`lay_out_whole`]): the same result, slower on a large tower; for the
/// comparison of the two.
#[doc(hidden)]
pub fn follow_whole(
    before: &str,
    after: &str,
    library: &SectionLibrary,
    bolts: &BoltLibrary,
    presets: &[(String, Table)],
) -> Option<Followed> {
    follow_with(before, after, library, bolts, presets, false)
}

fn follow_with(
    before: &str,
    after: &str,
    library: &SectionLibrary,
    bolts: &BoltLibrary,
    presets: &[(String, Table)],
    cut: bool,
) -> Option<Followed> {
    if !after.contains(RECORD_KIND) {
        return None;
    }
    let t0 = StructureType::parse(std::path::Path::new("structure.ohls"), before).ok()?;
    let doc: DocumentMut = after.parse().ok()?;
    follow_parsed(&t0, after, doc, library, bolts, presets, cut)
}

/// [`follow`] of an edit as the application has it: the structure before
/// as read, the text and document after (the file not read again: quick
/// on a large tower).
pub fn follow_read(
    before: &StructureType,
    after_text: &str,
    after: DocumentMut,
    library: &SectionLibrary,
    bolts: &BoltLibrary,
    presets: &[(String, Table)],
) -> Option<Followed> {
    follow_parsed(before, after_text, after, library, bolts, presets, true)
}

#[allow(clippy::too_many_arguments)]
fn follow_parsed(
    t0: &StructureType,
    after: &str,
    mut doc: DocumentMut,
    library: &SectionLibrary,
    bolts: &BoltLibrary,
    presets: &[(String, Table)],
    cut: bool,
) -> Option<Followed> {
    if !after.contains(RECORD_KIND) {
        return None;
    }
    let t1 = StructureType::parse(std::path::Path::new("structure.ohls"), after).ok()?;
    let mut record = LayoutRecord::of(&t1);
    if record.joints.is_empty() && record.provisional.is_empty() {
        return None;
    }
    let mut changed_record = false;
    // Provisional bolts the edit changed at an end given by hand (a joint's
    // detail copied there, 2026-12-21): chosen now. (At a joint laid out:
    // by its run below.)
    let before_provisional = record.provisional.len();
    let laid = record.joints.clone();
    record.provisional.retain(|(m, j)| {
        let plate = |t: &StructureType| {
            t.plates
                .iter()
                .find(|p| &p.id == m)
                .map(|p| (p.leg_bolts.clone(), p.also_bolts.clone()))
        };
        laid.contains(j)
            || (t0.connection(m, j).map(|c| &c.bolts) == t1.connection(m, j).map(|c| &c.bolts)
                && plate(t0) == plate(&t1))
    });
    changed_record |= record.provisional.len() != before_provisional;
    // An automatic value the edit changed is the user's now.
    for ((m, j), fields) in record.ends.iter_mut() {
        let (a, b) = (t0.connection(m, j), t1.connection(m, j));
        fields.retain(|f| {
            let same = match f.as_str() {
                "cut" => a.map(|c| &c.cut) == b.map(|c| &c.cut),
                "shift" => a.map(|c| &c.shift) == b.map(|c| &c.shift),
                "shares_bolt" => a.map(|c| &c.shares_bolt) == b.map(|c| &c.shares_bolt),
                "stacked_on" => a.map(|c| &c.stacked_on) == b.map(|c| &c.stacked_on),
                "onto" => a.map(|c| &c.onto) == b.map(|c| &c.onto),
                "bolts" | "preset" => a.map(|c| &c.bolts) == b.map(|c| &c.bolts),
                "gauge_lines" => a.map(|c| &c.gauge_lines) == b.map(|c| &c.gauge_lines),
                // The drawing's mark: the user's once the shift is.
                "gauge" => a.map(|c| &c.shift) == b.map(|c| &c.shift),
                // (L34) The lap's mark: the user's once the cut is.
                LAP => a.map(|c| &c.cut) == b.map(|c| &c.cut),
                // (L34) The pull-in's mark: the user's once what the end
                // bolts onto is.
                x if x.starts_with(PULLED) => a.map(|c| &c.onto) == b.map(|c| &c.onto),
                // (An `onto` given by hand the layout kept: the user's
                // again once the edit changes it.)
                x if x.starts_with(ONTO_HAND) => a.map(|c| &c.onto) == b.map(|c| &c.onto),
                _ => true,
            };
            if !same {
                changed_record = true;
            }
            same
        });
    }
    // A roll the layout gave, changed by the edit: the user's now.
    let roll = |t: &StructureType, m: &str| {
        t.members
            .iter()
            .find(|x| x.id == m)
            .and_then(|x| x.roll.clone())
    };
    let before_rolled = record.rolled.len();
    record.rolled.retain(|m, _| roll(t0, m) == roll(&t1, m));
    changed_record |= record.rolled.len() != before_rolled;
    // (O44 L25: a member weighed for its outstanding leg into the flange
    // whose roll the edit changed: the user's now, its row gone.)
    let before_flange = record.flange_turns.len();
    record
        .flange_turns
        .retain(|m, _| roll(t0, m) == roll(&t1, m));
    changed_record |= record.flange_turns.len() != before_flange;
    // (O44 L28: so too a member decided with and without the far-out
    // welded plates.)
    let before_own = record.own_turns.len();
    record.own_turns.retain(|m, _| roll(t0, m) == roll(&t1, m));
    changed_record |= record.own_turns.len() != before_own;
    for (id, (_, fields)) in record.made.iter_mut() {
        let (a, b) = (
            t0.plates.iter().find(|p| &p.id == id),
            t1.plates.iter().find(|p| &p.id == id),
        );
        if a.map(|p| &p.thickness) != b.map(|p| &p.thickness) && fields.remove("thickness") {
            changed_record = true;
        }
        // A welded plate's weld changed (step 4): the user's now.
        if a.map(|p| &p.welds) != b.map(|p| &p.welds) && fields.remove("weld") {
            changed_record = true;
        }
        // A bent plate's bend changed (J2b; its inside radius): the user's
        // now.
        if a.map(|p| &p.bend) != b.map(|p| &p.bend) && fields.remove(BENT) {
            changed_record = true;
        }
    }
    let touched: BTreeSet<String> = touched(t0, &t1)
        .into_iter()
        .filter(|j| record.joints.contains(j))
        .collect();
    if touched.is_empty() {
        if changed_record {
            record.write(&mut doc);
            return Some(Followed {
                text: doc.to_string(),
                message: String::new(),
                again: Vec::new(),
                misfits: Vec::new(),
            });
        }
        return None;
    }
    if changed_record {
        record.write(&mut doc);
    }
    let settings = record.settings.clone()?;
    let (areas, preset_fields) = presets_by_class(&settings.presets, presets, bolts);
    let s = record.with_practice(&t1, settings.layout(areas));
    let ask = RunAsk {
        library,
        bolts,
        settings: &s,
        preset_fields,
        joints: Some(touched.clone()),
        replace_hand: false,
    };
    // The edited file as read (its record as changed above).
    let run = lay_out_read(
        &t1,
        record,
        doc,
        &ask,
        (cut, false),
        std::time::Instant::now(),
        false,
    )
    .ok()?;
    let again: Vec<String> = run.laid_out().map(|o| o.joint.clone()).collect();
    // Left as it was (the joint did not fit); a joint laid out again with
    // members still for a hand detail is said with its count.
    let misfits: Vec<(String, String)> = run
        .for_hand()
        .filter(|o| !o.written)
        .map(|o| (o.joint.clone(), o.hand.join("; ")))
        .collect();
    let mut message = String::new();
    if !again.is_empty() {
        let partly: usize = run.laid_out().map(|o| o.plan.hand_members.len()).sum();
        message.push_str(&format!(
            "joint layout followed: {} laid out again{}",
            again.join(", "),
            if partly > 0 {
                format!(" ({partly} member(s) still for a hand detail, as before)")
            } else {
                String::new()
            }
        ));
    }
    if !misfits.is_empty() {
        if !message.is_empty() {
            message.push_str("; ");
        }
        message.push_str(&format!(
            "no longer fits, its layout kept, needs a hand detail: {}",
            misfits
                .iter()
                .map(|(j, w)| format!("{j} ({w})"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Some(Followed {
        text: run.text,
        message,
        again,
        misfits,
    })
}
