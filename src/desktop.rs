//! Single-window egui integration using only Wayland shared-memory buffers.
use std::{error::Error, num::NonZeroU32, sync::Arc, time::Instant};

use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    platform::wayland::WindowAttributesExtWayland,
    window::{Window, WindowId},
};

use crate::{APP_ID, TITLE, app::LocalTranslate, render::Painter};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

enum Event {
    Repaint(Instant),
    Accessibility(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for Event {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Accessibility(event)
    }
}

struct Display {
    window: Arc<Window>,
    input: egui_winit::State,
    accessibility: accesskit_winit::Adapter,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    painter: Painter,
    occluded: bool,
}

impl Display {
    fn open(
        event_loop: &ActiveEventLoop,
        context: &egui::Context,
        proxy: EventLoopProxy<Event>,
    ) -> Result<Self> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title(TITLE)
                    .with_name(APP_ID, "")
                    .with_inner_size(LogicalSize::new(920.0, 620.0))
                    .with_min_inner_size(LogicalSize::new(540.0, 360.0))
                    .with_visible(false),
            )?,
        );
        let buffer_context = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&buffer_context, window.clone())?;
        let input = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(4096),
        );
        // Select the Unix adapter directly so egui-winit cannot enable X11.
        let accessibility =
            accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &window, proxy);
        window.set_visible(true);
        window.request_redraw();
        Ok(Self {
            window,
            input,
            accessibility,
            surface,
            painter: Painter::default(),
            occluded: false,
        })
    }

    fn visible(&self) -> bool {
        !self.occluded && self.window.is_minimized() != Some(true)
    }

    fn draw(&mut self, app: &mut LocalTranslate, event_loop: &ActiveEventLoop) -> Result<()> {
        if !self.visible() {
            return Ok(());
        }
        let size = self.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        if u64::from(size.width) * u64::from(size.height) > 16_777_216 {
            // Keep the last frame and unsaved text until a smaller resize.
            // Discard queued input while the user cannot see its effects.
            let _ = self.input.take_egui_input(&self.window);
            return Ok(());
        }
        // Acquire the buffer before egui produces texture changes. Even a failed
        // resize or presentation must not drop unapplied changes.
        self.surface.resize(width, height)?;
        let mut buffer = self.surface.buffer_mut()?;
        let context = self.input.egui_ctx().clone();
        let info = self
            .input
            .egui_input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default();
        egui_winit::update_viewport_info(info, &context, &self.window, false);
        let mut output =
            context.run_ui(self.input.take_egui_input(&self.window), |ui| app.show(ui));
        app.translator
            .handle_requests(&context, &self.window, || self.input.clipboard_text());
        let update = output.platform_output.accesskit_update.take();
        self.input.handle_platform_output_with_event_loop(
            &self.window,
            event_loop,
            output.platform_output,
        );
        if let Some(update) = update {
            self.accessibility.update_if_active(|| update);
        }
        if let Some(root) = output.viewport_output.get_mut(&egui::ViewportId::ROOT) {
            for command in std::mem::take(&mut root.commands) {
                match command {
                    egui::ViewportCommand::RequestPaste => {
                        if let Some(mut text) = self.input.clipboard_text()
                            && !text.is_empty()
                        {
                            if text.contains("\r\n") {
                                text = text.replace("\r\n", "\n");
                            }
                            self.input
                                .egui_input_mut()
                                .events
                                .push(egui::Event::Paste(text));
                            self.window.request_redraw();
                        }
                    }
                    egui::ViewportCommand::RequestCopy => {
                        self.input.egui_input_mut().events.push(egui::Event::Copy);
                        self.window.request_redraw();
                    }
                    egui::ViewportCommand::RequestCut => {
                        self.input.egui_input_mut().events.push(egui::Event::Cut);
                        self.window.request_redraw();
                    }
                    egui::ViewportCommand::Close => event_loop.exit(),
                    _ => {}
                }
            }
        }
        self.painter.update_textures(&mut output.textures_delta);
        let primitives = context.tessellate(output.shapes, output.pixels_per_point);
        let background = context.global_style().visuals.panel_fill;
        self.painter.paint(
            &mut buffer,
            size.width as usize,
            background,
            &primitives,
            output.pixels_per_point,
        );
        self.painter.free_textures(&mut output.textures_delta);
        self.window.pre_present_notify();
        buffer.present()?;
        Ok(())
    }
}

struct Desktop {
    context: egui::Context,
    app: LocalTranslate,
    display: Option<Display>,
    proxy: EventLoopProxy<Event>,
    deadline: Option<Instant>,
    error: Option<Box<dyn Error>>,
}

impl ApplicationHandler<Event> for Desktop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.display.is_none() {
            match Display::open(event_loop, &self.context, self.proxy.clone()) {
                Ok(display) => self.display = Some(display),
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, event: Event) {
        match event {
            Event::Repaint(deadline) => {
                self.deadline = Some(self.deadline.map_or(deadline, |other| other.min(deadline)));
            }
            Event::Accessibility(event) => {
                let Some(display) = self.display.as_mut() else {
                    return;
                };
                if event.window_id != display.window.id() {
                    return;
                }
                match event.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => {
                        self.context.enable_accesskit();
                        display.window.request_redraw();
                    }
                    accesskit_winit::WindowEvent::ActionRequested(request) => {
                        display
                            .input
                            .egui_input_mut()
                            .events
                            .push(egui::Event::AccessKitActionRequest(request));
                        display.window.request_redraw();
                    }
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => {
                        self.context.disable_accesskit();
                    }
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(deadline) = self.deadline {
            if self.display.as_ref().is_some_and(Display::visible) {
                if deadline > Instant::now() {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                    return;
                }
                if let Some(display) = &self.display {
                    display.window.request_redraw();
                }
            }
            self.deadline = None;
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(display) = self.display.as_mut() else {
            return;
        };
        if id != display.window.id() {
            return;
        }
        if event == WindowEvent::CloseRequested {
            event_loop.exit();
        } else if event == WindowEvent::RedrawRequested {
            if let Err(error) = display.draw(&mut self.app, event_loop) {
                self.error = Some(error);
                event_loop.exit();
            }
        } else {
            if let WindowEvent::Occluded(occluded) = &event {
                display.occluded = *occluded;
            }
            display.accessibility.process_event(&display.window, &event);
            let repaint = display
                .input
                .on_window_event(&display.window, &event)
                .repaint
                || matches!(
                    event,
                    WindowEvent::Occluded(false)
                        | WindowEvent::Resized(_)
                        | WindowEvent::ScaleFactorChanged { .. }
                );
            if repaint && display.visible() {
                display.window.request_redraw();
            }
        }
    }
}

pub(crate) fn run() -> Result<()> {
    let event_loop = EventLoop::<Event>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let context = egui::Context::default();
    context.options_mut(|options| options.zoom_with_keyboard = false);
    context.set_theme(egui::ThemePreference::System);
    context.add_font_provider(Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
    let repaint_proxy = proxy.clone();
    context.set_request_repaint_callback(move |request| {
        if let Some(deadline) = Instant::now().checked_add(request.delay) {
            let _ = repaint_proxy.send_event(Event::Repaint(deadline));
        }
    });
    let mut desktop = Desktop {
        context,
        app: LocalTranslate::default(),
        display: None,
        proxy,
        deadline: None,
        error: None,
    };
    event_loop.run_app(&mut desktop)?;
    desktop.error.map_or(Ok(()), Err)
}
