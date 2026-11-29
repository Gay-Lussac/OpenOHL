#!/bin/sh
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
#
# Keeps a Cargo build folder to the builds in use (decided 2026-10-24: the
# build folder had grown to 300 GB of old builds; 2026-10-29: only the last
# 2 builds of every crate kept, tools/prune_builds.py, before the rest). Cargo never removes an
# artifact it no longer needs: every change of the code or of a build's
# flags leaves the old one behind. This removes, in every profile
# (debug, release, the wasm targets'), what no build has read for DAYS days
# (by the files' access time): the compiled crates (`deps`, `examples`) file
# by file, then the records of the libraries removed (prune_builds.py: a
# library whose record stays is taken for built and a later build fails)
# — and the incremental caches crate by crate. Never the build scripts'
# output (`build`) or their records: Cargo takes a build
# script's output as there while its record says it ran, and a build then
# fails (2026-10-24: libsqlite3-sys' bindgen.rs). Still above MAX_GB: the same with one
# day; still above: that folder's debug builds removed whole (the next
# build makes them again). Only build output is touched; a build later
# makes again whatever it needs.
#
#   tools/prune-target.sh [TARGET_DIR] [DAYS] [MAX_GB]
#
# Defaults: ./target, 3 days, 60 GB. The start scripts and the checks run
# it after building.

set -u
dir="${1:-target}"
days="${2:-3}"
max_gb="${3:-60}"

[ -d "$dir" ] || exit 0

here=$(cd "$(dirname "$0")" && pwd)

size_gb() {
    du -sk "$dir" 2>/dev/null | awk '{ printf "%d", $1 / 1048576 }'
}

prune() {
    age="$1"
    # The profiles: target/<profile> and target/<triple>/<profile>.
    for profile in "$dir"/* "$dir"/*/*; do
        [ -d "$profile/.fingerprint" ] || continue
        # The builds none of whose files was read within the age, each
        # removed whole with its record (prune_builds.py) — never file by
        # file: a library left with its `.rmeta` and without its `.rlib`
        # was taken for built (2026-10-31).
        python3 -I "$here/prune_builds.py" "$profile" 2 "$age" >/dev/null || true
        for sub in deps examples; do
            [ -d "$profile/$sub" ] || continue
            find "$profile/$sub" -mindepth 1 -type d -empty -delete 2>/dev/null
        done
        # Incremental caches: a crate's whole folder when none of its files
        # was read within the age (never part of one).
        if [ -d "$profile/incremental" ]; then
            for crate in "$profile/incremental"/*; do
                [ -d "$crate" ] || continue
                if [ -z "$(find "$crate" -type f -atime -"$((age + 1))" -print -quit 2>/dev/null)" ]; then
                    rm -rf "$crate"
                fi
            done
        fi
    done
}

before=$(size_gb)
# Every profile: the last 2 builds of each crate kept, the older removed
# (decided 2026-10-29; tools/prune_builds.py).
for profile in "$dir"/* "$dir"/*/*; do
    [ -d "$profile/.fingerprint" ] || continue
    python3 -I "$here/prune_builds.py" "$profile" 2 >/dev/null || true
done
prune "$days"
if [ "$(size_gb)" -gt "$max_gb" ]; then
    prune 1
fi
# Again after the files removed by age: prune_builds.py also removes the
# records (`.fingerprint`) of the libraries now gone — without that, Cargo
# took a library removed by age (one read only by the doc tests, whose
# access time macOS hardly updates) for up to date and the doc tests
# failed, "can't find crate" (2026-10-31).
for profile in "$dir"/* "$dir"/*/*; do
    [ -d "$profile/.fingerprint" ] || continue
    python3 -I "$here/prune_builds.py" "$profile" 2 >/dev/null || true
done
if [ "$(size_gb)" -gt "$max_gb" ]; then
    rm -rf "$dir/debug"
fi
after=$(size_gb)
echo "prune-target: $dir ${before} GB -> ${after} GB"
