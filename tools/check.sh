#!/bin/sh
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
#
# The full local check before a push (CI is started by hand: this is what
# keeps `main` green). Runs what CI runs, stopping at the first failure:
# formatting, both clippy runs, the WebAssembly plugins the tests need,
# clippy on every plugin crate with its tests,
# every test (plugin and GPU tests required, not skipped; none may leave
# anything in the temporary folder), rustdoc, the
# book, the documentation links, the book's table of contents (every page
# once, the manual's parts in order), the words of the programs' texts, the
# validation benchmarks, every plugin
# checked (`ohl plugin check`) and a plugin of every kind built from its
# template. Prints one
# line per step (`fmt-ok`, `clippy1-ok`, …, `218 cases: 218 passed, 0
# failed`) and `check-ok` at the end.
#
#   sh tools/check.sh [TREE]
#
# TREE: the checkout to check (default: this one), e.g. a worktree of the
# commit to push, so work can go on meanwhile. Set CARGO_TARGET_DIR to build
# elsewhere than TREE/target. Expect 30 to 60 minutes from a cold build,
# much less after.
#
# The tests on a network database need PostgreSQL's programs (initdb,
# pg_ctl): the check says so at its start and stops without them. A check
# that leaves them out unseen would count them as passed (2026-12-24).
#
# Private parts, only where they are (in local-data/, never committed; a
# worktree has none, so the main checkout's are taken: 2026-12-24):
# - local-data/check/plugins.txt: private plugin folders (one per line,
#   relative to the checkout that has local-data/), built for
#   wasm32-wasip2, tested and linted;
# - local-data/check/scan.txt: extended regular expressions (one per
#   line, `#` comments) that must not appear in what is pushed (names of
#   real lines, persons, companies): every commit from BASE (default
#   origin/main) to HEAD with its message, author and committer, the
#   uncommitted changes, the new files and the files' names are searched
#   (tools/scan-private.sh);
#   local-data/check/scan-ok.txt the same for the lines to let through.
#   Without the file the check says `scan-SKIPPED` in a line of its own,
#   and again at its end.
#
# The Rust libraries are looked up in the list of known faults (deny.toml,
# https://rustsec.org) as it was last fetched: the check downloads nothing
# and says how old the list is. To fetch it: `cargo deny fetch`. Without
# cargo-deny or a list it says `deny-SKIPPED` the same way (2026-12-24).
# Build folders are pruned at the end (tools/prune-target.sh).
set -e
# No debug information in the check's builds (decided 2026-10-29: no
# unnecessary disk use): on macOS the line tables keep every object file
# beside the binaries for the debugger (some 30 GB); a failing test still
# says its file and line. CARGO_PROFILE_DEV_DEBUG set before keeps its
# value.
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-false}"
# The commands the tests and checks run neither read nor write the jumper
# cut lengths kept in the user's cache folder (the tests of that file name
# their own).
export OHL_JUMPER_CUTS_FILE=off
HERE=$(cd "$(dirname "$0")/.." && pwd)
TREE=$(cd "${1:-$HERE}" && pwd)
C=${CARGO:-cargo}
# Where local-data/ is: here, or in the main checkout when this is a
# worktree of it (its shared .git folder lies there).
ROOT=$HERE
if [ ! -d "$ROOT/local-data/check" ]; then
    COMMON=$(git -C "$HERE" rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)
    if [ -n "$COMMON" ] && [ -d "$(dirname "$COMMON")/local-data/check" ]; then
        ROOT=$(dirname "$COMMON")
    fi
fi
PRIVATE="$ROOT/local-data/check"
OUT=${CARGO_TARGET_DIR:-$TREE/target}
mkdir -p "$OUT"
LOG="$OUT/check-test.log"
cd "$TREE"

# Each step's line ends with the seconds it took (2026-11-16: to see where
# the time goes before buying hardware or changing how tests run).
START=$(date +%s)
LAST=$START
ok() {
    NOW=$(date +%s)
    echo "$1 ($((NOW - LAST)) s)"
    LAST=$NOW
}

# PostgreSQL's programs, looked for where the tests look
# (crates/ohl-store-pg/src/testing.rs): said now, not after half an hour.
pg_programs() {
    if [ -n "${OHL_PG_BIN:-}" ]; then
        PG=$OHL_PG_BIN
    elif [ -f /opt/homebrew/opt/postgresql@17/bin/initdb ]; then
        PG=/opt/homebrew/opt/postgresql@17/bin
    else
        PG=$(pg_config --bindir 2>/dev/null || true)
    fi
    [ -n "$PG" ] && [ -f "$PG/initdb" ] && [ -f "$PG/pg_ctl" ]
}
pg_programs || {
    echo "PostgreSQL's programs (initdb, pg_ctl) are not found${PG:+ in $PG}."
    echo "The tests on a network database need them: install PostgreSQL (macOS:"
    echo "brew install postgresql@17), or set OHL_PG_BIN to the folder they are in."
    echo postgres-MISSING
    exit 1
}
export OHL_REQUIRE_PG_TESTS=1

# What was left out: said where it happens and again at the end (`skip NAME
# WHY`).
SKIPPED=
SKIPPED_NAMES=
skip() {
    SKIPPED="$SKIPPED$1 ($2)
"
    SKIPPED_NAMES="$SKIPPED_NAMES, $1"
    echo "$1 ($2)"
}

# The real-line scan first: nothing else matters if it fails.
if [ -f "$PRIVATE/scan.txt" ]; then
    sh "$HERE/tools/scan-private.sh" "${BASE:-origin/main}" "$PRIVATE" "$OUT"
    ok scan-ok
else
    skip scan-SKIPPED "no local-data/check/scan.txt: private names NOT searched"
fi

# The libraries' licences: one not in deny.toml's list stops here (the
# programs, and the plugins shipped with them).
if $C deny --version > /dev/null 2>&1; then
    for m in Cargo.toml plugins/codes/asce10/Cargo.toml plugins/codes/sia263/Cargo.toml; do
        $C deny --offline --manifest-path "$m" check licenses > "$OUT/licences.log" 2>&1 || {
            grep -E "^error" -A 14 "$OUT/licences.log" | head -60
            echo "licences-FAILED ($m; all output: $OUT/licences.log)"
            exit 1
        }
    done
    ok licences-ok
else
    skip licences-SKIPPED "no cargo-deny (cargo install cargo-deny): the libraries' licences NOT looked at"
fi
python3 -I tools/third_party.py --test > /dev/null && ok notices-ok || {
    python3 -I tools/third_party.py --test
    echo notices-FAILED
    exit 1
}

# The libraries' known faults, from the list as last fetched (no download).
DENY_LIST=
for d in "${CARGO_HOME:-$HOME/.cargo}"/advisory-dbs/*/; do
    [ -d "$d.git" ] && DENY_LIST=$d
done
if ! $C deny --version > /dev/null 2>&1; then
    skip deny-SKIPPED "no cargo-deny (cargo install cargo-deny): the libraries' known faults NOT looked up"
elif [ -z "$DENY_LIST" ] || ! AT=$(git -C "$DENY_LIST" log -1 --format=%ct 2>/dev/null); then
    skip deny-SKIPPED "no list of known faults on this computer (cargo deny fetch): the libraries NOT looked up"
else
    AGE="list of $(git -C "$DENY_LIST" log -1 --format=%cs), $(((START - AT) / 86400)) days old"
    # (The programs' and each plugin's: they have a list of libraries each.)
    for l in $(git ls-files 'Cargo.lock' '*/Cargo.lock'); do
        $C deny --offline --config deny.toml --manifest-path "$(dirname "$l")/Cargo.toml" check advisories > "$OUT/deny.log" 2>&1 || {
            grep -E "^error" -A 12 "$OUT/deny.log" | head -60
            echo "deny-FAILED ($l, $AGE; all output: $OUT/deny.log)"
            exit 1
        }
    done
    ok "deny-ok ($AGE)"
fi

$C fmt --all --check && ok fmt-ok || { echo fmt-FAILED; exit 1; }
$C clippy -q --workspace --exclude ohl-py --all-targets -- -D warnings && ok clippy1-ok || { echo clippy1-FAILED; exit 1; }
$C clippy -q -p ohl-app --no-default-features --all-targets -- -D warnings && ok clippy2-ok || { echo clippy2-FAILED; exit 1; }

# The tests and the benchmarks read the shipped libraries next to the
# program: with the build outside the tree, a link to them there (made
# again when it went: 2026-10-29, a cleanup removed it mid-run).
if [ -n "${CARGO_TARGET_DIR:-}" ] && [ ! -e "$(dirname "$OUT")/libraries" ]; then
    ln -sfn "$TREE/libraries" "$(dirname "$OUT")/libraries"
fi

# The plugins the tests load: each built in its own folder (as CI does),
# formatted and linted as the workspace is (2026-11-03).
for d in plugins/examples/* plugins/tests/* plugins/codes/*; do
    [ -f "$d/Cargo.toml" ] || continue
    (cd "$d" && $C fmt --check) || { echo "plugins-fmt-FAILED $d"; exit 1; }
    (cd "$d" && env -u CARGO_TARGET_DIR $C build -q --release --target wasm32-wasip2) || { echo "plugins-FAILED $d"; exit 1; }
    (cd "$d" && env -u CARGO_TARGET_DIR $C clippy -q --release --target wasm32-wasip2 -- -D warnings) || { echo "plugins-clippy-FAILED $d"; exit 1; }
done
ok plugins-built

# The plugins' own native tests (plain Rust, beside their WebAssembly
# build; built in the check's target folder, pruned with it): every crate
# that has some, the shared ones too (2026-12-24: named one by one, two
# were never run).
TESTED=0
for d in plugins/*/*; do
    [ -f "$d/Cargo.toml" ] && grep -rqF '#[test]' "$d/src" || continue
    (cd "$d" && $C fmt --check && CARGO_TARGET_DIR="$OUT" sh "$HERE/tools/own-temp.sh" $C test -q > "$OUT/check-plugin-test.log" 2>&1) || {
        grep -E "FAILED|panicked|^error|^left behind" "$OUT/check-plugin-test.log" | head -30
        echo "plugin-tests-FAILED $d"
        exit 1
    }
    TESTED=$((TESTED + 1))
done
ok "plugin-tests-ok ($TESTED crates)"

# Clippy over every plugin crate as a native build, its tests too: the loop
# above lints the WebAssembly build only, which leaves the tests, and the
# crates the plugins share, unread (2026-12-25). One target folder for all:
# their dependencies are built once (about a minute from nothing, seconds
# after).
LINTED=0
for d in plugins/*/*; do
    [ -f "$d/Cargo.toml" ] || continue
    (cd "$d" && CARGO_TARGET_DIR="$OUT" $C clippy -q --all-targets -- -D warnings) || {
        echo "plugins-clippy-all-targets-FAILED $d"
        exit 1
    }
    LINTED=$((LINTED + 1))
done
ok "plugins-clippy-ok ($LINTED crates, all targets)"

# With cargo-nextest installed, the test programs run side by side
# (2026-11-17: 899 s instead of about 1,030 s one after another; with the
# workspace's own code optimised, Cargo.toml [profile.dev], 185 s); it runs
# no doc tests, so those run after it. Without it, as before. In a temporary
# folder of their own: a test that leaves something there fails the check,
# by name (tools/own-temp.sh, 2026-12-28).
if $C nextest --version > /dev/null 2>&1; then
    { OHL_REQUIRE_PLUGIN_TESTS=1 OHL_REQUIRE_GPU_TESTS=1 sh "$HERE/tools/own-temp.sh" $C nextest run --workspace --exclude ohl-py \
        --no-fail-fast --status-level fail --final-status-level fail \
        && sh "$HERE/tools/own-temp.sh" $C test -q --doc --workspace --exclude ohl-py; } > "$LOG" 2>&1 || {
        grep -E "FAIL|panicked|^error|^left behind" "$LOG" | head -30
        echo "tests-FAILED (all output: $LOG)"
        exit 1
    }
    ok "tests-ok ($(grep -o "[0-9]* tests run: [0-9]* passed" "$LOG" | tail -1), doc tests too)"
else
    OHL_REQUIRE_PLUGIN_TESTS=1 OHL_REQUIRE_GPU_TESTS=1 sh "$HERE/tools/own-temp.sh" $C test -q --no-fail-fast --workspace --exclude ohl-py > "$LOG" 2>&1 || {
        grep -E "FAILED|panicked|^error|^left behind" "$LOG" | head -30
        echo "tests-FAILED (all output: $LOG)"
        exit 1
    }
    ok "tests-ok ($(grep -c "test result: ok" "$LOG") test binaries)"
fi

RUSTDOCFLAGS="-D warnings" $C doc -q --no-deps --workspace --exclude ohl-py && ok doc-ok || { echo doc-FAILED; exit 1; }
mdbook build > /dev/null 2>&1 && ok mdbook-ok || { mdbook build 2>&1 | tail -20; echo mdbook-FAILED; exit 1; }
# Every formula in the built book as it is written, and read by KaTeX
# where node or macOS' JavaScript is at hand (2026-12-25).
FORMULAS=$(python3 -I tools/check_formulas.py) && ok "formulas-ok ($(echo "$FORMULAS" | tail -1))" || {
    echo "$FORMULAS" | tail -30
    echo formulas-FAILED
    exit 1
}
python3 -I tools/check_doc_links.py > /dev/null && ok links-ok || { echo links-FAILED; exit 1; }
python3 -I tools/check_summary.py > /dev/null && ok summary-ok || {
    python3 -I tools/check_summary.py | head -30
    echo summary-FAILED
    exit 1
}
# No text of the programs with a gap of several spaces inside a sentence
# (2026-12-26).
python3 -I tools/check_words.py > /dev/null && ok words-ok || {
    python3 -I tools/check_words.py | head -30
    echo words-FAILED
    exit 1
}
# The programs go online only where docs/development/internet-access.md
# says (2026-12-25).
python3 -I tools/check_internet.py > /dev/null && ok internet-ok || {
    python3 -I tools/check_internet.py | head -30
    echo internet-FAILED
    exit 1
}
# The manual as the applications ship it (2026-12-09): every link of a
# shipped page resolves in the shipped book.
python3 -I tools/shipped_book.py --check > /dev/null && ok shipped-book-ok || {
    python3 -I tools/shipped_book.py --check | head -30
    echo shipped-book-FAILED
    exit 1
}
# The page Windows by title made from the help review's tables (2026-12-09).
python3 -I tools/windows_index.py --check > /dev/null && ok windows-index-ok || {
    python3 -I tools/windows_index.py --check
    echo windows-index-FAILED
    exit 1
}
python3 -I tools/check_svg_labels.py docs/images | tail -1 | grep -q ' 0 labels' && ok drawing-labels-ok || {
    python3 -I tools/check_svg_labels.py docs/images | head -30
    echo drawing-labels-FAILED
    exit 1
}

$C build -q -p ohl-cli
BENCH=$("$OUT/debug/ohl" validate benchmarks 2>&1 | tail -1)
ok "$BENCH"
case "$BENCH" in *" 0 failed"*) ;; *) echo benchmarks-FAILED; exit 1 ;; esac

if [ -f "$PRIVATE/plugins.txt" ]; then
    for d in $(grep -v '^#' "$PRIVATE/plugins.txt"); do
        d="$ROOT/$d"
        # The tests' own result counts, not that of a search in what they
        # print ("test result: FAILED" was found too, and passed: 2026-12-24).
        (cd "$d" && env -u CARGO_TARGET_DIR $C build -q --release --target wasm32-wasip2 \
            && { env -u CARGO_TARGET_DIR $C test -q > "$OUT/check-plugin-test.log" 2>&1 \
                || { grep -E "FAILED|panicked|^error" "$OUT/check-plugin-test.log" | head -30; false; }; } \
            && grep "test result" "$OUT/check-plugin-test.log" \
            && env -u CARGO_TARGET_DIR $C clippy -q --target wasm32-wasip2 -- -D warnings \
            && "$OUT/debug/ohl" plugin check . > /dev/null) \
            && ok "$(basename "$d")-ok" || { echo "$(basename "$d")-FAILED"; exit 1; }
    done
fi

# Every plugin of the repository as the applications will use it (ADR-0012).
PLUGIN_DIRS=$(for d in plugins/examples/* plugins/tests/* plugins/codes/*; do
    [ -f "$d/ohl-plugin.toml" ] && echo "$d"
done)
# shellcheck disable=SC2086
"$OUT/debug/ohl" plugin check $PLUGIN_DIRS > "$OUT/plugin-check.log" 2>&1 \
    && ok plugins-checked || { grep -B3 FAILED "$OUT/plugin-check.log" | head -30; echo plugin-check-FAILED; exit 1; }

# A plugin of every kind from its template: written, formatted, built and
# linted on its own, and checked (ADR-0012: the templates stay usable).
TEMPLATES="$OUT/plugin-templates"
rm -rf "${TEMPLATES:?}"
for k in minimal design-code check io terrain project sheet-templates wire-colours system-styles member-capacity member-check field-presets foundation-check; do
    t="$TEMPLATES/$k"
    ("$OUT/debug/ohl" plugin new "my-$k" --kind "$k" --out "$t" > /dev/null \
        && cd "$t" && $C fmt --check \
        && env -u CARGO_TARGET_DIR $C build -q --release --target wasm32-wasip2 \
        && env -u CARGO_TARGET_DIR $C clippy -q --release --target wasm32-wasip2 -- -D warnings \
        && "$OUT/debug/ohl" plugin check . > /dev/null) || { echo "plugin-template-FAILED $k"; exit 1; }
done
rm -rf "${TEMPLATES:?}"
ok plugin-templates-ok

sh "$HERE/tools/prune-target.sh" "$OUT"
[ "$OUT" = "$HERE/target" ] || [ ! -d "$HERE/target" ] || sh "$HERE/tools/prune-target.sh" "$HERE/target"
printf %s "$SKIPPED"
echo "check-ok ($(( $(date +%s) - START )) s in all)$SKIPPED_NAMES"
