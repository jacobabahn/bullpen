#!/bin/sh
# Build bullpen (it needs Blood; with --rust, cargo) and link it into ~/.local/bin (or $BIN_DIR).
set -eu
here=$(cd "$(dirname "$0")" && pwd)

# bin/bullpen runs target/bullpen, which runs target/bullpen-board. bullpen
# rebuilds them by itself when their source changes (`bullpen up`, and an accept in
# this checkout).
# Blood as every build of bullpen finds it (bin/bullpen-blood): the version that
# blood/package.lock names; when it isn't installed, it says how to install it.
rust="" made=blood
case ${1-} in
    "") ;;
    --rust) rust=1 made=release ;;
    *) echo "usage: install.sh [--rust]" >&2; exit 2 ;;
esac
mkdir -p "$here/target"
log=$here/target/install.log

# Build bullpen's command line, its output shown and kept in $log.
build_cli() {
    {
        if [ -n "$rust" ]; then
            "$here/bin/bullpen-cargo" build --release --manifest-path "$here/Cargo.toml" -p bullpen-cli 2>&1
        else
            "$here/blood/build" bullpen 2>&1
        fi
        echo $? >"$log.status"; } | tee "$log"
    [ "$(cat "$log.status")" = 0 ]
}

# `bullpen build` is the command line's own, so the command line is built here first,
# every time: whatever state the build is in (missing, older than its source, a build that
# failed, one whose commands moved since), this puts one built from the source as it is there.
build_cli || { echo "install.sh: bullpen wasn't built (see above; log: $log)" >&2; exit 1; }
rm -f "$log.status"
cp "$here/target/$made/bullpen" "$here/target/.bullpen.install"
mv "$here/target/.bullpen.install" "$here/target/bullpen"
# then every program, with their stamps
"$here/bin/bullpen" build || { echo "install.sh: bullpen wasn't built (see above)" >&2; exit 1; }

dir=${BIN_DIR:-$HOME/.local/bin}
mkdir -p "$dir"
ln -sf "$here/target/bullpen" "$dir/bullpen"
echo "linked $dir/bullpen -> $here/target/bullpen"
command -v rex >/dev/null || echo "note: rex isn't on PATH"
command -v gh >/dev/null || echo "note: gh isn't on PATH (needed to open pull requests)"
