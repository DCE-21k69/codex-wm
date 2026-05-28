use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    input::{Seat, SeatHandler, SeatState, pointer::CursorImageStatus},
    reexports::wayland_server::protocol::{wl_buffer, wl_surface::WlSurface},
    wayland::{
        buffer::BufferHandler,
        compositor::{CompositorClientState, CompositorHandler, CompositorState},
        selection::{
            SelectionHandler,
            data_device::{DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler},
        },
        shell::xdg::{PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState},
        shm::{ShmHandler, ShmState},
    },
};
use wayland_server::{Client, DisplayHandle, backend::{ClientData, ClientId, DisconnectReason}};
use wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::utils::Serial;
use smithay::reexports::wayland_server::protocol::wl_seat;

#[derive(Debug, Clone, PartialEq)]
pub enum LayoutMode { Tiling, Mosaic }

pub struct Codex {
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,
    pub seat: Seat<Self>,
    pub layout_mode: LayoutMode,
    pub current_workspace: usize,
}

impl Codex {
    pub fn new(dh: &DisplayHandle) -> Self {
        let compositor_state = CompositorState::new::<Self>(dh);
        let xdg_shell_state = XdgShellState::new::<Self>(dh);
        let shm_state = ShmState::new::<Self>(dh, vec![]);
        let mut seat_state = SeatState::new();
        let seat = seat_state.new_wl_seat(dh, "codex");
        let data_device_state = DataDeviceState::new::<Self>(dh);

        Self {
            compositor_state, xdg_shell_state, shm_state,
            seat_state, data_device_state, seat,
            layout_mode: LayoutMode::Tiling,
            current_workspace: 0,
        }
    }

    pub fn toggle_layout(&mut self) {
        self.layout_mode = match self.layout_mode {
            LayoutMode::Tiling  => { tracing::info!("Modo: Mosaico"); LayoutMode::Mosaic }
            LayoutMode::Mosaic  => { tracing::info!("Modo: Tiling");  LayoutMode::Tiling }
        };
    }
}

impl BufferHandler for Codex {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl CompositorHandler for Codex {
    fn compositor_state(&mut self) -> &mut CompositorState { &mut self.compositor_state }
    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }
    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
    }
}

impl ShmHandler for Codex {
    fn shm_state(&self) -> &ShmState { &self.shm_state }
}

impl XdgShellHandler for Codex {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState { &mut self.xdg_shell_state }
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        surface.with_pending_state(|state| {
            state.states.set(xdg_toplevel::State::Activated);
        });
        surface.send_configure();
        let wl_surface = surface.wl_surface().clone();
        let keyboard = self.seat.get_keyboard().unwrap();
        keyboard.set_focus(self, Some(wl_surface), 0.into());
        tracing::info!("Nueva ventana abierta con foco");
    }
    fn new_popup(&mut self, _: PopupSurface, _: PositionerState) {}
    fn grab(&mut self, _: PopupSurface, _: wl_seat::WlSeat, _: Serial) {}
    fn reposition_request(&mut self, _: PopupSurface, _: PositionerState, _: u32) {}
}

impl SelectionHandler for Codex {
    type SelectionUserData = ();
}

impl DataDeviceHandler for Codex {
    fn data_device_state(&mut self) -> &mut DataDeviceState { &mut self.data_device_state }
}

impl WaylandDndGrabHandler for Codex {}

impl SeatHandler for Codex {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> { &mut self.seat_state }
    fn focus_changed(&mut self, _: &Seat<Self>, _: Option<&WlSurface>) {}
    fn cursor_image(&mut self, _: &Seat<Self>, _: CursorImageStatus) {}
}

#[derive(Default)]
pub struct ClientState { pub compositor_state: CompositorClientState }
impl ClientData for ClientState {
    fn initialized(&self, _: ClientId) {}
    fn disconnected(&self, _: ClientId, _: DisconnectReason) {}
}

smithay::delegate_dispatch2!(Codex);
