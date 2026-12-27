//! What Penguify does for the Linux desktop: it starts at login, tells which song plays, keeps the
//! computer awake, opens Spotify links, and has an entry in the app menu.

use super::*;
use crate::settings::setting_hint;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

mod awake;
pub mod entries;
pub mod icons;
pub mod focus;
mod notify;

pub use entries::LoginStart;

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Tell which song starts while another window is in front.
    pub songs: bool,
    /// No sleep while music plays.
    pub awake: bool,
    /// Only for the Flatpak, which can't read what it asked for.
    login: LoginStart,
}

/// A Flatpak sees neither the settings nor the programs of the computer.
pub fn sandboxed() -> bool {
    static SANDBOXED: OnceLock<bool> = OnceLock::new();
    *SANDBOXED.get_or_init(|| Path::new("/.flatpak-info").exists())
}

/// The name of the desktop entry, by which the desktop knows the app.
pub fn app_id() -> String {
    std::env::var("FLATPAK_ID").ok().filter(|id| sandboxed() && !id.is_empty()).unwrap_or_else(|| i18n::ID.into())
}

/// The link that the program was started with, as the app understands it.
pub fn started_with() -> Option<String> {
    std::env::args().skip(1).find_map(|arg| clean_link(&arg))
}

/// Browsers write links in several ways. `None` when it is none, or none that can be opened.
pub fn clean_link(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.len() > 400 {
        return None;
    }
    let link = match raw.strip_prefix("spotify:") {
        Some(rest) => {
            let rest = rest.split(['?', '#']).next()?.trim_matches('/');
            match rest.strip_prefix("open.spotify.com/") {
                Some(path) => format!("https://open.spotify.com/{path}"),
                None => format!("spotify:{}", rest.replace('/', ":")),
            }
        }
        None => raw.to_owned(),
    };
    // Links come from web pages, so they must not lead out of the address they are put in.
    (Route::link(&link).is_some() && !link.contains("..")).then_some(link)
}

/// The last link that waits to be opened. Another one replaces it, as only one page can show.
static LINK: Mutex<Option<String>> = Mutex::new(None);

pub fn keep_link(link: String) {
    *LINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(link);
}

fn take_link() -> Option<String> {
    LINK.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Work that waits for other programs.
enum Job {
    Song(notify::Song),
    Awake(bool),
    /// Only for the Flatpak: the desktop makes the entry.
    Login(LoginStart),
    Links { take: bool },
    Tidy,
}

enum Answer {
    LoginFailed,
    /// Whether links open here.
    Links(bool),
}

static ANSWERS: Mutex<Vec<Answer>> = Mutex::new(Vec::new());

fn answer(a: Answer) {
    ANSWERS.lock().unwrap_or_else(|e| e.into_inner()).push(a);
    tray::wake()
}

fn ask(job: Job) {
    static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    let jobs = JOBS.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("mystify-desktop".into()).spawn(move || work(&rx));
        tx
    });
    let _ = jobs.send(job);
}

fn work(jobs: &mpsc::Receiver<Job>) {
    let mut songs = notify::Songs::default();
    let mut awake = awake::Awake::default();
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Song(song) => songs.tell(&song),
            Job::Awake(on) => awake.set(on),
            Job::Login(start) => {
                if entries::ask_for_login_start(start).is_err() {
                    answer(Answer::LoginFailed)
                }
            }
            Job::Links { take } => {
                if take {
                    entries::take_links()
                }
                answer(Answer::Links(entries::has_links()))
            }
            Job::Tidy => entries::tidy(),
        }
    }
}

/// What the desktop was told last.
#[derive(Default)]
pub struct Linux {
    song: Option<String>,
    awake: bool,
    login: Option<LoginStart>,
    in_menu: Option<bool>,
    links: Option<bool>,
    links_asked: bool,
}

impl Linux {
    /// The song to tell about, once for each time that another one starts.
    fn new_song<'a>(&mut self, a: &'a PlayerState) -> Option<&'a Track> {
        let song = a.now_playing.as_ref().filter(|_| a.is_playing() && !a.audio_loading && !a.clip)?;
        // The DJ talks between songs.
        if song.narration.is_some() || self.song.as_deref() == Some(&song.uri) {
            return None;
        }
        self.song = Some(song.uri.clone());
        Some(song)
    }
}

impl Desk {
    /// Runs with every frame, and also while the window is hidden or covered.
    pub fn linux_step(&mut self, ctx: Option<&mut Context>, window: Option<&Window>) {
        let on = self.extra.linux;
        let playing = self.local.is_playing() || (self.linux.awake && self.local.audio_loading);
        if self.linux.awake != (on.awake && playing) {
            self.linux.awake = !self.linux.awake;
            ask(Job::Awake(self.linux.awake));
        }
        let in_front = window.is_some_and(Window::has_focus);
        if let Some(song) = self.linux.new_song(&self.local) {
            if on.songs && !in_front {
                ask(Job::Song(notify::Song::of(song)));
            }
        }
        let Some(ctx) = ctx else { return };
        if let Some(link) = take_link() {
            self.open(ctx, &link);
            ctx.request_repaint();
        }
        for a in std::mem::take(&mut *ANSWERS.lock().unwrap_or_else(|e| e.into_inner())) {
            match a {
                Answer::Links(here) => self.linux.links = Some(here),
                Answer::LoginFailed => {
                    self.extra.linux.login = LoginStart::Off;
                    self.save();
                    ctx.toast(Some(Icon::Warning), tr("Your desktop didn’t allow that."));
                }
            }
            ctx.request_repaint();
        }
    }

    /// Once after the start.
    pub fn linux_tidy(&self) {
        ask(Job::Tidy)
    }

    pub fn linux_settings(&mut self, ui: &mut Ui) {
        self.settings_card(ui, "linux", "Linux", tr("How Penguify works together with your desktop"), |this, ui| {
            this.login_setting(ui);

            let on = this.extra.linux.songs;
            if this.setting_switch(ui, tr("Show a notification for each new song"), on) {
                this.extra.linux.songs = !on;
                this.save();
            }
            setting_hint(ui, tr("Only while you use another window."));

            let on = this.extra.linux.awake;
            if this.setting_switch(ui, tr("Keep the computer awake while music plays"), on) {
                this.extra.linux.awake = !on;
                this.save();
            }
            setting_hint(ui, tr("The screen can still turn off."));

            // A package has its own entry, and the desktop adds it for a Flatpak.
            if entries::can_add() {
                let on = *this.linux.in_menu.get_or_insert_with(entries::in_menu);
                if this.setting_switch(ui, tr("Show Penguify in the app menu"), on) {
                    if entries::set_in_menu(!on).is_err() {
                        ui.ctx.toast(Some(Icon::Warning), tr("Couldn’t change the app menu."));
                    }
                    this.linux.in_menu = None;
                    this.linux.links_asked = false;
                }
            }
            this.link_setting(ui);
        });
    }

    fn login_setting(&mut self, ui: &mut Ui) {
        let now = if sandboxed() { self.extra.linux.login } else { *self.linux.login.get_or_insert_with(entries::login_start) };
        // Without a tray there would be no way back to the window.
        let hidden = tray::enabled() || now == LoginStart::Tray;
        let choices = [LoginStart::Off, LoginStart::Window, LoginStart::Tray];
        let labels = [tr("No"), tr("Yes"), tr("In the tray")];
        let n = if hidden { 3 } else { 2 };
        let mut selected = choices.iter().position(|c| *c == now).unwrap_or(0);
        let b = self.setting_with(ui, tr("Start when you log in"), 158.);
        let picked = ui.in_rect("linux-login", b, |ui| ComboBox::new(&mut selected, &labels[..n]).width(b.width()).show(ui));
        let next = choices[selected];
        if !picked || next == now {
            return;
        }
        if sandboxed() {
            self.extra.linux.login = next;
            self.save();
            ask(Job::Login(next));
        } else if entries::set_login_start(next).is_err() {
            ui.ctx.toast(Some(Icon::Warning), tr("Couldn’t change what starts when you log in."));
        }
        self.linux.login = None;
    }

    fn link_setting(&mut self, ui: &mut Ui) {
        if sandboxed() {
            return;
        }
        if !std::mem::replace(&mut self.linux.links_asked, true) {
            ask(Job::Links { take: false });
        }
        match self.linux.links {
            Some(true) => setting_hint(ui, tr("Spotify links from your browser open in Penguify.")),
            Some(false) if !entries::can_add() || self.linux.in_menu == Some(true) => {
                let b = self.setting_with(ui, tr("Spotify links from your browser"), 158.);
                if pill(ui, "linux-links", b, tr("Open them here"), None, false) {
                    ask(Job::Links { take: true });
                }
            }
            Some(false) => setting_hint(ui, tr("Turn on the app menu, and Spotify links from your browser can open here.")),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_from_browsers_are_understood() {
        for (raw, link) in [
            ("spotify:track:4uLU6hMCjMI75M1A2tKUQC", Some("spotify:track:4uLU6hMCjMI75M1A2tKUQC")),
            ("spotify:album:abc?si=1", Some("spotify:album:abc")),
            ("spotify://playlist/abc", Some("spotify:playlist:abc")),
            ("spotify://open.spotify.com/artist/abc?si=2", Some("https://open.spotify.com/artist/abc")),
            ("https://open.spotify.com/track/abc?si=x", Some("https://open.spotify.com/track/abc?si=x")),
            ("spotify:", None),
            ("--autostart", None),
            ("https://example.com/track/abc", None),
            ("spotify:track:../../etc", None),
            ("file:///etc/passwd", None),
        ] {
            assert_eq!(clean_link(raw).as_deref(), link, "{raw}");
        }
        assert_eq!(clean_link(&format!("spotify:track:{}", "a".repeat(500))), None);
    }

    #[test]
    fn each_song_is_told_once() {
        let song = |uri: &str| Track { uri: uri.into(), title: uri.into(), ..Default::default() };
        let play = |uri: &str| PlayerState { now_playing: Some(song(uri)), playing: true, ..Default::default() };
        let mut linux = Linux::default();
        let mut told = |a: &PlayerState| linux.new_song(a).map(|s| s.uri.clone());
        assert_eq!(told(&PlayerState { now_playing: Some(song("a")), paused: true, ..Default::default() }), None, "it waits");
        assert_eq!(told(&PlayerState { audio_loading: true, ..play("a") }), None, "it loads");
        assert_eq!(told(&play("a")).as_deref(), Some("a"));
        assert_eq!(told(&play("a")), None);
        assert_eq!(told(&PlayerState { paused: true, ..play("a") }), None);
        assert_eq!(told(&play("a")), None, "it goes on after a pause");
        assert_eq!(told(&play("b")).as_deref(), Some("b"));
        assert_eq!(told(&PlayerState { clip: true, ..play("c") }), None, "someone tries out a part");
        assert_eq!(told(&play("a")).as_deref(), Some("a"));
    }
}
