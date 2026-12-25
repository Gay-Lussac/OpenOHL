#!/bin/sh
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
#
# Looks for private names in what a push would publish: a step of
# tools/check.sh, which says where the expressions are.
#
#   sh tools/scan-private.sh BASE EXPRESSIONS WORK
#
# Run in the checkout. EXPRESSIONS: the folder with scan.txt (what must not
# appear) and, if any, scan-ok.txt (lines to let through). WORK: a folder for
# its files. A push publishes every commit, not only the last state
# (2026-12-24: a name added in one commit and taken out in a later one got
# through), so these are searched:
#
# - every line each commit of BASE..HEAD adds (of a merge: what it changes
#   beside its parents), its message, its author and committer with their
#   addresses, and the names of the files it adds or renames;
# - the changes not committed, the new files, the names of all files.
#
# A line a commit only takes out was public before and is not searched.
# A hit is one line: the commit, the file, and the words found.
set -e
BASE=$1
WORDS=$2
WORK=$3
failed() {
    echo "scan-FAILED ($1)"
    exit 1
}
# The expressions of a file as one ("": it has none).
one() {
    [ ! -f "$1" ] || { grep -v '^#' "$1" || true; } | { grep -v '^$' || true; } | paste -sd '|' -
}
PAT=$(one "$WORDS/scan.txt")
[ -n "$PAT" ] || failed "no expression in $WORDS/scan.txt"
OK=$(one "$WORDS/scan-ok.txt")
# (No line searched is empty.)
OK=${OK:-^$}
# Tried by themselves: in the pipes below an expression that does not read
# would find nothing, and pass.
for e in "$PAT" "$OK"; do
    CODE=0
    echo | grep -E "$e" > /dev/null || CODE=$?
    [ "$CODE" -le 1 ] || failed "an expression of $WORDS does not read"
done

# `git log -p` and `git diff`, whatever the user's settings.
diffs() {
    CMD=$1
    shift
    git -c core.quotePath=false -c diff.renames=true -c log.showSignature=false \
        "$CMD" --no-color --no-ext-diff --no-textconv --src-prefix=a/ --dst-prefix=b/ \
        --unified=0 "$@"
}
LOG="$WORK/check-scan.log"
{
    diffs log -p --diff-merges=remerge \
        --format='%x01%h%n%x03%an <%ae>%n%x04%cn <%ce>%n%B%n%x02' "$BASE..HEAD" \
        && printf '\001not committed\n\002\n' && diffs diff HEAD
} > "$LOG" || failed "no changes from $BASE"
# Files: those a commit adds or renames, also when a later one takes them
# out again; then all there are now, new ones too.
{
    git -c core.quotePath=false -c diff.renames=true -c log.showSignature=false \
        log --diff-merges=remerge --diff-filter=AR --name-only \
        --format='%x01%h' "$BASE..HEAD" \
        && printf '\001\n' && git -c core.quotePath=false ls-files --cached --others --exclude-standard
} > "$LOG.names" || failed "no names of files"

# What is searched, a line each beginning with "+", and where each line is
# from: two files line by line, so that no expression meets the hash of a
# commit. (LC_ALL=C: bytes that are no UTF-8 stop no awk.)
TEXT="$WORK/check-scan.text"
FROM="$WORK/check-scan.from"
LC_ALL=C awk -v text="$TEXT" -v from="$FROM" '
    function put(where, what) { print what > text; print where > from }
    BEGIN { printf "" > text; printf "" > from }
    # In a hunk as many lines as its head says, whatever they begin with.
    left > 0 && /^\+/ { left--; put(commit " " file, $0); next }
    left > 0 && /^-/ { left--; next }
    message && /^\002/ { message = 0; next }
    message && /^\003/ { put(commit " (its author)", "+" substr($0, 2)); next }
    message && /^\004/ { put(commit " (its committer)", "+" substr($0, 2)); next }
    message { put(commit " (its message)", "+" $0); next }
    /^\001/ { commit = substr($0, 2); message = 1; next }
    /^\+\+\+ / { file = substr($0, 7); sub(/\t$/, "", file); next }
    /^@@ / {
        n = split($2, a, ","); m = split($3, b, ",")
        left = (n > 1 ? a[2] : 1) + (m > 1 ? b[2] : 1)
    }
' "$LOG" || failed "the changes do not read"
LC_ALL=C awk -v text="$TEXT" -v from="$FROM" '
    /^\001/ { commit = substr($0, 2); if (commit != "") commit = commit " "; next }
    /./ { print "+" $0 >> text; print commit $0 " (its name)" >> from }
' "$LOG.names" || failed "the names do not read"
# New files not yet added are searched whole.
git -c core.quotePath=false ls-files --others --exclude-standard | while IFS= read -r f; do
    [ ! -f "$f" ] || LC_ALL=C tr '\000' '\n' < "$f" | F="$f" LC_ALL=C awk -v text="$TEXT" -v from="$FROM" '
        { print "+" $0 >> text; print "new " ENVIRON["F"] >> from }'
done

# (printf, not echo: a line found may hold \n, which sh's echo breaks.)
HITS=$(grep -a -n -i -E "$PAT" "$TEXT" | grep -a -v -E "$OK" || true)
[ -n "$HITS" ] || exit 0
printf '%s\n' "$HITS" | head -200 | while IFS= read -r h; do
    WORDS=$(printf '%s\n' "${h#*:}" | grep -a -o -i -E "$PAT" | sort -u | paste -sd ' ' - | cut -c 1-60)
    echo "$(sed -n "${h%%:*}p" "$FROM"): $WORDS"
done | uniq | head -20
failed "$(printf '%s\n' "$HITS" | wc -l | tr -d ' ') lines with a private name"
