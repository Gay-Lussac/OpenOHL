// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure types' files as the drawn bodies were made from them
//! (code review 2026-12-20, M1): a body kept lean is made again from its
//! type's files when first drawn near ([`crate::model::drawn_bodies`]),
//! so a file changed on the disk meanwhile (saved by another program)
//! would give a body other than what was known of it (its reach, its
//! boxes for picking, the camera's bounds). Their times are taken before
//! the bodies are made and looked at again, on a thread of their own,
//! every few seconds while the window draws; when one changed the bodies
//! are made again from the files as they are, as after a library change
//! ([`crate::model::Model::model_files_changed`]).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

/// How often the files are looked at.
const EVERY: Duration = Duration::from_secs(3);

/// The files the types' bodies are made from and the time each was last
/// written (none: not there).
#[derive(Clone, Debug, Default)]
pub struct Stamps(Arc<[(PathBuf, Option<SystemTime>)]>);

impl Stamps {
    /// Each type's own file and its separate model (`.ohlfe`), with the
    /// times they have now.
    ///
    /// Expected cost: one look at each file (a few microseconds each).
    pub fn of(types: &ohl_structures::StructureLibrary) -> Self {
        let mut files: Vec<PathBuf> = Vec::new();
        for t in types.iter() {
            let Some(path) = types.path(&t.id) else {
                continue;
            };
            if let (Some(model), Some(dir)) = (&t.model, path.parent()) {
                files.extend(ohl_structures::file_beside(dir, model));
            }
            files.push(path.to_path_buf());
        }
        files.sort();
        files.dedup();
        Self(
            files
                .into_iter()
                .map(|f| (f.clone(), written(&f)))
                .collect(),
        )
    }

    /// The same files with the times they have now.
    pub fn now(&self) -> Self {
        Self(
            self.0
                .iter()
                .map(|(f, _)| (f.clone(), written(f)))
                .collect(),
        )
    }

    /// Whether one of the files was written, made or removed since.
    pub fn changed(&self) -> bool {
        self.0.iter().any(|(f, at)| written(f) != *at)
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn written(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Looking at the stamps of the bodies drawn: on a thread, at most one at
/// a time, every few seconds of the window drawing.
#[derive(Debug, Default)]
pub struct Watch {
    /// The look under way: the stamps looked at and its answer.
    looking: Option<(Stamps, Receiver<bool>)>,
    /// When the last look began.
    last: Option<Instant>,
}

impl Watch {
    /// Each frame: true once a file of `stamps` was found changed. The
    /// window is drawn again when one is found (nothing asked otherwise:
    /// the files are looked at only while the window draws).
    pub fn frame(&mut self, stamps: &Stamps, ctx: &eframe::egui::Context) -> bool {
        if let Some((of, rx)) = &self.looking {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Ok(changed) => {
                    let same = Arc::ptr_eq(&of.0, &stamps.0);
                    self.looking = None;
                    if changed && same {
                        return true;
                    }
                }
                Err(TryRecvError::Disconnected) => self.looking = None,
            }
        }
        if stamps.is_empty() || self.last.is_some_and(|t| t.elapsed() < EVERY) {
            return false;
        }
        self.last = Some(Instant::now());
        let (tx, rx) = std::sync::mpsc::channel();
        let of = stamps.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("model files".into())
            .spawn(move || {
                let changed = of.changed();
                if tx.send(changed).is_ok() && changed {
                    ctx.request_repaint();
                }
            });
        if spawned.is_ok() {
            self.looking = Some((stamps.clone(), rx));
        }
        false
    }
}
