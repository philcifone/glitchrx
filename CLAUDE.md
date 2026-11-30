# CLAUDE.md

Operational rules for agents working on glitcharaxia. `SPEC.md` is the source of truth for behaviour, and `VOCAB.md` defines the terms.

Beyond the planned phases: `docs/roadmap.md` (the coming releases, one section per version, then ideas without a version and the longer write-ups; a version leaves it once shipped, and the next one or two are specified in `SPEC.md` section 10) and `docs/hosting.md` (sharing it with friends or the public: steps, hardware, Cloudflare Tunnel, the public mode still to build). Keep both current when plans change.

## Gate

Run `just check` (or `scripts/check.sh` if `just` is not installed) before calling any work done. It runs:

- `cargo fmt --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo audit` (known security advisories in dependencies), when `cargo-audit` is installed; only vulnerabilities fail it
- `svelte-check` and `vitest` in `web/`, when `web/node_modules` exists (`just web` installs it)
- `astro check` in `site/` (the docs and showcase site), when `site/node_modules` exists (`just site`)

Report the real output. Never assume success.

## Git

- `main` holds the phases Phil has reviewed (1 to 6 so far). Work happens on the phase branch (`phase-4-tools`, ...) cut from `main`, and on feature branches cut from that.
- Merge feature branches back into the phase branch once the gate is green.
- Never push (there is no remote yet). Never merge into `main` unless Phil asks; he reviews first.
- Commit small and often. Use Conventional Commits (`feat:`, `fix:`, `test:`, `docs:`, `chore:`, `refactor:`). No AI attribution lines.
- At each phase boundary, stop and summarize: what was built, test results, deviations from the spec, open questions, next step, and the effort-level outlook. Do not start the next phase without Phil's go-ahead.

## Invariants (tests enforce these)

- **Inputs are never written,** even with `--force`. Outputs are never overwritten without `--force`. The one exception: a project file (`.glrx`) may be saved over after a confirmation or with `--force` (D-63); the photo inside it never changes but for its removed location.
- **Dimensions are preserved.** Effects never change the raster's length, and write only inside their windows.
- **Determinism** (same input, recipe and seed give the same bytes everywhere; SPEC D-25):
  - effect math in f64 with basic operations only; no platform `exp`/`sin`/`pow` in sample loops (use `dsp.rs`)
  - libjpeg-turbo pinned to the accurate IDCT
  - our own sampling helpers on ChaCha8
  - a per-effect `VERSION`, bumped whenever an algorithm's output changes (the golden hashes catch it)
- **No network calls** at runtime.

## Style

- No emojis in any file, including markdown.
- Well-commented, conventional Rust. Add a brief note where a technique is interesting.
- Keep `VOCAB.md` updated when a new term enters the conversation or the code.
- State assumptions and proceed. Ask only when the answer materially changes the work.
- After a tangent, give a short "current status / next step" recap.
- Dev servers bind to 0.0.0.0 only when asked or for development. Report the port and LAN URL.

## GUI design

Overrides Phil's global design defaults (Phil, 2026-11-22): minimal and professional, like an iOS app.

- Young Serif (regular weight only) for headings: the app title, dialog titles and step names. Outfit for all other text, Courier Prime for monospace (Phil, 2026-11-29: approved for the site and the app; in the app since 0.4.1, with a little extra word spacing because Outfit's is narrow). All self-hosted.
- Muted Gruvbox palette with one green accent; tokens live in `web/src/app.css`.
- Grouped rounded cards, hairline separators, no bold borders. iOS-style switches, segmented controls and translucent bars.
- Lucide icons at stroke 1.75, tinted with the accent; effect icons are in `web/src/lib/icons.ts`.
