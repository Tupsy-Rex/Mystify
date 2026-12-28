//! The cover to zoom into, lyrics of two singers and the equalizer of the full screen, in every look.
use super::own_themes::seconds;
use super::*;

const PAPER: &str = "/* @name Paper\n * @layout spotify */\n:root { --bg-top: #ffffff; --bg-bottom: #ffffff; --panel: #f4f4f4; --raised: #e6e6e6; --hover: #d6d6d6; --popup: #ffffff; --text: #111111; --muted: #4a4a4a; --faint: #767676; --accent: #8a4b2f; --ink: #ffffff; }\n";

/// Two lines that are sung at the same time, and one after them.
fn duet() -> Page {
    let line = |from: u64, until: u64, words: &str| lyrics::LyricLine {
        start_ms: from,
        words: words.into(),
        syllables: vec![lyrics::Syllable { start: 0, start_ms: from, end_ms: Some(until) }],
        ..Default::default()
    };
    let lines = vec![line(1_000, 4_000, "Before the two of them"), line(70_000, 90_000, "I hold the first long note"), line(72_000, 88_000, "And I sing over you"), line(95_000, 99_000, "Then it is quiet")];
    Page::Lyrics(lyrics::Lyrics { sync_type: "SYLLABLE_SYNCED".into(), lines, ..Default::default() })
}

async fn closer(to: &str, look: impl FnOnce(&mut Walk)) {
    let mut w = Walk::playing((1280, 820)).await;
    look(&mut w);
    w.go(Route::item("spotify:album:water")).await;
    w.click("Enlarge artwork");
    w.wait().await;
    w.save(&format!("closer-{to}-0-cover"));
    for _ in 0..3 {
        w.click("Zoom in");
        w.frames(40);
    }
    assert!((w.desk().v.enlarged_art.as_ref().unwrap().target_zoom - 2.05).abs() < 0.01);
    w.save(&format!("closer-{to}-1-zoomed"));
    w.click("Reset zoom");
    w.frames(40);
    assert_eq!(w.desk().v.enlarged_art.as_ref().unwrap().zoom, 1.);
    // The wheel zooms too, and Escape closes.
    let mid = w.host.ctx.screen.center();
    w.events(&[E::PointerMoved(mid), E::Scroll(vec2(0., 120.))]);
    w.frames(40);
    assert!(w.desk().v.enlarged_art.as_ref().unwrap().zoom > 1.2);
    w.tap(Key::Escape);
    w.wait().await;
    assert!(w.desk().v.enlarged_art.is_none());

    let uri = w.desk().audio.now_playing.as_ref().unwrap().uri.clone();
    w.desk().pages.insert(Route::Lyrics(uri), Arc::new(duet()));
    w.desk().expand_player();
    w.desk().v.stage.mode = 1;
    seconds(&mut w, 1.5).await;
    w.save(&format!("closer-{to}-2-duet"));

    // A song that sounds, for the bars of the spectrum.
    play_sound(&mut w, "water").await;
    w.desk().v.expanded = true;
    w.desk().v.stage.mode = 0;
    seconds(&mut w, 1.5).await;
    let cover = w.host.ctx.access_nodes().iter().rev().find(|n| n.label == "Pause" && n.rect.width() > 200.).map(|n| n.rect.center()).expect("the cover");
    w.at(cover);
    seconds(&mut w, 0.6).await;
    assert!(w.find("Enlarge artwork").is_some());
    w.save(&format!("closer-{to}-3-stage"));
    w.click("Equalizer");
    seconds(&mut w, 0.6).await;
    assert!(w.desk().v.stage.eq_open);
    w.click("Visualizer");
    assert!(w.desk().extra.stage_visualizer);
    seconds(&mut w, 2.).await;
    w.save(&format!("closer-{to}-4-equalizer"));
    w.tap(Key::Escape);
    w.frames(3);
    assert!(!w.desk().v.stage.eq_open && w.desk().v.expanded, "Escape closes the equalizer alone");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_spotify() {
    closer("flat", |w| w.app.0.set_skin(&mut w.host.ctx, Skin::Spotify)).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_glass() {
    closer("glass", |w| w.app.0.set_skin(&mut w.host.ctx, Skin::Glass)).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_a_light_theme() {
    closer("paper", |w| assert!(w.app.0.paste_theme(&mut w.host.ctx, PAPER))).await
}
#[cfg(target_os = "linux")]
async fn kde(to: &str, colors: css::KdeColors) {
    closer(to, |w| {
        system_theme::pretend(colors, "breeze");
        w.app.0.set_skin(&mut w.host.ctx, Skin::Kde);
    })
    .await
}
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_kde_dark() {
    kde("kde-dark", css::KdeColors::BREEZE_DARK).await
}
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn in_kde_light() {
    kde("kde-light", css::KdeColors::BREEZE_LIGHT).await
}
