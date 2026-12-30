//! Text fields, combo boxes and the command palette, driven as a user would.
use synex_ui::input::Event;
use synex_ui::{prelude::*, testing::Harness};

const FRAME: f32 = 1.0 / 60.0;
const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::COMMAND;
const SHIFT: Modifiers = Modifiers::SHIFT;
const CTRL_SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };

/// What is selected, by copying it.
fn selected(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) -> String {
    t.ui.copy_text("");
    t.key(CTRL, Key::Char('c'), ui);
    t.ui.clipboard_text().unwrap_or_default()
}

fn preedit(t: &mut Harness, text: &str, cursor: Option<(usize, usize)>, ui: &mut dyn FnMut(&mut Ui)) {
    t.event(Event::ImePreedit { text: text.into(), cursor });
    t.step(FRAME, ui);
}

fn commit(t: &mut Harness, text: &str, ui: &mut dyn FnMut(&mut Ui)) {
    // What Windows sends when a composition ends.
    t.event(Event::ImePreedit { text: String::new(), cursor: None });
    t.event(Event::ImeCommit(text.into()));
    t.step(FRAME, ui);
}

/// A window with one field, already focused with the caret at the end.
macro_rules! field {
    ($t:ident, $value:ident, $ui:ident, $text:expr, $field:expr) => {
        let $value = std::cell::RefCell::new(String::from($text));
        let mut $t = Harness::new(400.0, 300.0);
        let mut $ui = |ui: &mut Ui| {
            Container::new(Style::column().padding(20.0)).show(ui, |ui| $field.label("Field").show(ui, &mut $value.borrow_mut()));
        };
        $t.settle(&mut $ui);
        $t.click("Field", &mut $ui);
        $t.key(CTRL, Key::End, &mut $ui);
    };
}

#[test]
fn typing_and_deleting() {
    field!(t, v, ui, "", TextField::new());
    t.type_text("hello wide world", &mut ui);
    assert_eq!(*v.borrow(), "hello wide world");
    t.key(NONE, Key::Backspace, &mut ui);
    t.key(CTRL, Key::Backspace, &mut ui);
    assert_eq!(*v.borrow(), "hello wide ");
    t.key(NONE, Key::Home, &mut ui);
    t.key(NONE, Key::Delete, &mut ui);
    assert_eq!(*v.borrow(), "ello wide ");
    t.key(CTRL, Key::Delete, &mut ui);
    assert_eq!(*v.borrow(), "wide ");
    // Characters with modifiers are shortcuts, not text.
    t.event(Event::Modifiers(CTRL));
    t.type_text("q", &mut ui);
    assert_eq!(*v.borrow(), "wide ");
}

#[test]
fn emoji_and_combined_letters_are_one_character() {
    field!(t, v, ui, "a👩‍👩‍👧e\u{301}", TextField::new());
    t.key(NONE, Key::Backspace, &mut ui);
    assert_eq!(*v.borrow(), "a👩‍👩‍👧");
    t.key(NONE, Key::Left, &mut ui);
    t.type_text("b", &mut ui);
    assert_eq!(*v.borrow(), "ab👩‍👩‍👧");
    t.key(NONE, Key::Delete, &mut ui);
    assert_eq!(*v.borrow(), "ab");
}

#[test]
fn moving_and_selecting_with_the_keyboard() {
    field!(t, _v, ui, "one two 三四 five", TextField::new());
    t.key(CTRL_SHIFT, Key::Left, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "five");
    t.key(CTRL_SHIFT, Key::Left, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "三四 five");
    t.key(SHIFT, Key::Home, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "one two 三四 five");
    // An arrow without Shift goes to the edge of the selection.
    t.key(NONE, Key::Left, &mut ui);
    t.key(SHIFT, Key::Right, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "o");
    t.key(CTRL, Key::Char('a'), &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "one two 三四 five");
}

#[test]
fn clipboard_and_line_breaks() {
    field!(t, v, ui, "abc", TextField::new());
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.key(CTRL, Key::Char('x'), &mut ui);
    assert_eq!(*v.borrow(), "");
    t.key(CTRL, Key::Char('v'), &mut ui);
    t.key(CTRL, Key::Char('v'), &mut ui);
    assert_eq!(*v.borrow(), "abcabc");
    // A single line stays one.
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.ui.copy_text("x\r\ny\tz");
    t.key(CTRL, Key::Char('v'), &mut ui);
    assert_eq!(*v.borrow(), "x y z");
}

#[test]
fn undo_and_redo() {
    field!(t, v, ui, "", TextField::new());
    t.type_text("one", &mut ui);
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.type_text("two", &mut ui);
    t.key(CTRL, Key::Char('z'), &mut ui);
    assert_eq!(*v.borrow(), "one");
    t.key(CTRL, Key::Char('z'), &mut ui);
    assert_eq!(*v.borrow(), "");
    t.key(CTRL, Key::Char('z'), &mut ui);
    t.key(CTRL, Key::Char('y'), &mut ui);
    assert_eq!(*v.borrow(), "one");
    t.key(CTRL_SHIFT, Key::Char('z'), &mut ui);
    assert_eq!(*v.borrow(), "two");
}

#[test]
fn input_method_composes_without_touching_the_value() {
    field!(t, v, ui, "你们", TextField::new());
    t.key(NONE, Key::Left, &mut ui);
    let before = t.ime.expect("the input method knows the caret");
    preedit(&mut t, "hao", Some((3, 3)), &mut ui);
    assert_eq!(*v.borrow(), "你们");
    t.settle(&mut ui);
    let during = t.ime.expect("still there");
    // The whole composition is reported, so that the list of candidates does not cover it.
    assert!(during.x == before.x && during.right() > before.x + 5.0, "{before:?} {during:?}");
    // Keys belong to the input method now.
    t.key(NONE, Key::Backspace, &mut ui);
    t.key(NONE, Key::Left, &mut ui);
    assert_eq!(*v.borrow(), "你们");
    commit(&mut t, "好", &mut ui);
    assert_eq!(*v.borrow(), "你好们");
    t.key(NONE, Key::Backspace, &mut ui);
    assert_eq!(*v.borrow(), "你们");
}

#[test]
fn input_method_replaces_the_selection_only_when_it_commits() {
    field!(t, v, ui, "旧的", TextField::new());
    t.key(CTRL, Key::Char('a'), &mut ui);
    preedit(&mut t, "xin", None, &mut ui);
    // Cancelled: nothing is lost.
    commit(&mut t, "", &mut ui);
    assert_eq!(*v.borrow(), "旧的");
    preedit(&mut t, "xin", None, &mut ui);
    commit(&mut t, "新", &mut ui);
    assert_eq!(*v.borrow(), "新");
    t.key(CTRL, Key::Char('z'), &mut ui);
    assert_eq!(*v.borrow(), "旧的");
}

#[test]
fn losing_focus_drops_the_composition() {
    let (mut a, mut b) = (String::new(), String::new());
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        TextField::new().label("A").show(ui, &mut a);
        TextField::new().label("B").show(ui, &mut b);
    };
    t.settle(&mut ui);
    t.click("A", &mut ui);
    preedit(&mut t, "ni", Some((2, 2)), &mut ui);
    t.click("B", &mut ui);
    t.type_text("x", &mut ui);
    t.click("A", &mut ui);
    t.type_text("y", &mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    // Nobody is edited, so no input method either.
    t.click_at(vec2(390.0, 290.0), &mut ui);
    assert!(t.ime.is_none());
    assert_eq!((a.as_str(), b.as_str()), ("y", "x"));
}

#[test]
fn passwords_are_hidden() {
    field!(t, v, ui, "secret word", TextField::new().password());
    assert!(!t.get("Field").and_then(|s| s.value).unwrap_or_default().contains('s'));
    t.key(CTRL, Key::Char('a'), &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "");
    t.key(CTRL, Key::Char('x'), &mut ui);
    assert_eq!(*v.borrow(), "secret word");
    t.click("Show password", &mut ui);
    assert!(t.get("Hide password").is_some());
    // The button does not take the keyboard away.
    t.key(CTRL, Key::End, &mut ui);
    t.type_text("s", &mut ui);
    assert_eq!(*v.borrow(), "secret words");
}

#[test]
fn clicks_select_words_and_lines() {
    field!(t, _v, ui, "hello world", TextField::new());
    let r = t.find("Field");
    let p = vec2(r.x + 26.0, r.center().y);
    t.run(1.0, &mut ui);
    t.click_at(p, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "");
    t.run(1.0, &mut ui);
    let press = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)| {
        t.move_to(p);
        t.press();
        t.step(FRAME, ui);
        t.release();
        t.step(FRAME, ui);
    };
    press(&mut t, &mut ui);
    press(&mut t, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "hello");
    t.run(1.0, &mut ui);
    for _ in 0..3 {
        press(&mut t, &mut ui);
    }
    assert_eq!(selected(&mut t, &mut ui), "hello world");
    // Shift extends from the caret.
    t.run(1.0, &mut ui);
    t.key(NONE, Key::Home, &mut ui);
    t.event(Event::Modifiers(SHIFT));
    t.click_at(vec2(r.right() - 20.0, r.center().y), &mut ui);
    t.event(Event::Modifiers(NONE));
    assert_eq!(selected(&mut t, &mut ui), "hello world");
}

#[test]
fn dragging_past_the_edge_scrolls() {
    let long = "abcdefghij ".repeat(40);
    field!(t, _v, ui, long.as_str(), TextField::new());
    t.key(NONE, Key::Home, &mut ui);
    t.settle(&mut ui);
    let r = t.find("Field");
    t.move_to(vec2(r.x + 20.0, r.center().y));
    t.step(FRAME, &mut ui);
    t.press();
    t.step(FRAME, &mut ui);
    t.move_to(vec2(r.right() + 60.0, r.center().y));
    t.run(1.0, &mut ui);
    let one = selected(&mut t, &mut ui).len();
    t.run(1.0, &mut ui);
    let two = selected(&mut t, &mut ui).len();
    t.release();
    t.step(FRAME, &mut ui);
    assert!(one > 60 && two > one + 30, "{one} {two}");
}

#[test]
fn up_and_down_keep_the_column() {
    field!(t, v, ui, "aaaaaaaaaa\nb\naaaaaaaaaa", TextArea::new());
    // The end of a long line, over a short one, and back to the end.
    t.key(NONE, Key::Up, &mut ui);
    t.key(NONE, Key::Up, &mut ui);
    t.type_text("1", &mut ui);
    assert_eq!(*v.borrow(), "aaaaaaaaaa1\nb\naaaaaaaaaa");
    t.key(NONE, Key::Home, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.type_text("2", &mut ui);
    t.key(CTRL, Key::Home, &mut ui);
    t.type_text("3", &mut ui);
    assert_eq!(*v.borrow(), "3aaaaaaaaaa1\n2b\naaaaaaaaaa");
    // Up in the first line goes to its start, Down in the last one to its end.
    t.key(NONE, Key::Up, &mut ui);
    t.type_text("4", &mut ui);
    t.key(CTRL, Key::End, &mut ui);
    t.key(NONE, Key::Home, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.type_text("5", &mut ui);
    assert_eq!(*v.borrow(), "43aaaaaaaaaa1\n2b\naaaaaaaaaa5");
}

#[test]
fn text_area_grows_then_scrolls() {
    field!(t, v, ui, "", TextArea::new().rows(2, 5));
    let height = |t: &Harness| t.find("Field").h;
    let two = height(&t);
    for _ in 0..3 {
        t.key(NONE, Key::Enter, &mut ui);
    }
    t.settle(&mut ui);
    let four = height(&t);
    for i in 0..30 {
        t.type_text(&format!("line {i}"), &mut ui);
        t.key(NONE, Key::Enter, &mut ui);
    }
    t.settle(&mut ui);
    let five = height(&t);
    assert!(four > two + 20.0 && five > four + 10.0 && five < four * 1.6, "{two} {four} {five}");
    assert_eq!(v.borrow().lines().count(), 33);
    // The caret is visible, at the end as well as at the start.
    for key in [Key::End, Key::Home, Key::PageDown] {
        t.key(if key == Key::PageDown { NONE } else { CTRL }, key, &mut ui);
        t.settle(&mut ui);
        let (caret, r) = (t.ime.expect("focused"), t.find("Field"));
        assert!(caret.y >= r.y - 1.0 && caret.bottom() <= r.bottom() + 1.0, "{key:?} {caret:?} {r:?}");
    }
}

#[test]
fn long_words_wrap_and_nothing_overflows() {
    let word = "汉字".repeat(200) + &"w".repeat(300);
    field!(t, _v, ui, word.as_str(), TextArea::new().rows(1, 4));
    let r = t.find("Field");
    assert!(r.right() <= 400.0);
    let caret = t.ime.expect("focused");
    assert!(caret.right() <= r.right() && caret.x >= r.x);
}

#[test]
fn the_menu_of_a_field_edits() {
    field!(t, value, ui, "one two three", TextField::new());
    t.ui.copy_text("");
    let r = t.find("Field");
    let word = vec2(r.x + 50.0, r.center().y);
    // Two clicks take the word, the right one keeps it and opens the menu.
    t.click_at(word, &mut ui);
    t.click_at(word, &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "two");
    t.right_click_at(word, &mut ui);
    t.settle(&mut ui);
    t.click("Cut", &mut ui);
    assert_eq!(*value.borrow(), "one  three");
    assert_eq!(t.ui.clipboard_text().as_deref(), Some("two"));
    assert!(t.get("Paste").is_none(), "the menu is closed");
    // It goes on where it was.
    t.type_text("four", &mut ui);
    assert_eq!(*value.borrow(), "one four three");
    t.right_click_at(word, &mut ui);
    t.settle(&mut ui);
    assert!(!t.get("Copy").unwrap().enabled, "nothing is selected");
    t.click("Undo", &mut ui);
    assert_eq!(*value.borrow(), "one  three");
    t.right_click_at(word, &mut ui);
    t.settle(&mut ui);
    t.click("Select all", &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "one  three");
}

#[test]
fn the_menu_of_a_field_keeps_secrets_and_read_only_text() {
    field!(t, value, ui, "secret", TextField::new().password());
    let p = t.find("Field").center();
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.right_click_at(p, &mut ui);
    t.settle(&mut ui);
    assert!(!t.get("Copy").unwrap().enabled && !t.get("Cut").unwrap().enabled);
    field!(t, fixed, ui, "fixed", TextField::new().read_only(true));
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.right_click_at(p, &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Copy").unwrap().enabled && t.get("Paste").is_none() && t.get("Cut").is_none());
    assert_eq!((&**value.borrow(), &**fixed.borrow()), ("secret", "fixed"));
}

#[test]
fn the_value_may_change_from_outside() {
    field!(t, v, ui, "some long text", TextField::new());
    *v.borrow_mut() = "é".into();
    t.step(FRAME, &mut ui);
    t.type_text("x", &mut ui);
    assert_eq!(*v.borrow(), "éx");
    v.borrow_mut().clear();
    t.key(NONE, Key::Backspace, &mut ui);
    t.type_text("y", &mut ui);
    assert_eq!(*v.borrow(), "y");
}

#[test]
fn limits_filters_and_read_only() {
    field!(t, v, ui, "", TextField::new().max_length(3).filter(|c| c.is_ascii_digit()));
    t.type_text("1a2b345", &mut ui);
    assert_eq!(*v.borrow(), "123");
    field!(t, v, ui, "fixed", TextField::new().read_only(true).clearable());
    t.type_text("x", &mut ui);
    t.key(NONE, Key::Backspace, &mut ui);
    t.key(CTRL, Key::Char('v'), &mut ui);
    assert_eq!(*v.borrow(), "fixed");
    t.key(CTRL, Key::Char('a'), &mut ui);
    assert_eq!(selected(&mut t, &mut ui), "fixed");
}

#[test]
fn submitting_and_leaving_are_reported() {
    let log = std::cell::RefCell::new(Vec::new());
    let mut v = String::new();
    let mut t = Harness::new(400.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        let r = TextField::new().placeholder("Name").clearable().show(ui, &mut v);
        for (on, what) in [(r.changed, "changed"), (r.submitted, "submitted"), (r.lost_focus, "left")] {
            if on {
                log.borrow_mut().push(what);
            }
        }
    };
    t.settle(&mut ui);
    t.click("Name", &mut ui);
    t.type_text("a", &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    t.click("Clear", &mut ui);
    t.click_at(vec2(200.0, 190.0), &mut ui);
    assert_eq!(*log.borrow(), ["changed", "submitted", "changed", "left"]);
    drop(ui);
    assert_eq!(v, "");
}

#[test]
fn an_idle_field_only_wakes_up_to_blink() {
    field!(t, _v, ui, "text", TextField::new().icon(icons::USER).help("help").clearable());
    t.settle(&mut ui);
    let mut busy = 0;
    // Half a second at a time, as the window would be woken by the caret.
    for _ in 0..40 {
        t.step(0.5, &mut ui);
        busy += t.animating as usize;
    }
    assert!(busy < 40, "{busy}");
    // Without the keyboard nothing happens at all.
    t.click_at(vec2(200.0, 290.0), &mut ui);
    t.move_to(vec2(200.0, 295.0));
    t.run(3.0, &mut ui);
    assert!(!t.animating);
}

#[test]
fn state_follows_reordered_fields() {
    let items = std::cell::RefCell::new(vec![(1, "one".to_string()), (2, "two".to_string())]);
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        for (k, v) in items.borrow_mut().iter_mut() {
            TextField::new().label(format!("Item {k}")).id(Id::new(("item", *k))).show(ui, v);
        }
    };
    t.settle(&mut ui);
    t.click("Item 1", &mut ui);
    t.key(NONE, Key::Home, &mut ui);
    items.borrow_mut().reverse();
    t.step(FRAME, &mut ui);
    t.type_text("x", &mut ui);
    assert_eq!(items.borrow()[1].1, "xone");
    // Removing the focused one is fine as well.
    items.borrow_mut().pop();
    t.settle(&mut ui);
    t.type_text("y", &mut ui);
    assert_eq!(items.borrow()[0].1, "two");
}

#[test]
fn disabled_fields_take_nothing() {
    let mut v = "x".to_string();
    let mut n = 1.0;
    let (mut pin, mut city, mut tags) = (String::new(), String::new(), vec!["a".to_string()]);
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        TextField::new().label("T").enabled(false).clearable().show(ui, &mut v);
        NumberField::new().label("N").enabled(false).show(ui, &mut n);
        PinField::new(4).label("P").enabled(false).show(ui, &mut pin);
        ComboBox::new(&["a", "b"]).label("C").enabled(false).show(ui, &mut city);
        TokenField::new().label("K").enabled(false).show(ui, &mut tags);
    };
    t.settle(&mut ui);
    for l in ["T", "Clear", "N", "Increase", "P", "C", "K", "Remove a"] {
        t.click(l, &mut ui);
        t.type_text("1", &mut ui);
        t.key(NONE, Key::Up, &mut ui);
        t.key(NONE, Key::Backspace, &mut ui);
    }
    assert!(t.get("b").is_none());
    assert_eq!((v.as_str(), n, pin.as_str(), city.as_str(), tags.len()), ("x", 1.0, "", "", 1));
}

/// Runs a number field and returns what `act` made of the value.
fn number(start: f64, field: impl Fn() -> NumberField, mut act: impl FnMut(&mut Harness, &mut dyn FnMut(&mut Ui))) -> f64 {
    let mut v = start;
    let mut t = Harness::new(400.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().padding(20.0)).show(ui, |ui| field().label("N").show(ui, &mut v));
    };
    t.settle(&mut ui);
    act(&mut t, &mut ui);
    t.settle(&mut ui);
    v
}

#[test]
fn numbers() {
    let plain = || NumberField::new().range(0.0..=10.0).step(0.5);
    let typed = |text: &'static str, key: Key| {
        number(3.0, plain, move |t, ui| {
            t.click("N", ui);
            t.key(CTRL, Key::Char('a'), ui);
            t.type_text(text, ui);
            t.key(NONE, key, ui);
        })
    };
    // Rounded to as many digits as the step has.
    assert_eq!(typed("7.21", Key::Enter), 7.2);
    assert_eq!(typed("99", Key::Enter), 10.0);
    // What is left of it is much shorter than what was typed.
    assert_eq!(typed("0000000005.000", Key::Enter), 5.0);
    assert_eq!(typed("0000000005.000", Key::Tab), 5.0);
    assert_eq!(typed("abc", Key::Tab), 3.0);
    assert_eq!(typed("-", Key::Enter), 3.0);
    assert_eq!(typed("", Key::Tab), 3.0);
    assert_eq!(typed("8", Key::Escape), 3.0);
    let keys = |k: Key, n: usize| {
        number(9.5, plain, move |t, ui| {
            t.click("N", ui);
            for _ in 0..n {
                t.key(NONE, k, ui);
            }
        })
    };
    assert_eq!(keys(Key::Up, 1), 10.0);
    assert_eq!(keys(Key::Up, 4), 10.0);
    assert_eq!(keys(Key::Down, 3), 8.0);
    assert_eq!(number(1.0, plain, |t, ui| t.click("Increase", ui)), 1.5);
    assert_eq!(number(1.0, plain, |t, ui| t.click("Decrease", ui)), 0.5);
}

#[test]
fn holding_a_step_button_repeats() {
    let v = number(0.0, NumberField::new, |t, ui| {
        t.move_to(t.find("Increase").center());
        t.step(FRAME, ui);
        t.press();
        t.run(1.0, ui);
        t.release();
        t.step(FRAME, ui);
    });
    assert!((8.0..15.0).contains(&v), "{v}");
}

#[test]
fn numbers_are_scrubbed_by_their_label() {
    let field = || NumberField::new().range(0.0..=1000.0);
    // The label stands above the field.
    let drag = |t: &mut Harness, ui: &mut dyn FnMut(&mut Ui), dx: f32| {
        let r = t.find("N");
        let from = vec2(r.x + 8.0, r.y - 14.0);
        t.drag(from, from + vec2(dx, 0.0), ui);
    };
    let more = number(500.0, field, |t, ui| drag(t, ui, 60.0));
    let less = number(500.0, field, |t, ui| drag(t, ui, -60.0));
    assert!(more > 510.0 && more <= 600.0 && more.fract() == 0.0, "{more}");
    assert!(less < 490.0 && less >= 400.0, "{less}");
}

#[test]
fn strange_numbers_do_no_harm() {
    // No number at all stays one until there is something to show.
    assert!(number(f64::NAN, NumberField::new, |t, ui| t.click("N", ui)).is_nan());
    assert_eq!(number(f64::NAN, NumberField::new, |t, ui| t.click("Increase", ui)), 1.0);
    #[allow(clippy::reversed_empty_ranges)]
    let v = number(5.0, || NumberField::new().range(10.0..=0.0).step(f64::NAN).decimals(400), |t, ui| {
        t.click("N", ui);
        t.key(NONE, Key::Up, ui);
    });
    assert!(v.is_finite());
    assert!(number(1.0e300, || NumberField::new().step(0.0), |t, ui| t.click("Increase", ui)).is_finite());
}

#[test]
fn pin_is_filled_by_typing_and_pasting() {
    let mut v = String::new();
    let done = std::cell::Cell::new(0);
    let mut t = Harness::new(400.0, 200.0);
    let mut ui = |ui: &mut Ui| {
        if PinField::new(6).group(3).label("Code").show(ui, &mut v).submitted {
            done.set(done.get() + 1);
        }
    };
    t.settle(&mut ui);
    t.click("Code", &mut ui);
    t.type_text("12x3", &mut ui);
    assert_eq!(t.get("Code").and_then(|s| s.value).as_deref(), Some("123"));
    t.key(NONE, Key::Backspace, &mut ui);
    assert_eq!(done.get(), 0);
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.ui.copy_text(" 987-654 ");
    t.key(CTRL, Key::Char('v'), &mut ui);
    t.settle(&mut ui);
    assert_eq!(done.get(), 1);
    assert_eq!(t.get("Code").and_then(|s| s.value).as_deref(), Some("987654"));
    // The next digit replaces the last one instead of being lost or pushing others out.
    t.settle(&mut ui);
    assert_eq!(done.get(), 1);
    drop(ui);
    assert_eq!(v.len(), 6);
}

const CITIES: [&str; 5] = ["北京 Beijing", "上海 Shanghai", "深圳 Shenzhen", "海口 Haikou", "广州 Guangzhou"];

#[test]
fn combo_box_with_the_keyboard() {
    let v = std::cell::RefCell::new(String::new());
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        ComboBox::new(&CITIES).label("City").empty_text("nothing").show(ui, &mut v.borrow_mut());
        TextField::new().label("Next").show(ui, &mut String::new());
    };
    t.settle(&mut ui);
    let open = |t: &Harness| t.get("City").and_then(|s| s.expanded) == Some(true);
    t.click("City", &mut ui);
    assert!(open(&t) && t.get("广州 Guangzhou").is_some());
    t.type_text("海", &mut ui);
    t.settle(&mut ui);
    assert!(t.get("上海 Shanghai").is_some() && t.get("广州 Guangzhou").is_none());
    assert_eq!(*v.borrow(), "", "nothing is chosen yet");
    // The one that begins with it is first.
    t.key(NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!(*v.borrow(), "海口 Haikou");
    assert!(!open(&t));
    // Opens again at the current one.
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(*v.borrow(), "广州 Guangzhou");
    // Escape closes the list and nothing else.
    t.key(NONE, Key::Up, &mut ui);
    t.key(NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    assert!(!open(&t));
    assert_eq!(*v.borrow(), "广州 Guangzhou");
    // What is not in the list is not accepted, and gone when leaving.
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.type_text("zzz", &mut ui);
    t.settle(&mut ui);
    assert!(t.get("nothing").is_some());
    t.key(NONE, Key::Enter, &mut ui);
    t.key(NONE, Key::Tab, &mut ui);
    t.settle(&mut ui);
    assert!(!open(&t));
    assert_eq!(t.get("City").and_then(|s| s.value).as_deref(), Some("广州 Guangzhou"));
    assert_eq!(t.ui.focused(), t.id_of("Next"));
}

#[test]
fn combo_box_with_the_mouse() {
    let mut v = String::new();
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        ComboBox::new(&CITIES).label("City").show(ui, &mut v);
    };
    t.settle(&mut ui);
    let open = |t: &Harness| t.get("City").and_then(|s| s.expanded) == Some(true);
    t.click("City", &mut ui);
    // A press in the list keeps the keyboard in the field.
    t.click("深圳 Shenzhen", &mut ui);
    assert!(!open(&t));
    assert_eq!(t.ui.focused(), t.id_of("City"));
    let r = t.find("City");
    let chevron = vec2(r.right() - 16.0, r.center().y);
    t.click_at(chevron, &mut ui);
    assert!(open(&t));
    t.click_at(chevron, &mut ui);
    assert!(!open(&t));
    t.click_at(chevron, &mut ui);
    t.click_at(vec2(200.0, 480.0), &mut ui);
    assert!(!open(&t));
    t.move_to(vec2(200.0, 490.0));
    t.run(2.0, &mut ui);
    assert!(!t.animating);
    drop(ui);
    assert_eq!(v, "深圳 Shenzhen");
}

#[test]
fn combo_box_with_free_text() {
    let mut v = String::new();
    let mut sent = 0;
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        sent += ComboBox::new(&["Inter", "Internal"]).label("Font").free_text().show(ui, &mut v).submitted as usize;
    };
    t.settle(&mut ui);
    t.click("Font", &mut ui);
    // Enter keeps what was typed, although there are suggestions.
    t.type_text("Int", &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    t.settle(&mut ui);
    assert_eq!(t.get("Font").and_then(|s| s.value).as_deref(), Some("Int"));
    t.type_text("e", &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    drop(ui);
    assert_eq!((v.as_str(), sent), ("Internal", 2));
}

#[test]
fn combo_box_with_no_or_very_many_options() {
    let none: [&str; 0] = [];
    let many: Vec<String> = (0..10_000).map(|i| format!("Entry {i}")).collect();
    let mut v = String::new();
    let mut t = Harness::new(400.0, 500.0);
    let mut ui = |ui: &mut Ui| {
        ComboBox::new(&none).label("None").empty_text("empty").show(ui, &mut String::new());
        ComboBox::new(&many).label("Many").show(ui, &mut v);
    };
    t.settle(&mut ui);
    t.click("None", &mut ui);
    assert!(t.get("empty").is_some());
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    t.key(NONE, Key::Escape, &mut ui);
    t.settle(&mut ui);
    t.click("Many", &mut ui);
    // Up goes round to the end; only what is visible exists.
    t.key(NONE, Key::Up, &mut ui);
    t.settle(&mut ui);
    let rows = t.semantics().iter().filter(|s| s.label.starts_with("Entry")).count();
    assert!(rows < 20 && t.get("Entry 9999").is_some(), "{rows}");
    t.key(NONE, Key::Enter, &mut ui);
    drop(ui);
    assert_eq!(v, "Entry 9999");
}

#[test]
fn tokens_are_added_and_removed() {
    let v = std::cell::RefCell::new(vec!["a".to_string()]);
    let mut t = Harness::new(400.0, 300.0);
    let mut ui = |ui: &mut Ui| {
        TokenField::new().label("Tags").show(ui, &mut v.borrow_mut());
    };
    t.settle(&mut ui);
    t.click("Tags", &mut ui);
    t.type_text("bb,cc", &mut ui);
    assert_eq!(*v.borrow(), ["a", "bb"]);
    t.key(NONE, Key::Enter, &mut ui);
    t.type_text("bb，", &mut ui);
    assert_eq!(*v.borrow(), ["a", "bb", "cc"], "no value twice");
    t.ui.copy_text("d, e\nf、g");
    t.key(CTRL, Key::Char('v'), &mut ui);
    assert_eq!(*v.borrow(), ["a", "bb", "cc", "d", "e", "f"]);
    // The rest is still being typed. Backspace first removes that.
    t.key(NONE, Key::Backspace, &mut ui);
    t.key(NONE, Key::Backspace, &mut ui);
    t.key(NONE, Key::Backspace, &mut ui);
    assert_eq!(*v.borrow(), ["a", "bb", "cc", "d"]);
    t.settle(&mut ui);
    t.click("Remove bb", &mut ui);
    assert_eq!(*v.borrow(), ["a", "cc", "d"]);
    // Leaving the field keeps what was typed.
    t.type_text("中文", &mut ui);
    t.click_at(vec2(200.0, 290.0), &mut ui);
    assert_eq!(*v.borrow(), ["a", "cc", "d", "中文"]);
    t.move_to(vec2(200.0, 295.0));
    t.run(2.0, &mut ui);
    assert!(!t.animating);
}

#[test]
fn tokens_wrap_and_survive_changes_from_outside() {
    let v = std::cell::RefCell::new((0..30).map(|i| format!("token {i}")).collect::<Vec<_>>());
    let mut t = Harness::new(260.0, 900.0);
    let mut ui = |ui: &mut Ui| {
        Container::new(Style::column().width(240.0)).show(ui, |ui| TokenField::new().label("Tags").show(ui, &mut v.borrow_mut()));
    };
    t.settle(&mut ui);
    let tall = t.find("Tags");
    assert!(tall.h > 200.0 && tall.right() <= 241.0, "{tall:?}");
    *v.borrow_mut() = vec!["x".into(), "x".into(), "a very long token that does not fit into this narrow field at all".into()];
    t.settle(&mut ui);
    let r = t.find("Tags");
    assert!(r.h < 120.0 && r.right() <= 241.0, "{r:?}");
    v.borrow_mut().reverse();
    t.settle(&mut ui);
    v.borrow_mut().clear();
    t.settle(&mut ui);
    assert!(t.find("Tags").h < 45.0);
}

fn commands(n: usize) -> Vec<Command> {
    (0..n)
        .map(|i| Command::new(format!("id{i}"), format!("Command {i}")).group(format!("Group {}", i % 7)).shortcut("Ctrl+K").icon(icons::STAR))
        .collect()
}

/// A palette that opens with Ctrl+K, next to a field.
macro_rules! palette {
    ($t:ident, $ui:ident, $list:expr, $chosen:ident, $open:ident, $text:ident) => {
        let list = $list;
        let ($chosen, $open) = (std::cell::Cell::new(None), std::cell::Cell::new(false));
        let $text = std::cell::RefCell::new(String::new());
        let mut $t = Harness::new(700.0, 600.0);
        let mut $ui = |ui: &mut Ui| {
            TextField::new().label("Field").show(ui, &mut $text.borrow_mut());
            if ui.consume_key(CTRL, Key::Char('k')) {
                $open.set(true);
            }
            let mut on = $open.get();
            if let Some(i) = CommandPalette::new(&list).placeholder("Palette").empty_text("nothing").show(ui, &mut on) {
                $chosen.set(Some(i));
            }
            $open.set(on);
        };
        $t.settle(&mut $ui);
        $t.click("Field", &mut $ui);
        $t.key(CTRL, Key::Char('k'), &mut $ui);
        $t.settle(&mut $ui);
    };
}

#[test]
fn palette_finds_and_runs_a_command() {
    let list = vec![
        Command::new("new", "新建窗口").keywords("xinjian chuangkou"),
        Command::new("dark", "Dark mode").group("View").keywords("night"),
        Command::new("zoom", "Zoom in").group("View"),
    ];
    palette!(t, ui, list, chosen, open, text);
    assert!(open.get());
    t.type_text("chuang", &mut ui);
    t.settle(&mut ui);
    assert!(t.get("新建窗口").is_some() && t.get("Zoom in").is_none());
    t.key(CTRL, Key::Char('a'), &mut ui);
    t.type_text("i", &mut ui);
    t.key(NONE, Key::Backspace, &mut ui);
    t.type_text("dkm", &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!((chosen.get(), open.get()), (Some(1), false));
    t.settle(&mut ui);
    assert!(t.get("Palette").is_none());
    // The keyboard goes back to where it was.
    t.type_text("ok", &mut ui);
    assert_eq!(*text.borrow(), "ok");
    // Opened again it starts afresh.
    t.key(CTRL, Key::Char('k'), &mut ui);
    t.settle(&mut ui);
    assert!(t.get("Zoom in").is_some());
}

#[test]
fn palette_keyboard_goes_round() {
    palette!(t, ui, commands(3), chosen, _open, _text);
    t.key(NONE, Key::Up, &mut ui);
    assert_eq!(t.get("Command 2").and_then(|s| s.toggled), Some(true));
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(chosen.get(), Some(1));
}

#[test]
fn palette_closes_without_choosing() {
    palette!(t, ui, commands(5), chosen, open, _text);
    t.key(NONE, Key::Escape, &mut ui);
    assert!(!open.get());
    t.key(CTRL, Key::Char('k'), &mut ui);
    t.settle(&mut ui);
    // On the sheet itself nothing happens.
    t.click("Group 1", &mut ui);
    assert!(open.get());
    t.click_at(vec2(10.0, 590.0), &mut ui);
    assert_eq!((open.get(), chosen.get()), (false, None));
    t.key(CTRL, Key::Char('k'), &mut ui);
    t.settle(&mut ui);
    t.click("Command 3", &mut ui);
    assert_eq!((open.get(), chosen.get()), (false, Some(3)));
}

#[test]
fn palette_ignores_enter_while_composing() {
    palette!(t, ui, vec![Command::new("a", "窗口"), Command::new("b", "关于")], chosen, open, _text);
    preedit(&mut t, "guan", Some((4, 4)), &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    t.key(NONE, Key::Escape, &mut ui);
    assert!(open.get());
    commit(&mut t, "关", &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(chosen.get(), Some(1));
}

#[test]
fn palette_with_no_or_very_many_commands() {
    palette!(t, ui, Vec::new(), chosen, _open, _text);
    assert!(t.get("nothing").is_some());
    t.key(NONE, Key::Down, &mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(chosen.get(), None);

    palette!(t, ui, commands(10_000), chosen, _open, _text);
    let rows = t.semantics().iter().filter(|s| s.role == Role::MenuItem).count();
    assert!((5..30).contains(&rows), "{rows}");
    t.key(NONE, Key::Up, &mut ui);
    t.settle(&mut ui);
    // Groups are kept together, so the last one is from the seventh group.
    assert_eq!(t.get("Command 9995").and_then(|s| s.toggled), Some(true));
    t.type_text("4321", &mut ui);
    t.settle(&mut ui);
    t.key(NONE, Key::Enter, &mut ui);
    assert_eq!(chosen.get(), Some(4321));
}

#[test]
fn palette_at_rest_does_not_repaint() {
    palette!(t, ui, commands(20), _chosen, _open, _text);
    t.run(3.0, &mut ui);
    let mut busy = 0;
    for _ in 0..20 {
        t.step(0.5, &mut ui);
        busy += t.animating as usize;
    }
    assert!(busy < 20, "{busy}");
}

#[test]
fn everything_fits_into_240_pixels() {
    let mut s = "some text that is longer than the field".to_string();
    let (mut n, mut pin, mut tags) = (1234567.0, "12".to_string(), vec!["one".to_string(), "two".to_string()]);
    let mut city = CITIES[0].to_string();
    let mut t = Harness::new(240.0, 900.0);
    let mut ui = |ui: &mut Ui| {
        TextField::new().label("T").icon(icons::USER).prefix("https://").suffix("px").clearable().counter().max_length(99).show(ui, &mut s);
        NumberField::new().label("N").prefix("€").suffix("px").show(ui, &mut n);
        PinField::new(8).label("P").group(4).show(ui, &mut pin);
        TextArea::new().label("A").counter().help("a rather long help text that has to wrap somewhere").show(ui, &mut String::new());
        ComboBox::new(&CITIES).label("C").icon(icons::MAP_PIN).show(ui, &mut city);
        TokenField::new().label("K").show(ui, &mut tags);
    };
    t.settle(&mut ui);
    for l in ["T", "N", "P", "A", "C", "K", "Clear", "Increase"] {
        let r = t.find(l);
        assert!(r.x >= 0.0 && r.right() <= 240.5, "{l} {r:?}");
    }
}

#[test]
fn random_input_is_survived() {
    let mut seed = 0x2545_f491_u64;
    let mut random = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let texts = ["a", " ", "中", "文字", "👩‍👩‍👧", "e\u{301}", "\n", "1", ",", "🇨🇳", "x\r\ny", "שלום", "."];
    let keys = [
        Key::Left, Key::Right, Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown, Key::Backspace, Key::Delete, Key::Enter,
        Key::Tab, Key::Escape, Key::Char('a'), Key::Char('c'), Key::Char('x'), Key::Char('v'), Key::Char('z'), Key::Char('y'),
    ];
    let mods = [NONE, NONE, NONE, SHIFT, CTRL, CTRL_SHIFT];
    #[derive(Default)]
    struct All {
        line: String,
        secret: String,
        area: String,
        number: f64,
        pin: String,
        city: String,
        font: String,
        tags: Vec<String>,
    }
    let v = std::cell::RefCell::new(All::default());
    let mut t = Harness::new(420.0, 700.0);
    let mut ui = |ui: &mut Ui| {
        let v = &mut *v.borrow_mut();
        TextField::new().label("line").clearable().max_length(30).show(ui, &mut v.line);
        TextField::new().label("secret").floating().password().show(ui, &mut v.secret);
        TextArea::new().label("area").rows(1, 4).show(ui, &mut v.area);
        NumberField::new().label("number").range(-5.0..=500.0).step(0.25).show(ui, &mut v.number);
        PinField::new(5).label("pin").show(ui, &mut v.pin);
        ComboBox::new(&CITIES).label("city").show(ui, &mut v.city);
        ComboBox::new(&CITIES).label("font").free_text().show(ui, &mut v.font);
        TokenField::new().label("tags").max_tokens(12).show(ui, &mut v.tags);
    };
    t.settle(&mut ui);
    for i in 0..6000 {
        match random(20) {
            0..=6 => t.event(Event::Text(texts[random(texts.len())].into())),
            7..=13 => {
                t.event(Event::Modifiers(mods[random(mods.len())]));
                t.event(Event::Key { key: keys[random(keys.len())], pressed: true, repeat: random(3) == 0 });
            }
            14 => {
                let s = texts[random(texts.len())];
                let at = random(s.len() + 2);
                t.event(Event::ImePreedit { text: s.into(), cursor: (random(3) > 0).then_some((at, random(9))) });
            }
            15 => {
                t.event(Event::ImePreedit { text: String::new(), cursor: None });
                t.event(Event::ImeCommit(texts[random(texts.len())].into()));
            }
            16 | 17 => {
                t.move_to(vec2(random(420) as f32, random(700) as f32));
                if random(2) == 0 { t.press() } else { t.release() }
            }
            18 => {
                let v = &mut *v.borrow_mut();
                match random(4) {
                    0 => v.line = texts[random(texts.len())].repeat(random(20)),
                    1 => v.area = texts[random(texts.len())].repeat(random(200)),
                    2 => v.number = random(900) as f64 - 100.0,
                    _ => v.tags.truncate(random(4)),
                }
            }
            _ => t.event(Event::WindowFocus(random(4) > 0)),
        }
        if random(3) > 0 {
            t.step(FRAME, &mut ui);
        }
        let v = v.borrow();
        assert!(v.number.is_finite() && v.tags.len() <= 12 && v.pin.len() <= 5, "step {i}");
        assert!(v.city.is_empty() || CITIES.contains(&v.city.as_str()), "step {i}: {}", v.city);
    }
}

#[test]
fn absolute_children_stay_inside_their_parent() {
    let mut t = Harness::new(400.0, 300.0);
    let (parent, child) = (Id::new("parent"), Id::new("child"));
    let mut ui = |ui: &mut Ui| {
        ui.add(Node::new(parent, Style::column().size(200.0, 100.0).margin(30.0)), |ui| {
            ui.leaf(Node::new(child, Style::row().absolute(Some(5.0), Some(6.0), Some(7.0), Some(8.0))));
        });
    };
    t.settle(&mut ui);
    let (p, c) = (t.ui.rect_of(parent).expect("shown"), t.ui.rect_of(child).expect("shown"));
    assert_eq!((c.x - p.x, c.y - p.y, c.w, c.h), (5.0, 6.0, 188.0, 86.0));
}

/// The place where the selection began is gone when the text changes under a held button.
#[test]
fn editing_while_the_button_is_held_after_selecting() {
    let undo: &[(Modifiers, Key)] = &[(CTRL, Key::Char('z'))];
    let erase: &[(Modifiers, Key)] = &[(NONE, Key::Backspace)];
    let both: &[(Modifiers, Key)] = &[(NONE, Key::Backspace), (CTRL, Key::Char('z')), (CTRL, Key::Char('y'))];
    for (typed, clicks, keys) in [("", 2, erase), ("", 2, both), (" world \u{1F600}\u{1F600}", 2, undo), ("", 3, erase), ("x", 1, undo)] {
        field!(t, value, ui, "wonderful", TextField::new());
        t.type_text(typed, &mut ui);
        t.run(1.0, &mut ui);
        let r = t.find("Field");
        let end = vec2(r.right() - 8.0, r.center().y);
        for i in 0..clicks {
            t.move_to(if clicks == 1 { end } else { vec2(r.x + 40.0, r.center().y) });
            t.press();
            t.step(FRAME, &mut ui);
            if i + 1 < clicks {
                t.release();
                t.step(FRAME, &mut ui);
            }
        }
        for (m, k) in keys {
            t.key(*m, *k, &mut ui);
        }
        for x in [r.x + 60.0, r.right() + 30.0, r.x - 5.0, end.x] {
            t.move_to(vec2(x, end.y));
            t.run(0.1, &mut ui);
        }
        t.release();
        t.settle(&mut ui);
        t.type_text("ok", &mut ui);
        assert!(value.borrow().ends_with("ok"), "{:?}", value.borrow());
}
}

#[test]
fn a_short_word_does_not_break_in_the_box_made_for_it() {
    let mut t = Harness::new(200.0, 100.0);
    t.background(Background::color(Color::BLACK));
    t.ui.set_scheme(Scheme::Dark);
    let at = std::cell::Cell::new(0.0);
    let mut ui = |ui: &mut Ui| {
        column().padding((at.get(), 10.0)).align(Align::Start).show(ui, |ui| Label::new("18°").weight(600).show(ui));
    };
    // Wherever the box starts, below its line there is nothing to see.
    for i in 0..20 {
        at.set(10.0 + i as f32 * 0.05);
        t.run(0.05, &mut ui);
        let (r, shot) = (t.find("18°"), t.snapshot());
        let below = &shot.pixels()[r.bottom() as usize * shot.width() as usize * 4..];
        assert!(below.chunks(4).all(|p| p[0] < 40), "a second line at {}", at.get());
    }
}

/// In a capsule that is its frame, a bare field adds nothing but its text and the caret.
#[test]
fn bare_fields_draw_no_frame() {
    let shot = |field: bool, bare: bool, focus: bool| {
        let mut t = Harness::new(300.0, 120.0);
        t.background(Background::color(Color::hex(0x806090)));
        let mut text = String::new();
        let id = Id::new("field");
        let mut build = |ui: &mut Ui| {
            if !field {
                return;
            }
            if focus && !ui.has_focus(id) {
                ui.focus(id);
            }
            let f = TextArea::new().id(id).rows(1, 4);
            let f = if bare { f.bare() } else { f };
            f.styled(|s| s.absolute(Some(40.0), Some(40.0), None, None).width(200.0)).show(ui, &mut text);
        };
        // Before the caret blinks for the first time.
        t.run(0.4, &mut build);
        t.snapshot()
    };
    let changed = |a: &Image, b: &Image| a.pixels().chunks(4).zip(b.pixels().chunks(4)).filter(|(a, b)| a != b).count();
    let (quiet, used) = (shot(true, true, false), shot(true, true, true));
    assert_eq!(changed(&shot(false, true, false), &quiet), 0, "a bare field without text shows nothing");
    // The caret is two pixels wide and one line high.
    let caret = changed(&quiet, &used);
    assert!((10..150).contains(&caret), "{caret} pixels changed");
    assert!(changed(&shot(true, false, false), &shot(true, false, true)) > 1000, "a normal field shows its focus");
}
