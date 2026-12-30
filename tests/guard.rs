//! The menu in `examples/guard` and the rules behind it.
use synex_ui::{prelude::*, testing::Harness};

#[path = "../examples/guard/app.rs"]
#[allow(dead_code)]
mod app;
use app::rules::*;

fn say(text: &str) -> Message<'_> {
    Message { text, image: None, adult_channel: false }
}

#[test]
fn indecent_words_are_found_in_disguise_and_harmless_ones_stay() {
    let g = AntiNsfw::default();
    for bad in ["nsfw", "N.S.F.W", "Ｎ ｓ ｆ ｗ", "看 p0rn 吗", "色 情", "色*情", "裸\u{200B}聊", "po\u{200B}rn", "https://www.pornhub.com/x", "m.xvideos.com", "(xvideos.com)"] {
        assert!(g.check(&say(bad)).is_some(), "{bad}");
    }
    for good in ["", "你好", "popcorn time", "是 n 个 s", "https://notpornhub.com.cn/", "1 + 1 = 2", "a.b"] {
        assert_eq!(g.check(&say(good)), None, "{good}");
    }
}

#[test]
fn pictures_and_adult_channels() {
    let mut g = AntiNsfw::default();
    let pic = |s, adult_channel| Message { text: "", image: Some(s), adult_channel };
    assert_eq!(g.check(&pic(0.7, false)), Some(Indecent::Image(0.7)));
    assert_eq!(g.check(&pic(0.69, false)), None);
    assert_eq!(g.check(&pic(0.99, true)), None);
    g.allow_adult_channels = false;
    assert!(g.check(&pic(0.99, true)).is_some());
    g.check_images = false;
    assert_eq!(g.check(&pic(0.99, true)), None);
    g.on = false;
    assert_eq!(g.check(&say("nsfw")), None);
}

#[test]
fn a_nuke_is_stopped_and_normal_work_is_not() {
    let mut g = AntiNuke::default();
    use Verdict::*;
    let del = |g: &mut AntiNuke, t: f64, who: &str| g.record(t, who, Act::DeleteChannel);
    assert_eq!([0.0, 1.0, 2.0, 3.0].map(|t| del(&mut g, t, "a")), [Fine, Fine, Stop, Blocked]);
    assert_eq!(g.record(4.0, "a", Act::Ban), Blocked, "nothing else gets through either");
    assert_eq!([0.0, 6.0, 12.0, 18.0, 24.0].map(|t| del(&mut g, t, "slow")), [Fine; 5]);
    assert_eq!([0.0; 9].map(|t| del(&mut g, t, "服主")), [Fine; 9]);
    assert_eq!(del(&mut g, 1.0, "b"), Fine, "others are counted on their own");
    g.forgive("a");
    assert_eq!(del(&mut g, 5.0, "a"), Fine);
    g.limits[4] = 0;
    assert_eq!(g.record(5.0, "c", Act::AddBot), Stop);
    g.on = false;
    assert_eq!([0.0; 9].map(|t| del(&mut g, t, "d")), [Fine; 9]);
}

fn run(t: &mut Harness, m: &mut app::Menu, secs: f32) {
    t.run(secs, &mut |ui| m.show(ui));
}

#[test]
fn the_menu_works() {
    let mut m = app::Menu::default();
    let mut t = Harness::new(1120.0, 800.0);
    t.window.frameless = true;
    t.ui.set_locale(Locale::CHINESE);
    run(&mut t, &mut m, 1.0);
    t.click("模拟炸服", &mut |ui| m.show(ui));
    run(&mut t, &mut m, 3.0);
    assert!(m.stopped == 1 && m.alive == [true; 10]);
    for i in 1..=3 {
        let seen = t.ui.visible_rect(Id::new(("entry", i as u64)));
        assert!(seen.is_some_and(|r| r.h > 30.0), "entry {i} cannot be seen: {seen:?}");
    }
    t.click("Anti Nuke", &mut |ui| m.show(ui));
    assert!(!m.nuke.on);
    t.click("模拟炸服", &mut |ui| m.show(ui));
    run(&mut t, &mut m, 7.0);
    assert!(m.stopped == 1 && m.alive == [false; 10], "switched off means unprotected");
    for (text, stopped) in [("你好", 1), ("n.s.f.w", 2)] {
        let p = t.find("发一条消息试试").at(0.5, 0.8);
        t.click_at(p, &mut |ui| m.show(ui));
        t.type_text(text, &mut |ui| m.show(ui));
        t.key(Modifiers::NONE, Key::Enter, &mut |ui| m.show(ui));
        run(&mut t, &mut m, 0.3);
        assert_eq!(m.stopped, stopped, "{text}");
    }
    t.click("Anti NSFW", &mut |ui| m.show(ui));
    assert!(!m.nsfw.on);
}

/// With its window closed the guard goes on, says so once and can be controlled beside the clock.
#[test]
fn it_goes_on_beside_the_clock() {
    let mut m = app::Menu::default();
    let mut t = Harness::new(1120.0, 800.0);
    t.ui.set_locale(Locale::CHINESE);
    run(&mut t, &mut m, 1.0);
    assert_eq!(t.tray().unwrap(), ["打开守卫", "---", "[x] Anti NSFW", "[x] Anti Nuke", "---", "退出"]);
    let close = |t: &mut Harness, m: &mut app::Menu| {
        t.ui.request_close();
        run(t, m, 0.2);
        assert!(t.commands.contains(&WindowCommand::Hide) && !t.commands.contains(&WindowCommand::Close));
        t.commands.clear();
        assert!(t.ui.window_state().hidden);
    };
    // Without waiting for the end of the attack.
    let p = t.find("模拟炸服").center();
    t.move_to(p);
    run(&mut t, &mut m, 0.05);
    t.press();
    run(&mut t, &mut m, 0.05);
    t.release();
    run(&mut t, &mut m, 0.05);
    close(&mut t, &mut m);
    run(&mut t, &mut m, 3.0);
    assert!(m.stopped == 1 && m.alive == [true; 10], "it works without a window");
    let titles = |t: &Harness| t.notifications.iter().map(|n| n.0.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&t), ["守卫仍在保护", "炸服已被阻止"]);
    t.choose_in_tray("Anti Nuke", &mut |ui| m.show(ui));
    assert!(!m.nuke.on && m.nsfw.on);
    assert_eq!(t.tray().unwrap()[3], "Anti Nuke");
    t.click_notification("炸服已被阻止", &mut |ui| m.show(ui));
    run(&mut t, &mut m, 0.5);
    assert!(!t.ui.window_state().hidden);
    close(&mut t, &mut m);
    assert_eq!(titles(&t).len(), 2, "said once is enough");
    t.click_tray(&mut |ui| m.show(ui));
    assert!(t.commands.contains(&WindowCommand::Show));
    t.choose_in_tray("退出", &mut |ui| m.show(ui));
    assert!(t.commands.contains(&WindowCommand::Close));
}
