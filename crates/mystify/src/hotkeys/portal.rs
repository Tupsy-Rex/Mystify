//! Shortcuts from the Linux desktop, through the XDG global shortcuts portal. The desktop asks the
//! user first, and lets them choose other keys.

use super::{Hotkey, State};
use crate::i18n::tr;
use rust_glass::context::Waker;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
/// The name of the desktop entry, by which the desktop knows the app.
const APP_ID: &str = crate::i18n::ID;

/// What the desktop stores, what it shows, and the keys to suggest. Never change an id.
const KEYS: [(Hotkey, &str, &str, &str); 5] = [
    (Hotkey::Toggle, "play-pause", "Play or pause", "CTRL+ALT+SHIFT+space"),
    (Hotkey::Next, "next", "Next", "CTRL+ALT+SHIFT+Right"),
    (Hotkey::Previous, "previous", "Previous", "CTRL+ALT+SHIFT+Left"),
    (Hotkey::Louder, "volume-up", "Volume up", "CTRL+ALT+SHIFT+Up"),
    (Hotkey::Quieter, "volume-down", "Volume down", "CTRL+ALT+SHIFT+Down"),
];

type Options = HashMap<String, OwnedValue>;
type Shortcuts = Vec<(String, Options)>;

#[derive(Default)]
struct Shared {
    state: State,
    bus: Option<Connection>,
    stopped: bool,
}

pub struct Listener(Arc<Mutex<Shared>>);

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

impl Listener {
    pub fn state(&self) -> State {
        lock(&self.0).state.clone()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let bus = {
            let mut shared = lock(&self.0);
            shared.stopped = true;
            shared.bus.take()
        };
        // The desktop frees the keys, or closes its question, once the connection is gone.
        if let Some(bus) = bus {
            let _ = bus.close();
        }
    }
}

/// Returns at once, as the desktop may have to ask the user.
pub fn start(waker: Option<Waker>) -> Option<(Listener, Receiver<Hotkey>, Vec<&'static str>)> {
    let (tx, pressed) = channel();
    let shared = Arc::new(Mutex::new(Shared::default()));
    let theirs = shared.clone();
    std::thread::Builder::new()
        .name("hotkeys".into())
        .spawn(move || {
            let wake = || {
                if let Some(waker) = &waker {
                    waker.wake()
                }
            };
            let set = |state| {
                lock(&theirs).state = state;
                wake()
            };
            let press = |hotkey| {
                let _ = tx.send(hotkey);
                wake()
            };
            if listen(&theirs, &set, &press).is_err() {
                set(State::Unavailable)
            }
        })
        .ok()?;
    Some((Listener(shared), pressed, Vec::new()))
}

fn listen(shared: &Mutex<Shared>, set: &dyn Fn(State), press: &dyn Fn(Hotkey)) -> zbus::Result<()> {
    let bus = Connection::session()?;
    {
        let mut shared = lock(shared);
        if shared.stopped {
            return Ok(());
        }
        shared.bus = Some(bus.clone());
    }
    // Tells the desktop who asks when the app was not started from the menu. It has to come first,
    // and older portals do not have it.
    let _ = bus.call_method(
        Some(PORTAL),
        PATH,
        Some("org.freedesktop.host.portal.Registry"),
        "Register",
        &(APP_ID, HashMap::<&str, Value>::new()),
    );
    let portal = Proxy::new(&bus, PORTAL, PATH, "org.freedesktop.portal.GlobalShortcuts")?;
    let signals = portal.receive_all_signals()?;

    let options = HashMap::from([("handle_token", "mystify_session"), ("session_handle_token", "mystify")]);
    let options: HashMap<_, _> = options.into_iter().map(|(k, v)| (k, Value::from(v))).collect();
    let (code, reply) = request(&bus, "mystify_session", || portal.call("CreateSession", &(options,)))?;
    let session = reply.get("session_handle").and_then(|v| v.downcast_ref::<String>().ok());
    let Some(session) = session.filter(|_| code == 0) else {
        return Err(zbus::Error::Failure("no session for shortcuts".into()));
    };
    let session = ObjectPath::try_from(session)?;

    let keys: Vec<_> = KEYS
        .iter()
        .map(|(_, id, what, trigger)| {
            (*id, HashMap::from([("description", Value::from(tr(what))), ("preferred_trigger", Value::from(*trigger))]))
        })
        .collect();
    let options = HashMap::from([("handle_token", Value::from("mystify_bind"))]);
    let (code, reply) =
        request(&bus, "mystify_bind", || portal.call("BindShortcuts", &(&session, keys, "", options)))?;
    if code != 0 {
        set(State::Refused);
        return Ok(());
    }
    let bound = reply.get("shortcuts").and_then(|v| Shortcuts::try_from(v.try_clone().ok()?).ok());
    set(State::Ready(names(&bound.unwrap_or_default())));

    for signal in signals {
        let header = signal.header();
        match header.member().map(|m| m.as_str()) {
            Some("Activated") => {
                let Ok((from, id, _, _)) = signal.body().deserialize::<(OwnedObjectPath, String, u64, Options)>() else {
                    continue;
                };
                if let Some((hotkey, ..)) = KEYS.iter().find(|(_, key, ..)| from.as_str() == session.as_str() && *key == id) {
                    press(*hotkey)
                }
            }
            Some("ShortcutsChanged") => {
                if let Ok((from, bound)) = signal.body().deserialize::<(OwnedObjectPath, Shortcuts)>() {
                    if from.as_str() == session.as_str() {
                        set(State::Ready(names(&bound)))
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Portals answer with a signal of their own, which may come before the call returns.
pub fn request(
    bus: &Connection,
    token: &str,
    call: impl FnOnce() -> zbus::Result<OwnedObjectPath>,
) -> zbus::Result<(u32, Options)> {
    let sender = bus.unique_name().map(|name| name.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let path = format!("{PATH}/request/{sender}/{token}");
    let request = Proxy::new(bus, PORTAL, path, "org.freedesktop.portal.Request")?;
    let mut answers = request.receive_signal("Response")?;
    call()?;
    let answer = answers.next().ok_or_else(|| zbus::Error::Failure("the desktop went away".into()))?;
    Ok(answer.body().deserialize()?)
}

/// The keys as the desktop calls them, in our order. One without keys is left out.
fn names(bound: &Shortcuts) -> String {
    let named = KEYS.iter().filter_map(|(_, id, what, _)| {
        let (_, options) = bound.iter().find(|(key, _)| key == id)?;
        let keys = options.get("trigger_description")?.downcast_ref::<String>().ok()?;
        (!keys.is_empty()).then(|| format!("{}: {keys}", tr(what)))
    });
    named.collect::<Vec<_>>().join("  ·  ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn names_follow_our_order_and_skip_keys_that_are_not_set() {
        let one = |id: &str, keys: &str| {
            let keys = OwnedValue::try_from(Value::from(keys)).unwrap();
            (id.to_owned(), Options::from([("trigger_description".into(), keys)]))
        };
        let bound = vec![one("next", "Meta+N"), one("volume-up", ""), one("play-pause", "Meta+P"), one("other", "X")];
        assert_eq!(names(&bound), "Play or pause: Meta+P  ·  Next: Meta+N");
        assert_eq!(names(&vec![("next".into(), Options::new())]), "");
    }

    #[test]
    #[ignore = "asks the real desktop, and waits for five shortcuts to be pressed"]
    fn the_real_desktop_passes_shortcuts_on() {
        let (listener, pressed, _) = start(None).unwrap();
        let deadline = Instant::now() + Duration::from_secs(40);
        while listener.state() == State::Waiting && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("state: {:?}", listener.state());
        assert!(matches!(listener.state(), State::Ready(_)));
        for _ in KEYS {
            println!("pressed: {:?}", pressed.recv_timeout(Duration::from_secs(15)).unwrap());
        }
        let before = Instant::now();
        drop(listener);
        // The thread lets go of its sender when it ends.
        assert_eq!(pressed.recv_timeout(Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
        println!("stopped after {:?}", before.elapsed());
    }
}
