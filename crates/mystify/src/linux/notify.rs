//! Tells which song started, as a notification of the desktop.

use super::*;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// The side of the cover. Desktops show it smaller than this.
const COVER: u32 = 160;

pub struct Song {
    title: String,
    text: String,
    cover: Option<String>,
}

impl Song {
    pub fn of(t: &Track) -> Self {
        let album = t.album.as_ref().map(|a| a.name.trim()).filter(|a| !a.is_empty() && *a != t.title);
        let text = match (t.artist_names.trim(), album) {
            ("", album) => album.unwrap_or_default().to_owned(),
            (artist, Some(album)) => format!("{artist} — {album}"),
            (artist, None) => artist.to_owned(),
        };
        Self { title: t.title.clone(), text: escaped(&text), cover: t.art.pick(300) }
    }
}

/// The text of a notification may have markup, so names must not look like it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[derive(Default)]
pub struct Songs {
    proxy: Option<Proxy<'static>>,
    /// The next song takes the place of the last one.
    shown: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

impl Songs {
    pub fn tell(&mut self, song: &Song) {
        if self.proxy.is_none() {
            self.proxy = self.connect().ok();
        }
        let Some(proxy) = &self.proxy else { return };
        let before = self.shown.load(std::sync::atomic::Ordering::Relaxed);
        match show(proxy, song, before) {
            Ok(id) => self.shown.store(id, std::sync::atomic::Ordering::Relaxed),
            // The next song tries again.
            Err(_) => self.proxy = None,
        }
    }

    fn connect(&self) -> zbus::Result<Proxy<'static>> {
        let bus = zbus::blocking::connection::Builder::session()?.method_timeout(Duration::from_secs(5)).build()?;
        let proxy = Proxy::new(&bus, NAME, PATH, NAME)?;
        let shown = self.shown.clone();
        std::thread::Builder::new().name("mystify-notify".into()).spawn(move || {
            let _ = listen(&bus, &shown);
        })?;
        Ok(proxy)
    }
}

/// Buttons, and clicks on the notification itself.
fn listen(bus: &Connection, shown: &std::sync::atomic::AtomicU32) -> zbus::Result<()> {
    for signal in Proxy::new(bus, NAME, PATH, NAME)?.receive_all_signals()? {
        let Ok((id, what)) = signal.body().deserialize::<(u32, String)>() else { continue };
        if id != shown.load(std::sync::atomic::Ordering::Relaxed) {
            continue;
        }
        match (signal.header().member().map(|m| m.as_str()), what.as_str()) {
            (Some("ActivationToken"), _) => focus::keep(what),
            (Some("ActionInvoked"), "default") => tray::show(),
            (Some("ActionInvoked"), "next") => tray::skip(),
            _ => {}
        }
    }
    Ok(())
}

fn show(proxy: &Proxy, song: &Song, before: u32) -> zbus::Result<u32> {
    let id = app_id();
    let mut hints = HashMap::from([
        ("desktop-entry", Value::from(id.as_str())),
        // It is not worth keeping in a list of what happened.
        ("transient", Value::from(true)),
        ("suppress-sound", Value::from(true)),
    ]);
    if let Some((w, h, pixels)) = song.cover.as_deref().and_then(cover) {
        hints.insert("image-data", Value::from((w as i32, h as i32, w as i32 * 3, false, 8i32, 3i32, pixels)));
    }
    let actions = ["default", tr("Open"), "next", tr("Next track")];
    proxy.call("Notify", &(i18n::NAME, before, id.as_str(), &song.title, &song.text, actions.as_slice(), hints, -1i32))
}

/// The window may be loading it right now, or not at all while it is hidden.
fn cover(url: &str) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = if let Some(uri) = url.strip_prefix(local_files::LOCAL_ART_PREFIX) {
        local_files::cover_art_for_path(&local_files::path_for_uri(uri)?)?
    } else if url.starts_with("https://") {
        let waited = (0..5).find_map(|i| {
            std::thread::sleep(Duration::from_millis(if i == 0 { 0 } else { 120 }));
            cover_cache::load(url)
        });
        waited.or_else(|| download(url))?
    } else {
        return None;
    };
    let image = image::load_from_memory(&bytes).ok()?.resize_to_fill(COVER, COVER, image::imageops::FilterType::Triangle).into_rgb8();
    Some((image.width(), image.height(), image.into_raw()))
}

fn download(url: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let client = reqwest::blocking::ClientBuilder::from(mystify_core::proxy::client_builder()).timeout(Duration::from_secs(3)).build().ok()?;
    let mut bytes = Vec::new();
    client.get(url).send().ok()?.error_for_status().ok()?.take(4 << 20).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_never_become_markup() {
        let song = Song::of(&Track { title: "A <b>".into(), artist_names: "Tom & <i>Jerry</i>".into(), ..Default::default() });
        assert_eq!(song.title, "A <b>", "titles have no markup");
        assert_eq!(song.text, "Tom &amp; &lt;i&gt;Jerry&lt;/i&gt;");
    }

    #[test]
    #[ignore = "shows a notification on this bus, and keeps it awake"]
    fn the_desktop_takes_what_we_send() {
        let mut songs = Songs::default();
        for title in ["One", "Two"] {
            songs.tell(&Song { title: title.into(), text: "Artist — Album".into(), cover: None });
            assert!(songs.proxy.is_some(), "{title} was refused");
        }
        assert_ne!(songs.shown.load(std::sync::atomic::Ordering::Relaxed), 0);
        let mut awake = awake::Awake::default();
        awake.set(true);
        println!("awake");
        std::thread::sleep(Duration::from_secs(2));
        awake.set(false);
        println!("may sleep");
        std::thread::sleep(Duration::from_secs(1));
    }
}
