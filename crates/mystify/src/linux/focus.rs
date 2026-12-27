//! Brings the window to the front on Wayland. There, only a program that was just used may hand
//! that over, with a token.

use super::*;
use rust_glass::winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
use wayland_client::{delegate_noop, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

static TOKEN: Mutex<Option<String>> = Mutex::new(None);

/// The token that this program was started with.
pub fn own_token() -> String {
    std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default()
}

pub fn keep(token: String) {
    if !token.is_empty() {
        *TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(token);
    }
}

/// Uses the token that came with a click on the tray, a notification or a link.
pub fn claim(window: &Window) {
    let Some(token) = TOKEN.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    if !window.has_focus() {
        let _ = activate(window, token);
    }
}

struct Nothing;

impl Dispatch<WlRegistry, GlobalListContents> for Nothing {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(Nothing: ignore XdgActivationV1);

fn activate(window: &Window, token: String) -> Option<()> {
    let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else { return None };
    let RawWindowHandle::Wayland(surface) = window.window_handle().ok()?.as_raw() else { return None };
    // SAFETY: both pointers belong to the window, which lives longer than this call.
    let (bus, id) = unsafe {
        let backend = Backend::from_foreign_display(display.display.as_ptr().cast());
        (Connection::from_backend(backend), ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()).ok()?)
    };
    let surface = WlSurface::from_id(&bus, id).ok()?;
    let (globals, queue) = registry_queue_init::<Nothing>(&bus).ok()?;
    let activation: XdgActivationV1 = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
    activation.activate(token, &surface);
    activation.destroy();
    bus.flush().ok()
}
