#!/usr/bin/env bash
# ImageManager — 跨平台 ffmpeg/ffprobe sidecar 下载脚本
#
# 用法：
#   bash scripts/fetch-ffmpeg.sh
#
# 功能：
#   从 martin-riedl.de 拉取静态 ffmpeg/ffprobe 二进制（macOS arm64/x86_64、Windows x64），
#   放入 src-tauri/binaries/，命名符合 Tauri externalBin 的 target-triple 约定。
#   Windows 二进制加入 .exe 后缀。
#
# 注意：
#   - macOS arm64 (当前机器) 的 ffmpeg/ffprobe 可能已存在；脚本会跳过已下载的 target。
#   - 二进制约 60 MB / 个，四个共约 240 MB。

set -euo pipefail

BINARIES_DIR="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/binaries"
mkdir -p "$BINARIES_DIR"

download_one() {
  local label="$1"
  local url="$2"
  local out_name="$3"

  if [ -f "$BINARIES_DIR/$out_name" ]; then
    echo "[skip] $label: $out_name 已存在"
    return 0
  fi

  echo "[fetch] $label → $out_name"
  local tmp_zip="$(mktemp -d)/ff.zip"
  curl -fsSL -o "$tmp_zip" "$url"
  local tmp_dir="$(mktemp -d)"
  unzip -oq "$tmp_zip" -d "$tmp_dir"
  # zip 内可能是 ffmpeg 或 ffmpeg.exe
  local inner_name="$label"
  if [[ "$out_name" == *.exe ]]; then
    inner_name="${label}.exe"
  fi
  if [ -f "$tmp_dir/$inner_name" ]; then
    cp "$tmp_dir/$inner_name" "$BINARIES_DIR/$out_name"
    chmod +x "$BINARIES_DIR/$out_name"
    echo "  → 完成 ($(wc -c < "$BINARIES_DIR/$out_name" | tr -d ' ') bytes)"
  else
    echo "  ✗ 错误：未在 zip 中找到 $inner_name"
    ls "$tmp_dir" || true
    exit 1
  fi
  rm -rf "$(dirname "$tmp_zip")" "$tmp_dir"
}

# macOS x86_64 (Intel Mac)
download_one ffmpeg \
  "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip" \
  "ffmpeg-x86_64-apple-darwin"

download_one ffprobe \
  "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffprobe.zip" \
  "ffprobe-x86_64-apple-darwin"

# Windows x64（martin-riedl 已停更 Windows 构建，改用 BtbN GitHub releases）
download_one ffmpeg \
  "https://github.com/BtbN/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip" \
  "ffmpeg-x86_64-pc-windows-msvc.exe"

download_one ffprobe \
  "https://github.com/BtbN/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip" \
  "ffprobe-x86_64-pc-windows-msvc.exe"

echo ""
echo "全部完成。binaries/ 内容："
ls -lh "$BINARIES_DIR"
