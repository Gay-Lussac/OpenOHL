// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Routes** and **Branches** pages (2026-12-24, admin messages 5):
//!
//! - the routes the user may see, with their admins, owner group, built
//!   and protected, last change, tags, results out of date and open
//!   branches; a route's history, page by page; ticked routes exported as
//!   one project file; a route's settings changed through "what changes";
//! - the branches over routes: maker, state, approvals waiting, overlaps,
//!   last change; what one changes (the words of
//!   [`ohl_session::branch_page::BranchPage::parts`], as OHL-Design draws
//!   them), its members and rights, its audit, its overlay on the map.
//!
//! A country has thousands of routes: the rows shown (searched, sorted)
//! are worked out once per answer, search and order ([`Shown`]), and only
//! those in view are drawn ([`ohl_ui::rows::Table`]).

use std::collections::BTreeSet;
use std::time::Duration;

use eframe::egui;
use ohl_server::admin::{BranchRow, LastChange, RouteRow};
use ohl_session::branch_page::Part;
use ohl_session::rights::{RightsCommand, Scope, Subject};
use ohl_ui::rows::Table;
use ohl_ui::tool_window as tw;

use crate::app::{App, Page, Window};
use crate::pages::LIST_HEIGHT;

/// Revisions on one page of a route's history.
pub const HISTORY_ROWS: usize = 100;

/// The rows a long table shows: worked out again only when the answer
/// (its number), the search or the order changed.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    key: Option<(u64, String, usize, bool, bool)>,
    /// The rows' places in the answer, in the order shown.
    pub rows: Vec<usize>,
    /// The column sorted by, downwards.
    pub sort: (usize, bool),
}

impl Shown {
    /// The rows of answer `number` holding `search`, in order: `text` a
    /// row's words searched (none: the row is not listed), `order` its
    /// words sorted by for a column.
    fn update(
        &mut self,
        number: u64,
        search: &str,
        closed: bool,
        n: usize,
        text: impl Fn(usize) -> Option<String>,
        order: impl Fn(usize, usize) -> String,
    ) {
        let (column, down) = self.sort;
        let key = Some((number, search.to_owned(), column, down, closed));
        if self.key == key {
            return;
        }
        self.key = key;
        let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
        let mut rows: Vec<(String, usize)> = (0..n)
            .filter(|i| {
                text(*i).is_some_and(|t| {
                    let t = t.to_lowercase();
                    words.iter().all(|w| t.contains(w.as_str()))
                })
            })
            .map(|i| (order(i, column), i))
            .collect();
        // (Rows alike keep the server's order.)
        rows.sort_by(|a, b| if down { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
        self.rows = rows.into_iter().map(|r| r.1).collect();
    }

    /// The header: a click sorts by the column, another the other way.
    fn header(&mut self, table: &mut Table, ui: &mut egui::Ui, columns: &[(&str, &str)]) {
        let sort = &mut self.sort;
        table.header_cells(ui, |cells| {
            for (k, (title, tip)) in columns.iter().enumerate() {
                cells.cell(|ui| {
                    if title.is_empty() {
                        return;
                    }
                    let arrow = match *sort {
                        (c, true) if c == k => " ⬇",
                        (c, false) if c == k => " ⬆",
                        _ => "",
                    };
                    let r = ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(format!("{title}{arrow}")).strong(),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_text(format!("{tip} (click: sort)"));
                    if r.clicked() {
                        *sort = if sort.0 == k {
                            (k, !sort.1)
                        } else {
                            (k, false)
                        };
                    }
                });
            }
        });
    }
}

/// A branch's page in words, part by part.
type PageParts = Vec<(Part, Vec<ohl_session::branch_page::PageLine>)>;

/// What the two pages keep between frames.
#[derive(Debug, Clone, Default)]
pub struct RoutesState {
    /// The Routes page's search.
    pub route_search: String,
    /// Its rows.
    pub routes: Shown,
    /// The route picked (its model, its id).
    pub route: Option<(String, String)>,
    /// The routes ticked for an export.
    pub ticked: BTreeSet<(String, String)>,
    /// The export's reach around them given by hand, m.
    pub reach: Option<f64>,
    /// The Branches page's search.
    pub branch_search: String,
    /// Its rows.
    pub branches: Shown,
    /// Merged and dropped branches listed too.
    pub closed: bool,
    /// The branch picked (its model, its name).
    pub branch: Option<(String, String)>,
    /// Its members shown (else what it changes).
    pub members: bool,
    /// The checks compared too.
    pub checks: bool,
    /// The parts of its page in words: kept with the page they are of.
    parts: Option<(u64, PageParts)>,
    /// A right to give on it: to a group, to whom, the role, the route.
    pub give_group: bool,
    /// See `give_group`.
    pub give_to: String,
    /// See `give_group`.
    pub give_role: String,
    /// See `give_group`.
    pub give_route: String,
}

/// A time as the tables show it (to the minute).
fn when(t: &str) -> String {
    t.chars().take(16).collect::<String>().replace('T', " ")
}

fn last(l: Option<&LastChange>) -> (String, String, String) {
    l.map_or_else(Default::default, |l| {
        (when(&l.time), l.user.clone(), l.what.clone())
    })
}

/// A route's guard in words.
fn guard(r: &RouteRow) -> &'static str {
    match (r.built, r.protected) {
        (true, true) => "built, protected",
        (true, false) => "built",
        (false, true) => "protected",
        (false, false) => "",
    }
}

/// Text `t` in a cell, whole on hover.
fn cut(ui: &mut egui::Ui, t: &str, n: usize) {
    if t.chars().count() > n {
        let short: String = t.chars().take(n).collect();
        ui.label(format!("{short}…")).on_hover_text(t);
    } else {
        ui.label(t);
    }
}

impl App {
    /// Asks for the lists the two pages show.
    fn routes_due(&mut self) {
        // Branches the server is still reading: asked again soon.
        let more = self.conn.as_ref().is_some_and(|c| c.data.branches_more());
        if more
            && self.due("branches-more", Duration::from_secs(1))
            && let Some(c) = &mut self.conn
        {
            c.ask_branches();
        }
        if self.due("routes", Duration::from_secs(30))
            && let Some(c) = &mut self.conn
        {
            c.ask_routes();
            c.ask_branches();
        }
    }

    /// The Routes page.
    pub(crate) fn routes_page(&mut self, ui: &mut egui::Ui) {
        self.routes_due();
        self.rights_needed();
        Self::page_intro(
            ui,
            Page::Routes,
            "The network's routes you may see: who answers for each, whether it is built or \
             protected, its last change, its tags and what works on it.",
            "Click a route for its history and settings; tick routes to export them as one \
             project file. Every change shows what it changes first, is decided by the server \
             and is in the audit.",
        );
        let mut open = None;
        let mut to_map = None;
        let mut rights_on = None;
        let mut to_branch = None;
        let st = &mut self.pages.routes;
        let Some(c) = &mut self.conn else { return };
        let Some(view) = c.data.routes.clone() else {
            ui.spinner();
            return;
        };
        let models: BTreeSet<&str> = view.rows.iter().map(|r| r.model.as_str()).collect();
        let several = models.len() > 1;
        ui.horizontal(|ui| {
            tw::label(
                ui,
                "Search",
                "Words in the route's id, name, admins, owner group, tags, branches or last \
                 change; also built, protected, out of date",
            );
            ui.add(egui::TextEdit::singleline(&mut st.route_search).desired_width(260.0));
            if !st.route_search.is_empty() && ui.small_button("Clear").clicked() {
                st.route_search.clear();
            }
            ui.weak(format!(
                "{} of {} route(s)",
                st.routes.rows.len(),
                view.rows.len()
            ));
        });
        let row_text = |r: &RouteRow| {
            format!(
                "{} {} {} {} {} {} {} {} {} {}",
                r.model,
                r.route,
                r.name,
                r.admins.as_deref().unwrap_or_default().join(" "),
                r.owner_group.as_deref().unwrap_or_default(),
                guard(r),
                r.tags.join(" "),
                r.branches.join(" "),
                r.changed
                    .as_ref()
                    .map_or(String::new(), |c| format!("{} {}", c.user, c.what)),
                if r.stale.is_some() { "out of date" } else { "" },
            )
        };
        // By the route's id until a header is clicked, its arrow shown.
        if st.routes.sort.0 == 0 {
            st.routes.sort = (1, false);
        }
        st.routes.update(
            c.data.routes_number,
            &st.route_search,
            false,
            view.rows.len(),
            |i| Some(row_text(&view.rows[i])),
            |i, column| {
                let r = &view.rows[i];
                match column {
                    2 => r.name.to_lowercase(),
                    3 => r.admins.as_deref().unwrap_or_default().join(", "),
                    4 => r.owner_group.clone().unwrap_or_default(),
                    5 => guard(r).to_owned(),
                    6 => last(r.changed.as_ref()).0,
                    7 => last(r.changed.as_ref()).1,
                    8 => r.tags.join(", "),
                    9 => r.stale.clone().unwrap_or_default(),
                    10 => format!("{:06}", r.branches.len()),
                    11 => format!("{:09}", r.structures),
                    _ => format!("{} {}", r.model, r.route),
                }
            },
        );
        egui::ScrollArea::both()
            .id_salt("routes")
            .max_height(LIST_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut table = Table::new(ui, "routes", 12).resizable(ui, "ohl-server.routes");
                st.routes.header(
                    &mut table,
                    ui,
                    &[
                        ("", ""),
                        ("Route", "Its id (with its model when there are several)"),
                        ("Name", "Its name"),
                        (
                            "Route admin",
                            "Who manages rights on the whole route (the network admins aside); \
                             told where you manage them too",
                        ),
                        ("Owner group", "The group that answers for it"),
                        (
                            "Guard",
                            "Built or protected: changed on main only by its route admin, or \
                             through an approved branch",
                        ),
                        ("Last change", "Its last recorded change (UTC)"),
                        ("By", "Who made it"),
                        ("Tags", "Its named states"),
                        ("Out of date", "Its results are out of date: why"),
                        ("Branches", "Open branches covering it"),
                        ("Structures", "Structures on it"),
                    ],
                );
                let picked = st.route.clone();
                let rows = &st.routes.rows;
                let (ticked, route) = (&mut st.ticked, &mut st.route);
                table.rows(ui, rows.len(), None, |cells, i| {
                    let r = &view.rows[rows[i]];
                    let key = (r.model.clone(), r.route.clone());
                    cells.cell(|ui| {
                        let mut on = ticked.contains(&key);
                        if ui
                            .add_enabled(r.may_export, egui::Checkbox::without_text(&mut on))
                            .on_hover_text("Export it")
                            .on_disabled_hover_text("Export and edit on the whole route are needed")
                            .changed()
                        {
                            if on {
                                ticked.insert(key.clone());
                            } else {
                                ticked.remove(&key);
                            }
                        }
                    });
                    cells.cell(|ui| {
                        let words = if several {
                            format!("{} {}", r.model, r.route)
                        } else {
                            r.route.clone()
                        };
                        if ui
                            .selectable_label(picked.as_ref() == Some(&key), words)
                            .clicked()
                        {
                            *route = (picked.as_ref() != Some(&key)).then_some(key);
                        }
                    });
                    cells.cell(|ui| cut(ui, &r.name, 40));
                    cells.cell(|ui| match &r.admins {
                        Some(a) if a.is_empty() => {
                            ui.weak("none")
                                .on_hover_text("The network admins answer for it");
                        }
                        Some(a) => cut(ui, &a.join(", "), 30),
                        None => {
                            ui.weak("–")
                                .on_hover_text("Told to who manages rights on the route");
                        }
                    });
                    cells.cell(|ui| ui.label(r.owner_group.as_deref().unwrap_or("")));
                    cells.cell(|ui| ui.label(guard(r)));
                    let (time, by, what) = last(r.changed.as_ref());
                    cells.cell(|ui| ui.label(time).on_hover_text(what));
                    cells.cell(|ui| ui.label(by));
                    cells.cell(|ui| cut(ui, &r.tags.join(", "), 24));
                    cells.cell(|ui| {
                        if let Some(why) = &r.stale {
                            ohl_ui::messages::error_label(ui, egui::RichText::new("out of date"))
                                .on_hover_text(why);
                        }
                    });
                    cells.cell(|ui| cut(ui, &r.branches.join(", "), 24));
                    cells.cell(|ui| ui.label(r.structures.to_string()));
                });
            });
        for m in &view.unrecorded {
            ui.weak(format!(
                "{}has changes on main that no route's history records yet: they are recorded at \
                 the next commit, merge or export.",
                if several {
                    format!("Model {m} ")
                } else {
                    "The network ".to_owned()
                }
            ));
        }

        // The export of the routes ticked.
        let rows_of = |k: &(String, String)| {
            view.rows
                .iter()
                .any(|r| r.may_export && r.model == k.0 && r.route == k.1)
        };
        st.ticked.retain(rows_of);
        let of: BTreeSet<String> = st.ticked.iter().map(|k| k.0.clone()).collect();
        let busy = c.data.download.is_some() || c.data.upload.is_some();
        ui.horizontal(|ui| {
            let ok = !st.ticked.is_empty() && of.len() == 1 && !busy;
            if ui
                .add_enabled(
                    ok,
                    egui::Button::new(format!("Export {} route(s)…", st.ticked.len())),
                )
                .on_hover_text(
                    "One project file with the ticked routes to edit and what is around them \
                     read-only (as ohl network export-routes)",
                )
                .on_disabled_hover_text(if busy {
                    "A file is being sent or fetched"
                } else if of.len() > 1 {
                    "Routes of one model at a time"
                } else {
                    "Tick the routes to export"
                })
                .clicked()
                && let Some(model) = of.first().cloned()
            {
                let routes: Vec<String> = st.ticked.iter().map(|k| k.1.clone()).collect();
                let name = match routes.as_slice() {
                    [one] => format!("{one}.ohl"),
                    _ => format!("{model}-{}-routes.ohl", routes.len()),
                };
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("OpenOHL project", &["ohl"])
                    .set_file_name(name)
                    .save_file()
                {
                    c.export_routes(&model, routes, st.reach, path);
                }
            }
            let mut by_hand = st.reach.is_some();
            if ui
                .checkbox(&mut by_hand, "reach by hand")
                .on_hover_text(
                    "How far around the routes the file takes what their checks read, m (off: \
                     the distance the field checks need)",
                )
                .changed()
            {
                st.reach = by_hand.then_some(500.0);
            }
            if let Some(m) = &mut st.reach {
                ohl_ui::style::field(
                    ui,
                    egui::DragValue::new(m)
                        .range(1.0..=10_000.0)
                        .speed(10.0)
                        .suffix(" m"),
                );
            }
            if !st.ticked.is_empty() && ui.small_button("Untick all").clicked() {
                st.ticked.clear();
            }
        });
        Self::download_ui(ui, c);

        // The route picked: its settings and its history.
        ui.separator();
        let Some(r) = st
            .route
            .as_ref()
            .and_then(|k| view.rows.iter().find(|r| r.model == k.0 && r.route == k.1))
        else {
            ui.weak("Click a route in the table for its settings and its history.");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Route {} {}", r.route, r.name));
            if ui
                .add_enabled(r.may_guard || r.may_own, egui::Button::new("Settings…"))
                .on_hover_text("Its owner group, built, protected")
                .on_disabled_hover_text("Set by the route's admin and the network admins")
                .clicked()
            {
                open = Some(Window::Route {
                    row: Box::new(r.clone()),
                    group: r.owner_group.clone().unwrap_or_default(),
                    built: r.built,
                    protected: r.protected,
                });
            }
            if ui
                .add_enabled(r.may_own, egui::Button::new("Give rights…"))
                .on_hover_text("An assignment on this route (the Assignments page)")
                .on_disabled_hover_text("Given by who manages rights on the route")
                .clicked()
            {
                rights_on = Some(Scope {
                    line: Some(r.model.clone()),
                    route: Some(r.route.clone()),
                    ..Scope::default()
                });
            }
            if ui
                .add_enabled(c.data.pins_per_route(), egui::Button::new("Library pins…"))
                .on_hover_text(
                    "The library releases it takes its wires, structure types and assemblies from",
                )
                .on_disabled_hover_text(crate::pages_pins::TOO_OLD)
                .clicked()
            {
                open = Some(Window::RoutePins {
                    line: r.model.clone(),
                    route: r.route.clone(),
                    picks: Default::default(),
                });
            }
            if ui.button("On the map").clicked() {
                to_map = Some((r.model.clone(), r.route.clone()));
            }
            for b in &r.branches {
                if ui
                    .link(b)
                    .on_hover_text("This branch on the Branches page")
                    .clicked()
                {
                    to_branch = Some((r.model.clone(), b.clone()));
                }
            }
        });
        if let Some(why) = &r.stale {
            ohl_ui::messages::error_label(
                ui,
                egui::RichText::new(format!("Its results are out of date: {why}")),
            );
        }
        c.want_history(&r.model, &r.route, r.revision.as_deref());
        match c
            .data
            .history
            .clone()
            .filter(|h| h.model == r.model && h.route == r.route)
        {
            None => {
                ui.spinner();
            }
            Some(h) => {
                let mut skip = None;
                ui.horizontal(|ui| {
                    tw::label(
                        ui,
                        "History",
                        "The route's recorded changes on main, newest first. What each changed is \
                         shown in OHL-Design (Versions › History › By route…).",
                    );
                    ui.weak(format!("{} change(s)", h.total));
                    if h.total > HISTORY_ROWS {
                        if ui
                            .add_enabled(h.skip > 0, egui::Button::new("Newer").small())
                            .clicked()
                        {
                            skip = Some(h.skip.saturating_sub(HISTORY_ROWS));
                        }
                        if ui
                            .add_enabled(
                                h.skip + h.rows.len() < h.total,
                                egui::Button::new("Older").small(),
                            )
                            .clicked()
                        {
                            skip = Some(h.skip + HISTORY_ROWS);
                        }
                        ui.weak(format!("{} to {}", h.skip + 1, h.skip + h.rows.len()));
                    }
                });
                if !h.tags.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Tags:");
                        for t in &h.tags {
                            ui.label(&t.name).on_hover_text(format!(
                                "{} by {}{}{}",
                                when(&t.made.time),
                                t.made.user,
                                if t.made.what.is_empty() { "" } else { ": " },
                                t.made.what
                            ));
                        }
                    });
                }
                egui::ScrollArea::both()
                    .id_salt("route-history")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut table =
                            Table::new(ui, "route-history", 4).resizable(ui, "ohl-server.history");
                        table.header(
                            ui,
                            &[
                                ("Time (UTC)", ""),
                                ("Who", ""),
                                ("Message", "What was said of the change"),
                                ("Tags", "Named states made on it"),
                            ],
                        );
                        table.rows(ui, h.rows.len(), None, |cells, i| {
                            let v = &h.rows[i];
                            cells.cell(|ui| {
                                ui.label(when(&v.change.time))
                                    .on_hover_text(format!("Revision {}", v.id))
                            });
                            cells.cell(|ui| ui.label(&v.change.user));
                            cells.cell(|ui| {
                                cut(
                                    ui,
                                    &format!(
                                        "{}{}",
                                        if v.merge { "merge: " } else { "" },
                                        v.change.what
                                    ),
                                    90,
                                );
                            });
                            cells.cell(|ui| {
                                ui.horizontal(|ui| {
                                    if v.main {
                                        ui.strong("main now").on_hover_text(
                                            "The route as it is recorded on main; the others \
                                             are older, or were made on a branch",
                                        );
                                    }
                                    ui.label(v.tags.join(", "));
                                })
                                .response
                            });
                        });
                    });
                if let Some(s) = skip {
                    c.ask_history(&h.model, &h.route, s);
                }
            }
        }
        if let Some((model, route)) = to_map {
            self.show_route_on_map(&model, &route);
        }
        if let Some(scope) = rights_on {
            self.pages.scope = scope;
            self.page = Page::Assignments;
        }
        if let Some(b) = to_branch {
            self.pages.routes.branch = Some(b);
            self.page = Page::Branches;
        }
        if open.is_some() {
            self.window = open;
        }
    }

    /// The route picked on the map, its middle in view.
    fn show_route_on_map(&mut self, model: &str, route: &str) {
        let at = self
            .conn
            .as_ref()
            .and_then(|c| c.data.map.as_ref())
            .and_then(|m| m.routes.iter().find(|r| r.model == model && r.id == route))
            .and_then(|r| r.lines.iter().max_by_key(|l| l.len()))
            .and_then(|l| l.get(l.len() / 2).copied());
        self.map.picked = Some(crate::map::Picked::Route {
            model: model.to_owned(),
            route: route.to_owned(),
        });
        if let Some(p) = at {
            self.map.scale = self.map.scale.max(0.02);
            self.map.centre = p;
        }
        self.page = Page::Map;
    }

    /// A route's settings (its owner group, built, protected): then "what
    /// changes".
    pub(crate) fn route_window(&mut self, ctx: &egui::Context, w: &Window) -> bool {
        let Window::Route {
            row,
            mut group,
            mut built,
            mut protected,
        } = w.clone()
        else {
            return false;
        };
        let Some(c) = &self.conn else {
            self.window = None;
            return true;
        };
        let mut groups: Vec<String> = c
            .data
            .rights
            .as_ref()
            .map(|r| r.groups.iter().map(|g| g.0.clone()).collect())
            .unwrap_or_default();
        if !group.is_empty() && !groups.contains(&group) {
            groups.push(group.clone());
        }
        let mut open = true;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut next = None;
        egui::Window::new("Route settings")
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                tw::intro(
                    ui,
                    &format!("Who answers for route {} and how it is changed.", row.route),
                    "Built and protected work alike: main changes only through its route admin or \
                     an approved branch. Nothing is saved before you have seen what changes.",
                    "route-settings",
                    || {
                        crate::help::open_section(
                            "user-guide/ohl-server",
                            "the-route-settings-window",
                        )
                    },
                );
                egui::Grid::new("route-settings")
                    .num_columns(2)
                    .show(ui, |ui| {
                        tw::label(
                            ui,
                            "Owner group",
                            "The group that answers for the route and is told when its results go \
                             out of date; it gives nobody a right by itself",
                        );
                        ui.add_enabled_ui(row.may_own, |ui| {
                            egui::ComboBox::from_id_salt("route-owner")
                                .selected_text(if group.is_empty() {
                                    "none"
                                } else {
                                    group.as_str()
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut group, String::new(), "none");
                                    for g in &groups {
                                        ui.selectable_value(&mut group, g.clone(), g);
                                    }
                                });
                        });
                        ui.end_row();
                        tw::label(
                            ui,
                            "Built",
                            "The route stands: its model is the as-built one",
                        );
                        ui.add_enabled(row.may_guard, egui::Checkbox::without_text(&mut built));
                        ui.end_row();
                        tw::label(
                            ui,
                            "Protected",
                            "Changed on main only through an approved branch or by its route admin",
                        );
                        ui.add_enabled(row.may_guard, egui::Checkbox::without_text(&mut protected));
                        ui.end_row();
                    });
                let was = row.owner_group.clone().unwrap_or_default();
                let changed = group != was || built != row.built || protected != row.protected;
                match tw::buttons(
                    ui,
                    "What changes…",
                    changed,
                    Some("Nothing is changed yet"),
                    tw::Keys::Escape,
                ) {
                    // (Only what was changed is sent: a setting the user
                    // may not make is never part of it.)
                    Some(tw::Pressed::Action) => {
                        next = Some(Window::Change(RightsCommand::SetRoute {
                            route: row.route.clone(),
                            owner_group: (group != was).then(|| group.clone()),
                            built: (built != row.built).then_some(built),
                            protected: (protected != row.protected).then_some(protected),
                        }));
                    }
                    Some(tw::Pressed::Cancel) => close = true,
                    None => {}
                }
            });
        self.window = if next.is_some() {
            next
        } else if close || !open {
            None
        } else {
            Some(Window::Route {
                row,
                group,
                built,
                protected,
            })
        };
        true
    }

    /// The Branches page.
    pub(crate) fn branches_page(&mut self, ui: &mut egui::Ui) {
        self.routes_due();
        self.rights_needed();
        Self::page_intro(
            ui,
            Page::Branches,
            "The branches over routes you may see: who made each, which routes it covers, what \
             waits for an approval and which others touch the same objects.",
            "Click a branch for what it changes, its members and rights. Branches come from \
             work brought back to the network. They are submitted, approved and merged in \
             OHL-Design: Versions › Revisions, tags and reviews, the Routes page. Branches over \
             a working set (offline work brought back as a bundle) are not listed here: they \
             have no members and rights of their own, and OHL-Design lists and merges them.",
        );
        let st = &mut self.pages.routes;
        let Some(c) = &mut self.conn else { return };
        let Some(view) = c.data.branches.clone() else {
            ui.spinner();
            return;
        };
        let several = view
            .rows
            .iter()
            .any(|b| view.rows.first().is_some_and(|f| f.model != b.model));
        ui.horizontal(|ui| {
            tw::label(
                ui,
                "Search",
                "Words in the branch's name, description, maker, state, routes or last change; \
                 also waiting",
            );
            ui.add(egui::TextEdit::singleline(&mut st.branch_search).desired_width(260.0));
            if !st.branch_search.is_empty() && ui.small_button("Clear").clicked() {
                st.branch_search.clear();
            }
            ui.checkbox(&mut st.closed, "merged and dropped too");
            ui.weak(format!(
                "{} of {} branch(es){}",
                st.branches.rows.len(),
                view.total,
                if view.rows.len() < view.total {
                    format!(" (the last {} changed are listed)", view.rows.len())
                } else {
                    String::new()
                }
            ));
        });
        let routes_of = |b: &BranchRow| {
            b.branch
                .routes
                .iter()
                .map(|r| r.route.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let closed = st.closed;
        // The server's order (the last changed first) until a header is
        // clicked: column 0 is no column.
        st.branches.update(
            c.data.branches_number,
            &st.branch_search,
            closed,
            view.rows.len(),
            |i| {
                let b = &view.rows[i];
                (closed || matches!(b.branch.state.as_str(), "open" | "stage")).then(|| {
                    format!(
                        "{} {} {} {} {} {} {} {} {}",
                        b.model,
                        b.branch.name,
                        b.branch.description,
                        b.branch.maker,
                        b.branch.state,
                        routes_of(b),
                        b.reached.join(" "),
                        b.last
                            .as_ref()
                            .map_or(String::new(), |l| format!("{} {}", l.user, l.what)),
                        if b.branch.waiting.is_empty() {
                            ""
                        } else if b.branch.rejected.is_empty() {
                            "waiting"
                        } else {
                            "waiting rejected"
                        }
                    )
                })
            },
            |i, column| {
                let b = &view.rows[i];
                match column {
                    1 => b.branch.name.to_lowercase(),
                    2 => b.branch.maker.clone(),
                    3 => b.branch.state.clone(),
                    4 => routes_of(b),
                    5 => b.branch.waiting.join(", "),
                    6 => format!("{:09}", b.objects.unwrap_or(0)),
                    7 => b.overlaps.join(", "),
                    8 => last(b.last.as_ref()).0,
                    9 => last(b.last.as_ref()).1,
                    _ => String::new(),
                }
            },
        );
        egui::ScrollArea::both()
            .id_salt("branches")
            .max_height(LIST_HEIGHT * 0.8)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let mut table = Table::new(ui, "branches", 10).resizable(ui, "ohl-server.branches");
                st.branches.header(
                    &mut table,
                    ui,
                    &[
                        ("", ""),
                        ("Branch", "Its name (with its model when there are several)"),
                        ("Maker", "Who made it"),
                        ("State", "Open, a stage, merged or dropped"),
                        ("Routes", "The routes it covers"),
                        (
                            "Waiting",
                            "Its routes that are built or protected and wait for an approval",
                        ),
                        (
                            "Objects",
                            "Objects it changes (counted while it is worked on)",
                        ),
                        ("Overlaps", "Other open branches changing the same objects"),
                        (
                            "Last change",
                            "Its last commit, or what was done on it (UTC)",
                        ),
                        ("By", "Who did it"),
                    ],
                );
                let picked = st.branch.clone();
                let rows = &st.branches.rows;
                let branch = &mut st.branch;
                table.rows(ui, rows.len(), None, |cells, i| {
                    let b = &view.rows[rows[i]];
                    let key = (b.model.clone(), b.branch.name.clone());
                    cells.cell(|_| ());
                    cells.cell(|ui| {
                        let words = if several {
                            format!("{} {}", b.model, b.branch.name)
                        } else {
                            b.branch.name.clone()
                        };
                        let r = ui.selectable_label(picked.as_ref() == Some(&key), words);
                        let r = if b.branch.description.is_empty() {
                            r
                        } else {
                            r.on_hover_text(&b.branch.description)
                        };
                        if r.clicked() {
                            *branch = (picked.as_ref() != Some(&key)).then_some(key);
                        }
                    });
                    cells.cell(|ui| ui.label(&b.branch.maker));
                    cells.cell(|ui| {
                        let r = ui.label(&b.branch.state);
                        if let Some(p) = &b.branch.parent {
                            r.on_hover_text(format!("A stage of {p}"));
                        }
                    });
                    cells.cell(|ui| {
                        cut(ui, &routes_of(b), 40);
                        if b.hidden_routes > 0 {
                            ui.weak(format!("+{} you may not see", b.hidden_routes));
                        }
                    });
                    cells.cell(|ui| {
                        if !b.branch.waiting.is_empty() {
                            ohl_ui::messages::error_label(
                                ui,
                                egui::RichText::new(format!("{} route(s)", b.branch.waiting.len())),
                            )
                            .on_hover_text(b.branch.waiting.join(", "));
                            if !b.branch.rejected.is_empty() {
                                ui.weak(format!("{} rejected", b.branch.rejected.len()))
                                    .on_hover_text(b.branch.rejected.join(", "));
                            }
                        }
                    });
                    cells.cell(|ui| match b.objects {
                        Some(n) => ui.label(n.to_string()),
                        None if matches!(b.branch.state.as_str(), "open" | "stage") => ui
                            .weak("…")
                            .on_hover_text("Not counted yet: the server reads the branches one after the other"),
                        None => ui.label(""),
                    });
                    cells.cell(|ui| cut(ui, &b.overlaps.join(", "), 24));
                    let (time, by, what) = last(b.last.as_ref());
                    cells.cell(|ui| ui.label(time).on_hover_text(what));
                    cells.cell(|ui| ui.label(by));
                });
            });
        ui.separator();
        let Some(b) = st.branch.as_ref().and_then(|k| {
            view.rows
                .iter()
                .find(|b| b.model == k.0 && b.branch.name == k.1)
                .cloned()
        }) else {
            ui.weak("Click a branch in the table for what it changes and who works on it.");
            return;
        };
        c.want_branch(
            &b.model,
            &b.branch.name,
            b.last.clone(),
            st.members,
            st.checks,
        );
        let admin = c.data.network_admin();
        let mut audit = false;
        let mut on_map = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Branch {}", b.branch.name));
            ui.selectable_value(&mut st.members, false, "What it changes");
            ui.selectable_value(&mut st.members, true, "Members and rights");
            ui.separator();
            if ui
                .button("On the map")
                .on_hover_text("What it changes, drawn over the routes")
                .clicked()
            {
                on_map = true;
            }
            if admin
                && ui
                    .button("Its audit")
                    .on_hover_text("The audit, this branch only")
                    .clicked()
            {
                audit = true;
            }
        });
        if !b.branch.description.is_empty() {
            ui.weak(&b.branch.description);
        }
        let open = if st.members {
            self.branch_members_ui(ui, &b)
        } else {
            self.branch_changes_ui(ui, &b);
            None
        };
        if on_map {
            self.show_branch_on_map(&b.model, &b.branch.name);
        }
        if audit {
            self.pages.audit_filter = ohl_server::admin::AuditFilter {
                branch: format!("{}/{}", b.model, b.branch.name),
                ..Default::default()
            };
            self.pages.audit_asked = None;
            self.page = Page::Audit;
        }
        if open.is_some() {
            self.window = open;
        }
    }

    /// Branch `name`'s changes drawn on the map (fitted once they come).
    pub fn show_branch_on_map(&mut self, model: &str, name: &str) {
        if let Some(c) = &mut self.conn {
            c.show_overlay(Some((model.to_owned(), name.to_owned())));
            self.map.fit_overlay = true;
            self.page = Page::Map;
        }
    }

    /// What branch `b` changes: its page, part by part, as OHL-Design has
    /// it.
    fn branch_changes_ui(&mut self, ui: &mut egui::Ui, b: &BranchRow) {
        let st = &mut self.pages.routes;
        let Some(c) = &mut self.conn else { return };
        let Some(p) = c
            .data
            .branch_page
            .clone()
            .filter(|p| p.model == b.model && p.page.branch == b.branch.name)
        else {
            ui.spinner();
            return;
        };
        let number = c.data.branch_page_number;
        if st.parts.as_ref().is_none_or(|(n, _)| *n != number) {
            st.parts = Some((number, p.page.parts()));
        }
        ui.horizontal(|ui| {
            ui.label(p.page.title());
            ui.checkbox(&mut st.checks, "compare the checks")
                .on_hover_text(
                    "The checks performed, main against the branch: which are stale, passing or \
                     failing",
                );
            if ui
                .button("Save as HTML…")
                .on_hover_text("The page as a file, to print or pass on")
                .clicked()
                && let Some(to) = rfd::FileDialog::new()
                    .set_file_name(format!("{}-changes.html", b.branch.name))
                    .save_file()
            {
                let said = match std::fs::write(&to, p.page.to_html(p.checks.as_deref(), None)) {
                    Ok(()) => (format!("saved {}", to.display()), false),
                    Err(e) => (format!("{}: {e}", to.display()), true),
                };
                c.data.said.push(said);
            }
        });
        let Some((_, parts)) = &st.parts else { return };
        egui::ScrollArea::both()
            .id_salt("branch-page")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (part, lines) in parts {
                    egui::CollapsingHeader::new(egui::RichText::new(part.title()).strong())
                        .id_salt(("branch-part", part.title()))
                        .default_open(true)
                        .show(ui, |ui| {
                            if *part == Part::Objects && !p.page.counts.is_empty() {
                                egui::Grid::new("branch-counts")
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for h in ["Kind", "Added", "Changed", "Deleted", "Replaced"]
                                        {
                                            ui.strong(h);
                                        }
                                        ui.end_row();
                                        for k in &p.page.counts {
                                            ui.label(&k.kind);
                                            for n in [k.added, k.changed, k.deleted, k.replaced] {
                                                ui.label(n.to_string());
                                            }
                                            ui.end_row();
                                        }
                                    });
                            }
                            // Long parts: only the lines in view.
                            let n = lines.len();
                            let height = if n > 12 { 220.0 } else { f32::INFINITY };
                            egui::ScrollArea::vertical()
                                .id_salt(("branch-lines", part.title()))
                                .max_height(height)
                                .auto_shrink([false, true])
                                .show_rows(ui, ui.text_style_height(&egui::TextStyle::Body), n, {
                                    |ui, range| {
                                        for l in &lines[range] {
                                            let r = if l.weak {
                                                ui.weak(&l.text)
                                            } else {
                                                ui.label(&l.text)
                                            };
                                            if !l.tip.is_empty() {
                                                r.on_hover_text(&l.tip);
                                            }
                                        }
                                    }
                                });
                        });
                }
                if st.checks {
                    egui::CollapsingHeader::new(egui::RichText::new("Checks").strong())
                        .default_open(true)
                        .show(ui, |ui| match &p.checks {
                            None => {
                                ui.spinner();
                            }
                            Some(c) if c.is_empty() => {
                                ui.weak("No performed check you may see.");
                            }
                            Some(c) => {
                                egui::Grid::new("branch-checks")
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for h in ["Check", "On main", "On the branch", "State"] {
                                            ui.strong(h);
                                        }
                                        ui.end_row();
                                        for r in c {
                                            ui.label(&r.title).on_hover_text(&r.report);
                                            ui.label(r.main.as_deref().unwrap_or("–"));
                                            ui.label(r.branch.as_deref().unwrap_or("–"));
                                            ui.label(&r.state);
                                            ui.end_row();
                                        }
                                    });
                            }
                        });
                }
                ui.weak(
                    "What it means for the results (sags, forces, clearances) is worked out in \
                     OHL-Design, not on the server.",
                );
            });
    }

    /// Branch `b`'s routes with their approvals, its members (given, taken
    /// back) and what was done on it: the window a button opened.
    fn branch_members_ui(&mut self, ui: &mut egui::Ui, b: &BranchRow) -> Option<Window> {
        let st = &mut self.pages.routes;
        let c = self.conn.as_mut()?;
        let Some(v) = c
            .data
            .members
            .clone()
            .filter(|m| m.model == b.model && m.branch == b.branch.name)
        else {
            ui.spinner();
            return None;
        };
        let mut open = None;
        egui::ScrollArea::both()
            .id_salt("branch-members")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                tw::heading(
                    ui,
                    "Routes and approvals",
                    "A built or protected route's part of a branch is approved by somebody else \
                     than who worked on it before it is merged. A part rejected is merged by \
                     nobody until it changes, or somebody who may approve it does; the other \
                     routes go on.",
                );
                egui::Grid::new("branch-routes")
                    .striped(true)
                    .num_columns(4)
                    .show(ui, |ui| {
                        for h in ["Route", "Guard", "Approval", "Who may approve"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for r in &v.routes {
                            ui.label(format!(
                                "{} {}{}",
                                r.route,
                                r.name,
                                if r.covered { "" } else { " (reached only)" }
                            ));
                            ui.label(&r.guard);
                            let a = &r.approval;
                            let words = a.told();
                            if a.waits() {
                                ohl_ui::messages::error_label(ui, egui::RichText::new(words));
                            } else {
                                ui.label(words);
                            }
                            match &r.approvers {
                                _ if !a.needed => ui.weak("–"),
                                Some(who) if who.is_empty() => ui.label("the network admins only"),
                                Some(who) => {
                                    ui.label(format!("{} (and the network admins)", who.join(", ")))
                                }
                                None => ui
                                    .weak("–")
                                    .on_hover_text("Told to who gives rights on the route"),
                            };
                            ui.end_row();
                        }
                    });
                tw::heading(
                    ui,
                    "Members",
                    "Who works on it beside its maker and the routes' admins. A right on a branch \
                     counts on that branch only, and never gives more than its giver holds there.",
                );
                ui.label(format!("Made by {}.", v.maker));
                if v.members.is_empty() {
                    ui.weak("No right is given on it.");
                } else {
                    egui::Grid::new("branch-members-grid")
                        .striped(true)
                        .num_columns(6)
                        .show(ui, |ui| {
                            for h in ["Who", "Role", "Route", "Gives", "Given by", ""] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for m in &v.members {
                                let a = &m.assignment;
                                ui.label(a.subject.to_string());
                                ui.label(format!(
                                    "{}{}",
                                    if a.deny { "denied: " } else { "" },
                                    a.role.as_deref().unwrap_or("everything")
                                ));
                                ui.label(a.scope.route.as_deref().unwrap_or(""));
                                if m.gives.is_empty() {
                                    ohl_ui::messages::error_label(
                                        ui,
                                        egui::RichText::new("nothing"),
                                    )
                                    .on_hover_text(
                                        "Its giver holds none of the role's rights there",
                                    );
                                } else {
                                    ui.label(
                                        m.gives
                                            .iter()
                                            .map(|p| p.as_str())
                                            .collect::<Vec<_>>()
                                            .join(", "),
                                    );
                                }
                                ui.label(&a.by).on_hover_text(&a.note);
                                if ui
                                    .add_enabled(m.may_take, egui::Button::new("Take back…"))
                                    .on_disabled_hover_text(
                                        "Taken back by its giver, the branch's maker or the \
                                         route's admin",
                                    )
                                    .clicked()
                                {
                                    open =
                                        Some(Window::Change(RightsCommand::Unassign { id: a.id }));
                                }
                                ui.end_row();
                            }
                        });
                }
                if v.hidden > 0 {
                    ui.weak(format!("{} more right(s) you may not see.", v.hidden));
                }
                for (id, route) in &v.without {
                    let Some(m) = v.members.iter().find(|m| m.assignment.id == *id) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{}'s right does not reach route {route}, covered since.",
                            m.assignment.subject
                        ));
                        if ui.small_button("Give it there too…").clicked() {
                            open = Some(Window::Change(RightsCommand::Assign {
                                subject: m.assignment.subject.clone(),
                                role: m.assignment.role.clone(),
                                deny: false,
                                scope: Scope {
                                    route: Some(route.clone()),
                                    ..m.assignment.scope.clone()
                                },
                                note: m.assignment.note.clone(),
                            }));
                        }
                    });
                }
                let may: Vec<&str> = v
                    .routes
                    .iter()
                    .filter(|r| r.may_give)
                    .map(|r| r.route.as_str())
                    .collect();
                if !may.is_empty() {
                    if !may.contains(&st.give_route.as_str()) {
                        st.give_route = may[0].to_owned();
                    }
                    let rights = c.data.rights.as_ref();
                    ui.horizontal_wrapped(|ui| {
                        tw::label(
                            ui,
                            "Give",
                            "A role on this branch, on one route of it; what it changes is shown \
                             before it is saved",
                        );
                        ui.radio_value(&mut st.give_group, false, "user");
                        ui.radio_value(&mut st.give_group, true, "group");
                        let names: Vec<String> = rights
                            .map(|r| {
                                if st.give_group {
                                    r.groups.iter().map(|g| g.0.clone()).collect()
                                } else {
                                    r.users
                                        .iter()
                                        .filter(|u| u.active)
                                        .map(|u| u.name.clone())
                                        .collect()
                                }
                            })
                            .unwrap_or_default();
                        if !names.contains(&st.give_to) {
                            st.give_to.clear();
                        }
                        egui::ComboBox::from_id_salt("branch-give-to")
                            .selected_text(if st.give_to.is_empty() {
                                "who…"
                            } else {
                                st.give_to.as_str()
                            })
                            .show_ui(ui, |ui| {
                                for n in names {
                                    ui.selectable_value(&mut st.give_to, n.clone(), n);
                                }
                            });
                        ui.label("the role");
                        egui::ComboBox::from_id_salt("branch-give-role")
                            .selected_text(if st.give_role.is_empty() {
                                "role…"
                            } else {
                                st.give_role.as_str()
                            })
                            .show_ui(ui, |ui| {
                                for r in rights.iter().flat_map(|r| &r.roles) {
                                    // (The network's and the libraries'
                                    // roles mean nothing on a branch.)
                                    if !matches!(
                                        r.name.as_str(),
                                        "network_admin" | "library_maintainer"
                                    ) {
                                        ui.selectable_value(
                                            &mut st.give_role,
                                            r.name.clone(),
                                            &r.name,
                                        );
                                    }
                                }
                            });
                        ui.label("on route");
                        egui::ComboBox::from_id_salt("branch-give-route")
                            .selected_text(st.give_route.as_str())
                            .show_ui(ui, |ui| {
                                for r in &may {
                                    ui.selectable_value(&mut st.give_route, (*r).to_owned(), *r);
                                }
                            });
                        let ok = !st.give_to.is_empty() && !st.give_role.is_empty();
                        if ui
                            .add_enabled(ok, egui::Button::new("Give…"))
                            .on_disabled_hover_text("Choose who and which role first")
                            .clicked()
                        {
                            open = Some(Window::Change(RightsCommand::Assign {
                                subject: if st.give_group {
                                    Subject::Group(st.give_to.clone())
                                } else {
                                    Subject::User(st.give_to.clone())
                                },
                                role: Some(st.give_role.clone()),
                                deny: false,
                                scope: Scope {
                                    line: Some(b.model.clone()),
                                    route: Some(st.give_route.clone()),
                                    branch: Some(b.branch.name.clone()),
                                    ..Scope::default()
                                },
                                note: String::new(),
                            }));
                        }
                    });
                } else if v.state != "open" {
                    ui.weak("Rights are given on an open branch only.");
                }
                tw::heading(
                    ui,
                    "What was done on it",
                    "Made, widened, approved, merged…: the newest first.",
                );
                egui::Grid::new("branch-acts")
                    .striped(true)
                    .num_columns(3)
                    .show(ui, |ui| {
                        for a in &v.acts {
                            ui.label(when(&a.time));
                            ui.label(&a.user);
                            cut(ui, &a.what, 120);
                            ui.end_row();
                        }
                    });
            });
        open
    }

    /// The map's controls of a branch's overlay: which branch, what is
    /// drawn, how fresh.
    pub(crate) fn overlay_controls(&mut self, ui: &mut egui::Ui) {
        let Some(c) = &mut self.conn else { return };
        if !c.data.routes_branches() {
            return;
        }
        let list = c.data.branches.clone();
        let shown = c.data.overlay_of.clone();
        let mut pick = None;
        ui.separator();
        tw::label(
            ui,
            "Branch",
            "What an open branch changes, drawn over the routes: added, changed, deleted, \
             replaced; asked again when the branch changes",
        );
        egui::ComboBox::from_id_salt("map-branch")
            .selected_text(shown.as_ref().map_or("none", |s| s.1.as_str()))
            .show_ui(ui, |ui| {
                if ui.selectable_label(shown.is_none(), "none").clicked() {
                    pick = Some(None);
                }
                for b in list
                    .iter()
                    .flat_map(|l| &l.rows)
                    .filter(|b| matches!(b.branch.state.as_str(), "open" | "stage"))
                {
                    let key = (b.model.clone(), b.branch.name.clone());
                    if ui
                        .selectable_label(shown.as_ref() == Some(&key), &b.branch.name)
                        .clicked()
                    {
                        pick = Some(Some(key));
                    }
                }
            });
        if let Some(key) = pick {
            self.map.fit_overlay = key.is_some();
            c.show_overlay(key);
        }
        if c.data.overlay_of.is_some() {
            match &c.data.overlay {
                None => {
                    ui.spinner();
                }
                Some(o) => {
                    for (how, colour) in crate::map::HOW_COLOURS {
                        let n = o.objects.iter().filter(|x| x.how == how).count();
                        if n > 0 {
                            ui.colored_label(colour, format!("■ {n} {how}"));
                        }
                    }
                    let nowhere = o.objects.iter().filter(|x| x.bounds.is_none()).count();
                    if nowhere > 0 {
                        ui.weak(format!("{nowhere} without a place"));
                    }
                    if o.hidden > 0 {
                        ui.weak(format!("{} you may not see", o.hidden));
                    }
                }
            }
        }
    }
}
