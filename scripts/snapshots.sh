#!/usr/bin/env bash
# Renders the app headless: every scene as a PNG, plus a recorded typing session replayed
# through to its results screen. Used by CI and handy for reviewing a visual change.
#
#   scripts/snapshots.sh [OUT_DIR]      (default: target/snapshots)
#
# Needs a debug build (`cargo build -p runetype`); set RUNETYPE_BIN to use another binary.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-target/snapshots}
bin=${RUNETYPE_BIN:-target/debug/runetype}
[[ -x $bin ]] || cargo build -p runetype
mkdir -p "$out"

"$bin" --snap "$out/home.png" --scale 2
for scene in $("$bin" --list-scenes | tr ' ' '\n' | grep -v '^default$'); do
    "$bin" --scene "$scene" --snap "$out/$scene.png" --at 2.0 --scale 2
done
# The recorded session: mid-test, then the results it produced.
"$bin" --scene scripted --script crates/app/scripts/session.json --snap "$out/session-typing.png" --at 1.8 --scale 2
"$bin" --scene scripted --script crates/app/scripts/session.json --snap "$out/session-results.png" --at mark:results+1.5 --scale 2
"$bin" --scene scripted --script crates/app/scripts/session.json --tree "$out/session-results.json" --at mark:results+1.5
# The replayed session must have reached the results screen with a clean run.
grep -q '"result-wpm"' "$out/session-results.json" || { echo "the scripted session did not reach the results screen" >&2; exit 1; }
echo "Snapshots in $out"
