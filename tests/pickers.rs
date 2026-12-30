//! Calendars, colour pickers, the wallpaper picker, and files.
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use synex_ui::{input::Event, prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;

fn d(s: &str) -> Date {
    Date::parse(s).unwrap()
}

/// Pictures are read on other threads; wait until all of them have arrived.
fn wait(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    for _ in 0..1000 {
        t.step(FRAME, ui);
        if t.semantics().iter().all(|s| s.value.as_deref() != Some("loading")) {
            t.settle(ui);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("a picture never arrived");
}

/// Nothing may ask for another frame once everything has come to rest.
fn assert_idle(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
    t.settle(ui);
    // Things that wait for a moment, such as scroll bars, may still have to leave.
    t.run(2.0, ui);
    t.settle(ui);
    for _ in 0..5 {
        t.step(FRAME, ui);
        assert!(!t.animating, "still repainting");
    }
}

// --- Calendar ----------------------------------------------------------------

#[test]
fn calendar_pointer() {
    let mut t = Harness::new(400.0, 400.0);
    let day = Cell::new(Some(d("2026-12-23")));
    let changes = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut v = day.get();
        let cal = Calendar::new().today(d("2026-12-23")).min(d("2026-12-05")).max(d("2027-02-10"));
        if cal.disabled(|d| d.weekday() == Weekday::Friday).show(ui, &mut v).changed() {
            changes.set(changes.get() + 1);
        }
        day.set(v);
    };
    t.settle(&mut ui);
    assert_eq!(t.get("December 23, 2026").unwrap().toggled, Some(true));
    t.click("December 9, 2026", &mut ui);
    assert_eq!((day.get(), changes.get()), (Some(d("2026-12-09")), 1));
    // Fridays and days before the first one cannot be chosen.
    for off in ["December 11, 2026", "December 4, 2026", "December 1, 2026"] {
        assert!(!t.get(off).unwrap().enabled, "{off}");
        t.click(off, &mut ui);
        assert_eq!(day.get(), Some(d("2026-12-09")), "{off}");
    }
    // A pale day of the next month turns the page.
    t.click("January 2, 2027", &mut ui);
    assert_eq!(day.get(), Some(d("2027-01-02")));
    assert!(t.get("January 2027").is_some());
    t.click("Next", &mut ui);
    assert!(t.get("February 2027").is_some());
    assert!(!t.get("Next").unwrap().enabled, "nothing to choose after February");
    t.click("Today", &mut ui);
    assert!(t.get("December 2026").is_some());
    assert!(t.get("Today").is_none());
    assert!(!t.get("Previous").unwrap().enabled);
    assert_eq!(changes.get(), 2);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn calendar_keyboard() {
    let mut t = Harness::new(400.0, 400.0);
    let day = Cell::new(Some(d("2026-12-23")));
    let mut ui = |ui: &mut Ui| {
        let mut v = day.get();
        Calendar::new().today(d("2026-12-23")).week_start(Weekday::Monday).show(ui, &mut v);
        day.set(v);
    };
    t.settle(&mut ui);
    t.click("December 23, 2026", &mut ui);
    t.settle(&mut ui);
    let mut press = |keys: &[Key]| {
        for k in keys {
            t.key(Modifiers::NONE, *k, &mut ui);
        }
        t.key(Modifiers::NONE, Key::Enter, &mut ui);
        t.settle(&mut ui);
        day.get().unwrap().to_string()
    };
    assert_eq!(press(&[Key::Right]), "2026-12-24");
    assert_eq!(press(&[Key::Down]), "2026-12-31");
    assert_eq!(press(&[Key::Right]), "2027-01-01");
    assert_eq!(press(&[Key::PageUp, Key::PageUp]), "2026-11-01");
    assert_eq!(press(&[Key::PageDown, Key::End]), "2026-12-06");
    assert_eq!(press(&[Key::Home, Key::Up, Key::Left]), "2026-11-22");
    assert_idle(&mut t, &mut ui);
}

#[test]
fn calendar_quick_view() {
    let mut t = Harness::new(400.0, 400.0);
    let day = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        let mut v = day.get();
        Calendar::new().today(d("2026-12-23")).show(ui, &mut v);
        day.set(v);
    };
    t.settle(&mut ui);
    t.click("December 2026", &mut ui);
    assert!(t.get("December 9, 2026").is_none(), "the days are gone");
    t.click("2026", &mut ui);
    t.click("2024", &mut ui);
    t.click("February 2024", &mut ui);
    t.click("February 29, 2024", &mut ui);
    assert_eq!(day.get(), Some(d("2024-02-29")));
    assert_idle(&mut t, &mut ui);
}

#[test]
fn calendar_range() {
    let mut t = Harness::new(400.0, 400.0);
    let range = Cell::new(None);
    let changes = Cell::new(0);
    let mut ui = |ui: &mut Ui| {
        let mut v = range.get();
        changes.set(changes.get() + Calendar::new().today(d("2026-12-23")).show_range(ui, &mut v).changed() as i32);
        range.set(v);
    };
    t.settle(&mut ui);
    // Backwards works too.
    t.click("December 17, 2026", &mut ui);
    let over = t.find("December 9, 2026").center();
    t.move_to(over);
    t.settle(&mut ui);
    t.click("December 9, 2026", &mut ui);
    let r: DateRange = range.get().unwrap();
    assert_eq!((r, r.days()), (DateRange::new(d("2026-12-09"), d("2026-12-17")), 9));
    // The next click starts over; the same day twice is a period of one day.
    t.click("December 20, 2026", &mut ui);
    t.click("December 20, 2026", &mut ui);
    assert_eq!(range.get().unwrap().days(), 1);
    assert!(changes.get() >= 2);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn calendar_survives_odd_limits() {
    let mut t = Harness::new(300.0, 800.0);
    let (mut a, mut b, mut c) = (Some(Date::MIN), Some(Date::MAX), None);
    let mut ui = |ui: &mut Ui| {
        Calendar::new().show(ui, &mut a);
        Calendar::new().id(Id::new("max")).week_numbers(true).show(ui, &mut b);
        // The wrong way round, everything disabled, and no room.
        Calendar::new().id(Id::new("odd")).min(Date::MAX).max(Date::MIN).disabled(|_| true).width(0.0).show(ui, &mut c);
    };
    t.settle(&mut ui);
    for _ in 0..3 {
        for key in [Key::Tab, Key::Left, Key::Up, Key::PageUp, Key::PageDown, Key::Right, Key::Down, Key::Home, Key::End, Key::Enter] {
            t.key(Modifiers::NONE, key, &mut ui);
        }
    }
    assert_idle(&mut t, &mut ui);
}

#[test]
fn date_picker_opens_and_closes() {
    let mut t = Harness::new(500.0, 600.0);
    let day = Cell::new(None);
    let trip = Cell::new(None);
    let mut ui = |ui: &mut Ui| {
        let mut v = day.get();
        DatePicker::new("Due").calendar(Calendar::new().today(d("2026-12-23"))).show(ui, &mut v);
        day.set(v);
        let mut r = trip.get();
        DatePicker::new("Trip").calendar(Calendar::new().today(d("2026-12-23"))).show_range(ui, &mut r);
        trip.set(r);
    };
    t.settle(&mut ui);
    assert_eq!(t.get("Due").unwrap().value, None);
    t.click("Due", &mut ui);
    assert_eq!(t.get("Due").unwrap().expanded, Some(true));
    t.click("December 9, 2026", &mut ui);
    assert_eq!(day.get(), Some(d("2026-12-09")));
    let s = t.get("Due").unwrap();
    assert_eq!((s.expanded, s.value.as_deref()), (Some(false), Some("December 9, 2026")));
    assert_eq!(t.ui.focused(), t.id_of("Due"), "the keyboard is back on the field");
    // With the keyboard: Enter opens, the arrows are already in the calendar.
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Down, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!(day.get(), Some(d("2026-12-16")));
    t.click("Due", &mut ui);
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert_eq!(t.get("Due").unwrap().expanded, Some(false));
    // Clearing does not open the calendar.
    t.click("Clear", &mut ui);
    assert_eq!((day.get(), t.get("Due").unwrap().expanded), (None, Some(false)));
    // A period needs two clicks.
    t.click("Trip", &mut ui);
    t.click("December 9, 2026", &mut ui);
    assert_eq!(t.get("Trip").unwrap().expanded, Some(true));
    t.click("December 12, 2026", &mut ui);
    assert_eq!(trip.get().map(|r: DateRange| r.days()), Some(4));
    assert_eq!(t.get("Trip").unwrap().expanded, Some(false));
    assert_idle(&mut t, &mut ui);
}

#[test]
fn time_picker_in_every_way() {
    let mut t = Harness::new(300.0, 300.0);
    let time = Cell::new(TimeOfDay::new(9, 58));
    let mut ui = |ui: &mut Ui| {
        let mut v = time.get();
        TimePicker::new().hour12(false).show(ui, &mut v);
        time.set(v);
    };
    let now = |time: &Cell<TimeOfDay>| (time.get().hour(), time.get().minute());
    t.settle(&mut ui);
    let (hour, minute) = (t.find("Hour"), t.find("Minute"));
    // One row down, then the mouse wheel over the end of the hour; the hour stays.
    t.click_at(minute.center() + vec2(0.0, 34.0), &mut ui);
    assert_eq!(now(&time), (9, 59));
    t.event(Event::Wheel(vec2(0.0, -60.0)));
    t.settle(&mut ui);
    assert_eq!(now(&time), (9, 0));
    // Keyboard: up and down turn, left and right change the wheel.
    t.key(Modifiers::NONE, Key::Up, &mut ui);
    t.key(Modifiers::NONE, Key::Left, &mut ui);
    t.key(Modifiers::NONE, Key::Down, &mut ui);
    assert_eq!(now(&time), (10, 59));
    // Dragging by three rows and holding still.
    t.settle(&mut ui);
    t.move_to(hour.center());
    t.step(FRAME, &mut ui);
    t.press();
    for i in 1..=10 {
        t.move_to(hour.center() - vec2(0.0, 34.0 * 0.3 * i as f32));
        t.step(FRAME, &mut ui);
    }
    t.run(0.3, &mut ui);
    t.release();
    t.settle(&mut ui);
    assert_eq!(now(&time), (13, 59));
    // A flick goes further than the hand.
    t.move_to(minute.center());
    t.step(FRAME, &mut ui);
    t.press();
    for i in 1..=4 {
        t.move_to(minute.center() - vec2(0.0, 25.0 * i as f32));
        t.step(FRAME, &mut ui);
    }
    t.release();
    t.settle(&mut ui);
    let m = time.get().minute();
    assert!((5..30).contains(&m), "{m}");
    // The app may change the value at any time.
    time.set(TimeOfDay::new(0, 0));
    t.settle(&mut ui);
    assert_eq!(t.get("Minute").unwrap().value.as_deref(), Some("00"));
    assert_eq!(now(&time), (0, 0));
    assert_idle(&mut t, &mut ui);
}

#[test]
fn time_picker_with_halves_and_steps() {
    let mut t = Harness::new(300.0, 300.0);
    let time = Cell::new(TimeOfDay::new(0, 7));
    let mut ui = |ui: &mut Ui| {
        let mut v = time.get();
        TimePicker::new().hour12(true).minute_step(15).show(ui, &mut v);
        time.set(v);
    };
    t.settle(&mut ui);
    // A value between the steps is not touched before the user does something.
    assert_eq!(time.get(), TimeOfDay::new(0, 7));
    assert_eq!(t.get("Hour").unwrap().value.as_deref(), Some("12"));
    let half = t.find("AM").center();
    t.click_at(half + vec2(0.0, 34.0), &mut ui);
    assert_eq!(time.get(), TimeOfDay::new(12, 7));
    let minute = t.find("Minute").center();
    t.click_at(minute + vec2(0.0, 34.0), &mut ui);
    assert_eq!(time.get().minute() % 15, 0);
    t.click_at(half - vec2(0.0, 34.0), &mut ui);
    assert_eq!(time.get().hour(), 0);
    // Past eleven comes noon, not midnight again.
    let hour = t.find("Hour").center();
    t.click_at(hour - vec2(0.0, 34.0), &mut ui);
    assert_eq!(time.get().hour(), 23);
    t.click_at(hour + vec2(0.0, 34.0), &mut ui);
    assert_eq!(time.get().hour(), 0);
    assert_idle(&mut t, &mut ui);
}

// --- Colours -----------------------------------------------------------------

#[test]
fn color_picker_pointer_and_keys() {
    let mut t = Harness::new(400.0, 700.0);
    let color = Cell::new(Color::hex(0x3366CC).with_alpha(0.5));
    let mut ui = |ui: &mut Ui| {
        let mut c = color.get();
        ui.color_picker(&mut c);
        color.set(c);
    };
    t.settle(&mut ui);
    assert_eq!(color.get(), Color::hex(0x3366CC).with_alpha(0.5), "showing it changes nothing");
    let field = t.find("Saturation and brightness");
    // Down to black and back up: the hue is still there.
    t.drag(field.center(), field.at(0.9, 1.0), &mut ui);
    assert_eq!(color.get().to_u8()[..3], [0, 0, 0]);
    t.drag(field.at(0.9, 0.99), field.at(1.0, 0.0), &mut ui);
    let (h, s, v) = color.get().to_hsv();
    assert!((h - 220.0).abs() < 1.0 && s > 0.99 && v > 0.99, "{h} {s} {v}");
    // Without `alpha` the opacity is left alone.
    assert_eq!(color.get().a, 0.5);
    // Keyboard: ten steps darker, then the hue.
    t.key(Modifiers::SHIFT, Key::Down, &mut ui);
    assert!((color.get().to_hsv().2 - 0.9).abs() < 0.01);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Home, &mut ui);
    assert_eq!(color.get().to_hsv().0.round(), 0.0);
    assert_eq!(t.get("Hue").unwrap().value.as_deref(), Some("0°"));
    // Copy.
    t.click("Copy", &mut ui);
    assert_eq!(t.ui.clipboard_text().as_deref(), Some(&*color.get().with_alpha(1.0).to_hex()));
    assert!(t.get("Copied").is_some());
    t.run(2.0, &mut ui);
    assert!(t.get("Copied").is_none());
    assert_idle(&mut t, &mut ui);
}

#[test]
fn color_swatches_and_recent() {
    let mut t = Harness::new(400.0, 800.0);
    let color = Cell::new(Color::hex(0x3366CC));
    let mine = [0xFF0000, 0x00FF00, 0x00FF00, 0x0000FF].map(Color::hex);
    let mut ui = |ui: &mut Ui| {
        let mut c = color.get();
        ColorPicker::new().alpha(true).presets(mine).wallpaper_colors(false).show(ui, &mut c);
        color.set(c);
    };
    t.settle(&mut ui);
    assert!(t.get("Recent").is_none(), "nothing yet");
    t.click("#FF0000", &mut ui);
    assert_eq!(color.get(), mine[0]);
    // The row is one stop for the keyboard; the arrows move inside.
    t.key(Modifiers::NONE, Key::Right, &mut ui);
    assert_eq!(color.get(), mine[0]);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(color.get(), mine[1]);
    let field = t.find("Saturation and brightness");
    t.click_at(field.at(0.5, 0.5), &mut ui);
    assert!(t.get("Recent").is_some());
    let opacity = t.find("Opacity");
    t.click_at(opacity.at(0.5, 0.5), &mut ui);
    assert!((color.get().a - 0.5).abs() < 0.02);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn color_picker_takes_anything() {
    let mut t = Harness::new(300.0, 900.0);
    let mut odd = Color::rgba(f32::NAN, f32::INFINITY, -3.0, 7.0);
    let mut grey = Color::hex(0x808080);
    let mut ui = |ui: &mut Ui| {
        ColorPicker::new().presets([]).show(ui, &mut odd);
        ColorPicker::new().id(Id::new("b")).presets(std::iter::repeat_n(Color::WHITE, 5000)).width(10.0).show(ui, &mut grey);
    };
    t.settle(&mut ui);
    for _ in 0..12 {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        t.key(Modifiers::NONE, Key::Left, &mut ui);
        t.key(Modifiers::NONE, Key::End, &mut ui);
    }
    assert_idle(&mut t, &mut ui);
}

#[test]
fn color_well_opens_a_picker() {
    let mut t = Harness::new(700.0, 700.0);
    let color = Cell::new(Color::hex(0x3366CC));
    let mut ui = |ui: &mut Ui| {
        let mut c = color.get();
        ui.color_well("Ink", &mut c);
        color.set(c);
    };
    t.settle(&mut ui);
    assert_eq!(t.get("Ink").unwrap().value.as_deref(), Some("#3366CC"));
    t.click("Ink", &mut ui);
    t.click("#30D158", &mut ui);
    assert_eq!(color.get(), Color::hex(0x30D158));
    assert_eq!(t.get("Ink").unwrap().expanded, Some(true), "stays open to try more");
    t.key(Modifiers::NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Hue").is_none());
    assert_idle(&mut t, &mut ui);
}

// --- Files -------------------------------------------------------------------

#[test]
fn file_dialog_answers_once() {
    let mut t = Harness::new(300.0, 300.0);
    let (a, b) = (Id::new("a"), Id::new("b"));
    let results = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        if ui.button("Open").clicked() {
            ui.open_file_dialog(a, FileDialog::images().title("Pictures"));
            ui.open_file_dialog(a, FileDialog::folder());
            ui.open_file_dialog(b, FileDialog::folder());
        }
        for id in [a, b] {
            if let Some(f) = ui.file_dialog_result(id) {
                results.borrow_mut().push((id, f));
            }
        }
    };
    t.settle(&mut ui);
    assert!(t.file_dialog().is_none());
    t.click("Open", &mut ui);
    // The second one with the same id was ignored.
    assert_eq!(t.file_dialog(), Some(FileDialog::images().title("Pictures")));
    t.answer_file_dialog(&["x.png", "y.png"]);
    t.run(0.1, &mut ui);
    assert_eq!(*results.borrow(), [(a, vec![PathBuf::from("x.png"), "y.png".into()])]);
    assert_eq!(t.file_dialog(), Some(FileDialog::folder()));
    t.answer_file_dialog(&[""; 0]);
    t.run(0.1, &mut ui);
    assert_eq!(results.borrow().len(), 1, "cancelled");
    assert!(t.file_dialog().is_none() && !t.ui.file_dialog_open(b));
    assert_idle(&mut t, &mut ui);
}

#[test]
fn drop_zone_filters_files() {
    let mut t = Harness::new(400.0, 300.0);
    let got = RefCell::new(Vec::new());
    let mut ui = |ui: &mut Ui| {
        let r = DropZone::new().dialog(FileDialog::images()).show(ui);
        assert_eq!(r.files.is_empty(), !r.response.changed());
        got.borrow_mut().extend(r.files);
    };
    t.settle(&mut ui);
    t.event(Event::FileHovered("a.png".into()));
    t.run(0.5, &mut ui);
    assert!(t.get("Let go to add them").is_some());
    t.event(Event::FileDropped("a.PNG".into()));
    t.event(Event::FileDropped("b.txt".into()));
    t.settle(&mut ui);
    assert_eq!(*got.borrow(), [PathBuf::from("a.PNG")]);
    t.event(Event::FileDropped("b.txt".into()));
    t.run(0.2, &mut ui);
    assert!(t.get("This kind of file does not work here").is_some());
    t.run(3.0, &mut ui);
    // The keyboard opens the dialog too.
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.answer_file_dialog(&["c.png"]);
    t.settle(&mut ui);
    assert_eq!(got.borrow().len(), 2);
    assert_idle(&mut t, &mut ui);
    // A pointer that rests on it does not keep the window busy.
    let r = t.find("Drop files here");
    t.move_to(r.center());
    assert_idle(&mut t, &mut ui);
}

// --- Wallpaper ---------------------------------------------------------------

fn walls() -> Vec<PathBuf> {
    ["dusk-lake", "dunes", "petals"].iter().map(|n| format!("assets/wallpapers/{n}.jpg").into()).collect()
}

/// A picture file that exists only during a test.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let dir = std::env::temp_dir().join(format!("synex-pickers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        Temp(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        // Succeeds for the last one.
        let _ = self.0.parent().map(std::fs::remove_dir);
    }
}

#[test]
fn wallpaper_from_a_tile() {
    let mut t = Harness::new(900.0, 1100.0);
    let files = walls();
    let wall = RefCell::new(Background::scene(Scene::Mesh).speed(0.0));
    let changes = Cell::new(0);
    t.background(wall.borrow().clone());
    let mut ui = |ui: &mut Ui| {
        let r = WallpaperPicker::new().files(&files).show(ui, &mut wall.borrow_mut());
        changes.set(changes.get() + r.changed() as i32);
    };
    wait(&mut t, &mut ui);
    assert_eq!(t.get("Mesh").unwrap().toggled, Some(true));
    assert_eq!(changes.get(), 0);
    t.click("petals", &mut ui);
    wait(&mut t, &mut ui);
    for _ in 0..500 {
        if !t.ui.background_loading() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        t.step(FRAME, &mut ui);
    }
    wait(&mut t, &mut ui);
    assert_eq!(wall.borrow().path(), Some(files[2].as_path()));
    assert_eq!(t.ui.background(), &*wall.borrow());
    assert_eq!(changes.get(), 1);
    assert_eq!(t.get("petals").unwrap().toggled, Some(true));
    // The speed the user had chosen is still there for the next scene.
    t.click("Silk", &mut ui);
    wait(&mut t, &mut ui);
    assert_eq!(*wall.borrow(), Background::scene(Scene::Silk).speed(0.0));
    // Clicking the current one again does nothing.
    t.click("Silk", &mut ui);
    assert_eq!(changes.get(), 2);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn wallpaper_tuning_does_not_reload() {
    let mut t = Harness::new(900.0, 900.0);
    let file = Background::file(&walls()[2]);
    let wall = RefCell::new(file.clone());
    t.background(file.clone());
    let mut ui = |ui: &mut Ui| {
        ui.wallpaper_picker(&mut wall.borrow_mut());
    };
    wait(&mut t, &mut ui);
    for label in ["Blur", "Dimming", "Vignette", "Zoom"] {
        let r = t.find(label);
        t.click_at(r.at(0.5, 0.8), &mut ui);
        assert!(!t.ui.background_loading());
        assert_eq!(t.ui.background(), &*wall.borrow(), "{label}");
    }
    let text = wall.borrow().to_text().unwrap();
    for part in ["blur=", "dim=", "vignette=", "zoom="] {
        assert!(text.contains(part), "{text}");
    }
    // The focus follows the pointer, and the arrow keys.
    wait(&mut t, &mut ui);
    let preview = t.find("Part of the picture to keep");
    t.drag(preview.center(), preview.at(0.0, 1.0), &mut ui);
    wait(&mut t, &mut ui);
    assert_eq!(t.get("Part of the picture to keep").unwrap().value.as_deref(), Some("0%, 100%"));
    t.key(Modifiers::SHIFT, Key::Right, &mut ui);
    wait(&mut t, &mut ui);
    assert_eq!(t.get("Part of the picture to keep").unwrap().value.as_deref(), Some("10%, 100%"));
    t.click("Tile", &mut ui);
    wait(&mut t, &mut ui);
    assert!(t.get("Part of the picture to keep").is_none(), "a tiled picture has none");
    t.click("Reset", &mut ui);
    assert_eq!(*wall.borrow(), file);
    wait(&mut t, &mut ui);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn wallpaper_from_own_files() {
    let mut t = Harness::new(900.0, 1100.0);
    let good = Temp::new("beach.jpg", &std::fs::read(&walls()[1]).unwrap());
    let broken = Temp::new("broken.png", b"this is not a picture");
    let wall = RefCell::new(Background::scene(Scene::Hills).speed(0.0));
    let own = RefCell::new(Vec::new());
    t.background(wall.borrow().clone());
    let mut ui = |ui: &mut Ui| {
        WallpaperPicker::new().recent(&mut own.borrow_mut()).show(ui, &mut wall.borrow_mut());
    };
    let alert = |t: &Harness| t.semantics().into_iter().find(|s| s.role == Role::Alert).map(|s| s.label);
    wait(&mut t, &mut ui);
    // Cancelling changes nothing.
    t.click("Add picture or video", &mut ui);
    assert!(t.file_dialog().is_some());
    t.answer_file_dialog(&[""; 0]);
    wait(&mut t, &mut ui);
    assert!(own.borrow().is_empty());
    // Several at once: the broken one is left out with a message, the good one is used.
    t.click("Add picture or video", &mut ui);
    t.answer_file_dialog(&[&broken.0, &good.0]);
    wait(&mut t, &mut ui);
    assert_eq!(*own.borrow(), [good.0.clone()]);
    assert_eq!(wall.borrow().path(), Some(good.0.as_path()));
    assert!(alert(&t).unwrap().contains("broken.png"));
    t.click("Close", &mut ui);
    assert_eq!(alert(&t), None);
    // Dropping a file that is not there, or something that is no picture.
    t.event(Event::FileDropped("gone/missing.jpg".into()));
    wait(&mut t, &mut ui);
    assert!(alert(&t).unwrap().contains("missing.jpg"));
    assert_eq!((own.borrow().len(), wall.borrow().path()), (1, Some(good.0.as_path())));
    t.event(Event::FileDropped("notes.txt".into()));
    wait(&mut t, &mut ui);
    assert!(alert(&t).unwrap().contains("notes.txt"));
    // The message leaves by itself.
    t.run(10.0, &mut ui);
    assert_eq!(alert(&t), None);
    // Taking it off the list does not change the wallpaper.
    let tile = t.find("beach");
    t.move_to(tile.center());
    t.settle(&mut ui);
    t.click("Remove", &mut ui);
    assert!(own.borrow().is_empty());
    assert_eq!(wall.borrow().path(), Some(good.0.as_path()));
    wait(&mut t, &mut ui);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn wallpaper_keyboard() {
    let mut t = Harness::new(900.0, 1100.0);
    let files = walls();
    let wall = RefCell::new(Background::scene(Scene::Mesh).speed(0.0));
    t.background(wall.borrow().clone());
    let mut ui = |ui: &mut Ui| {
        WallpaperPicker::new().files(&files).show(ui, &mut wall.borrow_mut());
    };
    wait(&mut t, &mut ui);
    // Click between two tiles: the grid has the keyboard, nothing is chosen.
    let (a, b) = (t.find("Mesh"), t.find("Aurora"));
    t.click_at(vec2((a.right() + b.x) * 0.5, a.center().y), &mut ui);
    for key in [Key::Right, Key::Right, Key::Enter] {
        t.key(Modifiers::NONE, key, &mut ui);
    }
    wait(&mut t, &mut ui);
    assert_eq!(*wall.borrow(), Background::scene(Scene::Silk).speed(0.0));
    for key in [Key::Down, Key::Space] {
        t.key(Modifiers::NONE, key, &mut ui);
    }
    wait(&mut t, &mut ui);
    assert_eq!(wall.borrow().path(), Some(files[2].as_path()));
    for key in [Key::End, Key::Enter] {
        t.key(Modifiers::NONE, key, &mut ui);
    }
    assert!(t.file_dialog().is_some(), "the last tile opens the dialog");
}

#[test]
fn wallpaper_grid_is_reached_with_tab() {
    let mut t = Harness::new(900.0, 1100.0);
    let wall = RefCell::new(Background::scene(Scene::Mesh).speed(0.0));
    t.background(wall.borrow().clone());
    let mut ui = |ui: &mut Ui| {
        ui.wallpaper_picker(&mut wall.borrow_mut());
    };
    wait(&mut t, &mut ui);
    // The grid is the last stop, and starts on the current wallpaper.
    t.key(Modifiers::SHIFT, Key::Tab, &mut ui);
    for key in [Key::Right, Key::Enter] {
        t.key(Modifiers::NONE, key, &mut ui);
    }
    wait(&mut t, &mut ui);
    assert_eq!(*wall.borrow(), Background::scene(Scene::Aurora).speed(0.0));
    // Forwards it comes round to the same place, and passes every control on the way.
    let grid = t.ui.focused();
    let mut stops = std::collections::HashSet::new();
    while stops.len() < 40 {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        if t.ui.focused() == grid {
            break;
        }
        assert!(stops.insert(t.ui.focused()), "going round without the grid");
    }
    assert!((8..40).contains(&stops.len()), "{} stops", stops.len());
}

#[test]
fn wallpaper_with_ten_thousand_files() {
    let mut t = Harness::new(900.0, 700.0);
    // None of them exists; only those in sight may be looked at.
    let files: Vec<PathBuf> = (0..10_000).map(|i| format!("nowhere/{i}.jpg").into()).collect();
    let mut wall = Background::file(files[9_999].clone());
    let mut ui = |ui: &mut Ui| {
        ui.scroll(|ui| WallpaperPicker::new().files(&files).show(ui, &mut wall));
    };
    let start = std::time::Instant::now();
    wait(&mut t, &mut ui);
    let tiles = t.semantics().iter().filter(|s| s.value.as_deref().is_some_and(|v| v.contains("is gone"))).count();
    assert!((1..60).contains(&tiles), "{tiles} tiles");
    t.move_to(vec2(400.0, 300.0));
    for _ in 0..20 {
        t.event(Event::Wheel(vec2(0.0, -20_000.0)));
        t.step(FRAME, &mut ui);
    }
    wait(&mut t, &mut ui);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    assert_idle(&mut t, &mut ui);
}

#[test]
fn wallpaper_tiles_keep_their_place_in_mind() {
    let mut t = Harness::new(900.0, 1100.0);
    let files = RefCell::new(walls());
    let wall = RefCell::new(Background::file(&walls()[0]));
    t.background(wall.borrow().clone());
    let mut ui = |ui: &mut Ui| {
        WallpaperPicker::new().files(&files.borrow()).show(ui, &mut wall.borrow_mut());
    };
    wait(&mut t, &mut ui);
    let (id, before) = (t.id_of("dusk-lake"), t.find("dusk-lake"));
    files.borrow_mut().reverse();
    wait(&mut t, &mut ui);
    assert_eq!(t.id_of("dusk-lake"), id);
    assert!(t.find("dusk-lake").x > before.x);
    assert_eq!(t.get("dusk-lake").unwrap().toggled, Some(true));
    // The same file twice does no harm.
    files.borrow_mut().push(walls()[0].clone());
    wait(&mut t, &mut ui);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn wallpaper_picker_without_anything() {
    let mut t = Harness::new(240.0, 500.0);
    let gone = RefCell::new(Background::file("nowhere/at/all.jpg"));
    let mut ui = |ui: &mut Ui| {
        WallpaperPicker::new().scenes([]).can_add(false).appearance(false).frameless().show(ui, &mut gone.borrow_mut());
        let mut plain = Background::color(Color::hex(0x224466));
        WallpaperPicker::new().id(Id::new("b")).width(0.0).show(ui, &mut plain);
    };
    t.settle(&mut ui);
    assert_idle(&mut t, &mut ui);
}

#[test]
fn appearance_controls_change_the_window() {
    let mut t = Harness::new(900.0, 900.0);
    let mut wall = Background::scene(Scene::Silk).speed(0.0);
    t.background(wall.clone());
    let mut ui = |ui: &mut Ui| {
        ui.wallpaper_picker(&mut wall);
    };
    wait(&mut t, &mut ui);
    t.click("Light", &mut ui);
    assert_eq!(t.ui.scheme(), Scheme::Light);
    let own = t.ui.accent();
    assert!(own.is_some());
    t.click("Accent colour from the wallpaper", &mut ui);
    assert_eq!(t.ui.accent(), None);
    t.click("Accent colour from the wallpaper", &mut ui);
    assert_eq!(t.ui.accent(), own, "the user's own colour is remembered");
    let r = t.find("Frost of the glass");
    t.click_at(r.at(0.9, 0.8), &mut ui);
    assert!(t.ui.glass_density() > 0.8);
    assert_idle(&mut t, &mut ui);
}

/// `Style::absolute` counts from the edges of the parent, not of the window.
#[test]
fn absolute_children_stay_in_their_parent() {
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        let (a, b) = (ui.make_id("a"), ui.make_id("b"));
        ui.add(Node::new(a, Style::stack().size(100.0, 80.0).margin(30.0)), |ui| {
            ui.describe(b, Semantics::new(Role::Image, "inside"));
            ui.leaf(Node::new(b, Style::row().absolute(Some(10.0), Some(10.0), Some(20.0), Some(5.0))));
        });
    };
    t.settle(&mut ui);
    assert_eq!(t.find("inside"), rect(40.0, 40.0, 70.0, 65.0));
}

#[test]
fn a_colour_can_be_typed() {
    let color = Cell::new(Color::hex(0x3366CC).with_alpha(0.5));
    let mut t = Harness::new(420.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        let mut c = color.get();
        ColorPicker::new().alpha(true).show(ui, &mut c);
        color.set(c);
    };
    t.settle(&mut ui);
    t.click("#RRGGBB", &mut ui);
    t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
    t.type_text("#ff80", &mut ui);
    assert_eq!(color.get().with_alpha(1.0).to_hex(), "#3366CC", "half a colour is not one");
    t.type_text("0z0", &mut ui);
    assert_eq!(color.get().to_u8(), Color::hex(0xFF8000).with_alpha(0.5).to_u8(), "the opacity stays, letters that mean nothing are left out");
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert!(t.get("#RRGGBB").unwrap().value.unwrap().starts_with("#FF8000"));
    t.key(Modifiers::COMMAND, Key::Char('a'), &mut ui);
    t.type_text("0f0", &mut ui);
    t.key(Modifiers::NONE, Key::Enter, &mut ui);
    assert_eq!(color.get().with_alpha(1.0).to_hex(), "#00FF00", "the short form");
}

#[test]
fn built_in_words_follow_the_locale() {
    let mut t = Harness::new(500.0, 400.0);
    let mut open = true;
    let mut ui = |ui: &mut Ui| {
        ui.set_locale(Locale::CHINESE);
        Dialog::new("Settings").show(ui, &mut open, |ui| {
            Select::new(&["A", "B"]).label("Letter").show(ui, &mut 0);
            Stepper::new(0..=9).label("人数").show(ui, &mut 3);
        });
    };
    t.settle(&mut ui);
    for word in ["关闭", "增加人数", "减少人数", "Settings"] {
        assert!(t.get(word).is_some(), "{word}");
    }
    // Every word is there once, and the translation keeps the place for the name.
    let words = Locale::CHINESE.words;
    for (i, (a, b)) in words.iter().enumerate() {
        assert_eq!(a.contains("{}"), b.contains("{}"), "{a}");
        assert!(words[..i].iter().all(|w| w.0 != *a), "{a} twice");
    }
}

// --- Together with other widgets -----------------------------------------------------

/// The wheel turns a page. A picker that comes under the pointer on the way must not take it.
#[test]
fn a_time_picker_that_scrolls_by_does_not_turn() {
    let area = Id::new("page");
    let time = Cell::new(TimeOfDay::new(9, 30));
    let mut ui = |ui: &mut Ui| {
        ScrollArea::vertical().id(area).fill().show(ui, |ui| {
            (0..16).for_each(|i| ui.label(format!("above {i}")));
            let mut v = time.get();
            TimePicker::new().hour12(true).show(ui, &mut v);
            time.set(v);
            (0..60).for_each(|i| ui.label(format!("below {i}")));
        });
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    t.move_to(vec2(60.0, 200.0));
    t.settle(&mut ui);
    for _ in 0..12 {
        t.event(Event::Wheel(vec2(0.0, -50.0)));
        t.run(0.05, &mut ui);
    }
    t.settle(&mut ui);
    assert_eq!((t.ui.scroll_offset(area).y, time.get()), (600.0, TimeOfDay::new(9, 30)));
    // The half of the day has an end, where the page goes on.
    t.ui.scroll_to(area, vec2(0.0, 300.0));
    t.settle(&mut ui);
    t.move_to(t.find("AM").center());
    for _ in 0..2 {
        t.event(Event::Wheel(vec2(0.0, -60.0)));
        t.run(0.5, &mut ui);
    }
    t.settle(&mut ui);
    assert_eq!((t.ui.scroll_offset(area).y, time.get()), (360.0, TimeOfDay::new(21, 30)));
}

#[test]
fn pickers_can_be_switched_off() {
    let (mut time, mut day, mut due, mut c) = (TimeOfDay::new(9, 30), None, None, Color::WHITE);
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            TimePicker::new().enabled(false).show(ui, &mut time);
            Calendar::new().today(d("2026-12-16")).enabled(false).show(ui, &mut day);
            DatePicker::new("Due").enabled(false).show(ui, &mut due);
            ColorWell::new("Tint").enabled(false).show(ui, &mut c);
        });
    };
    let mut t = Harness::new(500.0, 700.0);
    t.settle(&mut ui);
    t.move_to(t.find("Hour").center());
    t.run(0.5, &mut ui);
    t.event(Event::Wheel(vec2(0.0, -70.0)));
    for l in ["Hour", "December 9, 2026", "Due", "Tint"] {
        assert!(!t.get(l).unwrap().enabled, "{l}");
        t.click(l, &mut ui);
    }
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    assert_eq!(t.ui.focused(), None);
    assert_eq!((time, day, due), (TimeOfDay::new(9, 30), None, None));
}

#[test]
fn pickers_in_popovers_give_the_focus_back() {
    let (off, day, mut c) = (Cell::new(false), Cell::new(Some(d("2026-12-16"))), Color::WHITE);
    let mut ui = |ui: &mut Ui| {
        ui.button("Before");
        ui.disabled(off.get(), |ui| {
            let mut v = day.get();
            ui.date_picker("Birthday", &mut v);
            day.set(v);
            ui.color_well("Tint", &mut c);
        });
        ui.button("After");
    };
    for name in ["Birthday", "Tint"] {
        off.set(false);
        let mut t = Harness::new(700.0, 700.0);
        t.settle(&mut ui);
        while t.ui.focused() != t.id_of(name) {
            t.key(Modifiers::NONE, Key::Tab, &mut ui);
        }
        for _ in 0..2 {
            t.key(Modifiers::NONE, Key::Enter, &mut ui);
            t.settle(&mut ui);
            if t.ui.focused() == t.id_of(name) {
                t.key(Modifiers::NONE, Key::Tab, &mut ui);
            }
            assert_eq!(t.get(name).unwrap().expanded, Some(true));
            assert_ne!(t.ui.focused(), t.id_of(name));
            t.key(Modifiers::NONE, Key::Escape, &mut ui);
            t.settle(&mut ui);
            assert_eq!(t.get(name).unwrap().expanded, Some(false));
            assert_eq!(t.ui.focused(), t.id_of(name), "{name}");
        }
        // Loading starts while it is open.
        t.click(name, &mut ui);
        off.set(true);
        t.settle(&mut ui);
        assert_eq!(t.get(name).unwrap().expanded, Some(false));
    }
    // The date can be removed without a mouse.
    off.set(false);
    let mut t = Harness::new(700.0, 700.0);
    t.settle(&mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Tab, &mut ui);
    t.key(Modifiers::NONE, Key::Delete, &mut ui);
    assert_eq!((day.get(), t.get("Birthday").unwrap().expanded), (None, Some(false)));
}

#[test]
fn a_date_picker_fits_into_a_narrow_window() {
    let mut day = Some(d("2026-12-16"));
    let mut ui = |ui: &mut Ui| {
        DatePicker::new("Due").show(ui, &mut day);
    };
    for w in [240.0, 280.0, 400.0] {
        let mut t = Harness::new(w, 500.0);
        t.settle(&mut ui);
        t.click("Due", &mut ui);
        for l in ["December 5, 2026", "December 6, 2026"] {
            let r = t.ui.rect_of(t.id_of(l).unwrap()).unwrap();
            assert!(r.x >= 8.0 && r.right() <= w - 8.0 && r.w > 20.0, "{l} at {w}: {r:?}");
        }
    }
}

/// A screen reader hears of the day the arrow keys arrive at.
#[test]
fn a_calendar_tells_which_day_is_current() {
    let mut day = Some(d("2026-12-16"));
    let mut ui = |ui: &mut Ui| {
        Calendar::new().show(ui, &mut day);
    };
    let mut t = Harness::new(400.0, 400.0);
    t.settle(&mut ui);
    let grid = |t: &Harness| t.semantics().into_iter().find(|s| s.role == Role::Table).unwrap();
    while t.ui.focused() != t.id_of(&grid(&t).label) {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
    }
    for (k, l) in [(Key::Right, "December 17, 2026"), (Key::Down, "December 24, 2026")] {
        t.key(Modifiers::NONE, k, &mut ui);
        t.settle(&mut ui);
        assert!(t.id_of(l).is_some() && grid(&t).active == t.id_of(l), "{l}");
    }
}

#[test]
fn colours_and_wallpapers_tell_which_one_is_current() {
    let (mut c, mut bg) = (Color::WHITE, Background::scene(Scene::ALL[0]));
    let mut ui = |ui: &mut Ui| {
        ui.column(|ui| {
            ColorPicker::new().presets([Color::hex(0xFF0000), Color::hex(0x00FF00)]).show(ui, &mut c);
            WallpaperPicker::new().show(ui, &mut bg);
        });
    };
    let mut t = Harness::new(600.0, 900.0);
    wait(&mut t, &mut ui);
    let mut found = Vec::new();
    for _ in 0..12 {
        t.key(Modifiers::NONE, Key::Tab, &mut ui);
        t.key(Modifiers::NONE, Key::Right, &mut ui);
        t.settle(&mut ui);
        let all = t.semantics();
        for now in all.iter().filter(|s| s.role == Role::Group && s.active.is_some()) {
            assert!(all.iter().any(|s| now.active == t.id_of(&s.label)), "{}", now.label);
            found.push(now.label.clone());
        }
    }
    assert!(found.contains(&"Presets".to_string()) && found.contains(&"Wallpaper".to_string()), "{found:?}");
}
