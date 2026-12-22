//! Windows raster presentation, independent of OpenGL/WGL, egui-winit for input.
#![cfg(all(target_os = "windows", feature = "native"))]
use crate::{
    study::Study,
    ui::{App, probe::Software},
};
use anyhow::{Context as _, Result, bail, ensure};
use egui::{Context, ViewportId};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows_sys::Win32::Graphics::Gdi::*;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::windows::WindowAttributesExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Icon, Window, WindowId},
};

fn display(window: &Window, buf: &mut [u8], w: usize, h: usize) -> Result<()> {
    ensure!(buf.len() == 4 * w * h, "GDI · Abmessungen / Dimensioni");
    let RawWindowHandle::Win32(hnd) = window.window_handle()?.as_raw() else {
        bail!("Win32")
    };
    for pixel in buf.chunks_exact_mut(4) {
        pixel.swap(0, 2)
    }
    // SAFETY: BITMAPINFO with all zero fields and RGBQUAD is valid. The device
    // context belongs to this live winit window and is released on the same thread.
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    let header = &mut info.bmiHeader;
    header.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    header.biWidth = w as i32;
    header.biHeight = -(h as i32);
    header.biPlanes = 1;
    header.biBitCount = 32;
    header.biCompression = BI_RGB;
    let handle = hnd.hwnd.get() as *mut std::ffi::c_void;
    // SAFETY: w, h are bounded before allocation, each top-down row is 4*w bytes.
    // Both input pointers are valid until the synchronous OS call has returned.
    let lines = unsafe {
        let dc = GetDC(handle);
        ensure!(!dc.is_null(), "GDI · GetDC");
        let n = SetDIBitsToDevice(
            dc,
            0,
            0,
            w as u32,
            h as u32,
            0,
            0,
            0,
            h as u32,
            buf.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(handle, dc);
        n
    };
    ensure!(lines > 0, "GDI · Darstellung / Visualizzazione");
    Ok(())
}
struct Presenter {
    window: Option<Window>,
    input: Option<egui_winit::State>,
    app: App,
    ctx: Context,
    cpu: Software,
    repaint: Instant,
    probe: Option<PathBuf>,
    frames: usize,
    error: Option<anyhow::Error>,
}
impl Presenter {
    fn create(&mut self, active: &ActiveEventLoop) -> Result<()> {
        let image = crate::ui::style::png(include_bytes!("../assets/Icon.png"));
        let icon = Icon::from_rgba(
            image
                .pixels
                .iter()
                .flat_map(|p| p.to_srgba_unmultiplied())
                .collect(),
            image.width() as u32,
            image.height() as u32,
        )?;
        let (w, h) = if self.probe.is_some() {
            (1280., 760.)
        } else {
            (1440., 900.)
        };
        let attrs = Window::default_attributes()
            .with_taskbar_icon(Some(icon.clone()))
            .with_window_icon(Some(icon))
            .with_title("KIONOV.buildingphysics")
            .with_inner_size(LogicalSize::new(w, h))
            .with_min_inner_size(LogicalSize::new(660., 540.));
        let window = active.create_window(attrs)?;
        self.input = Some(egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(8192),
        ));
        window.request_redraw();
        self.window = Some(window);
        Ok(())
    }
    fn draw(&mut self, active: &ActiveEventLoop) -> Result<()> {
        let window = self.window.as_ref().context("Windows")?;
        let input = self.input.as_mut().context("egui")?;
        self.repaint = Instant::now() + Duration::from_secs(8);
        let size = window.inner_size();
        let w = size.width as usize;
        let h = size.height as usize;
        if w == 0 || h == 0 || window.is_minimized() == Some(true) {
            return Ok(());
        }
        ensure!(
            w.saturating_mul(h) <= 48_000_000,
            "Windows · Fenstergröße / Dimensione finestra"
        );
        let mut raw = input.take_egui_input(window);
        raw.viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(window.scale_factor() as f32);
        let mut out = self.ctx.run(raw, |ctx| self.app.paint(ctx));
        if self.app.exit_requested() {
            active.exit();
            return Ok(());
        }
        input.handle_platform_output(window, std::mem::take(&mut out.platform_output));
        let delay = out
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::from_secs(1), |out| out.repaint_delay);
        let mut pixels = self.cpu.render(&self.ctx, out, w, h, true);
        display(window, &mut pixels, w, h)?;
        self.frames += 1;
        if let Some(path) = &self.probe {
            if self.frames >= 4 && !self.app.waiting_for_static() {
                for pixel in pixels.chunks_exact_mut(4) {
                    pixel.swap(0, 2)
                }
                crate::ui::probe::png_file(
                    path.parent().unwrap_or_else(|| std::path::Path::new(".")),
                    path.file_name().and_then(|v| v.to_str()).context("PNG")?,
                    w,
                    h,
                    &pixels,
                )?;
                active.exit();
                return Ok(());
            }
        }
        self.repaint = Instant::now()
            + if self.frames < 5 || self.app.computing() {
                Duration::from_millis(32)
            } else {
                delay.clamp(Duration::from_millis(10), Duration::from_secs(8))
            };
        Ok(())
    }
}
impl ApplicationHandler for Presenter {
    fn resumed(&mut self, active: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(err) = self.create(active) {
                self.error = Some(err);
                active.exit()
            }
        }
    }
    fn window_event(&mut self, active: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let (Some(window), Some(input)) = (&self.window, &mut self.input) else {
            return;
        };
        let response = input.on_window_event(window, &event);
        match event {
            WindowEvent::CloseRequested => {
                if self.app.can_quit() {
                    active.exit()
                } else {
                    self.app.ask_close();
                    window.request_redraw()
                }
            }
            WindowEvent::Destroyed => active.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(err) = self.draw(active) {
                    self.error = Some(err);
                    active.exit()
                }
            }
            _ if response.repaint => window.request_redraw(),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, active: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            if Instant::now() >= self.repaint {
                w.request_redraw();
                active.set_control_flow(ControlFlow::Wait)
            } else {
                active.set_control_flow(ControlFlow::WaitUntil(self.repaint))
            }
        }
    }
}
pub fn run(study: Study, file: Option<PathBuf>, probe: Option<PathBuf>, view: Option<crate::entry::ReturnView>) -> Result<()> {
    let events = EventLoop::new()?;
    let ctx = Context::default();
    let app = App::for_start(&ctx, study, file, view);
    let mut runner = Presenter {
        window: None,
        input: None,
        ctx,
        app,
        cpu: Software::default(),
        probe,
        frames: 0,
        repaint: Instant::now(),
        error: None,
    };
    events.run_app(&mut runner)?;
    if let Some(err) = runner.error {
        return Err(err);
    }
    if let Some(f) = &runner.probe {
        ensure!(f.is_file(), "Windows · PNG")
    }
    Ok(())
}
