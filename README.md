# ImageManager — 开发框架

跨平台本地**图像与视频**浏览与管理工具。本仓库当前为**框架骨架**：已搭好分层结构、
模块边界与全部接口（trait / command / TS 类型），业务逻辑以 `unimplemented!()`
和 `TODO` 占位，待后续填充。需求详见 [REQUIREMENTS.md](./REQUIREMENTS.md)。

## 技术栈

- **后端**：Rust + [Tauri 2](https://tauri.app)（`src-tauri/`）
- **前端**：React + TypeScript + Vite（`src/`）
- **打包**：macOS `.dmg` / Windows `.exe`（NSIS）

## 目录结构

```
ImageManager/
├── REQUIREMENTS.md          需求文档（权威来源）
├── package.json             前端依赖与脚本
├── vite.config.ts
├── index.html
├── src/                     前端（React/TS）
│   ├── main.tsx             入口
│   ├── App.tsx              根布局（对应 §3 界面草图）
│   ├── api/
│   │   ├── types.ts         与后端 models 对齐的 TS 类型
│   │   └── client.ts        invoke 封装，前端调用后端的唯一入口
│   └── components/          UI 组件壳（FilterBar / ThumbnailGrid / Lightbox / …）
└── src-tauri/               后端（Rust）
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/        Tauri 2 权限集
    └── src/
        ├── main.rs / lib.rs 入口、注册 command 与共享状态
        ├── state.rs         AppState（依赖注入容器）
        ├── core/            领域层：模型 + 服务接口（trait）
        │   ├── models.rs    ImageItem / ExifSummary / VideoMeta / BrowseQuery …
        │   ├── error.rs     AppError / AppResult
        │   ├── formats.rs   格式大类（RAW/非RAW/视频）与扩展名注册表
        │   ├── scanner.rs   目录扫描接口
        │   ├── decoder.rs   RAW / 位图解码接口
        │   ├── exif.rs      EXIF 读取接口
        │   ├── video.rs     视频封面帧 + 元数据接口（FFmpeg）
        │   ├── thumbnail.rs 缩略图缓存接口（§2.1.4，含视频封面）
        │   └── config.rs    偏好持久化接口（§4.2）
        ├── classifier/      分类器插件框架（§4.1）
        │   ├── base.rs      Classifier trait（对应文档 BaseClassifier）
        │   ├── date_classifier.rs / type_classifier.rs / camera_classifier.rs
        │   └── mod.rs       ClassifierRegistry（注册 + 列举）
        ├── fileops/         文件操作
        │   ├── executor.rs  计划展开 + 冲突处理 + 移动/复制
        │   └── log.rs       操作日志 + 撤销（§2.2.4）
        └── commands/        Tauri IPC 命令层（前端入口）
            ├── preview.rs   browse / thumbnail / exif / preview
            ├── classify.rs  rules / preview / execute / log / undo
            └── settings.rs  cache 统计/清理/上限 + 偏好读写
```

## 架构分层

```
前端 (React)  ──invoke──►  commands/*  ──►  core / classifier / fileops
   types.ts                (IPC 层)         (领域逻辑，trait + 实现)
   client.ts                                       │
                                          AppState 注入服务实例
```

- **core** 只定义数据与接口，不依赖 Tauri，便于单测与替换实现。
- **commands** 只做编排与错误归并，薄。
- **classifier** 为插件式：新增规则 = 实现 `Classifier` + 在 `ClassifierRegistry` 注册，
  不改核心（满足 §4.1）。
- 前端 `api/types.ts` 与后端 `core/models.rs` 字段一一对应（后端为权威来源）。

## 扩展点

| 需求 | 接口 | 位置 |
|------|------|------|
| 新分类规则 | `Classifier` trait | `classifier/base.rs` |
| 新图像格式 | `FormatRegistry::register_custom` | `core/formats.rs` |
| 新解码后端 | `ImageDecoder` + `DecoderRegistry::register` | `core/decoder.rs` |
| 视频封面 / 元数据 | `VideoService` trait | `core/video.rs` |
| 缓存策略 | `ThumbnailCache` trait | `core/thumbnail.rs` |
| 配置项 | `Preferences` 字段 | `core/config.rs` |

## 开发

```bash
npm install            # 安装前端依赖
npm run tauri dev      # 启动开发（前端 + Rust 后端）
npm run tauri build    # 打包 .dmg / .exe
```

> 当前所有后端服务装配于 `AppState::bootstrap()` 与各 command，均为占位
> （`unimplemented!()`）。按上表逐个实现接口即可点亮对应功能，框架结构无需改动。
