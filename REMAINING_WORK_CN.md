# ImageManager 剩余工作交接文档

> 更新日期：2026-06-25
> 配套已批准方案：`~/.claude/plans/linked-wiggling-adleman.md`

本文件记录三大能力增强（超大图 1:1 查看 / RAW 提速 + 富士一亿像素 / 视频 H.264-H.265）的**当前进度**与**剩余怎么做**。

---

## 一、已完成（已编译通过，未做真机端到端验证）

### 模块 A — RAW 换 rawler + 内嵌预览优先 ✅
- `src-tauri/Cargo.toml`：移除 `rawloader`，改用 `rawler = "0.6.0"`。
- `src-tauri/src/core/decoder.rs`：`RawDecoder` 重写为双路径——
  - 快速路径 `rawler_embedded_full()`：用 `get_decoder().full_image()` 提取内嵌全尺寸预览（富士 GFX 一亿像素秒开、零 demosaic）。
  - 精确路径 `rawler_develop()`：`decode_file()` + `RawDevelop::default().develop_intermediate()` + `to_dynamic_image()`，仅在无内嵌预览时兜底。
  - 注意：rawler 内部用 image 0.24，与项目 image 0.25 不互通，已用 RGBA `Vec<u8>` 缓冲桥接。
- `cargo test --lib core::decoder` 通过（2 passed）。
- **状态**：编译+单测通过；**未用真实富士 RAF 文件验证**（手头无样本）。

### 模块 C-a — 视频缩略图链路修复 ✅
- 原 bug：`thumbnail.rs` 对视频走 `image::open()` 必失败，视频没有缩略图。
- `src-tauri/src/core/thumbnail.rs`：`DiskThumbnailCache` 新增 `video: Box<dyn VideoService>` 字段；`decode_and_thumbnail()` 对视频扩展名改走 `video.extract_poster()` 取封面帧。
- `src-tauri/src/state.rs`：构造缓存时注入 `FfmpegVideoService`；并新增 `pub cache_dir: PathBuf`（转码/瓦片共用）。

### 模块 C-b — ffmpeg sidecar 打包（macOS arm64 部分）✅
- `src-tauri/src/core/video.rs`：新增 `resolve_sidecar()`——优先用与主程序同目录的打包二进制，回退系统 PATH；`extract_poster` / `read_metadata` 改用它；新增 `transcode_to_h264()`。
- `src-tauri/binaries/`：已放入 **仅 macOS arm64** 的 `ffmpeg-aarch64-apple-darwin`、`ffprobe-aarch64-apple-darwin`（ffmpeg 8.1.1，已验证可运行）。
- `src-tauri/tauri.conf.json`：`bundle.externalBin` 加 `["binaries/ffmpeg", "binaries/ffprobe"]`。

### 模块 C-c — 前端 H.265 探测 + 后端转码兜底 ✅
- 后端 `src-tauri/src/commands/preview.rs`：新增 `transcode_video` command（→ `cache_dir/transcoded/`）；`lib.rs` 已注册。
- 前端 `src/api/client.ts`：新增 `transcodeVideo()`。
- 前端 `src/components/Lightbox.tsx`：视频分支加 `onError` → 调 `transcodeVideo` 转 H.264 后用 `convertFileSrc` 替换播放；切换条目时重置。
- `npm run build` 通过。

---

## 二、剩余工作

### ★ 剩 1：模块 C 的跨平台 ffmpeg 二进制（打包必需）

目前只有 macOS arm64。**跨平台打包前**必须补齐其它 target 的二进制，否则 `tauri build` 对应平台会失败。命名规则：`<name>-<target-triple>`（Windows 带 `.exe`）。

下载源（martin-riedl，已验证可用）：

| 目标平台 | triple | 文件名 | 下载 URL（ffmpeg，ffprobe 同理换名） |
|---|---|---|---|
| Intel Mac | `x86_64-apple-darwin` | `ffmpeg-x86_64-apple-darwin` | `https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip` |
| Windows x64 | `x86_64-pc-windows-msvc` | `ffmpeg-x86_64-pc-windows-msvc.exe` | `https://ffmpeg.martin-riedl.de/redirect/latest/windows/amd64/release/ffmpeg.zip` |

步骤（以 Intel Mac 为例）：
```bash
cd /tmp
curl -fsSL -o ff.zip "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip"
curl -fsSL -o fp.zip "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffprobe.zip"
unzip -oq ff.zip -d x && unzip -oq fp.zip -d x
cp x/ffmpeg  <项目>/src-tauri/binaries/ffmpeg-x86_64-apple-darwin
cp x/ffprobe <项目>/src-tauri/binaries/ffprobe-x86_64-apple-darwin
chmod +x <项目>/src-tauri/binaries/*
```
Windows 的 zip 内是 `ffmpeg.exe` / `ffprobe.exe`，目标名带 `.exe`。

**git 注意**：`src-tauri/binaries/` 当前约 121MB，未被 `.gitignore` 忽略。要么用 Git LFS 跟踪，要么把 `binaries/` 加入 `.gitignore` 并在 CI/打包脚本里下载。建议后者：写一个 `scripts/fetch-ffmpeg.sh` 在构建前拉取。

### ★ 剩 2：模块 B — DZI 金字塔 + OpenSeadragon（最大块，**完全未做**）

目标：超大图灯箱能 1:1 像素级查看一亿像素，彻底替换现在的 `MAX_RENDER_DIM=4096` CSS 止血。

**推荐方案**：后端切瓦片到缓存目录 + 前端 OpenSeadragon「自定义 tileSource」。不必生成标准 `.dzi` XML——自定义 `getTileUrl` 用 `convertFileSrc` 指向本地瓦片文件，避开 asset 协议下 OpenSeadragon 推导 `_files` 相对 URL 的坑。

#### 后端
新增 `src-tauri/src/core/pyramid.rs`：
1. 解出全尺寸位图：
   - RAW → 复用 `decoder.rs` 的 `RawDecoder`（`decode()` 即内嵌预览优先）。
   - 普通图 → `BitmapDecoder.decode()`。
   - 得到 `DecodedImage { width, height, rgba }` → `image::RgbaImage` → `DynamicImage`。
2. 生成瓦片金字塔（tileSize=256、overlap=0 即可，简化）：
   - `maxLevel = ceil(log2(max(w,h)))`；level L 的图尺寸 = 原图 / 2^(maxLevel-L)。
   - 逐层 `resize`（Triangle），按 256 切块写 `cache_dir/tiles/{path_hash}/{level}/{col}_{row}.jpg`。
   - 复用 `thumbnail.rs` 的路径哈希约定（`DefaultHasher`）。
3. 缓存：目录已存在则跳过生成（首次几秒，之后秒开）。

新增 command（`commands/preview.rs` + `lib.rs` 注册）：
```rust
#[tauri::command]
pub async fn ensure_pyramid(state, path: String)
    -> AppResult<PyramidInfo>  // { tilesDir, width, height, tileSize, maxLevel }
```
`tilesDir` 返回绝对路径，前端用 `convertFileSrc` 拼瓦片 URL。

#### 前端
1. 装库：`npm i openseadragon @types/openseadragon`。
2. `src/api/client.ts`：加 `ensurePyramid(path): Promise<PyramidInfo>`；`types.ts` 加 `PyramidInfo`。
3. `src/components/Lightbox.tsx` 图片分支重写：
   - 调 `ensurePyramid` 拿信息，初始化 OpenSeadragon：
     ```ts
     OpenSeadragon({
       element,
       tileSources: {
         width, height, tileSize, minLevel: 0, maxLevel,
         getTileUrl: (level, x, y) =>
           convertFileSrc(`${tilesDir}/${level}/${x}_${y}.jpg`),
       },
       showNavigator: true, gestureSettingsMouse: { clickToZoom: false },
     });
     ```
   - **删除**这些止血/手写逻辑：`MAX_RENDER_DIM` 段、`renderWidth/renderHeight/extraScale`、手写 `scale/pan/wheel/startDrag/moveDrag/endDrag`、`getPreviewImage` Blob 那套（缩放平移交给 OpenSeadragon）。
   - **保留**：旋转、EXIF 侧栏、前后切换（← →）、视频分支（含刚做的转码兜底）、关闭。
   - 切换条目时 `viewer.open(newTileSource)` 或销毁重建。
4. 验证放大到 100% 时是清晰 1:1 像素（不再是 4096 降采样后 CSS 拉伸的模糊图）。

> 关于 CSP：瓦片走 asset 协议，`tauri.conf.json` 的 `img-src` 已含 `asset: http://asset.localhost`，无需改。

---

## 三、端到端验证清单（目前全部未做）

```bash
cd <项目>
npm run tauri dev        # 起应用（首次 release 依赖编译数分钟）
```
- [ ] **RAW（A）**：用真实富士一亿像素 `.RAF` —— 缩略图正常、大图秒开；找一个无内嵌预览的 RAW 验证 `develop` 兜底。
- [ ] **视频缩略图（C-a）**：目录含视频，网格能看到封面帧（之前是空白）。
- [ ] **sidecar（C-b）**：确认未装系统 ffmpeg 也能取封面/元数据（说明用的是打包二进制；`tauri dev` 会把 `binaries/ffmpeg-<triple>` 复制到 `target/debug/ffmpeg`）。
- [ ] **H.264/H.265（C-c）**：H.264 直接播；macOS 下 H.265 原生播；Windows 下 H.265 触发 `onError` → 转码后可播。
- [ ] **超大图（B）**：一亿像素图放大到 100% 清晰、拖动流畅、不抽搐。
- [ ] **打包**：`npm run tauri build`，确认 DMG 内含 ffmpeg/ffprobe（`*.app/Contents/MacOS/`）。

---

## 四、可选清理

- `Cargo.toml` 的 `stub-backend` feature 实际未被任何 `#[cfg]` 使用，可删（无害保留也行）。
- `binaries/` 的 git 处理（见剩 1）。
