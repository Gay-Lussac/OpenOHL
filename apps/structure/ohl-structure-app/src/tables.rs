// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The panels of tables (Geometry, Body, Design): their tools and tables,
//! and the actions their menus share with the tools. Every change is one
//! edit of the file (one undo step; a value dragged is one step).

use eframe::egui;
use ohl_structure_edit::{self as edit, Geometry, Handle, StringChange, StructureFile, polar};
use ohl_structures::{AssemblyKind, InsulatorLibrary, StructureType};

use crate::app::{Sheet, StructureApp, error_label};
use crate::layout::{Area, Panel};
use crate::section_picker;

/// A new material's values: structural steel (S355).
const STEEL: [(&str, &str); 4] = [
    ("elasticity", "210 GPa"),
    ("shear_modulus", "81 GPa"),
    ("density", "7850 kg/m3"),
    ("yield", "355 MPa"),
];

/// A length typed or dragged in a table.
/// (Its unit, m, is in the column's header.)
fn coord(ui: &mut egui::Ui, v: &mut f64) -> egui::Response {
    crate::style::field(ui, egui::DragValue::new(v).speed(0.01).max_decimals(3))
}

/// A text cell of a table (a value with its unit): kept in `buffers`
/// under `key` while it is typed in, the text typed when it is left
/// (Enter, Tab or a click elsewhere) and differs from `current` — to be
/// written as one edit (one undo step).
pub(crate) fn text_cell(
    ui: &mut egui::Ui,
    buffers: &mut std::collections::HashMap<String, String>,
    key: String,
    current: &str,
    hint: &str,
    tip: &str,
) -> Option<String> {
    let mut text = buffers
        .get(&key)
        .cloned()
        .unwrap_or_else(|| current.to_owned());
    let r = ui
        .add(
            egui::TextEdit::singleline(&mut text)
                .desired_width(70.0)
                .hint_text(hint),
        )
        .on_hover_text(tip);
    if r.lost_focus() {
        buffers.remove(&key);
        return (text.trim() != current.trim()).then_some(text);
    }
    if r.has_focus() {
        buffers.insert(key, text);
    } else {
        buffers.remove(&key);
    }
    None
}

/// The Analysis row's switch of what the tension-only members carry in
/// compression (`[analysis] tension_compression = "none"`, decided
/// 2026-11-15).
pub(crate) const TENSION_NO_COMPRESSION: &str = "tension-only: no compression";

/// Its hover: what it does to the results.
const TENSION_NO_COMPRESSION_HELP: &str = "Ticked: the tension-only members (kind tension) \
     carry no compression at all — each goes slack as soon as it is shortened, not even \
     carrying its buckling load — and the compression goes to the other members (more load on \
     those they relieved: on the safe side for them; not a bound for every member, compare both \
     where it matters). A joint held only by tension-only members that are \
     shortened is then held by nothing: that load case is refused and the joint named. Not \
     ticked (the default): a tension-only member carries compression up to its own buckling \
     load (capped by its design compression resistance), bowed beyond it. Ticking writes \
     tension_compression = \"none\" in [analysis] (structure file version 14); every check \
     takes it, OHL-Design's structure usage too";

/// The Analysis row's redundant force (`[analysis] redundant_force`, decided
/// 2026-11-15): what it does to the results.
const REDUNDANT_FORCE_HELP: &str = "Optional, off when empty. A percentage (e.g. 2.5): every \
     redundant member (class redundant) is also checked for that share of the compression in \
     the member it braces — the member passing straight through its end joint (within 10°), \
     its compression there in each load case — in compression and in tension, by its own \
     capacities; its usage is the larger of its own force's and this one, what governs says \
     which. Common design practice is 1 to 2.5 % (ASCE 10-97, commentary C3.7.4: practice, not \
     a requirement). A redundant member whose braced member cannot be found is said not on \
     the safe side. Writes redundant_force in [analysis] (structure file version 16); every \
     check takes it, OHL-Design's structure usage too";

/// The Analysis row's default minimum bolt distances
/// (`[default_bolt_minimums]`, decided 2026-11-18, third round): what they
/// do (the settings say their effect).
const DEFAULT_BOLT_MINIMUMS_HELP: &str = "Default minimum, assumed, not a code's: the end, \
     edge and spacing of bolts in bolt diameters (empty: 1.5, 1.5 and 3) that the bolt tools, \
     the bolt layout form, the plate outlines and the joint layout keep where no design code \
     gives minimums — the simple check, a plugin without minimum distances, or one that gives \
     none for the bolt. Never in place of a code's own minimums (ASCE 10-97 4.5, SIA 263 \
     Table 17 through their plugins). They change where bolts may go, the bolts placed by the \
     joint layout and the plate outlines worked out (so what a plate check reads from them), \
     not the members' checks; they take no force, so they may be smaller than \
     a code's would be (not on the safe side in that sense: a bolt can then sit closer to an \
     edge than the code allows; said wherever shown). Writes \
     [default_bolt_minimums] (structure file version 18); instant (no calculation)";

/// The Analysis row's climbing load (`[analysis] climbing_load`, decided
/// 2026-11-15): what it does to the results.
const CLIMBING_LOAD_HELP: &str = "Optional, off when empty. A force (e.g. 1100 N, ASCE 10-97 \
     commentary C2.2): every member but cables, whatever its slope, is checked for that \
     vertical load at mid-length, alone — not with any load case — simply supported, plus its \
     own weight: the part across the member bends it, the part along it compresses it (taken \
     whole, amplifying the bending), against first yield (no permanent distortion). A list of \
     its own in the results (Climbing) and a note; the load cases' usage does not change. \
     Effect measured on 73 towers: about twice as many members checked as with the flat ones \
     only (before 2026-11-25), half as many again over first yield, all of the added ones \
     between 30° and 50° from the horizontal. Time: a few milliseconds per tower, under 0.6 s \
     the first time a tower's profiles are worked out. Writes climbing_load in [analysis] \
     (structure file version 16)";

/// The member fields of the finite-element check typed as text in the
/// Member sections and Groups tables: (field, heading, what it is, hint).
pub(crate) const MEMBER_FIELDS: [(&str, &str, &str, &str); 5] = [
    (
        "lk",
        "lk",
        "Effective length for buckling, instead of k × length; it wins over the bracing. Empty: \
         k × length, or by a design code that takes lengths from the bracing each axis between \
         the points that hold it. A member cut at an attachment point: empty, its pieces taken as \
         the member they were cut from",
        "k × L",
    ),
    (
        "orientation",
        "legs",
        "An angle's legs (local y, z) towards two structure directions, e.g. x+y- (empty: \
         reference and roll)",
        "x+y-",
    ),
    (
        "capacity_tension",
        "N tension",
        "Tension capacity, instead of the cross-section's (empty: the cross-section's)",
        "section",
    ),
    (
        "capacity_compression",
        "N compression",
        "Compression capacity, instead of the cross-section's and the buckling load (empty: computed)",
        "computed",
    ),
    (
        "dead_load_factor",
        "DLF",
        "Factor on its self-weight (bolts, plates), instead of the analysis's dead-load factor",
        "analysis",
    ),
];

/// A member's field of [`MEMBER_FIELDS`] as written.
pub(crate) fn member_field<'a>(
    m: &'a ohl_structures::structures::TypeMember,
    field: &str,
) -> Option<&'a toml::Value> {
    match field {
        "lk" => m.lk.as_deref(),
        "orientation" => m.orientation.as_deref(),
        "capacity_tension" => m.capacity_tension.as_deref(),
        "capacity_compression" => m.capacity_compression.as_deref(),
        "dead_load_factor" => m.dead_load_factor.as_deref(),
        _ => None,
    }
}

/// A member field as text (`"180 kN"`, `1.1`; empty: none).
pub(crate) fn field_text(v: Option<&toml::Value>) -> String {
    match v {
        None => String::new(),
        Some(toml::Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

/// While the pointer is pressed on `r` its changes are one undo step
/// (`what`); the step ends when the pointer is let go.
pub(crate) fn hold(file: &mut StructureFile, r: &egui::Response, what: &str) {
    if r.is_pointer_button_down_on() {
        file.begin(what);
    }
}

/// The row double-clicked last, for the 3D view to zoom on
/// ([`take_zoom`]).
fn zoom_id() -> egui::Id {
    egui::Id::new("structure-table-zoom")
}

/// Asks the 3D view to zoom on `h`, as a double-click on its row does.
pub(crate) fn zoom_to(ctx: &egui::Context, h: Handle) {
    ctx.data_mut(|d| d.insert_temp(zoom_id(), Some(h)));
}

/// The row double-clicked since the last call, if any: the 3D view zooms
/// on it (decided 2026-11-04).
pub(crate) fn take_zoom(ctx: &egui::Context) -> Option<Handle> {
    ctx.data_mut(|d| d.remove_temp::<Option<Handle>>(zoom_id()))
        .flatten()
}

/// A row's name: picks it (Shift + click: picks another, or drops it);
/// a double-click also zooms the 3D view on it; brought into view when
/// asked.
pub(crate) fn row(
    ui: &mut egui::Ui,
    selected: &mut Vec<Handle>,
    scroll_to: &mut Option<Handle>,
    h: Handle,
    text: &str,
) -> egui::Response {
    let r = ui
        .selectable_label(selected.contains(&h), text)
        .on_hover_text(
            "Click: pick it · Shift + click: pick another · double-click: zoom the 3D view on it",
        );
    if r.double_clicked() {
        ui.ctx()
            .data_mut(|d| d.insert_temp(zoom_id(), Some(h.clone())));
    }
    if r.clicked() {
        if ui.input(|i| i.modifiers.shift) {
            match selected.iter().position(|x| *x == h) {
                Some(k) => {
                    selected.remove(k);
                }
                None => selected.push(h.clone()),
            }
        } else {
            *selected = vec![h.clone()];
        }
    }
    if scroll_to.as_ref() == Some(&h) {
        r.scroll_to_me(Some(egui::Align::Center));
        *scroll_to = None;
    }
    r
}

/// What string `s`'s ratings (its load limit, a post's ratings, its
/// compression) are, in the Strings table (structure file version 37,
/// decided 2026-12-08): not stated, failing loads or design values; its
/// assembly's kind shown where it states none.
fn ratings_cell(
    ui: &mut egui::Ui,
    s: &ohl_structures::TypeString,
    a: Option<&ohl_structures::InsulatorAssembly>,
    put: &mut impl FnMut(StringChange, Option<String>),
) {
    use ohl_structures::RatingKind;
    let word = |k: Option<RatingKind>| match k {
        None => "ratings: not stated",
        Some(RatingKind::FailingLoad) => "failing loads",
        Some(RatingKind::DesignValue) => "design values",
    };
    let tip = "What its ratings (load, a post's cantilever and compression, the push it may \
               take) are. Failing loads: the data sheet's specified mechanical failing load, \
               divided by the rule's strength factor in OHL-Design's String checks. Design \
               values: already divided by the material factor, compared as given. Not stated: \
               read as failing loads. Ratings taken from its assembly count as design values \
               only where both say so.";
    let now = s.ratings;
    let mut pick = now;
    let shown = match (now, a.and_then(|a| a.ratings)) {
        (None, Some(k)) => format!("{} (its assembly's)", word(Some(k))),
        (k, _) => word(k).to_owned(),
    };
    egui::ComboBox::from_id_salt(("string-ratings", &s.label))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for k in [
                None,
                Some(RatingKind::FailingLoad),
                Some(RatingKind::DesignValue),
            ] {
                ui.selectable_value(&mut pick, k, word(k))
                    .on_hover_text(tip);
            }
        })
        .response
        .on_hover_text(tip);
    if pick != now {
        put(StringChange::Ratings(pick), None);
    }
}

/// The post cell of string `s` in the Strings table (structure file
/// version 13, 2026-11-15): none, fixed or hinged; a post's cantilever
/// rating and its clamp's exit angle and direction in plan (shown with
/// the view's `ahead`, as the strings' directions are), each ticked to
/// give it. `library`: its assembly is a library post (a post whatever
/// the string says). Each change goes to `put` (a value dragged: held).
fn post_cell(
    ui: &mut egui::Ui,
    s: &ohl_structures::TypeString,
    library: bool,
    ahead: f64,
    put: &mut impl FnMut(StringChange, Option<String>),
) {
    ui.horizontal(|ui| {
        let words = |p: Option<bool>| match p {
            None if library => "library post",
            None => "—",
            Some(false) => "fixed",
            Some(true) => "hinged",
        };
        let now = s.post.then_some(s.hinged);
        let mut pick = now;
        egui::ComboBox::from_id_salt(("string-post", &s.label))
            .selected_text(words(now))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, None, words(None))
                    .on_hover_text("Not a post (or as its library post says)");
                ui.selectable_value(&mut pick, Some(false), "fixed")
                    .on_hover_text(
                        "On a fixed base: a cantilever; its moment goes to the pylon with its \
                         force (NOT ON THE SAFE SIDE where only trusses meet its joint: the \
                         moment is left out there, so the members can carry more than computed; \
                         make it a frame joint; said)",
                    );
                ui.selectable_value(&mut pick, Some(true), "hinged")
                    .on_hover_text(
                        "On a hinged base: it only pushes or pulls, another string to its wire \
                         point (its brace) holds it; no moment to the pylon",
                    );
            });
        if pick != now {
            put(StringChange::Post(pick), None);
        }
        if !s.post {
            return;
        }
        let mut rated = s.cantilever_load.is_some();
        let mut c = s.cantilever_load.map_or(8000.0, |f| f.si());
        let tick = ui
            .checkbox(&mut rated, "rating")
            .on_hover_text("Its cantilever rating, N: the load across it at its top");
        let d = ui
            .add_enabled_ui(rated, |ui| {
                ui.add(
                    egui::DragValue::new(&mut c)
                        .range(1.0..=1e8)
                        .speed(10.0)
                        .max_decimals(0)
                        .suffix(" N"),
                )
            })
            .inner;
        if tick.changed() || (rated && d.changed()) {
            put(
                StringChange::CantileverLoad(rated.then_some(c)),
                d.is_pointer_button_down_on().then(|| "post rating".into()),
            );
        }
        let (angle, direction) = s.exit_deg();
        let mut on = angle.is_some();
        let mut a = angle.unwrap_or(0.0);
        let tick = ui
            .checkbox(&mut on, "exit")
            .on_hover_text("Its clamp's exit angle from the horizontal (negative: down)");
        let d = ui
            .add_enabled_ui(on, |ui| {
                ui.add(
                    egui::DragValue::new(&mut a)
                        .range(-90.0..=90.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                )
            })
            .inner;
        if tick.changed() || (on && d.changed()) {
            put(
                StringChange::ExitAngle(on.then_some(a)),
                d.is_pointer_button_down_on().then(|| "exit angle".into()),
            );
        }
        let mut on = direction.is_some();
        let mut dr = (direction.unwrap_or(0.0) + ahead).rem_euclid(360.0);
        let tick = ui.checkbox(&mut on, "in plan").on_hover_text(
            "Its clamp's direction in plan, clockwise seen from above (as the strings' \
             directions). It also holds the clamp of a jumper passing through in that line",
        );
        let d = ui
            .add_enabled_ui(on, |ui| {
                ui.add(
                    egui::DragValue::new(&mut dr)
                        .range(0.0..=360.0)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                )
            })
            .inner;
        if tick.changed() || (on && d.changed()) {
            put(
                StringChange::ExitDirection(on.then(|| (dr - ahead).rem_euclid(360.0))),
                d.is_pointer_button_down_on()
                    .then(|| "exit direction".into()),
            );
        }
        if !s.hinged {
            // A fixed post's own ice (2026-12-26).
            let mut on = s.ice_diameter.is_some();
            let mut mm = s.ice_diameter.map_or(200.0, |d| 1000.0 * d.si());
            let tick = ui
                .checkbox(&mut on, "ice Ø")
                .on_hover_text(ICE_DIAMETER_HELP);
            let d = ui
                .add_enabled_ui(on, |ui| {
                    let largest = 1000.0 * ohl_structures::insulators::LARGEST_ICE_DIAMETER;
                    ui.add(
                        egui::DragValue::new(&mut mm)
                            .range(1.0..=largest)
                            .speed(1.0)
                            .max_decimals(1)
                            .suffix(" mm"),
                    )
                })
                .inner;
            if tick.changed() || (on && d.changed()) {
                put(
                    StringChange::IceDiameter(on.then_some(mm / 1000.0)),
                    d.is_pointer_button_down_on().then(|| "ice diameter".into()),
                );
            }
            deflection_cell(ui, s, put);
            return;
        }
        // Decided 2026-11-15: frictionless by default, a friction moment
        // when needed.
        let mut on = s.hinge_friction_nm.is_some();
        let mut f = s.hinge_friction_nm.unwrap_or(100.0);
        let tick = ui
            .checkbox(&mut on, "friction")
            .on_hover_text(HINGE_FRICTION_HELP);
        let d = ui
            .add_enabled_ui(on, |ui| {
                ui.add(
                    egui::DragValue::new(&mut f)
                        .range(0.0..=1e7)
                        .speed(1.0)
                        .max_decimals(1)
                        .suffix(" N·m"),
                )
            })
            .inner;
        if tick.changed() || (on && d.changed()) {
            put(
                StringChange::HingeFriction(on.then_some(f)),
                d.is_pointer_button_down_on()
                    .then(|| "hinge friction".into()),
            );
        }
    });
}

/// What a fixed post's ice diameter does (OHL-Design's string form says the
/// same).
const ICE_DIAMETER_HELP: &str = "The diameter over its sheds, from its data sheet, for the ice on \
     the post itself. Ticked: in a line's weather case with ice the post is a cylinder of this \
     diameter with the case's ice round it, the gaps between the sheds full of ice; the ice's \
     weight and the wind on the iced width go to its base. Unticked: its library post's; where \
     that gives none either, no ice on the post (NOT ON THE SAFE SIDE in the cases with ice: the \
     post and the pylon can carry more than computed; give the diameter). The loads a line gives \
     have it; loads entered by hand here do not.";

/// How far a fixed post's top moves under which load (2026-12-30): given by
/// typing how far, unticked to take it away.
fn deflection_cell(
    ui: &mut egui::Ui,
    s: &ohl_structures::TypeString,
    put: &mut impl FnMut(StringChange, Option<String>),
) {
    use ohl_structures::insulators::PostDeflection;
    let given = s.deflection.map(|d| d.si());
    let mut on = given.is_some();
    // (No value to start from: the first one typed gives it.)
    let tick = ui
        .add_enabled(on, egui::Checkbox::new(&mut on, "deflection"))
        .on_hover_text(DEFLECTION_HELP)
        .on_disabled_hover_text(DEFLECTION_HELP);
    let now = given.unwrap_or(PostDeflection {
        by: 0.0,
        under: 1000.0,
    });
    let (mut mm, mut kn) = (now.by * 1000.0, now.under / 1000.0);
    let largest = 1000.0 * ohl_structures::insulators::LARGEST_DEFLECTION;
    let by = ui
        .add(
            egui::DragValue::new(&mut mm)
                .range(0.0..=largest)
                .speed(0.1)
                .max_decimals(2)
                .suffix(" mm"),
        )
        .on_hover_text(DEFLECTION_HELP);
    ui.label("under");
    let under = ui
        .add_enabled(
            on,
            egui::DragValue::new(&mut kn)
                .range(0.001..=1e4)
                .speed(0.05)
                .max_decimals(3)
                .suffix(" kN"),
        )
        .on_hover_text(DEFLECTION_HELP);
    if tick.changed() {
        put(StringChange::Deflection(None), None);
    } else if (by.changed() || under.changed()) && mm > 0.0 {
        // (The one not touched stays as it is, to the bit.)
        let d = PostDeflection {
            by: if by.changed() { mm / 1000.0 } else { now.by },
            under: if under.changed() {
                kn * 1000.0
            } else {
                now.under
            },
        };
        let dragged = by.is_pointer_button_down_on() || under.is_pointer_button_down_on();
        put(
            StringChange::Deflection(Some(d)),
            dragged.then(|| "deflection".into()),
        );
    }
}

/// What a fixed post's deflection does (OHL-Design's string form says the
/// same).
const DEFLECTION_HELP: &str = "How far its top moves across it under a load there, from its data \
     sheet: type how far (mm), then under which load (kN). Given: in a line its top gives way as \
     a spring, the wire or jumper on it with it; its ratings and the loads at its base take the \
     larger of that and of a rigid post. Unticked: its library post's; where that gives none \
     either, the post is rigid (NOT ON THE SAFE SIDE for clearances at its top: the wire there \
     can be that far from where it is computed; give the deflection).";

/// What a hinged post's hinge friction does (the post column's hover; the
/// line's string form says the same).
const HINGE_FRICTION_HELP: &str = "Its hinge friction, N·m: the moment the hinge holds before \
     the post turns. Unticked: frictionless (the default) — the post turns freely about the line \
     through its base and its brace's until the wires (or a jumper) balance it, and the pylon \
     takes no longitudinal load from the hinge (NOT ON THE SAFE SIDE for the pylon if the real \
     hinge sticks: its longitudinal load is then larger; tick and give the friction to take it). Ticked: the hinge holds the post where it is given while the moment needed is \
     at most this (stick), else the post turns until that moment is reached (slip); the moment \
     goes into the pylon at the post's base, so its longitudinal load includes the hinge's \
     friction up to this value.";

/// The kind of a joint, chosen in the Joints table: `given` as written,
/// `worked_out` as read (attach when a point is linked to it, support
/// with a support). The kind chosen (none: auto) when it changed.
fn kind_cell(
    ui: &mut egui::Ui,
    id: &str,
    given: Option<ohl_structures::JointKind>,
    worked_out: Option<ohl_structures::JointKind>,
) -> Option<Option<ohl_structures::JointKind>> {
    use ohl_structures::JointKind;
    let name = |k: Option<JointKind>| k.map_or("none", JointKind::as_str);
    let text = |k: Option<JointKind>| match k {
        Some(k) => k.as_str().to_owned(),
        None => format!("auto ({})", name(worked_out)),
    };
    let mut chosen = given;
    egui::ComboBox::from_id_salt(("joint-kind", id))
        .selected_text(text(given))
        .width(110.0)
        .show_ui(ui, |ui| {
            for k in [None, Some(JointKind::Attach), Some(JointKind::Support)] {
                ui.selectable_value(&mut chosen, k, text(k));
            }
        })
        .response
        .on_hover_text(match worked_out {
            Some(JointKind::Attach) => "An attach joint: strings hang here",
            Some(JointKind::Support) => "A support joint: the structure stands on it",
            None => "An ordinary joint (link a point to it to make it an attach joint)",
        });
    (chosen != given).then_some(chosen)
}

impl StructureApp {
    /// A panel of tables: its tools, the table chosen (when it has
    /// several), the table.
    pub fn sheet_panel(&mut self, ui: &mut egui::Ui, panel: Panel) {
        let Some(f) = &self.file else {
            return;
        };
        let t = f.structure_arc();
        let revision = f.revision();
        let g = self.geometry_of(&t, revision, None, Default::default());
        if panel == Panel::Generators {
            // Shown while the generator's form is.
            self.body.preview.clear();
        }
        let area = panel.area().unwrap_or_default();
        if matches!(
            panel,
            Panel::PointsInsulators | Panel::WiresSets | Panel::Joints | Panel::Members
        ) {
            self.tools(ui, &t, area);
        }
        if matches!(panel, Panel::Joints | Panel::Members) {
            self.body_tools(ui, &t);
        }
        let sheets = panel.sheets();
        let Some(mut sheet) = self.sheet(panel) else {
            return;
        };
        if sheets.len() > 1 {
            ui.horizontal(|ui| {
                for (s, name, tip) in sheets {
                    ui.selectable_value(&mut sheet, *s, *name)
                        .on_hover_text(*tip);
                }
            });
            self.sheets.insert(panel, sheet);
        }
        egui::ScrollArea::both()
            .id_salt(("sheet", panel))
            .auto_shrink(false)
            .show(ui, |ui| match sheet {
                Sheet::Structure => self.structure_sheet(ui, &t),
                Sheet::Points => self.points_sheet(ui, &t),
                Sheet::Strings => self.strings_sheet(ui, &t, &g),
                Sheet::Wires => self.wires_sheet(ui, &t, &g),
                Sheet::Sets => self.sets_sheet(ui, &t),
                Sheet::Joints => self.joints_sheet(ui, &t),
                Sheet::Members => self.members_sheet(ui, &t, &g),
                Sheet::Generators => self.generators_sheet(ui, &t),
                Sheet::Groups => self.groups_sheet(ui, &t),
                Sheet::Supports => self.supports_sheet(ui, &t),
                Sheet::Design => self.design_sheet(ui, &t),
                Sheet::Sections => self.items_sheet(ui, "section"),
                Sheet::Materials => self.items_sheet(ui, "material"),
                Sheet::Library => self.section_library_sheet(ui),
                Sheet::Pole => self.pole_sheet(ui, &t),
                Sheet::PoleDesign => self.pole_design_sheet(ui, &t),
                Sheet::Extensions => self.extensions_sheet(ui, &t),
            });
    }

    /// The points (or wire points) picked: where insulators start.
    pub fn picked_tops(&self) -> Vec<String> {
        self.selected
            .iter()
            .filter_map(|h| match h {
                Handle::Point(l) | Handle::Wire(l) => Some(l.clone()),
                _ => None,
            })
            .collect()
    }

    /// The joints picked, in order.
    pub fn picked_joints(&self) -> Vec<String> {
        self.selected
            .iter()
            .filter_map(|h| match h {
                Handle::Joint(id) => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    /// Geometry › Add a point (+ Point): at the top of the stick figure.
    pub fn add_point(&mut self) {
        let Some(f) = &mut self.file else {
            return;
        };
        let t = f.structure();
        let top = t
            .points
            .iter()
            .map(|p| p.position()[2].si())
            .fold(t.height.map_or(10.0, |h| h.si()), f64::max);
        let l = f.edit("add point", |doc, t| {
            edit::add_point(doc, t, [2.0, 0.0, top])
        });
        self.selected = vec![Handle::Point(l.clone())];
        self.message = Some((format!("added point {l}"), false));
    }

    /// I (one point picked) or V (two): insulators down to a new wire
    /// point.
    pub fn add_insulators(&mut self) {
        let tops = self.picked_tops();
        let name = match tops.len() {
            1 => "one string",
            2 => "two strings to one wire point",
            _ => return,
        };
        let Some(f) = &mut self.file else {
            return;
        };
        let length = self.string_length;
        match f.edit(name, |doc, t| edit::add_strings(doc, t, &tops, length)) {
            Ok(w) => {
                self.message = Some((
                    format!("added the strings to wire point {w}: put its set in Sets"),
                    false,
                ));
                self.selected = vec![Handle::Wire(w)];
            }
            Err(e) => self.message = Some((e, true)),
        }
    }

    /// Body › Add a joint: above the joint picked (or at the centre).
    pub fn add_joint(&mut self) {
        let Some(f) = &mut self.file else {
            return;
        };
        let at = match self.selected.last() {
            Some(Handle::Joint(id)) => f
                .structure()
                .nodes
                .iter()
                .find(|n| &n.id == id)
                .map(|n| n.point.map(|v| v.si()))
                .map(|p| [p[0], p[1], p[2] + 1.0]),
            _ => None,
        }
        .unwrap_or([0.0; 3]);
        let ids = f.edit("add joint", |doc, t| edit::symmetry::add_joint(doc, t, at));
        self.selected = vec![Handle::Joint(ids[0].clone())];
        self.message = Some((format!("added joint {}", ids.join(", ")), false));
    }

    /// Body › Member: between the two joints picked.
    pub fn add_member(&mut self) {
        let joints = self.picked_joints();
        let ([a, b], Some(f)) = (
            <[String; 2]>::try_from(joints).unwrap_or_default(),
            &mut self.file,
        ) else {
            return;
        };
        if a.is_empty() {
            return;
        }
        match f.edit("add member", |doc, t| {
            edit::symmetry::add_member(doc, t, &a, &b)
        }) {
            Ok(ids) => {
                let more = if ids.len() > 1 {
                    format!(" and its images {}", ids[1..].join(", "))
                } else {
                    String::new()
                };
                self.message = Some((format!("added member {} ({a}–{b}){more}", ids[0]), false));
                // The next member starts at the second joint.
                self.selected = vec![Handle::Joint(b)];
            }
            Err(e) => self.message = Some((e, true)),
        }
    }

    /// Joint `id` given kind `kind` (none: worked out): one edit (one undo
    /// step); refused for a joint carrying points made a support joint.
    pub fn set_joint_kind(&mut self, id: &str, kind: Option<ohl_structures::JointKind>) {
        let Some(f) = &mut self.file else {
            return;
        };
        let what = format!(
            "kind of joint {id}: {}",
            kind.map_or("auto", ohl_structures::JointKind::as_str)
        );
        self.message = Some(
            match f.edit(&what, |doc, t| {
                edit::links::set_joint_kind(doc, t, id, kind)
            }) {
                Ok(()) => (what, false),
                Err(e) => (e, true),
            },
        );
    }

    /// One joint picked that strings may hang from (not a support joint).
    pub fn picked_attachable_joint(&self) -> bool {
        match (&self.file, self.selected.as_slice()) {
            (Some(f), [Handle::Joint(j)]) => {
                f.structure().linkable_joints().iter().any(|x| &x.id == j)
            }
            _ => false,
        }
    }

    /// Body › Point on the joint: a point on the joint picked (not on a
    /// support joint: strings hang from attach joints).
    pub fn point_here(&mut self) {
        if !self.picked_attachable_joint() {
            self.message = Some((
                "Point here: pick one joint that is not a support joint (strings hang from \
                 attach joints)"
                    .into(),
                true,
            ));
            return;
        }
        let (Some(f), [Handle::Joint(j)]) = (&mut self.file, self.selected.as_slice()) else {
            return;
        };
        let j = j.clone();
        let l = f.edit("add point", |doc, t| edit::add_point_at_joint(doc, t, &j));
        self.selected = vec![Handle::Point(l.clone())];
        self.message = Some((format!("added point {l} on joint {j}"), false));
    }

    /// Delete…: what is picked, asked first.
    /// Asks before deleting what is picked (all of it, with what goes
    /// with each: one confirmation, one undo step).
    pub fn ask_delete(&mut self) {
        let Some(f) = &self.file else {
            return;
        };
        let mut picked = self.selected.iter();
        if let Some(first) = picked.next() {
            let mut r = edit::symmetry::removal(f.structure(), first);
            for h in picked {
                r.merge(edit::symmetry::removal(f.structure(), h));
            }
            self.confirm = Some(r);
        }
    }

    /// The tools of a Geometry or Body panel: snap, add, presets, delete,
    /// fit, what is picked.
    fn tools(&mut self, ui: &mut egui::Ui, _t: &StructureType, area: Area) {
        ui.horizontal_wrapped(|ui| {
            if area == Area::Geometry {
                // Named as the tools and the Geometry menu.
                if ui
                    .add(crate::icons::Icon::AddPoint.button(ui, "Add a point"))
                    .on_hover_text("A point where strings hang, at the top of the stick figure (move it in the view or the table)")
                    .clicked()
                {
                    self.add_point();
                }
                let tops = self.picked_tops();
                for (icon, name, n, help) in [
                    (crate::icons::Icon::OneString, "One string below the point", 1, "A string from the point picked down to a new wire point (its set: Sets)"),
                    (crate::icons::Icon::TwoStrings, "Two strings to one wire point", 2, "Two strings from the two points picked to one wire point below their middle"),
                ] {
                    if ui
                        .add_enabled(tops.len() == n, icon.button(ui, name))
                        .on_hover_text(help)
                        .on_disabled_hover_text(if n == 1 {
                            "Pick one point (or a wire point: a string below it)"
                        } else {
                            "Pick two points (Shift + click the second)"
                        })
                        .clicked()
                    {
                        self.add_insulators();
                    }
                }
            }
            if area == Area::Body {
                if ui
                    .add(crate::icons::Icon::AddJoint.button(ui, "Add a joint"))
                    .on_hover_text("A joint above the joint picked (or at the centre)")
                    .clicked()
                {
                    self.add_joint();
                }
                let joints = self.picked_joints();
                if ui
                    .add_enabled(
                        joints.len() == 2,
                        crate::icons::Icon::AddMember.button(ui, "Add a member"),
                    )
                    .on_hover_text("A member between the two joints picked")
                    .on_disabled_hover_text("Pick two joints (Shift + click the second)")
                    .clicked()
                {
                    self.add_member();
                }
                if self.picked_attachable_joint()
                    && ui
                        .add(crate::icons::Icon::PointOnJoint.button(ui, "Point on the joint"))
                        .on_hover_text("A point where strings hang, on this joint (it moves with it)")
                        .clicked()
                {
                    self.point_here();
                }
            }
            ui.separator();
            let mut held = self.link.is_some();
            if ui
                .toggle_value(&mut held, "Link")
                .on_hover_text(
                    "The Link tool: click an attachment point, then the joint to link it to \
                     (right-click or Escape: cancel)",
                )
                .changed()
            {
                self.toggle_link_tool();
            }
            if ui
                .add_enabled(!self.selected.is_empty(), egui::Button::new("Delete selected…"))
                .on_hover_text(
                    "Delete what is picked, with what goes with each (asks first; one undo step)",
                )
                .on_disabled_hover_text("Pick something first")
                .clicked()
            {
                self.ask_delete();
            }
            if ui.button("Fit").on_hover_text("Show the whole structure").clicked() {
                self.view_fit = true;
            }
            if !self.selected.is_empty() {
                ui.label(
                    egui::RichText::new(
                        self.selected
                            .iter()
                            .map(Handle::describe)
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                    .color(egui::Color32::from_rgb(255, 235, 60)),
                );
            }
        });
    }

    /// The file's own fields: name, height of the stick figure, level of
    /// the feet, height extensions.
    fn structure_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        let Some(f) = &mut self.file else {
            return;
        };
        egui::Grid::new("structure-fields")
            .striped(true)
            .show(ui, |ui| {
                ui.strong("id");
                ui.label(&t.id)
                    .on_hover_text("Its id: the line refers to it (renamed in the file only)");
                ui.end_row();
                ui.strong("name");
                let mut name = t.name.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(240.0));
                if r.changed()
                    && let Err(e) = f.edit("name", |doc, _| {
                        edit::set_top_field(doc, "name", Some(&name), false)
                    })
                {
                    self.message = Some((e, true));
                }
                ui.end_row();
                for (key, label, tip, value) in [
                    (
                        "height",
                        "height",
                        "Top of the shaft in the stick drawing (none: the highest point)",
                        t.height.map(|h| h.si()),
                    ),
                    (
                        "foot",
                        "feet at",
                        "Level of the feet in the structure's z (none: 0, the ground)",
                        t.foot.map(|h| h.si()),
                    ),
                ] {
                    ui.strong(label).on_hover_text(tip);
                    ui.horizontal(|ui| {
                        let mut on = value.is_some();
                        let mut v = value.unwrap_or(0.0);
                        let a = ui.checkbox(&mut on, "");
                        let b = ui.add_enabled(
                            on,
                            egui::DragValue::new(&mut v)
                                .speed(0.05)
                                .max_decimals(3)
                                .suffix(" m"),
                        );
                        hold(f, &b, label);
                        if a.changed() || b.changed() {
                            let text = format!("{v}");
                            if let Err(e) = f.edit(label, |doc, _| {
                                edit::set_top_field(doc, key, on.then_some(text.as_str()), true)
                            }) {
                                self.message = Some((e, true));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        ui.separator();
        ui.strong("Extensions").on_hover_text(
            "Named heights added below the reference level: every point above the feet rises by dz",
        );
        let mut drop: Option<String> = None;
        egui::Grid::new("extensions").striped(true).show(ui, |ui| {
            for h in ["name", "dz [m]", ""] {
                crate::style::header(ui, h, "");
            }
            ui.end_row();
            for e in &t.extensions {
                ui.label(&e.name);
                let mut dz = e.dz.si();
                let r = crate::style::field(
                    ui,
                    egui::DragValue::new(&mut dz).speed(0.05).max_decimals(3),
                );
                hold(f, &r, "extension");
                if r.changed() {
                    f.edit("extension", |doc, _| edit::set_extension(doc, &e.name, dz));
                }
                if ui
                    .small_button("🗑")
                    .on_hover_text("Delete this extension")
                    .clicked()
                {
                    drop = Some(e.name.clone());
                }
                ui.end_row();
            }
        });
        if let Some(n) = drop {
            f.edit("delete extension", |doc, _| edit::remove_extension(doc, &n));
        }
        if ui.button("+ Extension").clicked() {
            let next = (1..)
                .map(|k| format!("+{}", 3 * k))
                .find(|n| !t.extensions.iter().any(|e| &e.name == n))
                .expect("a free name");
            let dz: f64 = next[1..].parse().unwrap_or(3.0);
            f.edit("add extension", |doc, _| {
                edit::set_extension(doc, &next, dz)
            });
        }
    }

    /// The attachment points: label, where (typed: a point on a joint
    /// stays on it, its offset follows — decided 2026-10-21), its
    /// joint, its offset from it (typed for one on a joint), the offset's
    /// length, the strings hanging from it; a row's menu links or unlinks
    /// it.
    fn points_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        // The placed structure's links the line sent, where they differ
        // from the type's (OHL-Design's relinks, 2026-11-15).
        let placed: Vec<(String, String)> = t
            .points
            .iter()
            .filter_map(|p| self.placed_link_of(&p.label).map(|n| (p.label.clone(), n)))
            .collect();
        let attach = crate::link_tool::attach_joints(t);
        let Some(f) = &mut self.file else {
            return;
        };
        let joints = t.joints();
        let mut action = None;
        let mut link_to: Option<(String, String)> = None;
        egui::Grid::new("points").striped(true).show(ui, |ui| {
            for (h, tip) in [
                ("attachment point", "Where strings hang; right-click: link, unlink"),
                ("x [m]", "Where it is: typed, a point on a joint stays on it and its offset follows"),
                ("y [m]", ""),
                ("z [m]", ""),
                ("joint", "The joint it is linked to: choose one in the list (search, or type its id), or use the Link or Move attachment point tool. Not on the joint: you are asked whether to move the point onto it (the default) or keep its position at an offset. One undo step"),
                ("offset x [m]", "From its joint to it: a rigid link, whose moment the analysis applies at the joint"),
                ("offset y [m]", ""),
                ("offset z [m]", ""),
                ("length [m]", "The offset's length"),
                ("strings", "Strings hanging from it"),
            ] {
                crate::style::header(ui, h, tip);
            }
            ui.end_row();
            for p in &t.points {
                let hanging = t.strings.iter().filter(|x| x.top == p.label).count();
                let h = Handle::Point(p.label.clone());
                let r = row(
                    ui,
                    &mut self.selected,
                    &mut self.scroll_to,
                    h.clone(),
                    &p.label,
                );
                r.context_menu(|ui| {
                    if ui.button("Link to a joint…").clicked() {
                        action = Some(crate::link_tool::LinkAction::Start(p.label.clone()));
                        ui.close();
                    }
                    if ui.button("Unlink").clicked() {
                        action = Some(crate::link_tool::LinkAction::Unlink(p.label.clone()));
                        ui.close();
                    }
                });
                let mut at = p.position().map(|v| v.si());
                let free = p.node.is_none();
                let mut moved = false;
                for v in &mut at {
                    let r = coord(ui, v);
                    hold(f, &r, &format!("move point {}", p.label));
                    moved |= r.changed();
                }
                if moved
                    && let Err(e) = f.edit(&format!("move point {}", p.label), |doc, t| {
                        edit::move_to(doc, t, &h, at)
                    })
                {
                    self.message = Some((e, true));
                }
                let own = joints
                    .iter()
                    .any(|j| j.id == p.joint && j.source == ohl_structures::JointSource::Point);
                let shown = if p.unlinked {
                    "unlinked".to_owned()
                } else if own {
                    format!("{} (its own place)", p.joint)
                } else {
                    p.joint.clone()
                };
                let in_line = placed.iter().find(|(l, _)| *l == p.label).map(|(_, n)| n);
                ui.horizontal(|ui| {
                    let r = egui::ComboBox::from_id_salt(("point-joint", &p.label))
                        .selected_text(shown)
                        .width(96.0)
                        .show_ui(ui, |ui| {
                            let search = self.buffers.entry("point-joint-search".into()).or_default();
                            ui.add(
                                egui::TextEdit::singleline(search)
                                    .hint_text("search, or type a joint's id")
                                    .desired_width(150.0),
                            );
                            let s = search.trim().to_lowercase();
                            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                                for j in attach
                                    .iter()
                                    .filter(|j| s.is_empty() || j.to_lowercase().contains(&s))
                                {
                                    if ui
                                        .selectable_label(!p.unlinked && *j == p.joint, j.as_str())
                                        .clicked()
                                    {
                                        link_to = Some((p.label.clone(), j.clone()));
                                    }
                                }
                            });
                            let typed = search.trim().to_owned();
                            if !typed.is_empty()
                                && !attach.contains(&typed)
                                && ui
                                    .button(format!("Link to joint {typed}"))
                                    .on_hover_text("A joint typed by its id (refused, with why, when it takes no link)")
                                    .clicked()
                            {
                                link_to = Some((p.label.clone(), typed));
                            }
                            if attach.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        "No attach joint yet: add a joint (Body), or set a \
                                         joint's kind to attach (Joints table)",
                                    )
                                    .weak(),
                                );
                            }
                        })
                        .response;
                    r.on_hover_text(if p.unlinked {
                        "Linked to no joint: its strings are not attached to the 3D structure. \
                         Choose a joint to link it"
                    } else {
                        "Choose another joint to move the point there (asked: onto the joint, or \
                         its position kept at an offset)"
                    });
                    if let Some(n) = in_line {
                        ui.colored_label(ui.visuals().warn_fg_color, "line differs")
                            .on_hover_text(format!(
                                "The placed structure links this point differently in the line \
                                 ({n}, made in OHL-Design): its results here use the line's link"
                            ));
                    }
                });
                let mut o = t.point_offset(p);
                let mut shifted = false;
                for v in &mut o {
                    if free {
                        ui.label("—").on_hover_text("Its own joint: no offset");
                    } else {
                        let r = coord(ui, v);
                        hold(f, &r, &format!("offset of point {}", p.label));
                        shifted |= r.changed();
                    }
                }
                if shifted
                    && let Err(e) = f.edit(&format!("offset of point {}", p.label), |doc, t| {
                        edit::links::link_point(doc, t, &p.label, &p.joint, o)
                    })
                {
                    self.message = Some((e, true));
                }
                crate::style::num_label(
                    ui,
                    format!("{:.3}", (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt()),
                );
                crate::style::num_label(ui, hanging.to_string());
                ui.end_row();
            }
        });
        if let Some(a) = action {
            self.link_action(a);
        }
        if let Some((label, joint)) = link_to {
            self.buffers.remove("point-joint-search");
            self.request_link(&label, &joint, "the list");
        }
        // A second circuit without typing it (2026-12-21): the points
        // picked, else all that have no point across the line.
        let picked: Vec<String> = self
            .selected
            .iter()
            .filter_map(|h| match h {
                Handle::Point(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        let alone = edit::without_other_side(t, (!picked.is_empty()).then_some(&picked));
        if !alone.is_empty()
            && ui
                .button(format!("The other side too ({})", alone.join(", ")))
                .on_hover_text(
                    "Each of these points gets one across the line with the same strings and the \
                     next free set numbers (a second circuit). Points picked: those alone. One \
                     undo step",
                )
                .clicked()
        {
            self.other_side_too(&alone);
        }
        if t.points.is_empty() {
            ui.label(
                egui::RichText::new("No point yet: Geometry › Add a point (or Body › Point on the joint, on a joint selected).")
                    .weak(),
            );
        }
    }

    fn wires_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType, g: &Geometry) {
        let Some(f) = &mut self.file else {
            return;
        };
        egui::Grid::new("wires").striped(true).show(ui, |ui| {
            for (h, tip) in [
                ("wire point", "Its label"),
                (
                    "x [m]",
                    "Placed by its string(s); typed only for one no string reaches (fixed)",
                ),
                ("y [m]", ""),
                ("z [m]", ""),
                (
                    "held by",
                    "The strings ending here (one, or two to one wire point)",
                ),
                ("below it", "Strings hanging from it"),
                ("set", "A set on it: a wire is strung here (Sets)"),
                ("counterweight [N]", "A weight hanging at it"),
            ] {
                crate::style::header(ui, h, tip);
            }
            ui.end_row();
            for w in &t.wires {
                let h = Handle::Wire(w.label.clone());
                row(
                    ui,
                    &mut self.selected,
                    &mut self.scroll_to,
                    h.clone(),
                    &w.label,
                );
                let held: Vec<&str> = t
                    .strings
                    .iter()
                    .filter(|x| x.wire == w.label)
                    .map(|x| x.label.as_str())
                    .collect();
                let mut at = g.at(&w.label).unwrap_or([0.0; 3]);
                if held.is_empty() {
                    let mut moved = false;
                    for v in &mut at {
                        let r = coord(ui, v);
                        hold(f, &r, &format!("move wire point {}", w.label));
                        moved |= r.changed();
                    }
                    if moved {
                        let _ = f.edit(&format!("move wire point {}", w.label), |doc, t| {
                            edit::move_to(doc, t, &h, at)
                        });
                    }
                } else {
                    for v in at {
                        crate::style::num_label(ui, format!("{v:.3}")).on_hover_text(
                            "Placed by its string(s): change their length or direction",
                        );
                    }
                }
                ui.label(if held.is_empty() {
                    "— (fixed)".to_owned()
                } else {
                    held.join(", ")
                });
                let below: Vec<&str> = t
                    .strings
                    .iter()
                    .filter(|x| x.top == w.label)
                    .map(|x| x.label.as_str())
                    .collect();
                ui.label(below.join(", "));
                ui.label(w.set.map_or("—".to_owned(), |s| s.to_string()));
                let mut cw = w.weight.map_or(0.0, |x| x.si());
                let r = crate::style::field(
                    ui,
                    egui::DragValue::new(&mut cw)
                        .range(0.0..=1e6)
                        .speed(10.0)
                        .max_decimals(0),
                );
                hold(f, &r, "counterweight");
                if r.changed() {
                    f.edit("counterweight", |doc, _| {
                        edit::set_counterweight(doc, &w.label, cw)
                    });
                }
                ui.end_row();
            }
        });
    }

    fn sets_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        let Some(f) = &mut self.file else {
            return;
        };
        let kind = |w: &str| {
            let on: Vec<&ohl_structures::TypeString> =
                t.strings.iter().filter(|x| x.wire == w).collect();
            if on.is_empty() {
                "fixed (no string)"
            } else if on.iter().any(|x| x.strain) {
                "strain"
            } else {
                "suspension"
            }
        };
        let mut drop_set: Option<String> = None;
        egui::Grid::new("sets").striped(true).show(ui, |ui| {
            for (h, tip) in [
                (
                    "set",
                    "Its number: sections and jumpers end here (unique on the structure)",
                ),
                ("on wire point", "The wire point it is on"),
                (
                    "kind",
                    "From its string: suspension (the wire runs through) or strain (the wire ends)",
                ),
                ("", ""),
            ] {
                crate::style::header(ui, h, tip);
            }
            ui.end_row();
            let mut sets: Vec<&ohl_structures::TypeWire> =
                t.wires.iter().filter(|w| w.set.is_some()).collect();
            sets.sort_by_key(|w| w.set);
            for w in sets {
                let set = w.set.expect("filtered");
                let mut n = i64::from(set);
                let r = ui.add(egui::DragValue::new(&mut n).range(1..=99_999));
                if r.changed() {
                    let n = u32::try_from(n).unwrap_or(set);
                    if let Err(e) =
                        f.edit("set number", |doc, t| edit::set_set(doc, t, &w.label, n))
                    {
                        self.message = Some((e, true));
                    }
                }
                let mut on = w.label.clone();
                egui::ComboBox::from_id_salt(("set-on", set))
                    .selected_text(&on)
                    .show_ui(ui, |ui| {
                        for x in t
                            .wires
                            .iter()
                            .filter(|x| x.set.is_none() || x.label == w.label)
                        {
                            ui.selectable_value(&mut on, x.label.clone(), &x.label);
                        }
                    });
                if on != w.label {
                    f.edit("move set", |doc, _| edit::move_set(doc, &w.label, &on, set));
                }
                ui.label(kind(&w.label));
                if ui
                    .small_button("🗑")
                    .on_hover_text("Take the set off (the wire point stays)")
                    .clicked()
                {
                    drop_set = Some(w.label.clone());
                }
                ui.end_row();
            }
        });
        if let Some(l) = drop_set {
            f.edit("take the set off", |doc, _| edit::drop_set(doc, &l));
        }
        let free: Vec<&str> = t
            .wires
            .iter()
            .filter(|w| w.set.is_none())
            .map(|w| w.label.as_str())
            .collect();
        let mut add: Option<String> = None;
        ui.add_enabled_ui(!free.is_empty(), |ui| {
            egui::ComboBox::from_id_salt("set-add")
                .selected_text("+ Set on wire point…")
                .show_ui(ui, |ui| {
                    for l in &free {
                        if ui.selectable_label(false, *l).clicked() {
                            add = Some((*l).to_owned());
                        }
                    }
                })
                .response
                .on_hover_text("A set where a wire will be strung: the next free number");
        });
        if let Some(l) = add
            && let Some(n) = f.edit("add set", |doc, t| edit::add_set(doc, t, &l))
        {
            self.message = Some((format!("set {n} on {l}"), false));
        }
    }

    fn strings_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType, g: &Geometry) {
        let Some(f) = &mut self.file else {
            return;
        };
        let insulators: &InsulatorLibrary = &self.insulators;
        let ahead = self.ahead;
        let tops: Vec<&str> = t
            .points
            .iter()
            .map(|p| p.label.as_str())
            .chain(t.wires.iter().map(|w| w.label.as_str()))
            .collect();
        let assemblies: Vec<&ohl_structures::InsulatorAssembly> = insulators.iter().collect();
        let picked = self
            .selected
            .iter()
            .find_map(|h| match h {
                Handle::Point(l) | Handle::Wire(l) => Some(l.clone()),
                _ => None,
            })
            .or_else(|| t.points.first().map(|p| p.label.clone()));
        ui.horizontal_wrapped(|ui| {
            let from = picked.clone().unwrap_or_default();
            let can = picked.is_some();
            let length = self.string_length;
            if ui
                .add_enabled(can, egui::Button::new("+ New string"))
                .on_hover_text(format!(
                    "From {from} (the point picked), {length:.2} m, hanging, to a new wire point"
                ))
                .on_disabled_hover_text("Add an attachment point first")
                .clicked()
            {
                match f.edit("new string", |doc, t| {
                    edit::new_string(doc, t, &from, None, length, None)
                }) {
                    Ok((l, w)) => {
                        self.message = Some((format!("string {l} from {from} to {w}"), false));
                        self.selected = vec![Handle::Wire(w)];
                    }
                    Err(e) => self.message = Some((e, true)),
                }
            }
            let mut chosen: Option<String> = None;
            let on = can && !assemblies.is_empty();
            ohl_ui::in_row::whole_enabled(ui, "from-library", on, |ui| {
                egui::ComboBox::from_id_salt("insulator-from-library")
                    .selected_text("From the library…")
                    .height(300.0)
                    .show_ui(ui, |ui| {
                        for a in &assemblies {
                            if ui
                                .selectable_label(false, format!("{} — {}", a.id, a.name))
                                .clicked()
                            {
                                chosen = Some(a.id.clone());
                            }
                        }
                    })
                    .response
                    .on_hover_text(format!("An assembly of the library from {from}"))
                    .on_disabled_hover_text("No insulator assemblies next to the file");
            });
            if let Some(id) = chosen
                && let Some(a) = assemblies.iter().find(|a| a.id == id)
            {
                match f.edit("new string", |doc, t| {
                    edit::new_string(doc, t, &from, Some(a), a.length.si(), None)
                }) {
                    Ok((l, w)) => {
                        self.message =
                            Some((format!("string {l} ({id}) from {from} to {w}"), false));
                        self.selected = vec![Handle::Wire(w)];
                    }
                    Err(e) => self.message = Some((e, true)),
                }
            }
            ui.label("length");
            ui.add(
                egui::DragValue::new(&mut self.string_length)
                    .range(0.05..=50.0)
                    .speed(0.05)
                    .max_decimals(3)
                    .suffix(" m"),
            );
        });
        let mut changes: Vec<(String, StringChange, Option<String>)> = Vec::new();
        let mut delete: Option<String> = None;
        egui::Grid::new("strings").striped(true).show(ui, |ui| {
            for (h, tip) in [
                ("insulator", "Its label"),
                (
                    "hangs from",
                    "An attachment point, or another string's wire point",
                ),
                ("wire point", "Where it ends: another string's makes two strings to one wire point"),
                (
                    "kind",
                    "Suspension: the wire runs through its set. Strain: the wire ends at its set",
                ),
                (
                    "assembly",
                    "One of the insulator assemblies, or none: a length",
                ),
                (
                    "length [m]",
                    "From its top to its wire point: it places the wire point",
                ),
                (
                    "angle [°]",
                    "From straight down: 0° hanging, 90° level, 180° up",
                ),
                (
                    "direction [°]",
                    "In plan, clockwise seen from above (ahead at the angle given)",
                ),
                ("weight [N]", "Its weight (default: its assembly's)"),
                (
                    "wind area [m²]",
                    "The area the wind blows on (default: its assembly's)",
                ),
                (
                    "compression [N]",
                    "The push it may take (two strings to one wire point); none: tension only. \
                     A post's compression rating",
                ),
                (
                    "post",
                    "A post insulator: it stands on the point it starts from (its base, earthed) \
                     and holds its wire point at its other end — fixed: rigidly, a cantilever, \
                     its moment sent to the pylon with its force; hinged: turning about its base, \
                     held by a brace (another string to its wire point), forces only. Then its \
                     cantilever rating (the load across it at its top; unticked: its library \
                     post's, else not checked) and the direction its clamp holds a jumper in: \
                     the exit angle from the horizontal (negative: down; unticked: level) and in \
                     plan (unticked: towards the jumper's other end)",
                ),
                (
                    "limits",
                    "Compared by OHL-Design's String checks (Checks › String checks) with the \
                     string's force and swing in each weather case: the tension it is rated \
                     for, the swing from straight down it may take (any direction), across and \
                     along the line. Unticked: not given — its assembly's, if it gives one \
                     (shown dimmed)",
                ),
                ("description", "What it is, in words"),
                ("", ""),
            ] {
                crate::style::header(ui, h, tip);
            }
            ui.end_row();
            for s in &t.strings {
                let a = s
                    .insulator
                    .as_ref()
                    .and_then(|i| assemblies.iter().find(|a| &a.id == i).copied());
                let mut put = |c: StringChange, held: Option<String>| {
                    changes.push((s.label.clone(), c, held));
                };
                ui.label(&s.label);
                let mut top = s.top.clone();
                egui::ComboBox::from_id_salt(("string-top", &s.label))
                    .selected_text(&top)
                    .show_ui(ui, |ui| {
                        for l in tops.iter().filter(|l| **l != s.wire) {
                            ui.selectable_value(&mut top, (*l).to_owned(), *l);
                        }
                    });
                if top != s.top {
                    put(StringChange::Top(top), None);
                }
                let mut wire = s.wire.clone();
                egui::ComboBox::from_id_salt(("string-wire", &s.label))
                    .selected_text(&wire)
                    .show_ui(ui, |ui| {
                        for w in t.wires.iter().filter(|w| w.label != s.top) {
                            ui.selectable_value(&mut wire, w.label.clone(), &w.label);
                        }
                    });
                if wire != s.wire {
                    put(StringChange::Wire(wire), None);
                }
                let mut strain = s.strain;
                egui::ComboBox::from_id_salt(("string-clamp", &s.label))
                    .selected_text(if strain { "strain" } else { "suspension" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut strain, false, "suspension");
                        ui.selectable_value(&mut strain, true, "strain");
                    });
                if strain != s.strain {
                    put(StringChange::Strain(strain), None);
                }
                let mut pick = s.insulator.clone();
                egui::ComboBox::from_id_salt(("string-insulator", &s.label))
                    .selected_text(pick.as_deref().unwrap_or("— (a length)"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, None, "— (a length)");
                        for a in &assemblies {
                            ui.selectable_value(&mut pick, Some(a.id.clone()), &a.id)
                                .on_hover_text(format!(
                                    "{}: {:.3} m, {:.0} N{}",
                                    a.name,
                                    a.length.si(),
                                    a.weight.si(),
                                    if a.kind == AssemblyKind::Strain {
                                        ", strain"
                                    } else {
                                        ""
                                    }
                                ));
                        }
                    });
                if pick != s.insulator {
                    put(StringChange::Assembly(pick), None);
                }
                let ends = g.at(&s.top).zip(g.at(&s.wire));
                let len_now = ends.map_or(0.0, |(a, b)| polar(a, b).2);
                let mut l = a.map_or(s.length.map_or(len_now, |l| l.si()), |a| a.length.si());
                if a.is_some() {
                    crate::style::num_label(ui, format!("{l:.3}")).on_hover_text("Its assembly's");
                } else {
                    let r = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut l)
                            .range(0.01..=50.0)
                            .speed(0.01)
                            .max_decimals(3),
                    );
                    if r.changed() {
                        put(
                            StringChange::Length(l),
                            r.is_pointer_button_down_on()
                                .then(|| "string length".into()),
                        );
                    }
                }
                let legs = t.strings.iter().filter(|x| x.wire == s.wire).count();
                if legs == 1 {
                    let (angle, direction) = s.angles();
                    let (mut dn, mut dr) = (angle, (direction + ahead).rem_euclid(360.0));
                    let a1 = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut dn)
                            .range(0.0..=180.0)
                            .speed(0.5)
                            .max_decimals(2),
                    );
                    let a2 = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut dr)
                            .range(0.0..=360.0)
                            .speed(0.5)
                            .max_decimals(2),
                    );
                    if a1.changed() || a2.changed() {
                        let held = (a1.is_pointer_button_down_on()
                            || a2.is_pointer_button_down_on())
                        .then(|| "string direction".into());
                        put(
                            StringChange::Direction(dn, (dr - ahead).rem_euclid(360.0)),
                            held,
                        );
                    }
                } else {
                    let (dn, dr, _) = ends.map_or((0.0, 0.0, 0.0), |(a, b)| polar(a, b));
                    let why = "One of two strings to one wire point: its direction follows where they meet";
                    crate::style::num_label(ui, format!("{dn:.2}")).on_hover_text(why);
                    crate::style::num_label(ui, format!("{:.2}", (dr + ahead).rem_euclid(360.0)))
                        .on_hover_text(why);
                }
                let mut w = s
                    .weight
                    .map(|w| w.si())
                    .or(a.map(|a| a.weight.si()))
                    .unwrap_or(0.0);
                let r = crate::style::field(
                    ui,
                    egui::DragValue::new(&mut w)
                        .range(0.0..=1e6)
                        .speed(1.0)
                        .max_decimals(1),
                );
                if r.changed() {
                    put(
                        StringChange::Weight(w),
                        r.is_pointer_button_down_on()
                            .then(|| "string weight".into()),
                    );
                }
                let mut wa = s
                    .wind_area
                    .map(|w| w.si())
                    .or(a.map(|a| a.wind_area.si()))
                    .unwrap_or(0.0);
                let r = crate::style::field(
                    ui,
                    egui::DragValue::new(&mut wa)
                        .range(0.0..=100.0)
                        .speed(0.005)
                        .max_decimals(3),
                );
                if r.changed() {
                    put(
                        StringChange::WindArea(wa),
                        r.is_pointer_button_down_on().then(|| "wind area".into()),
                    );
                }
                ui.horizontal(|ui| {
                    let mut push = s.compression.is_some();
                    let mut c = s.compression.map_or(0.0, |c| c.si());
                    let a = ui.checkbox(&mut push, "");
                    let b = ui
                        .add_enabled_ui(push, |ui| {
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut c)
                                    .range(0.0..=1e7)
                                    .speed(10.0)
                                    .max_decimals(0),
                            )
                        })
                        .inner;
                    if a.changed() || b.changed() {
                        put(
                            StringChange::Compression(push.then_some(c)),
                            b.is_pointer_button_down_on().then(|| "compression".into()),
                        );
                    }
                });
                let library = a.is_some_and(|a| a.kind == AssemblyKind::Post);
                post_cell(ui, s, library, ahead, &mut put);
                ui.horizontal(|ui| {
                    let own = s.limits();
                    let from = a.map(|a| a.limits()).unwrap_or_default();
                    let fields = edit::limit_fields(own, from);
                    for edit::LimitField {
                        name,
                        own: v,
                        inherited,
                        start: default,
                        angle,
                        change: make,
                    } in fields
                    {
                        let mut on = v.is_some();
                        let mut x = v.or(inherited).unwrap_or(default);
                        let tick = ui.checkbox(&mut on, name);
                        let d = if on {
                            ui.add(if angle {
                                egui::DragValue::new(&mut x)
                                    .range(0.0..=180.0)
                                    .speed(0.5)
                                    .max_decimals(2)
                                    .suffix("°")
                            } else {
                                egui::DragValue::new(&mut x)
                                    .range(1.0..=1e9)
                                    .speed(100.0)
                                    .max_decimals(0)
                                    .suffix(" N")
                            })
                        } else if let Some(i) = inherited {
                            ui.weak(if angle {
                                format!("{i:.2}°")
                            } else {
                                format!("{i:.0} N")
                            })
                            .on_hover_text("Its assembly's")
                        } else {
                            ui.weak("—")
                        };
                        if tick.changed() || (on && d.changed()) {
                            put(
                                make(on.then_some(x)),
                                d.is_pointer_button_down_on()
                                    .then(|| format!("string {name} limit")),
                            );
                        }
                    }
                    // What its ratings are (decided 2026-12-08).
                    ratings_cell(ui, s, a, &mut put);
                });
                let mut d = s.description.clone();
                if ui
                    .add(egui::TextEdit::singleline(&mut d).desired_width(160.0))
                    .changed()
                {
                    put(StringChange::Description(d), None);
                }
                if ui
                    .small_button("🗑")
                    .on_hover_text("Delete this string")
                    .clicked()
                {
                    delete = Some(s.label.clone());
                }
                ui.end_row();
            }
        });
        for (label, change, held) in changes {
            if let Some(what) = &held {
                f.begin(what);
            }
            if let Err(e) = f.edit(&format!("string {label}"), |doc, t| {
                edit::set_string(doc, t, g, insulators, &label, change)
            }) {
                self.message = Some((e, true));
            }
        }
        if let Some(label) = delete {
            f.edit("delete string", |doc, t| {
                edit::delete_string(doc, t, g, &label)
            });
            self.message = Some((format!("deleted string {label}"), false));
        }
        if t.strings.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No string yet: pick an attachment point, then + New string or From the library.",
                )
                .weak(),
            );
        }
    }

    fn joints_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        self.joint_kinds_fold(ui);
        let Some(f) = &mut self.file else {
            return;
        };
        let joints = t.joints();
        // By joint id (the first of an id, as a search finds it): a search
        // per row through the joints and members was slow on a large
        // lattice.
        use std::collections::HashMap;
        let worked: HashMap<&str, Option<ohl_structures::JointKind>> = joints
            .iter()
            .rev()
            .map(|j| (j.id.as_str(), j.kind))
            .collect();
        let mut meeting: HashMap<&str, usize> = HashMap::new();
        for m in &t.members {
            for (k, id) in m.nodes.iter().enumerate() {
                if !m.nodes[..k].contains(id) {
                    *meeting.entry(id.as_str()).or_default() += 1;
                }
            }
        }
        let mut linked: HashMap<&str, Vec<&str>> = HashMap::new();
        for p in &t.points {
            linked
                .entry(p.joint.as_str())
                .or_default()
                .push(p.label.as_str());
        }
        let mut change = None;
        // Only the rows in view are drawn (a large lattice has thousands,
        // performance review 2026-10-26); a joint picked elsewhere is
        // brought into view by its place.
        let target = match &self.scroll_to {
            Some(Handle::Joint(id)) => t.nodes.iter().position(|n| &n.id == id),
            _ => None,
        };
        if target.is_some() {
            self.scroll_to = None;
        }
        let mut table = crate::rows::Table::new(ui, "joints", 7);
        table.header(
            ui,
            &[
                ("joint", "Its id"),
                ("x [m]", ""),
                ("y [m]", ""),
                ("z [m]", ""),
                (
                    "kind",
                    "attach: strings hang here (through the attachment points linked to it); \
                     support: where the structure stands on its foundation; none: an ordinary \
                     joint. \"auto\": not written, worked out (attach when a point is linked \
                     to it, support when it has a support)",
                ),
                ("members", "The members meeting it"),
                ("points", "The attachment points linked to it"),
            ],
        );
        let selected = &mut self.selected;
        table.rows(ui, t.nodes.len(), target, |c, i| {
            let n = &t.nodes[i];
            let h = Handle::Joint(n.id.clone());
            c.cell(|ui| row(ui, selected, &mut None, h.clone(), &n.id));
            let mut p = n.point.map(|v| v.si());
            let mut moved = false;
            for v in &mut p {
                let r = c.cell(|ui| coord(ui, v));
                hold(f, &r, &format!("move joint {}", n.id));
                moved |= r.changed();
            }
            if moved {
                let _ = f.edit(&format!("move joint {}", n.id), |doc, t| {
                    edit::symmetry::move_to(doc, t, &h, p)
                });
            }
            let worked_out = worked.get(n.id.as_str()).copied().flatten();
            if let Some(kind) = c.cell(|ui| kind_cell(ui, &n.id, n.kind, worked_out)) {
                change = Some((n.id.clone(), kind));
            }
            c.cell(|ui| {
                crate::style::num_label(
                    ui,
                    meeting.get(n.id.as_str()).copied().unwrap_or(0).to_string(),
                )
            });
            c.cell(|ui| {
                ui.label(
                    linked
                        .get(n.id.as_str())
                        .map_or(String::new(), |l| l.join(", ")),
                )
            });
        });
        if let Some((id, kind)) = change {
            self.set_joint_kind(&id, kind);
        }
        if t.nodes.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No joint yet: Body › Add a joint, then Body › Add a member between two \
                     joints selected.",
                )
                .weak(),
            );
        }
    }

    /// Every joint at the lowest level pinned (one undoable edit); whether
    /// there was a joint.
    pub fn support_feet(&mut self) -> bool {
        let Some(f) = &mut self.file else {
            return false;
        };
        let lowest = f
            .structure()
            .nodes
            .iter()
            .map(|n| n.point[2].si())
            .fold(f64::INFINITY, f64::min);
        if !lowest.is_finite() {
            return false;
        }
        f.edit("support the feet", |doc, t| {
            for n in t
                .nodes
                .iter()
                .filter(|n| (n.point[2].si() - lowest).abs() < 1e-6)
            {
                edit::set_support(doc, &n.id, Some("pinned"));
            }
        });
        true
    }

    fn supports_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        // Above the table (a tower has many joints).
        if !t.nodes.is_empty()
            && ui
                .button("Support the feet (pinned)")
                .on_hover_text("Every joint at the lowest level pinned")
                .clicked()
        {
            self.support_feet();
        }
        let Some(f) = &mut self.file else {
            return;
        };
        egui::Grid::new("supports").striped(true).show(ui, |ui| {
            for h in ["joint", "z [m]", "support"] {
                crate::style::header(ui, h, "");
            }
            ui.end_row();
            for n in &t.nodes {
                row(
                    ui,
                    &mut self.selected,
                    &mut self.scroll_to,
                    Handle::Joint(n.id.clone()),
                    &n.id,
                );
                crate::style::num_label(ui, format!("{:.3}", n.point[2].si()));
                let support = n.support.as_ref().map_or("—".to_owned(), |s| {
                    s.as_str().map_or(s.to_string(), str::to_owned)
                });
                let mut chosen = support.clone();
                egui::ComboBox::from_id_salt(("support", &n.id))
                    .selected_text(&chosen)
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        for s in ["—", "pinned", "fixed"] {
                            ui.selectable_value(&mut chosen, s.to_owned(), s);
                        }
                    });
                if chosen != support {
                    f.edit(&format!("support of {}", n.id), |doc, _| {
                        edit::set_support(doc, &n.id, (chosen != "—").then_some(chosen.as_str()))
                    });
                }
                ui.end_row();
            }
        });
    }

    fn design_sheet(&mut self, ui: &mut egui::Ui, t: &StructureType) {
        let Some(f) = &mut self.file else {
            return;
        };
        // The section library's first (looked up first), then the file's.
        let sections = self.section_editor.choices(
            (f.revision(), self.libs_stamp),
            &self.loads.sections,
            f.doc(),
        );
        // The analysis settings ([analysis]) that go with the members.
        let analysis = t.analysis.clone().unwrap_or_default();
        // Wrapped: with the tension-only switch the row is wider than a
        // narrow panel, and the capacities choice would fall off its edge.
        ui.horizontal_wrapped(|ui| {
            ui.strong("Analysis")
                .on_hover_text("The finite-element check's settings ([analysis] of the file)");
            let mut stabilise = analysis
                .get("stabilise")
                .and_then(toml::Value::as_bool)
                .unwrap_or(true);
            if ui
                .checkbox(&mut stabilise, "stabilise joints")
                .on_hover_text(
                    "Hold the joint directions no member stiffens (a joint of members in one \
                     plane, across it; a frame free to spin) when the model would otherwise be \
                     a mechanism; the results list them",
                )
                .changed()
                && let Err(e) = f.edit("stabilise joints", |doc, _| {
                    edit::set_analysis_field(doc, "stabilise", if stabilise { "" } else { "false" })
                })
            {
                self.message = Some((e, true));
            }
            // What the tension-only members carry in compression (decided
            // 2026-11-15): up to their buckling load (the default) or
            // nothing.
            let mut none = analysis
                .get("tension_compression")
                .and_then(toml::Value::as_str)
                == Some("none");
            if ui
                .checkbox(&mut none, TENSION_NO_COMPRESSION)
                .on_hover_text(TENSION_NO_COMPRESSION_HELP)
                .changed()
                && let Err(e) = f.edit(TENSION_NO_COMPRESSION, |doc, _| {
                    edit::set_tension_compression(doc, none)
                })
            {
                self.message = Some((e, true));
            }
            // The optional checks (decided 2026-11-15), off when empty.
            ui.label("redundant force [%]");
            let current = field_text(analysis.get("redundant_force"));
            if let Some(typed) = text_cell(
                ui,
                &mut self.buffers,
                "analysis/redundant_force".into(),
                &current,
                "off",
                REDUNDANT_FORCE_HELP,
            ) && let Err(e) = f.edit("redundant force", |doc, _| {
                edit::set_redundant_force(doc, &typed)
            }) {
                self.message = Some((e, true));
            }
            ui.label("climbing load");
            let current = field_text(analysis.get("climbing_load"));
            if let Some(typed) = text_cell(
                ui,
                &mut self.buffers,
                "analysis/climbing_load".into(),
                &current,
                "off",
                CLIMBING_LOAD_HELP,
            ) && let Err(e) = f.edit("climbing load", |doc, _| {
                edit::set_climbing_load(doc, &typed)
            }) {
                self.message = Some((e, true));
            }
            ui.label("dead-load factor");
            let current = field_text(analysis.get("dead_load_factor"));
            if let Some(typed) = text_cell(
                ui,
                &mut self.buffers,
                "analysis/dead_load_factor".into(),
                &current,
                "1",
                "Factor on the members' self-weight for bolts, plates and the like (typically \
                 1.1–1.4; empty: 1); a member's own (DLF) replaces it",
            ) && let Err(e) = f.edit("dead-load factor", |doc, _| {
                edit::set_analysis_field(doc, "dead_load_factor", &typed)
            }) {
                self.message = Some((e, true));
            }
            // The member capacity method (2026-10-27): ASCE 10-97 by
            // default, the simple check as an option.
            ui.label("capacities");
            let current = analysis
                .get("capacity")
                .and_then(toml::Value::as_str)
                .unwrap_or("asce10-97")
                .to_owned();
            let mut chosen = current.clone();
            // The installed plugins' member-check methods (2026-11-11):
            // looked up once per folder and session (each plugin is
            // loaded to ask it).
            let folder = f
                .path()
                .and_then(std::path::Path::parent)
                .map(std::path::Path::to_path_buf);
            let id = egui::Id::new(("member-check-methods", &folder));
            let listed: Option<std::sync::Arc<Vec<(String, String, String)>>> =
                ui.data(|d| d.get_temp(id));
            let plugins = listed.unwrap_or_else(|| {
                let found = std::sync::Arc::new(ohl_structure_link::plugin_check::methods(
                    &ohl_structure_link::plugin_check::roots(folder.as_deref()),
                ));
                ui.data_mut(|d| d.insert_temp(id, std::sync::Arc::clone(&found)));
                found
            });
            let name_of = |p: &str, m: &str| format!("plugin:{p}/{m}");
            if current.starts_with("plugin:")
                && !plugins.iter().any(|(p, m, _)| name_of(p, m) == current)
            {
                crate::app::error_label(
                    ui,
                    "this plugin's method is not installed here: a run is refused (no other \
                     method is used in its place)",
                );
            }
            egui::ComboBox::from_id_salt("analysis-capacity")
                .selected_text(&chosen)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, "asce10-97".to_owned(), "asce10-97")
                        .on_hover_text(
                            "ASCE 10-97 (the default): effective slenderness, local buckling, \
                             column curve, bolts and net section from the members' design \
                             data; missing data assumed on the safe side, said per member. \
                             The plugin asce10 bundled with OpenOHL (moved out of the core \
                             on 2026-11-18, the same results); it takes no parameters",
                        );
                    ui.selectable_value(&mut chosen, "sia263-2013".to_owned(), "sia263-2013")
                        .on_hover_text(
                            "SIA 263:2013: buckling curves, section classes, angles bolted by \
                             one leg with their eccentricity, bolts by Table 16; design values \
                             with γM1 1.05 and γM2 1.25 (set the load cases' strength factor to \
                             1); missing data assumed on the safe side, said per member. \
                             The plugin sia263 bundled with OpenOHL (moved out of the core \
                             on 2026-11-18, the same results); its factors from \
                             Plugins/sia263.toml beside the structure when there is one",
                        );
                    ui.selectable_value(&mut chosen, "simple".to_owned(), "simple")
                        .on_hover_text(
                            "Simple check (Euler buckling, gross yield): not a design code; \
                             unsafe compared with design codes",
                        );
                    // A bundled plugin's methods are offered by their old
                    // names above (sia263-2013).
                    for (p, m, what) in plugins
                        .iter()
                        .filter(|(p, _, _)| !ohl_structure_link::plugin_check::is_bundled(p))
                    {
                        let name = name_of(p, m);
                        ui.selectable_value(&mut chosen, name.clone(), &name)
                            .on_hover_text(format!(
                                "{what}\n\nA method of the plugin {p} (Plugins/ beside the \
                                 structure, or the user's plugins): it receives every checked \
                                 member with its forces in each case and gives the usage. Not \
                                 checked by OpenOHL; a member it returns nothing for is shown \
                                 as NOT CHECKED, NOT ON THE SAFE SIDE (an overload there would \
                                 not be found). The plates', covers', \
                                 welds' and bolt groups' checks and the bolt tools' minimum \
                                 distances are the plugin's too where it gives them; where \
                                 it does not, they are shown as not checked by it — never \
                                 by another code."
                            ));
                    }
                });
            if chosen != current
                && let Err(e) = f.edit("capacity method", |doc, _| {
                    let typed = if chosen == "asce10-97" {
                        String::new()
                    } else {
                        // Version 8: an older program says the file is
                        // newer instead of refusing the key.
                        // A plugin's method: version 12.
                        let needs = if chosen.starts_with("plugin:") { 12 } else { 8 };
                        if doc
                            .get("version")
                            .and_then(toml_edit::Item::as_integer)
                            .is_some_and(|v| v < needs)
                        {
                            doc["version"] = toml_edit::value(needs);
                        }
                        format!("\"{chosen}\"")
                    };
                    edit::set_analysis_field(doc, "capacity", &typed)
                })
            {
                self.message = Some((e, true));
            }
        });
        // A row of its own (the Analysis row above keeps its width).
        ui.horizontal_wrapped(|ui| {
            // The default minimum bolt distances where no code gives any
            // (decided 2026-11-18, third round): editable, said as assumed.
            ui.label("default bolt minimums [d]")
                .on_hover_text(DEFAULT_BOLT_MINIMUMS_HELP);
            let given = t.default_bolt_minimums;
            for (key, label, start, value) in [
                (
                    "end",
                    "end",
                    ohl_structures::bolts::DefaultBoltMinimums::END,
                    given.map(|d| d.end),
                ),
                (
                    "edge",
                    "edge",
                    ohl_structures::bolts::DefaultBoltMinimums::EDGE,
                    given.map(|d| d.edge),
                ),
                (
                    "spacing",
                    "spacing",
                    ohl_structures::bolts::DefaultBoltMinimums::SPACING,
                    given.map(|d| d.spacing),
                ),
            ] {
                ui.label(label);
                // Shown only when the file gives a value other than the
                // starting one (the placeholder shows that).
                let current = value
                    .filter(|v| (v - start).abs() > 1e-12)
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                if let Some(typed) = text_cell(
                    ui,
                    &mut self.buffers,
                    format!("default_bolt_minimums/{key}"),
                    &current,
                    &start.to_string(),
                    DEFAULT_BOLT_MINIMUMS_HELP,
                ) && let Err(e) = f.edit(&format!("default bolt minimum {key}"), |doc, _| {
                    edit::set_default_bolt_minimum(doc, key, &typed)
                }) {
                    self.message = Some((e, true));
                }
            }
        });
        crate::cut_lengths::row(ui, f, t, &mut self.cut_lengths, &mut self.message);
        let mut insert: Option<String> = None;
        egui::Grid::new("design").striped(true).show(ui, |ui| {
            for (h, tip) in [
                ("member", ""),
                (
                    "cross-section",
                    "A cross-section of the cross-section library, or a [[section]] of the file; none: a stick",
                ),
                (
                    "kind",
                    "truss (axial only), frame (bending too), cable (tension only, a guy) or \
                     tension (a truss in tension only: in compression up to its own buckling \
                     load, bowed beyond it; slack without a second moment — or slack once \
                     shortened when Analysis › tension-only: no compression is ticked)",
                ),
                ("k", crate::inspector::K_HOVER),
            ]
            .into_iter()
            .chain(MEMBER_FIELDS.iter().map(|(_, h, tip, _)| (*h, *tip)))
            {
                crate::style::header(ui, h, tip);
            }
            ui.end_row();
            for m in &t.members {
                let r = row(
                    ui,
                    &mut self.selected,
                    &mut self.scroll_to,
                    Handle::Member(m.id.clone()),
                    &m.id,
                );
                // A point cannot be put on a member: a joint is inserted
                // on it (the member split there, continuous), then linked.
                r.on_hover_text("Right-click: insert a joint on it")
                    .context_menu(|ui| {
                        ui.label("Insert a joint on this member (an attach joint)");
                        ui.horizontal(|ui| {
                            ui.label("at");
                            ui.add(
                                egui::DragValue::new(&mut self.insert_at)
                                    .range(0.001..=0.999)
                                    .speed(0.01)
                                    .max_decimals(3),
                            )
                            .on_hover_text("Fraction of its length from its first joint");
                        });
                        if ui
                            .button("Insert a joint")
                            .on_hover_text(
                                "The member is split there into two pieces of the same fields \
                                 (continuous: a rigid connection). The joint holds nothing by \
                                 itself: the pieces buckle as the member did, each axis between \
                                 the points that hold it. Link a point to the joint with the \
                                 Link tool",
                            )
                            .clicked()
                        {
                            insert = Some(m.id.clone());
                            ui.close();
                        }
                    });
                let (chosen, _) = section_picker::pick(
                    ui,
                    ("section", &m.id),
                    (
                        m.section.as_deref().unwrap_or(""),
                        m.section.as_deref().unwrap_or("—"),
                    ),
                    Some(110.0),
                    Some("— (a stick)"),
                    &sections,
                );
                if let Some(s) = chosen {
                    f.edit(&format!("cross-section of {}", m.id), |doc, _| {
                        edit::set_member_section(doc, &m.id, (!s.is_empty()).then_some(s.as_str()))
                    });
                }
                let kind = m.kind.clone().unwrap_or_else(|| "truss".into());
                let mut new_kind = kind.clone();
                egui::ComboBox::from_id_salt(("kind", &m.id))
                    .selected_text(&new_kind)
                    .width(70.0)
                    .show_ui(ui, |ui| {
                        for (k, what) in edit::MEMBER_KINDS {
                            ui.selectable_value(&mut new_kind, k.to_owned(), k)
                                .on_hover_text(what);
                        }
                    });
                if new_kind != kind {
                    f.edit(&format!("kind of {}", m.id), |doc, _| {
                        edit::set_member_kind(doc, &m.id, &new_kind)
                    });
                }
                ui.horizontal(|ui| {
                    let mut on = m.k.is_some();
                    let mut k = m.k.unwrap_or(1.0);
                    let a = ui.checkbox(&mut on, "");
                    let b = ui
                        .add_enabled_ui(on, |ui| {
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut k)
                                    .range(0.1..=5.0)
                                    .speed(0.01)
                                    .max_decimals(3),
                            )
                        })
                        .inner;
                    hold(f, &b, "k");
                    if a.changed() || b.changed() {
                        f.edit(&format!("k of {}", m.id), |doc, _| {
                            edit::set_member_k(doc, &m.id, on.then_some(k))
                        });
                    }
                });
                for (field, _, tip, hint) in MEMBER_FIELDS {
                    let current = field_text(member_field(m, field));
                    if let Some(typed) = text_cell(
                        ui,
                        &mut self.buffers,
                        format!("member/{}/{field}", m.id),
                        &current,
                        hint,
                        tip,
                    ) && let Err(e) = f.edit(&format!("{field} of {}", m.id), |doc, _| {
                        edit::set_item_field(doc, "member", &m.id, field, &typed)
                    }) {
                        self.message = Some((e, true));
                    }
                }
                ui.end_row();
            }
        });
        if let Some(m) = insert {
            self.insert_joint(&m);
        }
        if t.members.is_empty() {
            ui.label(egui::RichText::new("No member yet: build the body first (Body).").weak());
        } else if sections.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No cross-section yet: type them in the cross-section library (Cross-sections & materials › \
                     Cross-section library), or add [[section]] tables and their materials (Cross-sections, \
                     Materials).",
                )
                .weak(),
            );
        }
    }

    /// The `[[section]]` or `[[material]]` tables: their fields typed as
    /// text (values with their units), added, removed.
    fn items_sheet(&mut self, ui: &mut egui::Ui, key: &str) {
        let Some(f) = &mut self.file else {
            return;
        };
        let ids = edit::item_ids(f.doc(), key);
        let mut drop: Option<String> = None;
        for id in &ids {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("{key} {id}"));
                    if ui
                        .small_button("🗑")
                        .on_hover_text(format!("Delete {key} {id}"))
                        .clicked()
                    {
                        drop = Some(id.clone());
                    }
                });
                let mut fields = edit::item_fields(f.doc(), key, id);
                fields.push((String::new(), String::new()));
                egui::Grid::new((key, id.as_str())).show(ui, |ui| {
                    for (k, (field, value)) in fields.into_iter().enumerate() {
                        let new = field.is_empty();
                        let fkey = format!("{key}/{id}/{k}/field");
                        let vkey = format!("{key}/{id}/{k}/value");
                        let fb = self
                            .buffers
                            .entry(fkey.clone())
                            .or_insert_with(|| field.clone());
                        let fr = ui.add_enabled(
                            new,
                            egui::TextEdit::singleline(fb)
                                .desired_width(110.0)
                                .hint_text("new field"),
                        );
                        let vb = self
                            .buffers
                            .entry(vkey.clone())
                            .or_insert_with(|| value.clone());
                        let vr = ui.add(
                            egui::TextEdit::singleline(vb)
                                .desired_width(160.0)
                                .hint_text("value"),
                        );
                        // Written when the value is left (Enter, Tab or a click
                        // elsewhere): one undo step per field.
                        if vr.lost_focus() || (new && fr.lost_focus()) {
                            let name = self.buffers.get(&fkey).cloned().unwrap_or_default();
                            let typed = self.buffers.get(&vkey).cloned().unwrap_or_default();
                            if (!name.trim().is_empty() && typed != value)
                                || (new && !typed.trim().is_empty())
                            {
                                match f.edit(&format!("{key} {id}: {name}"), |doc, _| {
                                    edit::set_item_field(doc, key, id, &name, &typed)
                                }) {
                                    Ok(()) => {}
                                    Err(e) => self.message = Some((e, true)),
                                }
                                self.buffers
                                    .retain(|k, _| !k.starts_with(&format!("{key}/{id}/")));
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        }
        if let Some(id) = drop {
            f.edit(&format!("delete {key} {id}"), |doc, _| {
                edit::remove_item(doc, key, "id", &id)
            });
            self.buffers.clear();
        }
        let label = format!(
            "+ {}",
            if key == "section" {
                "Cross-section"
            } else {
                "Material"
            }
        );
        if ui.button(label).clicked() {
            let id = if key == "section" {
                // Its material: the first there is; none: steel added
                // with it (a section without one cannot be analysed).
                let material = edit::item_ids(f.doc(), "material").into_iter().next();
                let add_steel = material.is_none();
                let m = material.unwrap_or_else(|| "steel".to_owned());
                let fields = vec![
                    ("material", m.as_str()),
                    ("area", "1000 mm2"),
                    ("i_min", "40 cm4"),
                ];
                f.edit("add section", |doc, _| {
                    if add_steel {
                        edit::add_item(doc, "material", "steel", &STEEL);
                    }
                    edit::add_item(doc, key, "S1", &fields)
                })
            } else {
                f.edit("add material", |doc, _| {
                    edit::add_item(doc, key, "steel", &STEEL)
                })
            };
            self.message = Some((format!("added {key} {id}: type its values"), false));
            self.buffers.clear();
        }
        if let Some(e) = f.error() {
            error_label(ui, e);
        }
    }
}
