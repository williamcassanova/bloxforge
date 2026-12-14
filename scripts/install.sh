#!/usr/bin/env sh
set -eu
version=v1.0.0
base="https://github.com/williamcassanova/bloxforge/releases/download/$version"
if [ "$(uname -m)" != "aarch64" ] || [ -z "${TERMUX_VERSION:-}" ]; then
  printf '%s\n' 'This installer supports ARM64 Termux only. For other environments, build from source.' >&2
  exit 1
fi
for cmd in curl sha256sum tar mktemp; do
  command -v "$cmd" >/dev/null || { echo "Missing dependency: $cmd" >&2; exit 1; }
done
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT HUP INT TERM
cd "$dir"
archive=bloxforge-v1.0.0-termux-aarch64.tar.gz
curl -fL --retry 2 "$base/$archive" -o "$archive"
curl -fL --retry 2 "$base/$archive.sha256" -o "$archive.sha256"
sha256sum -c "$archive.sha256"
tar -xzf "$archive" bloxforge
chmod 755 bloxforge
./bloxforge --version
dest="${BLOXFORGE_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$dest"
if [ -e "$dest/bloxforge" ]; then
  echo "Existing executable: $dest/bloxforge. Choose another BLOXFORGE_INSTALL_DIR or move it yourself." >&2
  exit 1
fi
cp bloxforge "$dest/bloxforge"
printf 'Installed: %s/bloxforge\nAdd this directory to PATH if needed.\n' "$dest"
