#!/bin/sh
set -eu

ROOT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
TAURI_DIR="$ROOT_DIR/src-tauri"
VIEWER_DIR="$TAURI_DIR/viewer"
TARGET_TRIPLE=$(rustc -vV | awk '/^host: / { print $2 }')

mkdir -p "$TAURI_DIR/binaries"

if [ "${TARGET_TRIPLE#*-pc-windows-}" != "$TARGET_TRIPLE" ]; then
  SRC="$TAURI_DIR/target/viewer-release/release/imagemanager-viewer.exe"
  DEST="$TAURI_DIR/binaries/imagemanager-viewer-$TARGET_TRIPLE.exe"
else
  SRC="$TAURI_DIR/target/viewer-release/release/imagemanager-viewer"
  DEST="$TAURI_DIR/binaries/imagemanager-viewer-$TARGET_TRIPLE"
fi

# Tauri validates externalBin paths during Cargo build scripts, including this sidecar's own
# build. Seed the file first, then overwrite it with the real binary.
if [ ! -e "$DEST" ]; then
  : > "$DEST"
  chmod +x "$DEST"
fi

cargo build --manifest-path "$VIEWER_DIR/Cargo.toml" --target-dir "$TAURI_DIR/target/viewer-release" --release

cp "$SRC" "$DEST"
chmod +x "$DEST"
