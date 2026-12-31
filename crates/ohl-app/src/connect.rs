// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! File › **Connect to…** (2026-12-26): one window for whatever an
//! invitation leads to — a project someone shares, which opens whole, or a
//! network, of which a working set is picked.
//!
//! The invitations of both look the same, so the server in it is asked
//! ([`ohl_server::sign_in::options`]), before joining and without the user
//! name or the access code. The window says what it is and what comes next:
//! a project is copied and opened ([`crate::remote::start_join`]); a
//! network may offer the organisation's sign-in ([`crate::sign_in`]), then
//! its working sets are picked ([`crate::network_window`]).
//!
//! - **Nothing is guessed**: a server of before does not say what it is, so
//!   the user chooses, in the same words.
//! - **An answer counts for its own server only** (the address and the
//!   certificate): another invitation typed meanwhile is asked anew, and
//!   what was chosen or signed in for the one before is forgotten.
//! - **Closed, it connects to nothing**: a join under way ends with the
//!   window ([`Joining`]), also when it was done in that very moment.
//! - **Only the server of the invitation given is asked**, once it stands
//!   for a moment ([`STILL`]: not at every key of an address corrected by
//!   hand); nothing is asked when the application starts.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_server::Invitation;
use ohl_server::client::Progress;
use ohl_server::sign_in::{ServerKind, SignInOptions, today};

use crate::network_window::JoinNetworkWindow;
use crate::remote::{JoinEvent, Joining, Remote};
use crate::sign_in::{SignIn, explain, invitation_note};
use crate::tool_ui;

/// The manual's section of the window.
pub const GUIDE: (&str, &str) = ("user-guide/connect", "the-connect-to-window");

/// The window's title, and the button's and menu entry's words.
pub const TITLE: &str = "Connect to…";

/// What the button and the menu entry say when pointed at.
pub const TIP: &str = "With an invitation: a project someone shares, opened whole, or a network, \
                       of which you pick what to work on. OHL-Design finds out which it is";

/// How long an invitation stands unchanged before its server is asked.
const STILL: Duration = Duration::from_millis(400);

/// A server: its address and its certificate (an answer counts for the
/// server that gave it).
type Server = (String, [u8; 32]);

/// What `kind` is and what comes next, in words.
pub fn words(kind: ServerKind) -> (&'static str, &'static str) {
    match kind {
        ServerKind::Network => (
            "A network: you pick what to work on",
            "Once connected you pick routes, a part of a route or an area. The rest around it is \
             shown, not edited.",
        ),
        _ => (
            "A project someone shares: it opens whole",
            "It is copied to this computer, then kept up to date with everyone's edits. A user \
             the project does not know gets the role its host chose for newcomers.",
        ),
    }
}

/// Why a server could not be asked, in words (its own words after them).
fn not_asked(error: &str) -> String {
    let why = if error.contains("certificate fingerprint") {
        "Another server answers at this address than the one the invitation was made for: ask \
         the person who invited you for a new invitation."
    } else if error.contains("no answer in") || error.contains("timed out") {
        "The server does not answer: it may be stopped, or its address may not be reached from \
         here (another network, a firewall)."
    } else if error.starts_with("refused: ") {
        "The server and this program do not understand each other."
    } else {
        "The server could not be asked."
    };
    format!("{why} Nothing was joined.\n\n{error}")
}

/// The window's state.
#[derive(Default)]
pub struct ConnectWindow {
    /// The invitation, as given.
    pub invitation: String,
    /// User name.
    pub user: String,
    /// Why the last attempt failed (explained).
    pub error: Option<String>,
    /// The invitation as it stands, and since when.
    still: Option<(String, Instant)>,
    /// The server the state below is of.
    server: Option<Server>,
    /// Its answer.
    options: Option<Result<SignInOptions, String>>,
    asking: Option<Receiver<Result<SignInOptions, String>>>,
    /// What the user said it is (a server that does not say).
    chosen: Option<ServerKind>,
    /// The organisation's sign-in (a network's).
    pub sign_in: SignIn,
    /// A project's join under way, and its bytes received.
    pub running: Option<Joining<JoinEvent>>,
    progress: Option<Progress>,
    /// The network joined, its working set picked.
    pub network: JoinNetworkWindow,
}

impl ConnectWindow {
    /// The window for `user`.
    pub fn new(user: String) -> Self {
        Self {
            user,
            ..Self::default()
        }
    }

    /// What the server is: as it says, or as the user chose.
    pub fn kind(&self) -> Option<ServerKind> {
        let said = self.options.as_ref()?.as_ref().ok()?.kind;
        said.filter(|k| *k != ServerKind::Other).or(self.chosen)
    }

    /// The server of the invitation answered `options` (tests and
    /// pictures without that server).
    #[cfg(test)]
    pub fn answered(&mut self, options: SignInOptions) {
        let i: Invitation = self.invitation.parse().unwrap();
        self.server = Some((i.address, i.fingerprint));
        self.options = Some(Ok(options));
    }

    /// The server of the invitation is being asked, its answer to come on
    /// `rx` (tests of an answer that comes late).
    #[cfg(test)]
    pub fn asked(&mut self, rx: Receiver<Result<SignInOptions, String>>) {
        let i: Invitation = self.invitation.parse().unwrap();
        self.server = Some((i.address, i.fingerprint));
        self.options = None;
        self.asking = Some(rx);
    }

    /// Whether the server answered without saying what it is.
    fn unsaid(&self) -> bool {
        matches!(&self.options, Some(Ok(o))
            if o.kind.is_none_or(|k| k == ServerKind::Other))
    }

    /// Asks the server of the invitation once it stands, takes its answer.
    fn ask(&mut self, ctx: &egui::Context) {
        if self
            .still
            .as_ref()
            .is_none_or(|(t, _)| *t != self.invitation)
        {
            self.still = Some((self.invitation.clone(), Instant::now()));
        }
        let given = self.invitation.parse::<Invitation>().ok();
        let server = given.as_ref().map(|i| (i.address.clone(), i.fingerprint));
        if server != self.server {
            // Another server: nothing of the one before counts.
            self.server = server;
            self.options = None;
            self.asking = None;
            self.chosen = None;
            self.error = None;
            self.sign_in.cancel();
            self.sign_in = SignIn::default();
        }
        if let Some(rx) = &self.asking {
            match rx.try_recv() {
                Ok(r) => {
                    self.options = Some(r);
                    self.asking = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.options = Some(Err("the question stopped without an answer".into()));
                    self.asking = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(inv) = given
            && self.options.is_none()
            && self.asking.is_none()
            && self
                .still
                .as_ref()
                .is_some_and(|(_, t)| t.elapsed() >= STILL)
        {
            let (tx, rx) = channel();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(ohl_server::sign_in::options(&inv));
                c.request_repaint();
            });
            self.asking = Some(rx);
        }
        if self.server.is_some() && self.options.is_none() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// The window; `Some` once a project or a working set is open (its
    /// file, the connection).
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        open: &mut bool,
        dir: &Path,
    ) -> Option<(PathBuf, Box<Remote>)> {
        let mut joined = None;
        if let Some(j) = &self.running {
            match crate::remote::join_events(&j.rx, &mut self.progress) {
                Some(Ok(j)) => joined = Some(j),
                Some(Err(e)) => self.error = Some(explain(&e)),
                None => {}
            }
            if joined.is_some() || self.error.is_some() {
                self.running = None;
            }
        }
        self.network.poll();
        if self.network.picking() {
            return self.network.ui(ctx, open, dir);
        }
        if let Some(e) = self.network.error.take() {
            self.error = Some(e);
        }
        self.ask(ctx);
        let mut pressed = None;
        crate::menu::window(TITLE)
            .open(open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .show(ctx, |ui| pressed = self.body(ui));
        match pressed {
            Some(tool_ui::Pressed::Cancel) => *open = false,
            Some(tool_ui::Pressed::Action) => self.connect(ctx, dir),
            None => {}
        }
        if !*open {
            self.sign_in.cancel();
        }
        if self.busy() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        joined
    }

    /// Whether a join is under way.
    fn busy(&self) -> bool {
        self.running.is_some() || self.network.connecting()
    }

    /// Joins what the server is.
    fn connect(&mut self, ctx: &egui::Context, dir: &Path) {
        let Ok(invitation) = self.invitation.parse::<Invitation>() else {
            return;
        };
        let user = self.user.trim().to_owned();
        self.error = None;
        match self.kind() {
            Some(ServerKind::Network) => {
                self.network
                    .connect(invitation, user, self.sign_in.signed().cloned(), ctx);
            }
            Some(_) => {
                self.progress = None;
                self.running = Some(crate::remote::start_join(
                    invitation,
                    user,
                    dir.to_owned(),
                    false,
                    ctx.clone(),
                ));
            }
            None => {}
        }
    }

    fn body(&mut self, ui: &mut egui::Ui) -> Option<tool_ui::Pressed> {
        tool_ui::intro(
            ui,
            "Paste the invitation you were given and type your user name: OHL-Design asks its \
             server what it leads to, a project someone shares or a network.",
            "Only the server in the invitation is asked, and before you press Connect it is told \
             neither your user name nor your code. A personal invitation is yours alone: a newer \
             one replaces the older ones, and it may end on a day it says. An organisation's \
             sign-in, where a network offers it, happens in your own browser: OHL-Design never \
             sees your password, and what the sign-in gives back is kept in memory only, until \
             OHL-Design closes.",
            GUIDE,
        );
        let busy = self.busy();
        ui.add_enabled_ui(!busy, |ui| {
            tool_ui::label(
                ui,
                "Invitation",
                "ohl://HOST:PORT/CODE/FINGERPRINT, from the person who shares the project or \
                 the network's administrator: the server's address, your access code and the \
                 server's certificate.",
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.invitation)
                    .desired_width(480.0)
                    .hint_text("ohl://host:port/code/fingerprint"),
            );
            if let Some((text, good)) = invitation_note(&self.invitation, today()) {
                let text = egui::RichText::new(text).small();
                if good {
                    ui.colored_label(ohl_ui::messages::ok_color(ui), text);
                } else {
                    crate::menu::error_label(ui, text);
                }
            }
            ui.horizontal(|ui| {
                tool_ui::label(
                    ui,
                    "User name",
                    "The user name your invitation, or your organisation's account, is for. \
                     With the general invitation of a project: a name the project does not \
                     know yet.",
                );
                ui.text_edit_singleline(&mut self.user);
            });
        });
        ui.add_space(4.0);
        tool_ui::heading(
            ui,
            "What it leads to",
            "The server of the invitation says whether it shares a project or serves a network; \
             what comes next differs.",
        );
        self.what_it_is(ui, busy);
        if self.kind() == Some(ServerKind::Network) {
            let offer = match &self.options {
                Some(Ok(o)) => o.oidc.clone(),
                _ => None,
            };
            self.sign_in.ui(ui, offer, busy);
        }
        if let Some(e) = &self.error {
            crate::menu::error_label(ui, e);
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                match self.progress {
                    Some(p) if self.running.is_some() => ui.label(format!(
                        "receiving the project: {:.1} of {:.1} MB",
                        p.received as f64 / 1e6,
                        p.total as f64 / 1e6
                    )),
                    _ => ui.label("connecting…"),
                }
            });
        }
        let why_not = if self.server.is_none() {
            Some("Give the invitation (ohl://…)")
        } else if self.user.trim().is_empty() {
            Some("Give your user name")
        } else if busy {
            Some("Connecting…")
        } else if self.options.is_none() {
            Some("The server is being asked what it is")
        } else if matches!(self.options, Some(Err(_))) {
            Some("The server could not be asked")
        } else if self.kind().is_none() {
            Some("Say what it is first")
        } else if self.sign_in.in_browser() {
            Some("Finish signing in in your browser first")
        } else {
            None
        };
        let pressed = tool_ui::buttons(
            ui,
            if self.sign_in.signed().is_some() {
                "Connect with your sign-in"
            } else {
                "Connect"
            },
            why_not.is_none(),
            why_not,
            tool_ui::Keys::Both,
        );
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            Some(tool_ui::Pressed::Cancel)
        } else if why_not.is_none() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            Some(tool_ui::Pressed::Action)
        } else {
            pressed
        }
    }

    /// What the server is, asked of it, or of the user when it does not say.
    fn what_it_is(&mut self, ui: &mut egui::Ui, busy: bool) {
        if self.server.is_none() {
            ui.label(
                egui::RichText::new("Give the invitation first: its server is asked.")
                    .small()
                    .weak(),
            );
            return;
        }
        match &self.options {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("asking the server what it is…");
                });
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, not_asked(e));
                if ui
                    .button("Ask again")
                    .on_hover_text("Asks the server of the invitation once more")
                    .clicked()
                {
                    self.options = None;
                }
                return;
            }
            Some(Ok(_)) => {}
        }
        if self.unsaid() {
            ui.label(
                "This server does not say what it is: its version is not this program's. The \
                 person who invited you knows. Choose:",
            );
            ui.add_enabled_ui(!busy, |ui| {
                for kind in [ServerKind::Project, ServerKind::Network] {
                    ui.radio_value(&mut self.chosen, Some(kind), words(kind).0);
                }
            });
        } else if let Some(kind) = self.kind() {
            ui.label(egui::RichText::new(words(kind).0).strong());
        }
        if let Some(kind) = self.kind() {
            ui.label(egui::RichText::new(words(kind).1).small().weak());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn why_a_server_could_not_be_asked_in_words() {
        for (said, starts) in [
            (
                "h:1: the cryptographic handshake failed: the server is not the one of the \
                 invitation (certificate fingerprint)",
                "Another server answers",
            ),
            ("h:1: no answer in 20 s", "The server does not answer"),
            ("refused: protocol 5", "The server and this program"),
            ("nowhere: no address", "The server could not be asked"),
        ] {
            let t = not_asked(said);
            assert!(t.starts_with(starts), "{t}");
            assert!(t.contains("Nothing was joined") && t.ends_with(said), "{t}");
        }
    }
}
