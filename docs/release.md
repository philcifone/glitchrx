# Releasing glitchRx

Read this only at a release. The rules on versions are in `CLAUDE.md`, "Git".

The agent prepares the release branch, then gives Phil the merge, tag and push
commands in order, in a code block. "Release", or "merge and release", means that
preparation: Phil merges, tags and pushes himself.

## The release branch (agent)

On `release-X.Y.Z`, cut from `main`:

1. Write the CHANGELOG section for the version, from the merges since the last
   release, with its compare link at the foot; update the README and the site
   where the release changes what they say.
2. Bump the version in `Cargo.toml` (then `cargo update -p glitchrx-cli
   --offline`), `crates/glitchrx-desktop/tauri.conf.json`, `web/package.json`,
   `web/package-lock.json` (two places), the README's status line and
   `site/src/layouts/Base.astro`'s footer.
3. Take the version out of `docs/roadmap.md`.
4. Run the gate, commit `chore(release): X.Y.Z`, then run `just package-check`:
   it builds and tests the package from a clean copy of that commit. `just
   release-check` checks the versions, CHANGELOG and pins.

## Merge, prove, tag (Phil)

A tag should never have to move, so prove the commit first.

```bash
cd ~/coding/glitcharaxia
git switch main
git merge --no-ff release-X.Y.Z -m "Merge branch 'release-X.Y.Z': glitchRx X.Y.Z"
git push origin main

# A trial build that publishes nothing.
gh workflow run release.yml --ref main

# When it and CI have passed. Tag only when it says "Ready to tag".
just release-check

# Tags the merge commit.
git tag -a vX.Y.Z -m "glitchRx X.Y.Z"
git push origin vX.Y.Z
```

Pushing the tag runs `.github/workflows/release.yml`, which publishes the GitHub
Release.

## The desktop package (Phil)

After you push a tag and the GitHub Release is up. Nothing goes to the
AUR: new-account registration is closed, so `~/aur/glitchrx` is a local
package build folder that pacman installs from.

```bash
# Once, ever: if an old ~/.local install exists, remove it (its launcher
# hides the package's). Lists nothing = skip this.
ls ~/.local/bin/glitchrx-desktop
cd ~/coding/glitcharaxia
just uninstall-desktop

# Every release.
cd ~/coding/glitcharaxia

# Update the PKGBUILD and copy it to ~/aur/glitchrx.
just aur X.Y.Z

cd ~/aur/glitchrx

# Build and install with pacman.
makepkg -si

# Run the new server under Keep running, then quit and reopen the app.
systemctl --user restart glitchrx.service

cd ~/coding/glitcharaxia

# Commit the updated PKGBUILD.
git add packaging/aur/PKGBUILD
git commit -m "chore(aur): X.Y.Z"
```
