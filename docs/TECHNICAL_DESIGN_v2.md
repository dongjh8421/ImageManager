# ImageManager 技术设计文档 v2.0

> Qt + Rust 重构版。替代 Tauri + React。
> 日期：2026-06-25

---

## 1. 技术选型

### 1.1 为什么放弃 Tauri

| 问题 | 说明 |
|------|------|
| GPU 纹理上限 8192px | WebView 硬限制。一亿像素缩放必然降采样 |
| winit+Tauri 事件循环冲突 | 两个 `NSApplication` 不能共存 |
| img CSP/协议限制 | Tauri asset 协议无法可靠服务缓存目录文件 |
| 调试困难 | 前端→IPC→Rust 三层调用链，问题定位复杂 |

### 1.2 Qt + Rust 的优势

| 维度 | 效果 |
|------|------|
| QGraphicsView | 2005 年就能看 10 亿像素图。瓦片 + GPU 纹理管理由 Qt 内置，无尺寸上限 |
| QPixmap/QImage | 直接 GPU 纹理，缩放拖动显卡加速，不做 CPU 逐像素搬运 |
| 单一进程 | 无 IPC 边界，无事件循环冲突，调试一条调用栈直通 |
| RAW/EXIF/缩略图 | Rust 生态成熟（rawler/kamadak-exif/image），FFI 传给 Qt |
| 视频 | Qt Multimedia 原生播放；ffmpeg sidecar 兜底转码 |
| 跨平台 | macOS Cocoa / Windows Win32，Qt 自动处理 |

### 1.3 方案：C++ 壳 + Rust 核心

```
┌── Qt/C++ (UI + 集成) ─────────────────────┐
│                                            │
│  QMainWindow                               │
│  ├── QToolBar (筛选/搜索/排序)               │
│  ├── QGraphicsView (缩略图网格 + 大图查看)    │
│  ├── QDockWidget (EXIF 面板)                │
│  ├── QDialog (分类/设置)                     │
│  └── QMediaPlayer (视频播放)                 │
│                                            │
│  ── FFI bridge (C ABI) ──                  │
│                                            │
└────────────────┬───────────────────────────┘
                 │
┌── Rust (静态库 libimagemanager_core.a) ────┐
│                                            │
│  core/                                     │
│  ├── decoder.rs     RAW/Bitmap 解码         │
│  ├── exif.rs        EXIF 读取               │
│  ├── scanner.rs     目录扫描                │
│  ├── thumbnail.rs   缩略图生成+缓存          │
│  ├── video.rs       视频元数据+封面帧        │
│  ├── formats.rs     格式注册表              │
│  └── pyramid.rs     瓦片金字塔（可选加速）    │
│                                            │
│  classifier/                               │
│  ├── base.rs        分类器 trait             │
│  ├── date_classifier.rs                     │
│  ├── type_classifier.rs                     │
│  └── camera_classifier.rs                   │
│                                            │
│  fileops/                                   │
│  ├── executor.rs    文件移动/复制/撤销        │
│  └── log.rs         操作日志                 │
│                                            │
│  config.rs          偏好持久化               │
│                                            │
│  bridge.rs          C ABI 导出层            │
│  ├── scan_directory(dir, opts) → Vec<Item> │
│  ├── decode_image(path) → (w, h, rgba)     │
│  ├── read_exif(path) → ExifSummary         │
│  ├── generate_thumbnail(path) → jpeg_bytes  │
│  ├── extract_video_meta(path) → VideoMeta   │
│  ├── classify(plan, opts) → actions         │
│  ├── load_prefs() / save_prefs(prefs)       │
│  └── ...                                    │
└────────────────────────────────────────────┘
```

### 1.4 依赖清单

**Rust (Cargo.toml)**
```toml
[dependencies]
rawler = "0.6"           # RAW 解码 (dnglab)
kamadak-exif = "0.5"     # EXIF 解析
image = "0.25"           # JPEG/PNG 编解码
walkdir = "2"            # 目录遍历
serde = "1"              # 序列化
serde_json = "1"
thiserror = "2"
chrono = "0.4"

[lib]
crate-type = ["staticlib"]   # 编译为 .a 供 C++ 链接
```

**C++ (CMakeLists.txt)**
```cmake
find_package(Qt6 REQUIRED COMPONENTS Widgets Multimedia)
target_link_libraries(imagemanager PRIVATE
    Qt6::Widgets Qt6::Multimedia
    imagemanager_core   # Rust 静态库
)
```

**打包**：macOS `macdeployqt` → `.dmg`；Windows `windeployqt` + NSIS → `.exe`

---

## 2. 模块设计

### 2.1 大图查看器（核心难点）

#### 2.1.1 方案：QGraphicsView 瓦片金字塔

```
QGraphicsScene
└── QGraphicsPixmapItem (level 0, 原图)
    ├── tile(0,0) tile(0,1) ... tile(45,34)     ← 256×256 瓦片
    └── 按需加载：可视区域内才创建 QGraphicsPixmapItem
```

**流程**：
1. Rust 解码全分辨率 RGBA
2. 生成瓦片金字塔（level 0..N，每层减半）
3. 瓦片落盘缓存到 `~/.imagemanager/cache/tiles/{hash}/`
4. QGraphicsView 加载当前 zoom 对应层级的可见瓦片
5. 缩放时切换层级，拖动时加载边缘瓦片
6. Qt 内部 GPU 纹理管理 → 无尺寸上限

**关键参数**：
- 瓦片尺寸：256×256 px
- 金字塔层数：floor(log₂(max(w,h)))
- 缓存命中：秒开

#### 2.1.2 与 Rust pyramid.rs 的关系

现有 `pyramid.rs` 已实现瓦片生成逻辑。Qt 侧只需读取瓦片文件显示，无需重新实现。

### 2.2 缩略图网格

**方案**：QGraphicsView + 虚拟化

```
QGraphicsScene
└── 只创建可见行+预加载行的 QGraphicsPixmapItem
    ├── 每行高度固定 180px+margin
    └── 滚动时回收/复用 Item
```

- 缩略图由 Rust `generate_thumbnail()` 生成 256px JPEG
- QPixmap 直接从内存加载（不写磁盘再读）
- 异步加载：后台线程预取，UI 线程显示占位符

### 2.3 视频播放

- **Qt Multimedia (QMediaPlayer)**：系统原生编解码器
- macOS：VideoToolbox 硬解 H.264/H.265
- Windows：Media Foundation。H.265 不可用时回调 Rust `transcode_to_h264`
- ffmpeg sidecar 随应用打包，Rust `resolve_sidecar()` 优先用打包版本

### 2.4 RAW 解码策略

| 场景 | 路径 | 耗时 |
|------|------|------|
| 缩略图 | `raw_decode_full` → 内嵌 JPEG 预览（rawler `full_image`）→ 缩放到 256px | <100ms |
| 大图查看 | 内嵌 JPEG 预览（如有）→ 直接显示；无内嵌 → rawler demosaic | 0.5-3s |
| 瓦片生成 | 首次查看时生成金字塔（复用 `ensure_pyramid` 逻辑） | 2-5s |

### 2.5 EXIF 读取

```
read_exif(path)
  ├── kamadak-exif::read_from_container  ← JPEG/TIFF 路径
  └── 失败 → raw_fallback                ← RAW 路径
       └── extract_largest_embedded_jpeg  ← 从 RAW 中提取内嵌 JPEG 原始字节
            └── kamadak-exif::read_from_container ← 从 JPEG 字节解析
```

### 2.6 分类器框架（保留现有设计）

```rust
pub trait Classifier: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn classify(&self, files: &[ImageItem], options: &ClassifyOptions) -> AppResult<ClassifyPlan>;
}
```

Qt 侧：
- `ClassifyDialog` 收集参数 → 调 Rust `classify()`
- `previewClassification()` → 返回 `Vec<PlannedAction>` 列表展示
- `executeClassification()` → 执行并返回 `ExecuteResult`
- `undoOperation()` → 回退

---

## 3. 数据流

### 3.1 目录扫描

```
Qt: 用户选择目录 dir
  → Rust scan_directory(dir, recursive, categories, sort_by, sort_order, date_filters)
  → 返回 Vec<ImageItem> (path, filename, extension, category, size, date_taken, has_pair)
Qt: 更新缩略图网格
```

### 3.2 缩略图加载

```
Qt: 滚动到某行
  → 检查 disk cache (path_hash → cache_dir)
  → 未命中: Rust generate_thumbnail(path) → jpeg_bytes
  → QPixmap::loadFromData(jpeg_bytes)
  → 写入 disk cache
  → 设置 QGraphicsPixmapItem::setPixmap()
```

### 3.3 大图查看

```
Qt: 双击缩略图
  → 打开 QGraphicsView 全屏窗口
  → Rust ensure_pyramid(path) → PyramidInfo (tiles_dir, w, h, tileSize, maxLevel)
  → QGraphicsScene 加载 level 0 瓦片 (初始化显示缩小全景)
  → 用户滚轮缩放:
      ├── 计算当前 zoom 层级
      ├── 加载对应 level 的可见瓦片
      └── Qt GPU 渲染
  → ← → 切换前后图片
  → ESC 关闭
```

### 3.4 分类执行

```
Qt: 填写分类参数 → "预览"
  → Rust preview_classification(dir, rule, options, request)
  → Qt 展示预览列表
Qt: "确认执行"
  → Rust execute_classification(actions, request)
  → 返回 (succeeded, skipped, failed)
Qt: "撤销"
  → Rust undo_operation(target_root, batch_id)
```

---

## 4. 项目结构

```
ImageManager/
├── CMakeLists.txt              # 顶层 CMake
├── src/
│   ├── main.cpp                # QApplication 入口
│   ├── mainwindow.h/cpp        # 主窗口
│   ├── thumbnailgrid.h/cpp     # 缩略图网格 (QGraphicsView)
│   ├── imageviewer.h/cpp       # 大图查看器 (QGraphicsView)
│   ├── videoplayer.h/cpp       # 视频播放器
│   ├── classifydialog.h/cpp    # 分类对话框
│   ├── settingsdialog.h/cpp    # 设置对话框
│   ├── exifpanel.h/cpp         # EXIF 信息面板
│   └── bridge.h                # Rust FFI 头文件
├── core/                       # Rust 核心库
│   ├── Cargo.toml
│   ├── cbindgen.toml           # 生成 C 头文件
│   └── src/
│       ├── lib.rs              # 库入口 + C ABI 导出
│       ├── bridge.rs           # FFI 桥接层
│       ├── decoder.rs          # (移植)
│       ├── exif.rs             # (移植)
│       ├── scanner.rs          # (移植)
│       ├── thumbnail.rs        # (移植)
│       ├── video.rs            # (移植)
│       ├── formats.rs          # (移植)
│       ├── pyramid.rs          # (移植)
│       ├── models.rs           # (移植)
│       ├── error.rs            # (移植)
│       ├── config.rs           # (移植)
│       ├── classifier/         # (移植)
│       │   ├── mod.rs
│       │   ├── base.rs
│       │   ├── date_classifier.rs
│       │   ├── type_classifier.rs
│       │   └── camera_classifier.rs
│       └── fileops/            # (移植)
│           ├── mod.rs
│           ├── executor.rs
│           └── log.rs
├── binaries/                   # ffmpeg/ffprobe sidecar
│   ├── ffmpeg-aarch64-apple-darwin
│   ├── ffprobe-aarch64-apple-darwin
│   ├── ffmpeg-x86_64-apple-darwin
│   ├── ffprobe-x86_64-apple-darwin
│   ├── ffmpeg-x86_64-pc-windows-msvc.exe
│   └── ffprobe-x86_64-pc-windows-msvc.exe
├── scripts/
│   └── fetch-ffmpeg.sh
└── docs/
    ├── REQUIREMENTS_v2.md
    └── TECHNICAL_DESIGN_v2.md
```

---

## 5. 构建系统

### 5.1 CMake + Cargo 协作

```cmake
# CMakeLists.txt
set(RUST_CORE_DIR "${CMAKE_SOURCE_DIR}/core")

# 构建 Rust 静态库
add_custom_target(rust_core ALL
    COMMAND cargo build --release --manifest-path "${RUST_CORE_DIR}/Cargo.toml"
    COMMENT "Building Rust core library"
)

# 链接
target_link_libraries(imagemanager PRIVATE
    "${RUST_CORE_DIR}/target/release/libimagemanager_core.a"
    # macOS 系统框架
    "-framework AppKit" "-framework CoreVideo" "-framework CoreMedia"
)
```

### 5.2 FFI 桥接

使用 `cbindgen` 从 Rust 自动生成 C 头文件：

```rust
// core/src/bridge.rs
#[no_mangle]
pub extern "C" fn scan_directory(
    dir: *const c_char,
    // ... options as individual params
    result_len: *mut usize,
) -> *mut ImageItemC { ... }
```

Qt 侧 `bridge.h`：
```c
typedef struct { const char* path; const char* file_name; /* ... */ } ImageItemC;
ImageItemC* scan_directory(const char* dir, /* ... */, size_t* result_len);
void free_item_array(ImageItemC* ptr, size_t len);
```

### 5.3 打包

**macOS**:
```bash
cargo build --release
cmake --build . --config Release
macdeployqt ImageManager.app -dmg
# 复制 ffmpeg sidecar 到 .app/Contents/MacOS/
```

**Windows**:
```bash
cargo build --release --target x86_64-pc-windows-msvc
cmake --build . --config Release
windeployqt ImageManager.exe
makensis installer.nsi
```

---

## 6. 移植策略

### 6.1 Rust 代码复用

现有 Rust 代码约 3500 行，模块化良好。90% 可直接复用：

| 模块 | 复用度 | 改动 |
|------|--------|------|
| `decoder.rs` | 100% | 无 |
| `exif.rs` | 100% | 无 |
| `scanner.rs` | 100% | 无 |
| `thumbnail.rs` | 90% | 返回类型改为 `Vec<u8>`（JPEG 字节），不依赖 Tauri IPC |
| `video.rs` | 95% | 去掉 tauri 依赖，`resolve_sidecar` 改成普通函数 |
| `formats.rs` | 100% | 无 |
| `pyramid.rs` | 100% | 无 |
| `classifier/*` | 100% | 无 |
| `fileops/*` | 100% | 无 |
| `config.rs` | 95% | 去掉 Tauri State 依赖 |
| `models.rs` | 80% | 去掉 serde rename（C ABI 不需要） |

### 6.2 新增：bridge.rs

~200 行。将 Rust trait 对象转为 C ABI 函数：

```
scan_directory() → Vec<ImageItem>
decode_image() → (w, h, rgba_bytes)
read_exif() → ExifSummary
generate_thumbnail() → jpeg_bytes
extract_video_meta() → VideoMeta
ensure_pyramid() → PyramidInfo
classify() → ClassifyPlan
execute_classify() → ExecuteResult
undo_classify() → ()
load_prefs() → Preferences
save_prefs() → ()
```

### 6.3 Qt 侧重写

约 1500-2000 行 C++。对应原 React 前端每个组件：

| React 组件 | Qt 替代 |
|-----------|---------|
| `App.tsx` | `MainWindow` |
| `FilterBar.tsx` | `QToolBar` + QCheckBox |
| `Toolbar.tsx` | `QToolBar` + QComboBox + QLineEdit |
| `ThumbnailGrid.tsx` | `ThumbnailGrid` (QGraphicsView) |
| `Lightbox.tsx` | `ImageViewer` (QGraphicsView 全屏) |
| `ClassifyDialog.tsx` | `ClassifyDialog` (QDialog) |
| `SettingsDialog.tsx` | `SettingsDialog` (QDialog) |
| `StatusBar.tsx` | `QStatusBar` |
| `ClassifyBar.tsx` | `QToolBar` button |

### 6.4 预估工作量

| 阶段 | 内容 | 预计 |
|------|------|------|
| 1. Rust bridge | 写 bridge.rs + C ABI 导出 | 2天 |
| 2. 主窗口 + 缩略图 | MainWindow + ThumbnailGrid | 3天 |
| 3. 大图查看器 | ImageViewer + QGraphicsView 瓦片 | 3天 |
| 4. 视频播放 | QMediaPlayer + 转码集成 | 1天 |
| 5. 分类+设置 | 对话框 | 2天 |
| 6. 打包 | macdeployqt/windeployqt | 1天 |
| **合计** | | **12天** |

---

## 7. 风险与缓解

| 风险 | 缓解 |
|------|------|
| Qt6 许可证 | LGPL v3。动态链接 Qt DLL → 无需开源；静态链接需提供目标文件。推荐动态链接 |
| Rust → C ABI 字符串管理 | 统一使用 `char*` + 调用方释放。或返回 JSON 字符串简化 |
| QGraphicsView 100MP 性能 | 已有大量成功案例（digiKam, nomacs）。256px 瓦片金字塔是标准做法 |
| macOS Windows 双平台维护 | Qt 抽象 95% 平台差异。仅 video/font 等少数需要 `#ifdef` |
