#!/bin/zsh
# Double-click (macOS) to build and start OHL-Design, the line application of
# OpenOHL, on its start page: then File > New project or Open. The first
# start after a code change compiles for about a minute; later starts take a
# few seconds. (Formerly "Start OLS CAD.command".)

cd "${0:A:h}" || exit 1
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

echo "Building and starting OHL-Design…"
# The applications from the same code: Edit… on a structure starts the
# structure application (ohl-structure), Open in OHL-Foundations… the
# foundations (ohl-foundations): both must be next to ohl-design.
cargo build --release -p ohl-app -p ohl-structure-app -p ohl-foundation-app && { sh tools/prune-target.sh target >/dev/null; cargo run --release -p ohl-app --bin ohl-design; }
rc=$?

if [ $rc -ne 0 ]; then
    echo
    echo "OHL-Design stopped with an error (exit code $rc) — see the messages above."
    read -k 1 "?Press any key to close this window."
fi
