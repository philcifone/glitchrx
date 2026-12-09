# CLAUDE.md

Operational rules for agents working on glitcharaxia, whose app and binary are **glitchRx** (`glitchrx`). `SPEC.md` is the source of truth for behavior (with a decision log, D-numbers), and `VOCAB.md` defines the terms.

Plans: `docs/roadmap.md` (the coming releases, one section per version, then ideas without a version and the longer write-ups; a version leaves it once shipped, and the next one or two are specified in `SPEC.md` section 10) and `docs/hosting.md` (running it for yourself, friends or the public: steps, hardware, Cloudflare Tunnel, the site's container, the public mode still to build). Keep both current when plans change. `CHANGELOG.md` says what each release changed, for people using glitchRx.

Where it stands: phases 1 to 8 of the spec are built, and work goes release by release (0.1.0 to 0.4.1 so far). The repository is public on GitHub, the docs and showcase site (`site/`, Astro) is live at https://glitchrx.app, and the app runs on Phil's own server.

## The family

glitchRx is one of a family of photo apps that Phil develops in parallel (Phil, 2026-12-01). The sister project is **photoRx** (a photo library), at `~/coding/photoraxia`. The two should look and feel like one family, and reuse each other's features where they can.

- photoRx copies glitchRx's server shell, token auth, embedded assets and design tokens (photoRx SPEC D-9), so glitchRx is the original for those. When one of them changes here, say so to Phil, note it in both CHANGELOGs, and leave photoRx's copy to a photoRx session unless Phil asks otherwise.
- Before building something photoRx already has, read its version and reuse it, or say why not.
- Shared practice stays the same in both: git, releases, the gate, hosting docs. A change to it here should be proposed for photoRx too.
- Shared UI patterns live in `~/.claude/patterns/`: the family top bar (`top-bar.md`, with this app's `web/src/components/TopBar.svelte` and the site's `site/src/layouts/Base.astro` among its references) and the edge tab for add buttons (`edge-tab.md`). When a family decision changes here, update the pattern too.
- photoRx's dev server uses port 7979 (and 5174 for its frontend). Do not touch it; glitchRx's dev server is 7878 (the app's own default is 2323, D-105).

## Gate

Run `just check` (or `scripts/check.sh` if `just` is not installed) before calling any work done. It runs:

- `cargo fmt --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo audit` (known security advisories in dependencies), when `cargo-audit` is installed; only vulnerabilities fail it
- `svelte-check` and `vitest` in `web/`, when `web/node_modules` exists (`just web` installs it)
- `astro check` in `site/` (the docs and showcase site), when `site/node_modules` exists (`just site`)

Report the real output. Never assume success. GitHub Actions runs the same gate on every push (`.github/workflows/check.yml`, an Arch Linux container, Rust from `rust-toolchain.toml`).

## Git

- Public repository `github.com/philcifone/glitchrx` since 2026-11-29, license GPL-3.0 (`LICENSE`). **Never push, tag or deploy** unless Phil asks; he usually does all three himself.
- Work on short topic branches cut from `main`, named for what they do (`site-image-cache`, `token-and-rename`). The old phase branches (`phase-1-cli` to `phase-8-pull`) are history.
- Commit small and often, without asking, once the gate is green. Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`, `style:`). No AI attribution lines (no `Co-Authored-By` or session links), whatever a tool's defaults say.
- Merge into `main` only when Phil asks; he reviews first. Merge with a commit that says what the branch did: `git merge --no-ff BRANCH -m "Merge branch 'BRANCH': what it did"`.
- Keep `CHANGELOG.md`'s Unreleased section current as work merges: written for people using glitchRx, not as a commit log.
- **Releases** follow Semantic Versioning: before 1.0, a new feature raises the middle number and a fix the last. On a `release-X.Y.Z` branch:
  - move the CHANGELOG's Unreleased section under the new version and date, and add its compare link at the foot;
  - bump the version in `Cargo.toml` (then `cargo update -p glitchrx-cli --offline` for `Cargo.lock`), `crates/glitchrx-desktop/tauri.conf.json`, `web/package.json`, `web/package-lock.json` (two places), the README's status line and the site's footer (`site/src/layouts/Base.astro`);
  - take the version out of `docs/roadmap.md` and move `SPEC.md` section 10 on to the next one;
  - commit `chore(release): X.Y.Z`, and when Phil asks, merge as `Merge branch 'release-X.Y.Z': glitchRx X.Y.Z`;
  - the tag is `git tag -a vX.Y.Z -m "glitchRx X.Y.Z"` on that merge commit, made by Phil unless he asks.
  - pushing the tag runs `.github/workflows/release.yml`, which publishes the GitHub Release (source, Linux binaries, checksums, the CHANGELOG section as notes). Run it by hand (Actions, release, Run workflow) to test a build without publishing.
  - once the release is published, `just aur X.Y.Z` sets the PKGBUILD's version and checksum and copies it to the local package build folder (`~/aur/glitchrx`; make it once with `git clone https://aur.archlinux.org/glitchrx.git ~/aur/glitchrx`, anonymous); there `makepkg -si` builds and installs it with pacman, which is Phil's desktop prod. Commit the updated PKGBUILD here (`chore(aur): X.Y.Z`). Before the first `makepkg -si`, run `just uninstall-desktop`: a `~/.local` launcher entry hides the package's. **Nothing is pushed to the AUR**: new-account registration is closed and Phil has no account (2026-12-07); never suggest pushing it.
- At a release, or when a planned block of work ends, stop and summarize: what was built, test results, deviations from the spec, open questions, next step. Do not start the next release without Phil's go-ahead.

## Deploying (Phil runs these)

- **The site:** `just site-deploy` builds `site/` and copies `site/dist` with rsync to `SITE_DEST` (the site's container, `docs/hosting.md` section 9). That container never pulls from git, and the gallery's `.glrx` projects (gitignored) exist only on this machine. Astro keeps its encoded images in `site/.cache/astro`, so a rebuild reuses them.
- **The app:** Phil's Arch LXC builds from source: `git pull`, `just build-all`, restart the `glitchrx` unit (`docs/hosting.md` section 8.5).

## Invariants (tests enforce these)

- **Inputs are never written,** even with `--force`. Outputs are never overwritten without `--force`. The one exception: a project file (`.glrx`) may be saved over after a confirmation or with `--force` (D-63); the photo inside it never changes but for its removed location.
- **Dimensions are preserved.** Effects never change the raster's length, and write only inside their windows.
- **Determinism** (same input, recipe and seed give the same bytes everywhere; SPEC D-25):
  - effect math in f64 with basic operations only; no platform `exp`/`sin`/`pow` in sample loops (use `dsp.rs`)
  - libjpeg-turbo pinned to the accurate IDCT
  - our own sampling helpers on ChaCha8
  - a per-effect `VERSION`, bumped whenever an algorithm's output changes (the golden hashes catch it)
- **No network calls** at runtime.

## Dev servers

- The LAN server: `./target/release/glitchrx serve --host 0.0.0.0 --port 7878` with a token (the app's own default is 2323, D-105). Check for a running one first. Rebuild and restart it after each finished piece of work, and give Phil the full LAN URL with the token.
- The site: `just site-dev` (port 4340, 0.0.0.0).
- `samples/` holds Phil's own photos: never show or screenshot them.

## Status and the vault

- **`STATUS.md`** says where things stand: released, waiting on Phil, in
  progress, next up. Update it at the end of every block of work, before
  the summary (Phil, 2026-12-09: "I just want to know what the status is
  at all times").
- **The docs are synced two-way with Phil's Obsidian vault** by Unison
  (`~/.unison/docs-*.prf`, a systemd user timer, every minute): STATUS,
  README, CLAUDE, SPEC, VOCAB, CHANGELOG, the roadmap and `docs/`. Phil
  may edit them on his phone; his edits land here as uncommitted changes.
  Before committing, check `git status` for doc changes you did not make,
  and commit those on their own (`docs: Phil's edits from the vault`),
  never swept into other work. A file changed on both sides at once is
  skipped by the sync and reported, never merged; backups of anything it
  replaces are in `~/.local/share/unison-backups/`.

## Style

- No emojis in any file, including markdown.
- American spelling in anything people read (color, center, behavior); grey is fine.
- Well-commented, conventional Rust and TypeScript. Add a brief note where a technique is interesting.
- Keep `VOCAB.md` updated when a new term enters the conversation or the code, including Phil's words mapped to the standard ones.
- State assumptions and proceed. Ask only when the answer materially changes the work. Creative calls (names, UI layout, icons, wording) are Phil's: propose, recommend one, wait. When a layout doesn't fit, that is a design question too: show options rather than squeezing the CSS.
- The site and public docs speak of "the user" or "the artist", never Phil by name.
- After a tangent, give a short "current status / next step" recap.

## GUI design

Overrides Phil's global design defaults (Phil, 2026-11-22): minimal and professional, like an iOS app.

- Young Serif (regular weight only) for headings: the app title, dialog titles and step names, the green Export (or Done) tab, and effect names in the desktop rail's menu (Phil, 2026-12-07). Outfit for all other text, Courier Prime for monospace (Phil, 2026-11-29: approved for the site and the app; in the app since 0.4.1, with a little extra word spacing because Outfit's is narrow). All self-hosted.
- Muted Gruvbox palette with one green accent; tokens live in `web/src/app.css`.
- Grouped rounded cards, hairline separators, no bold borders. iOS-style switches, segmented controls and translucent bars.
- The family top bar (D-94; `~/.claude/patterns/top-bar.md`): the dark name tab at the left, the green Export tab at the right, a frosted bar in the card color between.
- Lucide icons at stroke 1.75, tinted with the accent; effect icons are in `web/src/lib/icons.ts`.
