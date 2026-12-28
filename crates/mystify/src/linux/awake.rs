//! Asks the desktop not to put the computer to sleep, through the XDG portal.

use super::*;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
/// Sleep only. The screen may turn off.
const SLEEP: u32 = 4;

#[derive(Default)]
pub struct Awake(Option<(Connection, OwnedObjectPath)>);

impl Awake {
    pub fn set(&mut self, on: bool) {
        if on && self.0.is_none() {
            self.0 = inhibit().ok();
        } else if !on {
            if let Some((bus, request)) = self.0.take() {
                let _ = bus.call_method(Some(PORTAL), &request, Some("org.freedesktop.portal.Request"), "Close", &());
                // This ends it as well, should the desktop have missed the call.
                let _ = bus.close();
            }
        }
    }
}

/// It lasts as long as the connection.
fn inhibit() -> zbus::Result<(Connection, OwnedObjectPath)> {
    let bus = zbus::blocking::connection::Builder::session()?.method_timeout(Duration::from_secs(10)).build()?;
    // By this, the desktop can say who it is. Older portals do not have it.
    let _ = bus.call_method(
        Some(PORTAL),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.host.portal.Registry"),
        "Register",
        &(app_id(), HashMap::<&str, Value>::new()),
    );
    let reason = HashMap::from([("reason", Value::from(tr("Music is playing")))]);
    let reply = bus.call_method(
        Some(PORTAL),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Inhibit"),
        "Inhibit",
        &("", SLEEP, reason),
    )?;
    let request = reply.body().deserialize()?;
    Ok((bus, request))
}
