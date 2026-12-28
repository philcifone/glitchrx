#!/usr/bin/env bash
# Is this commit ready to be tagged? (`just release-check`)
#
# A pushed tag should never have to move, so everything it depends on is
# checked first. As photoRx's, whose 0.17.0 tag did move: its build failed
# only once the tag was up. Run it on the release branch (the "before pushing" half), and again
# on main after the push, when both halves must pass. It changes nothing.
#
# Needs the network and `gh`. The gate and the package build are their own
# steps: `just check` and `just package-check`, which CI runs on main too.
set -uo pipefail
cd "$(dirname "$0")/.."

failed=0
ok() { echo "  ok    $1"; }
no() { echo "  FAIL  $1"; failed=1; }
# check WHAT COMMAND...: passes when the command does.
check() {
    local what=$1
    shift
    if "$@" >/dev/null 2>&1; then ok "$what"; else no "$what"; fi
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
tag=v$version
head=$(git rev-parse HEAD)
echo "glitchRx $version at $(git rev-parse --short HEAD) ($(git branch --show-current))"

echo "Before pushing:"
check "nothing uncommitted" test -z "$(git status --porcelain)"
check "Cargo.lock has $version" \
    test "$(grep -A1 '^name = "glitchrx-cli"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')" = "$version"
for f in web/package.json crates/glitchrx-desktop/tauri.conf.json; do
    check "$f has $version" grep -q "^  \"version\": \"$version\"" "$f"
done
check "web/package-lock.json has $version, twice" \
    test "$(head -12 web/package-lock.json | grep -c "\"version\": \"$version\"")" = 2

check "the README and the site's footer say $version" \
    sh -c "grep -q 'beta ($version;' README.md && grep -q 'glitchRx $version<' site/src/layouts/Base.astro"

# The GitHub Release's notes are this section.
check "CHANGELOG has a section for $version" \
    grep -Eq "^## \[$version\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$" CHANGELOG.md
check "CHANGELOG's Unreleased is empty" \
    test -z "$(awk '/^## \[Unreleased\]/ { on = 1; next } on && /^## \[/ { exit } on' CHANGELOG.md | tr -d '[:space:]')"

# What other repositories supply must be a released tag, and pushed.
raw=$(sed -n 's/^rx-\(raw\|develop\) = .*tag = "\([^"]*\)".*/\2/p' Cargo.toml | sort -u)
# A raw-v tag is their code pushed ahead of photoRx's release, when each app
# waits for the other's.
if [[ $raw =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ || $raw =~ ^raw-v[0-9]+\.[0-9]+\.[0-9]+(-[a-z]+\.[0-9]+)?$ ]]; then
    ok "rx-raw and rx-develop are pinned to one photoRx tag ($raw)"
else
    no "rx-raw and rx-develop are pinned to '$raw', not to one photoRx tag"
fi
check "photoRx's $raw is on GitHub" \
    git ls-remote --exit-code --tags https://github.com/philcifone/photorx.git "refs/tags/$raw"
ui=$(sed -n 's|.*"rx-ui": "https://github.com/philcifone/rx-ui/archive/refs/tags/\(v[0-9.]*\)\.tar\.gz".*|\1|p' web/package.json)
check "rx-ui is pinned to a tag's tarball (${ui:-none})" test -n "$ui"
check "rx-ui's ${ui:-tag} is on GitHub" \
    git ls-remote --exit-code --tags https://github.com/philcifone/rx-ui.git "refs/tags/${ui:-none}"

check "no $tag here yet" test -z "$(git tag -l "$tag")"
# Asks for the list first, so that no network does not read as no tag.
if remote=$(git ls-remote --tags origin 2>/dev/null); then
    check "no $tag on GitHub yet" test -z "$(grep "refs/tags/$tag\$" <<<"$remote")"
else
    no "could not reach GitHub to look for $tag"
fi
local_failed=$failed

echo "After pushing main:"
# The last run of a workflow on this very commit must have succeeded.
passed() {
    [ "$(gh run list --workflow "$1" --commit "$head" --limit 1 \
        --json conclusion --jq '.[0].conclusion')" = success ]
}
check "on main" test "$(git branch --show-current)" = main
check "GitHub's main is this commit" \
    test "$(git ls-remote origin refs/heads/main 2>/dev/null | cut -f1)" = "$head"
check "CI passed on it: the gate and the package" passed check.yml
check "the release build passed on it, without publishing (gh workflow run release.yml --ref main)" \
    passed release.yml

echo
if [ "$failed" = 0 ]; then
    echo "Ready to tag:"
    echo "  git tag -a $tag -m \"glitchRx $version\""
    echo "  git push origin $tag"
elif [ "$local_failed" = 0 ]; then
    echo "Ready to push. Do not tag yet."
    exit 1
else
    echo "Not ready."
    exit 1
fi
