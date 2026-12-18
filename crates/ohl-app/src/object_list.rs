// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The line's objects in a list, those of the routes worked on first**
//! (decided 2026-12-17: "the go to tool and all tools that have a pylon
//! list should show the working on line and have a "hidden" list under
//! that can be opened where the rest of the routes are the search can
//! still find them but i want the worked on routes to appear first"):
//! one behaviour for every window that offers structures, spans,
//! sections, circuits, alignments or routes.
//!
//! - First the objects of the routes worked on (Versions › Working on…,
//!   [`Model::working_on`]), in the line's order, with a small heading per
//!   route when more than one is ticked. An object on several routes is
//!   there when one of them is worked on.
//! - Under them a folded row **Other routes (n)**, closed at first, that
//!   opens to the rest, each route folded too. What is ticked inside is
//!   counted in the row (*Other routes (11 900, 3 ticked)*): nothing
//!   ticked is hidden without a word. How it is open lasts while the
//!   window the list is in is open ([`keep`], [`close_gone`]).
//! - The search looks in both: the routes worked on first, then the
//!   others' under *Other routes*, shown open while there is a search
//!   text, each with its route's name.
//! - A window that keeps to the routes worked on says *not run* beside
//!   *Other routes*; what else a window does with them is on hover.
//! - No route chosen, or every one ticked: the plain list, no fold.
//!
//! The rows are made once per version of the line and of the routes
//! worked on ([`Model::object_rows`], [`kept_for`]), what a search finds
//! once per text, and only the rows in view are laid out. The lists are
//! [`choose`] (one object, in a box), [`combo`] (one, in a drop-down) and
//! [`crate::tick_list`] (ticks).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use eframe::egui;

use crate::model::Model;
use crate::tick_list::Untouched;

/// An object to list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// What is kept when it is chosen.
    pub key: String,
    /// What its row shows.
    pub label: String,
    /// The routes it is on.
    pub routes: Vec<String>,
}

impl Entry {
    /// An object on `routes`.
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        routes: Option<&Vec<String>>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            routes: routes.cloned().unwrap_or_default(),
        }
    }
}

/// A row of a list.
#[derive(Debug, Clone)]
pub struct Row {
    /// What is kept when it is chosen.
    pub key: String,
    /// What it shows.
    pub label: String,
    /// Its routes in words ("route north", "routes north, south"; empty:
    /// none, or the list is of routes).
    pub side: String,
    /// The routes it is on.
    routes: Vec<String>,
    /// What the search looks in, lower case.
    find: String,
}

impl Row {
    /// The routes it is on.
    pub fn routes(&self) -> &[String] {
        &self.routes
    }
}

/// How a list is divided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Division {
    /// By route: the headings of the routes worked on, a fold per other
    /// route.
    Routes,
    /// As [`Division::Routes`], but the rows of the routes worked on stay
    /// in the order given, under the list's own headings
    /// ([`Rows::with_heads`]).
    Own,
    /// The rows are the routes themselves (or few per route): no heading,
    /// no fold but *Other routes*.
    None,
}

/// The rows of a list, the routes worked on first.
#[derive(Debug)]
pub struct Rows {
    /// Another number for every list made (what a search found is kept
    /// by it).
    serial: u64,
    rows: Vec<Row>,
    /// How many are of the routes worked on: the first ones.
    worked: usize,
    /// The headings among them: before which row, the route.
    heads: Vec<(usize, String)>,
    /// The other routes: name, first row, how many.
    groups: Vec<(String, usize, usize)>,
    /// Each of `groups` folded.
    folded: bool,
    /// The headings are the list's own, shown over what a search finds
    /// too.
    own: bool,
    /// There are routes worked on.
    divided: bool,
    /// Without them every row says its routes ([`Rows::saying_routes`]).
    sides: bool,
    /// The longest label, characters.
    widest: usize,
    /// The keys listed that cannot be chosen ([`Rows::without`]).
    taken: std::collections::HashSet<String>,
}

fn next_serial() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The routes in words.
fn routes_words(routes: &[String]) -> String {
    match routes {
        [] => String::new(),
        [one] => format!("route {one}"),
        many => format!("routes {}", many.join(", ")),
    }
}

/// What the rows of no route are under.
const NO_ROUTE: &str = "On no route";

impl Rows {
    /// A plain list: no route, no fold.
    pub fn plain(items: impl IntoIterator<Item = (String, String)>) -> Self {
        Self::of(
            items
                .into_iter()
                .map(|(key, label)| Entry {
                    key,
                    label,
                    routes: Vec::new(),
                })
                .collect(),
            None,
            &[],
            Division::None,
        )
    }

    /// The list of `entries` (in the line's order) with the routes
    /// `worked` on (none: every route) of `routes`, the line's in their
    /// order.
    pub fn of(
        entries: Vec<Entry>,
        worked: Option<&BTreeSet<String>>,
        routes: &[String],
        division: Division,
    ) -> Self {
        let place: HashMap<&str, usize> = routes
            .iter()
            .enumerate()
            .map(|(k, r)| (r.as_str(), k))
            .collect();
        let at = |r: &String| place.get(r.as_str()).copied().unwrap_or(routes.len());
        // Where each goes: on a route worked on or not, its first such
        // route (none: last).
        let mut placed: Vec<((bool, usize), Entry)> = entries
            .into_iter()
            .map(|e| {
                let Some(on) = worked else {
                    return ((false, 0), e);
                };
                let first = e.routes.iter().filter(|r| on.contains(*r)).map(at).min();
                let key = match (first, division) {
                    (Some(_), Division::None | Division::Own) => (false, 0),
                    (Some(k), Division::Routes) => (false, k),
                    (None, Division::None) => (true, 0),
                    (None, Division::Routes | Division::Own) => {
                        (true, e.routes.iter().map(at).min().unwrap_or(usize::MAX))
                    }
                };
                (key, e)
            })
            .collect();
        placed.sort_by_key(|p| p.0);
        let count = placed.iter().filter(|p| !p.0.0).count();
        let mut heads = Vec::new();
        let mut groups: Vec<(String, usize, usize)> = Vec::new();
        let mut last = None;
        for (n, ((other, k), _)) in placed.iter().enumerate() {
            if last != Some((*other, *k)) {
                last = Some((*other, *k));
                let name = match routes.get(*k) {
                    Some(r) if division != Division::None => format!("Route {r}"),
                    _ => NO_ROUTE.to_owned(),
                };
                if *other {
                    groups.push((name, n, 0));
                } else if worked.is_some_and(|w| w.len() > 1) && division == Division::Routes {
                    heads.push((n, name));
                }
            }
            if *other && let Some(g) = groups.last_mut() {
                g.2 += 1;
            }
        }
        let rows: Vec<Row> = placed
            .into_iter()
            .map(|(_, e)| {
                let side = if division == Division::None {
                    String::new()
                } else {
                    routes_words(&e.routes)
                };
                Row {
                    find: format!("{}\n{}\n{side}", e.label, e.key).to_lowercase(),
                    side,
                    routes: e.routes,
                    key: e.key,
                    label: e.label,
                }
            })
            .collect();
        Self {
            serial: next_serial(),
            worked: count,
            heads,
            groups,
            folded: division != Division::None,
            own: division == Division::Own,
            divided: worked.is_some(),
            sides: false,
            taken: std::collections::HashSet::new(),
            widest: rows
                .iter()
                .map(|r| r.label.chars().count())
                .max()
                .unwrap_or(0),
            rows,
        }
    }

    /// The headings of the routes worked on instead of their routes':
    /// before which row, the words (a list in an order of its own).
    pub fn with_heads(mut self, heads: Vec<(usize, String)>) -> Self {
        self.heads = heads;
        self
    }

    /// The rows `taken` (by key) are shown greyed and cannot be chosen in
    /// [`choose`] and [`combo`].
    pub fn without(mut self, taken: std::collections::HashSet<String>) -> Self {
        self.taken = taken;
        self
    }

    /// With no route chosen every row says its routes (a line of several).
    pub fn saying_routes(mut self, yes: bool) -> Self {
        self.sides = yes;
        self
    }

    /// How many rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Row `k`.
    pub fn row(&self, k: usize) -> &Row {
        &self.rows[k]
    }

    /// The rows, those of the routes worked on first.
    pub fn iter(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter()
    }

    /// How many are of the routes worked on (every one without a fold).
    pub fn worked(&self) -> usize {
        self.worked
    }

    /// Whether there is anything under *Other routes*.
    pub fn has_others(&self) -> bool {
        self.worked < self.rows.len()
    }

    /// The row with `key`.
    pub fn find(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == key)
    }

    /// The lines shown for the search text `search` with the folds as
    /// `fold` says, and what it finds.
    pub fn shown(&self, search: &str, fold: &Fold) -> Shown {
        let q = search.trim().to_lowercase();
        if !q.is_empty() {
            return self.searched(&q);
        }
        let mut lines = Vec::new();
        let mut heads = self.heads.iter().peekable();
        for k in 0..self.worked {
            if let Some((_, _)) = heads.next_if(|h| h.0 == k) {
                let h = self.heads.len() - heads.len() - 1;
                lines.push(Line::Head(h));
            }
            lines.push(Line::Row(k));
        }
        if self.worked == 0 && self.has_others() {
            lines.push(Line::NoneWorked);
        }
        if self.has_others() {
            lines.push(Line::Fold);
            if fold.open {
                for (g, (name, first, n)) in self.groups.iter().enumerate() {
                    if self.folded {
                        lines.push(Line::Route(g));
                        if !fold.routes.contains(name) {
                            continue;
                        }
                    }
                    lines.extend((*first..first + n).map(Line::Row));
                }
            }
        }
        Shown {
            lines,
            found: (0..self.rows.len()).collect(),
            found_worked: self.worked,
            best: None,
            searching: false,
        }
    }

    /// What `q` (lower case, not empty) finds: the routes worked on, then
    /// the others' under an open *Other routes*; in each the row whose key
    /// is the search first.
    fn searched(&self, q: &str) -> Shown {
        let exact = |k: &usize| self.rows[*k].key.to_lowercase() == q;
        let part = |range: std::ops::Range<usize>| {
            let mut found: Vec<usize> = range.filter(|&k| self.rows[k].find.contains(q)).collect();
            if !self.own
                && let Some(n) = found.iter().position(exact)
            {
                found[..=n].rotate_right(1);
            }
            found
        };
        let mut found = part(0..self.worked);
        let found_worked = found.len();
        let others = part(self.worked..self.rows.len());
        let mut lines: Vec<Line> = Vec::with_capacity(found_worked + others.len() + 1);
        let mut last = None;
        for &k in &found {
            let head = self.heads.iter().rposition(|h| h.0 <= k);
            if self.own && head != last {
                lines.extend(head.map(Line::Head));
                last = head;
            }
            lines.push(Line::Row(k));
        }
        if !others.is_empty() {
            lines.push(Line::Fold);
            lines.extend(others.iter().copied().map(Line::Row));
        }
        // The one whose key it is, wherever; else the first.
        let best = found
            .first()
            .filter(|k| exact(k))
            .or(others.first().filter(|k| exact(k)))
            .or(found.first())
            .or(others.first())
            .copied();
        found.extend(others);
        Shown {
            lines,
            found,
            found_worked,
            best,
            searching: true,
        }
    }

    /// Whether row `k` says its routes beside its label: with routes
    /// worked on one on several, and one of the others found by a search;
    /// without, every row of a list asked to ([`Rows::saying_routes`]).
    fn says_routes(&self, k: usize, searching: bool) -> bool {
        if self.divided {
            self.rows[k].routes.len() > 1 || (searching && k >= self.worked)
        } else {
            self.sides
        }
    }

    /// What row `k` says beside its label (empty: nothing).
    fn beside(&self, k: usize, searching: bool) -> &str {
        if self.says_routes(k, searching) {
            &self.rows[k].side
        } else {
            ""
        }
    }

    /// A width for a list of them, px.
    pub(crate) fn width(&self) -> f32 {
        (self.widest as f32 * 7.5 + 40.0).clamp(240.0, 460.0)
    }
}

/// A line of a list as shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The heading (of [`Rows`]' headings) of a route worked on.
    Head(usize),
    /// A row.
    Row(usize),
    /// Nothing of the routes worked on is in the list.
    NoneWorked,
    /// *Other routes (n)*.
    Fold,
    /// One of them (of [`Rows::groups`]).
    Route(usize),
}

/// What a list shows.
#[derive(Debug, Clone)]
pub struct Shown {
    /// Its lines, in order.
    pub lines: Vec<Line>,
    /// The rows the search finds (every row without one), those of the
    /// routes worked on first, also those inside a closed fold.
    pub found: Vec<usize>,
    /// How many of them are of the routes worked on.
    pub found_worked: usize,
    /// The row a search means: the one whose key it is, else the first.
    pub best: Option<usize>,
    /// There is a search text.
    pub searching: bool,
}

/// How a list's *Other routes* are open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fold {
    /// *Other routes* is.
    pub open: bool,
    /// The routes inside that are, by name.
    pub routes: BTreeSet<String>,
}

fn fold_id(id: egui::Id) -> egui::Id {
    id.with("other-routes")
}

/// How list `id`'s *Other routes* are open.
pub fn fold(ctx: &egui::Context, id: egui::Id) -> Fold {
    ctx.data(|d| d.get_temp::<Arc<Fold>>(fold_id(id)))
        .map(|f| (*f).clone())
        .unwrap_or_default()
}

/// The folds kept and the window's layer each lasts with.
type Homes = Arc<Mutex<HashMap<egui::Id, egui::LayerId>>>;

fn homes(ctx: &egui::Context) -> Homes {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Homes>(egui::Id::new("object-list-homes"))
            .clone()
    })
}

/// List `id`'s folds last while the window `ui` is in is open: called by
/// the window each frame, outside a menu or a drop-down the list is in
/// (which closes sooner).
pub fn keep(ui: &egui::Ui, id: egui::Id) {
    let homes = homes(ui.ctx());
    if let Ok(mut h) = homes.lock() {
        h.entry(id).or_insert_with(|| ui.layer_id());
    }
}

/// At the end of a frame: the lists whose window is gone open with
/// *Other routes* closed next time.
pub fn close_gone(ctx: &egui::Context) {
    let homes = homes(ctx);
    let Ok(mut h) = homes.lock() else {
        return;
    };
    h.retain(|id, layer| {
        let there =
            layer.order == egui::Order::Background || ctx.memory(|m| m.areas().is_visible(layer));
        if !there {
            ctx.data_mut(|d| d.remove::<Arc<Fold>>(fold_id(*id)));
        }
        there
    });
}

/// What list `id` shows of `rows` for `search`, made again when one of
/// them or the folds changed.
pub(crate) fn shown_kept(
    ctx: &egui::Context,
    id: egui::Id,
    rows: &Rows,
    search: &str,
) -> Arc<Shown> {
    type Kept = (u64, String, Arc<Fold>, Arc<Shown>);
    let fold = ctx
        .data(|d| d.get_temp::<Arc<Fold>>(fold_id(id)))
        .unwrap_or_default();
    let key = id.with("shown");
    if let Some((serial, text, f, shown)) = ctx.data(|d| d.get_temp::<Kept>(key))
        && serial == rows.serial
        && text == search
        && f == fold
    {
        return shown;
    }
    let shown = Arc::new(rows.shown(search, &fold));
    let kept: Kept = (rows.serial, search.to_owned(), fold, shown.clone());
    ctx.data_mut(|d| d.insert_temp(key, kept));
    shown
}

/// The rows' ticks, counted.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ticked {
    /// Per row.
    pub on: Vec<bool>,
    /// How many of the routes worked on.
    pub worked: usize,
    /// How many of the others.
    pub others: usize,
    /// Per other route.
    pub groups: Vec<usize>,
}

impl Ticked {
    /// Of `rows`, each ticked as `is_on` says.
    pub(crate) fn by(rows: &Rows, is_on: impl Fn(usize) -> bool) -> Self {
        Self::counted(rows, (0..rows.len()).map(is_on).collect())
    }

    /// Counted.
    fn counted(rows: &Rows, on: Vec<bool>) -> Self {
        let count = |r: std::ops::Range<usize>| on[r].iter().filter(|x| **x).count();
        Self {
            worked: count(0..rows.worked),
            others: count(rows.worked..rows.rows.len()),
            groups: rows
                .groups
                .iter()
                .map(|(_, first, n)| count(*first..first + n))
                .collect(),
            on,
        }
    }

    /// Of `rows` with `chosen` ticked (none: every one, or those of the
    /// routes worked on).
    fn of(rows: &Rows, chosen: &Option<Vec<String>>, untouched: Untouched) -> Self {
        if chosen.is_none() && untouched == Untouched::Worked {
            return Self::by(rows, |k| k < rows.worked);
        }
        let set: Option<std::collections::HashSet<&str>> = chosen
            .as_ref()
            .map(|c| c.iter().map(String::as_str).collect());
        let on: Vec<bool> = rows
            .rows
            .iter()
            .map(|r| set.as_ref().is_none_or(|s| s.contains(r.key.as_str())))
            .collect();
        Self::counted(rows, on)
    }
}

/// The ticks of list `id`, counted again when `chosen` or the rows
/// changed.
pub(crate) fn ticked_kept(
    ctx: &egui::Context,
    id: egui::Id,
    rows: &Rows,
    chosen: &Option<Vec<String>>,
    untouched: Untouched,
) -> Arc<Ticked> {
    type Kept = Arc<(u64, Option<Vec<String>>, Untouched, Arc<Ticked>)>;
    let key = id.with("ticked");
    if let Some(k) = ctx.data(|d| d.get_temp::<Kept>(key))
        && k.0 == rows.serial
        && k.1 == *chosen
        && k.2 == untouched
    {
        return k.3.clone();
    }
    let t = Arc::new(Ticked::of(rows, chosen, untouched));
    let kept: Kept = Arc::new((rows.serial, chosen.clone(), untouched, t.clone()));
    ctx.data_mut(|d| d.insert_temp(key, kept));
    t
}

/// A number with its thousands apart: "11 900".
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// "Other routes (11 900, 3 ticked)": `name`, its `n` rows, how many a
/// search found, how many are ticked (a tick list's).
fn fold_words(name: &str, n: usize, found: Option<usize>, ticked: Option<usize>) -> String {
    let mut out = match found {
        Some(f) => format!("{name} ({} of {} found", thousands(f), thousands(n)),
        None => format!("{name} ({}", thousands(n)),
    };
    match ticked {
        Some(t) if t == n && n > 1 => out.push_str(", all ticked"),
        Some(t) if t > 0 => out.push_str(&format!(", {} ticked", thousands(t))),
        _ => {}
    }
    out.push(')');
    out
}

/// What *Other routes* is, on hover.
const FOLD_HELP: &str = "The rest of the line: the routes not worked on (Versions › Working on…). \
     A click opens and closes it; the search finds them too, after those worked on.";

/// The room a fold's rows are set in, px.
const INDENT: f32 = 14.0;

/// Draws a line that is no row — a route's heading, *Other routes*, one
/// of them — in `rect`, and opens or closes the fold when clicked. `note`:
/// what the window does with the others, on the fold's hover (*not run*
/// beside it where it leaves them out).
#[allow(clippy::too_many_arguments)]
pub(crate) fn other_line(
    ui: &mut egui::Ui,
    id: egui::Id,
    rows: &Rows,
    shown: &Shown,
    line: Line,
    rect: egui::Rect,
    ticked: Option<&Ticked>,
    note: &str,
) {
    let visuals = ui.visuals().clone();
    let paint = |ui: &egui::Ui, left: f32, text: &str, strong: bool, colour: egui::Color32| {
        let mut t = egui::RichText::new(text).small();
        if strong {
            t = t.strong();
        }
        let galley = egui::WidgetText::from(t).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            (rect.right() - left).max(20.0),
            egui::TextStyle::Body,
        );
        let at = egui::pos2(left, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, colour);
    };
    let n_others = rows.rows.len() - rows.worked;
    let (text, indent, open, key) = match line {
        Line::Row(_) => return,
        Line::Head(h) => {
            let text = rows.heads[h].1.as_str();
            let r = ui.interact(rect, id.with(("head", h)), egui::Sense::hover());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
            paint(ui, rect.left() + 3.0, text, true, visuals.text_color());
            return;
        }
        Line::NoneWorked => {
            let text = "none on the routes worked on";
            let r = ui.interact(rect, id.with("none-worked"), egui::Sense::hover());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
            paint(
                ui,
                rect.left() + 3.0,
                text,
                false,
                visuals.weak_text_color(),
            );
            return;
        }
        Line::Fold => (
            {
                let mut words = fold_words(
                    "Other routes",
                    n_others,
                    shown
                        .searching
                        .then(|| shown.found.len() - shown.found_worked),
                    ticked.map(|t| t.others),
                );
                // A window that keeps to the routes worked on: its ticks in
                // here are kept, not run.
                if ticked.is_some() && note == crate::check_ui::NOT_RUN {
                    words.push_str(" — not run");
                }
                words
            },
            0.0,
            shown.searching || fold(ui.ctx(), id).open,
            None,
        ),
        Line::Route(g) => {
            let (name, _, n) = &rows.groups[g];
            (
                fold_words(name, *n, None, ticked.map(|t| t.groups[g])),
                INDENT,
                fold(ui.ctx(), id).routes.contains(name),
                Some(name.clone()),
            )
        }
    };
    let r = ui.interact(rect, id.with(("fold", &key)), egui::Sense::click());
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, &text)
    });
    let colour = ui.style().interact(&r).text_color();
    if r.hovered() {
        ui.painter().rect_filled(rect, 2.0, visuals.faint_bg_color);
    }
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + indent + 9.0, rect.center().y),
        egui::vec2(9.0, 9.0),
    );
    egui::collapsing_header::paint_default_icon(
        ui,
        if open { 1.0 } else { 0.0 },
        &r.clone().with_new_rect(icon),
    );
    paint(ui, rect.left() + indent + 20.0, &text, true, colour);
    if r.clicked() && !shown.searching {
        let mut f = fold(ui.ctx(), id);
        match key {
            None => f.open = !f.open,
            Some(name) => {
                if !f.routes.remove(&name) {
                    f.routes.insert(name);
                }
            }
        }
        ui.data_mut(|d| d.insert_temp(fold_id(id), Arc::new(f)));
        ui.ctx().request_repaint();
    }
    let mut tip = FOLD_HELP.to_owned();
    if !note.is_empty() {
        tip.push_str("\n\n");
        tip.push_str(note);
    }
    r.on_hover_text(tip);
}

/// Draws row `k`'s label in `rect` from `left`, its routes beside it when
/// it says them ([`Rows::says_routes`]), cut with "…" at the right.
pub(crate) fn paint_row(
    ui: &egui::Ui,
    rows: &Rows,
    k: usize,
    searching: bool,
    (rect, left): (egui::Rect, f32),
    colour: egui::Color32,
) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut job =
        egui::text::LayoutJob::simple_singleline(rows.rows[k].label.clone(), font.clone(), colour);
    let beside = rows.beside(k, searching);
    if !beside.is_empty() {
        job.append(
            &format!("  · {beside}"),
            0.0,
            egui::TextFormat::simple(font, ui.visuals().weak_text_color()),
        );
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - left).max(20.0));
    let galley = ui.painter().layout_job(job);
    let at = egui::pos2(left, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, colour);
}

/// Row `k` in words, as it is drawn (screen readers, tests).
pub(crate) fn row_words(rows: &Rows, k: usize, searching: bool) -> String {
    let beside = rows.beside(k, searching);
    if beside.is_empty() {
        rows.rows[k].label.clone()
    } else {
        format!("{}  · {beside}", rows.rows[k].label)
    }
}

/// How far in row `k` is set: under *Other routes*, under its route.
pub(crate) fn indent(rows: &Rows, k: usize, searching: bool) -> f32 {
    match (k < rows.worked, rows.folded && !searching) {
        (true, _) => 0.0,
        (false, false) => INDENT,
        (false, true) => 2.0 * INDENT,
    }
}

/// What a list for choosing one is shown with.
#[derive(Debug, Clone, Copy, Default)]
pub struct Choose<'a> {
    /// The key of the one chosen now.
    pub current: Option<&'a str>,
    /// Rows before the objects: key and words ("every route", "(free)").
    pub first: &'a [(&'a str, &'a str)],
    /// What the window does with an object of the other routes, on the
    /// hover of its row and of *Other routes* (empty: nothing to say).
    pub note: &'a str,
}

/// An object chosen in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    /// Its key.
    pub key: String,
    /// By a double-click.
    pub double: bool,
}

/// The list `id` of `rows` for choosing one, `height` high, what
/// `search` finds (the caller's field): the one clicked.
pub fn choose(
    ui: &mut egui::Ui,
    id: egui::Id,
    rows: &Rows,
    search: &str,
    how: Choose<'_>,
    height: f32,
) -> Option<Picked> {
    let shown = shown_kept(ui.ctx(), id, rows, search);
    let first: &[(&str, &str)] = if shown.searching { &[] } else { how.first };
    let row = ui.spacing().interact_size.y;
    let n = first.len() + shown.lines.len();
    if n == 0 {
        ui.label(
            egui::RichText::new(if shown.searching {
                "nothing found"
            } else {
                "none"
            })
            .small()
            .weak(),
        );
        return None;
    }
    // The one chosen is brought into view when the list opens and when
    // the search changes.
    let seen = id.with("in-view-for");
    let now = (search.to_owned(), ui.ctx().cumulative_frame_nr());
    let last: Option<(String, u64)> = ui.data(|d| d.get_temp(seen));
    let to = match &last {
        Some((text, frame)) if text == search && now.1 - frame <= 2 => None,
        _ => how.current.and_then(|c| {
            first.iter().position(|f| f.0 == c).or_else(|| {
                shown
                    .lines
                    .iter()
                    .position(|l| matches!(l, Line::Row(k) if rows.rows[*k].key == c))
                    .map(|n| n + first.len())
            })
        }),
    };
    ui.data_mut(|d| d.insert_temp(seen, now));
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut area = egui::ScrollArea::vertical()
            .id_salt(id.with("rows"))
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, true]);
        if let Some(n) = to {
            area = area.vertical_scroll_offset((n as f32 * row - (height - row) / 2.0).max(0.0));
        }
        area.show_rows(ui, row, n, |ui, range| {
            for n in range {
                let width = ui.available_width();
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, row), egui::Sense::hover());
                let (key, words, k) = match n.checked_sub(first.len()) {
                    None => (first[n].0, first[n].1.to_owned(), None),
                    Some(l) => match shown.lines[l] {
                        Line::Row(k) => (
                            rows.rows[k].key.as_str(),
                            row_words(rows, k, shown.searching),
                            Some(k),
                        ),
                        line => {
                            other_line(ui, id, rows, &shown, line, rect, None, how.note);
                            continue;
                        }
                    },
                };
                let on = how.current == Some(key);
                let free = k.is_none() || on || !rows.taken.contains(key);
                let sense = if free {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                };
                let r = ui.interact(rect, id.with(("row", n)), sense);
                r.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, free, on, &words)
                });
                let visuals = ui.style().interact_selectable(&r, on);
                if on || (free && r.hovered()) {
                    ui.painter().rect_filled(rect, 2.0, visuals.weak_bg_fill);
                }
                let colour = if free {
                    visuals.text_color()
                } else {
                    ui.visuals().weak_text_color()
                };
                match k {
                    Some(k) => paint_row(
                        ui,
                        rows,
                        k,
                        shown.searching,
                        (rect, rect.left() + 4.0 + indent(rows, k, shown.searching)),
                        colour,
                    ),
                    None => {
                        ui.painter().text(
                            egui::pos2(rect.left() + 4.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &words,
                            egui::TextStyle::Body.resolve(ui.style()),
                            colour,
                        );
                    }
                }
                if r.clicked() {
                    picked = Some(Picked {
                        key: key.to_owned(),
                        double: r.double_clicked(),
                    });
                }
                if !how.note.is_empty() && k.is_some_and(|k| k >= rows.worked) {
                    r.on_hover_text(how.note);
                }
            }
        });
    });
    picked
}

/// Lists longer than this have a search above them in a drop-down.
const SEARCH_FROM: usize = 12;

/// The drop-down `id` of `rows` for choosing one, `text` on its button:
/// the list of [`choose`] with a search above it (focused when it opens;
/// Enter takes the first found) when it is long or has *Other routes*.
/// The key chosen — another than the current one — and the button.
pub fn combo(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    rows: &Rows,
    text: impl Into<egui::WidgetText>,
    width: Option<f32>,
    how: Choose<'_>,
) -> (Option<String>, egui::Response) {
    let id = ui.make_persistent_id(("object-combo", id));
    let opened = id.with("opened");
    let mut picked = None;
    let mut box_ = egui::ComboBox::from_id_salt(id.with("combo"))
        .selected_text(text)
        .height(440.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    if let Some(w) = width {
        box_ = box_.width(w);
    }
    let inner = box_.show_ui(ui, |ui| {
        let wide = rows.width();
        ui.set_min_width(wide);
        ui.set_max_width(wide);
        let first = !ui.data(|d| d.get_temp::<bool>(opened).unwrap_or(false));
        let key = id.with("search");
        let mut search: String = if first {
            String::new()
        } else {
            ui.data(|d| d.get_temp(key)).unwrap_or_default()
        };
        if rows.len() > SEARCH_FROM || rows.has_others() {
            let r = ui.add(
                egui::TextEdit::singleline(&mut search)
                    .id(id.with("search-field"))
                    .hint_text("search")
                    .desired_width(f32::INFINITY),
            );
            if first {
                r.request_focus();
            }
            let best = shown_kept(ui.ctx(), id, rows, &search).best;
            if let Some(k) = best
                && !rows.taken.contains(&rows.rows[k].key)
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
            {
                picked = Some(rows.rows[k].key.clone());
            }
        }
        ui.data_mut(|d| {
            d.insert_temp(opened, true);
            d.insert_temp(key, search.clone());
        });
        if let Some(p) = choose(ui, id, rows, &search, how, 360.0) {
            picked = Some(p.key);
        }
        if picked.is_some() {
            ui.close();
        }
    });
    if inner.inner.is_some() {
        keep(ui, id);
    } else {
        ui.data_mut(|d| d.remove::<bool>(opened));
    }
    (
        picked.filter(|p| how.current != Some(p.as_str())),
        inner.response,
    )
}

/// The lists of the line every window shares ([`Model::object_rows`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The structures: number and type.
    Structures,
    /// The sections, with their circuit.
    Sections,
    /// The sections, with their first and last structure.
    SectionEnds,
    /// The circuits by name (`""`: the sections without one).
    Circuits,
    /// The line's circuits by id.
    CircuitIds,
    /// The line's circuits by name.
    CircuitNames,
    /// The routes.
    Routes,
    /// Each route (`r:id`), then its alignments (`a:id`).
    RoutesAndAlignments,
    /// The alignments with their route.
    Alignments,
    /// Those of two points and more.
    LongAlignments,
}

/// A list kept: the line's version and the routes worked on it was made
/// for.
type KeptList = (u64, BTreeSet<String>, Arc<Rows>);

/// What a model keeps of them.
#[derive(Debug)]
pub struct KeptRows {
    /// Another number for every model ([`kept_for`]).
    model: u64,
    lists: Mutex<BTreeMap<Kind, KeptList>>,
}

impl Default for KeptRows {
    fn default() -> Self {
        Self {
            model: next_serial(),
            lists: Mutex::default(),
        }
    }
}

impl KeptRows {
    /// The lists of line version `before` are those of `now` too: an edit
    /// that changes no object, name or route
    /// ([`Model::carry_through_preview`]).
    pub(crate) fn carry(&self, before: u64, now: u64) {
        if let Ok(mut m) = self.lists.lock() {
            for list in m.values_mut().filter(|l| l.0 == before) {
                list.0 = now;
            }
        }
    }
}

/// A route as a list names it: its id and name.
pub fn route_label(r: &ohl_line::Route) -> String {
    if r.name.is_empty() || r.name == r.id {
        r.id.clone()
    } else {
        format!("{} — {}", r.id, r.name)
    }
}

impl Model {
    /// The line's objects of `kind` to list, those of the routes worked
    /// on first: made once per version of the line and of the routes.
    pub fn object_rows(&self, kind: Kind) -> Arc<Rows> {
        let kept = &self.kept.object_rows.lists;
        if let Ok(m) = kept.lock()
            && let Some((version, routes, rows)) = m.get(&kind)
            && *version == self.line_version
            && *routes == self.work_routes
        {
            return rows.clone();
        }
        let rows = Arc::new(line_rows(
            &self.line,
            &self.routes_of(),
            &self.alignment_views(),
            self.working_on(),
            kind,
        ));
        if let Ok(mut m) = kept.lock() {
            m.insert(
                kind,
                (self.line_version, self.work_routes.clone(), rows.clone()),
            );
        }
        rows
    }

    /// `entries` with the routes worked on first.
    pub fn divided(&self, entries: Vec<Entry>, division: Division) -> Rows {
        let routes: Vec<String> = self.line.routes.iter().map(|r| r.id.clone()).collect();
        Rows::of(entries, self.working_on(), &routes, division)
    }
}

/// The objects of `line` of `kind` (`on`: their routes, `views`: its
/// alignments), those of the routes `worked` on first.
pub fn line_rows(
    line: &ohl_line::Line,
    on: &crate::model::RoutesOf,
    views: &[ohl_line::route::AlignmentView],
    worked: Option<&BTreeSet<String>>,
    kind: Kind,
) -> Rows {
    let one = |r: &String| vec![r.clone()];
    let mut division = Division::Routes;
    let entries: Vec<Entry> = match kind {
        Kind::Structures => line
            .structures
            .iter()
            .map(|s| {
                let label = match &s.structure_type {
                    Some(t) => format!("{}  ({t})", s.id),
                    None => s.id.clone(),
                };
                Entry::new(&s.id, label, on.structures.get(&s.id))
            })
            .collect(),
        Kind::Sections => line
            .sections
            .iter()
            .map(|s| {
                let label = if s.circuit_name.is_empty() {
                    s.id.clone()
                } else {
                    format!("{} ({})", s.id, s.circuit_name)
                };
                Entry::new(&s.id, label, on.sections.get(&s.id))
            })
            .collect(),
        Kind::SectionEnds => line
            .sections
            .iter()
            .map(|s| Entry::new(&s.id, section_ends(s), on.sections.get(&s.id)))
            .collect(),
        Kind::Circuits | Kind::CircuitIds | Kind::CircuitNames => {
            let mut of: BTreeMap<&str, BTreeSet<&String>> = BTreeMap::new();
            for s in &line.sections {
                of.entry(s.circuit_name.as_str())
                    .or_default()
                    .extend(on.sections.get(&s.id).into_iter().flatten());
            }
            let routes = |name: &str| -> Vec<String> {
                of.get(name)
                    .map(|r| r.iter().map(|r| (*r).clone()).collect())
                    .unwrap_or_default()
            };
            if kind == Kind::Circuits {
                of.keys()
                    .map(|n| Entry {
                        key: (*n).to_owned(),
                        label: crate::check_ui::circuit_label(n),
                        routes: routes(n),
                    })
                    .collect()
            } else if kind == Kind::CircuitNames {
                line.circuits
                    .iter()
                    .map(|c| Entry {
                        key: c.name.clone(),
                        label: c.name.clone(),
                        routes: routes(&c.name),
                    })
                    .collect()
            } else {
                line.circuits
                    .iter()
                    .map(|c| Entry {
                        key: c.id.clone(),
                        label: if c.id == c.name {
                            c.name.clone()
                        } else {
                            format!("{} ({})", c.name, c.id)
                        },
                        routes: routes(&c.name),
                    })
                    .collect()
            }
        }
        Kind::Routes => {
            division = Division::None;
            line.routes
                .iter()
                .map(|r| Entry::new(&r.id, route_label(r), Some(&one(&r.id))))
                .collect()
        }
        Kind::RoutesAndAlignments => {
            division = Division::None;
            let name = |id: &str, name: &str| {
                if name.is_empty() || name == id {
                    id.to_owned()
                } else {
                    format!("{name} ({id})")
                }
            };
            let alignment = |a: &ohl_line::Alignment, indent: &str| {
                Entry::new(
                    format!("a:{}", a.id),
                    format!("{indent}alignment {}", name(&a.id, &a.name)),
                    Some(&one(&a.route)),
                )
            };
            let mut out = Vec::new();
            for r in &line.routes {
                out.push(Entry::new(
                    format!("r:{}", r.id),
                    format!("route {}", name(&r.id, &r.name)),
                    Some(&one(&r.id)),
                ));
                out.extend(
                    line.alignments
                        .iter()
                        .filter(|a| a.route == r.id)
                        .map(|a| alignment(a, "  ")),
                );
            }
            out.extend(
                line.alignments
                    .iter()
                    .filter(|a| !line.routes.iter().any(|r| r.id == a.route))
                    .map(|a| alignment(a, "")),
            );
            out
        }
        Kind::Alignments | Kind::LongAlignments => {
            division = Division::None;
            views
                .iter()
                .filter(|v| kind == Kind::Alignments || v.alignment.len() > 1)
                .map(|v| Entry::new(&v.id, view_label(v), Some(&one(&v.route))))
                .collect()
        }
    };
    let routes: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    Rows::of(entries, worked, &routes, division)
        .saying_routes(kind == Kind::Structures && routes.len() > 1)
}

/// An alignment as a list names it: "A1 — East side (route north)".
pub fn view_label(v: &ohl_line::route::AlignmentView) -> String {
    let mut out = v.id.clone();
    if !v.name.is_empty() && v.name != v.id {
        out.push_str(&format!(" — {}", v.name));
    }
    if v.route != v.id {
        out.push_str(&format!(" (route {})", v.route));
    }
    out
}

/// The routes a span between structures `a` and `b` is listed under: of
/// the routes worked on when both structures are on one (as the field
/// windows take it), else those both are on, else those of either.
pub fn span_routes(
    on: &crate::model::RoutesOf,
    worked: Option<&BTreeSet<String>>,
    a: &str,
    b: &str,
) -> Vec<String> {
    let of = |id: &str| on.structures.get(id).map_or(&[][..], Vec::as_slice);
    let (ra, rb) = (of(a), of(b));
    let mut both: Vec<String> = ra.iter().filter(|r| rb.contains(r)).cloned().collect();
    if let Some(w) = worked {
        let on = |rs: &[String]| rs.iter().any(|r| w.contains(r));
        if on(ra) && on(rb) && !on(&both) {
            both.extend(ra.iter().filter(|r| w.contains(*r)).cloned());
        }
    }
    if both.is_empty() {
        // (One end on a route worked on is not enough: it goes with the
        // other end's.)
        let off = |r: &&String| worked.is_none_or(|w| !w.contains(*r));
        both.extend(ra.iter().chain(rb).filter(off).cloned());
        both.sort();
        both.dedup();
    }
    both
}

/// Section `s` with its first and last structure: "S3 (T4 to T9)".
pub fn section_ends(s: &ohl_line::Section) -> String {
    let end = |k: usize| s.points.get(k).map_or("", |p| p.structure.as_str());
    format!(
        "{} ({} to {})",
        s.id,
        end(0),
        end(s.points.len().saturating_sub(1))
    )
}

/// The value `id` made for `key`, made again when it changed: a window's
/// own list (its labels, its part of the line), what it says of it. The
/// key names what else the value is made from; the line's version, the
/// routes worked on and which model it is are added here.
pub fn kept_for<K, V>(
    ctx: &egui::Context,
    id: egui::Id,
    model: &Model,
    key: &K,
    make: impl FnOnce() -> V,
) -> Arc<V>
where
    K: PartialEq + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    /// The model, its line's version, the routes, the key; the value.
    type Kept<K, V> = Arc<(u64, u64, BTreeSet<String>, K, Arc<V>)>;
    let id = id.with("kept-for");
    let of = model.kept.object_rows.model;
    if let Some(k) = ctx.data(|d| d.get_temp::<Kept<K, V>>(id))
        && k.0 == of
        && k.1 == model.line_version
        && k.2 == model.work_routes
        && k.3 == *key
    {
        return k.4.clone();
    }
    let value = Arc::new(make());
    let kept: Kept<K, V> = Arc::new((
        of,
        model.line_version,
        model.work_routes.clone(),
        key.clone(),
        value.clone(),
    ));
    ctx.data_mut(|d| d.insert_temp(id, kept));
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| (*s).to_owned()).collect()
    }

    /// Six structures in the line's order on three routes: 2 on both north
    /// and south, 6 on none.
    fn rows(worked: Option<&[&str]>) -> Rows {
        let entries = [
            ("1", vec!["south"]),
            ("2", vec!["south", "north"]),
            ("3", vec!["north"]),
            ("4", vec!["east"]),
            ("5", vec!["north"]),
            ("6", vec![]),
        ]
        .into_iter()
        .map(|(id, r)| {
            let routes = r.into_iter().map(String::from).collect();
            Entry::new(id, format!("P{id}"), Some(&routes))
        })
        .collect();
        let line = ["north", "south", "east"].map(String::from);
        Rows::of(entries, worked.map(set).as_ref(), &line, Division::Routes)
    }

    fn keys(rows: &Rows, shown: &Shown) -> Vec<String> {
        shown
            .lines
            .iter()
            .map(|l| match l {
                Line::Row(k) => rows.row(*k).key.clone(),
                Line::Head(h) => format!("# {}", rows.heads[*h].1),
                Line::NoneWorked => "none".to_owned(),
                Line::Fold => "other routes".to_owned(),
                Line::Route(g) => format!("> {}", rows.groups[*g].0),
            })
            .collect()
    }

    /// The objects of the route worked on first, in the line's order, a
    /// shared one with them; the rest folded, each route folded too.
    #[test]
    fn those_worked_on_are_first_and_the_rest_folded() {
        let r = rows(Some(&["north"]));
        let closed = r.shown("", &Fold::default());
        assert_eq!(keys(&r, &closed), ["2", "3", "5", "other routes"]);
        assert_eq!((r.worked(), r.len()), (3, 6), "2 is shared: worked on");
        let mut fold = Fold {
            open: true,
            ..Fold::default()
        };
        assert_eq!(
            keys(&r, &r.shown("", &fold))[3..],
            [
                "other routes",
                "> Route south",
                "> Route east",
                "> On no route"
            ]
        );
        fold.routes = set(&["Route east"]);
        assert_eq!(
            keys(&r, &r.shown("", &fold))[4..],
            ["> Route south", "> Route east", "4", "> On no route"]
        );
        // Two routes: a heading each, the shared one under its first.
        let two = rows(Some(&["north", "south"]));
        assert_eq!(
            keys(&two, &two.shown("", &Fold::default())),
            [
                "# Route north",
                "2",
                "3",
                "5",
                "# Route south",
                "1",
                "other routes"
            ]
        );
        // Nothing of the route worked on in the list: said.
        let none = rows(Some(&["west"]));
        assert_eq!(
            keys(&none, &none.shown("", &Fold::default())),
            ["none", "other routes"]
        );
    }

    /// No route chosen (and every one ticked, which is the same:
    /// [`Model::set_work_routes`]): the plain list in the line's order.
    #[test]
    fn every_route_is_the_plain_list() {
        let r = rows(None);
        assert!(!r.has_others());
        assert_eq!(
            keys(&r, &r.shown("", &Fold::default())),
            ["1", "2", "3", "4", "5", "6"]
        );
    }

    /// The search: the routes worked on first, the others under an open
    /// *Other routes* with their route's name; the exact key is what Enter
    /// takes, wherever it is.
    #[test]
    fn the_search_looks_in_both() {
        let r = rows(Some(&["north"]));
        let all = r.shown("p", &Fold::default());
        assert_eq!(
            keys(&r, &all),
            ["2", "3", "5", "other routes", "1", "4", "6"]
        );
        assert_eq!((all.found.len(), all.found_worked), (6, 3));
        let one = r.shown("4", &Fold::default());
        assert_eq!(keys(&r, &one), ["other routes", "4"]);
        assert_eq!(one.best.map(|k| r.row(k).key.as_str()), Some("4"));
        assert_eq!(row_words(&r, one.found[0], true), "P4  · route east");
        let first = r.shown("p", &Fold::default()).best;
        assert_eq!(first.map(|k| r.row(k).key.as_str()), Some("2"));
        assert_eq!(
            keys(&r, &r.shown("south", &Fold::default())),
            ["2", "other routes", "1"],
            "by route too"
        );
    }

    /// The fold's row: how many, how many ticked; in a search how many
    /// found.
    #[test]
    fn the_fold_counts_what_is_ticked_inside() {
        let words = |n, t| fold_words("Other routes", n, None, t);
        assert_eq!(words(11_900, Some(3)), "Other routes (11 900, 3 ticked)");
        assert_eq!(words(11_900, Some(0)), "Other routes (11 900)");
        assert_eq!(
            words(11_900, Some(11_900)),
            "Other routes (11 900, all ticked)"
        );
        assert_eq!(words(7, None), "Other routes (7)");
        assert_eq!(
            fold_words("Other routes", 900, Some(12), Some(1)),
            "Other routes (12 of 900 found, 1 ticked)"
        );
        let r = rows(Some(&["north"]));
        let chosen = Some(vec!["1".into(), "2".into(), "6".into()]);
        let t = Ticked::of(&r, &chosen, Untouched::Every);
        assert_eq!((t.worked, t.others), (1, 2));
        assert_eq!(t.groups, [1, 0, 1]);
    }

    /// A span is of the routes worked on when both its structures are on
    /// one, else of the others'.
    #[test]
    fn a_span_with_one_end_worked_on_is_the_others() {
        let mut on = crate::model::RoutesOf::of(
            &ohl_line::Line::load(
                &crate::tests::root().join("examples/synthetic-line/synthetic-line.ohl.json"),
            )
            .unwrap(),
        );
        on.structures = [("A", "north"), ("B", "north"), ("C", "south")]
            .into_iter()
            .map(|(s, r)| (s.to_owned(), vec![r.to_owned()]))
            .collect();
        let w = set(&["north"]);
        assert_eq!(span_routes(&on, Some(&w), "A", "B"), ["north"]);
        assert_eq!(span_routes(&on, Some(&w), "B", "C"), ["south"]);
        assert_eq!(span_routes(&on, None, "B", "C"), ["north", "south"]);
    }
}
