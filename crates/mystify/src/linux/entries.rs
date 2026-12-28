//! Desktop entries: in the app menu, for the start at login, and for Spotify links.

use super::*;
use std::path::PathBuf;
use std::{fs, io};
use std::process::{Command, Stdio};

const ICON: &[u8] = include_bytes!("../../../../assets/logo-256.png");
const ENTRY: &str = include_str!("../../../../assets/linux/penguify.desktop");
const SPOTIFY: &str = "x-scheme-handler/spotify";
const WINDOW: &str = "--autostart";
const TRAY: &str = "--autostart-minimized";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoginStart {
    #[default]
    Off,
    Window,
    Tray,
}

impl LoginStart {
    /// How this copy was started.
    pub fn of_this_one() -> Self {
        std::env::args().nth(1).map_or(Self::Off, |arg| Self::of(&arg))
    }

    fn of(arg: &str) -> Self {
        match arg {
            WINDOW => Self::Window,
            TRAY => Self::Tray,
            _ => Self::Off,
        }
    }

    fn arg(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Window => Some(WINDOW),
            Self::Tray => Some(TRAY),
        }
    }
}

fn home(var: &str, usual: &str) -> io::Result<PathBuf> {
    let path = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    path(var).or_else(|| Some(path("HOME")?.join(usual))).ok_or_else(|| io::ErrorKind::NotFound.into())
}

fn data() -> io::Result<PathBuf> {
    home("XDG_DATA_HOME", ".local/share")
}

fn file_name() -> String {
    format!("{}.desktop", i18n::ID)
}

fn menu_file() -> io::Result<PathBuf> {
    Ok(data()?.join("applications").join(file_name()))
}

fn login_file() -> io::Result<PathBuf> {
    Ok(home("XDG_CONFIG_HOME", ".config")?.join("autostart").join(file_name()))
}

/// The file to start next time. Inside an AppImage, the program itself is gone by then.
fn program() -> io::Result<PathBuf> {
    match updater::own_appimage() {
        Some(app) => Ok(app),
        None => std::env::current_exe(),
    }
}

/// Whether a package brought the program, and with it an entry.
fn packaged() -> bool {
    sandboxed() || program().map_or(true, |p| p.starts_with("/usr") || p.starts_with("/opt"))
}

pub fn can_add() -> bool {
    !packaged()
}

/// A path as `Exec` wants it: in quotes, with the characters escaped that mean something there,
/// and all of that escaped once more, as in every text of a desktop entry.
fn quoted(path: &Path) -> io::Result<String> {
    let path = path.to_str().filter(|p| !p.contains(['\n', '\r'])).ok_or(io::ErrorKind::InvalidInput)?;
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => out.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    Ok(out)
}

/// The path back from what [`quoted`] made. `None` for entries that others wrote in another way.
fn program_of(entry: &str) -> Option<PathBuf> {
    let exec = entry.lines().find_map(|l| l.strip_prefix("Exec="))?.strip_prefix('"')?;
    let end = exec.rfind('"')?;
    let path = exec[..end].replace("%%", "%").replace("\\\\\\\\", "\0").replace("\\\\", "").replace('\0', "\\");
    Some(path.into())
}

/// Written at once or not at all, so that the desktop never reads half of it.
fn write(path: &Path, text: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let new = path.with_extension(format!("new-{}", std::process::id()));
    fs::write(&new, text).and_then(|()| fs::rename(&new, path)).inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn menu_entry(program: &Path) -> io::Result<String> {
    let exec = format!("Exec={} %u", quoted(program)?);
    Ok(ENTRY.lines().map(|l| if l.starts_with("Exec=") { &exec } else { l }).fold(String::new(), |text, l| text + l + "\n"))
}

fn login_entry(program: &Path, start: LoginStart) -> io::Result<Option<String>> {
    let Some(arg) = start.arg() else { return Ok(None) };
    let (name, id, exec) = (i18n::NAME, i18n::ID, quoted(program)?);
    Ok(Some(format!("[Desktop Entry]\nType=Application\nName={name}\nIcon={id}\nExec={exec} {arg}\nTerminal=false\n")))
}

pub fn in_menu() -> bool {
    menu_file().is_ok_and(|f| f.is_file())
}

pub fn set_in_menu(on: bool) -> io::Result<()> {
    let icon = data()?.join("icons/hicolor/256x256/apps").join(format!("{}.png", i18n::ID));
    let file = menu_file()?;
    if on {
        write(&icon, ICON)?;
        write(&file, menu_entry(&program()?)?.as_bytes())?;
    } else {
        remove(&file)?;
        remove(&icon)?;
    }
    if let Some(dir) = file.parent() {
        // Other desktops than KDE look for links in a list that this makes.
        let _ = quiet("update-desktop-database").arg(dir).spawn().map(|mut c| std::thread::spawn(move || c.wait()));
    }
    Ok(())
}

pub fn login_start() -> LoginStart {
    login_file().and_then(fs::read_to_string).map_or(LoginStart::Off, |text| login_start_of(&text))
}

fn login_start_of(entry: &str) -> LoginStart {
    // This is how the settings of desktops turn an entry off.
    if entry.lines().any(|l| matches!(l.trim(), "Hidden=true" | "X-GNOME-Autostart-enabled=false")) {
        return LoginStart::Off;
    }
    entry.lines().find_map(|l| l.strip_prefix("Exec=")).map_or(LoginStart::Off, |exec| {
        match LoginStart::of(exec.rsplit(' ').next().unwrap_or_default()) {
            // Someone added it by hand.
            LoginStart::Off => LoginStart::Window,
            start => start,
        }
    })
}

pub fn set_login_start(start: LoginStart) -> io::Result<()> {
    match login_entry(&program()?, start)? {
        Some(entry) => write(&login_file()?, entry.as_bytes()),
        None => remove(&login_file()?),
    }
}

/// An AppImage may have been moved. Entries that lead nowhere get the new place.
pub fn tidy() {
    if packaged() {
        return;
    }
    let lost = |file: io::Result<PathBuf>| {
        let text = file.and_then(fs::read_to_string).ok()?;
        program_of(&text).is_some_and(|p| !p.exists()).then_some(text)
    };
    if lost(menu_file()).is_some() {
        let _ = set_in_menu(true);
    }
    if let Some(entry) = lost(login_file()) {
        let _ = set_login_start(login_start_of(&entry));
    }
}

/// The Flatpak has to ask the desktop, which writes the entry.
pub fn ask_for_login_start(start: LoginStart) -> zbus::Result<()> {
    use zbus::zvariant::{OwnedValue, Value};
    let bus = zbus::blocking::Connection::session()?;
    let portal = zbus::blocking::Proxy::new(
        &bus,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Background",
    )?;
    let command: Vec<&str> = std::iter::once(i18n::ID).chain(start.arg()).collect();
    let options = HashMap::from([
        ("handle_token", Value::from("mystify_login")),
        ("reason", Value::from(tr("Start when you log in"))),
        ("autostart", Value::from(start != LoginStart::Off)),
        ("commandline", Value::from(command)),
        ("dbus-activatable", Value::from(false)),
    ]);
    let (code, reply): (u32, HashMap<String, OwnedValue>) =
        hotkeys::portal::request(&bus, "mystify_login", || portal.call("RequestBackground", &("", options)))?;
    let allowed = reply.get("autostart").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
    if code == 0 && allowed == (start != LoginStart::Off) {
        Ok(())
    } else {
        Err(zbus::Error::Failure("the desktop refused".into()))
    }
}

fn quiet(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

pub fn has_links() -> bool {
    let out = quiet("xdg-mime").args(["query", "default", SPOTIFY]).stdout(Stdio::piped()).output();
    out.is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == file_name())
}

pub fn take_links() {
    let _ = quiet("xdg-mime").args(["default", &file_name(), SPOTIFY]).status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_survive_the_way_through_an_entry() {
        for path in ["/home/a/Penguify.AppImage", "/home/a/My Apps/100% $new `x` \"y\"/a\\b.AppImage", "/home/ä/音楽"] {
            let path = Path::new(path);
            let entry = menu_entry(path).unwrap();
            assert_eq!(program_of(&entry).as_deref(), Some(path), "{entry}");
            let entry = login_entry(path, LoginStart::Tray).unwrap().unwrap();
            assert_eq!(program_of(&entry).as_deref(), Some(path), "{entry}");
            assert_eq!(login_start_of(&entry), LoginStart::Tray);
        }
        assert!(quoted(Path::new("/a\nExec=rm")).is_err(), "no second line");
        assert_eq!(quoted(Path::new("/a $b")).unwrap(), r#""/a \\$b""#);
    }

    #[test]
    fn entries_say_what_they_are_for() {
        let entry = menu_entry(Path::new("/x/Penguify.AppImage")).unwrap();
        assert!(entry.contains("\nExec=\"/x/Penguify.AppImage\" %u\n"), "{entry}");
        assert!(entry.contains(SPOTIFY) && entry.contains("\nIcon=penguify\n"));
        assert_eq!(entry.matches("Exec=").count(), 1);

        assert_eq!(login_entry(Path::new("/x"), LoginStart::Off).unwrap(), None);
        let window = login_entry(Path::new("/x"), LoginStart::Window).unwrap().unwrap();
        assert_eq!(login_start_of(&window), LoginStart::Window);
        assert_eq!(login_start_of(&(window + "Hidden=true\n")), LoginStart::Off);
        assert_eq!(login_start_of("[Desktop Entry]\nExec=penguify\n"), LoginStart::Window, "by hand");
        assert_eq!(program_of("[Desktop Entry]\nExec=penguify\n"), None, "not ours to change");
    }
}
