#!/bin/bash
# Builds the macOS disk image of OpenOHL on this Mac:
#
#   tools/package-macos.sh              build, then package
#   tools/package-macos.sh --no-build   package what the last run built
#   tools/package-macos.sh --python     with the Python console (the user
#                                       then needs the same Python installed)
#   tools/package-macos.sh --keep       keep the build folder afterwards
#   tools/package-macos.sh --universal  for Apple Silicon and Intel Macs in
#                                       one image (builds twice; needs the
#                                       Intel target once:
#                                       rustup target add x86_64-apple-darwin)
#
# Without --universal the image is for this Mac's processor only: it runs
# on every Mac with the same kind of processor (macOS 11 or later), not on
# the other kind.
#
# Writes into dist/ (git-ignored):
#   OpenOHL-<version>-macos-<arch>.dmg       OHL-Design.app, OHL-Structure.app,
#                                            OHL-Foundations.app and a link to
#                                            Applications
#   OpenOHL-<version>-macos-<arch>-cli.tar.gz  the ohl command line, examples
#
# Each application holds its programs (OHL-Design also OHL-Structure,
# OHL-Foundations and ohl, the other two each other, so they find them
# beside themselves), the shipped libraries, the
# examples, the bundled design-code plugins (plugins/codes), the manual (the built book, which Help and the windows' user
# guide buttons open: without the Design and Development parts, which it
# links in the public repository, its PNGs recompressed losslessly —
# tools/shipped_book.py), the licence and the notices of the software of
# others in it (tools/third_party.py); the programs stripped of their
# symbol tables (strip -x). Signed ad hoc only (no Apple
# developer certificate): on another Mac the first start needs
# right-click > Open, or System Settings > Privacy & Security > Open
# anyway. Say so in the release notes.
#
# It builds in target/package, apart from target/release, so a build
# started with `cargo run --release` is neither used nor replaced. A cold
# build takes about 10 to 15 minutes; the folder (several GB) is removed
# afterwards unless --keep.
#
# Needs what macOS and the Rust toolchain bring (cargo, sips, iconutil,
# codesign, hdiutil, strip, python3) and mdBook for the manual (cargo
# install mdbook).
set -euo pipefail

BUILD=1
PYTHON=0
KEEP=0
UNIVERSAL=0
for a in "$@"; do
    case "$a" in
        --no-build) BUILD=0 ;;
        --python) PYTHON=1 ;;
        --keep) KEEP=1 ;;
        --universal) UNIVERSAL=1 ;;
        -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $a (see --help)" >&2; exit 2 ;;
    esac
done

cd "$(dirname "$0")/.."
ROOT=$(pwd)
[ "$(uname -s)" = "Darwin" ] || { echo "this script runs on macOS" >&2; exit 2; }
if [ "$UNIVERSAL" = 1 ] && [ "$PYTHON" = 1 ]; then
    echo "--universal with --python: not offered (it would need a Python built for both processors)" >&2
    exit 2
fi
for t in cargo sips iconutil codesign hdiutil strip python3 mdbook; do
    command -v "$t" > /dev/null || {
        echo "missing tool: $t" >&2
        [ "$t" = mdbook ] && echo "  install it once: cargo install mdbook" >&2
        exit 2
    }
done

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ -n "$VERSION" ] || { echo "no version in Cargo.toml" >&2; exit 2; }
ARCH=$(uname -m)
[ "$UNIVERSAL" = 1 ] && ARCH=universal
BUILD_ID=$(git rev-parse --short=12 HEAD 2> /dev/null || echo unknown)
git diff --quiet HEAD 2> /dev/null || BUILD_ID="$BUILD_ID+changes"
TARGET="$ROOT/target/package"
BIN="$TARGET/release"
[ "$UNIVERSAL" = 1 ] && BIN="$TARGET/universal"
TRIPLES="aarch64-apple-darwin x86_64-apple-darwin"
DIST="$ROOT/dist"
NAME="OpenOHL-$VERSION-macos-$ARCH"
STAGE=$(mktemp -d "${TMPDIR:-/tmp}/openohl-package.XXXXXX")
trap 'rm -rf "$STAGE"' EXIT

echo "OpenOHL $VERSION ($BUILD_ID), $ARCH"

# Without this computer's folders in the programs and the plugins (where in
# the source an error was found names them, and with them the login name):
# the source is /openohl there, what lies elsewhere in the home folder ~.
SEP=$(printf '\037')
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~$SEP--remap-path-prefix=$ROOT=/openohl"

# Builds the four programs, for one processor (`--target …`) or this
# Mac's (no argument).
build() {
    if [ "$PYTHON" = 1 ]; then
        cargo build --release --locked --target-dir "$TARGET" "$@" -p ohl-app
    else
        cargo build --release --locked --target-dir "$TARGET" "$@" -p ohl-app --no-default-features
    fi
    cargo build --release --locked --target-dir "$TARGET" "$@" -p ohl-structure-app \
        -p ohl-foundation-app -p ohl-cli
}

if [ "$BUILD" = 1 ] && [ "$UNIVERSAL" = 1 ]; then
    for t in $TRIPLES; do
        rustup target list --installed 2> /dev/null | grep -qx "$t" || {
            echo "the build target $t is not installed: rustup target add $t" >&2
            exit 2
        }
    done
    for t in $TRIPLES; do
        echo "building for $t (a cold build takes 10 to 15 minutes)…"
        build --target "$t"
    done
    # One program for both processors from the two builds.
    mkdir -p "$BIN"
    for b in ohl-design ohl-structure ohl-foundations ohl; do
        /usr/bin/lipo -create -output "$BIN/$b" \
            "$TARGET/aarch64-apple-darwin/release/$b" "$TARGET/x86_64-apple-darwin/release/$b"
    done
elif [ "$BUILD" = 1 ]; then
    echo "building (a cold build takes 10 to 15 minutes)…"
    build
fi
for b in ohl-design ohl-structure ohl-foundations ohl; do
    [ -x "$BIN/$b" ] || { echo "not built: $BIN/$b (run without --no-build)" >&2; exit 1; }
done

# The design codes bundled as plugins (2026-11-18: SIA 263:2013 and ASCE
# 10-97, the default), built
# for WebAssembly and shipped as plugins/codes/<name> (the manifest and
# its entry file, at the path the manifest names): the programs find them
# there beside themselves before any of the user's, and say at start when
# one does not load (never another code in its place).
BUNDLED_PLUGINS="asce10 sia263"
rustup target list --installed 2> /dev/null | grep -qx wasm32-wasip2 || {
    echo "the WebAssembly target is not installed: rustup target add wasm32-wasip2" >&2
    exit 2
}
PLUGINS="$STAGE/plugins"
for p in $BUNDLED_PLUGINS; do
    if [ "$BUILD" = 1 ]; then
        (cd "plugins/codes/$p" && env -u CARGO_TARGET_DIR cargo build --release --locked --target wasm32-wasip2)
    fi
    entry=$(sed -n 's/^entry = "\(.*\)"/\1/p' "plugins/codes/$p/ohl-plugin.toml")
    [ -f "plugins/codes/$p/$entry" ] || { echo "not built: plugins/codes/$p/$entry" >&2; exit 1; }
    mkdir -p "$PLUGINS/codes/$p/$(dirname "$entry")"
    cp "plugins/codes/$p/ohl-plugin.toml" "$PLUGINS/codes/$p/"
    cp "plugins/codes/$p/$entry" "$PLUGINS/codes/$p/$entry"
    # The foundation parts it offers (OHL-Foundations, Foundation parts).
    find "plugins/codes/$p" -maxdepth 1 -name '*.ohlfparts' -exec cp {} "$PLUGINS/codes/$p/" \;
done

# The manual as the applications open it (Help, the windows' user guide
# buttons): the book built, offline, from the sources as shipped (decided
# 2026-12-09, the applications' size: without the parts Design and
# Development, linked in the public repository instead; the PNGs
# recompressed losslessly, the repository's images unchanged).
BOOK="$STAGE/book"
echo "building the manual…"
python3 -I tools/shipped_book.py "$STAGE/booksrc" --png
mdbook build "$STAGE/booksrc" -d "$BOOK" > "$STAGE/mdbook.log" 2>&1 || { cat "$STAGE/mdbook.log" >&2; exit 1; }
# Every formula as it is written, before the manual is shipped.
python3 -I tools/check_formulas.py "$BOOK" "$STAGE/booksrc/docs"

# The licences of what is in the packages of others: each library, font and
# script, from their sources as cargo keeps them.
NOTICES="$STAGE/THIRD-PARTY-NOTICES.txt"
SYSTEMS="--target $(rustc -vV | sed -n 's/^host: //p')"
[ "$UNIVERSAL" = 1 ] && SYSTEMS=$(printf -- '--target %s ' $TRIPLES)
[ "$PYTHON" = 1 ] && SYSTEMS="$SYSTEMS --python"
# shellcheck disable=SC2086 # several words
python3 -I tools/third_party.py "$NOTICES" $SYSTEMS --book "$BOOK"

# Signs ad hoc, without the note that the linker's own signature is
# replaced.
sign() {
    codesign --force --sign - "$1" 2> "$STAGE/codesign.log" || {
        cat "$STAGE/codesign.log" >&2
        exit 1
    }
}

# An .icns from an application icon (SVG): every size macOS asks for.
icns() { # svg out.icns
    local set="$STAGE/$(basename "$2" .icns).iconset"
    mkdir -p "$set"
    for s in 16 32 128 256 512; do
        sips -s format png -z "$s" "$s" "$1" --out "$set/icon_${s}x${s}.png" > /dev/null
        local d=$((s * 2))
        sips -s format png -z "$d" "$d" "$1" --out "$set/icon_${s}x${s}@2x.png" > /dev/null
    done
    iconutil -c icns "$set" -o "$2"
}

# An application bundle: its name, its identifier, its main program, its
# icon, then the other programs it holds.
bundle() { # "OHL-Design" org.openohl.design ohl-design icon.svg [more programs…]
    local name="$1" app="$STAGE/dmg/$1.app" id="$2" main="$3" icon="$4"
    shift 4
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    for b in "$main" "$@"; do
        cp "$BIN/$b" "$app/Contents/MacOS/"
        # The symbol tables out (2026-12-09: a sixth of the size; a panic's
        # backtrace then names no functions).
        strip -x "$app/Contents/MacOS/$b"
    done
    icns "$icon" "$app/Contents/Resources/icon.icns"
    # What the programs look for beside themselves (libraries, examples,
    # the manual): kept in Resources, linked from MacOS where they look.
    # The manual's Markdown sources only without the built book (the
    # programs read them only then; 2026-12-09: no longer shipped beside
    # it, 43 MB a bundle).
    cp -R libraries examples "$app/Contents/Resources/"
    cp -R "$PLUGINS" "$app/Contents/Resources/plugins"
    local shared="libraries examples book plugins $(basename "$NOTICES")"
    if [ -d "$BOOK" ]; then
        cp -R "$BOOK" "$app/Contents/Resources/book"
    else
        mkdir -p "$app/Contents/Resources/docs"
        cp -R docs/user-guide docs/tutorial docs/theory docs/images "$app/Contents/Resources/docs/"
        shared="libraries examples docs plugins $(basename "$NOTICES")"
    fi
    cp LICENSE "$NOTICES" "$app/Contents/Resources/"
    for d in $shared; do
        ln -s "../Resources/$d" "$app/Contents/MacOS/$d"
    done
    cat > "$app/Contents/Info.plist" << EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$name</string>
    <key>CFBundleDisplayName</key><string>$name</string>
    <key>CFBundleIdentifier</key><string>$id</string>
    <key>CFBundleExecutable</key><string>$main</string>
    <key>CFBundleIconFile</key><string>icon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$BUILD_ID</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
</dict>
</plist>
EOF
    # Ad hoc: no certificate; the other programs first, then the bundle
    # (which signs its main program).
    for b in "$@"; do
        sign "$app/Contents/MacOS/$b"
    done
    sign "$app"
    codesign --verify --strict "$app"
}

mkdir -p "$STAGE/dmg" "$DIST"
bundle "OHL-Design" org.openohl.design ohl-design assets/brand/ohl-design-icon.svg ohl-structure ohl-foundations ohl
bundle "OHL-Structure" org.openohl.structure ohl-structure assets/brand/ohl-structure-icon.svg ohl-foundations
bundle "OHL-Foundations" org.openohl.foundations ohl-foundations assets/brand/ohl-foundations-icon.svg ohl-structure
ln -s /Applications "$STAGE/dmg/Applications"

# The command line on its own, with the examples.
CLI="$STAGE/$NAME-cli"
mkdir -p "$CLI"
cp "$BIN/ohl" LICENSE "$NOTICES" README.md "$CLI/"
strip -x "$CLI/ohl"
cp -R examples libraries "$CLI/"
cp -R "$PLUGINS" "$CLI/plugins"
sign "$CLI/ohl"

# Nothing of this computer's folders goes out.
if grep -r -l -a -F "$HOME/" "$STAGE/dmg" "$CLI" > "$STAGE/names.txt"; then
    echo "these files name this computer's home folder; nothing is written:" >&2
    sed "s#^$STAGE/##" "$STAGE/names.txt" >&2
    exit 1
fi
rm -f "$DIST/$NAME.dmg"
hdiutil create -quiet -volname "OpenOHL $VERSION" -srcfolder "$STAGE/dmg" -format UDZO "$DIST/$NAME.dmg"
tar -czf "$DIST/$NAME-cli.tar.gz" -C "$STAGE" "$NAME-cli"

if [ "$BUILD" = 1 ] && [ "$KEEP" = 0 ]; then
    rm -rf "$TARGET"
fi

echo
echo "written:"
ls -lh "$DIST/$NAME.dmg" "$DIST/$NAME-cli.tar.gz" | awk '{print "  " $5 "  " $9}'
echo "unsigned (ad hoc): on another Mac the first start needs right-click > Open."
