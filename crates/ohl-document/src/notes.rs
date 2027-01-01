// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The notes of a result, each with a short line that says what it is about,
//! in categories when there are many (2026-12-29).
//!
//! **The one place where a note gets its category and its short line.** Both
//! are read from its words: a note is a plain text from where it is made (a
//! check, a calculation, a plugin) through reports, tables and files to the
//! window that shows it, and a mark beside it would have to pass all of them.
//! `tests/notes_of_the_programs.rs` reads the texts of the programs and fails
//! at one that has no category or no fitting short line: it then gets a row
//! in `KNOWN`, or other words where it is made.
//!
//! Nothing is dropped: every note is in exactly one [`Entry`], its text whole
//! and word for word; [`Group::count`] counts notes, not entries.

use crate::{NOT_ALL_CHECKED, NOT_CHECKED, NOT_SAFE, is_open};

/// The most characters a short line has: one row of a check window as it
/// opens, in small text.
pub const SHORT: usize = 110;

/// How many red notes a list has before those that are not on the safe side
/// stand under what they are about.
pub const FEW: usize = 8;

/// How a window writes a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weight {
    /// Red: not checked, not on the safe side, an error.
    Red,
    /// The warning colour.
    Warning,
    /// Plain.
    Plain,
}

/// What a note that is not on the safe side is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum About {
    /// Jumpers.
    Jumpers,
    /// Insulator strings and posts.
    Strings,
    /// The structures, their members, joints and equipment.
    Structures,
    /// The wires, their loads and their positions.
    Wires,
    /// The ground, survey and LiDAR points, trees.
    Ground,
    /// Values given or missing, rules and settings.
    Values,
    /// Of a foundation's calculation: this foundation, its ground, its check.
    /// (It and the next two are known from the calculation, not the words.)
    Foundation,
    /// Of a foundation's calculation: what the structure's own leaves out of
    /// the loads it hands over.
    LoadsGiven,
    /// Of a foundation's calculation: what its methods leave out whatever
    /// they calculate.
    Methods,
    /// Nothing known here.
    Other,
}

/// The category of a note, the worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    /// Red, and none of the next three.
    Error,
    /// A result over its limit ([`is_over`]): no error, and worse than what is
    /// left out.
    Over,
    /// NOT CHECKED, NOT ALL CHECKED (also where NOT ON THE SAFE SIDE is said).
    NotChecked,
    /// NOT ON THE SAFE SIDE.
    NotSafe(About),
    /// In the warning colour.
    Warning,
    /// Everything else.
    Note,
}

impl Category {
    /// Its name, before the number of its notes; of a note that is not on the
    /// safe side what it is about, under [`Category::heading`].
    pub fn title(self) -> &'static str {
        match self {
            Self::Error => "Errors",
            Self::Over => "Limits exceeded",
            Self::NotChecked => "Not checked",
            Self::NotSafe(About::Jumpers) => "Jumpers",
            Self::NotSafe(About::Strings) => "Strings and posts",
            Self::NotSafe(About::Structures) => "Structures",
            Self::NotSafe(About::Wires) => "Wires, wind and ice",
            Self::NotSafe(About::Ground) => "Ground and LiDAR",
            Self::NotSafe(About::Values) => "Values and settings",
            Self::NotSafe(About::Foundation) => "The foundation",
            Self::NotSafe(About::LoadsGiven) => "The structure's loads",
            Self::NotSafe(About::Methods) => "The methods themselves",
            Self::NotSafe(About::Other) => "Other",
            Self::Warning => "Warnings",
            Self::Note => "Notes",
        }
    }

    /// The name of the heading it stands under: one for all that is not on
    /// the safe side.
    pub fn heading(self) -> &'static str {
        match self {
            Self::NotSafe(_) => "Not on the safe side",
            other => other.title(),
        }
    }

    /// Whether a window writes its notes in red.
    pub fn is_red(self) -> bool {
        matches!(
            self,
            Self::Error | Self::Over | Self::NotChecked | Self::NotSafe(_)
        )
    }

    /// What a short line of it begins with where it stands alone, without a
    /// heading.
    pub fn lead(self) -> &'static str {
        match self {
            Self::Over => "Limit exceeded: ",
            Self::NotChecked => "Not checked: ",
            Self::NotSafe(_) => "Not on the safe side: ",
            Self::Error | Self::Warning | Self::Note => "",
        }
    }
}

/// One line of the list: a note, or several that say the same of other
/// objects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What it is about, in at most [`SHORT`] characters.
    pub short: String,
    /// The note as it was made, word for word (of several, the first).
    pub text: String,
    /// Of the others that say the same: the words each has in the place of
    /// [`Entry::name`]; empty for one that is the same to the letter.
    pub others: Vec<String>,
    /// The words of [`Entry::text`] the others have others for.
    pub name: String,
}

impl Entry {
    /// How many notes it stands for.
    pub fn count(&self) -> usize {
        1 + self.others.len()
    }

    /// The line under the long text that names the others; none when it
    /// stands for one note.
    pub fn same_for(&self) -> Option<String> {
        if self.others.is_empty() {
            return None;
        }
        let named: Vec<&str> = (self.others.iter().map(String::as_str))
            .filter(|n| !n.is_empty())
            .collect();
        let again = self.others.len() - named.len();
        let mut out = String::new();
        if !named.is_empty() {
            out = format!("The same for {}", named.join(", "));
        }
        if again > 0 {
            out.push_str(if out.is_empty() { "Said" } else { "; said" });
            out.push_str(&format!(" {} times", again + 1));
        }
        Some(out)
    }
}

/// A category with its notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Which.
    pub category: Category,
    /// Its notes, in the order they came in.
    pub entries: Vec<Entry>,
}

impl Group {
    /// How many notes it holds.
    pub fn count(&self) -> usize {
        self.entries.iter().map(Entry::count).sum()
    }
}

/// A heading with the categories under it: all that is not on the safe side
/// under one, by what it is about; every other category under its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// Its name.
    pub title: &'static str,
    /// Its categories, one at least.
    pub groups: Vec<Group>,
}

impl Heading {
    /// How many notes it holds.
    pub fn count(&self) -> usize {
        self.groups.iter().map(Group::count).sum()
    }

    /// Whether it holds groups by what their notes are about.
    pub fn has_types(&self) -> bool {
        (self.groups.iter()).any(|g| matches!(g.category, Category::NotSafe(_)))
    }

    /// Whether a window writes it in red.
    pub fn is_red(&self) -> bool {
        self.groups.iter().any(|g| g.category.is_red())
    }
}

/// A note as a window has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told<'a> {
    /// How it is written.
    pub weight: Weight,
    /// The whole text.
    pub text: &'a str,
    /// Its category where whoever made it knows it from more than the words
    /// (none: they say it).
    pub category: Option<Category>,
    /// What it is put together of (none: the short line is read from the
    /// whole).
    pub parts: Option<Parts<'a>>,
}

/// The parts of a text put together of several.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts<'a> {
    /// What the short line begins with (empty: nothing).
    pub of: &'a str,
    /// What it says.
    pub what: &'a str,
    /// Where it says so (empty: everywhere).
    pub place: &'a str,
}

impl<'a> Told<'a> {
    /// A note whose words say all.
    pub fn new(weight: Weight, text: &'a str) -> Self {
        Self {
            weight,
            text,
            category: None,
            parts: None,
        }
    }
}

/// `notes` under their headings, the worst first ([`grouped`]).
pub fn headings<S: AsRef<str>>(notes: &[(Weight, S)]) -> Vec<Heading> {
    headings_of(&told(notes))
}

fn told<S: AsRef<str>>(notes: &[(Weight, S)]) -> Vec<Told<'_>> {
    (notes.iter())
        .map(|(w, n)| Told::new(*w, n.as_ref()))
        .collect()
}

/// [`headings`] of notes told with more than their words.
pub fn headings_of(notes: &[Told]) -> Vec<Heading> {
    let mut out: Vec<Heading> = Vec::new();
    for g in grouped_of(notes) {
        let title = g.category.heading();
        match out.last_mut().filter(|h| h.title == title) {
            Some(h) => h.groups.push(g),
            None => out.push(Heading {
                title,
                groups: vec![g],
            }),
        }
    }
    out
}

/// `notes` in their categories, the worst first, those that say the same of
/// other objects as one entry.
pub fn grouped<S: AsRef<str>>(notes: &[(Weight, S)]) -> Vec<Group> {
    grouped_of(&told(notes))
}

fn grouped_of(notes: &[Told]) -> Vec<Group> {
    let mut found: std::collections::BTreeMap<Category, Vec<Same>> = Default::default();
    for n in notes {
        let of = (n.category).unwrap_or_else(|| category(n.text, n.weight));
        let all = found.entry(of).or_default();
        if !all.iter_mut().any(|s| s.takes(n.text)) {
            all.push(Same::new(n));
        }
    }
    (found.into_iter())
        .map(|(category, all)| Group {
            category,
            entries: all.into_iter().map(Same::entry).collect(),
        })
        .collect()
}

/// The category of `note`, which a window writes as `weight`.
pub fn category(note: &str, weight: Weight) -> Category {
    match weight {
        Weight::Red if is_open(note) => Category::NotChecked,
        Weight::Red if note.contains(NOT_SAFE) => Category::NotSafe(about(note)),
        Weight::Red if is_over(note) => Category::Over,
        Weight::Red => Category::Error,
        Weight::Warning => Category::Warning,
        Weight::Plain => Category::Note,
    }
}

/// Whether `note` says that a result is over its limit: in words, a distance
/// less than needed, or a usage of more than 100 %.
pub fn is_over(note: &str) -> bool {
    const OVER: [&str; 7] = [
        "limit exceeded",
        "over its capacity",
        "over its limit",
        "above its limit",
        "over 100 %",
        // (A distance: "18 mm from its edge, 24 mm needed".)
        " mm needed",
        "exceeds the wire's rated tensile strength",
    ];
    let low = note.to_lowercase();
    let usage = |k: usize| {
        let number = low[..k].trim_end().rsplit([' ', '(', '\u{a0}']).next();
        let number = number.and_then(|n| n.parse::<f64>().ok());
        low[..k].contains("usage") && number.is_some_and(|n| n > 100.0)
    };
    OVER.iter().any(|w| low.contains(w)) || low.match_indices('%').any(|(k, _)| usage(k))
}

/// How many of `notes` are not checked and how many not on the safe side,
/// each counted as its heading counts it: "1 not checked, 8 not on the safe
/// side" (none: neither).
pub fn counts<S: AsRef<str>>(notes: &[S]) -> Option<String> {
    let (mut open, mut unsafe_side) = (0_usize, 0_usize);
    for n in notes {
        match category(n.as_ref(), Weight::Red) {
            Category::NotChecked => open += 1,
            Category::NotSafe(_) => unsafe_side += 1,
            _ => {}
        }
    }
    let said: Vec<String> = [(open, "not checked"), (unsafe_side, "not on the safe side")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, w)| format!("{n} {w}"))
        .collect();
    (!said.is_empty()).then(|| said.join(", "))
}

// ---------------------------------------------------- the same of others

/// The fewest characters two notes share to be the same said of others.
const SHARED: usize = 40;

/// The most characters of the name in which they differ.
const NAME: usize = 60;

/// Notes that differ in one name only.
struct Same<'a> {
    first: &'a str,
    /// Where the name is in it, once a second one was found.
    at: Option<(usize, usize)>,
    others: Vec<String>,
    /// [`Told::parts`].
    parts: Option<Parts<'a>>,
}

impl<'a> Same<'a> {
    fn new(of: &Told<'a>) -> Self {
        Self {
            first: of.text,
            at: None,
            others: Vec::new(),
            parts: of.parts,
        }
    }

    /// Whether `note` says the same: then it is taken.
    fn takes(&mut self, note: &str) -> bool {
        if note == self.first {
            self.others.push(String::new());
            return true;
        }
        let name = match self.at {
            Some((from, to)) => {
                let (before, after) = (&self.first[..from], &self.first[to..]);
                (note.strip_prefix(before))
                    .and_then(|n| n.strip_suffix(after))
                    .filter(|n| is_name(n))
            }
            // (One put together of parts names where itself.)
            None if self.parts.is_some() => None,
            None => apart(self.first, note).map(|(from, to, name)| {
                self.at = Some((from, to));
                name
            }),
        };
        if let Some(n) = name {
            self.others.push(n.to_owned());
        }
        name.is_some()
    }

    fn entry(self) -> Entry {
        let text = self.first.to_owned();
        let name = self.at.map_or("", |(from, to)| &text[from..to]).to_owned();
        let others: std::collections::BTreeSet<&str> = (self.others.iter())
            .map(String::as_str)
            .filter(|n| !n.is_empty())
            .collect();
        let short = match (self.at, others.len()) {
            (Some((from, to)), n) if n > 0 => {
                let more = format!("{name} and {n} more");
                let said = short(&format!("{}{more}{}", &text[..from], &text[to..]));
                if said.contains(&more) {
                    said
                } else {
                    format!(
                        "{} ({more})",
                        short_of(&text, SHORT - more.len().min(60) - 3)
                    )
                }
            }
            _ => match self.parts {
                Some(p) => short_at(p),
                None => short(&text),
            },
        };
        Entry {
            short,
            text,
            others: self.others,
            name,
        }
    }
}

/// Whether `n` is the name of an object: letters with a capital, a number or
/// a mark of quotation, not a number alone and not a word of the text.
fn is_name(n: &str) -> bool {
    let n = n.trim();
    !n.is_empty()
        && n.chars().count() <= NAME
        && n.chars().any(char::is_alphabetic)
        && n.chars()
            .any(|c| c.is_uppercase() || c.is_ascii_digit() || c == '"')
        && ![NOT_SAFE, NOT_CHECKED, NOT_ALL_CHECKED]
            .iter()
            .any(|m| n.contains(m))
        && !n.contains(". ")
        && !n.contains(": ")
}

/// Where `a` and `b` differ, in whole words, when that is one name in each:
/// its place in `a` and the name in `b`.
fn apart<'b>(a: &str, b: &'b str) -> Option<(usize, usize, &'b str)> {
    let same = |x: &mut dyn Iterator<Item = (char, char)>| -> usize {
        x.take_while(|(p, q)| p == q)
            .map(|(p, _)| p.len_utf8())
            .sum()
    };
    let head = same(&mut a.chars().zip(b.chars()));
    let room = a.len().min(b.len()) - head;
    let mut tail = same(&mut a.chars().rev().zip(b.chars().rev())).min(room);
    while !(a.is_char_boundary(a.len() - tail) && b.is_char_boundary(b.len() - tail)) {
        tail -= 1;
    }
    // To the ends of the words they differ in.
    let word = |c: char| !c.is_whitespace() && !matches!(c, ':' | ';' | ',' | '(' | ')');
    let head = (a[..head].char_indices().rev())
        .find(|(_, c)| !word(*c))
        .map_or(0, |(k, c)| k + c.len_utf8());
    let end = &a[a.len() - tail..];
    let tail = tail - end.find(|c| !word(c)).unwrap_or(end.len());
    // And to the marks of quotation round them.
    let quotes = |s: &str| s.matches('"').count() % 2 == 1;
    let head = match a[..head].rfind('"') {
        Some(k) if quotes(&a[..head]) => k,
        _ => head,
    };
    let tail = match a[a.len() - tail..].find('"') {
        Some(k) if quotes(&a[..a.len() - tail]) => tail - k - 1,
        _ => tail,
    };
    let (from, to) = (head, a.len() - tail);
    let theirs = b.get(head..b.len() - tail)?;
    let shared = head + tail;
    (shared >= SHARED && shared * 2 >= a.len() && from < to)
        .then_some((from, to, theirs))
        .filter(|(_, _, n)| is_name(n) && is_name(&a[from..to]))
}

// ----------------------------------------------------------- what about

/// Texts whose words lead to the wrong category or to no good short line:
/// words only they have, what they are about (none: as their words say) and
/// their short line (none: made from the text; `{}` in it: what is made from
/// the text, `{of}`: what the note begins with, before a colon, `{strings}`,
/// `{pulls}`: the names or the numbers in it).
const KNOWN: &[(&str, Option<About>, Option<&str>)] = &[
    (
        "counted as one of several versions",
        Some(About::Structures),
        Some("Structures on routes of different versions counted as one of them"),
    ),
    (
        "not in the parts library, counted with the parts of",
        Some(About::Structures),
        Some("A route's version not in the parts library: counted as the model's"),
    ),
    (
        "a span is compared with the limit only at the places computed",
        Some(About::Values),
        Some(
            "The limit is compared at one station per span, at points: more elsewhere is not seen",
        ),
    ),
    (
        "not every place asked was compared with the limit",
        Some(About::Values),
        Some("Not every place asked was compared with the limit"),
    ),
    (
        "nothing was compared with the limit",
        Some(About::Values),
        Some("Nothing was compared with the limit"),
    ),
    (
        "the wire is too slack to be solved",
        Some(About::Wires),
        Some("Not sagged: so low a tension makes the wire too slack to be solved"),
    ),
    (
        "taken from your working set (no access any more)",
        Some(About::Values),
        Some("{}"),
    ),
    (
        "near your working set, not shown to you",
        Some(About::Values),
        Some("{}"),
    ),
    (
        "also on routes not in your working set",
        Some(About::Values),
        Some("{}"),
    ),
    (
        "your working set has no perimeter any more",
        Some(About::Values),
        Some("Your working set has no perimeter any more: checks near its edge can be incomplete"),
    ),
    (
        "for the loads at the ends of the jumpers below",
        Some(About::Jumpers),
        Some("Jumper pull missing in the loads{pulls}"),
    ),
    (
        "post insulators giving way at their top by their deflection",
        Some(About::Strings),
        Some("Post insulators give way: the larger of two solves is taken"),
    ),
    (
        "post insulators held rigid though they give a deflection",
        Some(About::Strings),
        Some("Post insulators held rigid though they give a deflection"),
    ),
    (
        "acts one way with the post insulators giving way",
        Some(About::Strings),
        Some("Loads that turn where the post insulators give way: only the larger is taken"),
    ),
    (
        "where the clamp on a post cannot turn",
        Some(About::Jumpers),
        Some("Jumpers through a post's clamp: taken free to turn there"),
    ),
    (
        "on the structures no span passes through",
        Some(About::Structures),
        Some("A load case's rules for spans take no effect on structures no span passes through"),
    ),
    (
        "which the line does not send: their rows",
        Some(About::LoadsGiven),
        Some("A load case takes line forces the line does not send"),
    ),
    (
        " without a value left out (no line value",
        Some(About::LoadsGiven),
        Some("{}: the loads are too low"),
    ),
    (
        "member(s) NOT ON THE SAFE SIDE: part of their check not done",
        Some(About::Structures),
        Some("{members} member(s): part of their check not done, their usage may be too low"),
    ),
    (
        " lack its wires, the values (and the results of the case)",
        Some(About::LoadsGiven),
        Some("{of}: the line's forces lack wires that did not solve"),
    ),
    (
        "with a pull in the loads that no wire holds",
        Some(About::Jumpers),
        Some("Jumper pull in the loads that no wire holds"),
    ),
    (
        "They may be stale: ",
        Some(About::Values),
        Some(
            "The other lines may be stale: changes on the network since the export are not in them",
        ),
    ),
    (
        "STRINGS WITHOUT A WIND AREA",
        Some(About::Strings),
        Some("Strings without a wind area: {strings}"),
    ),
    (
        "STRINGS WITHOUT A WEIGHT",
        Some(About::Strings),
        Some("Strings without a weight: {strings}"),
    ),
    (
        "the jumpers' loads on them are estimated",
        Some(About::Jumpers),
        Some("The jumpers' loads on their clamps are estimated"),
    ),
    (
        "hold different versions of their type give way as one version only",
        Some(About::Structures),
        Some("Structures whose type has several versions give way as one version only"),
    ),
    (
        "Left out: what this file asks for",
        None,
        Some("A file that does not read: the rules or load cases in it are not in this report"),
    ),
    (
        "the outer strands taken as unloaded at each section's stringing",
        Some(About::Wires),
        Some("{}: its outer strands taken as unloaded"),
    ),
    (
        "above the knee point its hot sag is smaller",
        Some(About::Wires),
        Some("{}: its hot sag can be larger than computed"),
    ),
    (
        "(their wire type is not in the library) and the method",
        None,
        Some("Pairs of wires whose conductor diameter is not in the wire library"),
    ),
    (
        "one span shedding alone does not stand for every span shedding",
        Some(About::Wires),
        Some("One span shedding alone does not stand for all of them where the spans are unequal"),
    ),
    (
        ", the value used when a rule gives none. Left out: a span swings",
        Some(About::Wires),
        Some("Your rebound factor is smaller than the one used when a rule gives none"),
    ),
    (
        "multiplies the rise at rest with every span bare",
        Some(About::Wires),
        Some("Your rebound factor can be too small where the spans of a section are unequal"),
    ),
    (
        "the conductor beyond the reach is not checked",
        Some(About::Wires),
        Some("{of}: conductors farther along the span than the rule's reach are not measured"),
    ),
    (
        "the swing band without levels",
        Some(About::Wires),
        Some("The swing band without levels between still air and the full blowouts"),
    ),
    (
        "than the tallest tree set",
        Some(About::Ground),
        Some("Points near the wires higher than the tallest tree set: not checked for falling in"),
    ),
    (
        "jumpers' loads on their clamps are estimated",
        Some(About::Jumpers),
        Some("The jumpers' loads on their clamps are estimated"),
    ),
    (
        "combinations, of which",
        Some(About::Values),
        Some("Parameters per route: not every combination of its sections' parameters is taken"),
    ),
    (
        "of the sets of the jumpers on a post insulator",
        Some(About::Strings),
        Some("Parameters per route: not every combination of the jumpers on a post is taken"),
    ),
    (
        "do not add up to its load, so each set",
        Some(About::Values),
        Some("Parameters per route: each set taken for all the sections of a structure at once"),
    ),
    (
        "each solve has both under one set. Left out",
        Some(About::Values),
        Some(
            "Parameters per route: sections joined to each other are taken under one set at a time",
        ),
    ),
    (
        "of the sets at the ends of a jumper and of those solved with it",
        Some(About::Jumpers),
        Some("Parameters per route: not every combination of the sets at a jumper's ends is taken"),
    ),
    (
        "each is measured to the body of one version",
        Some(About::Structures),
        Some("Structures of several library versions: measured to the body of one of them only"),
    ),
    (
        "the broken ones hanging in the spacers of the wires left",
        Some(About::Wires),
        Some("Broken wires taken as gone, not as hanging in the spacers of the wires left"),
    ),
    (
        "whether the solve lost some of their wire is not looked at",
        Some(About::Wires),
        Some("Broken wires: whether a very slack section lost some of its wire is not looked at"),
    ),
    (
        "which subconductor breaks does not change the loads",
        Some(About::Wires),
        Some("Broken subconductors where the set hangs from two strings or more"),
    ),
    (
        "the band's area across the line taken for a wind with a part along it",
        Some(About::Structures),
        Some("Wind on the structure: its area across the line taken for the wind along it too"),
    ),
    (
        "their own ice is taken as heavy as it can be",
        Some(About::Strings),
        Some("The ice on the fixed posts themselves can also be the lighter load for their base"),
    ),
    (
        "deflection already present at stringing",
        Some(About::Structures),
        Some("The structures' deflection already present at stringing is left out"),
    ),
    (
        "moment of the jumpers held in a post's clamp",
        Some(About::Strings),
        None,
    ),
    (
        "matches it, so nothing is checked by it",
        Some(About::Values),
        Some("{}: no class matches it, so it checks nothing"),
    ),
    (
        "uplift is checked in these conditions only",
        Some(About::Wires),
        Some("Uplift is checked in the run's weather conditions only"),
    ),
    (
        "the strings' swing is checked across the line only",
        Some(About::Strings),
        Some("The strings' swing is checked across the line only, with one tension for all spans"),
    ),
    (
        "over the spotted spans as one tension section",
        Some(About::Wires),
        Some("Strung to one design tension over all the spotted spans"),
    ),
    ("targets were read within", Some(About::Ground), None),
    (
        "are solved together with a section of another route's parameters",
        Some(About::Values),
        Some("Sections solved together with one under another route's parameters"),
    ),
    (
        "their field is not in the result, so the real field",
        Some(About::Wires),
        Some("The field of lines beyond the field distance is left out"),
    ),
    (
        "computed lower than the line's highest structure",
        Some(About::Values),
        Some("Ambient cases lower than the line's highest structure, where thinner air cools less"),
    ),
    (
        "the phases' currents are balanced",
        Some(About::Values),
        Some("Far from the line: no net current, only the balanced currents of the phases"),
    ),
    (
        "gives the larger one; check the sag with it",
        Some(About::Wires),
        Some("{of}: the sag can be larger than with the bird cage taken here"),
    ),
    (
        "a bird cage gives the higher one",
        Some(About::Wires),
        Some("{of}: the tension can be higher with a bird cage"),
    ),
    (
        "no wind on the structure's own body among the loads",
        Some(About::Structures),
        Some("No wind on the structures' own bodies among these loads"),
    ),
    (
        "is the largest by size over several solves",
        Some(About::Values),
        Some("Each load given is the largest of several solves, not all of one moment"),
    ),
    (
        "made by an older program on the server",
        Some(About::Values),
        Some("Made by an older program on the server: jumpers with two shapes checked in one only"),
    ),
    (
        "left out about a neighbour you may not see",
        Some(About::Values),
        None,
    ),
    (
        "sin²θ law (comparison only",
        Some(About::Wires),
        Some("The sin²θ wind law, for comparison only, can give less wind"),
    ),
    (
        "(a local near-mechanism",
        Some(About::Structures),
        Some("Joints that move much against their members: the forces there can be wrong"),
    ),
    (
        "a climber's weight could overload one unseen",
        Some(About::Structures),
        None,
    ),
    (
        "buckling length its own: the crossing",
        Some(About::Structures),
        Some("The crossing holds the member only while the other diagonal is in tension"),
    ),
    (
        "redundant force",
        Some(About::Structures),
        Some("The force on a redundant member is not checked"),
    ),
    (
        "its usage can be higher than shown",
        Some(About::Structures),
        None,
    ),
    (
        "the wind standard's coefficient is missing",
        Some(About::Structures),
        Some("The wind coefficient taken as 1, none given"),
    ),
    (
        "no member that is always a frame meets it",
        Some(About::Structures),
        Some("{}: a moment left out at its joint, where only bars meet"),
    ),
    (
        "NOT CHECKED: its usage on every line's loads",
        Some(About::Structures),
        Some("{of}: its usage on every line's loads is not checked"),
    ),
    (
        "NOT CHECKED: the usage on every line's loads of ",
        Some(About::Structures),
        Some("{}: no type or no capacity"),
    ),
    (
        "no capacity known, not checked",
        Some(About::Structures),
        Some("Members without a known capacity"),
    ),
    (
        "no LiDAR points are read: the project has several point clouds",
        Some(About::Ground),
        Some("No LiDAR points are read: several point clouds, none chosen"),
    ),
    (
        "no ground is chosen ",
        Some(About::Ground),
        Some("No ground is chosen, though the project keeps terrain surfaces"),
    ),
    (
        "no terrain is given: the ground is taken straight",
        Some(About::Ground),
        Some("No terrain: the ground is taken straight between the structures' feet"),
    ),
    (
        "wires lie under the straight ground",
        Some(About::Ground),
        Some("No surface gradient: no terrain, and the wires lie under the straight ground"),
    ),
    (
        "wires lie at the ground or under it",
        Some(About::Ground),
        Some("No surface gradient: the wires lie at the ground or under it"),
    ),
    (
        "lies at or below the ground there or at a part",
        Some(About::Ground),
        Some("Wires at or below the ground are left out of the field"),
    ),
    (
        "lies at or below the ground at its mean height",
        Some(About::Ground),
        Some("Wires at or below the ground are left out of the line parameters"),
    ),
    (
        "wires are missing from the line parameters",
        Some(About::Wires),
        Some("The line parameters are short of the sections not solved"),
    ),
    (
        "without all its phases left out",
        Some(About::Wires),
        Some("The circuit's totals are short of the spans without all its phases"),
    ),
    (
        "have no charges there, their potential coefficients singular",
        Some(About::Wires),
        Some("Spans without charges are missing from the field"),
    ),
    (
        "2D on ground that rises across the line",
        Some(About::Ground),
        Some("The 2D method takes ground that rises across the line level: the field is too low"),
    ),
    (
        "its phases could not be read, and the field",
        Some(About::Wires),
        Some("A line whose phases cannot be read is missing from the field"),
    ),
    (
        "is not in the wire library, and ",
        Some(About::Wires),
        Some("Sections whose wire type is not in the library are left out"),
    ),
    (
        "are not in the wire library, and the",
        Some(About::Jumpers),
        Some("Jumpers whose wire type is not in the library are left out"),
    ),
    (
        "has no cross-section, and the result",
        Some(About::Structures),
        Some("Spans without a cross-section are missing from the result"),
    ),
    (
        "are not looked at: ",
        Some(About::Structures),
        Some("Spans whose lightning shielding is not looked at"),
    ),
    (
        "no resistance in the wire library, so section",
        Some(About::Wires),
        Some("Wires without a resistance are left out of the line parameters"),
    ),
    (
        "parallel wires of one phase are not modelled",
        Some(About::Wires),
        Some("Of several wires of one phase only the first is in the line parameters"),
    ),
    (
        "has no matrices, ",
        Some(About::Wires),
        Some("Spans without matrices are missing from the line parameters"),
    ),
    (
        "0 A taken, and its field is missing",
        Some(About::Values),
        Some("Circuits without a current are missing from the field"),
    ),
    (
        "no earth wire currents in ",
        Some(About::Wires),
        Some("Spans without earth wire currents"),
    ),
    (
        "jumpers without a current of their own",
        Some(About::Jumpers),
        Some("Jumpers without a current are missing from the field"),
    ),
    (
        "end at no section's end, so",
        Some(About::Jumpers),
        Some("Jumpers at no section's end are missing from the electric field"),
    ),
    (
        "the wire does not reach it (its strings do)",
        Some(About::Wires),
        Some("Wires that do not reach a station have no surface gradient there"),
    ),
    (
        "2D near a line angle of more than",
        Some(About::Values),
        Some(
            "The 2D method takes the line straight on near a line angle: the field can be too low",
        ),
    ),
    (
        "2D between differently arranged structures",
        Some(About::Values),
        Some(
            "The 2D method takes the wires parallel between differently arranged structures: the field can be too low",
        ),
    ),
    (
        "2D near wires of other spans",
        Some(About::Wires),
        Some("The 2D method leaves out wires that cross or run beside: the field can be too low"),
    ),
    (
        "line parameters on ground that slopes across the line by",
        Some(About::Ground),
        Some(
            "Ground that slopes across the line is taken level: the line parameters are a little off",
        ),
    ),
    (
        "the ground rises across the line by",
        Some(About::Ground),
        Some(
            "The ground rises across the line and is taken level: the surface gradient is too low",
        ),
    ),
    (
        "how many withheld points are left out could not be read",
        Some(About::Ground),
        Some("How many withheld LiDAR points are left out could not be read"),
    ),
    (
        "so a crop withholds them",
        Some(About::Ground),
        Some("Points outside the surface are withheld from every check"),
    ),
    (
        "more than the 200 Pa measured within the band margin",
        Some(About::Wires),
        Some("Swing band levels more than 200 Pa apart"),
    ),
    (
        "No levels: the band of still air",
        Some(About::Wires),
        Some("The swing band without levels between still air and the full blowouts"),
    ),
    (
        "nothing is measured between two stations",
        Some(About::Wires),
        None,
    ),
    (
        "return waves. Left out",
        Some(About::Wires),
        Some("Return waves timed as on a taut string, without its stiffness"),
    ),
    (
        "sheave friction. Left out",
        Some(About::Wires),
        Some("The sheaves taken without friction"),
    ),
    ("the height datum of", Some(About::Values), None),
    (
        "not modelled as points, members or equipment",
        Some(About::Structures),
        Some("Fittings, rods and lights that are not modelled"),
    ),
    (
        "the wires are not in it. Left out",
        Some(About::Wires),
        Some("The wires are not in these heights"),
    ),
    (
        "does not tell whether its routes hold library versions of their own",
        None,
        Some("Neighbours from an older export: their routes' own library versions are not known"),
    ),
    (
        "hold library versions of their own, not all in this file",
        None,
        Some("Neighbours on routes of several library versions: computed with one of them"),
    ),
    (
        "its project's own libraries cannot be read",
        None,
        Some("Another line is not checked against: its libraries cannot be read"),
    ),
    (
        "of the points checked. Sections NOT CHECKED",
        None,
        Some("The run ended early: the sections it had not finished are not checked"),
    ),
    (
        "before every point near any one section was checked",
        None,
        Some("The run ended before any section was finished: there is no result"),
    ),
    (
        "points of the rules were compared with the wires",
        Some(About::Ground),
        Some("The time ran out: not every point was compared with the wires"),
    ),
    (
        "no structure with a suspension string has a weight span below 0",
        Some(About::Strings),
        Some("Uplift checked at the suspension strings only, not at the dead-ends"),
    ),
    (
        "every obstacle projected on the centreline",
        Some(About::Ground),
        Some("Every obstacle taken in the vertical plane of the wire (conservative)"),
    ),
    (
        "the line gives none",
        Some(About::Structures),
        Some("{}: the line gives none"),
    ),
    (
        "the piece's gusset plates not in it",
        Some(About::Structures),
        Some("{of}: the gusset plates of the piece are not in its wind"),
    ),
    (
        "the piles alone do not hold a footing upright",
        Some(About::Foundation),
        Some(
            "The piles alone do not hold a footing upright: the ground under its pad is counted on",
        ),
    ),
    (
        "the ground's strength is not given, so whether it still holds",
        Some(About::Foundation),
        Some("The ground's strength is not given: not looked at whether it still holds a foot"),
    ),
    (
        "in sand: at loads well below what the ground holds",
        Some(About::Foundation),
        Some("In sand the largest moment and the shift can be too small at small loads"),
    ),
    (
        "found no balance of structure and ground",
        Some(About::Foundation),
        Some("{of}: soft and stiff ground under the feet without a balance found, not solved"),
    ),
    (
        "the stitch bolts and packing that pass the plate's force on",
        Some(About::Structures),
        Some("{of}: the stitch bolts and packing behind the plate are not checked"),
    ),
    (
        "the moment of its force times",
        Some(About::Structures),
        Some("{of}: the moment of its force is left out"),
    ),
    (
        "laid out with the member's axis more than the plate's thickness out of",
        Some(About::Structures),
        Some("Plates whose members' axes lie farther from the flange than the plate is thick"),
    ),
    (
        "own end bolts onto",
        Some(About::Structures),
        Some("The end bolts of a member carry the members laid onto it too"),
    ),
    (
        "a joint ticked reviewed is still not laid out",
        Some(About::Structures),
        Some("A joint ticked reviewed is still not checked by the program"),
    ),
    (
        "the reinforcement of the pad round the piles' heads",
        Some(About::Foundation),
        Some("The pad's bars round the piles' heads are not calculated"),
    ),
    (
        "some of these piles push and others pull",
        Some(About::Foundation),
        Some("Piles that push and pull in one section: its shear is often far on the safe side"),
    ),
    (
        "the bond the bars need at their ends, are given and compared",
        Some(About::Foundation),
        Some("The stresses in the concrete and its bars are compared with no strength"),
    ),
    (
        "the twist the ground puts into a beam that tilts",
        Some(About::Foundation),
        None,
    ),
    (
        "under another id: its library releases",
        Some(About::Values),
        None,
    ),
    (
        "under another id: their library releases",
        Some(About::Values),
        None,
    ),
    (
        "comes as a new route, without the library releases of a deleted one",
        Some(About::Values),
        None,
    ),
    (
        "two feet and their beam as one body",
        Some(About::Foundation),
        None,
    ),
    (
        "it is not given whether the concrete is cast against the ground",
        Some(About::Foundation),
        None,
    ),
];

/// The words that say what a note is about: the first of them in what it
/// says first decides, else the first in the whole text.
const WORDS: &[(&str, About)] = &[
    ("jumper", About::Jumpers),
    ("string", About::Strings),
    ("insulator", About::Strings),
    ("post ", About::Strings),
    ("posts", About::Strings),
    ("post's", About::Strings),
    ("foundation", About::Foundation),
    ("footing", About::Foundation),
    ("pile", About::Foundation),
    ("pad", About::Foundation),
    ("slab", About::Foundation),
    ("chimney", About::Foundation),
    ("upright bars", About::Foundation),
    ("frame's beams", About::Foundation),
    ("slope as a whole", About::Foundation),
    ("body of the slope", About::Foundation),
    ("bodies right beside", About::Foundation),
    ("structure", About::Structures),
    ("pylon", About::Structures),
    ("tower", About::Structures),
    ("pole", About::Structures),
    ("member", About::Structures),
    ("crossarm", About::Structures),
    ("joint", About::Structures),
    ("equipment", About::Structures),
    ("foot", About::Structures),
    ("feet", About::Structures),
    ("legs", About::Structures),
    ("guy", About::Structures),
    ("bolt", About::Structures),
    ("attachment point", About::Structures),
    ("wire", About::Wires),
    ("conductor", About::Wires),
    ("section", About::Wires),
    ("span", About::Wires),
    ("wind", About::Wires),
    ("ice", About::Wires),
    ("snow", About::Wires),
    ("tension", About::Wires),
    ("swing", About::Wires),
    ("blowout", About::Wires),
    ("subconductor", About::Wires),
    ("ground", About::Ground),
    ("terrain", About::Ground),
    ("lidar", About::Ground),
    ("point cloud", About::Ground),
    ("survey", About::Ground),
    ("tree", About::Ground),
    ("trunk", About::Ground),
    ("vegetation", About::Ground),
    ("points scanned", About::Ground),
    ("obstacle", About::Ground),
    ("layer", About::Ground),
    ("taken to go on", About::Ground),
    ("rule", About::Values),
    ("value", About::Values),
    ("setting", About::Values),
    ("parameter", About::Values),
    ("voltage", About::Values),
    ("current", About::Values),
    ("weather case", About::Values),
    ("load case", About::Values),
    ("loads of this case", About::Values),
    ("what hangs", About::Structures),
    ("limit", About::Values),
    ("factor", About::Values),
    ("file", About::Values),
];

/// What `note` is about.
fn about(note: &str) -> About {
    if let Some(a) = known(note).and_then(|(_, a, _)| *a) {
        return a;
    }
    let said = said(note);
    first_word(&clause(&said.text, 0))
        .or_else(|| first_word(&said.text))
        .or_else(|| first_word(note))
        .unwrap_or(About::Other)
}

fn known(note: &str) -> Option<&'static (&'static str, Option<About>, Option<&'static str>)> {
    KNOWN.iter().find(|(words, _, _)| note.contains(words))
}

/// The first of [`WORDS`] in `text`, at the start of a word and not in a name.
fn first_word(text: &str) -> Option<About> {
    let low = unquoted(text).to_lowercase();
    (WORDS.iter())
        .filter_map(|(w, a)| {
            low.match_indices(w)
                .map(|(k, _)| k)
                .find(|k| !low[..*k].ends_with(|c: char| c.is_alphanumeric()))
                .map(|k| (k, usize::MAX - w.len(), *a))
        })
        .min()
        .map(|(_, _, a)| a)
}

/// `text` without what stands in quotation marks: names.
fn unquoted(text: &str) -> String {
    let mut inside = false;
    text.chars()
        .filter(|c| {
            if *c == '"' {
                inside = !inside;
            }
            !inside
        })
        .collect()
}

// ------------------------------------------------------- the short line

/// The short line of `note`: what it is about, by itself, in at most
/// [`SHORT`] characters.
pub fn short(note: &str) -> String {
    short_of(note, SHORT)
}

/// The short line of a text of several parts, with where it is said if there
/// is room for it.
fn short_at(Parts { of, what, place }: Parts) -> String {
    let mut line = short(what);
    if !of.is_empty() {
        let small = (said(what).text.chars().next()).is_some_and(char::is_lowercase);
        let mut c = line.chars();
        line = match c.next() {
            Some(a) if small => format!("{of}: {}{}", a.to_lowercase(), c.as_str()),
            _ => format!("{of}: {line}"),
        };
        line = fitted(&line, SHORT);
    }
    let whole = format!("{line} ({place})");
    match place.is_empty() || whole.chars().count() > SHORT {
        true => line,
        false => whole,
    }
}

/// `note` with what a solve says of itself said once: "not solved: section S1
/// not solved: no usable solution: 1703 m …" is "section S1 not solved: 1703 m
/// …".
fn solved_once(note: &str) -> std::borrow::Cow<'_, str> {
    const NOT: &str = "not solved: ";
    let mut out = std::borrow::Cow::Borrowed(note);
    if note.contains("no usable solution: ") {
        out = note.replace("no usable solution: ", "").into();
    }
    if let (Some(a), Some(b)) = (out.find(NOT), out.rfind(NOT))
        && a < b
        && !out[a + NOT.len()..b].contains([';', '\n'])
        && !out[..a].trim_end().ends_with(|c: char| c.is_alphanumeric())
    {
        let mut one = out.into_owned();
        one.replace_range(a..a + NOT.len(), "");
        out = one.into();
    }
    out
}

fn short_of(note: &str, most: usize) -> String {
    let once = solved_once(note);
    let note = once.as_ref();
    let mut said = said(note);
    if said.text.is_empty() && said.of.is_empty() {
        said.text = note.trim().to_owned();
    }
    let text = match known(note).and_then(|(_, _, s)| *s) {
        Some(s) if s.contains("{of}") => {
            let of = match said.of.is_empty() {
                true => clause(&said.text, 0),
                false => said.of.clone(),
            };
            s.replace("{of}", &of)
        }
        Some(s) if s.contains("{members}") => {
            said.of.clear();
            let n = (note.split_once(" member(s) NOT ON")).and_then(|(b, _)| b.rsplit(' ').next());
            s.replace("{members}", n.unwrap_or("Some"))
        }
        Some(s) if s.contains("{strings}") => {
            said.of.clear();
            let of = (note.split_once("the string(s) ")).and_then(|(_, n)| n.split_once(" have "));
            s.replace("{strings}", of.map_or("", |(names, _)| names))
        }
        Some(s) if s.contains("{pulls}") => {
            said.of.clear();
            s.replace("{pulls}", &pulls(note))
        }
        Some(s) => s.replace("{}", &first_said(&said.text)),
        None => first_said(&said.text),
    };
    // A line of the table speaks for itself, but for an object's name.
    let whole = known(note).is_some_and(|(_, _, s)| s.is_some()) && !is_name(&said.of);
    let text = match said.of.is_empty() || whole || text.contains(&said.of) {
        true => text,
        false => format!("{}: {text}", said.of),
    };
    let text = lists_cut(text.trim_end_matches(['.', ':', ';', ',', ' ', '—']));
    let text = fitted(&text, most);
    let first = text.split([' ', ':']).next().unwrap_or_default();
    let mut c = text.chars();
    match c.next() {
        Some(a) if a.is_lowercase() && (said.of.is_empty() || !is_name(first)) => {
            a.to_uppercase().chain(c).collect::<String>()
        }
        _ => text,
    }
}

/// Of a note on the jumpers whose own pull is missing in the loads: how many
/// they are, the largest force missing, and how many would pull harder than
/// their wire holds; empty where the text does not say it in the known way.
fn pulls(note: &str) -> String {
    const SIZED: &str = ", with the ends where they are: ";
    const WITHOUT: &str = "Without a size: ";
    const HARDER: &str = " harder than its wire's rated strength";
    let plain = without_brackets(note);
    let Some((_, named)) = (plain.split_once(" Safe: ")).and_then(|(_, s)| s.split_once(". "))
    else {
        return String::new();
    };
    if named.contains(['(', ')']) {
        return String::new();
    }
    // The names of a list, "… and 4 more" counted.
    let names = |list: &str| -> usize {
        (list.split(", "))
            .map(|n| {
                (n.strip_prefix("and "))
                    .and_then(|n| n.strip_suffix(" more")?.parse().ok())
                    .unwrap_or(1)
            })
            .sum()
    };
    let lists = named.split(". ").filter(|l| !l.trim().is_empty());
    let all: usize = lists
        .map(|l| {
            let l = l.split_once(SIZED).map_or(l, |(_, l)| l);
            let l = l.trim_start_matches(WITHOUT).trim_start_matches("Also: ");
            names(l.trim_end_matches('.'))
        })
        .sum();
    let mut out = format!(": {all} jumper{}", if all == 1 { "" } else { "s" });
    // The largest stands first.
    let largest = (named.split_once(SIZED))
        .and_then(|(_, l)| l.split_once(" kN"))
        .and_then(|(l, _)| l.rsplit(' ').next()?.parse::<f64>().ok());
    if let Some(kn) = largest {
        out.push_str(&match kn < 10.0 {
            true => format!(", up to {kn:.1} kN"),
            false => format!(", up to {kn:.0} kN"),
        });
    }
    // Each reason in brackets after the names it is of.
    let harder: usize = (note.match_indices(HARDER))
        .filter_map(|(k, _)| {
            let before = &note[..note[..k].rfind(" (in \"")?];
            let from = (before.rfind("), ").map(|k| k + 3))
                .max(before.rfind(WITHOUT).map(|k| k + WITHOUT.len()))?;
            Some(names(&before[from..]))
        })
        .sum();
    match harder {
        0 => {}
        1 => out.push_str("; 1 more than its wire holds"),
        n => out.push_str(&format!("; {n} more than their wires hold")),
    }
    out
}

/// What `text` says first that says something by itself.
fn first_said(text: &str) -> String {
    let mut said = String::new();
    for k in 0.. {
        let next = clause(text, k);
        let on = [
            "Left out",
            "What is left out",
            "Why it can be unsafe",
            "Unsafe",
            "Safe",
        ];
        let enough = said.chars().count() >= 10;
        let long = said.chars().count() >= 16 && lists_cut(&next).chars().count() > SHORT;
        if next == said || long || (enough && on.iter().any(|w| next.ends_with(w))) {
            break;
        }
        said = next;
        if stands(&said) {
            break;
        }
    }
    said
}

/// A note without its marks: of what it speaks, when it begins with that, and
/// what it says.
struct Said {
    of: String,
    text: String,
}

/// The marks, the longest first.
const MARKS: [&str; 3] = [NOT_ALL_CHECKED, NOT_CHECKED, NOT_SAFE];

fn said(note: &str) -> Said {
    let note = note.trim_start().trim_start_matches("• ");
    // (Its heading says it, or [`Category::lead`].)
    let note = note.strip_prefix("LIMIT EXCEEDED: ").unwrap_or(note);
    let mark = |s: &str| {
        (MARKS.iter())
            .filter_map(|m| s.find(m).map(|k| (k, k + m.len())))
            .min()
    };
    let ends = |c: char| c.is_whitespace() || matches!(c, ':' | ';' | ',' | '.' | '—' | '-');
    let Some((from, mut to)) = mark(note) else {
        let (of, text) = (String::new(), note.trim().to_owned());
        return Said { of, text };
    };
    // A second mark right after the first ("NOT CHECKED, NOT ON THE …").
    while let Some((k, e)) = mark(&note[to..])
        && note[to..to + k].chars().all(ends)
    {
        to += e;
    }
    let mut before = note[..from].trim_matches(|c| ends(c) || c == '(').trim();
    // "wind on the structure (0–12 m; NOT ON …": without the open bracket.
    if let Some(k) = before
        .rfind('(')
        .filter(|k| *k > 0 && !before[*k..].contains(')'))
    {
        before = before[..k].trim();
    }
    let mut after = note[to..].trim_matches(ends);
    // "(small): …", "(local conditions not taken): …"
    if after.starts_with('(')
        && let Some(k) = after.find("): ").or_else(|| after.find(") "))
    {
        after = after[k + 1..].trim_start_matches(ends);
    }
    let after = after.trim_start_matches(')').trim();
    if matches!(before, "warning" | "Warning" | "note" | "Note") {
        before = "";
    }
    let name = before.chars().count() <= 40 && !after.is_empty();
    match before.is_empty() {
        true => Said {
            of: String::new(),
            text: after.to_owned(),
        },
        // ("No density: the pole's own weight …")
        false if name => Said {
            of: before.to_owned(),
            text: match ["The ", "A ", "An ", "It ", "Its "]
                .iter()
                .any(|w| after.starts_with(w))
            {
                true => format!("{}{}", after[..1].to_lowercase(), &after[1..]),
                false => after.to_owned(),
            },
        },
        false => Said {
            of: String::new(),
            text: format!("{before}; {after}"),
        },
    }
}

/// Whether `clause` says something by itself: not only where or for what
/// ("for the pulls of S1").
fn stands(clause: &str) -> bool {
    const OPEN: [&str; 9] = [
        "for ",
        "where ",
        "as ",
        "in the cases",
        "far from",
        "unless ",
        "on ",
        "here",
        "yet",
    ];
    let c = clause.trim_start();
    let rest = OPEN.iter().any(|o| c.starts_with(o)) && !c.contains(": ");
    // (Why it is not solved comes next.)
    let rest = rest || c.ends_with("not solved");
    c.chars().count() >= 16 && c.split(' ').count() > 2 && !rest && !only_named(c)
}

/// Whether `clause` only names an object: "rule \"Ground\"", "wire type
/// acsr-1", "S1 span 4", "structure T86 and 20 more".
fn only_named(clause: &str) -> bool {
    const KINDS: [&str; 15] = [
        "rule",
        "wire",
        "type",
        "structure",
        "section",
        "span",
        "route",
        "string",
        "jumper",
        "case",
        "set",
        "and",
        "more",
        "calculation",
        "level",
    ];
    let numbered = |w: &str| w.chars().any(|c| c.is_ascii_digit());
    let bare = unquoted(clause).to_lowercase();
    let words = bare.split(|c: char| c.is_whitespace() || c == '"');
    let mut words = words.filter(|w| !w.is_empty()).peekable();
    let kind =
        (words.peek()).is_some_and(|w| KINDS.contains(w) || numbered(w)) || clause.starts_with('"');
    kind && words.all(|w| KINDS.contains(&w) || numbered(w))
}

/// What `text` says first, without what stands in brackets: up to the end of
/// a sentence or of one of its parts, `more` parts further.
fn clause(text: &str, more: usize) -> String {
    let text = without_brackets(text);
    let mut quoted = false;
    let mut left = more;
    for (k, c) in text.char_indices() {
        if c == '"' {
            quoted = !quoted;
        }
        let rest = &text[k..];
        let end = !quoted
            && (rest.starts_with(": ")
                || rest.starts_with("; ")
                || rest.starts_with(" — ")
                || c == '\n'
                || (rest.starts_with(". ") && !short_word(&text[..k])));
        if end {
            if left == 0 {
                return text[..k].trim().to_owned();
            }
            left -= 1;
        }
    }
    text.trim().trim_end_matches('.').to_owned()
}

/// Whether `text` ends in a word written short with a point ("e.g.").
fn short_word(text: &str) -> bool {
    ["e.g", "i.e", "approx", "no", "fig", "cf"]
        .iter()
        .any(|w| text.to_lowercase().ends_with(&format!(" {w}")))
}

/// `text` without its brackets and what is in them, but for "member(s)".
fn without_brackets(text: &str) -> String {
    if text.matches('(').count() != text.matches(')').count() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut depth = 0_usize;
    let mut chars = text.char_indices();
    while let Some((k, c)) = chars.next() {
        match c {
            '(' if depth == 0 && text[k..].starts_with("(s)") => {
                out.push_str("(s)");
                chars.nth(1);
            }
            '(' => {
                if depth == 0 {
                    out.truncate(out.trim_end().len());
                }
                depth += 1;
            }
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// A list of four names or more as its first two and the number of the rest.
fn lists_cut(text: &str) -> String {
    let parts: Vec<&str> = text.split(", ").collect();
    let name = |p: &str| p.chars().count() <= 24 && p.split(' ').count() <= 3;
    // The longest run of parts that are names between two others.
    let mut best = (0, 0);
    let mut from = 1;
    for k in 1..=parts.len() {
        if k == parts.len() || !name(parts[k]) {
            if k - from > best.1 - best.0 {
                best = (from, k);
            }
            from = k + 1;
        }
    }
    let (a, b) = best;
    if b == a {
        return text.to_owned();
    }
    // The last name stands before the words that go on.
    let mut rest: Vec<String> = parts[b..].iter().map(|p| (*p).to_owned()).collect();
    let mut more = b - a - 1;
    if let Some(p) = rest.first_mut() {
        let named = |w: &&str| {
            w.chars().any(|c| c.is_uppercase() || c.is_ascii_digit())
                || matches!(*w, "and" | "span")
        };
        let words: Vec<&str> = p.split(' ').take_while(named).collect();
        if !words.is_empty() {
            let mut on: Vec<&str> = p.split(' ').skip(words.len()).collect();
            // "T3 have …", "T3 and T4 have …", "T3 and 5 more have …".
            for n in words.split(|w| *w == "and").filter(|n| !n.is_empty()) {
                more += match n {
                    [k] if on.first() == Some(&"more") && k.parse::<usize>().is_ok() => {
                        on.remove(0);
                        k.parse().unwrap_or(1)
                    }
                    _ => 1,
                };
            }
            *p = on.join(" ");
        }
    }
    let on = match rest.is_empty() {
        true => String::new(),
        false if more == b - a - 1 => format!(", {}", rest.join(", ")),
        false => format!(" {}", rest.join(", ")),
    };
    if more < 2 {
        return text.to_owned();
    }
    let cut = format!("{} and {more} more{on}", parts[..=a].join(", "));
    cut.trim_end().to_owned()
}

/// `text` in at most `most` characters: up to the last comma that fits, else
/// the last word, with "…".
fn fitted(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let end = (text.char_indices().nth(most - 1)).map_or(text.len(), |(k, _)| k);
    let head = &text[..end];
    if let Some(k) = head.rfind(", ").filter(|k| *k * 2 >= end) {
        return head[..k].to_owned();
    }
    let k = head.rfind(' ').unwrap_or(end);
    format!("{}…", head[..k].trim_end_matches([',', ':', ';']))
}

#[cfg(test)]
mod tests;
