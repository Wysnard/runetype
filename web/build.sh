#!/usr/bin/env bash
# Builds the browser app into a static folder (default: dist/) that any HTTPS host can serve.
#
#   web/build.sh [--out DIR] [--dev] [--opt]
#
# Needs the wasm target (rust-toolchain.toml installs it) and `wasm-bindgen` at the exact
# version in Cargo.lock. `--opt` also runs `wasm-opt -Oz` (binaryen) for a download about a
# tenth smaller. It is opt-in because an old binaryen (Ubuntu 24.04 ships one) rewrites the
# module's reference-type table into something browsers reject at start-up; if you use it,
# run scripts/web-smoke.py on the result.
# Adapted from Rune's scripts/web-build.sh for this workspace.
set -euo pipefail
cd "$(dirname "$0")/.."

out=dist
dev=false
opt=false
while (($#)); do
    case "$1" in
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --dev) dev=true; shift ;;
        --opt) opt=true; shift ;;
        -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done

version=$(python3 -c 'import sys,tomllib; print(next(p["version"] for p in tomllib.load(open("Cargo.lock","rb"))["package"] if p["name"]=="wasm-bindgen"))')
if ! command -v wasm-bindgen >/dev/null || [[ $(wasm-bindgen --version) != "wasm-bindgen $version" ]]; then
    echo "wasm-bindgen $version is required (it must match Cargo.lock). Install it with:" >&2
    echo "  cargo install wasm-bindgen-cli --version $version --locked" >&2
    exit 2
fi

if $dev; then
    profile=dev
    dir=debug
    build=()
else
    profile=web
    dir=web
    build=(--profile web)
    # Panic messages carry source paths; keep the builder's home folder out of a public wasm.
    export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/home --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
fi

start=$SECONDS
cargo build -p typhra --lib --target wasm32-unknown-unknown ${build[@]+"${build[@]}"}
target=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
artifact="$target/wasm32-unknown-unknown/$dir/typhra.wasm"

# Stage beside the output and move into place, so a page loading mid-build never gets
# app.js and app_bg.wasm from different builds.
next="$out/.next"
rm -rf "$next"
mkdir -p "$next"
bindgen=(--target web --out-dir "$next" --out-name app)
$dev || bindgen+=(--remove-name-section)
wasm-bindgen "${bindgen[@]}" "$artifact"

if ! $dev && $opt; then
    if command -v wasm-opt >/dev/null; then
        wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types \
            --enable-exception-handling "$next/app_bg.wasm" -o "$next/app_bg.opt.wasm"
        mv "$next/app_bg.opt.wasm" "$next/app_bg.wasm"
    else
        echo "--opt needs wasm-opt (binaryen) on PATH" >&2
        exit 2
    fi
fi

# Rune embeds Inter cut down to common scripts and fetches the full faces from beside app.js
# once the first frame is up. They live in the pinned rune checkout's assets.
faces=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown | python3 -c '
import json, os, sys
m = json.load(sys.stdin)
rune = next(p for p in m["packages"] if p["name"] == "rune")
print(os.path.join(os.path.dirname(rune["manifest_path"]), "assets", "web"))')
for face in Inter-Regular.ttf Inter-Medium.ttf Inter-SemiBold.ttf; do
    if [[ -f "$faces/$face" ]]; then cp "$faces/$face" "$next/"; else echo "note: $faces/$face not found; the embedded subset will be used" >&2; fi
done

# The page shows how much of the app has downloaded, in the saved theme's colours, and starts
# warming the browser cache for the saved theme's font while the wasm downloads. All three need
# facts only the build has: the wasm's final size, and the colours and font of each bundled theme.
python3 - "$next" <<'PY'
import json, pathlib, sys
out = pathlib.Path(sys.argv[1])
themes = {}
theme_fonts = {}
for path in sorted(pathlib.Path("assets/themes").glob("*.json")):
    theme = json.loads(path.read_text())
    colours = theme[theme["appearance"]]
    themes[theme["id"]] = [colours[name] for name in ("bg", "text", "sub", "accent")]
    if "font" in theme:
        theme_fonts[theme["id"]] = theme["font"]
page = pathlib.Path("web/index.html").read_text()
for marker, value in (("{/*themes*/}", json.dumps(themes, separators=(",", ":"))),
                      ("{/*theme-fonts*/}", json.dumps(theme_fonts, separators=(",", ":"))),
                      ("/*wasm-bytes*/0", str((out / "app_bg.wasm").stat().st_size))):
    if page.count(marker) != 1:
        sys.exit(f"web/index.html should contain {marker} exactly once")
    page = page.replace(marker, value)
(out / "index.html").write_text(page)
PY
# GitHub Pages runs Jekyll by default, which would drop files it doesn't know; this turns it off.
touch "$next/.nojekyll"

for entry in "$next"/* "$next"/.nojekyll; do
    # A directory from an earlier build (wasm-bindgen's snippets) is replaced whole.
    [[ -d $entry ]] && rm -rf "${out:?}/$(basename "$entry")"
    mv -f "$entry" "$out/"
done
rmdir "$next"

python3 -c 'import gzip,pathlib,sys; p=pathlib.Path(sys.argv[1]); b=p.read_bytes(); print(f"{p}: {len(b):,} bytes raw, {len(gzip.compress(b,mtime=0)):,} bytes gzip")' "$out/app_bg.wasm"
echo "Built ($profile) in $((SECONDS - start)) s. Serve it with: python3 -m http.server 8000 -d $out"
