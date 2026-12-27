//! The styles of shuffling in the version that looks like KDE, next to the two others.
use super::*;
use mystify_player::{ShuffleMode, UpcomingItem, UpcomingSource};

/// The queue on its own. The player would replace what this test puts into it.
struct Queue<'a>(&'a mut Desk, Color);
impl App for Queue<'_> {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let layer = ctx.layer(Id::new("queue-only"), Order::Content);
        let all = ctx.screen;
        let mut ui = Ui::new(ctx, layer, Id::new("queue-only"), all);
        ui.painter().fill(all, 0., self.1);
        ui.in_rect("inside", all.shrink(12.), |ui| self.0.queue_groups(ui));
    }
}

async fn styles(to: &str, skin: Skin, back: Color) {
    let mut w = Walk::new((1280, 820)).await;
    w.app.0.set_skin(&mut w.host.ctx, skin);
    w.play("water", 1, 74_000, true).await;
    w.go(list("m_road")).await;
    if !w.desk().audio.shuffle {
        w.click("Shuffle");
        w.wait().await;
    }
    for (mode, name) in [(ShuffleMode::Balanced, "balanced"), (ShuffleMode::Fresh, "fresh"), (ShuffleMode::Smart, "smart"), (ShuffleMode::Random, "random")] {
        w.desk().select_shuffle_mode(mode);
        w.wait().await;
        w.save(&format!("styles-{to}-{name}"));
    }
    let bar = w.host.ctx.access_nodes().iter().filter(|n| n.label == "Shuffle").map(|n| n.rect.center()).max_by(|a, b| a.y.total_cmp(&b.y)).expect("a player bar");
    w.right_press(bar);
    w.wait().await;
    w.save(&format!("styles-{to}-menu"));
    w.tap(Key::Escape);
    w.wait().await;

    let page = w.app.0.pages[&Route::item("spotify:album:water")].clone();
    let (.., tracks) = page.playback().expect("a playable page");
    let mut state = (*w.desk().audio).clone();
    state.upcoming = Arc::new(tracks.iter().take(6).enumerate().map(|(i, t)| {
        let source = if i % 3 == 1 { UpcomingSource::SmartShuffle(i) } else { UpcomingSource::Context(i) };
        let mut track = t.clone();
        track.explicit = i == 4;
        UpcomingItem { source, track }
    }).collect());
    w.desk().audio = Arc::new(state);
    let out = w.out.clone();
    let mut host = Headless::new(680, 840, 2.).expect("a GPU");
    host.ctx.theme = w.host.ctx.theme.clone();
    add_fonts(&mut host.ctx);
    let mut queue = Queue(w.desk(), back);
    host.settle(&mut queue, 1.);
    image::RgbaImage::from_raw(680, 840, host.pixels()).unwrap().save(out.join(format!("styles-{to}-queue.png"))).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_kde_light() {
    system_theme::pretend(css::KdeColors::BREEZE_LIGHT, "breeze");
    styles("light", Skin::Kde, Color::rgb(239. / 255., 240. / 255., 241. / 255.)).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_kde_dark() {
    system_theme::pretend(css::KdeColors::BREEZE_DARK, "breeze-dark");
    styles("dark", Skin::Kde, Color::rgb(32. / 255., 35. / 255., 38. / 255.)).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_spotify() {
    styles("spotify", Skin::Spotify, Color::rgb(18. / 255., 18. / 255., 18. / 255.)).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_glass() {
    styles("glass", Skin::Glass, Color::rgb(38. / 255., 26. / 255., 58. / 255.)).await
}
