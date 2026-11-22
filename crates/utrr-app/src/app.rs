use std::sync::Arc;

use utrr_render::{Renderer, Rgb};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

/// Default background color (`#1a1b26`). It will come from the config in a later increment.
const DEFAULT_BACKGROUND: Rgb = Rgb::from_hex(0x1a1b26);

/// Initial window size in logical pixels.
const INITIAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 600.0);

struct Gui {
    window: Arc<Window>,
    renderer: Renderer,
}

impl Gui {
    fn new(event_loop: &ActiveEventLoop) -> anyhow::Result<Self> {
        let attributes = Window::default_attributes()
            .with_title("uTrr")
            .with_inner_size(INITIAL_SIZE);
        let window = Arc::new(event_loop.create_window(attributes)?);
        let size = window.inner_size();
        tracing::info!(
            width = size.width,
            height = size.height,
            scale_factor = window.scale_factor(),
            "window created"
        );
        let renderer = Renderer::new(Arc::clone(&window), size.width, size.height)?;
        Ok(Self { window, renderer })
    }

    /// Reconfigures the surface from the window's current physical size.
    fn sync_size(&mut self) {
        let size = self.window.inner_size();
        self.renderer.resize(size.width, size.height);
        self.window.request_redraw();
    }
}

/// Application state driven by the winit event loop.
#[derive(Default)]
pub struct App {
    gui: Option<Gui>,
    error: Option<anyhow::Error>,
}

impl App {
    /// Returns the error that stopped the application, if any.
    pub fn into_result(self) -> anyhow::Result<()> {
        self.error.map_or(Ok(()), Err)
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gui.is_some() {
            return;
        }
        match Gui::new(event_loop) {
            Ok(gui) => self.gui = Some(gui),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(gui) = self.gui.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) => gui.sync_size(),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                tracing::info!(scale_factor, "scale factor changed");
                gui.sync_size();
            }
            WindowEvent::Occluded(false) => gui.window.request_redraw(),
            WindowEvent::RedrawRequested => {
                gui.window.pre_present_notify();
                gui.renderer.render(DEFAULT_BACKGROUND);
            }
            _ => {}
        }
    }
}
