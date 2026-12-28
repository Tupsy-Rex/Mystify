//! Menus and windows of the version that looks like KDE, above all with a light color scheme.
use super::*;

async fn windows(to: &str, colors: css::KdeColors) {
    let dir = extensions::folder();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("greeter.js"), "// @name Greeter\n// @description Says hello in every way it can.\n// @author Lab\n// @example Say hello: press the button\nMystify.theme").unwrap();
    std::fs::write(dir.join("old.js"), "// @name Needs a web page\ndocument.body.append('x')").unwrap();
    let mut w = Walk::new((1280, 820)).await;
    system_theme::pretend(colors, "breeze");
    w.app.0.set_skin(&mut w.host.ctx, Skin::Kde);
    w.play("water", 1, 74_000, true).await;
    w.go(list("m_road")).await;

    // Beside the name, as the middle of the row is the name of the album.
    let row = w.node("Cabin 412").expect("the first song").rect;
    let song = vec2(row.left() + 260., row.center().y);
    w.right_press(song);
    w.wait().await;
    w.save(&format!("windows-{to}-1-song"));
    let more = w.find("Add to playlist").expect("a submenu");
    w.at(more);
    w.wait().await;
    w.save(&format!("windows-{to}-2-submenu"));
    w.tap(Key::Escape);
    w.tap(Key::Escape);
    w.wait().await;

    w.go(Route::home()).await;

    let now = w.host.ctx.time;
    w.desk().open_artist_modal("spotify:artist:juno", now);
    w.wait().await;
    w.save(&format!("windows-{to}-4-artist"));
    let now = w.host.ctx.time;
    w.desk().close_artist_modal(now);
    w.wait().await;

    w.go(Route::Extensions(String::new())).await;
    w.save(&format!("windows-{to}-5-extensions"));
    w.go(Route::Extensions("greeter.js".into())).await;
    w.save(&format!("windows-{to}-6-extension"));

    w.go(Route::Settings).await;
    w.click("System");
    w.wait().await;
    for _ in 0..12 {
        if w.find("Check for updates").is_some() {
            break;
        }
        w.at(vec2(1240., 400.));
        w.events(&[E::Scroll(vec2(0., -260.))]);
        w.wait().await;
    }
    w.desk().updater.simulated_update = Some(true);
    w.click("Check for updates");
    w.wait().await;
    w.save(&format!("windows-{to}-7-offer"));
    w.click("Not Now");
    w.wait().await;
    let now = w.host.ctx.time;
    w.desk().news = Some(updater::News::open_now(now));
    w.wait().await;
    w.save(&format!("windows-{to}-8-news"));
    w.desk().news = None;
    w.wait().await;

    w.desk().extra.mixes.remove("spotify:playlist:m_road");
    w.desk().extra.mix_effects = false;
    w.go(list("m_road")).await;
    w.click("Mix");
    w.wait().await;
    w.save(&format!("windows-{to}-3-mix"));
    if let Some(chip) = w.find("Transition: Auto") {
        w.press(chip);
        w.wait().await;
        w.save(&format!("windows-{to}-3-mix-panel"));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn light() {
    windows("light", css::KdeColors::BREEZE_LIGHT).await
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE and a GPU"]
async fn dark() {
    windows("dark", css::KdeColors::BREEZE_DARK).await
}
