//! The demo of moving wallpapers.
#[path = "../examples/wallpaper/app.rs"]
mod app;
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

/// How many pixels of the wallpaper changed, seen between the panels.
fn moved(a: &Image, b: &Image) -> usize {
    let at = |i: &Image, x: u32, y: u32| -> [u8; 4] {
        let k = (y * i.width() + x) as usize * 4;
        i.pixels()[k..k + 4].try_into().unwrap()
    };
    (60..760).flat_map(|y| (352..364).map(move |x| (x, y))).filter(|(x, y)| at(a, *x, *y) != at(b, *x, *y)).count()
}

#[test]
fn the_demo_plays_everything_there_is() {
    let mut d = app::Demo::new(None);
    let mut t = Harness::new(1180.0, 780.0);
    t.window.frameless = true;
    t.ui.set_locale(Locale::CHINESE);
    t.background(d.wall.clone());
    t.run(0.5, &mut |ui| d.show(ui));
    let kinds = [("视频", true), ("GIF", true), ("程序画的光", true), ("着色器沙丘", false)];
    for (name, film) in kinds.into_iter().skip(!cfg!(windows) as usize) {
        t.click(name, &mut |ui| d.show(ui));
        // The wave that brings it in.
        t.run(2.5, &mut |ui| d.show(ui));
        assert_eq!(t.ui.background_error(), None, "{name}");
        assert_eq!(t.ui.background_playback().is_some(), film, "{name}");
        let before = t.snapshot();
        t.run(0.83, &mut |ui| d.show(ui));
        assert!(moved(&before, &t.snapshot()) > 300, "{name} stands still");
        if !film {
            assert!(t.get("这张背景没有时间轴。在右边选一个视频或 GIF，也可以把文件直接拖进窗口。").is_some());
            continue;
        }
        t.click("暂停", &mut |ui| d.show(ui));
        t.settle(&mut |ui| d.show(ui));
        assert!(!t.animating && !t.ui.background_playback().unwrap().playing, "{name}");
        let before = t.ui.background_playback().unwrap().position;
        t.run(1.0, &mut |ui| d.show(ui));
        assert_eq!(t.ui.background_playback().unwrap().position, before, "{name}");
        t.click("继续播放", &mut |ui| d.show(ui));
        t.run(0.5, &mut |ui| d.show(ui));
        assert!(t.ui.background_playback().unwrap().playing, "{name}");
        if d.wall.path().is_none() {
            continue;
        }
        // Once, and from the beginning again.
        t.click("一次", &mut |ui| d.show(ui));
        let length = t.ui.background_playback().unwrap().length.unwrap();
        t.run(length + 1.0, &mut |ui| d.show(ui));
        assert!(t.ui.background_playback().unwrap().ended, "{name}");
        // Not with `click`, which waits until nothing moves: that is the end again.
        t.move_to(t.find("从头播放").center());
        t.step(0.0, &mut |ui| d.show(ui));
        t.press();
        t.step(0.0, &mut |ui| d.show(ui));
        t.release();
        t.run(0.5, &mut |ui| d.show(ui));
        let p = t.ui.background_playback().unwrap();
        assert!(!p.ended && p.position < length * 0.6, "{name}: {p:?}");
    }
}
