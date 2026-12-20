#!/usr/bin/env bash
# The gate: formatting, lints (warnings are errors), and the full test suite.
# Must pass before any work is called done.
#
# Quiet by default: one line per step, and the full output only of a step
# that fails (it keeps an agent's context, and the terminal, short).
# VERBOSE=1 prints everything as it runs.
set -euo pipefail
cd "$(dirname "$0")/.."

# step NAME CMD...: run CMD, print "ok" or its captured output on failure.
step() {
    local name=$1
    shift
    if [ -n "${VERBOSE:-}" ]; then
        echo "==> $name"
        "$@"
        return
    fi
    printf '==> %s ... ' "$name"
    local out
    if out=$("$@" 2>&1); then
        echo ok
        LAST_OUT=$out
    else
        echo FAILED
        echo "$out"
        exit 1
    fi
}
LAST_OUT=

step "cargo fmt --check" cargo fmt --all --check
step "cargo clippy" cargo clippy --workspace --all-targets -- -D warnings
step "cargo test" cargo test --workspace
# The total of passed tests, summed over every test binary.
if [ -z "${VERBOSE:-}" ]; then
    echo "    $(echo "$LAST_OUT" | awk '/^test result:/ {n += $4} END {print n}') tests passed"
fi

# Dependencies with published security advisories (RustSec), when
# cargo-audit is installed (`sudo pacman -S cargo-audit`, or `cargo install
# cargo-audit`). A vulnerability fails the gate; warnings such as
# "unmaintained" or "yanked" are printed but do not. It fetches the
# advisory database, so it needs the network: a development check only,
# the app itself still makes no network calls.
if cargo audit --version >/dev/null 2>&1; then
    step "cargo audit" cargo audit
else
    echo "==> cargo audit: skipped (install it with \`sudo pacman -S cargo-audit\`)"
fi

# The web GUI is checked when its dependencies are installed (`just web`).
# A Rust-only checkout still passes the gate: the server then embeds a
# placeholder page instead of the GUI.
if [ -d web/node_modules ]; then
    step "web: svelte-check" bash -c 'cd web && npm run --silent check'
    step "web: unit tests" bash -c 'cd web && npm test --silent'
else
    echo "==> web: skipped (run \`just web\` to install and build the GUI)"
fi

# rx-ui, the family's shared web package (photoRx's
# docs/briefs/zoom-prefetch.md), as photoRx's gate: a branch changing it
# may link the working copy, but only a tag merges, since CI and the
# package build have no ../../rx-ui.
if grep -q '"rx-ui": "file:' web/package.json; then
    echo "==> rx-ui: WARNING linked from ../../rx-ui; tag it and pin the tag before merging"
fi
# A tag is pinned as its https tarball, not as a git dependency: npm 12
# refuses git dependencies (EALLOWGIT) and npm writes them as git+ssh,
# which CI cannot fetch; the tarball is allowed by web/.npmrc
# (allow-remote=root). photoRx 0.17.0's release build failed on this.
if grep -Eq '"rx-ui": "(github:|git)' web/package.json; then
    echo "==> rx-ui: WARNING pinned as a git dependency; pin the tag's tarball (https://github.com/philcifone/rx-ui/archive/refs/tags/vX.Y.Z.tar.gz)"
fi

# The docs and showcase site, likewise when installed (`just site`).
if [ -d site/node_modules ]; then
    step "site: astro check" bash -c 'cd site && npx --no-install astro check'
else
    echo "==> site: skipped (run \`just site\` to install and build it)"
fi

echo "==> gate passed"
