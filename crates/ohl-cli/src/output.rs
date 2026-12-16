// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a command prints, read by another program: a reader that stops
//! early (`ohl project log FILE | head -2`) ends the command quietly.
//!
//! `println!` panics when it cannot write. [`run`] takes that panic, for
//! every command in one place: the command ends where it is (unwound, as
//! with any panic, so that working folders go and an open transaction is
//! taken back). A reader gone: nothing said, exit code [`READER_GONE`].
//! Any other failure to write (a full disk) stays an error, said, with
//! exit code 2. Every other panic stays as it is.

use std::io::ErrorKind;
use std::panic;
use std::process::ExitCode;
use std::sync::OnceLock;

/// The exit code of a command whose reader stopped early: what a shell
/// gives for a program ended by the signal for it (128 + SIGPIPE), not
/// 0 — the command did not finish, and what it would have said (a
/// violation, say) was not all said.
const READER_GONE: u8 = 141;

/// Why the output could not be written, once it could not.
static FAILED: OnceLock<Failure> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    ReaderGone,
    Other,
}

/// A panic's message as `println!` and its like give it when they cannot
/// write: what kind of failure (none: another panic).
fn failure(message: &str) -> Option<Failure> {
    let why = message
        .strip_prefix("failed printing to stdout: ")
        .or_else(|| message.strip_prefix("failed printing to stderr: "))?;
    let gone = why
        .rsplit_once("(os error ")
        .and_then(|(_, code)| code.strip_suffix(')')?.parse().ok())
        .is_some_and(|code| {
            std::io::Error::from_raw_os_error(code).kind() == ErrorKind::BrokenPipe
        });
    Some(if gone {
        Failure::ReaderGone
    } else {
        Failure::Other
    })
}

/// Runs `command`; its exit code, or that of an output that could not be
/// written.
pub(crate) fn run(command: fn() -> ExitCode) -> ExitCode {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Once the reader is gone, what fails as a consequence (a thread
        // joined) is not said either.
        if FAILED.get() == Some(&Failure::ReaderGone) {
            return;
        }
        match info.payload_as_str().and_then(|m| Some((m, failure(m)?))) {
            Some((m, f)) => {
                if FAILED.set(f).is_ok() && f == Failure::Other {
                    // The standard error may be what failed.
                    let _ = std::io::Write::write_all(
                        &mut std::io::stderr(),
                        format!("error: {m}\n").as_bytes(),
                    );
                }
            }
            None => before(info),
        }
    }));
    let code = panic::catch_unwind(command);
    match (FAILED.get(), code) {
        (Some(Failure::ReaderGone), _) => ExitCode::from(READER_GONE),
        (Some(Failure::Other), _) => ExitCode::from(2),
        (None, Ok(code)) => code,
        // As a program ends after a panic.
        (None, Err(_)) => ExitCode::from(101),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a broken pipe is a reader gone; a full disk is an error; a
    /// panic of another kind is left alone.
    #[test]
    fn failures_told_apart() {
        let said = |stream: &str, code: i32| {
            format!(
                "failed printing to {stream}: {}",
                std::io::Error::from_raw_os_error(code)
            )
        };
        // EPIPE and ENOSPC; on Windows ERROR_NO_DATA and ERROR_DISK_FULL.
        let (gone, full) = if cfg!(windows) { (232, 112) } else { (32, 28) };
        for stream in ["stdout", "stderr"] {
            assert_eq!(failure(&said(stream, gone)), Some(Failure::ReaderGone));
            assert_eq!(failure(&said(stream, full)), Some(Failure::Other));
        }
        assert_eq!(
            failure("failed printing to stdout: formatter error"),
            Some(Failure::Other)
        );
        assert_eq!(failure("index out of bounds (os error 32)"), None);
    }
}
