#!/usr/bin/env bash
# Builds a Debian package for senqua: /usr/bin/senqua, the desktop entry, the
# hicolor icon set, and the copyright file. Usage:
#   packaging/deb.sh <version> <path-to-binary> [output-file]
set -euo pipefail

VERSION="${1:?version required}"
BIN="${2:?path to the senqua binary required}"
OUT="${3:-senqua_${VERSION}_amd64.deb}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

install -Dm755 "$BIN" "$WORK/usr/bin/senqua"
install -Dm644 "$HERE/senqua.desktop" "$WORK/usr/share/applications/senqua.desktop"
for s in 32 64 128 256 512; do
  install -Dm644 "$HERE/assets/icons/${s}x${s}.png" \
    "$WORK/usr/share/icons/hicolor/${s}x${s}/apps/senqua.png"
done
install -Dm644 "$HERE/LICENSE" "$WORK/usr/share/doc/senqua/copyright"
install -Dm644 "$HERE/assets/fonts/OFL-Oxanium.txt" "$WORK/usr/share/doc/senqua/OFL-Oxanium.txt"
install -Dm644 "$HERE/assets/fonts/OFL-IBMPlexSans.txt" "$WORK/usr/share/doc/senqua/OFL-IBMPlexSans.txt"
install -Dm644 "$HERE/assets/fonts/LICENSE-MaterialIcons.txt" "$WORK/usr/share/doc/senqua/LICENSE-MaterialIcons.txt"

mkdir -p "$WORK/DEBIAN"
cat > "$WORK/DEBIAN/control" <<EOF
Package: senqua
Version: $VERSION
Section: sound
Priority: optional
Architecture: amd64
Depends: ffmpeg, alsa-utils
Recommends: yt-dlp
Suggests: deno
Maintainer: senqua maintainers <https://github.com/fatplatypus0/senqua>
Homepage: https://github.com/fatplatypus0/senqua
Description: Super-light anonymous YouTube Music client
 Desktop client with in-app search, queue, library, cover art and synced
 lyrics (LRCLIB). Playback is anonymous: no cookies, no sign-in; streams
 come from anonymous innertube requests and yt-dlp client doors.
 .
 Requires yt-dlp (with deno available), ffmpeg and aplay on the PATH.
EOF

dpkg-deb --build --root-owner-group "$WORK" "$OUT"
echo "built: $OUT"
