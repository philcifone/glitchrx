#!/usr/bin/env bash
# Fuzz one file reader (fuzz/fuzz_targets/TARGET.rs) for some minutes, on
# one core at the lowest priority, so anything else comes first.
#
#   scripts/fuzz.sh TARGET [MINUTES]     (default: 15)
#
# Needs `rustup toolchain install nightly` and `cargo install cargo-fuzz`.
# A crash, a hang or a runaway allocation is saved in fuzz/artifacts/TARGET:
# fix it, and make that file a regression test.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:?usage: scripts/fuzz.sh TARGET [MINUTES]}
minutes=${2:-15}
corpus=fuzz/corpus/$target
mkdir -p "$corpus"

# Where to start from: the target's own small files (fuzz/seeds/TARGET),
# and the test fixtures.
seed() {
    local f
    for f in "$@"; do
        [ -f "$f" ] || continue
        [ -f "$corpus/seed-$(basename "$f")" ] || cp "$f" "$corpus/seed-$(basename "$f")"
    done
}
seed "fuzz/seeds/$target"/*
case $target in
decode) seed tests/fixtures/*.{jpg,png,tif} ;;
peek) seed tests/fixtures/*.tif ;;
project) seed tests/fixtures/*.glrx ;;
esac

# Several seconds on one input is a hang; 2 GB for one is a header lying
# about its size. RAYON_NUM_THREADS keeps the reader itself to one core too.
export RAYON_NUM_THREADS=1
exec nice -n 19 cargo +nightly fuzz run "$target" -- \
    -max_total_time="${FUZZ_SECONDS:-$((minutes * 60))}" \
    -timeout=10 -rss_limit_mb=2048 -max_len=524288
