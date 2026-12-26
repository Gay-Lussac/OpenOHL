// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Signing in to a network, a part of the **Connect to…** window
//! ([`crate::connect`]; 2026-11-20, ADR-0013 phase 13's sign-in options on
//! the desktop).
//!
//! - **What an invitation says of itself**: until when it is valid, or that
//!   it expired (a personal invitation says its last day itself); a
//!   reissued one is refused by the server, and [`explain`] says what that
//!   means.
//! - **Sign in with your organisation** when the network offers it: the
//!   authorization code flow with PKCE in the user's own browser, the
//!   answer taken on this computer's loopback ([`ohl_server::sign_in`]).
//!   OHL-Design never sees a password; the ID token is kept in memory only,
//!   for joining and joining again, and gone when OHL-Design closes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use eframe::egui;
use ohl_server::Invitation;
use ohl_server::sign_in::{Flow, OidcOffer, SIGN_IN_TIMEOUT, SignedIn, day_text, invitation_end};

use crate::tool_ui;

/// A sign-in in the browser under way.
struct Browser {
    cancel: Arc<AtomicBool>,
    done: Receiver<Result<SignedIn, String>>,
}

/// The organisation's sign-in of the network being joined.
#[derive(Default)]
pub struct SignIn {
    /// Why the last sign-in failed (explained).
    error: Option<String>,
    browser: Option<Browser>,
    /// Signed in with the organisation (in memory only).
    signed: Option<SignedIn>,
}

/// What an invitation says of itself, in words (and whether it is good).
pub fn invitation_note(text: &str, today: u32) -> Option<(String, bool)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let inv = match text.parse::<Invitation>() {
        Ok(i) => i,
        Err(e) => return Some((e, false)),
    };
    Some(match invitation_end(&inv.code) {
        Some(day) if day < today => (
            format!(
                "This invitation expired on {}: ask a network admin for a new one, or sign in \
                 with your organisation when the network offers it.",
                day_text(day)
            ),
            false,
        ),
        Some(day) => (
            format!("Personal invitation, valid until {}.", day_text(day)),
            true,
        ),
        None => ("Invitation without an end date.".into(), true),
    })
}

/// A refusal of the server explained for the user (the server's words
/// kept after it).
pub fn explain(error: &str) -> String {
    let why = if error.contains("reissued since") {
        Some(
            "This invitation was reissued: a network admin gave you a newer one, and the older \
             ones no longer work. Use your newest invitation, or ask a network admin for it.",
        )
    } else if error.contains("expired on") {
        Some(
            "This invitation has expired (personal invitations end after a number of days, 90 \
             by default). Ask a network admin for a new one.",
        )
    } else if error.contains("not mapped to a user") {
        Some(
            "You signed in, but your organisation's account is not yet a user of this network. \
             Ask a network admin to add it (ohl network rights map-identity).",
        )
    } else if error.contains("another user's") {
        Some("This sign-in belongs to another user: type the user name your account is for.")
    } else if error.contains("wrong access code") || error.contains("access code") {
        Some("The invitation's code is not valid for this user name: check both.")
    } else if error.contains("sign in again") || error.contains("expired: ") {
        Some("Your sign-in has expired: sign in with your organisation again.")
    } else {
        None
    };
    match why {
        Some(w) => format!("{w}\n\nThe server said: {error}"),
        None => error.to_owned(),
    }
}

impl SignIn {
    /// Signed in with the organisation, for the join.
    pub fn signed(&self) -> Option<&SignedIn> {
        self.signed.as_ref()
    }

    /// Whether a sign-in in the browser is under way.
    pub fn in_browser(&self) -> bool {
        self.browser.is_some()
    }

    /// Stops a sign-in in the browser under way.
    pub fn cancel(&mut self) {
        if let Some(b) = self.browser.take() {
            b.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// The browser's answer.
    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(b) = &self.browser
            && let Ok(r) = b.done.try_recv()
        {
            self.browser = None;
            match r {
                Ok(s) => {
                    self.signed = Some(s);
                    self.error = None;
                }
                Err(e) => self.error = Some(explain(&e)),
            }
        }
        if self.browser.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// Starts signing in with `offer` in the browser.
    fn start_browser(&mut self, offer: OidcOffer, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let r = Flow::start(&offer).and_then(|flow| {
                crate::help::open_url(flow.url())?;
                flow.finish(SIGN_IN_TIMEOUT, &|| stop.load(Ordering::SeqCst))
            });
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.error = None;
        self.browser = Some(Browser { cancel, done: rx });
    }

    /// The part of the window for a network that offers `offer`; `busy`:
    /// joining.
    pub fn ui(&mut self, ui: &mut egui::Ui, offer: Option<OidcOffer>, busy: bool) {
        self.poll(ui.ctx());
        ui.add_space(4.0);
        tool_ui::heading(
            ui,
            "Sign in with your organisation",
            "When the network's server checks your organisation's sign-in (OIDC), you can sign \
             in in your browser instead of using the invitation's code: the browser opens your \
             organisation's sign-in page, and comes back to OHL-Design on this computer.",
        );
        let Some(offer) = offer else {
            ui.label(
                egui::RichText::new(
                    "This network takes invitations only (no organisation sign-in).",
                )
                .small()
                .weak(),
            );
            return;
        };
        if let Some(s) = &self.signed {
            ui.colored_label(
                ohl_ui::messages::ok_color(ui),
                format!("Signed in as {} at {}.", s.subject(), offer.host()),
            );
        } else if self.browser.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!(
                    "Finish signing in in your browser ({}); Cancel stops.",
                    offer.host()
                ));
            });
        } else {
            ui.label(format!(
                "This network also takes your organisation's sign-in ({}).",
                offer.host()
            ));
            if ui
                .add_enabled(!busy, egui::Button::new("Sign in with your organisation ↗"))
                .on_hover_text(
                    "Opens your organisation's sign-in page in your browser; \
                     OHL-Design never sees your password",
                )
                .clicked()
            {
                self.start_browser(offer, ui.ctx());
            }
        }
        if let Some(e) = &self.error {
            crate::menu::error_label(ui, e);
        }
    }
}

/// `signed` fresh enough to join with: renewed with its refresh token
/// when old (see [`SignedIn::stale`]), or said to be signed in again.
pub fn fresh(signed: &SignedIn) -> Result<SignedIn, String> {
    if !signed.stale() {
        return Ok(signed.clone());
    }
    if signed.refreshable() {
        ohl_server::sign_in::refresh(signed)
    } else {
        Err("your sign-in has expired: sign in again (File › Connect to…)".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitations_and_refusals_in_words() {
        let fp = "0".repeat(64);
        let good = format!("ohl://h:1/2.20271231.ab12/{fp}");
        let old = format!("ohl://h:1/2.20200101.ab12/{fp}");
        let plain = format!("ohl://h:1/abcd2345/{fp}");
        let today = 20261120;
        assert_eq!(
            invitation_note(&good, today),
            Some(("Personal invitation, valid until 2027-12-31.".into(), true))
        );
        let (t, ok) = invitation_note(&old, today).unwrap();
        assert!(!ok && t.contains("expired on 2020-01-01"), "{t}");
        assert!(invitation_note(&plain, today).unwrap().1);
        assert!(!invitation_note("nonsense", today).unwrap().1);
        assert_eq!(invitation_note("  ", today), None);
        let e = explain(
            "refused: this invitation was reissued since (the older ones are refused): ask a \
             network admin for your new one",
        );
        assert!(e.starts_with("This invitation was reissued"), "{e}");
        assert!(e.contains("The server said: refused"), "{e}");
        assert!(explain("refused: this invitation expired on 2026-01-02").contains("has expired"));
        assert!(explain("refused: this sign-in is not mapped to a user").contains("map-identity"));
        assert_eq!(explain("something else"), "something else");
    }
}
