# Command runner recipes. Install `just` with your package manager,
# or call scripts/check.sh directly.

# Format check, clippy (warnings denied), tests.
check:
    scripts/check.sh

# Build and test HEAD the way the package does, before tagging a release.
package-check:
    scripts/package-check.sh

# Whether this commit can be tagged: versions, CHANGELOG, pins, and after the
# push, CI and a trial release build. Changes nothing.
release-check:
    scripts/release-check.sh

# Feed one file reader mangled files for some minutes, on one core at the
# lowest priority: `just fuzz decode 15` (decode, peek, project, setlist).
# Needs nightly Rust and cargo-fuzz.
fuzz target minutes="15":
    scripts/fuzz.sh {{target}} {{minutes}}

# Release build of the glitchrx binary (target/release/glitchrx).
build:
    cargo build --release -p glitchrx-cli

# Regenerate the committed test fixtures. Only needed when the fixture set changes.
fixtures:
    cargo run -p gen-fixtures -- tests/fixtures

# Download the raw photos the raw tests use (0.7.0): the same three files
# as photoRx's rx-raw (CC0, raw.pixls.us; about 68 MB, gitignored; see
# tests/raw/README.md). Without them those tests say "skipped".
raw-fixtures:
    #!/usr/bin/env bash
    set -euo pipefail
    cd tests/raw
    get() {
        [ -f "$2" ] && echo "$3  $2" | sha256sum --check --status && return
        curl -fsSL -o "$2.part" "$1"
        echo "$3  $2.part" | sha256sum --check --quiet
        mv "$2.part" "$2"
    }
    get "https://raw.pixls.us/data/Fujifilm/X100V/DSCF0734.RAF" DSCF0734.RAF 48f2055ab497c687347eee84103d4f48deb016fff711d2810eaf1317e506f621
    get "https://raw.pixls.us/data/Canon/EOS%206D/EOS_6D_RAW.CR2" EOS_6D_RAW.CR2 360842779d08fe4805b4a2fe4979f06fdc6da982c85c3acb181f25bcf4c9f536
    get "https://raw.pixls.us/data/Google/Pixel%203a/IMG_20190918_164153.dng" IMG_20190918_164153.dng 78c7bec867f3f739d43df6f027fad36ead73502d062570ce6ca14f59cdc4a0dd
    echo "raw fixtures ready"

# Parameter-sweep grids for visual tuning, written to out/sheets.
sheets input="tests/fixtures/baseline-420.jpg":
    cargo run --release -p contact-sheet -- {{input}} out/sheets

# Build the web GUI (web/dist), which the next cargo build embeds.
web:
    cd web && npm ci && npm run build

# Type-check and unit-test the web GUI.
web-check:
    cd web && npm run check && npm test

# Release binary with the web GUI embedded.
build-all: web build

# Update the AUR package to a released version (after the release workflow
# has published it); prints the push line, never pushes. As photoRx's.
aur version:
    scripts/aur.sh {{version}}

# Run the GUI for use from other machines (LAN/VPN), with an access token.
serve root="samples/jpeg": build-all
    target/release/glitchrx serve --host 0.0.0.0 --port 7878 --token --root {{root}}

# Frontend hot-reload server on :5173 (0.0.0.0); needs the development server (`just serve`, :7878).
web-dev:
    cd web && npm run dev

# Install and build the docs and showcase site (site/dist, plain static files).
site:
    cd site && npm ci && npm run build

# Build the site and copy it to the server that hosts it (docs/hosting.md,
# section 8). The destination comes from SITE_DEST, for example
# `export SITE_DEST=deploy@glitchrx-site:/srv/glitchrx-site/`.
site-deploy: site
    test -n "${SITE_DEST:-}" || { echo "set SITE_DEST (user@host:/path/)"; exit 1; }
    rsync -a --delete --info=stats1 site/dist/ "$SITE_DEST"

# The site's dev server with hot reload, on :4340 (0.0.0.0).
site-dev:
    cd site && npm run dev

# Run the desktop app (debug build; prints its internal server URL).
desktop: web
    cargo run -p glitchrx-desktop

# Build the desktop app and install it for this user (~/.local); `just uninstall-desktop` removes it.
install-desktop:
    scripts/install-desktop.sh

uninstall-desktop:
    scripts/install-desktop.sh --remove

# On a Mac: glitchrx.app and a zip of it (setup: docs/macos.md). As photoRx's.
mac-app:
    scripts/mac-app.sh
