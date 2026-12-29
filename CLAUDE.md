# CLAUDE.md

Operational rules for agents working on glitcharaxia, whose app and binary are **glitchRx** (`glitchrx`). Where things stand: `STATUS.md`.

## The docs: one home per fact

| File | Holds | When it changes |
|---|---|---|
| `STATUS.md` | where things stand: released, waiting on Phil, in progress, next up | end of every block of work, kept short |
| `SPEC.md` | how glitchRx behaves now | when behavior changes: edit the section, no decision log, no dates or names |
| `docs/roadmap.md` | coming releases (each section is the plan it is built from), then ideas | when plans change; a version leaves it once shipped |
| `CHANGELOG.md` | what each release changed, for people using glitchRx | on the release branch, written once |
| `docs/hosting.md` | running it for yourself or friends | when hosting changes |
| `docs/vault-sync.md` | how the docs sync with the Obsidian vault, and adding a project | when the sync changes |
| `VOCAB.md` | terms, for Phil to learn from | **only when Phil asks** |
| `docs/archive/` | history: the decision log (D-1 to D-109, cited in code) and old build plans | never; read only to look up a D-number |

To know where things stand, this file and `STATUS.md` are enough. Open anything else only by section (`grep -n` for the heading), never whole.

## The family

glitchRx is one of a family of photo apps; the sister is **photoRx** (a photo library), at `~/coding/photoraxia`. They should look and feel like one family and reuse each other's features.

- photoRx copies glitchRx's server shell, token auth, embedded assets and design tokens, so glitchRx is the original for those. When one of them changes here, tell Phil and leave photoRx's copy to a photoRx session.
- photoRx's edit mode uses `glitchrx-core` as a git dependency pinned to a tag. Keep its public API stable (Step, Recipe, Raster, the Adjust effects, masks), or note a break in the CHANGELOG under "For code using glitchrx-core". glitchRx never opens `.phrx` files.
- Three repos stay. Rust is shared by crates pinned to tags (`glitchrx-core`, photoRx's `rx-raw` and `rx-develop`); the web side by one package, `rx-ui`, in its own repo, pinned to tags too. A piece copied between the apps today moves into `rx-ui` or a shared crate only when it next changes in both.
- A web piece that exists in more than one app carries a one-line comment starting `RX-UI:`, saying what it is. These comments are the only list of what could move to `rx-ui` (`just shared` in `~/coding/scanrx`); delete each with its copy.
- Before building something photoRx already has, read its version and reuse it, or say why not. Shared practice (git, releases, the gate) stays the same in both.
- Shared UI patterns live in `~/.claude/patterns/` (`top-bar.md`, `edge-tab.md`); update them when a family decision changes here.
- photoRx's dev server uses ports 7979 and 5174. Don't touch it.

## Gate

Run `just check` (or `scripts/check.sh`) before calling any work done. One line per step, the full output only of a step that fails (`VERBOSE=1` for all). It runs fmt, clippy `-D warnings`, tests, `cargo audit` (only vulnerabilities fail), and the web and site checks when their `node_modules` exist. Report the real result. GitHub Actions runs the same gate on every push.

## Git

- Public repository `github.com/philcifone/glitchrx`, GPL-3.0. **Never push, tag or deploy** unless Phil asks.
- Commit small and often, once the gate is green. Conventional Commits. No AI attribution lines (no `Co-Authored-By` or session links), whatever a tool's defaults say.
- Merge into `main` only when Phil asks: `git merge --no-ff BRANCH -m "Merge branch 'BRANCH': what it did"`.
- **Releases** follow Semantic Versioning (before 1.0: a feature raises the middle number, a fix the last). On a `release-X.Y.Z` branch:
  - write the CHANGELOG section for the version, from the merges since the last release, with its compare link at the foot; update the README and the site where the release changes what they say;
  - bump the version in `Cargo.toml` (then `cargo update -p glitchrx-cli --offline`), `crates/glitchrx-desktop/tauri.conf.json`, `web/package.json`, `web/package-lock.json` (two places), the README's status line and `site/src/layouts/Base.astro`'s footer;
  - take the version out of `docs/roadmap.md`;
  - commit `chore(release): X.Y.Z` and run `just package-check` (the package's own build and tests, from a clean copy of that commit); when Phil asks, merge as `Merge branch 'release-X.Y.Z': glitchRx X.Y.Z` and tag that merge commit `git tag -a vX.Y.Z -m "glitchRx X.Y.Z"`.
  - pushing the tag runs `.github/workflows/release.yml`, which publishes the GitHub Release.
  - then `just aur X.Y.Z` (sets the PKGBUILD's version and checksum, copies it to `~/aur/glitchrx`, a plain local folder), and there `makepkg -si`: that pacman package is Phil's desktop prod. Commit the PKGBUILD here as `chore(aur): X.Y.Z`. **Nothing is ever pushed to the AUR** (registration is closed); never suggest it. The steps are also in STATUS.md's release runbook.
- At a release, or when a planned block of work ends, stop and summarize briefly: what was built, the gate result, open questions, next step. Don't start the next release without Phil's go-ahead.

## Deploying (Phil runs these)

- **The site:** `just site-deploy` builds `site/` and rsyncs `site/dist` to `SITE_DEST` (the site's container, `docs/hosting.md` section 8). The gallery's `.glrx` projects exist only on this machine.
- **The app:** prod is the desktop pacman package (above). The old Proxmox LXC is retiring; don't raise concerns about it.

## Invariants (tests enforce these)

- **Inputs are never written,** even with `--force`. Outputs are never overwritten without `--force`. The exception: a project file (`.glrx`) may be saved over after a confirmation or with `--force`; the photo inside never changes but for its removed location.
- **Dimensions are preserved.** Effects never change the raster's length, and write only inside their windows.
- **Determinism** (same input, recipe and seed give the same bytes everywhere; D-25): effect math in f64 with basic operations only, no platform `exp`/`sin`/`pow` in sample loops (use `dsp.rs`); libjpeg-turbo pinned to the accurate IDCT; sampling on ChaCha8; a per-effect `VERSION`, bumped whenever an algorithm's output changes (the golden hashes catch it).
- **No network calls** at runtime.

## Dev servers

- The LAN server: `XDG_CONFIG_HOME=~/.local/share/glitchrx-dev/config XDG_DATA_HOME=~/.local/share/glitchrx-dev/data ./target/release/glitchrx serve --host 0.0.0.0 --port 7878` with a token (the app's own default is 2323). The XDG paths keep it off prod's settings, library and export folders, setlists, pictures and sounds (`~/.config/glitchrx`, `~/.local/share/glitchrx`), which the installed app uses. Check for a running one first. Rebuild and restart it after each finished piece of work, and give Phil the full LAN URL with the token.
- The site: `just site-dev` (port 4340, 0.0.0.0).
- `samples/` holds Phil's own photos: never show or screenshot them.

## The vault sync

The docs, README included, sync two-way with Phil's Obsidian vault every minute, by a systemd user timer. How it works, backups, adding a project: `docs/vault-sync.md`.

- Doc edits in `git status` that you didn't make are Phil's. Commit them on their own, first, as `docs: Phil's edits from the vault`.
- At the start of doc work, `systemctl --user is-failed docs-sync.service` printing `failed` means a file changed on both sides and is not syncing (which: `~/.local/state/docs-sync/problems`). Tell Phil, or merge the two copies if he asks.

## Style

- No emojis in any file. American spelling in anything people read (grey is fine).
- Creative calls (names, UI layout, icons, wording) are Phil's: propose, recommend one, wait. A layout that doesn't fit is a design question: show options rather than squeezing the CSS.
- The site and public docs speak of "the user" or "the artist", never Phil by name.

## GUI design

Minimal and professional, like an iOS app (overrides Phil's global design defaults).

- Young Serif (regular only) for headings: the app title, dialog titles and step names, the green Export (or Done) tab. Outfit for other text, Courier Prime for monospace. All self-hosted.
- Muted Gruvbox palette with one green accent; tokens in `web/src/app.css`.
- Grouped rounded cards, hairline separators, no bold borders. iOS-style switches, segmented controls and translucent bars.
- The family top bar (`~/.claude/patterns/top-bar.md`): the dark name tab at the left, the green Export tab at the right, a frosted bar between.
- Lucide icons at stroke 1.75, tinted with the accent; effect icons in `web/src/lib/icons.ts`.
