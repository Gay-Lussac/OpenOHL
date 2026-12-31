// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A route's own library pins (2026-12-27, admin messages 8): the routes
//! pinned apart from their line on the Libraries page, and the **Library
//! pins of a route** window — the release per kind, what choosing it
//! changes, then carried out. The server plans and decides.

use std::collections::BTreeMap;

use eframe::egui;
use ohl_server::admin::{LinePins, PinRow, RoutePinKind, RoutePinsView};
use ohl_server::lost_entries;
use ohl_ui::notes::Tone;
use ohl_ui::tool_window as tw;

use crate::app::{App, Window};

/// Said where the server is older than the messages.
pub(crate) const TOO_OLD: &str = "This server shows no pins per route: update the server (ohl \
                                  network serve) to the program of this app";

/// The height of the window's proposal.
const PLAN_HEIGHT: f32 = 220.0;

/// Entries named on one line at most.
const NAMED: usize = 12;

/// A library kind in words.
fn kind_words(kind: &str) -> &str {
    match kind {
        "cables" => "Wires",
        "structures" => "Structure types",
        "insulators" => "Insulator assemblies",
        k => k,
    }
}

/// `list` in words, at most [`NAMED`] of it.
fn named(list: &[String]) -> String {
    if list.len() <= NAMED {
        list.join(", ")
    } else {
        format!(
            "{} and {} more",
            list[..NAMED].join(", "),
            list.len() - NAMED
        )
    }
}

/// A pin in words: "cables R1 (2 behind R3)".
pub(crate) fn pin_words(k: &PinRow) -> String {
    format!(
        "{} {}{}{}",
        k.kind,
        k.pinned.as_deref().unwrap_or("own files"),
        if k.behind > 0 {
            format!(
                " ({} behind {})",
                k.behind,
                k.latest.as_deref().unwrap_or("?")
            )
        } else {
            String::new()
        },
        if k.withdrawn_used.is_empty() {
            String::new()
        } else {
            format!("; withdrawn used: {}", k.withdrawn_used.join(", "))
        }
    )
}

/// The kinds whose entries are missing (the flag), each with its release.
fn lost_of<'a>(
    kinds: impl Iterator<Item = (bool, &'a String, &'a Option<String>)>,
) -> BTreeMap<String, String> {
    kinds
        .filter(|(missing, _, _)| *missing)
        .filter_map(|(_, k, release)| Some((k.clone(), release.clone()?)))
        .collect()
}

/// The rows of `l`'s routes with pins of their own (under the line's, in
/// its grid of three columns); the route whose pins are asked for.
pub(crate) fn pinned_rows(ui: &mut egui::Ui, l: &LinePins) -> Option<Window> {
    let mut open = None;
    let of = |route: &str| Window::RoutePins {
        line: l.line.clone(),
        route: route.to_owned(),
        picks: BTreeMap::new(),
    };
    for g in &l.routes {
        let all = g.routes.join(", ");
        match g.routes.as_slice() {
            [one] => ui.label(format!("    route {one}")),
            many => ui
                .label(format!("    {} routes", many.len()))
                .on_hover_text(named(many)),
        };
        ui.vertical(|ui| {
            ui.label(g.kinds.iter().map(pin_words).collect::<Vec<_>>().join("; "));
            let lost = lost_of(g.kinds.iter().map(|k| (k.missing, &k.kind, &k.pinned)));
            if !lost.is_empty() {
                let words = format!("Entries missing: {}", lost_entries::in_words(&lost));
                ohl_ui::messages::error_label(ui, egui::RichText::new(words).small())
                    .on_hover_text(lost_entries::note(&g.routes[0], &lost));
            }
        });
        match g.routes.as_slice() {
            [one] => {
                if ui.small_button("Library pins…").clicked() {
                    open = Some(of(one));
                }
            }
            many => {
                ui.push_id(&all, |ui| {
                    ui.menu_button("Library pins…", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(PLAN_HEIGHT)
                            .show_rows(ui, ui.spacing().interact_size.y, many.len(), |ui, rows| {
                                for r in &many[rows] {
                                    if ui.button(r).clicked() {
                                        open = Some(of(r));
                                        ui.close();
                                    }
                                }
                            });
                    });
                });
            }
        }
        ui.end_row();
    }
    if l.routes_more > 0 {
        ui.weak(format!("    {} more routes", l.routes_more))
            .on_hover_text("Pinned apart too: open one from the Routes page");
        ui.end_row();
    }
    open
}

/// What the line gives a kind, in words.
fn of_line(k: &RoutePinKind) -> String {
    match &k.line {
        Some(r) => format!("The line's ({r})"),
        None => "The line's (its own files)".into(),
    }
}

/// The choice of one kind; the pick changed.
fn choice(ui: &mut egui::Ui, k: &RoutePinKind, picks: &mut BTreeMap<String, String>) -> bool {
    let now = k.own.clone().unwrap_or_default();
    let mut pick = picks.get(&k.kind).cloned().unwrap_or_else(|| now.clone());
    let words = |r: &str| {
        if r.is_empty() {
            of_line(k)
        } else {
            r.to_owned()
        }
    };
    egui::ComboBox::from_id_salt(("route-pin", &k.kind))
        .selected_text(words(&pick))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut pick, String::new(), of_line(k))
                .on_hover_text("Whatever the line has, now and when its pins are updated");
            // The line's own release is the choice above.
            for r in k.releases.iter().filter(|r| k.line.as_ref() != Some(r)) {
                let latest = k.releases.first() == Some(r);
                let text = if latest {
                    format!("{r} (the latest)")
                } else {
                    r.clone()
                };
                ui.selectable_value(&mut pick, r.clone(), text);
            }
        });
    let before = picks.get(&k.kind).cloned();
    if pick == now {
        picks.remove(&k.kind);
    } else {
        picks.insert(k.kind.clone(), pick);
    }
    picks.get(&k.kind) != before.as_ref()
}

/// What the picks do, in words.
fn plan_ui(ui: &mut egui::Ui, v: &RoutePinsView) {
    for k in &v.plan {
        ui.strong(format!(
            "{}: {} ➡ {}",
            kind_words(&k.kind),
            k.from.as_deref().unwrap_or("the line's own files"),
            k.to
        ));
        if let Some(why) = &k.refused {
            ohl_ui::messages::error_label(ui, egui::RichText::new(format!("Not possible: {why}")));
            continue;
        }
        if k.changed.is_empty() {
            ui.label("No entry changes.");
            continue;
        }
        ui.label(format!("Entries that change: {}", named(&k.changed)));
        if k.used_changed.is_empty() {
            ui.label("The route uses none of them: its results stay.");
        } else {
            ui.label(format!(
                "Used on the route: {}. Results out of date on {}.",
                named(&k.used_changed),
                named(&k.stale_routes)
            ));
        }
    }
    if v.shared_total > 0 {
        ui.strong(format!(
            "{} element(s) stand on other routes too",
            v.shared_total
        ))
        .on_hover_text(
            "A section or jumper on a tower of several routes loads that tower: the other \
             routes' results change with it. It is computed with each route's version, the worse \
             result kept.",
        );
        for u in &v.shared {
            ui.label(format!(
                "{} {} ({}): routes {}",
                u.object_kind,
                u.object,
                u.entry,
                named(&u.routes)
            ));
        }
        if v.shared.len() < v.shared_total {
            ui.weak(format!("… and {} more", v.shared_total - v.shared.len()));
        }
    }
}

impl App {
    /// The Library pins of a route window; true when `w` is it.
    pub(crate) fn route_pins_window(&mut self, ctx: &egui::Context, w: &Window) -> bool {
        let Window::RoutePins { line, route, picks } = w else {
            return false;
        };
        let mut picks = picks.clone();
        let Some(c) = &mut self.conn else {
            self.window = None;
            return true;
        };
        c.want_route_pins(line, route, &picks);
        let mut open = true;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // The pins asked for.
        let mut ask: Option<BTreeMap<String, String>> = None;
        egui::Window::new("Library pins of a route")
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                tw::intro(
                    ui,
                    &format!(
                        "The library releases route {route} of line {line} takes its wires, \
                         structure types and insulator assemblies from."
                    ),
                    "A route takes the line's unless it has a release of its own. What a choice \
                     changes is shown first; carried out, it is one logged command, and the \
                     routes whose results change are marked out of date. It needs the right to \
                     change the line's library files; on a built route, to review it whole.",
                    "route-pins",
                    || {
                        crate::help::open_section(
                            "user-guide/ohl-server",
                            "the-library-pins-of-a-route-window",
                        )
                    },
                );
                let (view, failed) = c.data.route_pins_of(line, route);
                if let Some(e) = failed {
                    ohl_ui::messages::error_label(ui, egui::RichText::new(e));
                }
                let Some(v) = view else {
                    if failed.is_none() {
                        ui.spinner();
                    }
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                    return;
                };
                if v.built {
                    ui.label("The route is built.");
                }
                if v.kinds.is_empty() {
                    ui.label("You may not see the line's wires, structure types or assemblies.");
                }
                // Its entries lost: said, and put back by asking for its own
                // pins again.
                let lost = lost_of(v.kinds.iter().map(|k| (k.missing, &k.kind, &k.own)));
                if !lost.is_empty() {
                    let note = lost_entries::note(route, &lost);
                    ohl_ui::notes::short_notes(ui, "route-pins-lost", 120.0, &[(Tone::Red, note)]);
                    if ui
                        .button("Put the entries back")
                        .on_hover_text(
                            "The entries of the releases the route is pinned to, on every route \
                             of the line that lacks them; the routes whose results change are \
                             marked out of date. The pins stay.",
                        )
                        .clicked()
                    {
                        ask = Some(lost);
                    }
                }
                egui::Grid::new("route-pins").num_columns(2).show(ui, |ui| {
                    for k in &v.kinds {
                        tw::label(
                            ui,
                            kind_words(&k.kind),
                            "The line's library, or a release for this route alone",
                        );
                        choice(ui, k, &mut picks);
                        ui.end_row();
                    }
                });
                // (An answer to other picks is not shown as these picks'.)
                let told = v.asked == picks;
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("route-pins-plan")
                    .max_height(PLAN_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if picks.is_empty() {
                            ui.weak("As it is now. Choose a release to see what it changes.");
                        } else if told {
                            plan_ui(ui, v);
                        } else if failed.is_none() {
                            ui.spinner();
                        }
                    });
                if let Some(why) = v.refusal.as_ref().filter(|_| told) {
                    ohl_ui::messages::error_label(
                        ui,
                        egui::RichText::new(format!("You may not: {why}")),
                    );
                }
                let possible = v.plan.iter().all(|k| k.refused.is_none());
                let ok = told && v.moves && possible && v.refusal.is_none();
                match tw::buttons(
                    ui,
                    "Update the pins",
                    ok,
                    Some("Nothing chosen that changes and is possible, or not yours to change"),
                    tw::Keys::Escape,
                ) {
                    Some(tw::Pressed::Action) => {
                        ask = Some(picks.clone());
                    }
                    Some(tw::Pressed::Cancel) => close = true,
                    None => {}
                }
            });
        if let Some(pins) = &ask {
            c.update_route_pins(line, route, pins);
        }
        if close || !open || ask.is_some() {
            c.forget_route_pins();
            self.window = None;
        } else {
            self.window = Some(Window::RoutePins {
                line: line.clone(),
                route: route.clone(),
                picks,
            });
        }
        true
    }
}
