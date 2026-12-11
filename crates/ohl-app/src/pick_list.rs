// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A library's entries as a **list of their own with a search above it**,
//! or a compact picker with the same search (decided 2026-12-11: "it also
//! needs a search possibility on the existing elements instead of just a
//! scrollable dropdown list. and also the list of existing assemblies
//! should have a space of his own given"; "same for the structure library
//! but only a search bar not the space for the sturcture. also the librry
//! should be limited to the currently worked on line this is also valid
//! for the assemblies. or the other lines should be greyed out after in
//! the list and only findable through search"). Used by the library pages
//! ([`crate::library`]: the files on the left, the items of a file of
//! several, the structure types' compact picker) and the String builder
//! ([`crate::string_builder`]: the insulator assemblies).
//!
//! The search filters as it is typed: every word of it (case ignored)
//! found anywhere in an entry's label or its detail. The entries the line
//! worked on uses are listed; the others (used only by routes not worked
//! on, by project lines shown beside, or by none) only when a search finds
//! them, **greyed, after** the line's, under a thin *other lines* line,
//! each saying who uses it — still opened by a click. The count is said
//! (*k of n shown*, or *n of the line's …; other lines only by search*),
//! and a search matching none says so. The entry picked stays
//! highlighted; a click on another is returned, the caller deciding what
//! happens to changes not saved.

use eframe::egui;

/// One entry of the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Its id (what the line refers to; empty: none).
    pub id: String,
    /// What it is, first column (`id — name`, or a file's name).
    pub label: String,
    /// One or two short facts, second column (kind, length…).
    pub detail: String,
    /// On hover (a file's whole path…).
    pub hover: String,
    /// Marked (a file with changes not saved): `*` after its label.
    pub marked: bool,
    /// Not used by the line worked on: who uses it, in words ("used by
    /// route B", "used by no line open"); listed only when a search finds
    /// it, greyed, after the line's.
    pub other: Option<String>,
}

/// Whether `entry` matches `query`: every word of it found in its label
/// or its detail, case ignored (an empty query matches everything).
pub fn matches(query: &str, entry: &Entry) -> bool {
    let text = format!("{} {}", entry.label, entry.detail).to_lowercase();
    query
        .split_whitespace()
        .all(|w| text.contains(&w.to_lowercase()))
}

/// The indices of the entries listed for `query`, in their order: the
/// line's that match, then — only with a search typed — the others that
/// match (`other` set: greyed, after a line).
pub fn shown(query: &str, entries: &[Entry]) -> (Vec<usize>, Vec<usize>) {
    let searching = !query.trim().is_empty();
    let (mut line, mut other) = (Vec::new(), Vec::new());
    for (k, e) in entries.iter().enumerate() {
        if !matches(query, e) {
            continue;
        }
        if e.other.is_none() {
            line.push(k);
        } else if searching {
            other.push(k);
        }
    }
    (line, other)
}

/// The words of the list: what one entry is and many are ("assembly",
/// "assemblies").
#[derive(Clone, Copy, Debug)]
pub struct Words {
    /// One.
    pub one: &'static str,
    /// Several.
    pub many: &'static str,
}

/// The count under the search: the entries shown of how many, the others
/// said to be found by search.
pub fn count_words(query: &str, entries: &[Entry], words: Words) -> String {
    let (line, other) = shown(query, entries);
    let n = entries.iter().filter(|e| e.other.is_none()).count();
    let others = entries.len() - n;
    let searching = !query.trim().is_empty();
    match (others, searching) {
        (0, false) => format!(
            "{} {}",
            entries.len(),
            if entries.len() == 1 {
                words.one
            } else {
                words.many
            }
        ),
        (0, true) => format!("{} of {} shown", line.len(), entries.len()),
        (_, false) => format!(
            "{n} of the line's {}; other lines only by search",
            words.many
        ),
        (_, true) => format!(
            "{} of the line's {n}, {} of {others} of other lines",
            line.len(),
            other.len()
        ),
    }
}

/// The search field, the count and the list, filling `ui` (put it in a
/// panel of its own); `search` is the text typed (kept by the caller,
/// per list). Returns the index of the entry clicked, if one was.
pub fn show(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    search: &mut String,
    words: Words,
    entries: &[Entry],
    picked: Option<usize>,
) -> Option<usize> {
    let id = egui::Id::new(("pick-list", id));
    ui.horizontal(|ui| {
        let clear = !search.is_empty();
        let width = ui.available_width() - if clear { 28.0 } else { 0.0 };
        ui.add(
            egui::TextEdit::singleline(search)
                .id(id.with("search"))
                .hint_text(format!("Search the {}…", words.many))
                .desired_width(width.max(60.0)),
        )
        .on_hover_text(format!(
            "Filters the {} as you type: every word found anywhere in an entry's id, name \
             or detail, capitals or not. Those the line worked on does not use are found \
             by the search only, greyed, after the line's",
            words.many
        ));
        if clear
            && ui
                .small_button("×")
                .on_hover_text("Clear the search")
                .clicked()
        {
            search.clear();
        }
    });
    ui.label(
        egui::RichText::new(count_words(search, entries, words))
            .small()
            .weak(),
    );
    list(ui, id, search, words, entries, picked)
}

/// A compact picker with the same search (the structure types, whose page
/// needs its room): a drop-down button showing `shown_text`, the search
/// field at the top of its list, focused when it opens.
pub fn picker(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    search: &mut String,
    words: Words,
    entries: &[Entry],
    picked: Option<usize>,
    shown_text: &str,
) -> Option<usize> {
    let id = egui::Id::new(("pick-list", id));
    let opened = id.with("opened");
    let mut clicked = None;
    let inner = egui::ComboBox::from_id_salt(id.with("combo"))
        .selected_text(shown_text)
        .width(300.0)
        .height(420.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.set_min_width(400.0);
            let first = !ui.data(|d| d.get_temp::<bool>(opened).unwrap_or(false));
            let r = ui.add(
                egui::TextEdit::singleline(search)
                    .id(id.with("search"))
                    .hint_text(format!("Search the {}…", words.many))
                    .desired_width(f32::INFINITY),
            );
            if first {
                r.request_focus();
                ui.data_mut(|d| d.insert_temp(opened, true));
            }
            ui.label(
                egui::RichText::new(count_words(search, entries, words))
                    .small()
                    .weak(),
            );
            clicked = list(ui, id, search, words, entries, picked);
            if clicked.is_some() {
                ui.close();
            }
        });
    if inner.inner.is_none() {
        ui.data_mut(|d| d.remove::<bool>(opened));
    }
    clicked
}

/// The list itself (after the search field and the count).
fn list(
    ui: &mut egui::Ui,
    id: egui::Id,
    search: &str,
    words: Words,
    entries: &[Entry],
    picked: Option<usize>,
) -> Option<usize> {
    let mut clicked = None;
    let n = entries.len();
    if n == 0 {
        ui.label(egui::RichText::new(format!("No {} yet.", words.many)).weak());
        return None;
    }
    let (line, other) = shown(search, entries);
    if line.is_empty() && other.is_empty() {
        let said = if search.trim().is_empty() {
            format!(
                "The line worked on uses no {}: search to find the others.",
                words.one
            )
        } else {
            format!("No {} matches \"{}\".", words.one, search.trim())
        };
        ui.label(egui::RichText::new(said).color(ui.visuals().warn_fg_color));
        return None;
    }
    if let Some(p) = picked
        && p < n
        && !line.contains(&p)
        && !other.contains(&p)
    {
        ui.label(
            egui::RichText::new(format!(
                "The {} open ({}) is not among those listed.",
                words.one, entries[p].label
            ))
            .small()
            .weak(),
        );
    }
    let changed = search_changed(ui, id, search);
    egui::ScrollArea::vertical()
        .id_salt(id.with("scroll"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new(id.with("grid"))
                .striped(true)
                .num_columns(2)
                .show(ui, |ui| {
                    let mut row = |ui: &mut egui::Ui, k: usize, greyed: bool| {
                        let e = &entries[k];
                        let mut text = egui::RichText::new(if e.marked {
                            format!("{} *", e.label)
                        } else {
                            e.label.clone()
                        });
                        if greyed {
                            text = text.weak();
                        }
                        let mut r = ui.selectable_label(picked == Some(k), text);
                        let hover = match (&e.other, e.hover.is_empty()) {
                            (Some(o), true) => o.clone(),
                            (Some(o), false) => format!("{}\n{o}", e.hover),
                            (None, _) => e.hover.clone(),
                        };
                        if !hover.is_empty() {
                            r = r.on_hover_text(hover);
                        }
                        if picked == Some(k) && changed {
                            r.scroll_to_me(Some(egui::Align::Center));
                        }
                        if r.clicked() {
                            clicked = Some(k);
                        }
                        let detail = match (&e.other, greyed) {
                            (Some(o), true) => o.clone(),
                            _ => e.detail.clone(),
                        };
                        ui.label(egui::RichText::new(detail).small().weak());
                        ui.end_row();
                    };
                    for &k in &line {
                        row(ui, k, false);
                    }
                    if !other.is_empty() {
                        ui.label(egui::RichText::new("— other lines —").small().weak())
                            .on_hover_text(format!(
                                "{} the line worked on does not use (routes not worked on, \
                                 project lines shown beside, or none): found by the search \
                                 only, opened as the others",
                                words.many
                            ));
                        ui.label("");
                        ui.end_row();
                        for &k in &other {
                            row(ui, k, true);
                        }
                    }
                });
        });
    clicked
}

/// Whether the search changed since the last frame (the entry picked is
/// then brought into view).
fn search_changed(ui: &egui::Ui, id: egui::Id, search: &str) -> bool {
    let key = id.with("last-search");
    let last: Option<String> = ui.data(|d| d.get_temp(key));
    if last.as_deref() == Some(search) {
        return false;
    }
    ui.data_mut(|d| d.insert_temp(key, search.to_owned()));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(label: &str, detail: &str) -> Entry {
        Entry {
            label: label.into(),
            detail: detail.into(),
            ..Default::default()
        }
    }

    const WORDS: Words = Words {
        one: "assembly",
        many: "assemblies",
    };

    /// Every word of the search, capitals or not, anywhere in the label or
    /// the detail; an empty search shows everything.
    #[test]
    fn the_search_matches_words_anywhere_case_ignored() {
        let list = [
            e("I-220 — Example 220 kV suspension", "suspension, 3.0 m"),
            e("V-380 — Two strings to one clamp", "suspension, 4.2 m"),
            e("DE-220 — Dead end", "tension, 3.4 m"),
        ];
        let line = |q| shown(q, &list).0;
        assert_eq!(line(""), vec![0, 1, 2]);
        assert_eq!(line("   "), vec![0, 1, 2]);
        assert_eq!(line("220"), vec![0, 2]);
        assert_eq!(line("SUSP"), vec![0, 1]);
        assert_eq!(line("clamp v-38"), vec![1]);
        assert_eq!(line("tension 3.4"), vec![2]);
        assert_eq!(line("dead 380"), Vec::<usize>::new());
        assert_eq!(line("xyz"), Vec::<usize>::new());
        assert_eq!(count_words("", &list, WORDS), "3 assemblies");
        assert_eq!(count_words("220", &list, WORDS), "2 of 3 shown");
    }

    /// The entries the line worked on does not use: not listed until a
    /// search finds them, then after the line's; the count says so.
    #[test]
    fn other_lines_entries_only_by_search_and_after() {
        let mut list = vec![
            e("I-220 — suspension", "suspension, 3.0 m"),
            e("I-110 — suspension", "suspension, 1.4 m"),
            e("I-221 — suspension", "suspension, 3.1 m"),
        ];
        list[1].other = Some("used by route B".into());
        assert_eq!(shown("", &list), (vec![0, 2], vec![]));
        assert_eq!(shown("suspension", &list), (vec![0, 2], vec![1]));
        assert_eq!(shown("110", &list), (vec![], vec![1]));
        assert_eq!(
            count_words("", &list, WORDS),
            "2 of the line's assemblies; other lines only by search"
        );
        assert_eq!(
            count_words("susp", &list, WORDS),
            "2 of the line's 2, 1 of 1 of other lines"
        );
    }
}
