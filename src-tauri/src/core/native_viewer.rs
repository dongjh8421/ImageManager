//! 原生图像查看器（替代 WebView 的 <img> + CSS zoom 方案）。
//!
//! 使用 winit 创建原生窗口，后端解码图像为 RGBA 像素缓冲，softbuffer 直接写入窗口
//! 表面。无 WebView 约束，不受浏览器/GPU 纹理上限限制。

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;

use winit::dpi::PhysicalSize;
use winit::event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::WindowAttributes;

use super::decoder::DecoderRegistry;
use super::error::AppResult;

pub fn run_native_lightbox(path: String, decoders: DecoderRegistry) -> AppResult<()> {
    let source = PathBuf::from(&path);
    let file_name = source
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let decoder = decoders.pick(&ext).ok_or_else(|| {
        crate::core::error::AppError::UnsupportedFormat(format!("无法解码: {ext}"))
    })?;
    let decoded = decoder.decode(&source)?;
    let (img_w, img_h) = (decoded.width as usize, decoded.height as usize);
    let rgba = decoded.rgba;

    let event_loop = EventLoop::new()
        .map_err(|e| crate::core::error::AppError::Other(format!("EventLoop: {e}")))?;
    let window_attrs = WindowAttributes::default()
        .with_title(format!("{file_name} - {img_w}x{img_h}"))
        .with_inner_size(PhysicalSize::new(1200u32, 900u32));
    let window = Rc::new(
        event_loop
            .create_window(window_attrs)
            .map_err(|e| crate::core::error::AppError::Other(format!("Window: {e}")))?,
    );
    let context = softbuffer::Context::new(Rc::clone(&window))
        .map_err(|e| crate::core::error::AppError::Other(format!("Surface context: {e}")))?;
    let mut surface = softbuffer::Surface::new(&context, Rc::clone(&window))
        .map_err(|e| crate::core::error::AppError::Other(format!("Surface: {e}")))?;

    let mut zoom: f64 = 1.0;
    let mut cx: f64 = 0.0;
    let mut cy: f64 = 0.0;
    let mut dragging = false;
    let mut drag_last: Option<(f64, f64)> = None;
    let mut needs_initial_redraw = true;

    #[allow(deprecated)]
    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);
            match event {
                Event::AboutToWait if needs_initial_redraw => {
                    needs_initial_redraw = false;
                    window.request_redraw();
                }
                Event::WindowEvent { event, .. } => match event {
                    WindowEvent::CloseRequested => elwt.exit(),
                    WindowEvent::Resized(PhysicalSize { width, height }) => {
                        if let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) {
                            surface.resize(w, h).ok();
                        }
                        window.request_redraw();
                    }
                    WindowEvent::RedrawRequested => {
                        let size = window.inner_size();
                        let (ww, wh) = (size.width as usize, size.height as usize);
                        if ww == 0 || wh == 0 {
                            return;
                        }
                        let fit = (ww as f64 / img_w as f64).min(wh as f64 / img_h as f64);
                        let z = fit * zoom;
                        let vw = ((ww as f64 / z).round() as usize).clamp(1, img_w);
                        let vh = ((wh as f64 / z).round() as usize).clamp(1, img_h);
                        let vx = ((-cx / z + img_w as f64 / 2.0 - vw as f64 / 2.0).round()
                            as isize)
                            .clamp(0, img_w as isize - vw as isize) as usize;
                        let vy = ((-cy / z + img_h as f64 / 2.0 - vh as f64 / 2.0).round()
                            as isize)
                            .clamp(0, img_h as isize - vh as isize) as usize;
                        if let Ok(mut buf) = surface.buffer_mut() {
                            for wy in 0..wh {
                                let sy = vy + wy * vh / wh.max(1);
                                let row = sy.min(img_h - 1) * img_w * 4;
                                for wx in 0..ww {
                                    let sx = vx + wx * vw / ww.max(1);
                                    let i = row + sx.min(img_w - 1) * 4;
                                    buf[wy * ww + wx] = (rgba[i] as u32) << 16
                                        | (rgba[i + 1] as u32) << 8
                                        | (rgba[i + 2] as u32);
                                }
                            }
                            buf.present().ok();
                        }
                    }
                    WindowEvent::MouseWheel { delta, .. } => {
                        let amount = match delta {
                            MouseScrollDelta::LineDelta(_, y) => y as f64,
                            MouseScrollDelta::PixelDelta(pos) => pos.y / 120.0,
                        };
                        let old = zoom;
                        zoom = (zoom * (1.0 + amount * 0.1)).clamp(0.1, 20.0);
                        cx *= zoom / old;
                        cy *= zoom / old;
                        window.request_redraw();
                    }
                    WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                        ElementState::Pressed => {
                            dragging = true;
                            drag_last = None;
                        }
                        ElementState::Released => {
                            dragging = false;
                            drag_last = None;
                        }
                    },
                    WindowEvent::CursorMoved { position, .. } => {
                        if dragging {
                            if let Some((last_x, last_y)) = drag_last {
                                cx += position.x - last_x;
                                cy += position.y - last_y;
                                window.request_redraw();
                            }
                            drag_last = Some((position.x, position.y));
                        }
                    }
                    WindowEvent::KeyboardInput {
                        event: KeyEvent { state: ElementState::Pressed, logical_key: key, .. },
                        ..
                    } => {
                        if matches!(key, Key::Named(NamedKey::Escape)) {
                            elwt.exit();
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        })
        .map_err(|e| crate::core::error::AppError::Other(format!("EventLoop run: {e}")))
}
