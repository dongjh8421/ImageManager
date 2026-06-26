//! 视频处理接口（需求 §2.1.3 / §2.1.4）。
//!
//! 负责提取视频封面帧（首帧/关键帧，供缩略图缓存复用）与读取视频元数据
//! （时长、编码、帧率、录制时间等），以及把不被 WebView 直接支持的编码转码为
//! 浏览器可播放的 H.264 MP4。
//!
//! 通过调用 ffmpeg/ffprobe 命令实现：优先使用与主程序同目录打包的 sidecar
//! 二进制（Tauri externalBin），找不到再回退系统 PATH。这样发布版自带 ffmpeg，
//! 用户无需自行安装。

use std::path::{Path, PathBuf};

use super::decoder::DecodedImage;
use super::error::{AppError, AppResult};
use super::models::VideoMeta;

/// 视频服务：封面帧 + 元数据 + 转码兜底。
pub trait VideoService: Send + Sync {
    fn supports(&self, ext: &str) -> bool;
    fn extract_poster(&self, path: &Path, at_secs: Option<f64>) -> AppResult<DecodedImage>;
    fn read_metadata(&self, path: &Path) -> AppResult<VideoMeta>;
    /// 把视频转码为浏览器可直接播放的 H.264 MP4，返回输出文件路径。
    /// 用于 Windows WebView2 等无法直接播放 H.265/HEVC 时的兜底。
    /// 同源文件只转一次（按路径哈希缓存到 out_dir）。
    fn transcode_to_h264(&self, path: &Path, out_dir: &Path) -> AppResult<PathBuf>;
}

/// 解析 ffmpeg/ffprobe 可执行文件路径。
///
/// 优先使用与主程序同目录的打包 sidecar（Tauri 把 externalBin 复制到主程序旁，
/// 文件名去掉 target-triple 后缀）；找不到则回退系统 PATH 中的同名命令，
/// 方便开发期或未打包场景使用系统 ffmpeg。
fn resolve_sidecar(name: &str) -> String {
    let bin_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(&bin_name);
            if candidate.exists() {
                return candidate.to_string_lossy().into_owned();
            }
        }
    }
    name.to_string()
}

fn json_str<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(|v| v.as_str()).filter(|s| !s.is_empty())
}

fn first_tag_string(tags: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| json_str(tags, key).map(str::to_string))
}

fn fill_video_tags(meta: &mut VideoMeta, tags: &serde_json::Value) {
    if meta.date_recorded.is_none() {
        meta.date_recorded = first_tag_string(
            tags,
            &[
                "creation_time",
                "date",
                "com.apple.quicktime.creationdate",
                "com.apple.quicktime.creation_date",
            ],
        );
    }
    if meta.device_model.is_none() {
        meta.device_model = first_tag_string(
            tags,
            &[
                "com.apple.quicktime.model",
                "com.apple.quicktime.make",
                "model",
                "make",
                "encoder",
            ],
        );
    }
}

/// 快速读取视频录制日期，供目录扫描排序/筛选使用。
pub fn read_video_date_taken(path: &Path) -> Option<String> {
    FfmpegVideoService.read_metadata(path).ok()?.date_recorded
}

/// 基于 FFmpeg 的实现（调用 ffmpeg/ffprobe，sidecar 优先）。
pub struct FfmpegVideoService;

impl VideoService for FfmpegVideoService {
    fn supports(&self, ext: &str) -> bool {
        let ext = ext.trim_start_matches('.').to_lowercase();
        matches!(
            ext.as_str(),
            "mp4"
                | "mov"
                | "m4v"
                | "avi"
                | "mkv"
                | "webm"
                | "wmv"
                | "flv"
                | "mpg"
                | "mpeg"
                | "3gp"
                | "mts"
                | "m2ts"
        )
    }

    fn extract_poster(&self, path: &Path, at_secs: Option<f64>) -> AppResult<DecodedImage> {
        use std::process::Command;

        let time = at_secs.unwrap_or(0.0);
        let tmp = std::env::temp_dir().join(format!(
            "imagemanager_poster_{}.png",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));

        let status = Command::new(resolve_sidecar("ffmpeg"))
            .args([
                "-ss",
                &format!("{}", time),
                "-i",
                &path.to_string_lossy(),
                "-vframes",
                "1",
                "-q:v",
                "2",
                "-y",
                &tmp.to_string_lossy(),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| AppError::Decode(format!("无法启动 ffmpeg: {}", e)))?;

        if !status.success() {
            // fallback: 返回 1x1 黑帧
            return Ok(DecodedImage {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            });
        }

        let img =
            image::open(&tmp).map_err(|e| AppError::Decode(format!("封面帧读取失败: {}", e)))?;
        let rgba = img.to_rgba8();
        let _ = std::fs::remove_file(&tmp);
        Ok(DecodedImage {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }

    fn read_metadata(&self, path: &Path) -> AppResult<VideoMeta> {
        use std::process::Command;

        let output = Command::new(resolve_sidecar("ffprobe"))
            .args([
                "-v",
                "quiet",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
                &path.to_string_lossy(),
            ])
            .output()
            .map_err(|e| AppError::Decode(format!("无法启动 ffprobe: {}", e)))?;

        if !output.status.success() {
            return Ok(VideoMeta::default());
        }

        let json: serde_json::Value =
            serde_json::from_slice(&output.stdout).unwrap_or(serde_json::Value::Null);

        let mut meta = VideoMeta::default();

        if let Some(format) = json.get("format") {
            meta.duration_secs = format
                .get("duration")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<f64>().ok());
            meta.bit_rate = format
                .get("bit_rate")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<u64>().ok());
            if let Some(tags) = format.get("tags") {
                fill_video_tags(&mut meta, tags);
            }
        }

        if let Some(streams) = json.get("streams").and_then(|v| v.as_array()) {
            for stream in streams {
                let codec_type = stream
                    .get("codec_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if codec_type == "video" {
                    if let Some(tags) = stream.get("tags") {
                        fill_video_tags(&mut meta, tags);
                    }
                    meta.codec = stream
                        .get("codec_name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    meta.dimensions = match (
                        stream.get("width").and_then(|v| v.as_u64()),
                        stream.get("height").and_then(|v| v.as_u64()),
                    ) {
                        (Some(w), Some(h)) => Some((w as u32, h as u32)),
                        _ => None,
                    };
                    if let Some(rf) = stream.get("r_frame_rate").and_then(|v| v.as_str()) {
                        let parts: Vec<&str> = rf.split('/').collect();
                        if parts.len() == 2 {
                            if let (Ok(num), Ok(den)) =
                                (parts[0].parse::<f32>(), parts[1].parse::<f32>())
                            {
                                if den != 0.0 {
                                    meta.frame_rate = Some(num / den);
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(meta)
    }

    fn transcode_to_h264(&self, path: &Path, out_dir: &Path) -> AppResult<PathBuf> {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        use std::process::Command;

        std::fs::create_dir_all(out_dir).ok();
        // 输出文件名基于源路径哈希，避免对同一文件重复转码。
        let mut hasher = DefaultHasher::new();
        path.to_string_lossy().hash(&mut hasher);
        let out = out_dir.join(format!("{:016x}.mp4", hasher.finish()));
        if out.exists() {
            return Ok(out);
        }

        // 转 H.264 + AAC，faststart 便于边下边播。preset veryfast 在质量与速度间折中。
        let status = Command::new(resolve_sidecar("ffmpeg"))
            .args([
                "-i",
                &path.to_string_lossy(),
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-movflags",
                "+faststart",
                "-y",
                &out.to_string_lossy(),
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| AppError::Decode(format!("无法启动 ffmpeg 转码: {}", e)))?;

        if !status.success() {
            return Err(AppError::Decode(format!(
                "视频转码失败: {}",
                path.display()
            )));
        }
        Ok(out)
    }
}
