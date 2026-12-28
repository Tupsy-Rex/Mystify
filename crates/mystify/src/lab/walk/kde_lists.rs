//! The heart menu, moods, lyric timing and themes in the version that looks like KDE.
use super::*;

fn chosen(w: &mut Walk) -> (String, Option<Skin>) {
    let extra = &w.desk().extra;
    (extra.theme.clone(), extra.skin)
}

async fn lists(to: &str, colors: css::KdeColors) {
    let mut w = Walk::playing((1280, 820)).await;
    system_theme::pretend(colors, "breeze");
    w.app.0.set_skin(&mut w.host.ctx, Skin::Kde);
    w.go(Route::item(LIKED)).await;
    w.wait().await;
    w.save(&format!("lists-{to}-0-moods"));
    w.click("Sad");
    w.wait().await;
    w.save(&format!("lists-{to}-1-sad"));
    w.press(w.top("Add to playlist"));
    w.wait().await;
    let kitchen: Vec<Vec2> = w.host.ctx.access_nodes().iter().filter(|n| n.label == "Kitchen radio").map(|n| n.rect.center()).collect();
    let row = kitchen.into_iter().find(|p| w.desk().v.save_menu.as_ref().unwrap().covers(*p)).unwrap();
    w.press(row);
    w.wait().await;
    w.save(&format!("lists-{to}-2-heart"));
    w.tap(Key::Escape);
    w.wait().await;

    w.go(Route::item("spotify:artist:juno")).await;
    w.wait().await;
    w.save(&format!("lists-{to}-3-artist"));
    w.go(Route::LikedBy("spotify:artist:juno".into())).await;
    w.wait().await;
    w.save(&format!("lists-{to}-4-likes-of-one"));

    let uri = w.desk().audio.now_playing.as_ref().unwrap().uri.clone();
    w.desk().pages.insert(Route::Lyrics(uri), Arc::new(sung_page()));
    w.desk().v.pane = Pane::Lyrics;
    w.wait().await;
    w.click("Song lyric offset");
    w.wait().await;
    w.click("+0.5s");
    w.wait().await;
    w.save(&format!("lists-{to}-5-timing"));
    w.desk().v.pane = Pane::None;

    w.go(Route::Settings).await;
    w.click("Appearance");
    w.wait().await;
    w.save(&format!("lists-{to}-6-looks"));
    w.click("Themes");
    w.wait().await;
    w.save(&format!("lists-{to}-7-themes"));
    w.scroll_to("Terminal", 300.).await;
    w.save(&format!("lists-{to}-8-gallery"));
    // Each theme brings its layout, and KDE is one press away.
    w.click("Terminal");
    w.wait().await;
    assert_eq!(chosen(&mut w), ("gallery:terminal".to_owned(), Some(Skin::Spotify)));
    assert!(!css::kde() && w.host.ctx.theme.breeze.is_none() && w.host.ctx.theme.recolor.is_empty());
    w.save(&format!("lists-{to}-9-terminal"));
    w.scroll_to("KDE", 300.).await;
    w.click("KDE");
    w.wait().await;
    assert_eq!(chosen(&mut w), (String::new(), Some(Skin::Kde)));
    w.frames(80);
    assert_eq!(css::light(), colors.light());
    assert_eq!(css::active().text, Some(colors.text));
    w.go(Route::home()).await;
    w.save(&format!("lists-{to}-10-back"));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn light() {
    lists("light", css::KdeColors::BREEZE_LIGHT).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn dark() {
    lists("dark", css::KdeColors::BREEZE_DARK).await
}
