//! The gallery is what people try first and copy from: every control in it does what it says,
//! more than once and after others were used.
use synex_ui::input::Event;
use synex_ui::{prelude::*, testing::Harness};

#[path = "../examples/gallery/app.rs"]
mod gallery;

const FRAME: f32 = 1.0 / 60.0;
const PLAIN: Modifiers = Modifiers::NONE;
type Build<'a> = &'a mut dyn FnMut(&mut Ui);

fn start(page: usize, wall: &str, h: f32) -> (Harness, gallery::Gallery) {
    let mut t = Harness::new(1280.0, h);
    t.window.frameless = true;
    t.background(Background::file(gallery::wallpaper(wall)).parallax(12.0));
    let mut g = gallery::Gallery::default();
    g.page = page;
    (t, g)
}
/// What the first widget with this label and a value says.
fn value(t: &Harness, l: &str) -> String {
    t.semantics().iter().filter(|s| s.label == l).find_map(|s| s.value.clone()).unwrap_or_default()
}
fn on(t: &Harness, l: &str) -> bool {
    t.semantics().iter().any(|s| s.label == l && s.toggled == Some(true))
}
fn says(t: &Harness, l: &str) -> bool {
    t.semantics().iter().any(|s| s.label.contains(l))
}
fn wall(t: &Harness) -> String {
    t.ui.background().to_text().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_string()
}
fn wait(t: &mut Harness, ui: Build) {
    // Loading may only begin some frames later, and takes long on a busy computer.
    let mut calm = 0;
    for _ in 0..600 {
        t.step(FRAME, ui);
        calm = if t.ui.background_loading() { 0 } else { calm + 1 };
        if calm > 5 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    t.run(1.2, ui);
}
/// Until something has happened that other threads have a part in, such as small pictures being
/// made. Whether it did is for the caller to check.
fn until(t: &mut Harness, ui: Build, done: &dyn Fn(&Harness) -> bool) {
    for _ in 0..1500 {
        if done(t) {
            break;
        }
        t.step(FRAME, ui);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    wait(t, ui);
}
fn command(t: &mut Harness, c: &str, ui: Build) {
    t.key(Modifiers::COMMAND, Key::Char('k'), ui);
    t.settle(ui);
    t.type_text(c, ui);
    t.key(PLAIN, Key::Enter, ui);
    wait(t, ui);
}
/// Click the track of a slider.
fn slide(t: &mut Harness, l: &str, x: f32, ui: Build) {
    let r = t.find(l);
    t.click_at(vec2(r.x + r.w * x, r.bottom() - 10.0), ui);
}
/// A click without waiting for anything to end.
fn quick(t: &mut Harness, label: &str, ui: &mut dyn FnMut(&mut Ui)) {
    let p = t.find(label).center();
    t.move_to(p);
    t.step(FRAME, ui);
    t.press();
    t.step(FRAME, ui);
    t.release();
    t.step(FRAME, ui);
}
fn has(t: &Harness, label: &str) -> bool {
    t.semantics().iter().any(|s| s.label == label)
}
/// What the first widget of this kind with this label says.
fn told(t: &Harness, role: Role, label: &str) -> String {
    t.semantics().iter().find(|s| s.role == role && s.label == label).and_then(|s| s.value.clone()).unwrap_or_default()
}

#[test]
fn a_song_that_is_moved_to_its_end_gives_way_to_the_start_of_the_next() {
    let (mut t, mut g) = start(0, "dusk-lake", 1000.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    let p = t.find("播放").center();
    t.click_at(p, &mut ui);
    let bar = vec2(708.0, 432.0);
    t.move_to(bar);
    t.step(FRAME, &mut ui);
    t.press();
    for i in 0..12 {
        t.move_to(bar + vec2(20.0 * i as f32, 0.0));
        t.step(FRAME, &mut ui);
    }
    for _ in 0..12 {
        t.step(FRAME, &mut ui);
        assert!(says(&t, "海边的信"), "the song changes while the bar is held");
    }
    t.release();
    t.run(0.5, &mut ui);
    assert!(says(&t, "午夜电车"));
    assert_eq!(value(&t, "进度"), "0:00");
}

#[test]
fn the_brightness_says_what_the_wallpaper_shows() {
    let (mut t, mut g) = start(0, "dusk-lake", 1000.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    let p = t.find("亮度").at(0.5, 0.7);
    t.click_at(p, &mut ui);
    assert_eq!(value(&t, "亮度"), "0.30");
    assert!(wall(&t).contains("dim="));
    command(&mut t, "沙丘", &mut ui);
    assert_eq!((wall(&t).as_str(), value(&t, "亮度").as_str()), ("dunes.jpg;parallax=12", "1.00"));
}

#[test]
fn the_wallpaper_page_follows_changes_from_elsewhere() {
    let (mut t, mut g) = start(9, "dusk-lake", 2600.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    t.run(1.0, &mut ui);
    command(&mut t, "沙丘", &mut ui);
    let marked = (on(&t, "dusk-lake"), on(&t, "dunes"));
    slide(&mut t, "暗角", 0.5, &mut ui);
    wait(&mut t, &mut ui);
    assert!(wall(&t).starts_with("dunes.jpg"), "a move of 暗角 brought back {}", wall(&t));
    assert_eq!(marked, (false, true));
}

#[test]
fn reset_brings_back_everything_in_the_sheet() {
    let (mut t, mut g) = start(0, "dusk-lake", 2300.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    t.click("壁纸", &mut ui);
    t.run(1.0, &mut ui);
    assert!(!says(&t, "恢复默认"), "nothing was changed yet");
    slide(&mut t, "模糊", 0.8, &mut ui);
    slide(&mut t, "玻璃浓度", 0.8, &mut ui);
    t.click("深色", &mut ui);
    t.click("恢复默认", &mut ui);
    t.run(1.0, &mut ui);
    assert_eq!((wall(&t).as_str(), t.ui.glass_density(), t.ui.scheme()), ("dusk-lake.jpg;parallax=12", 0.5, Scheme::Auto));
    assert!(!says(&t, "恢复默认"));
}

#[test]
fn reset_brings_back_the_colours_of_a_scene() {
    let mut t = Harness::new(700.0, 1300.0);
    let mut bg = Background::scene(Scene::Aurora).speed(0.0);
    t.background(bg.clone());
    let mut ui = |ui: &mut Ui| {
        WallpaperPicker::new().show(ui, &mut bg);
    };
    t.settle(&mut ui);
    t.run(1.0, &mut ui);
    t.click("Colours 1", &mut ui);
    t.run(0.6, &mut ui);
    t.click("#30D158", &mut ui);
    t.key(PLAIN, Key::Escape, &mut ui);
    t.run(0.6, &mut ui);
    assert!(wall(&t).contains("colors=#30D158"));
    t.click("Reset", &mut ui);
    t.run(0.6, &mut ui);
    assert_eq!(wall(&t), "scene:Aurora");
}

#[test]
fn ctrl_k_opens_the_same_list_on_every_page() {
    for page in 0..10 {
        let (mut t, mut g) = start(page, "dusk-lake", 1000.0);
        let mut ui = |ui: &mut Ui| g.show(ui);
        t.settle(&mut ui);
        command(&mut t, "首页", &mut ui);
        assert!(on(&t, "首页"), "page {page}: Ctrl+K, 首页, Enter did not go there");
    }
}

#[test]
fn ctrl_enter_submits_the_note_and_the_last_command_has_its_name() {
    let (mut t, mut g) = start(3, "dunes", 1600.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    let p = t.find("备注").center();
    t.click_at(p, &mut ui);
    let before = t.semantics().len();
    t.key(Modifiers::COMMAND, Key::Enter, &mut ui);
    t.run(0.5, &mut ui);
    let sent = t.semantics().len() > before;
    t.click("打开命令面板", &mut ui);
    t.type_text("baocun", &mut ui);
    t.key(PLAIN, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(says(&t, "上次运行：保存全部"));
    assert!(sent, "Ctrl+Enter did nothing that can be seen");
}

#[test]
fn a_pasted_code_replaces_what_was_typed() {
    let (mut t, mut g) = start(3, "dunes", 1600.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    // The first empty box after 4071.
    t.click_at(vec2(537.0, 952.0), &mut ui);
    for code in ["123456", "987 654"] {
        t.ui.copy_text(code);
        t.key(Modifiers::COMMAND, Key::Char('v'), &mut ui);
        assert_eq!(value(&t, "短信验证码"), code.replace(' ', ""));
    }
}

#[test]
fn controls_do_what_they_say() {
    let (mut t, mut g) = start(2, "dunes", 1800.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    let mut wrong = Vec::new();
    for (name, dark) in [("深色", true), ("浅色", false), ("深色", true), ("跟随壁纸", false)] {
        t.click(name, &mut ui);
        if t.ui.is_dark() != dark {
            wrong.push(name);
        }
    }
    // Also when the title bar changes it.
    let p = vec2(1080.0, 22.0);
    t.click_at(p, &mut ui);
    if !on(&t, "深色") {
        wrong.push("the button in the title bar");
    }
    slide(&mut t, "字号", 0.2, &mut ui);
    t.run(1.0, &mut ui);
    let r = t.find("字号");
    t.move_to(vec2(r.x + r.w * 0.2, r.bottom() - 10.0));
    for _ in 0..2 {
        t.press();
        t.step(FRAME, &mut ui);
        t.release();
        t.step(FRAME, &mut ui);
    }
    if value(&t, "字号") != "16 px" {
        wrong.push("double click on 字号");
    }
    t.click("无线局域网", &mut ui);
    assert_eq!(wrong, Vec::<&str>::new());
}

#[test]
fn a_kind_of_glass_can_be_chosen_again() {
    let (mut t, mut g) = start(1, "dusk-lake", 1100.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    let clear = on(&t, "清透") && value(&t, "模糊") == "0";
    t.click("面板", &mut ui);
    let panel = value(&t, "折射");
    slide(&mut t, "折射", 0.1, &mut ui);
    assert_ne!(value(&t, "折射"), panel);
    let still = on(&t, "面板");
    t.click("面板", &mut ui);
    assert_eq!(value(&t, "折射"), panel, "still marked: {still}");
    assert!(!clear, "清透 has a blur of 2");
}

#[test]
fn a_walk_of_15_minutes_adds_15_minutes() {
    let (mut t, mut g) = start(0, "dusk-lake", 1000.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    let numbers = |t: &Harness| -> Vec<u32> { t.semantics().iter().filter(|s| [" 千卡", " 分钟", " 小时"].iter().any(|u| s.label.contains('/') && s.label.ends_with(u))).map(|s| s.label.split('/').next().unwrap().parse().unwrap()).collect() };
    for _ in 0..4 {
        let before = numbers(&t);
        t.click("记录一次散步", &mut ui);
        t.run(3.0, &mut ui);
        let after = numbers(&t);
        assert_eq!(after[1] - before[1], 15);
        assert!(after[0] > before[0] && after[2] >= before[2], "{before:?} {after:?}");
    }
}

#[test]
fn saving_a_file_is_no_attachment() {
    let (mut t, mut g) = start(9, "dusk-lake", 2900.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    t.run(1.0, &mut ui);
    t.click("另存为…", &mut ui);
    t.answer_file_dialog(&["C:/x/便签.txt"]);
    t.run(0.5, &mut ui);
    assert!(says(&t, "便签.txt"));
    assert!(!says(&t, "已添加 1 个"));
}

/// Two places offer light and dark. Both have to change the window, to follow each other and
/// to go back to following the wallpaper.
#[test]
fn every_choice_of_light_and_dark_works() {
    for wall in ["dusk-lake", "dunes"] {
        let (mut t, mut g) = start(4, wall, 1650.0);
        let mut ui = |ui: &mut Ui| g.show(ui);
        t.run(2.0, &mut ui);
        let first = t.ui.is_dark();
        for (choice, dark) in [("浅色", false), ("深色", true), ("浅色", false), ("跟随壁纸", first)] {
            let at = t.find("外观").center();
            t.click_at(at, &mut ui);
            t.click(choice, &mut ui);
            t.settle(&mut ui);
            assert_eq!(t.ui.is_dark(), dark, "{wall}: {choice} in the menu page");
            assert_eq!(told(&t, Role::ComboBox, "外观"), choice);
        }
        let (mut t, mut g) = start(7, wall, 3300.0);
        let mut ui = |ui: &mut Ui| g.show(ui);
        t.run(2.0, &mut ui);
        for (choice, dark) in [("浅色", false), ("深色", true), ("浅色", false), ("自动", first)] {
            t.click(choice, &mut ui);
            t.settle(&mut ui);
            assert_eq!(t.ui.is_dark(), dark, "{wall}: {choice} in the settings");
        }
    }
}

#[test]
fn a_project_that_was_given_up_leaves_nothing_behind() {
    for end in ["放弃", "创建"] {
        let (mut t, mut g) = start(5, "dunes", 1200.0);
        let mut ui = |ui: &mut Ui| g.show(ui);
        t.run(1.0, &mut ui);
        t.click("新建项目", &mut ui);
        t.type_text("相册", &mut ui);
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        t.type_text("给家人看", &mut ui);
        t.click("仅自己可见", &mut ui);
        if end == "放弃" {
            t.key(Modifiers::NONE, Key::Escape, &mut ui);
            t.settle(&mut ui);
        }
        t.click(end, &mut ui);
        t.click("新建项目", &mut ui);
        assert_eq!(told(&t, Role::TextField, "名称"), "");
        assert_eq!(told(&t, Role::TextField, "说明"), "", "after {end}");
        assert_eq!(t.get("仅自己可见").and_then(|s| s.toggled), Some(false), "after {end}");
    }
}

/// A toast stays on the screen when the page changes, so its page has to keep an eye on it.
#[test]
fn toasts_work_on_every_page() {
    let (mut t, mut g) = start(5, "dunes", 1200.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    quick(&mut t, "上传", &mut ui);
    t.run(0.5, &mut ui);
    quick(&mut t, "首页", &mut ui);
    t.run(4.0, &mut ui);
    assert!(has(&t, "上传完成") && !has(&t, "正在上传…"), "an upload ends on another page");
    t.run(12.0, &mut ui);
    quick(&mut t, "对话与反馈", &mut ui);
    t.run(1.0, &mut ui);
    t.click("可撤销", &mut ui);
    t.click("数据", &mut ui);
    t.click("撤销", &mut ui);
    t.run(0.5, &mut ui);
    assert!(has(&t, "已恢复 4 个项目"), "undo works on another page");
}

/// "向边缘一甩就能关掉"
#[test]
fn an_upload_that_was_thrown_away_stays_away() {
    let (mut t, mut g) = start(5, "dunes", 1200.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    quick(&mut t, "上传", &mut ui);
    t.run(0.6, &mut ui);
    let p = t.find("正在上传…").center();
    t.move_to(p);
    t.step(FRAME, &mut ui);
    t.press();
    for i in 0..9 {
        t.move_to(p + vec2(i as f32 * 30.0, 0.0));
        t.step(FRAME, &mut ui);
    }
    t.release();
    t.run(0.5, &mut ui);
    assert!(!has(&t, "正在上传…"));
    t.run(3.0, &mut ui);
    assert!(has(&t, "上传完成"));
}

#[test]
fn the_page_says_when_it_synchronised_and_uploaded() {
    let (mut t, mut g) = start(8, "dunes", 2900.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    assert!(has(&t, "上次同步：3 分钟前"));
    t.click("立即同步", &mut ui);
    t.run(4.0, &mut ui);
    assert!(has(&t, "上次同步：刚刚") && !has(&t, "上次同步：3 分钟前"));
    quick(&mut t, "重新上传", &mut ui);
    t.run(0.5, &mut ui);
    assert!(has(&t, "正在上传照片"));
    t.run(6.0, &mut ui);
    assert!(!has(&t, "正在上传照片") && told(&t, Role::Progress, "照片已上传") == "100%");
}

#[test]
fn the_line_below_the_menus_names_what_was_chosen_last() {
    let (mut t, mut g) = start(4, "dunes", 1650.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    for (path, name) in [
        (&["文件(F)", "新建"][..], "新建"),
        (&["编辑(E)", "拷贝"], "拷贝"),
        (&["文件(F)", "导出", "JPEG 图片"], "导出 JPEG 图片"),
        (&["更多", "重命名"], "重命名"),
        (&["选项", "属性"], "属性"),
    ] {
        path.iter().for_each(|l| t.click(l, &mut ui));
        assert!(has(&t, &format!("刚刚执行：{name}")), "{name}: {:?}", t.semantics().iter().find(|s| s.label.starts_with("刚刚")));
    }
    t.key(Modifiers::CTRL, Key::Char('s'), &mut ui);
    t.settle(&mut ui);
    assert!(has(&t, "刚刚执行：保存"), "the shortcut in the menu works");
    ["文件(F)", "最近打开", "清除记录", "文件(F)", "最近打开"].iter().for_each(|l| t.click(l, &mut ui));
    assert!(!has(&t, "旅行计划.md") && has(&t, "没有记录"));
}

#[test]
fn small_things_say_what_is_true() {
    let (mut t, mut g) = start(5, "dunes", 1200.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    t.click("软件更新", &mut ui);
    t.click("立即安装", &mut ui);
    assert!(has(&t, "更新：选择了“立即安装”。"));

    let (mut t, mut g) = start(7, "dunes", 3300.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    t.click("截图", &mut ui);
    assert!(has(&t, "文件夹"), "a folder is no file");
    // Done from the menu: the next one is chosen, so that the button still has something to do.
    let p = t.find("回复设计评审").center();
    t.right_click_at(p, &mut ui);
    t.click("完成", &mut ui);
    t.click("删除任务", &mut ui);
    assert!(!has(&t, "预订高铁票") && has(&t, "给植物浇水"));
    for _ in 0..3 {
        t.click("删除任务", &mut ui);
    }
    assert!(has(&t, "都做完了") && !t.get("删除任务").expect("still there").enabled);
}

/// `set_locale` promises everything that the library says itself.
#[test]
fn screen_readers_hear_the_language_of_the_interface() {
    let mut mixed = false;
    let mut ui = |ui: &mut Ui| {
        ui.set_locale(Locale::CHINESE);
        Avatar::new("a").status(AvatarStatus::Away).show(ui);
        Checkbox::new("b").mixed(true).show(ui, &mut mixed);
        Breadcrumb::new([BreadcrumbItem::new("c"), BreadcrumbItem::new("d")]).show(ui);
        Steps::new([("e", ""), ("f", ""), ("g", "")]).show(ui, &mut 1);
        Dock::new().show(ui, |d| _ = d.add(DockItem::new(icons::HOME, "h", Color::WHITE).running(true)));
        CandleChart::new([ChartCandle::new(1.0, 3.0, 0.5, 2.0)]).name("i").show(ui);
    };
    let mut t = Harness::new(700.0, 700.0);
    t.settle(&mut ui);
    let said: Vec<String> = t.semantics().iter().filter_map(|s| s.value.clone()).collect();
    let english: Vec<_> = said.iter().filter(|v| v.chars().any(|c| c.is_ascii_alphabetic())).collect();
    assert!(!said.is_empty() && english.is_empty(), "{english:?}");
}

/// A line that was switched off in the legend is not read out either.
#[test]
fn a_hidden_series_is_not_spoken() {
    let mut t = Harness::new(700.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        LineChart::new().name("chart").labels(["1", "2"]).series(ChartSeries::new("in", [1.0, 2.0])).series(ChartSeries::new("out", [3.0, 4.0])).height(200.0).show(ui);
    };
    t.settle(&mut ui);
    assert_eq!(told(&t, Role::Image, "chart"), "in 2, out 4");
    t.click("out", &mut ui);
    t.event(Event::PointerLeft);
    t.settle(&mut ui);
    assert_eq!(told(&t, Role::Image, "chart"), "in 2");
}

/// The library: a toast that is updated in every frame can still be pulled and thrown away.
#[test]
fn a_toast_with_progress_can_be_thrown_away() {
    let id = Id::new("work");
    let mut started = false;
    let mut ui = |ui: &mut Ui| {
        if !started || ui.has_toast(id) {
            started = true;
            let p = (ui.time() / 60.0) as f32;
            ui.show_toast(Toast::loading("Working").progress(p).id(id));
        }
    };
    let mut t = Harness::new(700.0, 400.0);
    t.run(1.0, &mut ui);
    let p = t.find("Working").center();
    t.move_to(p);
    t.step(FRAME, &mut ui);
    t.press();
    for i in 0..9 {
        t.move_to(p + vec2(i as f32 * 30.0, 0.0));
        t.step(FRAME, &mut ui);
    }
    assert!(t.find("Working").center().x > p.x + 60.0, "it follows the pointer");
    t.release();
    t.run(1.0, &mut ui);
    assert!(!has(&t, "Working"));
}

#[test]
fn the_card_opens_and_closes() {
    let (mut t, mut g) = start(5, "dunes", 1200.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.run(1.0, &mut ui);
    for _ in 0..2 {
        t.click("弹出卡片", &mut ui);
        assert!(has(&t, "从按钮里长出来"));
        t.click("弹出卡片", &mut ui);
        assert!(!has(&t, "从按钮里长出来"));
    }
    t.click("弹出卡片", &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert!(!has(&t, "从按钮里长出来"));
}

/// README: the space goes right into the row of a list.
#[test]
fn a_space_in_a_list_row_pushes_the_button_to_the_end() {
    let right = |nested: bool| {
        let mut t = Harness::new(600.0, 300.0);
        let mut ui = |ui: &mut Ui| {
            List::new().show(ui, &mut None::<u32>, &[1u32], |i| *i, |ui, _, _| {
                let line = |ui: &mut Ui| {
                    ui.label("a");
                    ui.spacer();
                    ui.button("Delete");
                };
                if nested { ui.row(line) } else { line(ui) }
            });
        };
        t.settle(&mut ui);
        t.find("Delete").right()
    };
    assert!(right(false) > 560.0);
}

/// Everything in the command palette does what it is called, and can be taken back.
#[test]
fn the_commands_work() {
    let (mut t, mut g) = start(0, "dunes", 900.0);
    t.run(1.0, &mut |ui| g.show(ui));
    for (name, check) in [("深色外观", "dark"), ("浅色外观", "light"), ("深色外观", "dark"), ("外观跟随壁纸", "light"), ("极光", "Aurora"), ("沙丘", "dunes"), ("暮色湖畔", "dusk-lake"), ("外观跟随壁纸", "dark"), ("集合", "7"), ("shuju", "8"), ("shense", "dark"), ("dunes", "dunes"), ("jiguang", "Aurora"), ("首页", "0")] {
        t.key(Modifiers::COMMAND, Key::Char('k'), &mut |ui| g.show(ui));
        t.settle(&mut |ui| g.show(ui));
        t.type_text(name, &mut |ui| g.show(ui));
        t.settle(&mut |ui| g.show(ui));
        t.key(Modifiers::NONE, Key::Enter, &mut |ui| g.show(ui));
        for _ in 0..20 { t.run(0.1, &mut |ui| g.show(ui)); std::thread::sleep(std::time::Duration::from_millis(15)); }
        let wall = t.ui.background().to_text().unwrap_or_default();
        let fine = match check { "dark" => t.ui.is_dark(), "light" => !t.ui.is_dark(), "7" | "8" | "0" => g.page.to_string() == check, w => wall.to_lowercase().contains(&w.to_lowercase()) };
        assert!(fine, "{name}: dark {} page {} {wall}", t.ui.is_dark(), g.page);
        assert!(!g.commands);
    }
}

/// A picture that was added in one place is among the others in the other place.
#[test]
fn both_wallpaper_pickers_have_the_same_pictures() {
    let file = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("holiday.jpg");
    std::fs::copy(gallery::wallpaper("petals"), &file).unwrap();
    let (mut t, mut g) = start(0, "dusk-lake", 2300.0);
    t.settle(&mut |ui| g.show(ui));
    t.click("壁纸", &mut |ui| g.show(ui));
    wait(&mut t, &mut |ui| g.show(ui));
    t.click("添加图片或视频", &mut |ui| g.show(ui));
    t.answer_file_dialog(&[&file]);
    // A small picture is made of it first, and only then it becomes the wallpaper.
    until(&mut t, &mut |ui| g.show(ui), &|t| wall(t).contains("holiday.jpg"));
    assert!(wall(&t).contains("holiday.jpg"));
    // A picture that has gone is blamed by its own name.
    t.click("dunes", &mut |ui| g.show(ui));
    wait(&mut t, &mut |ui| g.show(ui));
    std::fs::remove_file(&file).unwrap();
    t.click("holiday", &mut |ui| g.show(ui));
    until(&mut t, &mut |ui| g.show(ui), &|t| t.semantics().iter().any(|s| s.role == Role::Alert));
    let said: Vec<_> = t.semantics().iter().filter(|s| s.role == Role::Alert).map(|s| s.label.clone()).collect();
    assert!(said.iter().any(|s| s.contains("holiday")), "{said:?}");
    t.click("关闭", &mut |ui| g.show(ui));
    t.click("选择器", &mut |ui| g.show(ui));
    wait(&mut t, &mut |ui| g.show(ui));
    assert!(says(&t, "holiday"));
}

/// Cells of the shopping list change what the list says, and only when they make sense.
#[test]
fn the_shopping_list_is_edited() {
    let (mut t, mut g) = start(7, "petals", 4200.0);
    let mut ui = |ui: &mut Ui| g.show(ui);
    t.settle(&mut ui);
    // The cell of a row in a column.
    let edit = |t: &mut Harness, row: &str, column: &str, text: &str, ui: &mut dyn FnMut(&mut Ui)| {
        t.run(0.6, ui);
        t.move_to(vec2(t.find(column).center().x, t.find(row).center().y));
        t.step(FRAME, ui);
        for _ in 0..2 {
            t.press();
            t.step(FRAME, ui);
            t.release();
            t.step(FRAME, ui);
        }
        t.settle(ui);
        t.type_text(text, ui);
        t.key(PLAIN, Key::Enter, ui);
        t.settle(ui);
    };
    assert!(says(&t, "合计 ¥4057"));
    edit(&mut t, "阅读灯", "单价", "400", &mut ui);
    assert!(says(&t, "合计 ¥4128") && !says(&t, "¥329"));
    edit(&mut t, "阅读灯", "单价", "many", &mut ui);
    assert!(says(&t, "合计 ¥4128"));
    edit(&mut t, "阅读灯", "数量", "2", &mut ui);
    assert!(says(&t, "合计 ¥4528"));
    edit(&mut t, "阅读灯", "名称", "台灯", &mut ui);
    assert!(says(&t, "台灯") && !says(&t, "阅读灯"));
    // The sum of a row is not for editing, and a group has no price of its own.
    edit(&mut t, "台灯", "小计", "1", &mut ui);
    edit(&mut t, "书桌", "单价", "1", &mut ui);
    assert!(says(&t, "合计 ¥4528"));
}
