// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tool **Start from a copy**: another structure's foundation, or any
//! file of a foundation, taken as the beginning of a new one. Always a copy
//! in no file yet, never the file itself. What was tested, reported or
//! recorded where the other one stands is no value of this place: the copy
//! has it as still to be confirmed, never more surely than that.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui::{Key, Modifiers};
use ohl_foundation_model::foundation::FoundationType;
use ohl_ui::messages::error_label;
use ohl_ui::tool_window::{self, Keys, Pressed};

use crate::adding::unfit_table;
use crate::edit::text_field;
use crate::files::{FOUNDATIONS, name};
use crate::forms::to_confirm;
use crate::pages::{Then, Which};
use crate::panel::{FoundationPanel, Host};
use crate::picked::{Picked, below};
use crate::tree;

/// Its name.
pub const START_FROM_A_COPY: &str = "Start from a copy";

/// Its section of the user guide.
pub const COPY_GUIDE: (&str, &str) = ("user-guide/foundations-app", "start-from-a-copy");

const INTRO: &str = "Takes a copy of another foundation, to be changed for this structure. The other one's \
     file stays as it is.";
const MORE: &str = "Offered: the foundations beside this structure, in Foundations there, and where the \
     last ones were picked, with the structures that stand on them as far as the line or this \
     computer knows. The one picked is drawn blue under this structure's feet. The copy keeps all \
     measures, bars and notes. Its id is a new one. Where its measures are from says: copy of the \
     other one. Values tested, reported or recorded where the other one stands are not this \
     place's: they are marked as still to be confirmed. It is in no file before Save.";

/// Rows seen at once, px.
const HIGH: f32 = 190.0;

/// A foundation that can be copied.
struct Source {
    path: PathBuf,
    /// Its id and its name (empty: none).
    id: String,
    called: String,
    /// The structures that stand on it, as far as known.
    under: Vec<String>,
    /// Why no copy of it can stand here.
    why_not: Option<String>,
}

/// A copy about to be taken.
pub(crate) struct Copying {
    sources: Vec<Source>,
    /// What the rows are looked for by.
    find: String,
    picked: Option<Picked<FoundationType>>,
    /// The id the copy gets.
    id: String,
}

/// What the file at `path` says of itself, for a structure on `feet`.
fn source(path: &Path, under: Vec<String>, feet: &[[f64; 3]]) -> Source {
    let read = std::fs::read_to_string(path).map_err(|e| e.to_string());
    let read = read.and_then(|t| {
        let t = t.strip_prefix('\u{feff}').unwrap_or(&t);
        t.parse::<toml::Table>().map_err(|e| e.to_string())
    });
    let word = |t: &toml::Table, key: &str| {
        let word = t.get(key).and_then(toml::Value::as_str);
        word.unwrap_or_default().trim().to_owned()
    };
    let (id, called, why_not) = match &read {
        Ok(t) => {
            let shape = ["embedded", "block", "footing", "slab"];
            let shape = shape.into_iter().find(|s| t.contains_key(*s));
            let why = match shape {
                Some(s) => unfit_table(s, t.contains_key("frame"), feet),
                None => Some("It has no shape".to_owned()),
            };
            (word(t, "id"), word(t, "name"), why)
        }
        Err(e) => (
            String::new(),
            String::new(),
            Some(format!("It does not read: {e}")),
        ),
    };
    Source {
        path: path.to_owned(),
        id,
        called,
        under,
        why_not,
    }
}

impl Source {
    /// Whether `find` (in small letters) is in what is known of it.
    fn has(&self, find: &str) -> bool {
        let own = [name(&self.path), self.id.clone(), self.called.clone()];
        (own.iter().chain(&self.under)).any(|w| w.to_lowercase().contains(find))
    }

    /// The structures on it, in short.
    fn under(&self) -> String {
        const SOME: usize = 3;
        let shown = &self.under[..self.under.len().min(SOME)];
        let more = self.under.len() - shown.len();
        match (shown.len(), more) {
            (0, _) => String::new(),
            (_, 0) => format!("under {}", shown.join(", ")),
            _ => format!("under {} and {more} more", shown.join(", ")),
        }
    }
}

/// The ways to all values at and below `t` whose `origin` says that somebody
/// looked at them where the foundation stands.
fn looked_at(t: &toml::Table, way: &str, out: &mut Vec<String>) {
    for (key, v) in t {
        let here = below(way, key);
        match v {
            toml::Value::String(o) if key == "origin" && !to_confirm(o) => out.push(here),
            toml::Value::Table(t) => looked_at(t, &here, out),
            toml::Value::Array(rows) => {
                for (k, row) in rows.iter().enumerate() {
                    if let toml::Value::Table(t) = row {
                        looked_at(t, &below(&here, k), out);
                    }
                }
            }
            _ => {}
        }
    }
}

/// What such a value is for another place: the concrete of a frame's beams an
/// assumption, the ground's that of a profile elsewhere.
fn elsewhere(way: &str) -> &'static str {
    if way.starts_with("frame.") {
        "assumed"
    } else {
        "map"
    }
}

/// A copy of `from` with the id `id`: in no file, and how many of its values
/// are to be confirmed now that were not.
fn copy_of(
    from: &Picked<FoundationType>,
    id: &str,
) -> Result<(Picked<FoundationType>, usize), String> {
    let path = from.doc.path().ok_or("it is in no file")?;
    let mut text =
        (from.doc.plain().parse::<toml_edit::DocumentMut>()).map_err(|e| e.to_string())?;
    let mut ways = Vec::new();
    looked_at(
        from.values.as_ref().ok_or("it does not read")?,
        "",
        &mut ways,
    );
    for way in &ways {
        tree::set(&mut text, way, elsewhere(way).into())?;
    }
    let word = |key: &str| {
        let word = from.value(key).and_then(toml::Value::as_str);
        word.unwrap_or_default().trim().to_owned()
    };
    let (its, drawing) = (word("id"), word("source"));
    let its = if its.is_empty() { name(path) } else { its };
    let drawing = if drawing.is_empty() {
        format!("copy of {its}")
    } else {
        format!("copy of {its} ({drawing})")
    };
    tree::set(&mut text, "source", drawing.as_str().into())?;
    tree::set(&mut text, "id", "".into())?;
    let mut p = Picked::copy(text.to_string(), path.to_owned());
    (p.doc).edit(START_FROM_A_COPY, None, |d| tree::set(d, "id", id.into()))?;
    p.follow();
    Ok((p, ways.len()))
}

impl Copying {
    /// Why no copy can be taken yet.
    fn why_not(&self) -> Option<String> {
        let Some(p) = &self.picked else {
            return Some("Pick the foundation to copy first".to_owned());
        };
        if let Err(e) = &p.read {
            return Some(format!("It cannot be copied: {e}"));
        }
        let id = self.id.trim();
        if id.is_empty() {
            return Some("Still needed: the id of the copy".to_owned());
        }
        let other = self.sources.iter().find(|s| s.id == id)?;
        Some(format!(
            "{id} is the id of {} already: another one",
            name(&other.path)
        ))
    }

    /// The one picked, drawn under the feet.
    pub fn ghost(&self) -> Option<FoundationType> {
        self.picked.as_ref()?.shown().cloned()
    }

    /// Picks the source at `k`; `near`: the structure's folder.
    fn pick(&mut self, k: usize, near: Option<&Path>) {
        let mut p = Picked::open(self.sources[k].path.clone());
        p.look(near);
        self.picked = Some(p);
    }
}

impl FoundationPanel {
    /// Opens the tool Start from a copy.
    pub fn start_from_a_copy(&mut self, host: &Host) {
        if host.feet.is_empty() {
            return;
        }
        self.close_tools();
        let stands = (host.stands)();
        let files = self.settings.offered(host.dir, FOUNDATIONS);
        let mut sources: Vec<Source> = (files.iter())
            .map(|f| source(f, self.settings.others(f, &self.place), &host.feet))
            .collect();
        for s in &mut sources {
            // (The line's word goes before what this computer remembers.)
            let on_it = stands.iter().filter(|(_, id)| *id == s.id);
            let on_it: Vec<String> = on_it.map(|(structure, _)| structure.clone()).collect();
            if !on_it.is_empty() {
                s.under = on_it;
            }
        }
        // Those under other structures first.
        sources.sort_by_key(|s| s.under.is_empty());
        self.copying = Some(Copying {
            sources,
            find: String::new(),
            picked: None,
            id: String::new(),
        });
    }

    /// Whether the tool is open.
    pub fn is_copying(&self) -> bool {
        self.copying.is_some()
    }

    /// The copy put in place of the foundation picked.
    pub(crate) fn take_copy(&mut self) {
        let Some(mut c) = self.copying.take() else {
            return;
        };
        let Some(from) = &mut c.picked else { return };
        // (Saved a moment ago, it may be.)
        from.look(self.dir.as_deref());
        match copy_of(from, c.id.trim()) {
            Ok((p, confirm)) => {
                let file = from.doc.path().map(name).unwrap_or_default();
                let more = match confirm {
                    0 => String::new(),
                    1 => ". One origin was of the other place: to be confirmed for this one"
                        .to_owned(),
                    n => format!(
                        ". {n} origins were of the other place: to be confirmed for this one"
                    ),
                };
                self.foundation = Some(p);
                self.page = crate::pages::Page::Foundation;
                self.keep();
                self.said = Some((
                    format!("A copy of {file}, in no file yet; {file} stays as it is{more}"),
                    false,
                ));
            }
            Err(e) => self.said = Some((format!("Not copied: {e}"), true)),
        }
    }

    /// The tool's window.
    pub(crate) fn copying_ui(&mut self, ctx: &egui::Context, host: &Host, view: egui::Rect) {
        const WIDE: f32 = 420.0;
        // (Its question first.)
        if self.ask.is_some() {
            return;
        }
        let Some(c) = &mut self.copying else { return };
        let mut pressed = None;
        let mut pick = None;
        egui::Window::new(START_FROM_A_COPY)
            .id(egui::Id::new("foundation-copying"))
            .collapsible(false)
            .resizable(false)
            .default_pos(view.left_top() + egui::vec2(60.0, 120.0))
            .default_width(WIDE)
            .show(ctx, |ui| {
                ui.set_max_width(WIDE);
                tool_window::intro(ui, INTRO, MORE, "foundation-copying", || {
                    (host.guide)(COPY_GUIDE)
                });
                ui.horizontal(|ui| {
                    let help = "By file, id, name, or a structure that stands on it";
                    text_field(ui, "Find", help, &mut c.find, "all", 200.0);
                    if ui
                        .button("Other file\u{2026}")
                        .on_hover_text("An .ohlfo file from anywhere")
                        .clicked()
                        && let Some(f) = rfd::FileDialog::new()
                            .add_filter("Foundation", &[FOUNDATIONS])
                            .pick_file()
                    {
                        let k = c.sources.iter().position(|s| s.path == f);
                        pick = Some(k.unwrap_or_else(|| {
                            c.sources.push(source(&f, Vec::new(), &host.feet));
                            c.sources.len() - 1
                        }));
                    }
                });
                let find = c.find.trim().to_lowercase();
                let now = c.picked.as_ref().and_then(|p| p.doc.path());
                egui::ScrollArea::vertical()
                    .max_height(HIGH)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut any = false;
                        for (k, s) in c.sources.iter().enumerate().filter(|(_, s)| s.has(&find)) {
                            any = true;
                            ui.horizontal(|ui| {
                                let on = now == Some(&s.path);
                                let r = ui.add_enabled(
                                    s.why_not.is_none(),
                                    egui::RadioButton::new(on, name(&s.path)),
                                );
                                let tip = format!("{}\n{}", s.called, s.path.display());
                                let r = r.on_hover_text(tip.trim()).on_disabled_hover_text(
                                    s.why_not.as_deref().unwrap_or_default(),
                                );
                                if r.clicked() {
                                    pick = Some(k);
                                }
                                if !s.under.is_empty() {
                                    ui.weak(s.under()).on_hover_text(s.under.join(", "));
                                }
                            });
                        }
                        if !any {
                            ui.weak("None found");
                        }
                    });
                ui.horizontal(|ui| {
                    let help = "A short name of its own (S12-pad): results, reports and the line \
                                name it so. No other foundation offered here may have it";
                    text_field(ui, "Id of the copy", help, &mut c.id, "needed", 160.0);
                });
                let why = c.why_not();
                if let Some(why) = why
                    .as_ref()
                    .filter(|_| c.picked.is_some() && !c.id.trim().is_empty())
                {
                    error_label(ui, why);
                }
                let ready = why.is_none();
                pressed = tool_window::buttons(ui, "Copy", ready, why.as_deref(), Keys::Both);
                if !egui::Popup::is_any_open(ui.ctx()) {
                    let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
                    if key(Key::Escape) {
                        pressed = Some(Pressed::Cancel);
                    } else if ready && key(Key::Enter) {
                        pressed = Some(Pressed::Action);
                    }
                }
            });
        if let Some(k) = pick {
            c.pick(k, host.dir);
            ctx.request_repaint();
        }
        match pressed {
            Some(Pressed::Action) => self.leave(Which::Foundation, Then::Copy),
            Some(Pressed::Cancel) => self.copying = None,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(name: &str) -> PathBuf {
        let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
        all.join(name)
    }

    /// Every example: a copy is in no file, has the id given, says of what it
    /// is one, and all else is as it was; the file itself is not touched.
    #[test]
    fn a_copy_is_the_same_under_another_id() {
        let mut seen = 0;
        for f in std::fs::read_dir(example("")).unwrap().flatten() {
            let path = f.path();
            if path.extension().is_none_or(|e| e != FOUNDATIONS) {
                continue;
            }
            let before = std::fs::read_to_string(&path).unwrap();
            let from = Picked::<FoundationType>::open(path.clone());
            let id = from.value("id").unwrap().as_str().unwrap().to_owned();
            let (mut p, confirm) = copy_of(&from, "mine").unwrap();
            assert!(p.read.is_ok(), "{path:?}: {:?}", p.read);
            assert!(p.doc.path().is_none() && p.unsaved());
            assert_eq!(p.value("id").unwrap().as_str(), Some("mine"));
            let said = p.value("source").unwrap().as_str().unwrap();
            assert!(said.starts_with(&format!("copy of {id}")), "{said}");
            let rest = |p: &Picked<FoundationType>| {
                let mut v = p.values.clone().unwrap();
                v.remove("id");
                v.remove("source");
                // (That of the beams' concrete is the other place's.)
                if let Some(toml::Value::Table(f)) = v.get_mut("frame") {
                    f.remove("origin");
                }
                v
            };
            assert_eq!(rest(&p), rest(&from), "{path:?}");
            let of_beams = p.value("frame.origin").and_then(toml::Value::as_str);
            assert_eq!(confirm, usize::from(of_beams.is_some()));
            assert!(of_beams.is_none_or(|o| o == "assumed"), "{path:?}");
            // The entries it names are looked for where it comes from.
            assert_eq!(p.looked.taken.len(), from.looked.taken.len(), "{path:?}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
            // Undone, it has no id: never the other one's.
            p.doc.undo();
            p.follow();
            assert_eq!(p.value("id").unwrap().as_str(), Some(""));
            seen += 1;
        }
        assert!(seen > 5);
    }

    /// What was looked at where the other one stands is to be confirmed here.
    #[test]
    fn what_was_tested_elsewhere_is_to_be_confirmed() {
        let text = std::fs::read_to_string(example("pad-on-micropiles.ohlfo")).unwrap();
        let text = (text.replace("origin = \"assumed\"", "origin = \"report\"")).replace(
            "weight = \"17 kN/m3\"",
            "weight = { value = \"17 kN/m3\", origin = \"test\", source = \"pit 4\" }",
        );
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-copy-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tested.ohlfo");
        std::fs::write(&path, text).unwrap();
        let from = Picked::<FoundationType>::open(path);
        assert!(from.read.is_ok(), "{:?}", from.read);
        assert!(from.read.as_ref().unwrap().to_confirm().is_empty());
        let (p, n) = copy_of(&from, "mine").unwrap();
        assert_eq!(n, 2);
        let word = |way: &str| p.value(way).unwrap().as_str().unwrap().to_owned();
        assert_eq!(word("footing.fill.origin"), "map");
        assert_eq!(word("footing.fill.weight.origin"), "map");
        assert_eq!(word("footing.fill.weight.source"), "pit 4");
        assert_eq!(word("footing.fill.weight.value"), "17 kN/m3");
        assert_eq!(p.read.as_ref().unwrap().to_confirm().len(), 3);
        std::fs::remove_dir_all(&dir).ok();
    }
}
