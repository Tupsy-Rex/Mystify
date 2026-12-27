//! The choice between the two versions of the interface, on the first start and in Settings.
use super::*;

/// A version in a few strokes.
fn preview(ui: &mut Ui, a: Rect, skin: Skin) {
    let k = a.width() / 100.;
    let at = |x: f32, y: f32, w: f32, h: f32| sub(a, x * k, y * k, w * k, h * k);
    let line = css::ON_ART.fade(0.32);
    let mut p = ui.painter();
    match skin {
        Skin::Spotify => {
            let panel = Color::hex(0x121212);
            p.fill(a, 6., Color::hex(0));
            p.fill(at(40., 2.5, 26., 4.), Corner::Capsule, Color::hex(0x2a2a2a));
            p.fill(at(34., 2.5, 4., 4.), Corner::Capsule, Color::hex(0x2a2a2a));
            p.fill(at(2., 9., 20., 40.), 3., panel);
            p.fill(at(24., 9., 74., 40.), 3., panel);
            p.gradient(at(24., 9., 74., 22.), 3., Color::hex(0x3f6db5), panel, vec2(0., 1.));
            p.fill(at(28., 13., 13., 13.), 2., Color::hex(0x8fb4e8));
            p.fill(at(44., 19., 30., 5.), 2., css::ON_ART);
            p.fill(at(28., 29., 5., 5.), Corner::Capsule, Color::hex(0x1ed760));
            for n in 0..3 {
                p.fill(at(28., 37. + n as f32 * 4., 40., 1.4), 1., line);
            }
            for n in 0..5 {
                p.fill(at(4., 12. + n as f32 * 7., 5., 5.), 1.5, Color::hex(0x3a3a3a));
                p.fill(at(11., 13.8 + n as f32 * 7., 8., 1.4), 1., line);
            }
            p.fill(at(36., 55.5, 28., 1.), 1., line);
            p.fill(at(48., 50.7, 3.6, 3.6), Corner::Capsule, css::ON_ART);
            p.fill(at(3., 51., 6., 6.), 1.5, Color::hex(0x8fb4e8));
        }
        Skin::Kde => {
            let c = css::KdeColors::BREEZE_DARK;
            p.fill(a, 4., c.header);
            // The title bar of the desktop.
            p.fill(at(0., 0., 100., 5.), 4., c.button);
            for n in 0..3 {
                p.fill(at(86. + n as f32 * 4., 1.4, 2.2, 2.2), Corner::Capsule, c.muted);
            }
            p.fill(at(34., 6.4, 30., 4.), 1., c.border());
            p.fill(at(34.4, 6.8, 29.2, 3.2), 0.8, c.view);
            p.fill(at(0., 11.4, 100., 39.2), 0., c.border());
            p.fill(at(0., 12., 22., 38.), 0., c.window);
            p.fill(at(22.6, 12., 77.4, 38.), 0., c.view);
            for n in 0..4 {
                p.fill(at(4., 15. + n as f32 * 7.6, 4.6, 4.6), 0.8, c.accent.fade(0.8));
                p.fill(at(11., 16.6 + n as f32 * 7.6, 8., 1.4), 0.7, line);
            }
            p.fill(at(28., 15.5, 13., 13.), 1.2, c.accent);
            p.fill(at(44., 20., 28., 4.), 1., c.text);
            p.fill(at(28., 31.5, 5., 5.), 1., c.accent);
            for n in 0..2 {
                p.fill(at(28., 39.5 + n as f32 * 4., 50., 1.4), 0.7, line);
            }
            p.fill(at(30., 55.3, 40., 1.4), Corner::Capsule, c.button);
            p.fill(at(30., 55.3, 18., 1.4), Corner::Capsule, c.accent);
            p.fill(at(46., 54., 4., 4.), Corner::Capsule, c.text);
        }
        Skin::Glass => {
            let glass = css::ON_ART.fade(0.15);
            p.gradient(a, 6., Color::hex(0x6d55b8), Color::hex(0x1b1a3a), vec2(0.4, 1.));
            p.fill(at(3., 4., 22., 51.), 5., glass);
            p.fill(at(30., 7., 13., 13.), 3., Color::hex(0xe7beff));
            p.fill(at(46., 9., 28., 4.), 2., css::ON_ART);
            for n in 0..5 {
                p.fill(at(30., 24. + n as f32 * 4.4, 50., 1.4), 1., line);
                p.fill(at(6., 9. + n as f32 * 8., 5., 5.), 1.5, css::ON_ART.fade(0.24));
                p.fill(at(13., 10.8 + n as f32 * 8., 9., 1.4), 1., line);
            }
            p.fill(at(34., 45., 58., 9.), Corner::Capsule, css::ON_ART.fade(0.24));
            p.fill(at(36., 46.5, 6., 6.), 2., Color::hex(0xe7beff));
            p.fill(at(60., 46.8, 5.4, 5.4), Corner::Capsule, css::ON_ART);
        }
    }
}
/// Width of each card when all of them get `w`.
fn card_width(w: f32) -> f32 {
    let n = Skin::ALL.len() as f32;
    (w - 16. * (n - 1.)) / n
}
/// How tall [`cards`] are when they get `w`.
pub fn cards_height(w: f32) -> f32 {
    (card_width(w) - 24.) * 0.6 + 102.
}
/// Both versions next to each other. Returns the one that was pressed.
pub fn cards(ui: &mut Ui, a: Rect, on: Option<Skin>) -> Option<Skin> {
    let w = card_width(a.width());
    let mut picked = None;
    for (n, (skin, name)) in Skin::ALL.into_iter().enumerate() {
        let b = sub(a, n as f32 * (w + 16.), 0., w, a.height());
        let (r, h) = hit(ui, ("skin", n), b, name);
        let t = ui.ctx.animate_bool(r.id.with("on"), on == Some(skin), Tuning::SNAP);
        ui.painter().fill(b, 12., Color::white(0.06 + 0.05 * h));
        ui.painter().stroke(b, 12., 2., accent_color().fade(t.max(h * 0.5)));
        let pic = sub(b, 12., 12., w - 24., (w - 24.) * 0.6);
        preview(ui, pic, skin);
        let what = match skin {
            Skin::Spotify => tr("Looks like the desktop app. Lightest on the GPU."),
            Skin::Glass => tr("Blurred glass over the artwork."),
            Skin::Kde => tr("Looks like an app of KDE Plasma."),
        };
        text(ui, sub(b, 14., pic.height() + 20., w - 28., 24.), name, 16., Weight::Bold, WHITE);
        let l = clamp(ui, what, 13., Weight::Regular, w - 28., 2);
        ui.painter().text(vec2(b.left() + 14., pic.bottom() + 34.), &l, muted_color());
        if r.clicked() {
            picked = Some(skin)
        }
    }
    picked
}
/// The first thing a new listener sees.
pub fn choose(ctx: &mut Context) -> Option<Skin> {
    let s = ctx.screen;
    let w = (s.width() - 64.).min(820.);
    let h = cards_height(w);
    let area = Rect::from_center_size(s.center(), vec2(w, h + 104.));
    region(ctx, "choose-skin", area, |ui| {
        center(ui, sub(area, 0., 0., w, 44.), tr("How should Mystify look?"), 32., Weight::Bold, WHITE);
        center(ui, sub(area, 0., 48., w, 24.), tr("You can switch at any time in Settings."), 15., Weight::Regular, MUTED);
        cards(ui, sub(area, 0., 104., w, h), None)
    })
}
/// Remembers the choice of somebody who has not signed in yet. Afterwards [`Desk::save`] does.
pub fn store(skin: Skin) {
    store_value("skin", serde_json::json!(skin));
}

pub fn store_value(key: &str, value: serde_json::Value) {
    if cfg!(test) { return; }
    let dir = user_data::data_dir();
    let path = dir.join("interface.json");
    let old = std::fs::read(&path).ok();
    let mut all = old.as_ref().and_then(|b| serde_json::from_slice::<serde_json::Map<_, _>>(b).ok()).unwrap_or_else(|| {
        // What cannot be read is kept, like [`Desk::new`] does.
        if old.is_some() {
            let _ = std::fs::copy(&path, path.with_extension("json.bak"));
        }
        Default::default()
    });
    if !all.contains_key("zoom") && !all.contains_key("zoom_percent") {
        all.insert("zoom_percent".into(), serde_json::json!(DEFAULT_ZOOM));
    }
    all.insert(key.into(), value);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(path, serde_json::Value::Object(all).to_string());
}

impl Desk {
    pub fn set_skin(&mut self, ctx: &mut Context, skin: Skin) {
        if css::spotify() && !skin.flat() && self.editing_mix() {
            self.request_mix_action(mixer::MixAction::ChangeSkin(skin), ctx);
            return;
        }
        self.extra.skin = Some(skin);
        css::set_skin(skin);
        self.look = Look::of(skin).themed(&css::active());
        self.look.apply(ctx);
        // Only one of the two keeps blurred covers.
        self.art.clear(ctx);
        ctx.close_popups();
        // The page this was chosen on would vanish under them.
        self.v.lyrics_open = false;
        if self.v.pane == Pane::Lyrics {
            self.v.pane = Pane::None
        }
        self.save();
        ctx.request_repaint()
    }
}

#[test]
fn a_choice_before_signing_in_keeps_the_other_settings() {
    let before = serde_json::json!({ "skin": Skin::Spotify, "zoom": 1 });
    let extra: Extras = serde_json::from_value(before).unwrap();
    assert_eq!((extra.skin, extra.zoom, extra.lyric_size), (Some(Skin::Spotify), 1, 1));
    assert_eq!(serde_json::from_str::<Extras>("{}").unwrap().skin, None, "older settings ask once");
}
