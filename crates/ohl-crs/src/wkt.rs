// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The horizontal and the vertical part of a coordinate system given as
//! WKT (OGC WKT 1 or WKT 2, as a LAS 1.4 file's coordinate system record
//! holds it): each part's name and EPSG code, read from the text's
//! structure (help review 2026-12-06, question 13). A compound system
//! (`COMPD_CS`, `COMPOUNDCRS`) gives both; a projected or geographic
//! system the horizontal part only; a vertical one the vertical part.
//! A part's code is its own `AUTHORITY["EPSG","…"]` or `ID["EPSG",…]`
//! (not those of its datum or units inside it).

/// One part of a coordinate system: its name and EPSG code, if given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The name the text gives it.
    pub name: String,
    /// Its EPSG code, when the text gives one.
    pub epsg: Option<u32>,
}

/// The parts of a coordinate system.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parts {
    /// Projected or geographic: the plan coordinates.
    pub horizontal: Option<Part>,
    /// The heights.
    pub vertical: Option<Part>,
}

/// A WKT node: its keyword and its items.
#[derive(Debug)]
enum Item {
    Text(String),
    Number(String),
    Node(String, Vec<Item>),
}

/// Reads one item at `at`; `None`: not WKT there.
fn item(s: &[char], at: &mut usize) -> Option<Item> {
    skip_space(s, at);
    let c = *s.get(*at)?;
    if c == '"' {
        *at += 1;
        let mut text = String::new();
        while *at < s.len() {
            if s[*at] == '"' {
                // A doubled quote is a quote.
                if s.get(*at + 1) == Some(&'"') {
                    text.push('"');
                    *at += 2;
                    continue;
                }
                *at += 1;
                return Some(Item::Text(text));
            }
            text.push(s[*at]);
            *at += 1;
        }
        return None;
    }
    let start = *at;
    while *at < s.len() && (s[*at].is_alphanumeric() || matches!(s[*at], '_' | '.' | '-' | '+')) {
        *at += 1;
    }
    if *at == start {
        return None;
    }
    let word: String = s[start..*at].iter().collect();
    skip_space(s, at);
    if matches!(s.get(*at), Some('[' | '(')) {
        *at += 1;
        let mut items = Vec::new();
        loop {
            skip_space(s, at);
            match s.get(*at) {
                Some(']' | ')') => {
                    *at += 1;
                    return Some(Item::Node(word.to_ascii_uppercase(), items));
                }
                Some(',') => *at += 1,
                Some(_) => items.push(item(s, at)?),
                None => return None,
            }
        }
    }
    Some(Item::Number(word))
}

fn skip_space(s: &[char], at: &mut usize) {
    while *at < s.len() && s[*at].is_whitespace() {
        *at += 1;
    }
}

/// The node's own EPSG code: a direct `AUTHORITY["EPSG","2056"]` or
/// `ID["EPSG",2056]`.
fn own_code(items: &[Item]) -> Option<u32> {
    items.iter().find_map(|i| match i {
        Item::Node(k, a) if k == "AUTHORITY" || k == "ID" => {
            let authority = match a.first()? {
                Item::Text(t) => t,
                _ => return None,
            };
            if !authority.eq_ignore_ascii_case("EPSG") {
                return None;
            }
            match a.get(1)? {
                Item::Text(t) | Item::Number(t) => t.trim().parse().ok(),
                Item::Node(..) => None,
            }
        }
        _ => None,
    })
}

fn part(items: &[Item]) -> Part {
    Part {
        name: match items.first() {
            Some(Item::Text(t)) => t.clone(),
            _ => String::new(),
        },
        epsg: own_code(items),
    }
}

const HORIZONTAL: [&str; 9] = [
    "PROJCS",
    "GEOGCS",
    "PROJCRS",
    "PROJECTEDCRS",
    "GEOGCRS",
    "GEOGRAPHICCRS",
    "GEODCRS",
    "GEODETICCRS",
    "GEOCCS",
];
const VERTICAL: [&str; 3] = ["VERT_CS", "VERTCRS", "VERTICALCRS"];
const COMPOUND: [&str; 2] = ["COMPD_CS", "COMPOUNDCRS"];

fn collect(node: &Item, out: &mut Parts) {
    let Item::Node(key, items) = node else {
        return;
    };
    let key = key.as_str();
    if HORIZONTAL.contains(&key) {
        if out.horizontal.is_none() {
            out.horizontal = Some(part(items));
        }
    } else if VERTICAL.contains(&key) {
        if out.vertical.is_none() {
            out.vertical = Some(part(items));
        }
    } else if COMPOUND.contains(&key) || key == "BOUNDCRS" || key == "SOURCECRS" {
        // A bound system (WKT 2) is its source system with a
        // transformation to another: the source is the system.
        for i in items {
            if let Item::Node(k, _) = i
                && (key != "BOUNDCRS" || k == "SOURCECRS")
            {
                collect(i, out);
            }
        }
    }
}

/// The horizontal and vertical parts of a WKT text; `None`: not WKT, or
/// no coordinate system in it.
pub fn parts(text: &str) -> Option<Parts> {
    let s: Vec<char> = text
        .trim()
        .trim_start_matches('\u{feff}')
        .trim_end_matches('\0')
        .chars()
        .collect();
    let mut at = 0;
    let root = item(&s, &mut at)?;
    let mut out = Parts::default();
    collect(&root, &mut out);
    (out.horizontal.is_some() || out.vertical.is_some()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_compound_and_single_systems() {
        // WKT 1, compound: plan and heights each with their own code (the
        // datum's code inside is not the system's).
        let wkt1 = r#"COMPD_CS["CH1903+ / LV95 + LN02 height",
            PROJCS["CH1903+ / LV95",GEOGCS["CH1903+",DATUM["CH1903+",SPHEROID["Bessel 1841",6377397.155,299.1528128],AUTHORITY["EPSG","6150"]],AUTHORITY["EPSG","4150"]],PROJECTION["Hotine_Oblique_Mercator_Azimuth_Center"],UNIT["metre",1],AUTHORITY["EPSG","2056"]],
            VERT_CS["LN02 height",VERT_DATUM["Landesnivellement 1902",2005,AUTHORITY["EPSG","5127"]],UNIT["metre",1],AUTHORITY["EPSG","5728"]]]"#;
        let p = parts(wkt1).unwrap();
        assert_eq!(
            p.horizontal,
            Some(Part {
                name: "CH1903+ / LV95".into(),
                epsg: Some(2056)
            })
        );
        assert_eq!(p.vertical.as_ref().unwrap().epsg, Some(5728));
        assert_eq!(p.vertical.unwrap().name, "LN02 height");
        // WKT 2, compound, codes as numbers.
        let wkt2 = r#"COMPOUNDCRS["ETRS89 / UTM 32N + DHHN2016",
            PROJCRS["ETRS89 / UTM zone 32N",BASEGEOGCRS["ETRS89",DATUM["x",ELLIPSOID["GRS 1980",6378137,298.257222101]],ID["EPSG",4258]],CONVERSION["UTM zone 32N",METHOD["Transverse Mercator"]],ID["EPSG",25832]],
            VERTCRS["DHHN2016 height",VDATUM["DHHN2016"],ID["EPSG",7837]]]"#;
        let p = parts(wkt2).unwrap();
        assert_eq!(p.horizontal.unwrap().epsg, Some(25832));
        assert_eq!(p.vertical.unwrap().epsg, Some(7837));
        // Plan only; a system without a code keeps its name.
        let p = parts(r#"PROJCS["Invented grid",UNIT["metre",1]]"#).unwrap();
        assert_eq!(
            p.horizontal.unwrap(),
            Part {
                name: "Invented grid".into(),
                epsg: None
            }
        );
        assert_eq!(p.vertical, None);
        // A bound system is its source.
        let p = parts(
            r#"BOUNDCRS[SOURCECRS[PROJCRS["a",ID["EPSG",2056]]],TARGETCRS[GEOGCRS["WGS 84",ID["EPSG",4326]]],ABRIDGEDTRANSFORMATION["t"]]"#,
        )
        .unwrap();
        assert_eq!(p.horizontal.unwrap().epsg, Some(2056));
        // Not WKT, or nothing of a system in it.
        assert_eq!(parts("hello world"), None);
        assert_eq!(parts(""), None);
        assert_eq!(parts(r#"UNIT["metre",1]"#), None);
        // Trailing NULs (a fixed-size record) are ignored.
        assert!(parts("GEOGCS[\"WGS 84\",AUTHORITY[\"EPSG\",\"4326\"]]\0\0").is_some());
    }
}
