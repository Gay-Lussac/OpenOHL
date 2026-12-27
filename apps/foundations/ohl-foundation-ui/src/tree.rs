// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Single changes in a TOML text, by the way to a value: `footing.depth`,
//! `footing.pile.0.casing.wall` (rows counted from 0). All else in the text
//! stays, comments and unknown keys too.

use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

/// A table of the text, on lines of its own or in one.
pub(crate) enum Node<'a> {
    Lines(&'a mut Table),
    Inline(&'a mut InlineTable),
}

impl<'a> Node<'a> {
    fn table(self) -> &'a mut dyn TableLike {
        match self {
            Self::Lines(t) => t,
            Self::Inline(t) => t,
        }
    }

    /// The table `key` in it (with `row`: that row of it); `make`: made where
    /// there is none.
    fn child(self, key: &str, row: Option<usize>, make: bool) -> Option<Self> {
        match (self, row) {
            (Self::Lines(t), None) => {
                if make && !t.contains_key(key) {
                    t.insert(key, Item::Table(apart()));
                }
                match t.get_mut(key)? {
                    Item::Table(t) => Some(Self::Lines(t)),
                    Item::Value(Value::InlineTable(t)) => Some(Self::Inline(t)),
                    _ => None,
                }
            }
            (Self::Lines(t), Some(k)) => match t.get_mut(key)? {
                Item::ArrayOfTables(a) => a.get_mut(k).map(Self::Lines),
                Item::Value(Value::Array(a)) => {
                    a.get_mut(k)?.as_inline_table_mut().map(Self::Inline)
                }
                _ => None,
            },
            (Self::Inline(t), None) => {
                if make && !t.contains_key(key) {
                    t.insert(key, InlineTable::new().into());
                }
                t.get_mut(key)?.as_inline_table_mut().map(Self::Inline)
            }
            (Self::Inline(t), Some(k)) => {
                let row = t.get_mut(key)?.as_array_mut()?.get_mut(k)?;
                row.as_inline_table_mut().map(Self::Inline)
            }
        }
    }
}

/// A new table, an empty line above it.
fn apart() -> Table {
    let mut t = Table::new();
    t.decor_mut().set_prefix("\n");
    t
}

/// The table the way `way` leads to.
pub(crate) fn at<'a>(doc: &'a mut DocumentMut, way: &str, make: bool) -> Option<Node<'a>> {
    let mut node = Node::Lines(doc.as_table_mut());
    let mut steps = way.split('.').filter(|s| !s.is_empty()).peekable();
    while let Some(key) = steps.next() {
        let row = steps.peek().and_then(|s| s.parse().ok());
        if row.is_some() {
            steps.next();
        }
        node = node.child(key, row, make)?;
    }
    Some(node)
}

/// The way to the table a value is in, and its key there.
pub(crate) fn split(way: &str) -> (&str, &str) {
    way.rsplit_once('.').unwrap_or(("", way))
}

const NO_TABLE: &str = "the file has no table for it";

/// Writes `value` at `way`: into what is there, with its comment. A value
/// with its origin (`{ value = …, origin = … }`) keeps the origin.
pub(crate) fn set(doc: &mut DocumentMut, way: &str, value: Value) -> Result<(), String> {
    let (table, key) = split(way);
    let t = at(doc, table, true).ok_or(NO_TABLE)?.table();
    match t.get_mut(key) {
        Some(item) => {
            let given = item
                .as_table_like()
                .is_some_and(|t| t.contains_key("value"));
            if given {
                let t = item.as_table_like_mut().ok_or(NO_TABLE)?;
                let old = t.get_mut("value").ok_or(NO_TABLE)?;
                over(old, value);
            } else {
                over(item, value);
            }
        }
        None => {
            t.insert(key, Item::Value(value));
        }
    }
    Ok(())
}

/// `value` instead of `item`, with what stands round it.
fn over(item: &mut Item, mut value: Value) {
    if let Some(old) = item.as_value() {
        *value.decor_mut() = old.decor().clone();
    }
    *item = Item::Value(value);
}

/// Writes `text` as a comment behind the value at `way`, where it has a line of
/// its own.
pub(crate) fn comment(doc: &mut DocumentMut, way: &str, text: &str) {
    let (table, key) = split(way);
    if let Some(Node::Lines(t)) = at(doc, table, false)
        && let Some(v) = t.get_mut(key).and_then(Item::as_value_mut)
    {
        v.decor_mut().set_suffix(format!("  # {text}"));
    }
}

/// Adds `text` to the comment behind the value at `way`, where it has a line of
/// its own and does not say it yet.
pub(crate) fn remark(doc: &mut DocumentMut, way: &str, text: &str) {
    let (table, key) = split(way);
    if let Some(Node::Lines(t)) = at(doc, table, false)
        && let Some(v) = t.get_mut(key).and_then(Item::as_value_mut)
    {
        let old = v.decor().suffix().and_then(|s| s.as_str()).unwrap_or("");
        let old = old.trim_end();
        if !old.contains(text) {
            let new = match old.contains('#') {
                true => format!("{old}; {text}"),
                false => format!("  # {text}"),
            };
            v.decor_mut().set_suffix(new);
        }
    }
}

/// A value read, to be written (none: of a kind no file here has).
pub(crate) fn value_of(v: &toml::Value) -> Option<Value> {
    Some(match v {
        toml::Value::String(s) => s.as_str().into(),
        toml::Value::Integer(i) => (*i).into(),
        toml::Value::Float(f) => (*f).into(),
        toml::Value::Boolean(b) => (*b).into(),
        toml::Value::Array(a) => {
            let all: Option<Vec<Value>> = a.iter().map(value_of).collect();
            Array::from_iter(all?).into()
        }
        toml::Value::Table(t) => {
            let mut out = InlineTable::new();
            for (k, v) in t {
                out.insert(k, value_of(v)?);
            }
            out.into()
        }
        toml::Value::Datetime(_) => return None,
    })
}

/// A table read, to be written as one of its own.
pub(crate) fn table_of(t: &toml::Table) -> Option<Table> {
    let mut out = apart();
    for (k, v) in t {
        out.insert(k, Item::Value(value_of(v)?));
    }
    Some(out)
}

/// `new` put behind the other rows at `way`, on lines of its own.
pub(crate) fn add_row(doc: &mut DocumentMut, way: &str, new: Table) -> Result<usize, String> {
    let last = match rows(doc, way) {
        Some(Rows::Lines(a)) => a.len(),
        Some(Rows::Inline(a)) => a.len(),
        None => 0,
    };
    row(doc, way, last.saturating_sub(1), Move::Add)?;
    match rows(doc, way).ok_or(NO_TABLE)? {
        Rows::Lines(a) => {
            let t = a.get_mut(last).ok_or(NO_TABLE)?;
            for (k, v) in new {
                t.insert(&k, v);
            }
        }
        Rows::Inline(a) => {
            let t = (a.get_mut(last).and_then(Value::as_inline_table_mut)).ok_or(NO_TABLE)?;
            for (k, v) in new {
                t.insert(&k, v.into_value().map_err(|_| NO_TABLE)?);
            }
        }
    }
    Ok(last)
}

/// Takes `key` out, with its table or rows.
pub(crate) fn remove(doc: &mut DocumentMut, way: &str) {
    let (table, key) = split(way);
    if let Some(n) = at(doc, table, false) {
        n.table().remove(key);
    }
}

/// Writes `text` as `key` (`origin`, `source`) of the value at `way`; empty:
/// taken out, and a value left alone becomes a plain one again.
pub(crate) fn describe(
    doc: &mut DocumentMut,
    way: &str,
    key: &str,
    text: &str,
) -> Result<(), String> {
    let (table, name) = split(way);
    let t = at(doc, table, false).ok_or(NO_TABLE)?.table();
    let item = t.get_mut(name).ok_or("no value to say it of")?;
    if let Some(plain) = item.as_value().filter(|v| !v.is_inline_table()) {
        if text.is_empty() {
            return Ok(());
        }
        let decor = plain.decor().clone();
        let mut inner = plain.clone();
        inner.decor_mut().clear();
        let mut full = InlineTable::new();
        full.insert("value", inner);
        let mut full = Value::InlineTable(full);
        *full.decor_mut() = decor;
        *item = Item::Value(full);
    }
    let full = item.as_table_like_mut().ok_or(NO_TABLE)?;
    if text.is_empty() {
        full.remove(key);
    } else if let Some(old) = full.get_mut(key) {
        over(old, text.into());
    } else {
        full.insert(key, Item::Value(text.into()));
    }
    if let Item::Value(Value::InlineTable(full)) = item
        && full.len() == 1
        && let Some(value) = full.get("value").cloned()
    {
        over(item, value);
    }
    if let Item::Value(Value::InlineTable(full)) = item {
        full.fmt();
    }
    Ok(())
}

/// Makes the empty table `way`: in one line where `inline` or where its
/// place is written in one.
pub(crate) fn add_table(doc: &mut DocumentMut, way: &str, inline: bool) -> Result<(), String> {
    let (table, key) = split(way);
    match at(doc, table, true).ok_or(NO_TABLE)? {
        Node::Lines(t) if !inline => {
            t.insert(key, Item::Table(apart()));
        }
        n => {
            n.table()
                .insert(key, Item::Value(InlineTable::new().into()));
        }
    }
    Ok(())
}

/// Makes the table `to` like the table `from`.
pub(crate) fn copy(doc: &mut DocumentMut, from: &str, to: &str) -> Result<(), String> {
    let (table, key) = split(from);
    let mut item = match at(doc, table, false).ok_or(NO_TABLE)? {
        Node::Lines(t) => t.get(key).cloned(),
        Node::Inline(t) => t.get(key).cloned().map(Item::Value),
    }
    .ok_or(NO_TABLE)?;
    if let Item::Table(t) = &mut item {
        placed_after(t);
        t.decor_mut().set_prefix("\n");
    }
    let (table, key) = split(to);
    let into = at(doc, table, true).ok_or(NO_TABLE)?.table();
    match into.get_mut(key) {
        // (What stands round it stays.)
        Some(old) => match item.into_value() {
            Ok(v) if old.is_value() => over(old, v),
            Ok(v) => *old = Item::Value(v),
            Err(i) => *old = i,
        },
        None => {
            into.insert(key, item);
        }
    }
    Ok(())
}

/// The rows at `way`, those written in one line each and the others.
enum Rows<'a> {
    Lines(&'a mut ArrayOfTables),
    Inline(&'a mut Array),
}

fn rows<'a>(doc: &'a mut DocumentMut, way: &str) -> Option<Rows<'a>> {
    let (table, key) = split(way);
    match at(doc, table, false)? {
        Node::Lines(t) => match t.get_mut(key)? {
            Item::ArrayOfTables(a) => Some(Rows::Lines(a)),
            Item::Value(Value::Array(a)) => Some(Rows::Inline(a)),
            _ => None,
        },
        Node::Inline(t) => t.get_mut(key)?.as_array_mut().map(Rows::Inline),
    }
}

/// What is done with a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Move {
    /// An empty one below it.
    Add,
    /// One like it below it.
    Copy,
    Remove,
    Up,
    Down,
}

/// Does `what` with row `k` of the rows at `way` (made where there are none).
pub(crate) fn row(doc: &mut DocumentMut, way: &str, k: usize, what: Move) -> Result<(), String> {
    if rows(doc, way).is_none() {
        let (table, key) = split(way);
        match at(doc, table, true).ok_or(NO_TABLE)? {
            Node::Lines(t) => t.insert(key, Item::ArrayOfTables(ArrayOfTables::new())),
            Node::Inline(t) => t.insert(key, Array::new().into()).map(Item::Value),
        };
    }
    let below = |len: usize| (k + 1).min(len);
    match rows(doc, way).ok_or(NO_TABLE)? {
        Rows::Lines(a) => {
            let new = match what {
                Move::Add => Some(apart()),
                Move::Copy => a.get(k).cloned(),
                _ => None,
            };
            if let Some(mut t) = new {
                // (Its place in the text from its place among the rows; the
                // comment above belongs to the first one.)
                placed_after(&mut t);
                t.decor_mut().set_prefix("\n");
                a.insert(below(a.len()), t);
            } else if what == Move::Remove && k < a.len() {
                a.remove(k);
            } else if let Some(j) = other(k, what, a.len()) {
                let (first, second) = (k.min(j), k.max(j));
                let mut late = a.remove(second);
                let mut early = a.remove(first);
                let (p, q) = (early.position(), late.position());
                early.set_position(q);
                late.set_position(p);
                a.insert(first, late);
                a.insert(second, early);
            }
        }
        Rows::Inline(a) => match what {
            Move::Add => a.insert(below(a.len()), InlineTable::new()),
            Move::Copy => {
                if let Some(v) = a.get(k).cloned() {
                    a.insert_formatted(below(a.len()), v);
                }
            }
            Move::Remove if k < a.len() => {
                a.remove(k);
            }
            _ => {
                if let Some(j) = other(k, what, a.len()) {
                    let v = a.remove(k);
                    a.insert_formatted(j, v);
                }
            }
        },
    }
    Ok(())
}

/// The text `key` of a row.
fn text_of<'r>(row: &'r dyn TableLike, key: &str) -> Option<&'r str> {
    row.get(key)?.as_str()
}

/// The names of the rows at `way`, "" where one has none.
pub(crate) fn names(doc: &mut DocumentMut, way: &str) -> Vec<String> {
    let of = |t: &dyn TableLike| text_of(t, "name").unwrap_or_default().to_owned();
    match rows(doc, way) {
        Some(Rows::Lines(a)) => a.iter().map(|t| of(t)).collect(),
        Some(Rows::Inline(a)) => (a.iter())
            .map(|v| v.as_inline_table().map_or(String::new(), |t| of(t)))
            .collect(),
        None => Vec::new(),
    }
}

/// Writes how deep the layer `name` goes in borehole `k`, where the ground's
/// layers have it among the others there; none: it is not there.
pub(crate) fn found(
    doc: &mut DocumentMut,
    k: usize,
    name: &str,
    to: Option<Value>,
) -> Result<(), String> {
    let order = names(doc, "layer");
    let way = format!("borehole.{k}.layer");
    let there = names(doc, &way);
    let row_of = there.iter().position(|n| n == name);
    match (row_of, to) {
        (Some(j), Some(to)) => set(doc, &format!("{way}.{j}.to"), to),
        (Some(j), None) => row(doc, &way, j, Move::Remove),
        (None, None) => Ok(()),
        (None, Some(to)) => {
            let place = |n: &str| order.iter().position(|o| o == n);
            // (Below the last that stands above it.)
            let j = (there.iter())
                .rposition(|n| place(n) < place(name))
                .map_or(0, |j| j + 1);
            if rows(doc, &way).is_none() {
                let hole = at(doc, &format!("borehole.{k}"), false).ok_or(NO_TABLE)?;
                (hole.table()).insert("layer", Item::Value(Array::new().into()));
            }
            match rows(doc, &way).ok_or(NO_TABLE)? {
                Rows::Lines(a) => {
                    let mut t = apart();
                    t.insert("name", name.into());
                    t.insert("to", Item::Value(to));
                    a.insert(j, t);
                }
                Rows::Inline(a) => {
                    let mut t = InlineTable::new();
                    t.insert("name", name.into());
                    t.insert("to", to);
                    a.insert(j, t);
                }
            }
            Ok(())
        }
    }
}

/// Names layer `k` of the ground anew, in the boreholes too.
pub(crate) fn rename_layer(doc: &mut DocumentMut, k: usize, name: &str) -> Result<(), String> {
    let old = names(doc, "layer").get(k).cloned().unwrap_or_default();
    set(doc, &format!("layer.{k}.name"), name.into())?;
    for b in 0..names(doc, "borehole").len() {
        let way = format!("borehole.{b}.layer");
        for (j, n) in names(doc, &way).iter().enumerate() {
            if *n == old && !old.is_empty() {
                set(doc, &format!("{way}.{j}.name"), name.into())?;
            }
        }
    }
    Ok(())
}

/// The first borehole, in the structure's middle, with the depths the layers
/// have and that of the water. The lowest layer has none yet: where the
/// borehole ended is for the user to say. What has an origin of its own, or
/// a slope, stays where it is.
pub(crate) fn first_borehole(doc: &mut DocumentMut) -> Result<(), String> {
    let mut layers = Array::new();
    for k in 0..names(doc, "layer").len() {
        let mut t = InlineTable::new();
        let layer = at(doc, &format!("layer.{k}"), false)
            .ok_or(NO_TABLE)?
            .table();
        let name = text_of(layer, "name").unwrap_or_default().to_owned();
        t.insert("name", name.into());
        if let Some(Item::Value(mut to)) = layer.remove("to") {
            to.decor_mut().clear();
            t.insert("to", to);
        }
        layers.push(t);
    }
    row(doc, "borehole", 0, Move::Add)?;
    set(doc, "borehole.0.name", "1".into())?;
    set(doc, "borehole.0.at", Array::from_iter([0.0, 0.0]).into())?;
    for (theirs, own) in [("depth", "water"), ("none_down_to", "no_water_to")] {
        let Some(water) = at(doc, "water", false).map(Node::table) else {
            break;
        };
        let plain = water.get(theirs).and_then(Item::as_value);
        if let Some(mut v) = plain.filter(|v| !v.is_inline_table()).cloned() {
            v.decor_mut().clear();
            water.remove(theirs);
            if water.is_empty() {
                remove(doc, "water");
            }
            set(doc, &format!("borehole.0.{own}"), v)?;
        }
    }
    set(doc, "borehole.0.layer", layers.into())
}

/// The row a row changes places with.
fn other(k: usize, what: Move, rows: usize) -> Option<usize> {
    match what {
        Move::Up => k.checked_sub(1),
        Move::Down => Some(k + 1).filter(|j| *j < rows),
        _ => None,
    }
    .filter(|_| k < rows)
}

/// Its place in the text follows from what it stands in, and that of all in
/// it.
fn placed_after(t: &mut Table) {
    t.set_position(None);
    for (_, item) in t.iter_mut() {
        match item {
            Item::Table(t) => placed_after(t),
            Item::ArrayOfTables(a) => a.iter_mut().for_each(placed_after),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"# head
id = "g"     # its id
colour = "red"

# the first
[[layer]]
name = "a"
to = "1 m"   # measured
weight = { value = "19 kN/m3", origin = "test" }  # heavy

# the second
[[layer]]
name = "b"
"#;

    fn done(f: impl FnOnce(&mut DocumentMut)) -> String {
        let mut doc: DocumentMut = TEXT.parse().unwrap();
        f(&mut doc);
        doc.to_string()
    }

    #[test]
    fn a_value_changes_and_nothing_else() {
        let t = done(|d| {
            set(d, "layer.0.to", "2 m".into()).unwrap();
            set(d, "layer.0.weight", "20 kN/m3".into()).unwrap();
        });
        let hand = TEXT.replace("\"1 m\"", "\"2 m\"").replace("19 kN", "20 kN");
        assert_eq!(t, hand);
        // The origin added and taken out again.
        let t = done(|d| describe(d, "layer.0.to", "origin", "typical").unwrap());
        assert!(
            t.contains("to = { value = \"1 m\", origin = \"typical\" }   # measured"),
            "{t}"
        );
        let t = done(|d| {
            describe(d, "layer.0.to", "origin", "typical").unwrap();
            describe(d, "layer.0.to", "origin", "").unwrap();
        });
        assert_eq!(t, TEXT);
        let t = done(|d| describe(d, "layer.0.weight", "origin", "").unwrap());
        assert!(t.contains("weight = \"19 kN/m3\"  # heavy"), "{t}");
    }

    #[test]
    fn the_depths_go_into_boreholes() {
        let text = |d: &DocumentMut| d.to_string().parse::<toml::Table>().unwrap();
        let mut d: DocumentMut = format!("{TEXT}\n[water]\ndepth = \"2 m\"\n")
            .parse()
            .unwrap();
        first_borehole(&mut d).unwrap();
        let t = text(&d);
        assert!(t.get("water").is_none() && t["layer"][0].get("to").is_none());
        let b = &t["borehole"][0];
        assert_eq!(b["water"].as_str(), Some("2 m"));
        assert_eq!(b["layer"][0]["to"].as_str(), Some("1 m"));
        assert!(b["layer"][1].get("to").is_none());
        // A second one; the layers go in their order, whichever is typed
        // first, and out again.
        row(&mut d, "borehole", 0, Move::Add).unwrap();
        set(&mut d, "borehole.1.name", "2".into()).unwrap();
        found(&mut d, 1, "b", Some("4 m".into())).unwrap();
        found(&mut d, 1, "a", Some("3 m".into())).unwrap();
        found(&mut d, 1, "b", Some("5 m".into())).unwrap();
        assert_eq!(names(&mut d, "borehole.1.layer"), ["a", "b"]);
        assert_eq!(
            text(&d)["borehole"][1]["layer"][1]["to"].as_str(),
            Some("5 m")
        );
        // A new name is the boreholes' too.
        rename_layer(&mut d, 0, "Loam").unwrap();
        assert_eq!(names(&mut d, "borehole.0.layer"), ["Loam", "b"]);
        assert_eq!(names(&mut d, "borehole.1.layer"), ["Loam", "b"]);
        found(&mut d, 1, "Loam", None).unwrap();
        assert_eq!(names(&mut d, "borehole.1.layer"), ["b"]);
        assert!(d.to_string().contains("# the first"));
    }

    #[test]
    fn tables_and_rows_come_and_go() {
        let t = done(|d| {
            add_table(d, "water", false).unwrap();
            set(d, "water.depth", "1 m".into()).unwrap();
        });
        assert_eq!(t, format!("{TEXT}\n[water]\ndepth = \"1 m\"\n"));
        let t = done(|d| row(d, "layer", 0, Move::Down).unwrap());
        assert!(t.find("name = \"b\"") < t.find("# the first"), "{t}");
        assert!(t.starts_with("# head\nid = \"g\"     # its id\n"), "{t}");
        let back = {
            let mut d: DocumentMut = t.parse().unwrap();
            row(&mut d, "layer", 1, Move::Up).unwrap();
            d.to_string()
        };
        assert_eq!(back, TEXT);
        let t = done(|d| row(d, "layer", 0, Move::Copy).unwrap());
        let names: Vec<&str> = t.lines().filter(|l| l.starts_with("name")).collect();
        assert_eq!(names, ["name = \"a\"", "name = \"a\"", "name = \"b\""]);
        let t = done(|d| row(d, "layer", 0, Move::Remove).unwrap());
        assert!(!t.contains("the first") && t.contains("colour = \"red\""));
        // Rows where there were none, and rows written in one line.
        let mut d: DocumentMut = "[footing]\nlength = 2\n\n[concrete]\n".parse().unwrap();
        row(&mut d, "footing.pile", 0, Move::Add).unwrap();
        set(&mut d, "footing.pile.0.length", "9 m".into()).unwrap();
        add_table(&mut d, "footing.pile.0.casing", true).unwrap();
        set(&mut d, "footing.pile.0.casing.wall", "8 mm".into()).unwrap();
        assert_eq!(
            d.to_string(),
            "[footing]\nlength = 2\n\n[[footing.pile]]\nlength = \"9 m\"\n\
             casing = { wall = \"8 mm\" }\n\n[concrete]\n"
        );
        let mut d: DocumentMut = "layer = [{ name = \"a\" }, { name = \"b\" }]\n"
            .parse()
            .unwrap();
        row(&mut d, "layer", 1, Move::Up).unwrap();
        set(&mut d, "layer.0.to", "1 m".into()).unwrap();
        let t: toml::Table = d.to_string().parse().unwrap();
        assert_eq!(t["layer"][0]["name"].as_str(), Some("b"));
        assert_eq!(t["layer"][0]["to"].as_str(), Some("1 m"));
        assert_eq!(t["layer"][1]["name"].as_str(), Some("a"));
    }
}
