// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The names of the files kept for **one placed structure** beside its
//! structure file: `<stem>.<placed structure><ending>`, such as
//! `type-02.T2.loads.csv` with the loads typed for T2.
//!
//! The structure application writes and reads them; a project keeps them
//! as library files, and there they follow the structure when it is
//! renamed. So their names, and how a table of typed loads says whose it
//! is, are here, where both can use them.

/// How the names of the files of typed loads end.
pub const LOADS_SUFFIX: &str = ".loads.csv";

/// How the names of the files with the load cases made by a design code
/// end.
pub const MADE_CASES_SUFFIX: &str = ".made-cases.toml";

/// The column of a table of typed loads that says which placed structure
/// they are of (since 2026-12-24).
pub const TABLE_OF: &str = "structure";

/// The most characters of an id a file name shows.
const NAME_SHOWN: usize = 60;

/// A placed structure's id as a part of a file name, another one for every
/// id, also where a disk does not tell capitals apart: an id of capitals,
/// digits and `-` alone as it is (`T2`); of any other the letters, digits,
/// `-` and `_` kept, anything else `_`, then `+` and eight digits made from
/// the whole id (`T1_2+c06f3a51`).
pub fn file_part(id: &str) -> String {
    let plain = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-';
    if !id.is_empty() && id.len() <= NAME_SHOWN && id.chars().all(plain) {
        return id.to_owned();
    }
    let h = ohl_core::text::fnv1a(id.as_bytes());
    let shown: String = older_file_part(id).chars().take(NAME_SHOWN).collect();
    format!("{shown}+{:08x}", (h >> 32) ^ (h & 0xffff_ffff))
}

/// The same as written before 2026-12-24: two ids could have one
/// ([`named_alike`]). Read where a file of [`file_part`] is missing, never
/// written.
pub fn older_file_part(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Those of `others` whose files had the name of `id`'s before 2026-12-24
/// ([`older_file_part`]; capitals are not told apart: not every disk does).
/// A file of that name that does not say whose it is belongs to one of
/// them, and nobody can say to which.
pub fn named_alike<'a>(id: &str, others: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mine = older_file_part(id);
    (others.into_iter())
        .filter(|o| *o != id && older_file_part(o).eq_ignore_ascii_case(&mine))
        .map(str::to_owned)
        .collect()
}

/// The part of a file name of loads that could be of two structures, set
/// aside: read for neither (`<stem>.<this>.loads.csv`).
pub fn set_aside_part(id: &str) -> String {
    format!("{}.of-two", older_file_part(id).to_ascii_uppercase())
}

/// A file name `<stem>.<part><ending>` with one of the two endings above
/// taken apart: stem, part, ending. None: no such name (`<stem>.loads.csv`
/// holds the loads of the structure on its own).
pub fn taken_apart(name: &str) -> Option<(&str, &str, &str)> {
    let ending = [LOADS_SUFFIX, MADE_CASES_SUFFIX]
        .into_iter()
        .find(|e| name.ends_with(e))?;
    let (stem, part) = name[..name.len() - ending.len()].rsplit_once('.')?;
    (!stem.is_empty()).then_some((stem, part, ending))
}

/// The records of a CSV text (fields may be quoted, also over lines). Err: a
/// quotation mark left open, which would take every row after it into one
/// field (2026-12-24; before, those loads were gone without a word).
pub fn csv_records(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut out = Vec::new();
    let mut record = vec![String::new()];
    let mut quoted = false;
    let (mut line, mut opened) = (1, 1);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let field = record.last_mut().expect("one field");
        line += usize::from(c == '\n');
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            ('"', _) => {
                quoted = !quoted;
                opened = line;
            }
            (',', false) => record.push(String::new()),
            ('\r', false) => {}
            ('\n', false) => {
                out.push(std::mem::replace(&mut record, vec![String::new()]));
            }
            (c, _) => field.push(c),
        }
    }
    if quoted {
        return Err(format!(
            "line {opened}: a quotation mark is opened and not closed, so the rows after it \
             cannot be read; close it, or write it twice where it belongs to the text"
        ));
    }
    out.push(record);
    out.retain(|r| !(r.len() == 1 && r[0].trim().is_empty()));
    Ok(out)
}

/// Whose rows the table of typed loads `text` holds: the placed structure
/// its column [`TABLE_OF`] names in every row; none where the file does not
/// say.
pub fn table_of(text: &str) -> Result<Option<String>, String> {
    let mut recs = csv_records(text)?.into_iter();
    let header = recs.next().ok_or("an empty table")?;
    let Some(at) = header.iter().position(|h| h.trim() == TABLE_OF) else {
        return Ok(None);
    };
    let mut of: Option<String> = None;
    for r in recs {
        let id = r.get(at).cloned().unwrap_or_default();
        match &of {
            Some(o) if *o != id => return Err(format!("rows of two structures ({o}, {id})")),
            _ => of = Some(id),
        }
    }
    Ok(of)
}

/// The table `text` as it is, but of placed structure `id` in every row.
pub fn table_given_to(text: &str, id: &str) -> Result<String, String> {
    let mut recs = csv_records(text)?;
    let header = recs.first_mut().ok_or("an empty table")?;
    let n = header.len();
    let at = match header.iter().position(|h| h.trim() == TABLE_OF) {
        Some(at) => at,
        None => {
            header.push(TABLE_OF.to_owned());
            n
        }
    };
    let mut out = String::new();
    for (k, r) in recs.iter_mut().enumerate() {
        if k > 0 {
            while r.len() <= at {
                r.push(String::new());
            }
            r[at] = id.to_owned();
        }
        let fields: Vec<String> = r.iter().map(|f| ohl_core::text::csv_field(f)).collect();
        out.push_str(&fields.join(","));
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_taken_apart() {
        assert_eq!(
            taken_apart("type-02.T2.loads.csv"),
            Some(("type-02", "T2", ".loads.csv"))
        );
        assert_eq!(
            taken_apart("a.b.T1_2+c06f3a51.made-cases.toml"),
            Some(("a.b", "T1_2+c06f3a51", ".made-cases.toml"))
        );
        for own in ["type-02.loads.csv", "type-02.ohls", "loads.csv", ""] {
            assert_eq!(taken_apart(own), None, "{own}");
        }
    }

    #[test]
    fn a_table_changes_hands() {
        let text = "case,x,note\nwind,1.50,\"a, b\"\nice,-2,\n";
        assert_eq!(table_of(text), Ok(None));
        let of = table_given_to(text, "T1, 2").unwrap();
        assert_eq!(
            of,
            "case,x,note,structure\nwind,1.50,\"a, b\",\"T1, 2\"\nice,-2,,\"T1, 2\"\n"
        );
        assert_eq!(table_of(&of), Ok(Some("T1, 2".into())));
        let again = table_given_to(&of, "T9").unwrap();
        assert_eq!(table_of(&again), Ok(Some("T9".into())));
        assert_eq!(again.lines().next(), of.lines().next());
    }
}
