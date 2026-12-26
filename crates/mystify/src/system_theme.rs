//! Whether the Linux desktop is set to light or dark, as KDE, GNOME and others tell apps through
//! the XDG settings portal.

use crate::tray;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Once};
use std::time::Duration;
use zbus::blocking::{connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const NAMESPACE: &str = "org.freedesktop.appearance";
const KEY: &str = "color-scheme";
/// How long the first question may hold up the interface. A later answer still counts.
const FIRST_ANSWER: Duration = Duration::from_millis(250);

const UNKNOWN: u8 = 0;
const LIGHT: u8 = 1;
const DARK: u8 = 2;
static SCHEME: AtomicU8 = AtomicU8::new(UNKNOWN);
static CHANGED: AtomicBool = AtomicBool::new(false);

/// `None` when the desktop does not say. Starts to listen for changes on the first call.
pub fn light() -> Option<bool> {
    static START: Once = Once::new();
    START.call_once(|| {
        let (answered, first) = mpsc::channel();
        let _ = std::thread::Builder::new().name("mystify-theme".into()).spawn(move || watch(&answered));
        let _ = first.recv_timeout(FIRST_ANSWER);
    });
    match SCHEME.load(Ordering::Relaxed) {
        LIGHT => Some(true),
        DARK => Some(false),
        _ => None,
    }
}

/// Whether [`light`] may have a new answer since the last call.
pub fn changed() -> bool {
    CHANGED.swap(false, Ordering::Acquire)
}

fn watch(answered: &mpsc::Sender<()>) -> zbus::Result<()> {
    let bus = connection::Builder::session()?.method_timeout(Duration::from_secs(25)).build()?;
    let portal = Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    // Listen before asking, so that no change gets lost in between.
    let changes = portal.receive_signal_with_args("SettingChanged", &[(0, NAMESPACE), (1, KEY)])?;
    // Older portals only have `Read`.
    let value: zbus::Result<OwnedValue> =
        portal.call("ReadOne", &(NAMESPACE, KEY)).or_else(|_| portal.call("Read", &(NAMESPACE, KEY)));
    if let Ok(value) = value {
        store(&value);
    }
    let _ = answered.send(());
    for change in changes {
        if let Ok((_, _, value)) = change.body().deserialize::<(String, String, OwnedValue)>() {
            store(&value);
        }
    }
    Ok(())
}

fn store(value: &Value) {
    let Some(scheme) = scheme(value) else {
        return;
    };
    if SCHEME.swap(scheme, Ordering::Relaxed) != scheme {
        CHANGED.store(true, Ordering::Release);
        tray::wake();
    }
}

/// 1 asks for dark and 2 for light. 0 is no preference, which is what GNOME says when it is light.
fn scheme(value: &Value) -> Option<u8> {
    match value {
        // `Read` wraps its answer twice.
        Value::Value(inner) => scheme(inner),
        Value::U32(1) => Some(DARK),
        Value::U32(_) => Some(LIGHT),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_what_portals_answer() {
        assert_eq!(scheme(&Value::U32(1)), Some(DARK));
        assert_eq!(scheme(&Value::U32(2)), Some(LIGHT));
        assert_eq!(scheme(&Value::U32(0)), Some(LIGHT));
        assert_eq!(scheme(&Value::U32(9)), Some(LIGHT), "the portal wants unknown values treated as 0");
        assert_eq!(scheme(&Value::Value(Box::new(Value::U32(1)))), Some(DARK));
        assert_eq!(scheme(&Value::from("dark")), None);
    }

    #[test]
    #[ignore = "asks the real desktop"]
    fn the_real_desktop_answers_in_time() {
        let light = light();
        println!("light: {light:?}");
        assert!(light.is_some());
    }
}
