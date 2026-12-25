// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The list a cross-section is picked from (2026-12-25). Of a short library
//! a plain list; of a long one (more than [`MANY`]) a list with a search
//! above it and a heading per shape. Within a shape the order is the
//! library's: the files by name, each as it is written.

use eframe::egui;

/// Up to so many: a plain list.
pub const MANY: usize = 20;

/// A cross-section to choose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    /// Its id.
    pub id: String,
    /// What the list shows (empty: the id).
    pub text: String,
    /// Its name: on hover, and searched.
    pub name: String,
    /// The heading it stands under.
    pub group: &'static str,
}

impl Choice {
    fn text(&self) -> &str {
        match self.text.as_str() {
            "" => &self.id,
            t => t,
        }
    }

    /// Whether `search` finds it by its id, text, name or heading.
    fn found(&self, search: &str) -> bool {
        finds(search, &[&self.id, &self.text, &self.name], self.group)
    }
}

/// Whether `search` finds a cross-section: every word is in one of its
/// `names` or in `more`, and the sizes typed are those of one of its names,
/// in their order (`180 18` is L180x18, not L180x16 for the 18 in 180).
/// The last size may be typed in part.
pub fn finds(search: &str, names: &[&str], more: &str) -> bool {
    let search = search.to_lowercase();
    let (named, more) = (names.join(" ").to_lowercase(), more.to_lowercase());
    let mut sized = Vec::new();
    // (`l100`: the name's first size; `100` any.)
    let mut first_too = false;
    for w in search.split_whitespace() {
        let size = w.trim_start_matches(|c: char| c.is_alphabetic());
        let letters = &w[..w.len() - size.len()];
        let is_size = size.starts_with(|c: char| c.is_ascii_digit())
            && size
                .chars()
                .all(|c| c.is_ascii_digit() || ".x×".contains(c));
        if named.contains(w) || (is_size && letters.is_empty()) {
            sized.push(w);
            first_too |= is_size && !letters.is_empty();
        } else if more.contains(w) {
            // (A steel's `s355-t16` is a word, no size.)
        } else if is_size && named.contains(letters) {
            sized.push(size);
            first_too = true;
        } else {
            return false;
        }
    }
    let sizes = numbers(&sized.join(" "));
    let Some((last, before)) = sizes.split_last() else {
        return true;
    };
    names.iter().any(|name| {
        let theirs = numbers(name);
        if first_too && !(theirs.first()).is_some_and(|n| n.starts_with(sizes[0].as_str())) {
            return false;
        }
        let mut left = theirs.iter();
        // (`168` finds 168.3.)
        before.iter().all(|s| {
            left.any(|n| {
                n.strip_prefix(s.as_str())
                    .is_some_and(|r| r.is_empty() || r.starts_with('.'))
            })
        }) && left.any(|n| n.starts_with(last.as_str()))
    })
}

/// The numbers in `text` in their order, one said twice in a row once
/// (`L 180 x 180 x 18`: 180, 18).
fn numbers(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|n| n.trim_matches('.').to_owned())
        .filter(|n| !n.is_empty())
        .collect();
    out.dedup();
    out
}

/// The heading of a shape, as files name it.
pub fn heading(shape: &str) -> &'static str {
    match shape {
        "equal_angle" => "equal angles",
        "unequal_angle" => "unequal angles",
        "channel" => "channels",
        "i_section" => "I and H sections",
        "rectangular_hollow" => "rectangular tubes",
        "circular_hollow" => "round tubes",
        "round_bar" => "round bars",
        "polygonal_hollow" => "pole shafts",
        "double_angle" | "star_angle" | "cross_angle" | "double_channel" => "built-up members",
        _ => "others",
    }
}

/// The choices found, by heading in the order they first appear.
pub fn grouped<'a>(all: &'a [Choice], search: &str) -> Vec<(&'static str, Vec<&'a Choice>)> {
    let mut out: Vec<(&'static str, Vec<&Choice>)> = Vec::new();
    for c in all.iter().filter(|c| c.found(search)) {
        match out.iter_mut().find(|(g, _)| *g == c.group) {
            Some((_, l)) => l.push(c),
            None => out.push((c.group, vec![c])),
        }
    }
    out
}

/// The list as a drop-down showing `shown`: the id picked now, if one was
/// (`none`: the words of the entry for none, whose id is empty). `now` is
/// highlighted.
pub fn pick(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    (now, shown): (&str, &str),
    width: Option<f32>,
    none: Option<&str>,
    all: &[Choice],
) -> (Option<String>, egui::Response) {
    let long = all.len() > MANY;
    let id = ui.make_persistent_id(("section-picker", &salt));
    let mut combo = egui::ComboBox::from_id_salt(salt).selected_text(shown);
    if let Some(w) = width {
        combo = combo.width(w);
    }
    if long {
        combo = combo
            .height(440.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    }
    let mut picked = None;
    let r = combo.show_ui(ui, |ui| {
        let row = |ui: &mut egui::Ui, id: &str, text: &str, name: &str| {
            let mut r = ui.selectable_label(id == now, text);
            if !name.is_empty() {
                r = r.on_hover_text(name);
            }
            r.clicked().then(|| id.to_owned())
        };
        if !long {
            if let Some(n) = none {
                picked = row(ui, "", n, "");
            }
            for c in all {
                picked = picked.take().or(row(ui, &c.id, c.text(), &c.name));
            }
            return;
        }
        ui.set_min_width(230.0);
        let opened = ui.data(|d| d.get_temp::<String>(id));
        let mut search = opened.clone().unwrap_or_default();
        let field = ui.add(
            egui::TextEdit::singleline(&mut search)
                .hint_text("Search: size, name, shape")
                .desired_width(f32::INFINITY),
        );
        if opened.is_none() {
            field.request_focus();
        }
        let found = grouped(all, &search);
        let n: usize = found.iter().map(|g| g.1.len()).sum();
        ui.weak(format!("{n} of {}", all.len()));
        egui::ScrollArea::vertical()
            .id_salt("section-picker-list")
            .max_height(360.0)
            .show(ui, |ui| {
                if let Some(t) = none {
                    picked = row(ui, "", t, "");
                }
                for (group, list) in &found {
                    ui.weak(format!("{group} ({})", list.len()));
                    for c in list {
                        picked = picked.take().or(row(ui, &c.id, c.text(), &c.name));
                    }
                }
            });
        ui.data_mut(|d| d.insert_temp(id, search));
        if picked.is_some() {
            ui.close();
        }
    });
    if r.inner.is_none() {
        // (Closed: the next search starts empty.)
        ui.data_mut(|d| d.remove::<String>(id));
    }
    (picked.filter(|p| p != now), r.response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn choices(files: &[&str]) -> Vec<Choice> {
        let at = ohl_core::files::shipped_library("start/sections");
        let of = |f: &&str| {
            ohl_sections::SectionLibrary::load(&at.join(f))
                .unwrap()
                .sections
        };
        (files.iter().flat_map(of))
            .map(|s| Choice {
                id: s.id.clone(),
                name: s.name.clone(),
                group: heading(s.shape.as_str()),
                ..Choice::default()
            })
            .collect()
    }

    /// Under a heading per shape, the smaller before the larger, found by
    /// the words of a size.
    #[test]
    fn a_long_library_is_grouped_ordered_and_searched() {
        let all = choices(&[
            "european-channels.ohlsec",
            "european-equal-angles.ohlsec",
            "european-round-tubes.ohlsec",
            "european-unequal-angles.ohlsec",
        ]);
        assert_eq!(all.len(), 23 + 55 + 198 + 37);
        let by = grouped(&all, "");
        let heads: Vec<_> = by.iter().map(|g| (g.0, g.1.len())).collect();
        assert_eq!(
            heads,
            [
                ("channels", 23),
                ("equal angles", 55),
                ("round tubes", 198),
                ("unequal angles", 37)
            ]
        );
        // (By their numbers: L20x3 before L100x10, not by letters.)
        for (g, list) in &by {
            let size = |c: &Choice| -> Vec<f64> {
                let text = c.id.trim_start_matches(|x: char| x.is_ascii_alphabetic());
                text.split('x').map(|n| n.parse().unwrap()).collect()
            };
            let family =
                |c: &Choice| c.id[..c.id.find(|x: char| x.is_ascii_digit()).unwrap()].len();
            let mut last: Option<&&Choice> = None;
            for c in list {
                if let Some(l) = last.filter(|l| l.id[..family(l)] == c.id[..family(c)]) {
                    assert!(size(l) < size(c), "{g}: {} before {}", l.id, c.id);
                }
                last = Some(c);
            }
        }
        let one = |s: &str| {
            let g = grouped(&all, s);
            g.iter()
                .flat_map(|g| g.1.iter().map(|c| c.id.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(one("l100x10"), ["L100x10", "L100x50x10"]);
        assert_eq!(one("equal L200 24"), ["L200x24"]);
        assert_eq!(one("CHS168.3 10"), ["CHS168.3x10"]);
        assert_eq!(one("180 18"), ["L180x18"]);
        assert_eq!(one("l 180x180x18"), one("180 18"));
        assert_eq!(one("l180x180x18"), one("180 18"));
        assert_eq!(one("equal l20 3"), ["L20x3"]);
        assert!(one("168 10").contains(&"CHS168.3x10".to_owned()));
        assert!(one("l10").contains(&"L100x10".to_owned()), "half typed");
        assert!(one("nothing of this").is_empty());
        let steel = "s355-t16 equal_angle";
        assert!(finds("s355-t16 100 10", &["L100x10"], steel));
        assert!(!finds("s355-t40 100 10", &["L100x10"], steel));
    }

    /// Opened, searched and picked as a user does; a short library stays a
    /// plain list.
    #[test]
    fn a_cross_section_is_searched_and_picked() {
        let all = choices(&["european-equal-angles.ohlsec", "european-channels.ohlsec"]);
        let short = all[..5].to_vec();
        let ui = move |ui: &mut egui::Ui, now: &mut (String, bool)| {
            let list = if now.1 { &all } else { &short };
            let shown = if now.0.is_empty() {
                "—"
            } else {
                now.0.as_str()
            }
            .to_owned();
            let none = Some("— (a stick)");
            if let (Some(p), _) = pick(ui, "s", (&now.0.clone(), &shown), None, none, list) {
                now.0 = p;
            }
        };
        let mut h = Harness::new_ui_state(ui, (String::new(), true));
        h.get_by_value("—").click();
        h.run();
        h.get_by_label("78 of 78");
        h.get_by_label("equal angles (55)");
        let field = h.get_by_role(egui::accesskit::Role::TextInput);
        field.type_text("180 18");
        h.run();
        h.get_by_label("1 of 78");
        h.get_by_label("L180x18").click();
        h.run();
        assert_eq!(h.state().0, "L180x18");
        assert!(h.query_by_label("1 of 78").is_none(), "closed");
        h.state_mut().1 = false;
        h.run();
        h.get_by_value("L180x18").click();
        h.run();
        assert!(h.query_by_role(egui::accesskit::Role::TextInput).is_none());
        h.get_by_label("L25x3").click();
        h.run();
        assert_eq!(h.state().0, "L25x3");
    }
}
