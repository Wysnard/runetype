#!/usr/bin/env bash
# Runs what CI's lint and test jobs run, in the same order: formatting, clippy, then every
# test in the workspace. Run it before pushing: what fails here fails there too.
#
#   scripts/check.sh               fmt check, clippy, tests
#   scripts/check.sh --fix         format the code instead of checking it, then clippy and tests
#   scripts/check.sh --snapshots   also render every scene headless (scripts/snapshots.sh)
#
# The Rune pin check (`rune check --pins-only`) needs Rune's CLI and is left to CI.
set -euo pipefail
cd "$(dirname "$0")/.."

fix=false
snapshots=false
for arg in "$@"; do
    case $arg in
        --fix) fix=true ;;
        --snapshots) snapshots=true ;;
        -h | --help) sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "check.sh: unknown option $arg (try --help)" >&2; exit 2 ;;
    esac
done

# CI sets this for every job. .cargo/config.toml covers what cargo starts; the snapshots
# run the binary directly, so it is set here too.
export RUNE_SYSTEM_FONTS=${RUNE_SYSTEM_FONTS:-off}

if $fix; then
    cargo fmt --all
else
    cargo fmt --all --check
fi
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
if $snapshots; then
    # snapshots.sh builds only when there is no binary yet, so build first: a stale one would
    # render the code as it was.
    cargo build -p typhra --locked
    scripts/snapshots.sh
fi
echo "All checks passed"
