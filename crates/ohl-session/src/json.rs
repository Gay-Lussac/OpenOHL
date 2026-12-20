// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! An object's value as the session keeps it: its compact JSON text,
//! read into a tree when asked (2026-12-20: on a country network the
//! 88 325 values held as trees took 707 MB, as text 232 MB) — except a
//! value of few parts holding long texts (a library file kept with the
//! line: 1 420 of them, 134 MB), kept as its tree: as a tree it takes no
//! more, and its text is read without unescaping it again.
//!
//! The text is the one written for the tree (`serde_json`, keys in their
//! order, the shortest digits giving each number back), which is what the
//! project file holds, what a revision hashes ([`crate::versions::canonical`])
//! and what a save writes: the same tree, the same text, to the byte.

use serde::de::DeserializeOwned;
use serde_json::Value;
use std::borrow::Cow;
use std::sync::Arc;

/// An object's value: its compact JSON text (or its tree, [`Json::of`]),
/// shared (not copied) by the lines, states and revisions holding it
/// unchanged.
#[derive(Clone)]
pub struct Json(Held);

#[derive(Clone)]
enum Held {
    Text(Arc<str>),
    Tree(Arc<Value>),
}

/// A tree of at most this many parts...
const FEW_PARTS: usize = 8;
/// ...holding texts of at least this many bytes is kept as its tree.
const LONG: usize = 1024;

/// Whether tree `v` is kept as its tree: few parts, long texts (its
/// strings and keys of [`LONG`] bytes or more), seen without writing it.
fn lean(v: &Value) -> bool {
    fn walk(v: &Value, left: &mut usize, bytes: &mut usize) -> bool {
        if *left == 0 {
            return false;
        }
        *left -= 1;
        match v {
            Value::Array(a) => a.iter().all(|x| walk(x, left, bytes)),
            Value::Object(m) => m.iter().all(|(k, x)| {
                *bytes += k.len();
                walk(x, left, bytes)
            }),
            Value::String(s) => {
                *bytes += s.len();
                true
            }
            _ => true,
        }
    }
    let (mut left, mut bytes) = (FEW_PARTS, 0);
    walk(v, &mut left, &mut bytes) && bytes >= LONG
}

impl Json {
    /// The value of tree `v`.
    pub fn of(v: &Value) -> Self {
        if lean(v) {
            Self(Held::Tree(Arc::new(v.clone())))
        } else {
            Self(Held::Text(Arc::from(v.to_string())))
        }
    }

    /// The value of tree `v`, taken.
    pub fn of_tree(v: Value) -> Self {
        if lean(&v) {
            Self(Held::Tree(Arc::new(v)))
        } else {
            Self(Held::Text(Arc::from(v.to_string())))
        }
    }

    /// The value of a text read (a project file's row): kept as it is when
    /// it is the text written for its tree, else as that text (a text
    /// written by other means: spaces, keys in another order). Refused
    /// when it is not JSON.
    pub fn read(text: String) -> Result<Self, serde_json::Error> {
        let tree: Value = serde_json::from_str(&text)?;
        if lean(&tree) {
            return Ok(Self(Held::Tree(Arc::new(tree))));
        }
        let written = tree.to_string();
        Ok(Self(Held::Text(Arc::from(if written == text {
            text
        } else {
            written
        }))))
    }

    /// The value of a revision's blob: kept as it is (a blob is the text
    /// written for its tree, [`crate::versions::canonical`], and stored
    /// under its hash), only checked to be JSON, not read into a tree and
    /// written again as [`Json::read`] does. Refused when it is not JSON.
    pub fn of_blob(text: String) -> Result<Self, serde_json::Error> {
        if parts_of(&text)? <= FEW_PARTS && text.len() >= LONG {
            return Ok(Self::of_tree(serde_json::from_str(&text)?));
        }
        Ok(Self(Held::Text(Arc::from(text))))
    }

    /// The text: compact JSON, as saved and hashed.
    pub fn text(&self) -> Cow<'_, str> {
        match &self.0 {
            Held::Text(t) => Cow::Borrowed(t),
            Held::Tree(v) => Cow::Owned(v.to_string()),
        }
    }

    /// The tree.
    pub fn value(&self) -> Value {
        match &self.0 {
            Held::Text(t) => serde_json::from_str(t).expect("a value kept is JSON"),
            Held::Tree(v) => (**v).clone(),
        }
    }

    /// The value read as a `T`.
    pub fn parse<T: DeserializeOwned>(&self) -> Result<T, serde_json::Error> {
        match &self.0 {
            Held::Text(t) => serde_json::from_str(t),
            Held::Tree(v) => T::deserialize(&**v),
        }
    }

    /// The value read as a `T` borrowing from what is kept (its strings
    /// without escapes not copied).
    pub fn parse_in<'a, T: serde::Deserialize<'a>>(&'a self) -> Result<T, serde_json::Error> {
        match &self.0 {
            Held::Text(t) => serde_json::from_str(t),
            Held::Tree(v) => T::deserialize(&**v),
        }
    }

    /// Field `key` of the value (none: not an object, or no such field).
    pub fn get(&self, key: &str) -> Option<Value> {
        match &self.0 {
            Held::Tree(v) => v.get(key).cloned(),
            Held::Text(_) => match self.value() {
                Value::Object(mut m) => m.remove(key),
                _ => None,
            },
        }
    }

    /// Field `key` of the value when it is a string.
    pub fn get_str(&self, key: &str) -> Option<String> {
        match self.get(key)? {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Whether both are one kept value (one shared copy).
    pub fn ptr_eq(a: &Self, b: &Self) -> bool {
        match (&a.0, &b.0) {
            (Held::Text(x), Held::Text(y)) => Arc::ptr_eq(x, y),
            (Held::Tree(x), Held::Tree(y)) => Arc::ptr_eq(x, y),
            _ => false,
        }
    }

    /// Whether both are the same to the bit (their texts the same: 0.0
    /// and −0.0 differ).
    pub fn same(a: &Self, b: &Self) -> bool {
        match (&a.0, &b.0) {
            _ if Self::ptr_eq(a, b) => true,
            (Held::Text(x), Held::Text(y)) => x == y,
            (Held::Tree(x), Held::Tree(y)) => same_tree(x, y),
            _ => a.text() == b.text(),
        }
    }

    /// Whether the value equals tree `v` as trees compare (`==`: 0.0 and
    /// −0.0 equal).
    pub fn is(&self, v: &Value) -> bool {
        match &self.0 {
            Held::Tree(t) => **t == *v,
            Held::Text(t) => {
                let text = v.to_string();
                **t == *text || (maybe_zero(t, &text) && self.value() == *v)
            }
        }
    }

    /// The bytes of its text.
    pub fn len(&self) -> usize {
        self.text().len()
    }

    /// Whether the text is empty (never: a value kept is JSON).
    pub fn is_empty(&self) -> bool {
        self.text().is_empty()
    }
}

/// The parts of JSON text `text` (each value, array and object one),
/// counted as it is checked, no tree made.
fn parts_of(text: &str) -> Result<usize, serde_json::Error> {
    use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
    struct Count<'a>(&'a mut usize);
    impl<'de> DeserializeSeed<'de> for Count<'_> {
        type Value = ();
        fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            *self.0 += 1;
            d.deserialize_any(self)
        }
    }
    impl<'de> Visitor<'de> for Count<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("JSON")
        }
        fn visit_bool<E>(self, _: bool) -> Result<(), E> {
            Ok(())
        }
        fn visit_i64<E>(self, _: i64) -> Result<(), E> {
            Ok(())
        }
        fn visit_u64<E>(self, _: u64) -> Result<(), E> {
            Ok(())
        }
        fn visit_f64<E>(self, _: f64) -> Result<(), E> {
            Ok(())
        }
        fn visit_str<E>(self, _: &str) -> Result<(), E> {
            Ok(())
        }
        fn visit_unit<E>(self) -> Result<(), E> {
            Ok(())
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
            while a.next_element_seed(Count(&mut *self.0))?.is_some() {}
            Ok(())
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<(), A::Error> {
            while a.next_key::<serde::de::IgnoredAny>()?.is_some() {
                a.next_value_seed(Count(&mut *self.0))?;
            }
            Ok(())
        }
    }
    let mut n = 0;
    let mut d = serde_json::Deserializer::from_str(text);
    Count(&mut n).deserialize(&mut d)?;
    d.end()?;
    Ok(n)
}

/// [`Json::read`] of each text given (none: none), on every core, in
/// their order.
pub(crate) fn read_all<'a>(
    texts: impl Iterator<Item = Option<&'a String>>,
) -> Vec<Option<Result<Json, serde_json::Error>>> {
    let texts: Vec<Option<&String>> = texts.collect();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let read = |part: &[Option<&String>]| -> Vec<Option<Result<Json, serde_json::Error>>> {
        part.iter()
            .map(|t| t.map(|t| Json::read(t.clone())))
            .collect()
    };
    if threads < 2 || texts.len() < 1000 {
        return read(&texts);
    }
    let chunk = texts.len().div_ceil(threads * 4);
    std::thread::scope(|s| {
        let parts: Vec<_> = texts
            .chunks(chunk)
            .map(|part| s.spawn(move || read(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

/// Whether two trees write the same text: as `==`, numbers by their text
/// (0.0 and −0.0 differ), keys in their order.
fn same_tree(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.to_string() == y.to_string(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same_tree(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((kx, x), (ky, y))| kx == ky && same_tree(x, y))
        }
        _ => a == b,
    }
}

/// Whether two texts that differ may still be of trees equal as trees
/// compare: only where one holds a −0 (−0.0 == 0.0).
fn maybe_zero(a: &str, b: &str) -> bool {
    a.contains("-0") || b.contains("-0")
}

/// As trees compare (`==`, 0.0 and −0.0 equal), as the values held as
/// trees compared before.
impl PartialEq for Json {
    fn eq(&self, other: &Self) -> bool {
        if Self::ptr_eq(self, other) {
            return true;
        }
        match (&self.0, &other.0) {
            (Held::Text(a), Held::Text(b)) => {
                a == b || (maybe_zero(a, b) && self.value() == other.value())
            }
            (Held::Tree(a), _) => other.is(a),
            (_, Held::Tree(b)) => self.is(b),
        }
    }
}

impl PartialEq<Value> for Json {
    fn eq(&self, other: &Value) -> bool {
        self.is(other)
    }
}

impl From<Value> for Json {
    fn from(v: Value) -> Self {
        Self::of_tree(v)
    }
}

impl From<&Value> for Json {
    fn from(v: &Value) -> Self {
        Self::of(v)
    }
}

impl std::fmt::Debug for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The text kept is the one written for the tree, whatever was read;
    /// read back, the same tree; compared as trees compare, and to the bit
    /// by [`Json::same`].
    #[test]
    fn a_value_kept_as_text_is_its_tree() {
        let v = json!({"b": [1, -2, 0.1, 1e300, 2.5e-8, "é\"\n"], "a": {"z": null, "y": true}});
        let j = Json::of(&v);
        assert_eq!(j.text(), v.to_string());
        assert_eq!(j.value(), v);
        assert_eq!(j.text(), crate::versions::canonical(&v));
        let spaced = Json::read(serde_json::to_string_pretty(&v).unwrap()).unwrap();
        assert_eq!(spaced.text(), j.text());
        assert!(Json::read("{\"a\":".into()).is_err());
        assert!(j == spaced && j.is(&v) && j == v);
        assert!(!j.is(&json!({"a": 1})));
        // A blob kept as it is, checked to be JSON.
        let blob = Json::of_blob(v.to_string()).unwrap();
        assert!(matches!(blob.0, Held::Text(_)) && Json::same(&blob, &j));
        assert!(Json::of_blob("{\"a\":".into()).is_err());
        assert!(Json::of_blob("{} {}".into()).is_err());
        assert_eq!(parts_of(&v.to_string()).unwrap(), 11);
        // 0.0 and −0.0: equal as trees, not to the bit.
        let (p, n) = (Json::of(&json!({"x": 0.0})), Json::of(&json!({"x": -0.0})));
        assert_ne!(p.text(), n.text());
        assert!(p == n && p.is(&json!({"x": -0.0})));
        assert!(!Json::same(&p, &n));
        assert_eq!(p.get("x"), Some(json!(0.0)));
        assert_eq!(p.get("y"), None);
        // Every number given back to the bit.
        for x in [
            0.1,
            1.0 / 3.0,
            6.02214076e23,
            -1.7976931348623157e308,
            5e-324,
        ] {
            let j = Json::of(&json!(x));
            assert_eq!(j.parse::<f64>().unwrap().to_bits(), f64::to_bits(x));
        }
    }

    /// A value of few parts and long texts (a library file) is kept as
    /// its tree, and is to everything else what its text is.
    #[test]
    fn a_library_file_is_kept_as_its_tree() {
        let text = "a = \"b\"\n".repeat(200);
        let v = json!({"kind": "cables", "name": "x.toml", "text": text});
        let j = Json::of(&v);
        assert!(matches!(j.0, Held::Tree(_)));
        let read = Json::read(serde_json::to_string_pretty(&v).unwrap()).unwrap();
        assert!(matches!(read.0, Held::Tree(_)));
        let as_text = Json(Held::Text(Arc::from(v.to_string())));
        assert_eq!(j.text(), v.to_string());
        assert_eq!(j.text(), crate::versions::canonical(&v));
        assert!(j == as_text && as_text == j && j == read && j.is(&v));
        assert!(Json::same(&j, &as_text) && Json::same(&j, &Json::of(&v)));
        let zero = |x: f64| Json::of(&json!({"text": text, "x": x}));
        assert!(matches!(zero(0.0).0, Held::Tree(_)));
        assert!(!Json::same(&zero(0.0), &zero(-0.0)) && zero(0.0) == zero(-0.0));
        assert!(!Json::same(&zero(1.0), &zero(2.0)) && zero(1.0) != zero(2.0));
        assert_eq!(j.get_str("text").as_deref(), Some(text.as_str()));
        assert_eq!(
            j.parse::<std::collections::BTreeMap<String, String>>()
                .unwrap(),
            as_text
                .parse::<std::collections::BTreeMap<String, String>>()
                .unwrap()
        );
        assert_eq!(
            crate::library_entry_of(&j),
            Some(("cables".into(), "x.toml".into(), text.clone()))
        );
        // A blob: the same.
        let blob = Json::of_blob(v.to_string()).unwrap();
        assert!(matches!(blob.0, Held::Tree(_)) && blob == j && Json::same(&blob, &j));
        // Small or of many parts: its text.
        assert!(matches!(
            Json::of(&json!({"text": "short"})).0,
            Held::Text(_)
        ));
        let many: Vec<Value> = (0..400).map(|k| json!(k)).collect();
        assert!(matches!(Json::of(&json!(many)).0, Held::Text(_)));
    }
}
