#!/bin/sh
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
#
# Runs tests with a temporary folder of their own and says what they left in
# it (2026-12-28: some 56 000 folders, 3.6 GB, had come together in the
# system's, although each test is to remove its own). The folder goes at the
# end, however the run ends, so that nothing stays in any case.
#
#   sh tools/own-temp.sh COMMAND…
#   sh tools/own-temp.sh cargo nextest run -p ohl-app
#
# The status: the command's; 1 when it passed and left something, said in
# lines "left behind: NAME". What to do then: tools/test_temp_dirs.rs.
# tools/check.sh runs every test this way.
set -u
[ $# -gt 0 ] || { echo "sh tools/own-temp.sh COMMAND…"; exit 2; }
OWN=$(mktemp -d "${TMPDIR:-/tmp}/ohl-tests-XXXXXX") || exit 2

# A PostgreSQL of the tests still running there (a test killed) is stopped
# first: its number is in its own folder.
clean() {
    for p in "$OWN"/ohl-pg-tests/*/data/postmaster.pid; do
        [ -f "$p" ] || continue
        kill -INT "$(head -1 "$p")" 2> /dev/null
        n=0
        while [ -f "$p" ] && [ $n -lt 20 ]; do
            sleep 1
            n=$((n + 1))
        done
    done
    rm -rf "${OWN:?}"
}
trap clean EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

TMPDIR="$OWN/" "$@"
STATUS=$?

# Let through:
# - ohl-pg-tests/*.lock: the locks of the tests' PostgreSQL, which stay (one
#   removed while another test waits for it would let two in);
# - ohl-plugins-*-classes: one test of ohl-plugins, whose crate is not
#   changed without a decision (an empty folder a run).
LEFT=0
for f in "$OWN"/* "$OWN"/.[!.]* "$OWN"/ohl-pg-tests/*; do
    [ -e "$f" ] || [ -L "$f" ] || continue
    case "${f#"$OWN"/}" in
    ohl-pg-tests | ohl-pg-tests/*.lock | ohl-plugins-*-classes) continue ;;
    esac
    LEFT=$((LEFT + 1))
    [ $LEFT -le 40 ] && echo "left behind: ${f#"$OWN"/} ($(find "$f" -type f | wc -l | tr -d ' ') files)"
done
if [ $LEFT -gt 0 ]; then
    echo "left behind: $LEFT in all (removed now with the run's own temporary folder)"
    [ $STATUS -eq 0 ] && STATUS=1
fi
exit $STATUS
