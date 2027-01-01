// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The rows as edited made into one session command: the objects' cells
//! parsed, the plugins' fields, targets reached.

use super::*;

/// The kind, id and new id of a rename.
fn renames(c: &Command) -> Option<(Kind, &str, &str)> {
    match c {
        Command::Rename { kind, id, new_id } => Some((*kind, id, new_id)),
        Command::RenameSystem { id, new_id } => Some((Kind::System, id, new_id)),
        _ => None,
    }
}

/// `commands` with the renames in an order in which each new id is free when
/// it is given: one onto another's id after that one has left it (T5 to T4,
/// then T6 to T5, whatever the order of the rows), ids exchanged through one
/// set aside. Refused: a jumper written with a tap on an id that is another
/// jumper's afterwards (which of the two is meant it does not say); two given
/// one id.
fn renames_in_order(commands: Vec<(String, Command)>) -> Result<Vec<(String, Command)>, String> {
    let of: BTreeMap<(Kind, String), usize> = (commands.iter().enumerate())
        .filter_map(|(k, (_, c))| renames(c).map(|(kind, id, _)| ((kind, id.to_owned()), k)))
        .collect();
    // (The rename that frees the id rename `k` gives.)
    let frees = |k: usize| -> Option<usize> {
        let (kind, _, to) = renames(&commands[k].1)?;
        of.get(&(kind, to.trim().to_owned())).copied()
    };
    if !(0..commands.len()).any(|k| frees(k).is_some()) {
        return Ok(commands);
    }
    // (Each new id once: so what is followed below ends, or comes back to
    // where it began.)
    let mut given: BTreeMap<(Kind, &str), &str> = BTreeMap::new();
    for (kind, id, to) in commands.iter().filter_map(|(_, c)| renames(c)) {
        if let Some(other) = given.insert((kind, to.trim()), id) {
            return Err(format!(
                "{what}s {other} and {id} are both given the id {}: each needs an id of its own",
                to.trim(),
                what = kind.as_str().replace('_', " ")
            ));
        }
    }
    for (_, c) in &commands {
        let Command::Put {
            kind: Kind::Jumper,
            id,
            value,
            ..
        } = c
        else {
            continue;
        };
        let Ok(mut j) = serde_json::from_value::<ohl_line::Jumper>(value.clone()) else {
            continue;
        };
        for t in [&mut j.from, &mut j.to]
            .into_iter()
            .filter_map(ohl_line::JumperEnd::tap_mut)
        {
            if let ohl_line::Tap::Jumper { jumper, .. } = t
                && of.contains_key(&(Kind::Jumper, jumper.clone()))
                && (of.values()).any(|k| {
                    renames(&commands[*k].1)
                        .is_some_and(|(k, _, to)| k == Kind::Jumper && to.trim() == jumper)
                })
            {
                return Err(format!(
                    "jumper {id} has its tap on {jumper}, an id one jumper leaves and another one \
                     takes: apply the ids first, then the other changes of {id}"
                ));
            }
        }
    }
    let mut order: Vec<Vec<usize>> = Vec::new();
    let mut done = vec![false; commands.len()];
    for k in 0..commands.len() {
        if done[k] {
            continue;
        }
        // Those to be done before it, the last first; a ring closes at `k`.
        let mut chain = vec![k];
        let mut ring = false;
        while let Some(next) = frees(*chain.last().expect("one")) {
            if done[next] {
                break;
            }
            if next == k {
                ring = true;
                break;
            }
            chain.push(next);
        }
        for i in &chain {
            done[*i] = true;
        }
        chain.reverse();
        match ring && chain.len() > 1 {
            true => order.push(chain),
            false => order.extend(chain.into_iter().map(|i| vec![i])),
        }
    }
    let mut commands: Vec<Option<(String, Command)>> = commands.into_iter().map(Some).collect();
    let mut out = Vec::new();
    for group in order {
        let mut steps: Vec<(String, Command)> =
            (group.iter()).filter_map(|i| commands[*i].take()).collect();
        if steps.len() < 2 {
            out.append(&mut steps);
            continue;
        }
        // A ring: the last one's object set aside, then the others, each
        // onto the id left, then it onto its own.
        let (_, last) = steps.last_mut().expect("two or more");
        let mut aside = last.clone();
        if let (
            Command::Rename { id, .. } | Command::RenameSystem { id, .. },
            Command::Rename { new_id, .. } | Command::RenameSystem { new_id, .. },
        ) = (&mut *last, &mut aside)
        {
            *new_id = format!("{id} (set aside)");
            id.clone_from(new_id);
        }
        let what: Vec<String> = steps.iter().map(|(what, _)| what.clone()).collect();
        let each = steps.into_iter().map(|(_, c)| c);
        out.push((
            what.join(", "),
            Command::Batch {
                commands: std::iter::once(aside).chain(each).collect(),
            },
        ));
    }
    Ok(out)
}

impl TableKind {
    /// One object of the kinds whose first column is their id, in words.
    fn with_an_id(self) -> Option<&'static str> {
        Some(match self {
            Self::Structures => "structure",
            Self::Sections => "section",
            Self::Jumpers => "jumper",
            Self::Routes => "route",
            Self::Alignments => "alignment",
            Self::Systems => "system",
            Self::Circuits => "circuit",
            _ => return None,
        })
    }

    /// Refuses the page's changes when they would leave two rows with one
    /// id, naming both: the second would take the place of the first.
    fn one_id_each(self, rows: &[Row], page: &TablePage) -> Result<(), String> {
        let Some(what) = self.with_an_id() else {
            return Ok(());
        };
        let typed = |key: &String| {
            (page.edits.get(key))
                .and_then(|e| e.get(&0))
                .map(|id| id.trim())
                .filter(|id| id != key)
        };
        if page.added.is_empty() && !page.edits.keys().any(|k| typed(k).is_some()) {
            return Ok(());
        }
        // Under each id after Apply: its row's key, or none for a new row.
        let mut after: BTreeMap<&str, Option<&str>> = BTreeMap::new();
        let there = (rows.iter())
            .filter(|r| !page.deleted.contains(&r.key))
            .map(|r| (typed(&r.key).unwrap_or(&r.key), Some(r.key.as_str())));
        let new = (page.added.iter())
            .filter_map(|cells| cells.first())
            .map(|id| (id.trim(), None));
        for (id, row) in there.chain(new).filter(|(id, _)| !id.is_empty()) {
            let Some(other) = after.insert(id, row) else {
                continue;
            };
            return Err(match (other, row) {
                (Some(a), Some(b)) if a != id && b != id => format!(
                    "{what}s {a} and {b} are both given the id {id}: each needs an id of its own"
                ),
                (Some(a), Some(b)) => {
                    let from = if a == id { b } else { a };
                    format!("{what} {from} cannot have the id {id}: there is a {what} {id}")
                }
                (Some(a), None) if a == id => {
                    format!("a new row has the id {id}: there is a {what} {id}")
                }
                (Some(a), None) => format!(
                    "{what} {a} and a new row are both given the id {id}: each needs an id of \
                     its own"
                ),
                (None, _) => {
                    format!("two new rows have the id {id}: each {what} needs an id of its own")
                }
            });
        }
        Ok(())
    }

    /// What the page's changes do.
    pub fn changes(
        self,
        model: &Model,
        case: usize,
        rows: &[Row],
        page: &TablePage,
    ) -> Result<Changes, String> {
        if self == TableKind::WeatherCases {
            return weather_file(model, rows, page);
        }
        if self == TableKind::Insulators {
            return insulator_changes(model, rows, page);
        }
        if self == TableKind::StringShapes {
            return string_shape_changes(model, rows, page);
        }
        if self == TableKind::LoadTypes {
            return load_type_changes(model, rows, page);
        }
        self.one_id_each(rows, page)?;
        let stored = model
            .stored_line()
            .ok_or_else(|| "read-only: open a project to edit".to_owned())?;
        let session = &model
            .editing
            .as_ref()
            .map_err(|e| format!("read-only: {e}"))?
            .session;
        let row_of = |key: &str| {
            rows.iter()
                .find(|r| r.key == key)
                .ok_or_else(|| format!("{key} is no longer in the line"))
        };
        let existing = |key: &String| -> Result<Cells<'_>, String> {
            let row = row_of(key)?;
            Ok(Cells {
                row: &row.cells,
                typed: page.edits.get(key),
                defaulted: &row.defaulted,
            })
        };
        let mut out = Changes::default();
        match self {
            TableKind::Structures => {
                for key in &page.deleted {
                    let i = session.structure_deletion(key).map_err(|e| e.to_string())?;
                    if i.has_dependents() {
                        out.takes.push(i.summary());
                    }
                    out.commands.push((
                        format!("deleted structure {key}"),
                        Command::Delete {
                            kind: Kind::Structure,
                            id: key.clone(),
                            confirm: true,
                        },
                    ));
                }
                for key in page.edits.keys().filter(|k| !page.deleted.contains(*k)) {
                    let c = existing(key)?;
                    let mut form = StructureForm::of(model, key)
                        .ok_or_else(|| format!("no structure {key}"))?;
                    // The table changes the structure only (its alignment
                    // point stays tied as it is).
                    form.on_alignment = None;
                    structure_cells(&mut form, &c, model, key)?;
                    let (what, cmd) = form.command(Some(stored))?;
                    let new_id = c.get(0).trim().to_owned();
                    if new_id != *key {
                        out.commands.push((
                            format!("renamed structure {key} to {new_id}"),
                            Command::Rename {
                                kind: Kind::Structure,
                                id: key.clone(),
                                new_id: new_id.clone(),
                            },
                        ));
                        out.commands.push((what, retarget(cmd, &new_id)));
                    } else {
                        out.commands.push((what, cmd));
                    }
                }
                for cells in &page.added {
                    let c = Cells {
                        row: cells,
                        typed: None,
                        defaulted: &[],
                    };
                    let id = c.get(0).trim().to_owned();
                    let mut form = StructureForm::new_at(model, [0.0; 3]);
                    form.id = id.clone();
                    form.structure_type = None;
                    form.on_ground = false;
                    structure_cells(&mut form, &c, model, &id)?;
                    out.commands.push(form.command(Some(stored))?);
                }
            }
            TableKind::Sections => {
                for key in &page.deleted {
                    let i = session
                        .deletion_impact(Kind::Section, key)
                        .map_err(|e| e.to_string())?;
                    if i.has_dependents() {
                        out.takes.push(i.summary());
                    }
                    out.commands.push((
                        format!("deleted section {key}"),
                        Command::Delete {
                            kind: Kind::Section,
                            id: key.clone(),
                            confirm: true,
                        },
                    ));
                }
                for key in page.edits.keys().filter(|k| !page.deleted.contains(*k)) {
                    let c = existing(key)?;
                    let display = [
                        TableKind::Sections.column("display cases"),
                        TableKind::Sections.column("display °C"),
                    ];
                    let only_display = page
                        .edits
                        .get(key)
                        .is_some_and(|e| e.keys().all(|k| display.contains(k)));
                    let new_id = c.get(0).trim().to_owned();
                    if display.iter().any(|&k| c.changed(k)) {
                        out.display.push(new_id.clone());
                    }
                    if only_display {
                        // The display settings alone: the section as it is
                        // with them (one logged, undoable put).
                        let mut s = stored
                            .sections
                            .iter()
                            .find(|s| s.id == *key)
                            .ok_or_else(|| format!("no section {key}"))?
                            .clone();
                        s.display_cases = display_case(model, &c.get(display[0]))?;
                        s.display_temperature_c =
                            opt_num(&c.get(display[1]), &format!("{key} display °C"))?;
                        out.commands.push((
                            format!("section {key}: display settings"),
                            Command::Put {
                                kind: Kind::Section,
                                id: key.clone(),
                                value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
                                ord: None,
                            },
                        ));
                        continue;
                    }
                    let mut form =
                        SectionForm::of(model, key).ok_or_else(|| format!("no section {key}"))?;
                    section_cells(&mut form, &c, model, case, key, &mut out.targets)?;
                    let (what, cmd) = form.command(Some(stored))?;
                    // Its circuit's other sections take its name, phase and
                    // system (but those changed here by hand): listed to
                    // confirm.
                    let by_hand: Vec<String> = page.edits.keys().cloned().collect();
                    let mates: Vec<_> = form
                        .circuit_mates(stored, key)
                        .into_iter()
                        .filter(|(id, _)| !by_hand.contains(id))
                        .collect();
                    if !mates.is_empty() {
                        out.takes.push(format!(
                            "section {key}: its conductor path's {} change too",
                            mates
                                .iter()
                                .map(|(id, what)| format!("{id} ({})", what.join(", ")))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    let mut mate_puts = form.circuit_puts(stored, key, &by_hand)?;
                    // A colour typed: every section of its circuit (by its
                    // name) takes it, listed to confirm.
                    if c.changed(TableKind::Sections.column("colour"))
                        && !form.circuit.trim().is_empty()
                    {
                        let mut taking = Vec::new();
                        for s in stored.sections.iter().filter(|s| {
                            s.id != *key
                                && s.circuit_name == form.circuit
                                && !by_hand.contains(&s.id)
                                && s.color != form.color
                        }) {
                            let put = mate_puts.iter_mut().find(|(_, cmd)| {
                                matches!(cmd, Command::Put { kind: Kind::Section, id, .. } if *id == s.id)
                            });
                            match put {
                                Some((_, Command::Put { value, .. })) => {
                                    value["color"] = serde_json::to_value(&form.color)
                                        .map_err(|e| e.to_string())?;
                                }
                                _ => {
                                    let mut m = s.clone();
                                    m.color = form.color.clone();
                                    mate_puts.push((
                                        format!(
                                            "section {}: the colour of its conductor path",
                                            s.id
                                        ),
                                        Command::Put {
                                            kind: Kind::Section,
                                            id: s.id.clone(),
                                            value: serde_json::to_value(&m)
                                                .map_err(|e| e.to_string())?,
                                            ord: None,
                                        },
                                    ));
                                }
                            }
                            taking.push(s.id.clone());
                        }
                        if !taking.is_empty() {
                            out.takes.push(format!(
                                "section {key}: its conductor path {}'s sections take its colour: {}",
                                form.circuit,
                                taking.join(", ")
                            ));
                        }
                    }
                    if new_id != *key {
                        out.commands.push((
                            format!("renamed section {key} to {new_id}"),
                            Command::Rename {
                                kind: Kind::Section,
                                id: key.clone(),
                                new_id: new_id.clone(),
                            },
                        ));
                        out.commands.push((what, retarget(cmd, &new_id)));
                    } else {
                        out.commands.push((what, cmd));
                    }
                    out.commands.extend(mate_puts);
                }
                for cells in &page.added {
                    let c = Cells {
                        row: cells,
                        typed: None,
                        defaulted: &[],
                    };
                    let id = c.get(0).trim().to_owned();
                    let mut form = SectionForm::new_through(model, case, Vec::new(), None);
                    form.id = id.clone();
                    section_cells(&mut form, &c, model, case, &id, &mut out.targets)?;
                    if form.display_temperature_c.is_some() || !form.display_cases.is_empty() {
                        out.display.push(id);
                    }
                    out.commands.push(form.command(Some(stored))?);
                }
            }
            TableKind::Strings => {
                // One put per structure with all its strings changed.
                let mut structures: BTreeMap<String, Structure> = BTreeMap::new();
                let take = |structures: &mut BTreeMap<String, Structure>,
                            id: &str|
                 -> Result<(), String> {
                    if !structures.contains_key(id) {
                        let s = stored
                            .structure(id)
                            .ok_or_else(|| format!("no structure {id}"))?
                            .clone();
                        structures.insert(id.to_owned(), s);
                    }
                    Ok(())
                };
                // A string of a typed structure's type becomes its own with
                // the strings and wire points that move with it.
                let own = |s: &mut Structure, label: &str| -> Result<(), String> {
                    if s.string(label).is_some() {
                        return Ok(());
                    }
                    let form = StringForm::of_string(model, &s.id, label)
                        .ok_or_else(|| format!("no string {} {label}", s.id))?;
                    form.apply_to(s, model.line.structure(&s.id));
                    Ok(())
                };
                for key in &page.deleted {
                    let (id, label) = key.split_once('\t').unwrap_or((key, ""));
                    take(&mut structures, id)?;
                    let s = structures.get_mut(id).expect("taken");
                    own(s, label)?;
                    s.strings.retain(|x| x.label != label);
                }
                for key in page.edits.keys().filter(|k| !page.deleted.contains(*k)) {
                    let (id, label) = key.split_once('\t').unwrap_or((key, ""));
                    take(&mut structures, id)?;
                    let c = existing(key)?;
                    let s = structures.get_mut(id).expect("taken");
                    own(s, label)?;
                    let x = s
                        .strings
                        .iter_mut()
                        .find(|x| x.label == label)
                        .ok_or_else(|| format!("no string {id} {label}"))?;
                    let before = x.clone();
                    string_cells(x, &c, &format!("{id} {label}"))?;
                    if x.insulator.is_none() && before.insulator.is_some() {
                        library_cell_emptied(model, id, x, before, &c)?;
                    } else if x.insulator != before.insulator {
                        another_entry(model, id, x, &before, &c);
                    }
                    post_cells(model, x, &c, &format!("{id} {label}"))?;
                }
                for cells in &page.added {
                    let c = Cells {
                        row: cells,
                        typed: None,
                        defaulted: &[],
                    };
                    let id = c.get(0).trim().to_owned();
                    if id.is_empty() {
                        return Err("a new string needs its structure".into());
                    }
                    take(&mut structures, &id)?;
                    let s = structures.get_mut(&id).expect("taken");
                    let mut x = ohl_line::InsulatorString::default();
                    string_cells(&mut x, &c, &format!("{id} new string"))?;
                    post_cells(model, &mut x, &c, &format!("{id} new string"))?;
                    if x.label.is_empty() {
                        x.label = format!("S{}", s.strings.len() + 1);
                    }
                    s.strings.push(x);
                }
                for (id, s) in structures {
                    out.commands.push((
                        format!("changed strings of {id}"),
                        Command::Put {
                            kind: Kind::Structure,
                            id: id.clone(),
                            value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
                            ord: None,
                        },
                    ));
                }
            }
            TableKind::Jumpers => {
                for key in &page.deleted {
                    out.commands.push((
                        format!("deleted jumper {key}"),
                        Command::Delete {
                            kind: Kind::Jumper,
                            id: key.clone(),
                            confirm: true,
                        },
                    ));
                }
                for key in page.edits.keys().filter(|k| !page.deleted.contains(*k)) {
                    let c = existing(key)?;
                    let mut j = stored
                        .jumpers
                        .iter()
                        .find(|j| &j.id == key)
                        .ok_or_else(|| format!("no jumper {key}"))?
                        .clone();
                    jumper_cells(&mut j, &c, model, key)?;
                    let new_id = c.get(0).trim().to_owned();
                    let put = Command::Put {
                        kind: Kind::Jumper,
                        id: key.clone(),
                        value: serde_json::to_value(&j).map_err(|e| e.to_string())?,
                        ord: None,
                    };
                    if new_id != *key {
                        out.commands.push((
                            format!("renamed jumper {key} to {new_id}"),
                            Command::Rename {
                                kind: Kind::Jumper,
                                id: key.clone(),
                                new_id: new_id.clone(),
                            },
                        ));
                        out.commands
                            .push((format!("changed jumper {new_id}"), retarget(put, &new_id)));
                    } else {
                        out.commands.push((format!("changed jumper {key}"), put));
                    }
                }
                for cells in &page.added {
                    let c = Cells {
                        row: cells,
                        typed: None,
                        defaulted: &[],
                    };
                    let id = c.get(0).trim().to_owned();
                    let mut j: ohl_line::Jumper = serde_json::from_value(serde_json::json!({
                        "id": id,
                        "cable": "",
                        "from": {"structure": "", "set": 0, "phase": 0},
                        "to": {"structure": "", "set": 0, "phase": 0},
                    }))
                    .map_err(|e| e.to_string())?;
                    jumper_cells(&mut j, &c, model, &id)?;
                    out.commands.push((
                        format!("added jumper {id}"),
                        Command::Put {
                            kind: Kind::Jumper,
                            id,
                            value: serde_json::to_value(&j).map_err(|e| e.to_string())?,
                            ord: None,
                        },
                    ));
                }
            }
            TableKind::Systems => {
                let mut systems = stored.systems.clone();
                for key in &page.deleted {
                    let n = stored
                        .sections
                        .iter()
                        .filter(|s| s.system.as_deref() == Some(key.as_str()))
                        .count();
                    if n > 0 {
                        out.takes
                            .push(format!("system {key}: {n} sections lose their system"));
                    }
                    systems.retain(|s| &s.id != key);
                    for sec in stored
                        .sections
                        .iter()
                        .filter(|s| s.system.as_deref() == Some(key.as_str()))
                    {
                        let mut sec = sec.clone();
                        sec.system = None;
                        out.commands.push((
                            format!("section {} without a system", sec.id),
                            Command::Put {
                                kind: Kind::Section,
                                id: sec.id.clone(),
                                value: serde_json::to_value(&sec).map_err(|e| e.to_string())?,
                                ord: None,
                            },
                        ));
                    }
                }
                for key in page.edits.keys().filter(|k| !page.deleted.contains(*k)) {
                    let c = existing(key)?;
                    let new_id = c.get(0).trim().to_owned();
                    if new_id != *key {
                        out.commands.push((
                            format!("renamed system {key} to {new_id}"),
                            Command::RenameSystem {
                                id: key.clone(),
                                new_id: new_id.clone(),
                            },
                        ));
                    }
                    let s = systems
                        .iter_mut()
                        .find(|s| &s.id == key)
                        .ok_or_else(|| format!("no system {key}"))?;
                    s.id = new_id;
                    system_cells(s, &c, key)?;
                }
                for cells in &page.added {
                    let c = Cells {
                        row: cells,
                        typed: None,
                        defaulted: &[],
                    };
                    let id = c.get(0).trim().to_owned();
                    let mut s: ohl_line::electrical::System =
                        serde_json::from_value(serde_json::json!({
                            "id": id, "voltage_kv": 0.0, "phases": []
                        }))
                        .map_err(|e| e.to_string())?;
                    system_cells(&mut s, &c, &id)?;
                    systems.push(s);
                }
                // The systems are part of the line settings.
                out.commands.push(("changed electrical systems".into(), {
                    let mut line = stored.clone();
                    line.systems = systems;
                    // A circuit of a system deleted: of none said.
                    for c in &mut line.circuits {
                        if c.system.as_ref().is_some_and(|s| page.deleted.contains(s)) {
                            c.system = None;
                        }
                    }
                    ohl_session::line_settings_change(stored, &line)
                }));
            }
            TableKind::Alignments => alignment_list_commands(stored, rows, page, &mut out)?,
            TableKind::AlignmentPoints => {
                point_commands(model, stored, rows, page, &mut out)?;
            }
            TableKind::ConductorPaths => circuit_commands(stored, rows, page, &mut out)?,
            TableKind::Circuits => circuit_list_commands(stored, page, &mut out)?,
            TableKind::Routes => {
                for key in &page.deleted {
                    let i = session
                        .deletion_impact(Kind::Route, key)
                        .map_err(|e| e.to_string())?;
                    if i.has_dependents() {
                        out.takes.push(i.summary());
                    }
                    out.commands.push((
                        format!("deleted route {key}"),
                        Command::Delete {
                            kind: Kind::Route,
                            id: key.clone(),
                            confirm: true,
                        },
                    ));
                }
                for key in page.edits.keys().filter(|k| !page.deleted.contains(*k)) {
                    let c = existing(key)?;
                    let mut r = stored
                        .routes
                        .iter()
                        .find(|r| &r.id == key)
                        .ok_or_else(|| format!("no route {key}"))?
                        .clone();
                    let new_id = c.get(0).trim().to_owned();
                    if new_id.is_empty() {
                        return Err(format!("route {key}: give it an id"));
                    }
                    r.name = c.get(1).trim().to_owned();
                    r.description = c.get(5).trim().to_owned();
                    if new_id != *key {
                        out.commands.push((
                            format!("renamed route {key} to {new_id}"),
                            Command::Rename {
                                kind: Kind::Route,
                                id: key.clone(),
                                new_id: new_id.clone(),
                            },
                        ));
                        r.id = new_id.clone();
                    }
                    out.commands.push((
                        format!("changed route {}", r.id),
                        Command::Put {
                            kind: Kind::Route,
                            id: r.id.clone(),
                            value: serde_json::to_value(&r).map_err(|e| e.to_string())?,
                            ord: None,
                        },
                    ));
                }
                for cells in &page.added {
                    let c = Cells {
                        row: cells,
                        typed: None,
                        defaulted: &[],
                    };
                    let (what, cmd) = crate::editors::new_route(stored, &c.get(0), &c.get(1))?;
                    let mut cmd = cmd;
                    if let Command::Put { value, .. } = &mut cmd {
                        value["description"] = c.get(5).trim().into();
                    }
                    out.commands.push((what, cmd));
                }
            }
            TableKind::Spacers => spacer_commands(stored, page, &existing, &mut out)?,
            TableKind::SpanObjects => span_object_commands(stored, page, &existing, &mut out)?,
            TableKind::WeatherCases
            | TableKind::Insulators
            | TableKind::StringShapes
            | TableKind::LoadTypes => {
                unreachable!("written to its files")
            }
        }
        self.plugin_changes(model, stored, page, &mut out)?;
        out.commands = renames_in_order(std::mem::take(&mut out.commands))?;
        Ok(out)
    }

    /// Plugin column edits: each object's value set (empty: unset) in its
    /// put among `out`'s commands, else in a put of its own.
    pub(super) fn plugin_changes(
        self,
        model: &Model,
        stored: &ohl_line::Line,
        page: &TablePage,
        out: &mut Changes,
    ) -> Result<(), String> {
        let columns = self.plugin_columns(model);
        if columns.is_empty() {
            return Ok(());
        }
        let n = self.columns().len();
        let circuits =
            (self == TableKind::ConductorPaths).then(|| ohl_line::electrical::circuits(stored));
        let value_of = |c: &PluginColumn, text: &str| -> Result<String, String> {
            let v = text.trim();
            if v.is_empty() || c.values.is_empty() {
                return Ok(v.to_owned());
            }
            c.values
                .iter()
                .find(|x| x.eq_ignore_ascii_case(v))
                .cloned()
                .ok_or_else(|| {
                    format!("{}: \"{v}\" is not one of {}", c.title, c.values.join(", "))
                })
        };
        // A circuit's values go to its sections.
        let ids_of = |key: &str, id: String| -> Vec<String> {
            match &circuits {
                Some(cs) => cs
                    .iter()
                    .find(|c| circuit_key(c) == key)
                    .map_or_else(Vec::new, |c| c.sections.clone()),
                None => vec![id],
            }
        };
        let mut sets: Vec<(Vec<String>, &PluginColumn, String)> = Vec::new();
        for (key, edits) in page
            .edits
            .iter()
            .filter(|(k, _)| !page.deleted.contains(*k))
        {
            // Renamed: its new id.
            let id = edits
                .get(&0)
                .map_or_else(|| key.clone(), |t| t.trim().to_owned());
            for (&c, text) in edits.range(n..) {
                if let Some(col) = columns.get(c - n) {
                    sets.push((ids_of(key, id.clone()), col, value_of(col, text)?));
                }
            }
        }
        for cells in &page.added {
            let id = cells
                .first()
                .map_or_else(String::new, |t| t.trim().to_owned());
            for (k, col) in columns.iter().enumerate() {
                let text = cells.get(n + k).map_or("", String::as_str);
                if !text.trim().is_empty() {
                    sets.push((vec![id.clone()], col, value_of(col, text)?));
                }
            }
        }
        for (ids, col, value) in sets {
            for id in ids {
                self.set_field(stored, out, &id, col, &value)?;
            }
        }
        Ok(())
    }

    /// Sets plugin value `col` of object `id` to `value` (empty: unset).
    pub(super) fn set_field(
        self,
        stored: &ohl_line::Line,
        out: &mut Changes,
        id: &str,
        col: &PluginColumn,
        value: &str,
    ) -> Result<(), String> {
        let kind = match self {
            TableKind::Structures => Kind::Structure,
            TableKind::Sections | TableKind::ConductorPaths => Kind::Section,
            TableKind::Jumpers => Kind::Jumper,
            TableKind::Alignments => Kind::Alignment,
            TableKind::Routes => Kind::Route,
            TableKind::Systems => Kind::Meta,
            _ => return Ok(()),
        };
        // The systems are a row of the line settings.
        let put_id = if kind == Kind::Meta { "systems" } else { id };
        let found = out
            .commands
            .iter_mut()
            .rev()
            .find_map(|(_, c)| put_in(c, kind, put_id));
        let json = |e: serde_json::Error| e.to_string();
        let mut own = None;
        let value_json = match found {
            Some(v) => v,
            None => {
                let missing = || format!("no {} {id}", kind.as_str());
                let v = match self {
                    TableKind::Structures => {
                        serde_json::to_value(stored.structure(id).ok_or_else(missing)?)
                    }
                    TableKind::Sections | TableKind::ConductorPaths => serde_json::to_value(
                        stored
                            .sections
                            .iter()
                            .find(|s| s.id == id)
                            .ok_or_else(missing)?,
                    ),
                    TableKind::Jumpers => serde_json::to_value(
                        stored
                            .jumpers
                            .iter()
                            .find(|j| j.id == id)
                            .ok_or_else(missing)?,
                    ),
                    TableKind::Alignments => serde_json::to_value(
                        stored
                            .alignments
                            .iter()
                            .find(|a| a.id == id)
                            .ok_or_else(missing)?,
                    ),
                    TableKind::Routes => serde_json::to_value(
                        stored
                            .routes
                            .iter()
                            .find(|r| r.id == id)
                            .ok_or_else(missing)?,
                    ),
                    _ => Ok(serde_json::json!({ "systems": stored.systems })),
                }
                .map_err(json)?;
                own.insert(v)
            }
        };
        let target = if kind == Kind::Meta {
            value_json["systems"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|s| s["id"] == id))
                .ok_or_else(|| format!("no system {id}"))?
        } else {
            value_json
        };
        patch_field(target, &col.key, value);
        if let Some(value) = own {
            out.commands.push((
                format!("set {} of {} {id}", col.title, kind.as_str()),
                Command::Put {
                    kind,
                    id: put_id.to_owned(),
                    value,
                    ord: None,
                },
            ));
        }
        Ok(())
    }
}

/// The value of the put of object (`kind`, `id`) in `c` (a batch
/// searched from its end).
pub(super) fn put_in<'a>(
    c: &'a mut Command,
    kind: Kind,
    id: &str,
) -> Option<&'a mut serde_json::Value> {
    match c {
        Command::Put {
            kind: k,
            id: i,
            value,
            ..
        } if *k == kind && i == id => Some(value),
        Command::Batch { commands } => commands.iter_mut().rev().find_map(|c| put_in(c, kind, id)),
        _ => None,
    }
}

/// Sets `key` in an object's `fields` (empty `value`: removes it).
pub(super) fn patch_field(object: &mut serde_json::Value, key: &str, value: &str) {
    let Some(o) = object.as_object_mut() else {
        return;
    };
    let fields = o
        .entry("fields")
        .or_insert_with(|| serde_json::Value::Object(Default::default()));
    if let Some(f) = fields.as_object_mut() {
        if value.is_empty() {
            f.remove(key);
        } else {
            f.insert(key.to_owned(), value.into());
        }
    }
    if o["fields"].as_object().is_some_and(|f| f.is_empty()) {
        o.remove("fields");
    }
}

/// "max temperature; glaze ice" → the cases' names, each among the
/// weather cases (a name typed that is not one: refused, saying which).
pub(super) fn display_case(model: &Model, names: &str) -> Result<Vec<String>, String> {
    names
        .split(';')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| {
            model
                .cases
                .iter()
                .find(|c| c.case.name == n)
                .map(|c| c.case.name.clone())
                .ok_or_else(|| format!("no weather case \"{n}\" (separate cases with ;)"))
        })
        .collect()
}

pub(super) fn structure_cells(
    form: &mut StructureForm,
    c: &Cells,
    model: &Model,
    name: &str,
) -> Result<(), String> {
    form.structure_type = opt(&c.get(1));
    form.extension = opt(&c.get(2));
    form.orientation_deg = opt_num(&c.get(3), &format!("{name} orientation"))?.unwrap_or(0.0);
    for k in 0..2 {
        form.position[k] = num(&c.get(4 + k), &format!("{name} position"))?;
    }
    form.position[2] = match opt_num(&c.get(6), &format!("{name} z"))? {
        Some(z) => z,
        None => model
            .ground_at(form.position[0], form.position[1])
            .ok_or_else(|| format!("{name}: give z (no ground there)"))?,
    };
    form.description = c
        .get(TableKind::Structures.column("description"))
        .trim()
        .to_owned();
    form.local = local_conditions(c, name)?;
    form.soil_resistivity_ohm_m = opt_num(
        &c.get(TableKind::Structures.column("soil ρ Ω·m")),
        &format!("{name} soil resistivity"),
    )?;
    if form.soil_resistivity_ohm_m.is_some_and(|r| r <= 0.0) {
        return Err(format!("{name}: a soil resistivity is more than 0 Ω·m"));
    }
    form.earthing_resistance_ohm = opt_num(
        &c.get(TableKind::Structures.column("earthing Ω")),
        &format!("{name} earthing resistance"),
    )?;
    if form.earthing_resistance_ohm.is_some_and(|r| r <= 0.0) {
        return Err(format!("{name}: an earthing resistance is more than 0 Ω"));
    }
    form.foundation = crate::stands_on::with_ids(
        &form.foundation,
        opt(&c.get(TableKind::Structures.column("foundation"))),
        opt(&c.get(TableKind::Structures.column("ground"))),
    );
    // Routes typed: its own, unless they are those of the alignments it
    // stands on (then left to them).
    let col = TableKind::Structures.column("routes");
    if c.changed(col) || c.typed.is_none() {
        let list = route_list(&c.get(col));
        if let Some(r) = list
            .iter()
            .find(|r| !model.line.routes.iter().any(|x| &x.id == *r))
        {
            return Err(format!(
                "{name}: no route {r} (make it in the Routes table)"
            ));
        }
        let mut found = model.line.routes_of(name);
        let mut sorted = list.clone();
        sorted.sort();
        found.sort();
        let own = model
            .line
            .structure(name)
            .is_some_and(|s| !s.routes.is_empty());
        form.routes = if sorted == found && !own {
            Vec::new()
        } else {
            list
        };
    }
    Ok(())
}

/// A structure row's local conditions (decided 2026-11-03): the wind
/// factors and the wire ice factor as typed, the structure ice in mm, the
/// snow on the ground in kN/m², its reference altitude in m, the wind
/// study's pressure in Pa (empty: not given); checked as the line file
/// checks them.
fn local_conditions(c: &Cells, name: &str) -> Result<ohl_line::local::LocalConditions, String> {
    let col = |n: &str| TableKind::Structures.column(n);
    let get = |n: &str| opt_num(&c.get(col(n)), &format!("{name} {n}"));
    let local = ohl_line::local::LocalConditions {
        wind_static: get("wind static")?,
        wind_clearance: get("wind clearance")?,
        wire_ice: get("wire ice")?,
        structure_ice: get("structure ice mm")?.map(|mm| mm / 1000.0),
        snow_ground: get("snow s_k kN/m²")?.map(|k| k * 1000.0),
        snow_altitude: get("snow h0 m")?,
        wind_study: get("wind study Pa")?,
    };
    local.check().map_err(|e| format!("{name}: {e}"))?;
    Ok(local)
}

pub(super) fn section_cells(
    form: &mut SectionForm,
    c: &Cells,
    model: &Model,
    case: usize,
    name: &str,
    targets: &mut Vec<TargetTyped>,
) -> Result<(), String> {
    let is_new = c.typed.is_none();
    form.cable = c.get(1).trim().to_owned();
    let calc = c.get(TableKind::Sections.column("calculation"));
    form.calculation = if calc.trim().is_empty() {
        Default::default()
    } else {
        ohl_line::condition::Calculation::parse(&calc).ok_or_else(|| {
            format!("{name} calculation: \"{calc}\" — e.g. Initial FE, Creep RS, Max Sag FE")
        })?
    };
    if model.library.get(&form.cable).is_none() {
        return Err(format!(
            "{name}: wire type \"{}\" is not in the wire library",
            form.cable
        ));
    }
    form.circuit = c.get(2);
    form.phase_label = c.get(3);
    // The display settings (decided 2026-12-06: saved with the line).
    if is_new || c.changed(TableKind::Sections.column("display cases")) {
        form.display_cases =
            display_case(model, &c.get(TableKind::Sections.column("display cases")))?;
    }
    if is_new || c.changed(TableKind::Sections.column("display °C")) {
        form.display_temperature_c = opt_num(
            &c.get(TableKind::Sections.column("display °C")),
            &format!("{name} display °C"),
        )?;
    }
    form.description = c
        .get(TableKind::Sections.column("description"))
        .trim()
        .to_owned();
    let color = c
        .get(TableKind::Sections.column("colour"))
        .trim()
        .to_lowercase();
    form.color = if color.is_empty() {
        None
    } else {
        let hex = color.trim_start_matches('#');
        if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
            return Err(format!(
                "{name} colour: \"{color}\" — write #rrggbb, e.g. #e4572e"
            ));
        }
        Some(format!("#{hex}"))
    };
    form.system = opt(&c.get(4));
    form.bundle = c
        .get(5)
        .trim()
        .parse()
        .map_err(|_| format!("{name} bundle: \"{}\" is not a number", c.get(5)))?;
    if let Some(s) = opt_num(&c.get(6), &format!("{name} spacing"))? {
        form.spacing = s;
    }
    let col = |n: &str| TableKind::Sections.column(n);
    form.rotation = opt_num(
        &c.get(col("bundle angle °")),
        &format!("{name} bundle angle"),
    )?
    .unwrap_or(0.0);
    let clipped = match c.get(col("status")).trim().to_lowercase().as_str() {
        "in the blocks" | "blocks" | "unclipped" | "rolling" => false,
        "clipped in" | "clipped" => true,
        other => {
            return Err(format!(
                "{name} status: \"{other}\" — write in the blocks or clipped in"
            ));
        }
    };
    if form.stringing.clipped() && (!clipped || c.changed(col("condition"))) {
        form.stringing = form.unclipped(model, case);
    }
    // The points first: a sag in a span needs the spans.
    if is_new || c.changed(col("points")) {
        let points: Vec<SectionPoint> = c
            .get(col("points"))
            .split([',', '➡'])
            .filter(|t| !t.trim().is_empty())
            .map(parse_point)
            .collect::<Result<_, _>>()?;
        if points.len() < 2 {
            return Err(format!("{name}: two points or more"));
        }
        form.set_points(model, case, points);
    }
    // Local winds (roadmap O15), on the spans as they are.
    if is_new || c.changed(col("local winds")) {
        if !is_new && c.changed(col("points")) {
            return Err(format!(
                "{name}: change the points and the local winds one after the other"
            ));
        }
        let spans = form.points.len().saturating_sub(1);
        form.wind_factors = ohl_line::parse_wind_factors(&c.get(col("local winds")), spans)
            .map_err(|e| format!("{name} local winds: {e}"))?;
    }
    // Local ice (decided 2026-11-03), the same way.
    if is_new || c.changed(col("local ice")) {
        if !is_new && c.changed(col("points")) {
            return Err(format!(
                "{name}: change the points and the local ice one after the other"
            ));
        }
        let spans = form.points.len().saturating_sub(1);
        form.ice_factors = ohl_line::parse_ice_factors(&c.get(col("local ice")), spans)
            .map_err(|e| format!("{name} local ice: {e}"))?;
    }
    let temperature = num(&c.get(col("temp °C")), &format!("{name} temperature"))?;
    if !form.stringing.clipped() {
        let condition = c.get(col("condition")).trim().to_lowercase();
        if c.changed(col("condition")) && !c.changed(col("value")) && !is_new {
            return Err(format!(
                "{name}: give the value (kN or m) for the new condition"
            ));
        }
        // The value with its unit in the cell (help review 2026-12-06,
        // question 19): "32.5 kN", "1450 m"; none: the condition's.
        let text = c.get(col("value"));
        let (number, unit) = match text.trim().strip_suffix("kN") {
            Some(n) => (n.to_owned(), Some("kN")),
            None => match text.trim().strip_suffix('m') {
                Some(n) => (n.to_owned(), Some("m")),
                None => (text.to_string(), None),
            },
        };
        let value = num(&number, &format!("{name} value"))?;
        // The condition the value holds in: "…, after creep" / "…, after
        // load" (none: initial).
        let (condition, held) = [ohl_line::StrungAt::Creep, ohl_line::StrungAt::Load]
            .into_iter()
            .find_map(|h| {
                let rest = condition.strip_suffix(h.label())?;
                Some((rest.trim_end_matches([',', ' ']).to_owned(), h))
            })
            .unwrap_or((condition, ohl_line::StrungAt::Initial));
        let wanted = if condition == "tension" { "kN" } else { "m" };
        if unit.is_some_and(|u| u != wanted) {
            return Err(format!(
                "{name} value: \"{}\" — a {} is given in {wanted}",
                text.trim(),
                if condition == "tension" {
                    "tension"
                } else {
                    "catenary constant or sag"
                }
            ));
        }
        form.stringing = if condition == "tension" {
            Stringing::Tension {
                condition: held,
                horizontal_tension: value * 1000.0,
                temperature,
            }
        } else if condition == "catenary constant" {
            Stringing::CatenaryConstant {
                condition: held,
                constant: value,
                temperature,
            }
        } else if let Some(rest) = condition.strip_prefix("sag") {
            let rest = rest.trim_start_matches([',', ' ']);
            let span = if rest.is_empty() || rest.starts_with("ruling") {
                None
            } else {
                let k: usize = rest
                    .trim_start_matches("span")
                    .trim()
                    .parse()
                    .map_err(|_| format!("{name} condition: \"{condition}\""))?;
                Some(k.max(1) - 1)
            };
            Stringing::Sag {
                condition: held,
                sag: value,
                temperature,
                span,
            }
        } else {
            return Err(format!(
                "{name} condition: \"{condition}\" — write tension, catenary constant, \
                 sag, ruling span or sag, span N (then \", after creep\" or \", after load\" \
                 for a value that holds in that condition)"
            ));
        };
    } else if let Stringing::UnstressedLengths { temperature: t, .. } = &mut form.stringing {
        *t = temperature;
    }
    if clipped && !form.stringing.clipped() {
        form.clip_in(model)?;
    }
    for (col, measure) in [
        (col("H kN"), Measure::Tension),
        (col("max sag m"), Measure::Sag),
    ] {
        if c.changed(col) {
            let target = num(&c.get(col), &format!("{name} {}", SECTIONS[col].0))?;
            let shown = model.section_case(&form.id, case);
            let weather = model.weather_of(shown, &form.id).ok_or("no weather case")?;
            reach_target(form, model, &weather, measure, target, name)?;
            targets.push(TargetTyped {
                section: form.id.clone(),
                sag: matches!(measure, Measure::Sag),
                target,
                case: shown,
            });
        }
    }
    Ok(())
}

/// What a target is.
#[derive(Clone, Copy)]
pub(super) enum Measure {
    /// Horizontal tension of the first span, kN.
    Tension,
    /// Largest sag, m.
    Sag,
}

/// Sets the section's condition (tension or sag) so that `measure` is
/// `target` in `weather`: bracketed bisection on the condition's value
/// (each step one solve of the section); exit clause 60 steps.
pub(super) fn reach_target(
    form: &mut SectionForm,
    model: &Model,
    weather: &ohl_weather::WeatherCase,
    measure: Measure,
    target: f64,
    name: &str,
) -> Result<(), String> {
    if form.stringing.clipped() {
        return Err(format!(
            "{name} is clipped in: a target tension or sag needs it in the blocks"
        ));
    }
    if target.is_nan() || target <= 0.0 {
        return Err(format!("{name}: the target must be above 0"));
    }
    // A tension and a catenary constant rise together.
    let by_tension = !matches!(form.stringing, Stringing::Sag { .. });
    let start = match &form.stringing {
        Stringing::Tension {
            horizontal_tension, ..
        } => *horizontal_tension,
        Stringing::CatenaryConstant { constant, .. } => *constant,
        Stringing::Sag { sag, .. } => *sag,
        Stringing::UnstressedLengths { .. } => unreachable!("checked"),
    };
    let set = |form: &mut SectionForm, v: f64| match &mut form.stringing {
        Stringing::Tension {
            horizontal_tension, ..
        } => *horizontal_tension = v,
        Stringing::CatenaryConstant { constant, .. } => *constant = v,
        Stringing::Sag { sag, .. } => *sag = v,
        Stringing::UnstressedLengths { .. } => {}
    };
    // Result for a condition value; increasing in it when `rising`.
    // With its loads (marker balls…), as it will be solved.
    let old = model.line.sections.iter().find(|s| s.id == form.id);
    let own = old.and_then(|s| model.line.for_section_alone(s));
    let line = own.as_deref().unwrap_or(&model.line);
    let strung = ohl_loads::implausible::Strung::of(line);
    // One that is no solution because it lost some of its wire
    // ([`ohl_loads::implausible`]) is slacker than any that is: endlessly.
    let mut eval = |v: f64| -> Result<f64, String> {
        set(form, v);
        let mut section = form.section(old)?;
        crate::editors::read_routes_wire(line, &mut section);
        let shape = ohl_line::solve::solve_one(line, &section, &model.library, weather)
            .map_err(|e| e.to_string())?;
        let lost = (model.library.get(&section.cable))
            .and_then(|cable| strung.alone(&section, cable, weather, &shape));
        Ok(match (measure, lost) {
            (Measure::Tension, Some(_)) => f64::NEG_INFINITY,
            (Measure::Sag, Some(_)) => f64::INFINITY,
            (Measure::Tension, None) => {
                shape.spans.first().map_or(0.0, |s| s.horizontal_tension) / 1000.0
            }
            (Measure::Sag, None) => shape.spans.iter().map(|s| s.sag).fold(0.0, f64::max),
        })
    };
    // Tension condition: tension rises, sag falls with it; sag condition:
    // the other way round.
    let rising = matches!(measure, Measure::Tension) == by_tension;
    let (mut lo, mut hi) = (start / 1.5, start * 1.5);
    let below = |r: f64| if rising { r < target } else { r > target };
    let mut steps = 0;
    let mut at_lo = eval(lo)?;
    while !below(at_lo) {
        steps += 1;
        lo /= 2.0;
        if steps > 30 {
            return Err(format!("{name}: no condition gives {target}"));
        }
        at_lo = eval(lo)?;
    }
    let mut at_hi = eval(hi)?;
    while below(at_hi) {
        steps += 1;
        hi *= 2.0;
        if steps > 30 {
            return Err(format!("{name}: no condition gives {target}"));
        }
        at_hi = eval(hi)?;
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        let at_mid = eval(mid)?;
        if below(at_mid) {
            (lo, at_lo) = (mid, at_mid);
        } else {
            (hi, at_hi) = (mid, at_mid);
        }
        if hi - lo < 1e-6 * hi {
            break;
        }
    }
    // The target is slacker than the slackest with a solution.
    let ends = [at_lo, at_hi];
    if let (true, Some(slackest)) = (
        ends.iter().any(|r| r.is_infinite()),
        ends.iter().find(|r| r.is_finite()),
    ) {
        return Err(format!(
            "{name}: {target} is not reached: so slack a wire is not solved rolling over its \
             suspension clamps, the slackest here has {slackest:.2}. Calculation options › \
             Sections in the blocks › Simplified (equal H) solves slacker ones"
        ));
    }
    let v = 0.5 * (lo + hi);
    // Rounded: 1 N, 1 mm.
    set(
        form,
        if by_tension {
            v.round()
        } else {
            (v * 1000.0).round() / 1000.0
        },
    );
    Ok(())
}

/// The cells of a string's row typed (`x`: the cells read) stand in `kept`
/// over what an entry gives or gave it; `own`: what its own ratings were
/// said to be.
fn take_typed(
    kept: &mut ohl_line::InsulatorString,
    x: &ohl_line::InsulatorString,
    c: &Cells,
    own: Option<ohl_structures::RatingKind>,
) {
    let typed = |name: &str| c.changed(TableKind::Strings.column(name));
    if typed("weight N") {
        kept.weight = x.weight;
    }
    if typed("wind area m²") {
        kept.wind_area = x.wind_area;
    }
    if typed("clamp") {
        kept.strain = x.strain;
    }
    if typed("compression N") {
        kept.compression = x.compression;
    }
    if typed("max load N") {
        kept.max_load = x.max_load;
    }
    if typed("max swing °") {
        kept.max_swing_deg = x.max_swing_deg;
    }
    if typed("max across °") {
        kept.max_swing_across_deg = x.max_swing_across_deg;
    }
    if typed("max along °") {
        kept.max_swing_along_deg = x.max_swing_along_deg;
    }
    if typed("ratings") {
        kept.ratings = x.ratings;
    } else if typed("max load N") && x.max_load.is_some()
        || typed("compression N") && x.compression.is_some()
    {
        // A rating typed says itself what it is, or it is not stated: never
        // taken for a design value because its entry's are.
        kept.ratings = ohl_structures::RatingKind::combined(own, true, kept.ratings, true);
    }
}

/// String `x` (its cells read) of `structure` takes another library entry
/// than it had `before`, or its first: weight, wind area, stiffness, length
/// and clamp are that entry's ([`super::kept_values::replace`]), but for the
/// cells typed. As in the strings window
/// (`StringForm::take_from_library`). A label not in the library gives
/// nothing: the string stays as it is.
fn another_entry(
    model: &Model,
    structure: &str,
    x: &mut ohl_line::InsulatorString,
    before: &ohl_line::InsulatorString,
    c: &Cells,
) {
    let entry = |id: &Option<String>| {
        let (_, library) = model.types.as_ref()?;
        library.get(id.as_deref()?)
    };
    let Some(new) = entry(&x.insulator) else {
        return;
    };
    let read = x.clone();
    // Not placed yet (a type's string just made the structure's own): in the
    // direction it has in the line.
    if x.length <= 0.0
        && let Some(was) = model
            .line
            .structure(structure)
            .and_then(|s| s.string(&before.label))
    {
        (x.angle_deg, x.direction_deg) = (was.angle_deg, was.direction_deg);
    }
    super::kept_values::replace(x, entry(&before.insulator), new);
    let own = x.ratings;
    take_typed(x, &read, c, own);
}

/// The library label of string `x` (its cells read) of `structure` emptied:
/// all its entry gave it `before` is its own from now on, but for the cells
/// typed ([`super::kept_values`]). Still with its entry's length, weight,
/// wind area and stiffness, it has its entry again: the program would give
/// it that entry for them, and its shapes would count twice.
///
/// # Errors
///
/// The entry gave what a string cannot have as its own.
fn library_cell_emptied(
    model: &Model,
    structure: &str,
    x: &mut ohl_line::InsulatorString,
    before: ohl_line::InsulatorString,
    c: &Cells,
) -> Result<(), String> {
    let id = before.insulator.as_deref().unwrap_or_default();
    let Some(a) = model.types.as_ref().and_then(|(_, l)| l.get(id)) else {
        // Not in the library: it gave nothing.
        return Ok(());
    };
    let s = model.line.structure(structure);
    let was = s
        .and_then(|s| s.string(&before.label))
        .ok_or_else(|| format!("{structure} {}: not in the line as shown", before.label))?;
    let mut kept = before.clone();
    super::kept_values::keep(&mut kept, was, a)?;
    kept.description.clone_from(&x.description);
    kept.label.clone_from(&x.label);
    kept.top.clone_from(&x.top);
    kept.wire.clone_from(&x.wire);
    take_typed(&mut kept, x, c, before.ratings);
    // Its length: as it was (another top keeps it), or to the wire point
    // typed.
    let to = |p: [f64; 3], q: [f64; 3]| (0..3).map(|k| (q[k] - p[k]).powi(2)).sum::<f64>().sqrt();
    let now = s.and_then(|s| {
        let (top, wire) = (s.node(&kept.top)?, s.wire(&kept.wire)?);
        Some(to(top.position(), wire.position))
    });
    let length = s.and_then(|s| s.string_length(was));
    let entry = crate::editors::LibraryString::of(a);
    let found = a.kind != ohl_structures::AssemblyKind::VString
        && [length, now].into_iter().flatten().any(|l| {
            entry.is_found_by(kept.strain, l, kept.weight, kept.wind_area, kept.stiffness)
        });
    if found {
        x.insulator = before.insulator;
    } else {
        *x = kept;
    }
    Ok(())
}

pub(super) fn string_cells(
    x: &mut ohl_line::InsulatorString,
    c: &Cells,
    name: &str,
) -> Result<(), String> {
    x.description = c
        .get(TableKind::Strings.column("description"))
        .trim()
        .to_owned();
    x.label = c.get(1).trim().to_owned();
    x.top = c.get(2).trim().to_owned();
    x.wire = c.get(3).trim().to_owned();
    if x.top.is_empty() || x.wire.is_empty() {
        return Err(format!(
            "{name}: give its top (from) and its wire point (to)"
        ));
    }
    x.weight = opt_num(&c.get(6), &format!("{name} weight"))?.unwrap_or(0.0);
    x.insulator = opt(&c.get(7));
    x.compression = opt_num(&c.get(8), &format!("{name} compression"))?;
    x.strain = match c.get(9).trim().to_lowercase().as_str() {
        "strain" | "yes" | "true" | "1" => true,
        "suspension" | "no" | "false" | "0" | "" => false,
        other => {
            return Err(format!(
                "{name} clamp: \"{other}\" is not suspension or strain"
            ));
        }
    };
    x.wind_area = opt_num(&c.get(10), &format!("{name} wind area"))?.unwrap_or(0.0);
    if x.wind_area.is_nan() || x.wind_area < 0.0 {
        return Err(format!("{name} wind area: must be ≥ 0"));
    }
    // Its limits (checked by Checks › String checks); a dimmed one (its insulator's)
    // reads empty: not its own.
    let limit = |col: &str| {
        opt_num(
            &c.get(TableKind::Strings.column(col)),
            &format!("{name} {col}"),
        )
    };
    x.set_limits(ohl_line::StringLimits {
        max_load: limit("max load N")?,
        max_swing_deg: limit("max swing °")?,
        max_swing_across_deg: limit("max across °")?,
        max_swing_along_deg: limit("max along °")?,
    });
    x.limits().check().map_err(|e| format!("{name}: {e}"))?;
    // What its ratings are (decided 2026-12-09); a dimmed one (taken with
    // its assembly's) reads empty: not its own.
    x.ratings = match c.get(TableKind::Strings.column("ratings")).trim() {
        "" => None,
        t => Some(
            ohl_structures::RatingKind::parse(&t.replace(' ', "_")).ok_or_else(|| {
                format!("{name} ratings: \"{t}\" is not failing load or design value")
            })?,
        ),
    };
    Ok(())
}

/// The cells of a string that are a post's, as typed in the row (`c`): its
/// clamp's exit angle and direction in plan, its deflection. An untouched one
/// stays as it is, to the bit.
///
/// # Errors
///
/// A value on a string that is no post, half a deflection, or no number.
fn post_cells(
    model: &Model,
    x: &mut ohl_line::InsulatorString,
    c: &Cells,
    name: &str,
) -> Result<(), String> {
    let col = |name: &str| TableKind::Strings.column(name);
    let (angle, direction) = (col("exit angle °"), col("exit direction °"));
    let bent = [col("deflection mm"), col("deflection load N")];
    let typed = |k: usize| match c.typed {
        Some(_) => c.changed(k),
        None => !c.get(k).trim().is_empty(),
    };
    if ![angle, direction].into_iter().chain(bent).any(typed) {
        return Ok(());
    }
    if typed(angle) {
        x.exit_angle_deg = opt_num(&c.get(angle), &format!("{name} exit angle"))?;
    }
    if typed(direction) {
        x.exit_direction_deg = opt_num(&c.get(direction), &format!("{name} exit direction"))?
            .map(|d| d.rem_euclid(360.0));
    }
    if bent.into_iter().any(typed) {
        x.deflection = super::library_tables::deflection_of(&bent.map(|k| c.get(k)), name)?;
    }
    if x.exit_angle_deg.is_none() && x.exit_direction_deg.is_none() && x.deflection.is_none() {
        return Ok(());
    }
    let by_entry = || {
        let (_, library) = model.types.as_ref()?;
        let entry = library.get(x.insulator.as_deref()?)?;
        (entry.kind == ohl_structures::AssemblyKind::Post).then_some(())
    };
    if !x.post && by_entry().is_none() {
        return Err(format!(
            "{name}: an exit angle, an exit direction and a deflection are for a post insulator: \
             give it a post's library label, or tick post insulator in its window"
        ));
    }
    // (It says so itself where it has a value a post alone has.)
    (x.post, x.strain) = (true, false);
    Ok(())
}

/// A jumper's support clamps, in order: "T3 JW at 0.50 (0.10 m); …".
pub(super) fn clamps_text(j: &ohl_line::Jumper) -> String {
    j.supports()
        .iter()
        .map(|c| {
            format!(
                "{} {} at {} ({} m)",
                c.structure_id(j),
                c.wire,
                f(c.at, 3),
                f(c.clamp_length, 3)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub(super) fn jumper_cells(
    j: &mut ohl_line::Jumper,
    c: &Cells,
    model: &Model,
    name: &str,
) -> Result<(), String> {
    j.description = c
        .get(TableKind::Jumpers.column("description"))
        .trim()
        .to_owned();
    j.from = parse_end(&c.get(1), &model.line).map_err(|e| format!("{name} from: {e}"))?;
    j.to = parse_end(&c.get(2), &model.line).map_err(|e| format!("{name} to: {e}"))?;
    j.cable = match opt(&c.get(3)) {
        Some(cable) => cable,
        None => model
            .line
            .jumper_section(j)
            .map(|s| s.cable.clone())
            .ok_or_else(|| format!("{name}: give its wire type"))?,
    };
    j.length = opt_num(&c.get(4), &format!("{name} length"))?;
    j.sag = opt_num(&c.get(5), &format!("{name} sag"))?;
    // A length or sag typed in replaces a riser's tension.
    if j.length.is_some() || j.sag.is_some() {
        j.tension = None;
    }
    j.temperature = opt_num(&c.get(6), &format!("{name} temperature"))?
        .unwrap_or(ohl_line::DEFAULT_STRINGING_TEMPERATURE);
    j.bundle = opt_num(&c.get(7), &format!("{name} bundle"))?.map(|v| v as u32);
    j.bundle_spacing = opt_num(&c.get(8), &format!("{name} spacing"))?;
    j.bending_stiffness = opt_num(&c.get(9), &format!("{name} EI"))?;
    j.stiffness_factor = opt_num(&c.get(10), &format!("{name} EI factor"))?;
    j.angle_from_deg = opt_num(&c.get(11), &format!("{name} angle from"))?;
    j.angle_to_deg = opt_num(&c.get(12), &format!("{name} angle to"))?;
    j.rigid = match c.get(13).trim() {
        "" | "no" => false,
        "yes" => true,
        v => return Err(format!("{name} rigid: yes or no, not \"{v}\"")),
    };
    Ok(())
}

/// A colour typed in a cell: `#rrggbb` (lower case), or none when empty.
pub(super) fn parse_color(text: &str, name: &str) -> Result<Option<String>, String> {
    let color = text.trim().to_lowercase();
    if color.is_empty() {
        return Ok(None);
    }
    let hex = color.trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(format!(
            "{name} colour: \"{color}\" — write #rrggbb, e.g. #4c9be8"
        ));
    }
    Ok(Some(format!("#{hex}")))
}

pub(super) fn system_cells(
    s: &mut ohl_line::electrical::System,
    c: &Cells,
    name: &str,
) -> Result<(), String> {
    s.description = c
        .get(TableKind::Systems.column("description"))
        .trim()
        .to_owned();
    s.name = c.get(1);
    s.owner = c.get(TableKind::Systems.column("owner")).trim().to_owned();
    s.number = c.get(TableKind::Systems.column("number")).trim().to_owned();
    s.kind = match c.get(2).trim().to_uppercase().as_str() {
        "AC" => ohl_line::electrical::SystemKind::Ac,
        "DC" => ohl_line::electrical::SystemKind::Dc,
        other => return Err(format!("{name} kind: \"{other}\" is not AC or DC")),
    };
    let column = |title| TableKind::Systems.column(title);
    s.voltage_kv = num(&c.get(column("kV")), &format!("{name} voltage"))?;
    // The highest operating voltage: the user's value, at least the
    // nominal (decided 2026-11-11).
    s.highest_voltage_kv = opt_num(
        &c.get(column("max kV")),
        &format!("{name} highest operating voltage"),
    )?;
    if let Some(u) = s.highest_voltage_kv.filter(|u| *u < s.voltage_kv) {
        return Err(format!(
            "{name} highest operating voltage: {u} kV — at least the nominal {} kV (empty: not given)",
            s.voltage_kv
        ));
    }
    // The insulation level: empty (the default shown) is not given, high.
    s.insulation_level = match c.get(column("insulation")).trim().to_lowercase().as_str() {
        "" => None,
        level => Some(
            ohl_line::electrical::InsulationLevel::parse(level).ok_or_else(|| {
                format!("{name} insulation: \"{level}\" is not high or low (empty: high)")
            })?,
        ),
    };
    s.frequency_hz = opt_num(&c.get(column("Hz")), &format!("{name} frequency"))?;
    s.current_a = opt_num(
        &c.get(TableKind::Systems.column("A")),
        &format!("{name} operating current"),
    )?;
    if let Some(i) = s.current_a.filter(|i| *i < 0.0) {
        return Err(format!("{name} operating current: {i} A — a current ≥ 0 A"));
    }
    let labels: Vec<String> = c
        .get(column("phases"))
        .split([' ', ','])
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    // A default shown reads empty: the colour by its place.
    s.color = parse_color(&c.get(column("colour")), name)?;
    let old = std::mem::take(&mut s.phases);
    s.phases = labels
        .into_iter()
        .enumerate()
        .map(|(k, label)| {
            let mut p = old.get(k).cloned().unwrap_or_else(|| {
                serde_json::from_value(serde_json::json!({ "label": "" })).expect("a phase")
            });
            p.label = label;
            p
        })
        .collect();
    // Line codes, one per phase in order (fewer: the rest by place; a
    // default shown reads empty).
    let codes: Vec<String> = c
        .get(column("line codes"))
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if codes.len() > s.phases.len() {
        return Err(format!(
            "{name} line codes: {} for {} phases",
            codes.len(),
            s.phases.len()
        ));
    }
    for (k, p) in s.phases.iter_mut().enumerate() {
        p.code = match codes.get(k) {
            None => None,
            Some(code) if ohl_line::electrical::is_line_code(code) => Some(code.clone()),
            Some(code) => {
                return Err(format!(
                    "{name} line code \"{code}\": dots and dashes, e.g. - .- .--"
                ));
            }
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rename(kind: Kind, id: &str, to: &str) -> (String, Command) {
        let c = Command::Rename {
            kind,
            id: id.into(),
            new_id: to.into(),
        };
        (format!("{id}: {to}"), c)
    }

    /// Two rows given one id, one of them in a ring: said, whatever the order
    /// of the rows and whatever asked before; a ring and a row led into the
    /// place it frees: done.
    #[test]
    fn two_rows_given_one_id_end_with_words() {
        for kind in [Kind::Structure, Kind::Surface, Kind::AlignmentPoint] {
            // 1 to 2 leads into the ring 2, 3 and never back to 1.
            let pairs = [("1", "2"), ("2", "3"), ("3", "2 ")];
            for turn in 0..3 {
                let mut of: Vec<_> = pairs.iter().map(|(a, b)| rename(kind, a, b)).collect();
                of.rotate_left(turn);
                let e = renames_in_order(of).unwrap_err();
                assert!(e.contains("are both given the id 2: each needs"), "{e}");
            }
        }
        // (Of two kinds they are two ids.)
        let of = vec![
            rename(Kind::Structure, "2", "3"),
            rename(Kind::Structure, "3", "2"),
            rename(Kind::Section, "1", "2"),
        ];
        assert_eq!(renames_in_order(of).unwrap().len(), 2);
        let of = vec![
            rename(Kind::Structure, "6", "5"),
            rename(Kind::Structure, "5", "4"),
        ];
        let order: Vec<String> = (renames_in_order(of).unwrap().into_iter())
            .map(|(what, _)| what)
            .collect();
        assert_eq!(order, ["5: 4", "6: 5"]);
    }
}
