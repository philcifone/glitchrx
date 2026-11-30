#!/usr/bin/env bash
# The gate: formatting, lints (warnings are errors), and the full test suite.
# Must pass before any work is called done.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "==> cargo fmt --check"
cargo fmt --all --check

echo "==> cargo clippy"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> cargo test"
cargo test --workspace

# Dependencies with published security advisories (RustSec), when
# cargo-audit is installed (`sudo pacman -S cargo-audit`, or `cargo install
# cargo-audit`). A vulnerability fails the gate; warnings such as
# "unmaintained" or "yanked" are printed but do not. It fetches the
# advisory database, so it needs the network: a development check only,
# the app itself still makes no network calls.
if cargo audit --version >/dev/null 2>&1; then
    echo "==> cargo audit"
    cargo audit
else
    echo "==> cargo audit: skipped (install it with \`sudo pacman -S cargo-audit\`)"
fi

# The web GUI is checked when its dependencies are installed (`just web`).
# A Rust-only checkout still passes the gate: the server then embeds a
# placeholder page instead of the GUI.
if [ -d web/node_modules ]; then
    echo "==> web: svelte-check"
    (cd web && npm run --silent check)
    echo "==> web: unit tests"
    (cd web && npm test --silent)
else
    echo "==> web: skipped (run \`just web\` to install and build the GUI)"
fi

# The docs and showcase site, likewise when installed (`just site`).
if [ -d site/node_modules ]; then
    echo "==> site: astro check"
    (cd site && npx --no-install astro check)
else
    echo "==> site: skipped (run \`just site\` to install and build it)"
fi

echo "==> gate passed"
