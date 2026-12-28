#!/usr/bin/env bash
# Makes a Flatpak file out of target/release/Mystify. Run scripts/package-linux.sh first: this one
# adds its checksum to the same list. Needs flatpak, but neither flatpak-builder nor the runtime.
set -euo pipefail

id=io.github.tupsy_rex.Penguify
runtime_version=26.08

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
binary=$root/target/release/Mystify
out=$root/dist/linux
bundle=Penguify-$version-x86_64.flatpak

if readelf -d "$binary" | grep -Eq 'NEEDED.*lib(ssl|crypto)'; then
  echo "Build with --features vendored-tls first: this one needs the OpenSSL of this computer." >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app=$work/app
files=$app/files

# What `flatpak build-init` makes, but that one insists on an installed SDK.
mkdir -p "$files" "$app/var"
cat > "$app/metadata" <<EOF
[Application]
name=$id
runtime=org.freedesktop.Platform/x86_64/$runtime_version
sdk=org.freedesktop.Sdk/x86_64/$runtime_version
EOF
install -Dm755 "$binary" "$files/bin/penguify"
install -Dm644 "$root/assets/logo-256.png" "$files/share/icons/hicolor/256x256/apps/$id.png"
install -Dm644 "$root/assets/linux/$id.metainfo.xml" "$files/share/metainfo/$id.metainfo.xml"
install -d "$files/share/applications"
sed "s/^Icon=.*/Icon=$id/" "$root/assets/linux/penguify.desktop" > "$files/share/applications/$id.desktop"
install -Dm644 "$root/LICENSE" "$files/share/licenses/$id/LICENSE"
install -Dm644 "$root/crates/mystify-core/src/playplay/data/NOTICE.md" "$files/share/licenses/$id/NOTICE-playplay.md"
install -Dm644 "$root/crates/mystify-core/src/readings/data/NOTICE.md" "$files/share/licenses/$id/NOTICE-readings.md"
install -Dm644 "$root/crates/mystify-core/src/cast/NOTICE.md" "$files/share/licenses/$id/NOTICE-cast.md"

# Names on the bus: the password manager, notifications, media keys, and the tray icon.
flatpak build-finish "$app" \
  --command=penguify \
  --share=network --share=ipc \
  --socket=wayland --socket=fallback-x11 --socket=pulseaudio \
  --device=dri \
  --filesystem=xdg-music:ro \
  --talk-name=org.freedesktop.secrets \
  --talk-name=org.freedesktop.Notifications \
  --own-name=org.mpris.MediaPlayer2.penguify \
  --talk-name=org.kde.StatusNotifierWatcher \
  --own-name=org.kde.StatusNotifierItem.penguify

mkdir -p "$out"
flatpak build-export --arch=x86_64 "$work/repo" "$app" stable
flatpak build-bundle --arch=x86_64 --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  "$work/repo" "$out/$bundle" "$id" stable

cd "$out"
touch SHA256SUMS.txt
{ grep -v "  $bundle\$" SHA256SUMS.txt || true; sha256sum "$bundle"; } > "$work/sums"
cp "$work/sums" SHA256SUMS.txt
ls -l "$bundle"
