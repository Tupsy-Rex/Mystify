//! Icons of the icon theme that KDE uses, for the version of the interface that looks like it.
//! They are read from the computer, and drawn in the color of the text like the icons of the app,
//! which stay where a theme and those it builds on have nothing that fits.

use resvg::{tiny_skia, usvg};
use rust_glass::{icon::IconSource, Icon};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

/// Our icons, and names of theirs that show the same, the best first.
const NAMES: &[(Icon, &[&str])] = &[
    (Icon::Check, &["checkmark", "dialog-ok"]),
    (Icon::Close, &["window-close", "dialog-close"]),
    (Icon::Plus, &["list-add"]),
    // What removes from a list is a cross or a bin in many themes.
    (Icon::Minus, &["value-decrease"]),
    (Icon::ArrowUp, &["go-up-skip", "arrow-up"]),
    (Icon::ArrowDown, &["go-down-skip", "arrow-down"]),
    (Icon::ChevronRight, &["go-next"]),
    (Icon::ChevronLeft, &["go-previous"]),
    (Icon::ChevronDown, &["go-down"]),
    (Icon::ChevronUp, &["go-up"]),
    (Icon::Search, &["edit-find", "search"]),
    (Icon::Home, &["go-home"]),
    (Icon::Grid, &["view-list-icons", "view-grid"]),
    (Icon::GridSmall, &["view-grid", "view-list-icons"]),
    (Icon::List, &["view-list-details"]),
    (Icon::ListCompact, &["view-list-text"]),
    (Icon::Sidebar, &["sidebar-expand-left", "view-sidetree"]),
    (Icon::Sort, &["view-sort", "view-sort-ascending"]),
    (Icon::Play, &["media-playback-start"]),
    (Icon::Pause, &["media-playback-pause"]),
    (Icon::Forward, &["media-skip-forward"]),
    (Icon::Backward, &["media-skip-backward"]),
    (Icon::SkipForward, &["media-skip-forward"]),
    (Icon::SkipBack, &["media-skip-backward"]),
    (Icon::Shuffle, &["media-playlist-shuffle"]),
    (Icon::Repeat, &["media-playlist-repeat", "media-repeat-all"]),
    (Icon::RepeatOne, &["media-playlist-repeat-song", "media-repeat-single"]),
    (Icon::Volume, &["player-volume", "audio-volume-high"]),
    (Icon::VolumeX, &["player-volume-muted", "audio-volume-muted"]),
    (Icon::User, &["user-identity", "user"]),
    (Icon::Gear, &["settings-configure", "configure"]),
    (Icon::Sliders, &["configure", "adjustlevels"]),
    (Icon::Ellipsis, &["overflow-menu", "view-more-horizontal"]),
    (Icon::Share, &["document-share", "emblem-shared"]),
    (Icon::Copy, &["edit-copy"]),
    (Icon::Trash, &["edit-delete", "trash-empty"]),
    (Icon::Pencil, &["document-edit", "edit-entry"]),
    (Icon::Folder, &["document-open-folder", "folder-symbolic"]),
    (Icon::Photo, &["view-preview", "viewimage"]),
    (Icon::Eye, &["view-visible", "visibility"]),
    (Icon::Info, &["documentinfo", "help-about"]),
    (Icon::Download, &["download"]),
    (Icon::Link, &["edit-link", "insert-link"]),
    (Icon::Layers, &["plugins", "extension-symbolic"]),
    (Icon::Keyboard, &["input-keyboard-symbolic"]),
    (Icon::Palette, &["color-management", "color-profile"]),
    (Icon::Library, &["view-media-album-cover", "view-media-playlist"]),
    (Icon::Queue, &["view-media-playlist"]),
    (Icon::MusicQueue, &["view-media-playlist", "amarok_playlist"]),
    (Icon::Lyrics, &["view-media-lyrics"]),
    (Icon::Mic, &["mic-on", "audio-input-microphone-symbolic"]),
    (Icon::Clock, &["view-history", "clock", "appointment-new"]),
    (Icon::Pin, &["window-pin", "pin"]),
    (Icon::ArrowsOut, &["view-fullscreen"]),
    (Icon::ArrowsIn, &["view-restore"]),
    (Icon::Undo, &["edit-undo"]),
    (Icon::Redo, &["edit-redo"]),
    (Icon::Calendar, &["view-calendar"]),
    (Icon::Window, &["window", "window-new"]),
];

/// Styles of shuffling, which no theme has icons for. They get the arrows of the theme, and the sign
/// above ours that tells them apart.
const STYLES: [Icon; 3] = [Icon::ShuffleBalanced, Icon::ShuffleFresh, Icon::ShuffleSmart];
/// How far down that sign goes in our icons, and how far the arrow beside it starts, as shares of the
/// size. It has the part left of `BESIDE` all the way down.
const SIGN: f32 = 7.6 / 24.;
const ARROW: f32 = 5.3 / 24.;
const BESIDE: f32 = 16. / 24.;

/// Icons that are pictures of a line of text cost nothing, a photo as an icon would.
const LARGEST: u64 = 64 * 1024;
/// How far themes may lead to others.
const DEEPEST: usize = 6;

fn folders() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let home = var("HOME").map(PathBuf::from);
    let data = var("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(home.as_ref()?.join(".local/share")));
    let shared = var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    data.into_iter()
        .map(|d| d.join("icons"))
        .chain(home.map(|h| h.join(".icons")))
        .chain(shared.split(':').map(|d| PathBuf::from(d).join("icons")))
        // Where a Flatpak finds those of the computer.
        .chain([PathBuf::from("/run/host/user-share/icons"), PathBuf::from("/run/host/share/icons")])
        .collect()
}

/// The theme and those it builds on. Breeze comes last, which every KDE has.
fn chain(theme: &str, folders: &[PathBuf]) -> Vec<String> {
    let mut all = vec![theme.to_owned()];
    let mut at = 0;
    while at < all.len() && at < DEEPEST {
        let index = folders.iter().find_map(|f| std::fs::read_to_string(f.join(&all[at]).join("index.theme")).ok()).unwrap_or_default();
        let more = index.lines().find_map(|l| l.strip_prefix("Inherits=")).unwrap_or_default();
        for name in more.split(',').map(str::trim).filter(|n| !n.is_empty() && *n != "hicolor") {
            if !all.iter().any(|a| a == name) {
                all.push(name.to_owned())
            }
        }
        at += 1
    }
    for name in ["breeze-dark", "breeze"] {
        if !all.iter().any(|a| a == name) {
            all.push(name.to_owned())
        }
    }
    // A name is part of a path from here on.
    all.retain(|n| !n.contains('/') && n != "..");
    all
}

/// The folders of a theme with icons for controls, those with icons of about our size first.
fn places(theme: &str, folders: &[PathBuf]) -> Vec<PathBuf> {
    let homes: Vec<PathBuf> = folders.iter().map(|f| f.join(theme)).filter(|p| p.is_dir()).collect();
    let index = homes.iter().find_map(|h| std::fs::read_to_string(h.join("index.theme")).ok()).unwrap_or_default();
    let mut found = Vec::new();
    for part in index.split("\n[").skip(1) {
        let Some((name, rest)) = part.split_once(']') else { continue };
        let value = |key: &str| rest.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=')).map(str::trim);
        let context = value("Context").unwrap_or_default().to_ascii_lowercase();
        // Some themes name another context for their folder of actions.
        let order = if name.split('/').any(|n| n == "actions") {
            Some(0)
        } else {
            ["actions", "status", "devices"].iter().position(|c| *c == context)
        };
        let (Some(order), Some(size)) = (order, value("Size").and_then(|s| s.parse::<i32>().ok())) else { continue };
        let double = value("Scale").is_some_and(|s| s != "1");
        if !double && !name.contains("..") && !name.starts_with('/') {
            // Icons for larger sizes have details that ours have no room for.
            let symbolic = name.contains("symbolic");
            found.push((order, if symbolic { 1 } else { (size - 22).abs() }, name.to_owned()));
        }
    }
    found.sort();
    found.iter().flat_map(|(.., name)| homes.iter().map(move |h| h.join(name))).filter(|p| p.is_dir()).collect()
}

/// What the theme with this name has for our icons.
fn load(theme: &str) -> HashMap<Icon, usvg::Tree> {
    let folders = folders();
    let themes: Vec<Vec<PathBuf>> = chain(theme, &folders).iter().map(|t| places(t, &folders)).collect();
    let options = usvg::Options::default();
    let read = |file: PathBuf| {
        if stands_in(&file) {
            return None;
        }
        let small = std::fs::metadata(&file).ok()?.len() <= LARGEST;
        let tree = usvg::Tree::from_data(&std::fs::read(file).ok().filter(|_| small)?, &options).ok()?;
        one_color(&tree).then_some(tree)
    };
    // Another name in the chosen theme is closer to it than the same name in another.
    let find = |names: &[&str]| {
        themes.iter().find_map(|places| {
            names.iter().find_map(|n| {
                ["", "-symbolic"].iter().find_map(|end| places.iter().find_map(|p| read(p.join(format!("{n}{end}.svg")))))
            })
        })
    };
    NAMES.iter().filter_map(|(icon, names)| Some((*icon, find(names)?))).collect()
}

/// Whether a theme shows its magnifying glass here. Some do for the history, which would look like
/// a second search.
fn stands_in(file: &std::path::Path) -> bool {
    let search = |p: &std::path::Path| p.file_stem().is_some_and(|n| ["find", "search"].iter().any(|s| n.to_string_lossy().contains(s)));
    !search(file) && file.canonicalize().is_ok_and(|real| search(&real))
}

/// Draws the icons of the theme with this name.
pub fn source(theme: &str) -> IconSource {
    let icons = load(theme);
    Arc::new(move |icon, px| {
        if STYLES.contains(&icon) {
            return styled(icon, icons.get(&Icon::Shuffle)?, px);
        }
        mask(icons.get(&icon)?, px)
    })
}

/// The arrows of a theme, moved down for the sign of this style. They only shrink where a theme has
/// them too high for that.
fn styled(style: Icon, arrows: &usvg::Tree, px: u32) -> Option<Vec<u8>> {
    let n = px.max(1) as usize;
    let rows = |mask: &[u8]| {
        let mut used = mask.chunks(n).enumerate().filter(|(_, row)| row.iter().any(|c| *c > 24)).map(|(y, _)| y);
        let first = used.next()?;
        Some((first, used.last().unwrap_or(first)))
    };
    let space = n as f32 * (1. - SIGN);
    let mut zoom = zoom(arrows, n as u32)?;
    let mut shape = draw(arrows, n as u32, zoom)?;
    let (mut top, mut bottom) = rows(&shape)?;
    if (bottom + 1 - top) as f32 > space {
        zoom *= space / (bottom + 1 - top) as f32;
        shape = draw(arrows, n as u32, zoom)?;
        (top, bottom) = rows(&shape)?;
    }
    let mut out = vec![0; n * n];
    out[(n - 1 - bottom + top) * n..].copy_from_slice(&shape[top * n..(bottom + 1) * n]);
    let (sign, wide, high) = style.rasterize(n as u32);
    if (wide as usize, high as usize) != (n, n) {
        return None;
    }
    let share = |of: f32| (n as f32 * of).round() as usize;
    for y in 0..share(SIGN) {
        for x in 0..if y < share(ARROW) { n } else { share(BESIDE) } {
            out[y * n + x] = out[y * n + x].max(sign[y * n + x])
        }
    }
    Some(out)
}

/// Whether an icon still says the same in a single color. A white cross on a red circle would not.
fn one_color(tree: &usvg::Tree) -> bool {
    fn paints(group: &usvg::Group, colors: &mut Vec<[u8; 3]>) -> bool {
        group.children().iter().all(|node| match node {
            usvg::Node::Group(g) => paints(g, colors),
            usvg::Node::Path(p) => [p.fill().map(usvg::Fill::paint), p.stroke().map(usvg::Stroke::paint)].into_iter().flatten().all(|paint| {
                let usvg::Paint::Color(c) = paint else { return false };
                let c = [c.red, c.green, c.blue];
                if !colors.contains(&c) {
                    colors.push(c)
                }
                true
            }),
            _ => false,
        })
    }
    let mut colors = Vec::new();
    let plain = paints(tree.root(), &mut colors);
    let Some(shape) = mask(tree, 44) else { return false };
    let covered = shape.iter().filter(|c| **c > 200).count();
    let solid = covered as f32 > 0.55 * shape.len() as f32;
    shape.iter().any(|c| *c > 100) && !(solid && (!plain || colors.len() > 1)) && (plain || colors.len() < 3)
}

/// Icon themes leave more room around most icons than ours have.
const ZOOM: f32 = 1.18;

/// Coverage with `px` pixels on each side. The icon is enlarged as far as nothing is cut off.
fn mask(tree: &usvg::Tree, px: u32) -> Option<Vec<u8>> {
    draw(tree, px.max(1), zoom(tree, px.max(1))?)
}

fn draw(tree: &usvg::Tree, n: u32, zoom: f32) -> Option<Vec<u8>> {
    let (w, h) = (tree.size().width(), tree.size().height());
    let mut map = tiny_skia::Pixmap::new(n, n)?;
    let scale = zoom * n as f32 / w.max(h);
    let at = |side: f32| (n as f32 - side * scale) * 0.5;
    resvg::render(tree, tiny_skia::Transform::from_row(scale, 0., 0., scale, at(w), at(h)), &mut map.as_mut());
    Some(map.pixels().iter().map(|p| p.alpha()).collect())
}

/// How far an icon can grow until it reaches a side.
fn zoom(tree: &usvg::Tree, n: u32) -> Option<f32> {
    // Pixels between the icon and the nearest side.
    let used = draw(tree, n, 1.)?.into_iter().enumerate().filter(|(_, c)| *c > 0).map(|(i, _)| {
        let (x, y) = (i as u32 % n, i as u32 / n);
        x.min(y).min(n - 1 - x).min(n - 1 - y)
    });
    let room = used.min().unwrap_or(0);
    Some((n as f32 / (n - 2 * room).max(1) as f32).min(ZOOM))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(inside: &str) -> usvg::Tree {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22"><style>.t {{ color: #565656; }}</style>{inside}</svg>"#);
        usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap()
    }
    /// How many pixels of the row in the middle are covered.
    fn wide(tree: &usvg::Tree) -> f32 {
        let n = 44;
        mask(tree, n).unwrap()[(n * n / 2) as usize..][..n as usize].iter().map(|c| *c as f32 / 255.).sum()
    }

    #[test]
    fn icons_grow_until_they_reach_the_side() {
        // Moved, as in Tela, and drawn as another shape, as in Oxygen.
        let moved = tree(r#"<path class="t" fill="currentColor" d="M3 3h10v10H3z" transform="translate(3 3)"/>"#);
        assert!((wide(&moved) - 20. * ZOOM).abs() < 0.3, "{}", wide(&moved));
        let full = tree(r#"<rect x="1" y="1" width="20" height="20"/>"#);
        assert!((wide(&full) - 44.).abs() < 0.3, "{}", wide(&full));
        let line = tree(r#"<path d="M6 11h10" stroke="red" stroke-width="2" fill="none"/>"#);
        assert!((wide(&line) - 20. * ZOOM).abs() < 0.3, "{}", wide(&line));
    }

    #[test]
    fn colorful_icons_are_left_out() {
        assert!(one_color(&tree(r#"<path d="M3 3v16l16-8z"/>"#)));
        assert!(!one_color(&tree(r##"<circle cx="11" cy="11" r="11" fill="#d00"/><path d="M6 10h10v2H6z" fill="#fff"/>"##)));
        assert!(!one_color(&tree("")), "nothing to see");
    }

    #[test]
    fn folders_of_a_theme_come_from_its_index() {
        let root = std::env::temp_dir().join(format!("mystify-icons-{}", std::process::id()));
        for dir in ["48/actions", "22/actions", "22/apps", "22@2x/actions", "symbolic/status"] {
            std::fs::create_dir_all(root.join("One").join(dir)).unwrap();
        }
        let index = "[Icon Theme]\nName=One\nInherits=Two,hicolor\n\n[48/actions]\nContext=Actions\nSize=48\n\n[22/actions]\nSize=22\nContext=MimeTypes\n\n[22/apps]\nContext=Applications\nSize=22\n\n[22@2x/actions]\nContext=Actions\nSize=22\nScale=2\n\n[symbolic/status]\nContext=Status\nSize=16\n\n[../../etc]\nContext=Actions\nSize=22\n";
        std::fs::write(root.join("One/index.theme"), index).unwrap();
        let folders = [root.clone()];
        let found = places("One", &folders);
        assert_eq!(chain("One", &folders), ["One", "Two", "breeze-dark", "breeze"]);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, ["22/actions", "48/actions", "symbolic/status"].map(|d| root.join("One").join(d)));
    }

    #[test]
    fn a_search_is_no_history() {
        let root = std::env::temp_dir().join(format!("mystify-links-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for name in ["edit-find.svg", "recent.svg"] {
            std::fs::write(root.join(name), "").unwrap();
        }
        std::os::unix::fs::symlink("edit-find.svg", root.join("view-history.svg")).unwrap();
        std::os::unix::fs::symlink("edit-find.svg", root.join("search.svg")).unwrap();
        std::os::unix::fs::symlink("recent.svg", root.join("clock.svg")).unwrap();
        let of = |name: &str| stands_in(&root.join(name));
        let found = (of("view-history.svg"), of("search.svg"), of("edit-find.svg"), of("clock.svg"), of("none.svg"));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, (true, false, false, false, false));
    }

    #[test]
    fn styles_of_shuffling_keep_the_arrows_of_the_theme() {
        // One as high as Breeze has them, and one that fills everything.
        for inside in [r#"<path d="M3 6h16v10H3z"/>"#, r#"<path d="M1 1h20v20H1z"/>"#] {
            let arrows = tree(inside);
            for n in [16u32, 20, 44] {
                let all: Vec<_> = STYLES.iter().map(|s| styled(*s, &arrows, n).unwrap()).collect();
                let line = (n as f32 * SIGN).round() as usize * n as usize;
                assert!(all.iter().all(|m| m[..line].iter().any(|c| *c > 100)), "sign at {n}");
                assert!(all.iter().all(|m| m[m.len() - n as usize..].iter().any(|c| *c > 24)), "arrows at {n}");
                assert!(all[0][line + n as usize..] == all[1][line + n as usize..], "the same arrows at {n}");
                assert!(all[0] != all[1] && all[1] != all[2] && all[0] != all[2]);
            }
        }
    }

    #[test]
    fn an_unknown_theme_is_no_problem() {
        assert_eq!(chain("../../etc", &[]), ["breeze-dark", "breeze"]);
        source("there-is-no-such-theme")(Icon::Play, 16);
    }

    #[test]
    #[ignore = "lists what the icon themes of this computer have"]
    fn themes_of_this_computer() {
        for theme in std::env::var("ICON_THEMES").unwrap_or_default().split(',') {
            let (folders, start) = (folders(), std::time::Instant::now());
            let own = places(theme, &folders).len();
            let icons = load(theme);
            let breeze = load("breeze");
            let same = icons.iter().filter(|(i, t)| breeze.get(i).is_some_and(|b| mask(b, 44) == mask(t, 44))).count();
            println!("theme {theme}: {own} folders, {} icons, {same} as in Breeze, {:?}", icons.len(), start.elapsed());
            let Ok(out) = std::env::var("LAB_OUT") else { continue };
            let from = source(theme);
            let mut sheet = tiny_skia::Pixmap::new(48 * 15, 48 * 5).unwrap();
            sheet.fill(tiny_skia::Color::WHITE);
            for (at, icon) in NAMES.iter().map(|(icon, _)| *icon).chain(STYLES).enumerate() {
                let Some(mask) = from(icon, 32) else { continue };
                for (i, c) in mask.iter().enumerate() {
                    let (x, y) = ((at % 15) * 48 + 8 + i % 32, (at / 15) * 48 + 8 + i / 32);
                    let v = 255 - c;
                    sheet.pixels_mut()[y * 48 * 15 + x] = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, 255).unwrap();
                }
            }
            sheet.save_png(format!("{out}/icons-{theme}.png")).unwrap();
        }
    }
}
