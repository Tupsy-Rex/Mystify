//! What only the Linux version has.
use super::*;

/// Needs a session bus with a desktop, or something that acts like one. It notes what arrives.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs MYSTIFY_FIXTURE, a GPU, a home folder of its own and a session bus"]
async fn the_desktop_gets_what_the_settings_say() {
    let mut w = Walk::playing((1100, 1000)).await;
    let playing = w.desk().local.clone();
    let play = |w: &mut Walk, uri: &str, on: bool| {
        let mut a = (*playing).clone();
        (a.playing, a.paused) = (true, !on);
        let song = a.now_playing.as_mut().unwrap();
        song.uri = uri.into();
        // A cover that is already on the disk.
        let url = "https://i.scdn.co/image/penguify-test";
        song.art = ImageSet { sources: vec![ImageSource { url: url.into(), width: Some(300), height: Some(300) }] };
        cover_cache::store(url, &fixture::image("fixture:water.jpg").unwrap());
        w.desk().local = Arc::new(a);
        w.desk().linux_step(None, None);
    };
    play(&mut w, "spotify:track:off", true);

    w.go(Route::Settings).await;
    w.click("General");
    w.wait().await;
    w.scroll_to("Show a notification for each new song", 230.).await;
    w.save("linux-off");
    for switch in ["Show a notification for each new song", "Keep the computer awake while music plays", "Show Penguify in the app menu"] {
        w.click(switch);
        w.wait().await;
    }
    w.click("No");
    w.wait().await;
    w.save("linux-login");
    w.click("Yes");
    w.wait().await;
    w.save("linux-on");
    assert!(w.desk().extra.linux.songs && w.desk().extra.linux.awake);
    assert!(linux::entries::in_menu());
    assert_eq!(linux::entries::login_start(), linux::LoginStart::Window);

    for (uri, on) in [("spotify:track:one", true), ("spotify:track:two", true), ("spotify:track:two", false)] {
        play(&mut w, uri, on);
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }

    w.scroll_to("Appearance", 200.).await;
    w.click("Appearance");
    w.wait().await;
    let name = system_theme::colors().expect("a desktop with colors").name;
    w.scroll_to(name, 330.).await;
    w.click(name);
    w.wait().await;
    w.save("theme");
    assert_eq!(w.desk().extra.theme, themes::DESKTOP);
    assert_eq!(css::active().panel.map(Color::to_hex), system_theme::colors().map(|c| c.panel));

    w.scroll_to("System", 200.).await;
    w.click("System");
    w.wait().await;
    w.scroll_to("Check for updates", 500.).await;
    w.desk().updater.simulated_update = Some(true);
    w.click("Check for updates");
    w.wait().await;
    w.save("update");
    assert!(w.find("Update Now").is_some(), "this copy can replace itself");
}
