use crate::gpu::GpuSurface;
use resolver_contest::{AutoController, ResolverController};
use resolver_scene::Scene;
use anyhow::Result;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, WindowId};

enum InputAction {
    Advance,
    StepBack,
    ScrollRows(f32),
    ScrollTop,
    ScrollBottom,
    ToggleFullscreen,
    Quit,
}

fn map_key(key: &Key) -> Option<InputAction> {
    match key {
        Key::Named(NamedKey::Space | NamedKey::Enter) => Some(InputAction::Advance),
        Key::Named(NamedKey::Backspace | NamedKey::ArrowLeft) => Some(InputAction::StepBack),
        Key::Named(NamedKey::ArrowUp) => Some(InputAction::ScrollRows(-3.0)),
        Key::Named(NamedKey::ArrowDown) => Some(InputAction::ScrollRows(3.0)),
        Key::Named(NamedKey::PageUp) => Some(InputAction::ScrollRows(-12.0)),
        Key::Named(NamedKey::PageDown) => Some(InputAction::ScrollRows(12.0)),
        Key::Named(NamedKey::Home) => Some(InputAction::ScrollTop),
        Key::Named(NamedKey::End) => Some(InputAction::ScrollBottom),
        Key::Named(NamedKey::F11) => Some(InputAction::ToggleFullscreen),
        Key::Named(NamedKey::Escape) => Some(InputAction::Quit),
        Key::Character(s) if s.eq_ignore_ascii_case("f") => Some(InputAction::ToggleFullscreen),
        Key::Character(s) if s.eq_ignore_ascii_case("q") => Some(InputAction::Quit),
        _ => None,
    }
}

struct ResolverApp {
    resolver: ResolverController,
    auto: AutoController,
    scene: Option<Scene>,
    gpu: Option<GpuSurface>,
    init_error: Option<anyhow::Error>,
}

impl ResolverApp {
    fn sync_size(&mut self) {
        if let (Some(gpu), Some(scene)) = (&self.gpu, &mut self.scene) {
            scene.resize(gpu.logical_size());
        }
    }

    fn handle_action(&mut self, action: InputAction, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        match action {
            InputAction::Advance => {
                let events = self.auto.trigger_advance(&mut self.resolver, now);
                if let Some(scene) = &mut self.scene {
                    scene.apply_events(&events, self.resolver.model(), now);
                }
            }
            InputAction::StepBack => {
                let events = self.auto.trigger_back(&mut self.resolver);
                if let Some(scene) = &mut self.scene {
                    scene.apply_events(&events, self.resolver.model(), now);
                }
            }
            InputAction::ScrollRows(delta) => {
                if let Some(scene) = &mut self.scene {
                    scene.scroll_by(delta);
                }
            }
            InputAction::ScrollTop => {
                if let Some(scene) = &mut self.scene {
                    scene.scroll_to_top();
                }
            }
            InputAction::ScrollBottom => {
                if let Some(scene) = &mut self.scene {
                    scene.scroll_to_bottom();
                }
            }
            InputAction::ToggleFullscreen => {
                if let Some(gpu) = &self.gpu {
                    let next = if gpu.window().fullscreen().is_some() {
                        None
                    } else {
                        Some(Fullscreen::Borderless(None))
                    };
                    gpu.window().set_fullscreen(next);
                }
            }
            InputAction::Quit => event_loop.exit(),
        }
        if let Some(gpu) = &self.gpu {
            gpu.window().request_redraw();
        }
    }
}

impl ApplicationHandler for ResolverApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        match GpuSurface::create(event_loop, &self.resolver.model().title) {
            Ok(gpu) => {
                self.scene = Some(Scene::new(gpu.logical_size(), self.resolver.model()));
                gpu.window().request_redraw();
                self.gpu = Some(gpu);
            }
            Err(err) => {
                self.init_error = Some(err);
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                    gpu.window().request_redraw();
                }
                self.sync_size();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.sync_size();
                if let Some(gpu) = &self.gpu {
                    gpu.window().request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed =>
            {
                if let Some(action) = map_key(&event.logical_key) {
                    self.handle_action(action, event_loop);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let rows = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 2.5,
                    MouseScrollDelta::PixelDelta(pos) => -(pos.y as f32) * 0.05,
                };
                self.handle_action(InputAction::ScrollRows(rows), event_loop);
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let events = self.auto.tick(&mut self.resolver, now);
                if let (Some(gpu), Some(scene)) = (&mut self.gpu, &mut self.scene) {
                    let model = self.resolver.model();
                    if !events.is_empty() {
                        scene.apply_events(&events, model, now);
                    }
                    gpu.draw_and_present(|canvas, _| {
                        scene.render(canvas, model, now);
                    });
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let events = self.auto.tick(&mut self.resolver, now);
        let has_new_events = !events.is_empty();
        if has_new_events {
            if let Some(scene) = &mut self.scene {
                scene.apply_events(&events, self.resolver.model(), now);
            }
        }

        let animating = self.scene.as_ref().is_some_and(|s| s.is_animating(now));
        if animating || has_new_events {
            if let Some(gpu) = &self.gpu {
                gpu.window().request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::Poll);
        } else if let Some(deadline) = self.auto.next_deadline() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

pub fn run(mut resolver: ResolverController) -> Result<()> {
    let auto = AutoController::new(&mut resolver);
    let event_loop = EventLoop::new()?;
    let mut app = ResolverApp {
        resolver,
        auto,
        scene: None,
        gpu: None,
        init_error: None,
    };
    event_loop.run_app(&mut app)?;
    if let Some(err) = app.init_error {
        return Err(err);
    }
    Ok(())
}
