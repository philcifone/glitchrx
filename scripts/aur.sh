#!/usr/bin/env bash
# Update the AUR package to a released version, ready for Phil to push.
# Kept the same as photoRx's (scripts/aur.sh there); only APP differs.
#
#   scripts/aur.sh 0.15.0      (or: just aur 0.15.0)
#
# 1. Reads the release's SHA256SUMS from GitHub (the release workflow made
#    it), and sets pkgver, pkgrel and the source checksum in
#    packaging/aur/PKGBUILD.
# 2. Copies the PKGBUILD into the AUR clone (~/aur/glitchrx, or $AUR_DIR)
#    and writes .SRCINFO there with makepkg.
# 3. Prints what to check and the push line. It never pushes or commits.
set -euo pipefail
cd "$(dirname "$0")/.."

APP=glitchrx
REPO=philcifone/glitchrx
VERSION="${1:?usage: scripts/aur.sh X.Y.Z}"
VERSION="${VERSION#v}"
AUR_DIR="${AUR_DIR:-$HOME/aur/$APP}"
PKGBUILD=packaging/aur/PKGBUILD
TARBALL="$APP-$VERSION.tar.gz"

# The checksum the release published for its source tarball.
sums="$(curl -fsSL "https://github.com/$REPO/releases/download/v$VERSION/SHA256SUMS")" || {
  echo "No release v$VERSION with SHA256SUMS yet: has the release workflow finished?" >&2
  exit 1
}
sum="$(awk -v f="$TARBALL" '$2 == f { print $1 }' <<<"$sums")"
[[ -n "$sum" ]] || { echo "SHA256SUMS has no $TARBALL" >&2; exit 1; }

# The version, a fresh pkgrel and the checksum, in the repository's copy.
sed -i \
  -e "s/^pkgver=.*/pkgver=$VERSION/" \
  -e "s/^pkgrel=.*/pkgrel=1/" \
  -e "s/^sha256sums=.*/sha256sums=('$sum')/" \
  "$PKGBUILD"

if [[ ! -d "$AUR_DIR/.git" ]]; then
  cat >&2 <<MSG
No AUR clone at $AUR_DIR. Make it once (an empty repository the first
time; the first push creates the package):

  git clone ssh://aur@aur.archlinux.org/$APP.git $AUR_DIR

then run this again. $PKGBUILD is updated meanwhile.
MSG
  exit 1
fi

cp "$PKGBUILD" "$AUR_DIR/PKGBUILD"
(cd "$AUR_DIR" && makepkg --printsrcinfo > .SRCINFO)

cat <<MSG
$APP $VERSION is ready in $AUR_DIR. Check, then push:

  cd $AUR_DIR
  git diff
  makepkg -si              # optional: build and install it here first
  git add PKGBUILD .SRCINFO
  git commit -m "$APP $VERSION"
  git push

And commit the updated $PKGBUILD here (chore(aur): $VERSION).
MSG
