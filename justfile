# Command runner recipes. Install `just` with your package manager,
# or call scripts/check.sh directly.

# Format check, clippy (warnings denied), tests.
check:
    scripts/check.sh

# Release build of the glitchrx binary (target/release/glitchrx).
build:
    cargo build --release -p glitchrx-cli

# Regenerate the committed test fixtures. Only needed when the fixture set changes.
fixtures:
    cargo run -p gen-fixtures -- tests/fixtures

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

# Run the GUI for use from other machines (LAN/VPN), with an access token.
serve root="samples/jpeg": build-all
    target/release/glitchrx serve --host 0.0.0.0 --token --root {{root}}

# Frontend hot-reload server on :5173 (0.0.0.0); needs `glitchrx serve` on :7878.
web-dev:
    cd web && npm run dev

# Install and build the docs and showcase site (site/dist, plain static files).
site:
    cd site && npm ci && npm run build

# Build the site and copy it to the server that hosts it (docs/hosting.md,
# section 9). The destination comes from SITE_DEST, for example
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
