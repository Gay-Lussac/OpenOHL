// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Lists of a height the user drags, and the notes of a result in one
//! (2026-12-26).
//!
//! [`short_notes`] (2026-12-29): the headings with their numbers, in red; a
//! click opens one to a short line per note, a click on that its long text.
//! With more than [`FEW`] red lines those not on the safe side stand under
//! what they are about. The headings and the short lines are made by
//! [`ohl_document::notes`]; which notes are red is the caller's to say.
//!
//! **A red line never lies hidden below the edge of its box**: the headings
//! stand the worst first; when the red lines do not all fit, one in red above
//! the box says how many there are.

use eframe::egui;
use ohl_document::notes::{Category, Entry, Group, Heading, Parts, Told, Weight};

/// The height a list of a check window starts with, px (before: 220–360);
/// [`list`] lets the user change it.
pub const LIST_HEIGHT: f32 = 320.0;

/// The smallest height a [`list`] is dragged to, px.
const LIST_MIN: f32 = 60.0;

/// The accessible name of the handle under a [`list`] (for screen readers
/// and tests).
pub const LIST_HANDLE: &str = "Drag to make the list taller or shorter";

/// The memory key of a list's height.
fn list_key(id: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::new(("check-list-height", id))
}

/// The height list `id` is shown at: as the user dragged it this session,
/// else `default`.
pub fn list_height(
    ctx: &egui::Context,
    id: impl std::hash::Hash + std::fmt::Debug,
    default: f32,
) -> f32 {
    ctx.data(|d| d.get_temp::<f32>(list_key(id)))
        .unwrap_or(default)
}

/// A list of a window (decided 2026-10-27): `scroll` (its scroll
/// area, as the window builds it) at most `default` px high, or as high
/// as the user dragged the handle under it — remembered per list (`id`)
/// for the session, docked or floating. A list shorter than its height
/// takes only its own.
pub fn list<R>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    default: f32,
    scroll: egui::ScrollArea,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let height = list_height(ui.ctx(), id, default);
    let out = scroll.max_height(height).show(ui, add);
    list_handle(ui, id, height, out.inner_rect.width());
    out.inner
}

/// How a note of [`short_notes`] is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tone {
    /// Something not checked, not on the safe side, over a limit: red.
    Red,
    /// To be known before the result is used: the warning colour.
    Warning,
    /// A plain line.
    Plain,
    /// A greyed line.
    Weak,
}

/// `notes` with their `tone`, for [`short_notes`]: the red ones first,
/// then those in the warning colour, then the rest, each group in the order
/// the notes came in.
pub fn toned<S: AsRef<str>>(
    notes: impl IntoIterator<Item = S>,
    tone: impl Fn(&str) -> Tone,
) -> Vec<(Tone, String)> {
    let mut out: Vec<(Tone, String)> = notes
        .into_iter()
        .map(|n| (tone(n.as_ref()), n.as_ref().to_owned()))
        .collect();
    out.sort_by_key(|(tone, _)| *tone);
    out
}

/// The line above a [`short_notes`] box whose red lines do not all fit.
fn red_words(n: usize) -> String {
    format!("{n} note{} in red, scroll", if n == 1 { "" } else { "s" })
}

pub use ohl_document::notes::FEW;

/// The buttons over [`short_notes`].
pub const OPEN_ALL: &str = "Open all";
/// The same once everything is open.
pub const CLOSE_ALL: &str = "Close all";
/// Copies every note whole.
pub const COPY_ALL: &str = "Copy all";

/// A list of notes under its headings, made once and kept while it is shown.
struct Shown {
    headings: Vec<Heading>,
    /// Of each heading's groups' entries the name its being open is kept under
    /// ([`kept_names`]).
    names: Vec<Vec<Vec<String>>>,
}

#[derive(Default)]
struct Grouping;

impl From<Tone> for Weight {
    fn from(tone: Tone) -> Self {
        match tone {
            Tone::Red => Self::Red,
            Tone::Warning => Self::Warning,
            Tone::Plain | Tone::Weak => Self::Plain,
        }
    }
}

/// What [`short_notes`] shows.
pub trait Line: std::hash::Hash {
    /// The note, with what is known of it besides its words.
    fn told(&self) -> Told<'_>;
}

impl Line for (Tone, String) {
    fn told(&self) -> Told<'_> {
        Told::new(self.0.into(), &self.1)
    }
}

/// A note put together of several parts, or of a category known from more than
/// its words.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Note {
    /// How it is written.
    pub tone: Tone,
    /// The whole text.
    pub text: String,
    /// [`Told::category`].
    pub category: Option<Category>,
    /// What it is put together of: what its short line begins with, what it
    /// says, where ([`Told::parts`]).
    pub parts: Option<[String; 3]>,
}

impl Line for Note {
    fn told(&self) -> Told<'_> {
        Told {
            category: self.category,
            parts: (self.parts.as_ref()).map(|[of, what, place]| Parts { of, what, place }),
            ..Told::new(self.tone.into(), &self.text)
        }
    }
}

impl<N: Line> egui::cache::ComputerMut<&[N], std::sync::Arc<Shown>> for Grouping {
    fn compute(&mut self, notes: &[N]) -> std::sync::Arc<Shown> {
        let told: Vec<Told> = notes.iter().map(Line::told).collect();
        let headings = ohl_document::notes::headings_of(&told);
        let names = (headings.iter())
            .map(|h| h.groups.iter().map(|g| kept_names(&g.entries)).collect())
            .collect();
        std::sync::Arc::new(Shown { headings, names })
    }
}

type Kept = egui::cache::FrameCache<std::sync::Arc<Shown>, Grouping>;

/// The names under which it is kept that the notes of a group are open: their
/// short lines without the numbers, so that a note opened stays open after a
/// new run whose numbers are others; the second of the same name its number.
fn kept_names(entries: &[Entry]) -> Vec<String> {
    let mut seen = std::collections::HashMap::new();
    (entries.iter())
        .map(|e| {
            let number = |w: &&str| {
                w.chars().any(|c| c.is_ascii_digit()) && !w.chars().any(char::is_alphabetic)
            };
            let words: Vec<&str> = e.short.split(' ').filter(|w| !number(w)).collect();
            let name = words.join(" ");
            let n = seen
                .entry(name.clone())
                .and_modify(|n| *n += 1)
                .or_insert(0);
            format!("{name}#{n}")
        })
        .collect()
}

/// The texts [`short_notes`] painted in red in the pass given, for
/// [`crate::painted::Watch`].
#[derive(Clone, Default)]
pub(crate) struct RedLines {
    pub(crate) pass: u64,
    pub(crate) lines: std::collections::BTreeSet<String>,
}

pub(crate) fn red_lines() -> egui::Id {
    egui::Id::new("ohl-ui-red-lines")
}

/// `notes` in a [`list`]: at the start only their **headings** with their
/// numbers, the worst first, red where they hold red notes. A click opens one to
/// **one short line** per note, a click on that opens its long text under it, word
/// for word; another closes it (several can be open). With more than [`FEW`] red
/// lines the heading of those not on the safe side is open and shows what they
/// are about, each closed, with its number. A single note is its short line alone, and
/// plain notes alone stand without a heading, under the caller's. The same said of
/// several objects is one line that names them. Over the box **Open all** and **Copy
/// all**; when a red line lies below its edge, how many notes are red. What was
/// opened stays so, also after a new run.
pub fn short_notes(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    default: f32,
    notes: &[impl Line],
) {
    if notes.is_empty() {
        return;
    }
    let shown = ui.memory_mut(|m| m.caches.cache::<Kept>().get(notes).clone());
    let headings = &shown.headings;
    let groups = || headings.iter().flat_map(|h| &h.groups);
    let lines: usize = groups().map(|g| g.entries.len()).sum();
    let reds_shown: usize = (groups().filter(|g| g.category.is_red()))
        .map(|g| g.entries.len())
        .sum();
    // (Plain notes alone stand under the caller's heading.)
    let bare = lines == 1 || groups().all(|g| g.category == Category::Note);
    let many = reds_shown > FEW;
    let heading_key = |h: &Heading| egui::Id::new(("note-heading-open", id, h.title));
    let type_key = |g: &Group| egui::Id::new(("note-type-open", id, g.category));
    let entry_key = |g: &Group, name: &str| egui::Id::new(("note-open", id, g.category, name));
    let by_itself = |h: &Heading| many && h.has_types();

    let hidden = egui::Id::new(("check-notes-red-hidden", id));
    let below = ui.data(|d| d.get_temp::<bool>(hidden)).unwrap_or(false);
    let red_one = |n: &Told| (n.category).map_or(n.weight == Weight::Red, Category::is_red);
    let reds = notes.iter().map(Line::told).filter(red_one).count();
    if lines > 1 || (below && reds > 0) {
        ui.horizontal(|ui| {
            if lines > 1 {
                // Every line that opens, and whether it is open at the start.
                let mut keys: Vec<(egui::Id, bool)> = Vec::new();
                for (h, names) in headings.iter().zip(&shown.names) {
                    if !bare {
                        keys.push((heading_key(h), by_itself(h)));
                    }
                    for (g, names) in h.groups.iter().zip(names) {
                        if by_itself(h) && !bare {
                            keys.push((type_key(g), false));
                        }
                        keys.extend(names.iter().map(|n| (entry_key(g, n), false)));
                    }
                }
                let all =
                    ui.data(|d| (keys.iter()).all(|(k, by)| d.get_temp::<bool>(*k).unwrap_or(*by)));
                let (words, tip) = match all {
                    true => (CLOSE_ALL, "As at the start"),
                    false => (OPEN_ALL, "The long text of every note"),
                };
                if ui.small_button(words).on_hover_text(tip).clicked() {
                    ui.data_mut(|d| {
                        for (k, by) in keys {
                            d.insert_temp(k, !all || by);
                        }
                    });
                }
                if (ui.small_button(COPY_ALL))
                    .on_hover_text("Every note whole, to the clipboard")
                    .clicked()
                {
                    let all: Vec<&str> = notes.iter().map(|n| n.told().text).collect();
                    ui.ctx().copy_text(all.join("\n"));
                }
            }
            if below && reds > 0 {
                let red = ui.visuals().error_fg_color;
                ui.colored_label(red, egui::RichText::new(red_words(reds)).small());
            }
        });
    }

    let height = list_height(ui.ctx(), id, default);
    let mut painted = Vec::new();
    let out = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, true])
        .max_height(height)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let top = ui.cursor().top();
            // How far down the last red line ends, wherever it is scrolled.
            let mut end = 0.0_f32;
            for (h, names) in headings.iter().zip(&shown.names) {
                let mut indent = 0.0;
                if !bare {
                    let colour = colour_of(ui, h.groups[0].category);
                    let title = format!("{} ({})", h.title, h.count());
                    let (open, rect, line) =
                        fold_line(ui, heading_key(h), by_itself(h), &title, colour, indent);
                    if h.is_red() {
                        painted.push(line);
                        end = rect.bottom() - top;
                    }
                    if !open {
                        continue;
                    }
                    indent += STEP;
                }
                for (g, names) in h.groups.iter().zip(names) {
                    let mut indent = indent;
                    let colour = colour_of(ui, g.category);
                    let is_red = g.category.is_red();
                    if by_itself(h) && !bare {
                        let title = format!("{} ({})", g.category.title(), g.count());
                        let (open, rect, line) =
                            fold_line(ui, type_key(g), false, &title, colour, indent);
                        if is_red {
                            painted.push(line);
                            end = rect.bottom() - top;
                        }
                        if !open {
                            continue;
                        }
                        indent += STEP;
                    }
                    for (e, name) in g.entries.iter().zip(names) {
                        let short = match bare {
                            true => with_lead(g.category.lead(), &e.short),
                            false => e.short.clone(),
                        };
                        let (open, rect, line) =
                            fold_line(ui, entry_key(g, name), false, &short, colour, indent);
                        let mut last = rect;
                        if is_red {
                            painted.push(line);
                        }
                        if open {
                            let long = match g.category {
                                Category::Note => ui.visuals().weak_text_color(),
                                _ => colour,
                            };
                            for text in std::iter::once(e.text.clone()).chain(e.same_for()) {
                                last = ui
                                    .horizontal_top(|ui| {
                                        ui.add_space(indent + STEP);
                                        let t = egui::RichText::new(&text).small().color(long);
                                        ui.add(egui::Label::new(t).wrap()).rect
                                    })
                                    .inner;
                                if is_red {
                                    painted.push(text);
                                }
                            }
                            ui.add_space(3.0);
                        }
                        if is_red {
                            end = last.bottom() - top;
                        }
                    }
                }
            }
            end
        });
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| {
        let kept = d.get_temp_mut_or_default::<RedLines>(red_lines());
        if kept.pass != pass {
            *kept = RedLines {
                pass,
                ..Default::default()
            };
        }
        kept.lines.extend(painted);
    });
    list_handle(ui, id, height, out.inner_rect.width());
    let now = out.inner > out.inner_rect.height() + 1.0;
    if now != below {
        ui.data_mut(|d| d.insert_temp(hidden, now));
        ui.ctx()
            .request_discard("red notes below the edge of their box");
    }
}

/// How much farther in each level of [`short_notes`] stands, px.
const STEP: f32 = 14.0;

fn colour_of(ui: &egui::Ui, category: Category) -> egui::Color32 {
    match category {
        Category::Warning => ui.visuals().warn_fg_color,
        Category::Note => ui.visuals().text_color(),
        _ => ui.visuals().error_fg_color,
    }
}

/// `short` after `lead`: "Not on the safe side: the wire …".
fn with_lead(lead: &str, short: &str) -> String {
    let mut c = short.chars();
    match c.next() {
        Some(a) if !lead.is_empty() && lowered(short) => {
            format!("{lead}{}{}", a.to_lowercase(), c.as_str())
        }
        _ => format!("{lead}{short}"),
    }
}

/// Whether the first letter of a short line was made a capital, so that
/// after its lead it can be a small one: its first word is one of
/// the text, no name.
fn lowered(short: &str) -> bool {
    let mut words = short.split([' ', ':']);
    let first = words.next().unwrap_or_default();
    // ("A load case …", not "A at N1", "A 12".)
    if first == "A" {
        let next = words.next().unwrap_or_default();
        return next.chars().count() > 2 && next.chars().all(char::is_lowercase);
    }
    let mut c = first.chars();
    c.next().is_some_and(char::is_uppercase)
        && first.chars().count() > 1
        && c.all(|c| c.is_lowercase() || "'()".contains(c))
        && !short.starts_with(&format!("{first}:"))
}

/// A text that stands alone where there is no room for all of it (a cell of
/// a table): `short` on a line that a click opens to `whole`, each of its lines
/// under it, word for word, wrapped to the width there is. `short` alone when it is
/// all there is to say. Kept open by `id`, also after a new run.
pub fn opening(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    short: &str,
    whole: &[String],
    colour: egui::Color32,
) {
    ui.vertical(|ui| {
        if whole.iter().all(|w| w == short) {
            let t = egui::RichText::new(short).small().color(colour);
            ui.add(egui::Label::new(t).wrap());
            return;
        }
        let key = egui::Id::new(("opening-line", id));
        if fold_line(ui, key, false, short, colour, 0.0).0 {
            for text in whole {
                ui.horizontal_top(|ui| {
                    ui.add_space(STEP);
                    let t = egui::RichText::new(text).small().color(colour);
                    ui.add(egui::Label::new(t).wrap());
                });
            }
        }
    });
}

/// A line that opens and closes what is under it: whether it is open, where
/// it is and the text painted.
fn fold_line(
    ui: &mut egui::Ui,
    key: egui::Id,
    by_itself: bool,
    text: &str,
    colour: egui::Color32,
    indent: f32,
) -> (bool, egui::Rect, String) {
    let open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(by_itself);
    let line = format!("{} {text}", if open { "⏷" } else { "⏵" });
    let r = ui
        .horizontal_top(|ui| {
            ui.add_space(indent);
            let t = egui::RichText::new(&line).small().color(colour);
            ui.add(
                egui::Label::new(t)
                    .wrap()
                    .selectable(false)
                    .sense(egui::Sense::click()),
            )
        })
        .inner
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.clicked() {
        ui.data_mut(|d| d.insert_temp(key, !open));
        ui.ctx().request_repaint();
    }
    (open, r.rect, line)
}

/// A [`list`] of `rows` rows `row` px high, only those in view laid out
/// (hundreds stay quick): `add` gets the range in view.
pub fn list_rows(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    default: f32,
    scroll: egui::ScrollArea,
    row: f32,
    rows: usize,
    add: impl FnOnce(&mut egui::Ui, std::ops::Range<usize>),
) {
    let height = list_height(ui.ctx(), id, default);
    let out = scroll
        .max_height(height)
        .min_scrolled_height(height)
        .show_rows(ui, row, rows, add);
    list_handle(ui, id, height, out.inner_rect.width());
}

/// The grip under a [`list`] dragging its height.
fn list_handle(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    height: f32,
    inner_width: f32,
) {
    // The handle: a short grip across, the cursor saying it resizes; as
    // wide as the list (not the space left: a window sized to its content
    // would widen itself every frame and move its buttons).
    let width = inner_width.max(40.0);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, LIST_HANDLE));
    let r = r
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text(LIST_HANDLE);
    let colour = if r.hovered() || r.dragged() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    for dy in [-1.5, 1.5] {
        let y = rect.center().y + dy;
        ui.painter().line_segment(
            [
                egui::pos2(rect.center().x - 16.0, y),
                egui::pos2(rect.center().x + 16.0, y),
            ],
            egui::Stroke::new(1.0, colour),
        );
    }
    if r.dragged() {
        let dy = r.drag_delta().y;
        if dy != 0.0 {
            let new = (height + dy).max(LIST_MIN);
            ui.data_mut(|d| d.insert_temp(list_key(id), new));
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    /// Red first, then the warnings, then the rest, each as it came.
    #[test]
    fn the_red_notes_come_first_each_group_in_its_order() {
        let tone = |n: &str| match n.as_bytes()[0] {
            b'r' => Tone::Red,
            b'w' => Tone::Warning,
            _ => Tone::Plain,
        };
        let list = toned(["b", "w2", "r2", "a", "r1", "w1"], tone);
        let words: Vec<&str> = list.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!(words, ["r2", "r1", "w2", "w1", "b", "a"]);
    }

    /// The line above a box of notes counts the red ones when a red line of
    /// it lies below its edge, also once scrolled, and goes when all fit.
    #[test]
    fn red_notes_below_the_edge_are_counted() {
        let shown = |reds: usize| {
            let list: Vec<(Tone, String)> = (0..reds)
                .map(|k| (Tone::Red, format!("The file {k}{k} does not read")))
                .chain((0..30).map(|k| (Tone::Plain, format!("Plain {k}: defined so"))))
                .collect();
            let mut h = Harness::new_ui(move |ui| short_notes(ui, "red-notes", 80.0, &list));
            h.run();
            // (Closed, the headings fit.)
            assert!(h.query_by_label_contains("in red, scroll").is_none());
            h.get_by_label(OPEN_ALL).click();
            h.run();
            let before = h.query_by_label_contains("in red, scroll").is_some();
            h.get_by_label("Plain 29: defined so").scroll_to_me();
            h.run();
            let after = h.query_by_label_contains("in red, scroll").is_some();
            assert_eq!(before, after, "{reds}");
            before
        };
        assert!(!shown(0));
        assert!(shown(12));
        assert_eq!(red_words(12), "12 notes in red, scroll");
        assert_eq!(red_words(1), "1 note in red, scroll");
    }

    /// A note put together of parts stands in the category given, with where
    /// it is said after its short line; the text opened is the whole.
    #[test]
    fn a_note_of_parts_says_where() {
        use ohl_document::notes::About;
        let of = |category, what: &str, place: &str| Note {
            tone: Tone::Red,
            text: format!("Bearing: {what} [{place}]"),
            category: Some(category),
            parts: Some(["", what, place].map(str::to_owned)),
        };
        let list = vec![
            of(
                Category::Over,
                "the load is above what the ground holds",
                "foot A",
            ),
            of(
                Category::NotSafe(About::Methods),
                "NOT ON THE SAFE SIDE: the pad is taken as rigid. It bends",
                "all 4 feet",
            ),
        ];
        let mut h = Harness::new_ui(move |ui| short_notes(ui, "parts", 200.0, &list));
        h.run();
        h.get_by_label("⏵ Limits exceeded (1)").click();
        h.run();
        h.get_by_label("⏵ Not on the safe side (1)").click();
        h.run();
        h.get_by_label("⏵ The load is above what the ground holds (foot A)");
        h.get_by_label("⏵ The pad is taken as rigid (all 4 feet)")
            .click();
        h.run();
        h.get_by_label(
            "Bearing: NOT ON THE SAFE SIDE: the pad is taken as rigid. It bends [all 4 feet]",
        );
    }

    fn many() -> Vec<(Tone, String)> {
        let mut all: Vec<(Tone, String)> = (1..=4)
            .flat_map(|k| {
                [
                    (
                        Tone::Red,
                        format!("NOT ON THE SAFE SIDE: jumper way {k}{k} left out. Long {k}"),
                    ),
                    (
                        Tone::Red,
                        format!("NOT ON THE SAFE SIDE: the wind of kind {k}{k} left out. Long {k}"),
                    ),
                ]
            })
            .collect();
        all.push((
            Tone::Red,
            "NOT CHECKED: the wire did not solve. Long 9".to_owned(),
        ));
        all.push((Tone::Red, "The library does not read. Long 10".to_owned()));
        all
    }

    /// A few notes: only the headings with their numbers; a click opens one to
    /// its short lines, a click on a line the long text under it, several at once.
    #[test]
    fn a_heading_opens_to_short_lines_and_they_to_their_long_texts() {
        let list = vec![
            (
                Tone::Red,
                "NOT ON THE SAFE SIDE: the wire is rigid. Long one".to_owned(),
            ),
            (
                Tone::Red,
                "NOT ON THE SAFE SIDE: the strings are left out. Long two".to_owned(),
            ),
            (
                Tone::Red,
                "NOT CHECKED: S1 did not solve. Long three".to_owned(),
            ),
        ];
        let mut h = Harness::new_ui(move |ui| short_notes(ui, "short", 200.0, &list));
        h.ctx.add_plugin(crate::painted::Watch {
            is_note: |t| t.contains("NOT "),
        });
        h.run();
        let has = |h: &Harness<'_>, t: &str| h.query_by_label_contains(t).is_some();
        for heading in ["⏵ Not checked (1)", "⏵ Not on the safe side (2)"] {
            assert!(h.query_by_label(heading).is_some(), "{heading}");
        }
        assert!(!has(&h, "did not solve") && !has(&h, "rigid") && !has(&h, "Long"));
        // (Few: no types under the heading.)
        h.get_by_label("⏵ Not on the safe side (2)").click();
        h.run();
        assert!(!has(&h, "Long") && !has(&h, "Strings and posts"));
        for (line, t) in [
            ("⏵ The wire is rigid", "Long one"),
            ("⏵ The strings are left out", "Long two"),
        ] {
            h.get_by_label(line).click();
            h.run();
            assert!(has(&h, t));
        }
        assert!(has(&h, "Long one") && !has(&h, "Long three"));
        h.get_by_label("⏷ The wire is rigid").click();
        h.run();
        assert!(!has(&h, "Long one") && has(&h, "Long two"));
    }

    /// One note in all: its short line alone.
    #[test]
    fn a_single_note_has_no_heading() {
        let list = vec![(
            Tone::Red,
            "NOT ON THE SAFE SIDE: the wire is rigid. Long".to_owned(),
        )];
        let mut h = Harness::new_ui(move |ui| short_notes(ui, "single", 200.0, &list));
        h.run();
        h.get_by_label("⏵ Not on the safe side: the wire is rigid")
            .click();
        h.run();
        assert!(h.query_by_label_contains("Long").is_some());
        assert!(h.query_by_label(OPEN_ALL).is_none());
    }

    /// Many notes: the headings, the worst first; that of what is not on the
    /// safe side shows what it is about, each closed.
    #[test]
    fn many_notes_stand_under_what_they_are_about() {
        let mut h = Harness::new_ui(|ui| short_notes(ui, "many", 400.0, &many()));
        h.run();
        let top = |h: &Harness<'_>, t: &str| h.get_by_label(t).rect().top();
        let lines = [
            "⏵ Errors (1)",
            "⏵ Not checked (1)",
            "⏷ Not on the safe side (8)",
            "⏵ Jumpers (4)",
            "⏵ Wires, wind and ice (4)",
        ];
        let at: Vec<f32> = lines.iter().map(|l| top(&h, l)).collect();
        assert!(at.is_sorted(), "{at:?}");
        assert_eq!(h.query_all_by_label_contains("⏵").count(), 4);
        assert_eq!(h.query_all_by_label_contains("⏷").count(), 1);
        h.get_by_label(lines[3]).click();
        h.run();
        h.get_by_label("⏵ Jumper way 22 left out").click();
        h.run();
        assert!(h.query_by_label_contains("Long 2").is_some());
        h.get_by_label(OPEN_ALL).click();
        h.run();
        for (_, n) in many() {
            assert!(h.query_by_label(&n).is_some(), "{n}");
        }
        h.get_by_label(CLOSE_ALL).click();
        h.run();
        let left: Vec<bool> = (lines.iter())
            .map(|l| h.query_by_label(l).is_some())
            .collect();
        assert_eq!(left, [true; 5]);
        assert_eq!(h.query_all_by_label_contains("⏵").count(), 4);
        h.get_by_label(COPY_ALL).click();
        h.run_steps(1);
    }

    /// What was opened stays open after a run that says other numbers.
    #[test]
    fn a_text_in_a_cell_opens_to_all_of_it() {
        let whole = vec!["The first reason, whole".to_owned(), "The second".into()];
        let mut h = Harness::new_ui(move |ui| {
            let red = ui.visuals().error_fg_color;
            opening(ui, "why", "Two reasons", &whole, red);
            opening(ui, "same", "All there is", &["All there is".into()], red);
        });
        h.run();
        assert!(h.query_by_label("The second").is_none());
        // (Nothing more to open.)
        assert!(h.query_by_label("All there is").is_some());
        h.get_by_label("⏵ Two reasons").click();
        h.run();
        for text in ["⏷ Two reasons", "The first reason, whole", "The second"] {
            assert!(h.query_by_label(text).is_some(), "{text}");
        }
    }

    #[test]
    fn a_note_opened_stays_open_after_a_new_run() {
        let list = |n: usize| -> Vec<(Tone, String)> {
            ["wire", "strings"]
                .iter()
                .map(|w| {
                    let n = format!(
                        "NOT ON THE SAFE SIDE: the {w} of {n} spans left out. Long {w} {n}"
                    );
                    (Tone::Red, n)
                })
                .chain((0..n).map(|k| (Tone::Plain, format!("said {k}"))))
                .collect()
        };
        let run = std::rc::Rc::new(std::cell::Cell::new(3));
        let of = run.clone();
        let mut h = Harness::new_ui(move |ui| short_notes(ui, "runs", 200.0, &list(of.get())));
        h.run();
        h.get_by_label("⏵ Not on the safe side (2)").click();
        h.run();
        h.get_by_label("⏵ The wire of 3 spans left out").click();
        h.run();
        run.set(5);
        h.run();
        assert!(h.query_by_label("⏷ The wire of 5 spans left out").is_some());
        assert!(h.query_by_label_contains("Long wire 5").is_some());
        assert!(
            h.query_by_label("⏵ The strings of 5 spans left out")
                .is_some()
        );
    }

    /// The longest short line fits a row of a check window as it opens.
    #[test]
    fn a_short_line_is_one_row() {
        let text = "Not on the safe side: ".to_owned()
            + &"The wires hang lower than computed and nothing here says so at once; ".repeat(3)
                [..ohl_document::notes::SHORT];
        let list = [(Tone::Red, text)];
        let mut h = Harness::builder()
            .with_size(egui::vec2(760.0, 200.0))
            .build_ui(move |ui| {
                let row = ui.text_style_height(&egui::TextStyle::Small);
                let r = fold_line(
                    ui,
                    egui::Id::new("x"),
                    false,
                    &list[0].1,
                    egui::Color32::RED,
                    14.0,
                );
                assert!(r.1.height() < 1.5 * row, "{} of {row}", r.1.height());
            });
        h.run();
    }

    /// A short line in another colour than red is found, whatever its words.
    #[test]
    #[should_panic(expected = "in another colour than red")]
    fn a_short_line_not_red_is_found() {
        let list = vec![(Tone::Red, "The library does not read. Long".to_owned())];
        let mut h = Harness::new_ui(move |ui| {
            short_notes(ui, "x", 200.0, &list);
            ui.label("⏵ The library does not read");
        });
        h.ctx
            .add_plugin(crate::painted::Watch { is_note: |_| false });
        h.run();
    }
}
