mod state;

use smithay::utils::Transform;
use std::sync::Arc;
use state::{Codex, ClientState};
use smithay::{
    backend::{
        renderer::{
            Color32F, Frame, Renderer,
            element::{Kind, surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree}},
            gles::GlesRenderer,
            utils::{draw_render_elements, on_commit_buffer_handler},
        },
        winit::{self, WinitEvent},
        input::{InputEvent, KeyboardKeyEvent},
    },
    input::keyboard::FilterResult,
    utils::Rectangle,
    wayland::compositor::{SurfaceAttributes, TraversalAction, with_surface_tree_downward},
};
use wayland_server::{Display, ListeningSocket, protocol::wl_surface};
use ::winit::platform::pump_events::PumpStatus;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    tracing::info!("Iniciando Codex WM...");

    let mut display: Display<Codex> = Display::new()?;
    let dh = display.handle();

    let mut state = Codex::new(&dh);
    let listener = ListeningSocket::bind("wayland-5").unwrap();
    let mut clients = Vec::new();

    let (mut backend, mut winit) = winit::init::<GlesRenderer>()?;
    let start_time = std::time::Instant::now();
    let keyboard = state.seat.add_keyboard(Default::default(), 200, 200).unwrap();

    unsafe { std::env::set_var("WAYLAND_DISPLAY", "wayland-5") };
    tracing::info!("Codex WM corriendo en wayland-5");

    loop {
        let status = winit.dispatch_new_events(|event| match event {
            WinitEvent::Input(event) => match event {
                InputEvent::Keyboard { event } => {
                    keyboard.input::<(), _>(
                        &mut state,
                        event.key_code(),
                        event.state(),
                        0.into(), 0,
                        |_, _, _| FilterResult::Forward,
                    );
                }
                _ => {}
            },
            _ => {}
        });

        match status {
            PumpStatus::Continue => (),
            PumpStatus::Exit(_) => return Ok(()),
        }

        let size = backend.window_size();
        let damage = Rectangle::from_size(size);

        {
            let (renderer, mut framebuffer) = backend.bind().unwrap();
            let elements = state.xdg_shell_state
                .toplevel_surfaces()
                .iter()
                .flat_map(|surface| {
                    render_elements_from_surface_tree(
                        renderer, surface.wl_surface(),
                        (0, 0), 1.0, 1.0, Kind::Unspecified,
                    )
                })
                .collect::<Vec<WaylandSurfaceRenderElement<GlesRenderer>>>();

            let mut frame = renderer
                .render(&mut framebuffer, size, Transform::Flipped180)
                .unwrap();
            frame.clear(Color32F::new(0.05, 0.05, 0.1, 1.0), &[damage]).unwrap();
            draw_render_elements(&mut frame, 1.0, &elements, &[damage]).unwrap();
            let _ = frame.finish().unwrap();

            for surface in state.xdg_shell_state.toplevel_surfaces() {
                send_frames(surface.wl_surface(), start_time.elapsed().as_millis() as u32);
            }

            if let Some(stream) = listener.accept()? {
                let client = display.handle()
                    .insert_client(stream, Arc::new(ClientState::default()))
                    .unwrap();
                clients.push(client);
            }

            display.dispatch_clients(&mut state)?;
            display.flush_clients()?;
        }

        backend.submit(Some(&[damage])).unwrap();
    }
}

pub fn send_frames(surface: &wl_surface::WlSurface, time: u32) {
    with_surface_tree_downward(
        surface, (),
        |_, _, &()| TraversalAction::DoChildren(()),
        |_surf, states, &()| {
            for callback in states.cached_state
                .get::<SurfaceAttributes>()
                .current()
                .frame_callbacks.drain(..)
            {
                callback.done(time);
            }
        },
        |_, _, &()| true,
    );
}
