#!/usr/bin/env bash
# Builds a self-contained .AppImage for Linux.
set -euo pipefail

cd "$(dirname "$0")/../.."

VERSION="$(sed -n 's/^[[:space:]]*version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
ARCH="$(uname -m)"
DIST=dist
APPDIR="$DIST/CYS.AppDir"
OUT="$DIST/CYS-$VERSION-$ARCH.AppImage"

if [[ -z "$VERSION" ]]; then
    echo "Cannot read version from Cargo.toml" >&2
    exit 1
fi

case "$ARCH" in
    x86_64) RUNTIME_ARCH=x86_64 ;;
    aarch64) RUNTIME_ARCH=aarch64 ;;
    *) echo "Unsupported AppImage architecture: $ARCH" >&2; exit 1 ;;
esac

CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/cys/appimage"
RUNTIME="$CACHE/runtime-$RUNTIME_ARCH"
if [[ ! -x "$RUNTIME" ]]; then
    mkdir -p "$CACHE"
    URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-$RUNTIME_ARCH"
    echo "Downloading AppImage runtime: $URL"
    curl -fL --retry 3 -o "$RUNTIME" "$URL"
    chmod +x "$RUNTIME"
fi

echo "Building CYS $VERSION for $ARCH (AppImage)..."
cargo build --release

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/cys" \
    "$APPDIR/usr/share/applications" \
    "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$DIST"

install -m 755 target/release/cys "$APPDIR/usr/bin/cys"
cp -a assets "$APPDIR/usr/share/cys/assets"
install -m 644 build/linux/cys.desktop "$APPDIR/cys.desktop"
install -m 644 build/linux/cys.desktop "$APPDIR/usr/share/applications/cys.desktop"
install -m 644 build/icons/icon.png "$APPDIR/cys.png"
install -m 644 build/icons/icon.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/cys.png"
cp LICENSE "$APPDIR/LICENSE"
ln -sfn cys.png "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="${APPDIR:-$(dirname "$(readlink -f "$0")")}"
export CYS_ASSETS="$HERE/usr/share/cys/assets"
exec "$HERE/usr/bin/cys" "$@"
EOF
chmod +x "$APPDIR/AppRun"

SQUASHFS="$DIST/.CYS-$VERSION-$ARCH.squashfs"
rm -f "$SQUASHFS" "$OUT"
mksquashfs "$APPDIR" "$SQUASHFS" -root-owned -noappend -comp zstd \
    -no-xattrs -no-progress -mkfs-time 0 >/dev/null
cat "$RUNTIME" "$SQUASHFS" > "$OUT"
chmod +x "$OUT"
rm -f "$SQUASHFS"
rm -rf "$APPDIR"

echo "AppImage: $OUT"
