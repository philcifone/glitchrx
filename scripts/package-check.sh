#!/usr/bin/env bash
# Build and test HEAD the way the package does (`just package-check`):
# from a clean `git archive`, with the PKGBUILD's own prepare, build and
# check steps, so there is no second copy of them to fall behind. It
# catches a test that needs a file git does not have (which failed
# 0.10.1's package) and a Cargo.lock that does not match (--frozen).
#
# Only what is committed is checked. Run it before tagging a release; CI
# runs it on every push to main. Works in target/package-check, where the
# compiled dependencies are kept, so a second run is much quicker.
#
#   scripts/package-check.sh [STEP...]    (default: prepare build check)
set -euo pipefail
cd "$(dirname "$0")/.."

steps=("$@")
[ $# -gt 0 ] || steps=(prepare build check)
work=$PWD/target/package-check
srcdir=$work/src

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "note: uncommitted changes are not part of this check"
fi

# shellcheck source=/dev/null
source packaging/aur/PKGBUILD
# The version HEAD says it is, not the last one packaged.
pkgver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
top=$srcdir/$pkgbase-$pkgver

echo "==> $pkgbase $pkgver at $(git rev-parse --short HEAD), in $top"
rm -rf "$srcdir"
mkdir -p "$top" "$work/build"
# -m: files dated now, not by their commit, or cargo could take a build of
# another commit for this one's.
git archive HEAD | tar -xm -C "$top"
ln -s "$work/build" "$top/target"

for step in "${steps[@]}"; do
    echo "==> $step"
    # As makepkg runs them: each from srcdir, stopping at the first failure.
    (cd "$srcdir" && "$step")
done
echo "==> the package builds and passes its tests"
