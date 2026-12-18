// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The manual's pages as the applications open them: a path found on
//! this computer made plain, and the address of a page at a section, on
//! every system (2026-12-18: on Windows a found path read
//! `\\?\C:\Program Files\…` and the address `file://\\?\C:\…#…`, which no
//! browser opens).

use std::path::{Path, PathBuf};

/// `path` without Windows' long-path prefix (`\\?\C:\…` → `C:\…`,
/// `\\?\UNC\server\share` → `\\server\share`), as `canonicalize` gives
/// it there; any other path as it is.
pub fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\")
        && rest.as_bytes().get(1) == Some(&b':')
    {
        return PathBuf::from(rest);
    }
    path
}

/// The `file:` address of page `path` (absolute) at section `anchor`
/// (none when empty): forward slashes, a drive letter after three
/// slashes, and the characters an address cannot hold (spaces, `%`, `#`,
/// `?`, …) written as `%xx`.
pub fn page_url(path: &Path, anchor: &str) -> String {
    let text = plain(path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/");
    let mut url = String::from("file://");
    if !text.starts_with('/') {
        url.push('/');
    }
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            url.push(char::from(b));
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    if !anchor.is_empty() {
        url.push('#');
        url.push_str(anchor);
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_long_paths_made_plain() {
        assert_eq!(
            plain(PathBuf::from(r"\\?\C:\Program Files\OpenOHL\book\a.html")),
            PathBuf::from(r"C:\Program Files\OpenOHL\book\a.html")
        );
        assert_eq!(
            plain(PathBuf::from(r"\\?\UNC\nas\docs\book\a.html")),
            PathBuf::from(r"\\nas\docs\book\a.html")
        );
        assert_eq!(
            plain(PathBuf::from("/Applications/x")),
            PathBuf::from("/Applications/x")
        );
    }

    #[test]
    fn page_addresses() {
        assert_eq!(
            page_url(
                Path::new(r"\\?\C:\Program Files\OpenOHL\book\user-guide\spotting.html"),
                "the-costs"
            ),
            "file:///C:/Program%20Files/OpenOHL/book/user-guide/spotting.html#the-costs"
        );
        assert_eq!(
            page_url(
                Path::new("/Applications/OHL-Design.app/Contents/Resources/book/a.html"),
                "x"
            ),
            "file:///Applications/OHL-Design.app/Contents/Resources/book/a.html#x"
        );
        assert_eq!(
            page_url(Path::new("/a b/c#d.html"), ""),
            "file:///a%20b/c%23d.html"
        );
    }
}
