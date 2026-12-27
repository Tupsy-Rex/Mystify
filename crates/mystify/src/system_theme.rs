//! What the Linux desktop looks like, as KDE, GNOME and others tell apps through the XDG settings
//! portal: whether it is light or dark, and its colors.

use crate::{themes::Preset, tray};
use rust_glass::prelude::Color;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Once, RwLock};
use std::time::Duration;
use zbus::blocking::{connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const APPEARANCE: &str = "org.freedesktop.appearance";
/// KDE offers its own settings too, with every color of the color scheme.
const KDE: &str = "org.kde.kdeglobals.";
/// How long the first question may hold up the interface. A later answer still counts.
const FIRST_ANSWER: Duration = Duration::from_millis(250);

const UNKNOWN: u8 = 0;
const LIGHT: u8 = 1;
const DARK: u8 = 2;
static SCHEME: AtomicU8 = AtomicU8::new(UNKNOWN);
static COLORS: RwLock<Option<Preset>> = RwLock::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);

type Settings = HashMap<String, HashMap<String, OwnedValue>>;

/// Starts to listen on the first call, and waits a moment for the first answer.
fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        let (answered, first) = mpsc::channel();
        let _ = std::thread::Builder::new().name("mystify-theme".into()).spawn(move || watch(&answered));
        let _ = first.recv_timeout(FIRST_ANSWER);
    });
}

/// `None` when the desktop does not say.
pub fn light() -> Option<bool> {
    start();
    match SCHEME.load(Ordering::Relaxed) {
        LIGHT => Some(true),
        DARK => Some(false),
        _ => None,
    }
}

/// The colors of the desktop as a theme. `None` when it does not tell them.
pub fn colors() -> Option<Preset> {
    start();
    *COLORS.read().unwrap_or_else(|e| e.into_inner())
}

/// Whether [`light`] or [`colors`] may have a new answer since the last call.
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
    let changes = portal.receive_signal("SettingChanged")?;
    let read = || portal.call::<_, _, Settings>("ReadAll", &(vec![APPEARANCE.to_owned(), format!("{KDE}*")],));
    if let Ok(settings) = read() {
        store(&settings);
    }
    let _ = answered.send(());
    for change in changes {
        let Ok((group, ..)) = change.body().deserialize::<(String, String, OwnedValue)>() else { continue };
        // KDE names only a part of what is new, so this asks for all of it.
        if group == APPEARANCE || group.starts_with(KDE) {
            if let Ok(settings) = read() {
                store(&settings);
            }
        }
    }
    Ok(())
}

fn store(settings: &Settings) {
    let mut new = false;
    if let Some(scheme) = settings.get(APPEARANCE).and_then(|s| s.get("color-scheme")).and_then(|v| scheme(v)) {
        new |= SCHEME.swap(scheme, Ordering::Relaxed) != scheme;
    }
    let colors = theme_of(settings);
    let mut stored = COLORS.write().unwrap_or_else(|e| e.into_inner());
    new |= *stored != colors;
    *stored = colors;
    drop(stored);
    if new {
        CHANGED.store(true, Ordering::Release);
        tray::wake();
    }
}

/// 1 asks for dark and 2 for light. 0 is no preference, which is what GNOME says when it is light.
fn scheme(value: &Value) -> Option<u8> {
    match value {
        Value::Value(inner) => scheme(inner),
        Value::U32(1) => Some(DARK),
        Value::U32(_) => Some(LIGHT),
        _ => None,
    }
}

/// `r,g,b`, as KDE writes colors, with or without an opacity behind it.
fn listed(text: &str) -> Option<Color> {
    let mut parts = text.split(',').map(|p| p.trim().parse::<u8>());
    let mut next = || parts.next()?.ok().map(u32::from);
    Some(Color::hex(next()? << 16 | next()? << 8 | next()?))
}

/// Three numbers from 0 to 1. Others mean that no accent color is set.
fn accent(value: &Value) -> Option<Color> {
    match value {
        Value::Value(inner) => accent(inner),
        Value::Structure(s) => {
            let mut parts = s.fields().iter().map(|v| f64::try_from(v).ok().filter(|v| (0. ..=1.).contains(v)));
            let mut next = || parts.next()?.map(|v| v as f32);
            Some(Color::rgb(next()?, next()?, next()?))
        }
        _ => None,
    }
}

fn theme_of(settings: &Settings) -> Option<Preset> {
    let kde = |group: &str, key: &str| {
        let value = settings.get(&format!("{KDE}{group}"))?.get(key)?;
        listed(<&str>::try_from(value).ok()?)
    };
    let accent = settings
        .get(APPEARANCE)
        .and_then(|s| accent(s.get("accent-color")?))
        .or_else(|| kde("Colors:Selection", "BackgroundNormal"));
    if let Some(window) = kde("Colors:Window", "BackgroundNormal") {
        let own = |group: &str| Some((kde(group, "BackgroundNormal")?, kde(group, "ForegroundNormal").unwrap_or(Color::WHITE)));
        // The interface is made for light text on dark. Light schemes have a dark part as well, for
        // the lock screen and the like.
        let dark = |c: &(Color, Color)| luminance(c.0) < MIDDLE;
        let (window, text, view, button) = match own("Colors:Window").filter(dark) {
            Some((window, text)) => (window, text, kde("Colors:View", "BackgroundNormal"), kde("Colors:Button", "BackgroundNormal")),
            None => match own("Colors:Complementary").filter(dark) {
                Some((window, text)) => (window, text, None, None),
                None => {
                    let (hue, saturation, _) = window.to_hsv();
                    (Color::from_hsv(hue, saturation.min(0.4), 0.15), Color::WHITE, None, None)
                }
            },
        };
        return Some(preset("KDE colors", window, view, button, text, accent.unwrap_or(crate::ui_kit::ACCENT)));
    }
    let window = Color::hex(0x1c1c20);
    Some(preset("Desktop colors", window, None, None, Color::WHITE, accent?))
}

/// Halfway between black and white for the eye.
const MIDDLE: f32 = 0.18;

/// How much light a color gives off, from 0 to 1, as WCAG counts it.
fn luminance(c: Color) -> f32 {
    let part = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Mixes `c` towards `to` until it is good. Color schemes are made for windows with other surfaces.
fn until(mut c: Color, to: Color, good: impl Fn(Color) -> bool) -> Color {
    for _ in 0..60 {
        if good(stored(c)) {
            break;
        }
        c = c.lerp(to, 0.06);
    }
    stored(c)
}

/// The color with the steps that a [`Preset`] has. What people see has to be good, not what it
/// was made from.
fn stored(c: Color) -> Color {
    Color::hex(c.to_hex())
}

/// Keeps the colors of the desktop as far as everything can still be read, with the same least
/// contrast as the themes that come with the app.
fn preset(name: &'static str, window: Color, view: Option<Color>, button: Option<Color>, text: Color, accent: Color) -> Preset {
    let text = until(text, Color::WHITE, |c| contrast(c, window) >= 11.);
    let hover = |raised: Color| stored(raised.lerp(Color::WHITE, 0.09));
    let raised = |panel: Color| {
        let usual = stored(panel.lerp(Color::WHITE, 0.08));
        button.filter(|b| luminance(*b) > luminance(panel) && contrast(*b, panel) >= 1.1 && contrast(text, hover(*b)) >= 7.2).unwrap_or(usual)
    };
    let panel = until(window, Color::BLACK, |c| contrast(text, hover(raised(c))) >= 7.2);
    let base = view.filter(|v| luminance(*v) < luminance(panel) * 0.85).unwrap_or(stored(panel.lerp(Color::BLACK, 0.35)));
    let raised = raised(panel);
    let accent = until(accent, Color::WHITE, |c| contrast(c, panel) >= 4.5 && contrast(base, c) >= 4.5);
    let muted = until(text.lerp(panel, 0.32), text, |c| contrast(c, raised) >= 4.6);
    Preset {
        id: crate::themes::DESKTOP,
        name,
        base: base.to_hex(),
        panel: panel.to_hex(),
        raised: raised.to_hex(),
        hover: hover(raised).to_hex(),
        text: text.to_hex(),
        muted: muted.to_hex(),
        accent: accent.to_hex(),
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
        assert_eq!(accent(&Value::from((0.5, 0., 1.))), Some(Color::rgb(0.5, 0., 1.)));
        assert_eq!(accent(&Value::from((-1., -1., -1.))), None, "none is set");
        assert_eq!(accent(&Value::from("red")), None);
        assert_eq!(listed("27,27,29").map(Color::to_hex), Some(0x1b1b1d));
        assert_eq!(listed("61, 174, 233, 128").map(Color::to_hex), Some(0x3daee9));
        for wrong in ["", "1,2", "1,2,300", "red"] {
            assert_eq!(listed(wrong), None, "{wrong:?}");
        }
    }

    fn settings(groups: &[(&str, &[(&str, &str)])], accent: Option<(f64, f64, f64)>) -> Settings {
        let value = |v: Value| OwnedValue::try_from(v).unwrap();
        let mut all: Settings = groups
            .iter()
            .map(|(group, keys)| (format!("{KDE}{group}"), keys.iter().map(|(k, v)| (k.to_string(), value(Value::from(*v)))).collect()))
            .collect();
        if let Some(accent) = accent {
            all.insert(APPEARANCE.into(), HashMap::from([("accent-color".into(), value(Value::from(accent)))]));
        }
        all
    }

    fn readable(p: &Preset, name: &str) {
        let check = |what: &str, a, b, least: f32| {
            let c = contrast(Color::hex(a), Color::hex(b));
            assert!(c >= least, "{name}: {what} is {c:.2}:1");
        };
        check("text on cards", p.text, p.raised, 7.);
        check("text on menus", p.text, p.hover, 4.5);
        check("grey text on panels", p.muted, p.panel, 4.5);
        check("grey text on cards", p.muted, p.raised, 4.5);
        check("accent on panels", p.accent, p.panel, 4.5);
        check("icon on the play button", p.base, p.accent, 4.5);
        assert!(luminance(Color::hex(p.panel)) < MIDDLE, "{name} is not dark");
    }

    #[test]
    fn color_schemes_of_kde_can_be_read() {
        let dark = settings(
            &[
                ("Colors:Window", &[("BackgroundNormal", "32,35,38"), ("ForegroundNormal", "252,252,252")]),
                ("Colors:View", &[("BackgroundNormal", "20,22,24")]),
                ("Colors:Button", &[("BackgroundNormal", "41,44,48")]),
                ("Colors:Selection", &[("BackgroundNormal", "61,174,233")]),
            ],
            None,
        );
        let p = theme_of(&dark).unwrap();
        readable(&p, "Breeze Dark");
        assert_eq!((p.panel, p.base, p.raised, p.accent), (0x202326, 0x141618, 0x292c30, 0x3daee9), "it is dark already, so nothing changes");

        let light = |other: &[(&str, &str)]| settings(
            &[
                ("Colors:Window", &[("BackgroundNormal", "239,240,241"), ("ForegroundNormal", "35,38,41")]),
                ("Colors:Complementary", other),
            ],
            Some((0.9, 0.2, 0.2)),
        );
        let p = theme_of(&light(&[("BackgroundNormal", "42,46,50"), ("ForegroundNormal", "252,252,252")])).unwrap();
        readable(&p, "Breeze Light");
        assert_eq!(p.panel, 0x2a2e32, "the dark part of a light scheme");
        readable(&theme_of(&light(&[("BackgroundNormal", "250,250,250")])).unwrap(), "light all over");
        readable(&theme_of(&light(&[])).unwrap(), "light only");

        // The hardest ones: a window in the middle, dark text on it, and accents close to it.
        for accent in [(0., 0., 0.), (1., 1., 1.), (0.1, 0.1, 0.6), (0.4, 0.4, 0.4)] {
            for window in ["0,0,0", "110,110,110", "120,20,20", "0,60,120", "1,1,1"] {
                let odd = settings(&[("Colors:Window", &[("BackgroundNormal", window), ("ForegroundNormal", "60,60,60")])], Some(accent));
                readable(&theme_of(&odd).unwrap(), &format!("{window} with {accent:?}"));
            }
        }
    }

    #[test]
    fn other_desktops_have_an_accent_color() {
        let p = theme_of(&settings(&[], Some((0.2, 0.5, 0.9)))).unwrap();
        readable(&p, "GNOME");
        assert_eq!(p.name, "Desktop colors");
        assert_eq!(theme_of(&settings(&[], None)), None, "nothing to show");
    }

    #[test]
    #[ignore = "reads the color schemes of this computer"]
    fn installed_color_schemes_can_be_read() {
        let home = std::env::var("HOME").unwrap();
        let mut count = 0;
        for dir in ["/usr/share/color-schemes".to_owned(), format!("{home}/.local/share/color-schemes")] {
            for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let text = std::fs::read_to_string(file.path()).unwrap_or_default();
                let mut all = Settings::new();
                let mut group = String::new();
                for line in text.lines() {
                    if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                        group = format!("{KDE}{name}");
                    } else if let Some((key, value)) = line.split_once('=') {
                        all.entry(group.clone()).or_default().insert(key.into(), OwnedValue::try_from(Value::from(value)).unwrap());
                    }
                }
                if let Some(p) = theme_of(&all) {
                    readable(&p, &file.file_name().to_string_lossy());
                    count += 1;
                }
            }
        }
        println!("{count} color schemes");
        assert!(count > 0);
    }

    #[test]
    #[ignore = "asks the real desktop"]
    fn the_real_desktop_answers_in_time() {
        let light = light();
        println!("light: {light:?}");
        assert!(light.is_some());
        let colors = colors().expect("its colors");
        println!("{}: panel {:06x}, raised {:06x}, text {:06x}, accent {:06x}", colors.name, colors.panel, colors.raised, colors.text, colors.accent);
        readable(&colors, "this desktop");
    }
}
