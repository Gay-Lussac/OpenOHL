// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The programs of OpenOHL that open a structure file, and how one of them
//! starts another: where the program is looked for, whether it is of the
//! same build, the arguments both take, and what is said when it is not
//! there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A program another one starts.
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    /// Its file's name, without the platform's suffix.
    pub name: &'static str,
    /// Its name in words.
    pub title: &'static str,
    /// The environment variable naming its file (looked at first).
    pub env: &'static str,
    /// The package it is built from.
    pub package: &'static str,
}

/// OHL-Structure: a structure, from its outline to its joints.
pub const STRUCTURE: Program = Program {
    name: "ohl-structure",
    title: "OHL-Structure",
    env: "OHL_STRUCTURE_APP",
    package: "ohl-structure-app",
};

/// OHL-Foundations: what the structure stands on.
pub const FOUNDATIONS: Program = Program {
    name: "ohl-foundations",
    title: "OHL-Foundations",
    env: "OHL_FOUNDATIONS_APP",
    package: "ohl-foundation-app",
};

/// The folders a program is looked for in: next to `exe_dir` (the
/// running program's folder, and the folder above it: tests run from
/// `target/debug/deps`), then the folders of `path` (the `PATH`).
pub fn places(exe_dir: Option<&Path>, path: Option<OsString>) -> Vec<PathBuf> {
    let near = exe_dir
        .into_iter()
        .flat_map(|d| [Some(d.to_path_buf()), d.parent().map(Path::to_path_buf)])
        .flatten();
    let on_path = path
        .iter()
        .flat_map(std::env::split_paths)
        .collect::<Vec<_>>();
    near.chain(on_path).collect()
}

/// The program `name` (with the platform's suffix) in the first of
/// [`places`] that has it.
pub fn find_in(exe_dir: Option<&Path>, path: Option<OsString>, name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    places(exe_dir, path)
        .into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

impl Program {
    /// How it is built.
    pub fn build(&self) -> String {
        format!("cargo build --release -p {}", self.package)
    }

    /// How it and the program of package `other` are built from the same
    /// code.
    pub fn build_with(&self, other: &str) -> String {
        format!("cargo build --release -p {other} -p {}", self.package)
    }

    /// Its file: the one its environment variable names, else next to this
    /// program or on the `PATH` ([`find_in`]). Not found: where it was
    /// looked for and how to build it.
    pub fn find(&self) -> Result<PathBuf, String> {
        if let Some(p) = std::env::var_os(self.env).filter(|p| !p.is_empty()) {
            let p = PathBuf::from(p);
            return if p.is_file() {
                Ok(p)
            } else {
                Err(format!(
                    "{env} names {}, but there is no such file.\n\nBuild {} (in the OpenOHL \
                     folder):\n    {}\nor unset {env}.",
                    p.display(),
                    self.title,
                    self.build(),
                    env = self.env,
                ))
            };
        }
        let exe = std::env::current_exe().ok();
        let dir = exe.as_deref().and_then(Path::parent);
        let path = std::env::var_os("PATH");
        find_in(dir, path.clone(), self.name).ok_or_else(|| self.not_found(&places(dir, path)))
    }

    /// Why it was not found: where it was looked for, how to build it.
    pub fn not_found(&self, places: &[PathBuf]) -> String {
        let file = format!("{}{}", self.name, std::env::consts::EXE_SUFFIX);
        let list: Vec<String> = places
            .iter()
            .map(|d| format!("    {}", d.display()))
            .collect();
        format!(
            "{} ({file}) was not found.\n\nLooked in:\n{}\n\nBuild it (in the OpenOHL \
             folder):\n    {}\nIt is then next to the other programs (target/release). Or set {} \
             to its path.",
            self.title,
            list.join("\n"),
            self.build(),
            self.env,
        )
    }

    /// What `file --version` prints after the program's name (e.g.
    /// `0.0.1 (build 1a2b3c4d5e6f)`); waited for 3 s at most.
    pub fn version_of(&self, file: &Path) -> Result<String, String> {
        use std::io::Read;
        let mut child = Command::new(file)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "{} --version did not answer within 3 s",
                        file.display()
                    ));
                }
                Err(e) => return Err(format!("{}: {e}", file.display())),
            }
        };
        let mut out = String::new();
        if let Some(mut o) = child.stdout.take() {
            let _ = o.read_to_string(&mut out);
        }
        if !status.success() {
            return Err(format!("{} --version: {status}", file.display()));
        }
        let line = out.lines().next().unwrap_or("").trim();
        Ok(line
            .strip_prefix(self.name)
            .map_or(line, str::trim)
            .to_owned())
    }

    /// The warning when its `file` (of version `theirs`,
    /// [`Program::version_of`]) is not of the build of the program that
    /// starts it (`by`: that one's name, package and version); none when
    /// they match, or when the build id is not known on either side and the
    /// version numbers match.
    pub fn version_warning(&self, file: &Path, theirs: &str, by: [&str; 3]) -> Option<String> {
        let [name, package, ours] = by;
        if theirs == ours {
            return None;
        }
        let number = |v: &str| v.split_whitespace().next().unwrap_or("").to_owned();
        let unknown = |v: &str| v.contains("(build unknown)");
        if (unknown(theirs) || unknown(ours)) && number(theirs) == number(ours) {
            return None;
        }
        Some(format!(
            "{title} is from another build: rebuild both (in the OpenOHL folder):\n    {}\n\nThis \
             program ({name}): {ours}\n{title} ({}): {}\n\nIt was started anyway; what it saves \
             may not read the same here.",
            self.build_with(package),
            file.display(),
            if theirs.is_empty() {
                "no version"
            } else {
                theirs
            },
            title = self.title,
        ))
    }
}

/// A structure file as one program opens it in another.
#[derive(Debug, Clone, Copy)]
pub struct Handed<'a> {
    /// The structure file.
    pub file: &'a Path,
    /// The insulator assemblies' folder.
    pub insulators: Option<&'a Path>,
    /// The plan angle that means ahead along the line, degrees.
    pub ahead: f64,
    /// The cross-section library.
    pub sections: Option<&'a Path>,
    /// The placed structure and its line-values file.
    pub placed: Option<(&'a str, &'a Path)>,
}

impl Handed<'_> {
    /// The arguments both programs take.
    pub fn arguments(&self) -> Vec<OsString> {
        let mut a: Vec<OsString> = vec![
            self.file.into(),
            "--ahead".into(),
            self.ahead.to_string().into(),
        ];
        if let Some(d) = self.insulators {
            a.extend(["--insulators".into(), d.into()]);
        }
        if let Some(s) = self.sections {
            a.extend(["--sections".into(), s.into()]);
        }
        if let Some((placed, values)) = self.placed {
            a.extend([
                "--structure".into(),
                placed.into(),
                "--line-values".into(),
                values.into(),
            ]);
        }
        a
    }
}

/// The programs started from here that nothing has to be watched of.
#[derive(Default)]
pub struct Started {
    running: Vec<(&'static str, Vec<OsString>, Child)>,
    /// Tests: what would have been started is noted here instead.
    pub dry_run: Option<Vec<(&'static str, Vec<OsString>)>>,
}

impl Started {
    /// Opens `handed` in `program`; one that is open with it already is not
    /// opened twice. What was done, or why not.
    pub fn open(&mut self, program: &'static Program, handed: &Handed) -> Result<String, String> {
        self.open_with(program, handed.arguments())
    }

    /// The same with these arguments.
    pub fn open_with(
        &mut self,
        program: &'static Program,
        args: Vec<OsString>,
    ) -> Result<String, String> {
        self.running
            .retain_mut(|(.., c)| c.try_wait().ok().flatten().is_none());
        let title = program.title;
        if (self.running.iter()).any(|(n, a, _)| *n == program.name && *a == args) {
            return Ok(format!("It is open in {title} already"));
        }
        if let Some(dry) = &mut self.dry_run {
            dry.push((program.name, args));
            return Ok(format!("Opened in {title}"));
        }
        let file = program.find()?;
        let child = (Command::new(&file).args(&args).stdin(Stdio::null()))
            .spawn()
            .map_err(|e| format!("{} could not be started: {e}", file.display()))?;
        self.running.push((program.name, args, child));
        Ok(format!("Opened in {title}"))
    }
}
