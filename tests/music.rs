//! The music player in `examples/music`.
use synex_ui::{prelude::*, testing::Harness};

#[path = "../examples/music/app.rs"]
#[allow(dead_code)]
mod app;

#[test]
fn it_plays_pauses_seeks_and_changes_songs() {
    let mut g = app::Player::default();
    let mut t = Harness::new(1200.0, 800.0);
    t.window.frameless = true;
    t.background(app::SONGS[0].wallpaper());
    macro_rules! ui { () => { &mut |ui: &mut Ui| g.show(ui) } }
    t.run(1.5, ui!());
    let p = t.find("暂停").center();
    let click = |t: &mut Harness, g: &mut app::Player, p: Vec2| { t.move_to(p); t.step(0.016, &mut |ui| g.show(ui)); t.press(); t.step(0.016, &mut |ui| g.show(ui)); t.release(); t.run(0.4, &mut |ui| g.show(ui)); };
    click(&mut t, &mut g, p);
    assert!(!g.playing);
    t.settle(ui!()); // stands still in a pause
    let p = t.find("山把影子还给了我").center();
    click(&mut t, &mut g, p);
    assert!(g.playing && g.at > 11.0 && g.at < 13.0, "{}", g.at);
    let p = t.find("花瓣落在琴键上").center();
    click(&mut t, &mut g, p);
    assert_eq!(g.song, 2);
    let p = t.find("下一首").center();
    click(&mut t, &mut g, p);
    assert_eq!(g.song, 3);
    g.at = 69.9;
    t.run(1.0, ui!());
    assert_eq!(g.song, 4);
}
