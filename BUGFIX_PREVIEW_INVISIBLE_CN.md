# Bug 诊断：图像预览打开后看不到（白屏）

> 日期：2026-06-25
> 影响：模块 B（OpenSeadragon 瓦片金字塔）接入后，点开图片灯箱看不到图像（视频正常）。
> 相关文件：`src/components/Lightbox.tsx`、`src/styles.css`、`src-tauri/src/core/pyramid.rs`

---

## 一、现象

点击缩略图打开大图灯箱后，图像区域空白（黑/透明），但关闭按钮、计数器、信息面板等 UI 正常。视频不受影响。

## 二、根因（两个确定的逻辑缺陷，叠加导致必然白屏）

灯箱图片分支的设计意图是：先用后端解码的 Blob 图即时显示，等瓦片金字塔 `ensurePyramid` 就绪后切到 OpenSeadragon（OSD）做 1:1 查看。问题出在“切换”的实现上。

### 缺陷 1：Blob 可见性被错误地绑定到「金字塔是否存在」，而非「OSD 是否真的渲染出来了」

[Lightbox.tsx:342](src/components/Lightbox.tsx#L342)：
```tsx
opacity: useOsd ? 0 : 1,   // useOsd = !!(pyramidInfo && !isVideo)
```
只要 `pyramidInfo` 一返回，就立刻把 Blob 图 `opacity:0` 隐藏，把整幅图的可见性**完全押在 OSD 成功渲染**上。只要 OSD 没把瓦片画出来（下面缺陷 2，或瓦片加载失败），Blob 又已被隐藏 → **全黑**。

### 缺陷 2：OSD viewer 的创建存在竞态，缓存命中时根本不会被创建

- OSD 容器是**条件渲染**的：[Lightbox.tsx:346](src/components/Lightbox.tsx#L346)
  ```tsx
  {useOsd && <div ref={osdRef} className="lightbox__osd" />}
  ```
- 创建 viewer 的 effect 依赖 `[pyramidInfo]`：[Lightbox.tsx:185-208](src/components/Lightbox.tsx#L185)
  ```tsx
  useEffect(() => {
    if (!pyramidInfo || !osdRef.current) return;   // ← 容器没挂载就直接 return
    const viewer = OpenSeadragon({ ... });
    ...
  }, [pyramidInfo]);
  ```

主加载里 `getPreviewImage`（Blob）和 `ensurePyramid`（金字塔）是**并发**的。当瓦片**已缓存**时，`ensurePyramid` 只是读一个 `pyramid.json`，**秒回**，往往**早于** Blob 解码完成。于是时序变成：

1. `pyramidInfo` 先就绪 → 但此时 `imageUrl` 还没好，`showBlob=false`，渲染走的是 `解码中...` 分支，**OSD 容器 `<div ref={osdRef}>` 尚未挂载**。
2. OSD effect 触发：`!osdRef.current` → **直接 return，viewer 没被创建**。
3. 之后 `imageUrl` 到达 → `showBlob=true`、`useOsd=true` → 容器才挂载。但 `pyramidInfo` 没再变，**effect 不会重跑** → viewer 永远不创建。
4. 结果：OSD 不存在 + Blob 被缺陷 1 的 `opacity:0` 隐藏 → **白屏**。

> 首次打开某张图时 `ensurePyramid` 要现切瓦片（慢），Blob 反而先到，可能侥幸正常；**第二次打开（缓存命中）必现白屏**。这也解释了“有时能看到、再打开就看不到”的间歇性。

### 次要排查点（确认主因修好后若仍有异常再查）

- **OSD `prefixUrl` 默认指向 CDN**（`//openseadragon.github.io/...`），而 CSP 是 `default-src 'self'`，且 `showNavigator: true` 会去拉 navImages 图标 → 被 CSP 拦。这通常只让导航按钮图标 404，不致白屏，但会污染 console，建议一并处理。
- **瓦片路径/层级**：前端 `getTileUrl → ${tilesDir}/${level}/${x}_${y}.jpg` 与后端 `pyramid.rs` 生成的 `{tiles_dir}/{level}/{col}_{row}.jpg`、`max_level=floor(log2(max_dim))`、tileSize 256、无 overlap **已核对一致**，可能性低。修好主因后用 devtools Network 面板确认瓦片 200 即可。

---

## 三、修复方案

核心原则：**OSD 真正出图之前，绝不隐藏 Blob**；并**消除 viewer 创建的竞态**。

### 改动 1：新增 `osdReady` 状态，用 OSD 的 `open` 事件作为“真正出图”的信号

```tsx
const [osdReady, setOsdReady] = useState(false);
```
- 在主加载 effect 的重置区（[Lightbox.tsx:116-132](src/components/Lightbox.tsx#L116)）加：`setOsdReady(false);`
- Blob 的 opacity 改为由 `osdReady` 决定（而不是 `useOsd`）：
  ```tsx
  opacity: osdReady ? 0 : 1,
  ```
  这样 OSD 没成功出图时 Blob 始终可见，最差也能看到快速预览，不会全黑。

### 改动 2：OSD 容器恒定挂载，消除 ref 竞态

把条件渲染改为始终渲染（仅用 `display` 控制可见），保证 `pyramidInfo` 到达时容器一定已在 DOM：
```tsx
{/* 原：{useOsd && <div ref={osdRef} className="lightbox__osd" />} */}
<div
  ref={osdRef}
  className="lightbox__osd"
  style={{ display: useOsd ? "block" : "none" }}
/>
```
> 注意：保持 `display:none → block` 的切换发生在 `pyramidInfo` 就绪（`useOsd` 变 true）这一帧，effect 紧接其后运行，此时容器已是 `block`（有尺寸），OSD 不会以 0 尺寸初始化。

### 改动 3：在 OSD effect 里监听 `open` 事件并兜底配置

```tsx
useEffect(() => {
  if (!pyramidInfo || !osdRef.current) return;
  const viewer = OpenSeadragon({
    element: osdRef.current,
    prefixUrl: "",            // 不去 CDN 取图标，避免被 CSP 拦
    showNavigator: false,     // 或保留但需自带 navImages
    tileSources: {
      width: pyramidInfo.width,
      height: pyramidInfo.height,
      tileSize: pyramidInfo.tileSize,
      maxLevel: pyramidInfo.maxLevel,
      getTileUrl: (level, x, y) =>
        convertFileSrc(`${pyramidInfo.tilesDir}/${level}/${x}_${y}.jpg`),
    },
    gestureSettingsMouse: { clickToZoom: false },
  });
  viewer.addHandler("open", () => setOsdReady(true));          // ← 真正出图
  viewer.addHandler("open-failed", () => setOsdReady(false));  // 失败保持 Blob 可见
  viewerRef.current = viewer;
  return () => { viewer.destroy(); viewerRef.current = null; setOsdReady(false); };
}, [pyramidInfo]);
```

改动 1+2 是**必须**的（直接解决白屏），改动 3 的 `prefixUrl/showNavigator` 是**降噪兜底**。

---

## 四、验证

1. `npm run tauri dev`，打开一张图：应**立刻看到 Blob 预览**（不再白屏）。
2. 稍候金字塔就绪，画面无缝切到 OSD，可滚轮缩放到 100% 看 1:1 像素。
3. **关闭再打开同一张图**（触发缓存命中竞态路径）：仍应正常显示——这是本 bug 最关键的回归用例。
4. devtools → Network：确认 `…/tiles/{hash}/{level}/{x}_{y}.jpg` 返回 200；Console 无 CSP/瓦片报错。
5. 故意删掉某图的瓦片缓存目录或让 `ensurePyramid` 失败：应**回退显示 Blob**，而不是白屏。
