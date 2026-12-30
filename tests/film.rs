//! Wallpapers that move: animated pictures, videos, pictures and shaders of the app.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

const RED: [u8; 3] = [255, 0, 0];
const LIME: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

fn media(name: &str) -> Background {
    Background::file(format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR")))
}
fn show(b: Background) -> Harness {
    let mut t = Harness::new(160.0, 90.0);
    t.background(b);
    assert_eq!(t.ui.background_error(), None);
    t.step(0.0, &mut |_| {});
    t
}
fn at(t: &mut Harness, x: u32, y: u32) -> [u8; 3] {
    let i = t.snapshot();
    let p = ((y * i.width() + x) * 4) as usize;
    [i.pixels()[p], i.pixels()[p + 1], i.pixels()[p + 2]]
}
/// Graphics cards do not all round in the same way.
#[track_caller]
fn same(got: [u8; 3], want: [u8; 3]) {
    assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1), "{got:?} instead of {want:?}");
}
#[track_caller]
fn check(t: &mut Harness, want: [u8; 3], when: &str) {
    let got = at(t, 80, 45);
    // Videos do not keep colours exactly.
    assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 6), "{when}: {got:?} instead of {want:?}");
}
/// Let time pass in small steps, as in a window.
fn pass(t: &mut Harness, secs: f32) {
    let n = (secs / 0.02).round() as usize;
    (0..n).for_each(|_| t.step(0.02, &mut |_| {}));
}
fn plain(w: u32, h: u32, c: [u8; 3]) -> Image {
    Image::from_rgba(w, h, [c[0], c[1], c[2], 255].repeat((w * h) as usize)).unwrap()
}

/// Red, green and blue for half a second each.
fn moving() -> Vec<(&'static str, Background)> {
    let mut all: Vec<_> = ["three.gif", "three.webp", "three.png"].map(|n| (n, media(n))).into();
    if cfg!(windows) {
        all.push(("three.mp4", media("three.mp4")));
        all.push(("bytes", Background::bytes(include_bytes!("media/three.mp4").as_slice())));
    }
    all.push(("frames", Background::frames([RED, LIME, BLUE].map(|c| plain(16, 9, c)), 2.0)));
    all
}

#[test]
fn everything_that_moves_shows_its_pictures_in_time() {
    for (name, b) in moving() {
        let t = &mut show(b);
        check(t, RED, name);
        pass(t, 0.4);
        check(t, RED, name);
        pass(t, 0.2);
        check(t, LIME, name);
        pass(t, 0.5);
        check(t, BLUE, name);
        // And again.
        pass(t, 0.5);
        check(t, RED, name);
        let p = t.ui.background_playback().unwrap();
        assert!((p.position - 0.1).abs() < 0.05 && p.playing && !p.ended, "{name}: {p:?}");
        assert!(p.length.is_some_and(|l| (l - 1.5).abs() < 0.03), "{name}: {p:?}");
        pass(t, 1.5 * 4.0);
        check(t, RED, name);
        pass(t, 0.5);
        check(t, LIME, name);
    }
}

#[test]
fn it_runs_as_often_as_told_and_then_the_window_can_rest() {
    for (name, b) in moving() {
        let t = &mut show(b.repeat(Repeat::Times(2)));
        pass(t, 2.0);
        check(t, LIME, name);
        pass(t, 2.0);
        check(t, BLUE, name);
        let p = t.ui.background_playback().unwrap();
        assert!(p.ended && !p.playing, "{name}: {p:?}");
        // More rounds than it had: it goes on.
        let more = t.ui.background().clone().repeat(Repeat::Forever);
        t.ui.set_background(more);
        pass(t, 0.3);
        check(t, RED, name);
    }
}

#[test]
fn a_part_of_it() {
    for (name, b) in moving() {
        let t = &mut show(b.clone().part(0.5, 1.0));
        check(t, LIME, name);
        for _ in 0..12 {
            pass(t, 0.12);
            check(t, LIME, name);
        }
        // Changed while it runs.
        t.ui.set_background(b.clone().part(1.0, f32::INFINITY));
        pass(t, 0.1);
        for _ in 0..8 {
            pass(t, 0.12);
            check(t, BLUE, name);
        }
        // After the end there is nothing, so that all of it is shown.
        let t = &mut show(b.part(60.0, 70.0));
        check(t, RED, name);
        pass(t, 0.6);
        check(t, LIME, name);
        pass(t, 1.0);
        check(t, RED, name);
    }
}

#[test]
fn seeking_works_while_it_runs_and_while_it_stands() {
    for (name, b) in moving() {
        let t = &mut show(b.clone());
        t.ui.seek_background(1.2);
        t.step(0.02, &mut |_| {});
        check(t, BLUE, name);
        pass(t, 0.4);
        check(t, RED, name);

        t.ui.set_background(b.clone().playing(false));
        pass(t, 1.0);
        check(t, RED, name);
        assert!(!t.ui.background_playback().unwrap().playing);
        t.ui.seek_background(0.7);
        t.step(0.02, &mut |_| {});
        check(t, LIME, name);
        assert!((t.ui.background_playback().unwrap().position - 0.7).abs() < 0.21, "{name}");
        pass(t, 1.0);
        check(t, LIME, name);
        // On from there.
        t.ui.set_background(b);
        pass(t, 0.6);
        check(t, BLUE, name);
        // Far away and nonsense.
        for to in [1e9, -4.0, f32::NAN] {
            t.ui.seek_background(to);
            pass(t, 0.04);
            t.snapshot();
        }
    }
}

#[test]
fn speed_and_the_limit_of_pictures() {
    for (name, b) in moving() {
        let t = &mut show(b.clone().speed(2.0));
        pass(t, 0.3);
        check(t, LIME, name);
        pass(t, 0.24);
        check(t, BLUE, name);
        let t = &mut show(b.speed(0.5));
        pass(t, 0.8);
        check(t, RED, name);
        pass(t, 0.4);
        check(t, LIME, name);
    }
}

/// Counts how many pictures were asked for. Each stays for so many seconds.
struct Counter(Arc<AtomicUsize>, u8, f32);
impl FrameSource for Counter {
    fn size(&self) -> (u32, u32) {
        (4, 4)
    }
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
        self.0.fetch_add(1, Ordering::Relaxed);
        self.1 = self.1.wrapping_add(1);
        pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[self.1, 0, 0, 255]));
        Some(self.2)
    }
}
fn counter(made: &Arc<AtomicUsize>, secs: f32) -> Background {
    let made = made.clone();
    Background::frames_from(move || Counter(made.clone(), 0, secs))
}

/// How many different pictures are shown in two seconds at 100 frames per second.
fn different(b: Background) -> usize {
    let t = &mut show(b);
    let mut last = [0; 3];
    let mut n = 0;
    for _ in 0..200 {
        t.step(0.01, &mut |_| {});
        let c = at(t, 80, 45);
        n += (c != last) as usize;
        last = c;
    }
    n
}

#[test]
fn no_more_pictures_than_allowed() {
    let b = counter(&Arc::default(), 1.0 / 30.0);
    for (limit, want) in [(0.0, 60), (60.0, 60), (30.0, 60), (20.0, 40), (12.0, 24), (5.0, 10)] {
        let n = different(b.clone().max_fps(limit));
        assert!(n.abs_diff(want) <= 2, "{limit}: {n} instead of {want}");
    }
    // Twice as fast there are more, but not more than allowed.
    assert!(different(b.clone().speed(2.0).max_fps(20.0)).abs_diff(40) <= 2);
    assert!(different(b.speed(0.5)).abs_diff(30) <= 2);
}

#[test]
fn the_thread_works_only_a_little_ahead_and_ends() {
    let made = Arc::new(AtomicUsize::new(0));
    let mut t = show(counter(&made, 1.0 / 30.0).playing(false));
    std::thread::sleep(Duration::from_millis(150));
    let n = made.load(Ordering::Relaxed);
    assert!(n <= 6, "{n} pictures for a film that stands still");
    assert!(Arc::strong_count(&made) > 1);
    t.background(Background::color(Color::BLACK));
    pass(&mut t, 1.0);
    let start = Instant::now();
    while Arc::strong_count(&made) > 1 {
        assert!(start.elapsed() < Duration::from_secs(5), "the thread is still there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn reduced_motion_shows_a_still_picture() {
    for (name, b) in moving() {
        let t = &mut show(b);
        t.ui.set_reduced_motion(true);
        pass(t, 0.8);
        check(t, RED, name);
        t.ui.set_reduced_motion(false);
        pass(t, 0.7);
        check(t, LIME, name);
    }
}

#[test]
fn one_picture_is_no_film() {
    let mut t = show(media("one.gif"));
    assert_eq!(t.ui.background_playback(), None);
    t.settle(&mut |_| {});
    for b in [Background::color(Color::BLACK), Background::scene(Scene::Aurora), Background::image(plain(2, 2, RED))] {
        t.background(b);
        assert_eq!(t.ui.background_playback(), None);
        t.ui.seek_background(1.0);
    }
}

#[test]
fn broken_files_and_sources_say_what_is_wrong() {
    let dir = std::env::temp_dir().join(format!("synex-film-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mp4: &[u8] = include_bytes!("media/three.mp4");
    let gif: &[u8] = include_bytes!("media/three.gif");
    let mut bad = vec![("missing.mp4", None), ("missing.gif", None)];
    let half = mp4[..mp4.len() / 3].to_vec();
    let mut noise = b"\0\0\0\x20ftypisom".to_vec();
    noise.extend((0..5000u32).map(|i| (i * 7919 >> 3) as u8));
    bad.extend([("empty.mp4", Some(vec![])), ("half.mp4", Some(half)), ("noise.mp4", Some(noise)), ("text.mp4", Some(b"hello".to_vec()))]);
    bad.push(("head.gif", Some(gif[..20].to_vec())));
    for (name, data) in bad {
        let p = dir.join(name);
        if let Some(d) = data {
            std::fs::write(&p, d).unwrap();
        }
        let mut t = Harness::new(100.0, 60.0);
        t.background(Background::file(&p));
        assert!(t.ui.background_error().is_some(), "{name}");
        t.run(0.1, &mut |_| {});
        t.snapshot();
    }
    // What is still good of a damaged animation is shown.
    let p = dir.join("cut.gif");
    std::fs::write(&p, &gif[..gif.len() - 12]).unwrap();
    let mut t = Harness::new(100.0, 60.0);
    t.background(Background::file(&p));
    pass(&mut t, 3.0);
    t.snapshot();
    std::fs::remove_dir_all(&dir).unwrap();

    struct Bad(u32, bool);
    impl FrameSource for Bad {
        fn size(&self) -> (u32, u32) {
            (self.0, self.0)
        }
        fn next(&mut self, _: &mut [u8]) -> Option<f32> {
            assert!(!self.1, "on purpose");
            None
        }
    }
    let sources = [Background::frames(Vec::new(), 10.0), Background::frames_from(|| Bad(0, false)), Background::frames_from(|| Bad(8, false)), Background::frames_from(|| Bad(8, true))];
    for b in sources {
        let mut t = Harness::new(100.0, 60.0);
        t.background(b);
        assert!(t.ui.background_error().is_some());
        t.run(0.1, &mut |_| {});
        t.snapshot();
    }
}

#[test]
fn a_new_look_does_not_start_it_again() {
    for (name, b) in moving() {
        let t = &mut show(b.clone());
        pass(t, 0.6);
        t.ui.set_background(b.dim(0.5));
        t.step(0.0, &mut |_| {});
        check(t, [0, 128, 0], name);
    }
}

#[test]
fn colours_can_be_changed() {
    let grey = plain(4, 4, [100, 150, 200]);
    let look = |b: Background| at(&mut show(b), 80, 45);
    let b = Background::image(grey);
    same(look(b.clone()), [100, 150, 200]);
    same(look(b.clone().brightness(0.2)), [151, 201, 251]);
    same(look(b.clone().brightness(-1.0)), [0, 0, 0]);
    same(look(b.clone().contrast(0.0)), [128; 3]);
    same(look(b.clone().hue(360.0)), [100, 150, 200]);
    same(look(b.clone().hue(120.0)), [200, 100, 150]);
    same(look(b.clone().tint(Color::rgb(1.0, 0.0, 0.0).with_alpha(0.5))), [178, 75, 100]);
}

#[test]
fn mirrored_and_with_something_behind() {
    // Red, green / blue, transparent.
    let px = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [0, 0, 0, 0]];
    let four = |k: u32| {
        let px = (0..2 * k).flat_map(|y| (0..2 * k).map(move |x| (y / k * 2 + x / k) as usize)).flat_map(|i| px[i]);
        Image::from_rgba(2 * k, 2 * k, px.collect()).unwrap()
    };
    let b = Background::image(four(32)).fit(Fit::Stretch);
    let corners = |b: Background, want: [[u8; 3]; 4]| {
        let t = &mut show(b);
        for ((x, y), want) in [(20, 15), (140, 15), (20, 75), (140, 75)].into_iter().zip(want) {
            same(at(t, x, y), want);
        }
    };
    let white = [255; 3];
    let w = b.clone().behind(Color::WHITE);
    corners(w.clone(), [RED, LIME, BLUE, white]);
    corners(w.clone().flip(true, false), [LIME, RED, white, BLUE]);
    corners(w.clone().flip(false, true), [BLUE, white, RED, LIME]);
    corners(w.flip(true, true), [white, BLUE, LIME, RED]);
    // Bars: a square in a wide window.
    let t = &mut show(b.fit(Fit::Contain).behind(Color::hex(0x123456)));
    same(at(t, 4, 45), [0x12, 0x34, 0x56]);
    same(at(t, 60, 20), RED);
}

#[test]
fn a_shader_of_the_app() {
    let code = "fn wallpaper(uv: vec2f, time: f32) -> vec3f {
        if (uv.x > 0.5) { return color(1); }
        return vec3f(uv.y, fract(time), aspect() * 0.25);
    }";
    let colors = [Color::BLACK, Color::hex(0x336699), Color::WHITE, Color::WHITE];
    let b = Background::shader(code, colors);
    let t = &mut show(b.clone());
    same(at(t, 120, 45), [0x33, 0x66, 0x99]);
    let first = at(t, 20, 45);
    assert!(first[0].abs_diff(128) <= 2 && first[2].abs_diff(113) <= 2, "{first:?}");
    pass(t, 0.5);
    let later = at(t, 20, 45);
    assert!(later[1].wrapping_sub(first[1]).abs_diff(128) <= 3, "{first:?} {later:?}");
    // It stands still, and the window can rest.
    t.ui.set_background(b.speed(0.0));
    t.settle(&mut |_| {});
    let c = at(t, 20, 45);
    pass(t, 0.5);
    assert_eq!(at(t, 20, 45), c);
    // All the helpers.
    let all = "fn wallpaper(uv: vec2f, time: f32) -> vec3f {
        return vec3f(noise(uv * 9.0), fbm(rotate(uv, time)), hash(uv)) + vec3f(pointer(), 0.0) * 0.1;
    }";
    show(Background::shader(all, colors)).snapshot();
}

#[test]
fn mistakes_in_a_shader_are_reported_with_their_line() {
    let t = &mut show(Background::shader("fn wallpaper(uv: vec2f, time: f32) -> vec3f {\n    return uv;\n}", [Color::hex(0x204060); 4]));
    t.snapshot();
    let e = t.ui.background_error().unwrap_or_default().to_string();
    assert!(e.contains("line 1") || e.contains("line 2"), "{e}");
    // The first colour instead.
    t.step(0.02, &mut |_| {});
    same(at(t, 80, 45), [0x20, 0x40, 0x60]);
    // Setting the same again does not try it again, another one does.
    let same = t.ui.background().clone();
    t.ui.set_background(same);
    t.step(0.02, &mut |_| {});
    assert!(t.ui.background_error().is_some());
    t.background(Background::color(Color::BLACK));
    assert_eq!(t.ui.background_error(), None);
    let more = |what: &str| format!("{what};\nfn wallpaper(uv: vec2f, time: f32) -> vec3f {{ return vec3f(x[0]); }}");
    for code in [
        String::new(),
        "no wgsl at all".into(),
        "fn wallpaper() {}".into(),
        // There is nothing but the time, the colours and the pointer.
        more("@group(9) @binding(9) var<uniform> x: vec4f"),
        more("@group(1) @binding(0) var<uniform> x: vec4f"),
        more("@group(0) @binding(1) var<uniform> x: vec4f"),
        more("@group(0) @binding(1) var<storage, read> x: array<f32>"),
        "@group(0) @binding(1) var x: texture_2d<f32>;\nfn wallpaper(uv: vec2f, time: f32) -> vec3f { return textureLoad(x, vec2i(0), 0).rgb; }".into(),
    ] {
        t.background(Background::shader(code.as_str(), [Color::BLACK; 4]));
        t.step(0.02, &mut |_| {});
        t.snapshot();
        assert!(t.ui.background_error().is_some(), "{code}");
    }
}

/// The position now, in seconds.
fn position(t: &mut Harness) -> f32 {
    t.step(0.0, &mut |_| {});
    t.ui.background_playback().unwrap().position
}

/// In a window that only draws when it has to, a film is as fast as in one that always draws.
#[test]
fn nothing_is_lost_while_the_window_rests() {
    for (limit, frames) in [(0.0, 600), (60.0, 600), (25.0, 250), (10.0, 100), (5.0, 50), (0.5, 5)] {
        for speed in [1.0, 0.25] {
            let t = &mut show(counter(&Arc::default(), 1.0 / 60.0).max_fps(limit).speed(speed));
            let n = t.idle(10.0, &mut |_| {});
            let want = if limit == 0.0 { 600.0 * speed } else { (frames as f32).min(600.0 * speed) };
            // Never more than allowed. Of those that stay for long, the theme needs one more each.
            let more = if limit == 0.5 { want } else { 0.0 } + 3.0;
            assert!((want * 0.95 - 2.0..want + more).contains(&(n as f32)), "{limit} at speed {speed}: {n} frames instead of {want}");
            let p = position(t);
            assert!((p - 10.0 * speed).abs() < 0.02 + if limit == 0.0 { 0.0 } else { speed / limit }, "{limit} at speed {speed}: {p} seconds");
        }
    }
    for (name, b) in moving() {
        let t = &mut show(b);
        // Otherwise its colours glide after those of the pictures.
        t.ui.set_scheme(Scheme::Dark);
        let n = t.idle(7.7, &mut |_| {});
        check(t, RED, name);
        let p = position(t);
        assert!((p - 0.2).abs() < 0.05, "{name}: {p}");
        // The videos have eight pictures in a second, the others two.
        assert!(n <= if name.ends_with("mp4") || name == "bytes" { 75 } else { 20 }, "{name}: {n} frames");
        t.idle(0.5, &mut |_| {});
        check(t, LIME, name);
    }
}

#[test]
fn the_app_sees_the_end_and_then_the_window_rests() {
    for (name, b) in moving() {
        let t = &mut show(b.repeat(Repeat::Times(2)));
        let mut seen = Vec::new();
        let mut ui = |ui: &mut Ui| {
            let p = ui.background_playback().unwrap();
            if seen.last() != Some(&(p.playing, p.ended)) {
                seen.push((p.playing, p.ended));
            }
        };
        t.idle(3.5, &mut ui);
        assert_eq!(t.idle(60.0, &mut ui), 0, "{name}");
        assert_eq!(seen.last(), Some(&(false, true)), "{name}: {seen:?}");
        assert_eq!(seen.iter().filter(|s| s.1).count(), 1, "{name}: {seen:?}");
        check(t, BLUE, name);
        let p = position(t);
        assert!((p - 1.5).abs() < 0.03, "{name}: {p}");
        // Another place: it runs to the end once more, so that it ends again.
        t.ui.seek_background(0.7);
        t.step(0.0, &mut |_| {});
        t.idle(0.1, &mut |_| {});
        check(t, LIME, name);
        assert!(!t.ui.background_playback().unwrap().ended, "{name}");
        t.idle(5.0, &mut |_| {});
        assert!(t.ui.background_playback().unwrap().ended, "{name}");
        check(t, BLUE, name);
    }
}

#[test]
fn a_part_that_does_not_begin_with_a_picture() {
    for (name, b) in moving() {
        let t = &mut show(b.part(0.7, 1.2));
        let p = position(t);
        assert!((p - 0.7).abs() < 0.04, "{name}: {p}");
        let mut n = 0;
        // Each round is half a second long, and not longer.
        for (i, at) in (0..40).map(|i| (i, i as f32 * 0.1 + 0.05)) {
            n += t.idle(if i == 0 { 0.05 } else { 0.1 }, &mut |_| {});
            let place = 0.7 + at % 0.5;
            let p = position(t);
            assert!((p - place).abs() < 0.04, "{name} after {at}: {p} instead of {place}");
            check(t, if place < 1.0 { LIME } else { BLUE }, name);
        }
        assert!(n <= 125, "{name}: {n} frames");
    }
}

#[test]
fn a_part_after_the_end_does_not_harm_the_length() {
    for (name, b) in moving() {
        let t = &mut show(b.clone().part(60.0, 70.0));
        t.idle(2.0, &mut |_| {});
        let length = t.ui.background_playback().unwrap().length.unwrap();
        assert!((length - 1.5).abs() < 0.03, "{name}: {length}");
        t.ui.set_background(b.part(0.5, 1.0));
        for _ in 0..12 {
            t.idle(0.12, &mut |_| {});
            check(t, LIME, name);
        }
    }
}

#[test]
fn the_theme_belongs_to_the_picture_on_show() {
    let slides = Background::frames([plain(8, 8, [250; 3]), plain(8, 8, [5; 3])], 0.2);
    let t = &mut show(slides.clone());
    t.ui.set_scheme(Scheme::Auto);
    let mut text = 0.0;
    for i in 0..6 {
        t.idle(if i == 0 { 1.0 } else { 5.0 }, &mut |ui| text = ui.theme().text.luminance());
        assert!((text < 0.3) == (i % 2 == 0), "picture {i}: {text}");
    }
    // Another place, while it stands still as well.
    t.ui.set_background(slides.playing(false));
    for (to, light) in [(1.0, true), (7.0, false), (2.0, true)] {
        t.ui.seek_background(to);
        t.step(0.0, &mut |_| {});
        t.idle(1.0, &mut |ui| text = ui.theme().text.luminance());
        assert!((text < 0.3) == light, "at {to}: {text}");
    }
}

/// Pictures for a while, and then trouble.
struct Fails(usize, bool);
impl FrameSource for Fails {
    fn size(&self) -> (u32, u32) {
        (4, 4)
    }
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
        self.0 += 1;
        assert!(self.0 <= 3 || !self.1, "on purpose");
        let c = *[RED, LIME, BLUE].get(self.0 - 1)?;
        pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[c[0], c[1], c[2], 255]));
        Some(0.1)
    }
}

#[test]
fn what_fails_later_says_so_and_leaves_the_last_picture() {
    for panics in [true, false] {
        let t = &mut show(Background::frames_from(move || Fails(0, panics)));
        let start = Instant::now();
        let mut seen = None;
        let mut ui = |ui: &mut Ui| seen = ui.background_error().map(str::to_string);
        t.idle(0.15, &mut ui);
        t.idle(1.0, &mut ui);
        assert!(seen.is_some(), "it panics: {panics}");
        assert_eq!(t.idle(60.0, &mut |_| {}), 0);
        check(t, BLUE, "after the last");
        assert!(!t.ui.background_playback().unwrap().playing);
        // Nothing waits for pictures that never come.
        t.ui.seek_background(0.0);
        pass(t, 0.2);
        check(t, BLUE, "after the last");
        assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
        // Another wallpaper has nothing to do with it.
        t.background(Background::color(Color::BLACK));
        assert_eq!(t.ui.background_error(), None);
    }
}

#[test]
fn a_file_that_goes_away_and_comes_back() {
    let p = std::env::temp_dir().join(format!("synex-film-gone-{}.gif", std::process::id()));
    std::fs::copy(format!("{}/tests/media/three.gif", env!("CARGO_MANIFEST_DIR")), &p).unwrap();
    let t = &mut show(Background::file(&p));
    t.idle(0.7, &mut |_| {});
    std::fs::remove_file(&p).unwrap();
    // It is opened again for every round.
    t.idle(2.0, &mut |_| {});
    assert!(t.ui.background_error().is_some());
    check(t, BLUE, "the last");
    std::fs::copy(format!("{}/tests/media/three.gif", env!("CARGO_MANIFEST_DIR")), &p).unwrap();
    t.ui.seek_background(0.6);
    assert_eq!(t.ui.background_error(), None);
    t.step(0.0, &mut |_| {});
    t.idle(0.1, &mut |_| {});
    check(t, LIME, "it works again");
    t.idle(2.0, &mut |_| {});
    assert_eq!(t.ui.background_error(), None);
    // Another part is worth another try as well, but not another look.
    std::fs::remove_file(&p).unwrap();
    t.idle(2.0, &mut |_| {});
    assert!(t.ui.background_error().is_some());
    std::fs::copy(format!("{}/tests/media/three.gif", env!("CARGO_MANIFEST_DIR")), &p).unwrap();
    t.ui.set_background(Background::file(&p).dim(0.1));
    t.idle(1.0, &mut |_| {});
    assert!(t.ui.background_error().is_some());
    t.ui.set_background(Background::file(&p).part(0.5, 1.0));
    t.step(0.0, &mut |_| {});
    for _ in 0..8 {
        t.idle(0.3, &mut |_| {});
        check(t, LIME, "the new part");
    }
    assert_eq!(t.ui.background_error(), None);
    std::fs::remove_file(&p).unwrap();
}

/// What an app makes goes on for as long as somebody asks for it.
#[test]
fn a_camera_has_no_end_to_go_to() {
    let made = Arc::default();
    let t = &mut show(counter(&made, 0.1));
    t.ui.seek_background(f32::INFINITY);
    pass(t, 0.2);
    std::thread::sleep(Duration::from_millis(50));
    let n = made.load(Ordering::Relaxed);
    assert!(n < 20, "{n} pictures");
    t.ui.seek_background(3.0);
    pass(t, 0.2);
    let p = position(t);
    assert!((p - 3.2).abs() < 0.03, "{p}");
}

#[test]
fn the_same_pictures_in_every_frame_go_on() {
    let pictures = [RED, LIME, BLUE].map(|c| plain(16, 9, c));
    let mut ui = |ui: &mut Ui| ui.set_background(Background::frames(pictures.clone(), 2.0));
    let t = &mut show(Background::color(Color::BLACK));
    t.idle(0.9, &mut ui);
    for want in [BLUE, RED, LIME, BLUE] {
        t.idle(0.5, &mut ui);
        check(t, want, "set in every frame");
    }
    // Other seconds or other pictures are another wallpaper.
    assert_ne!(Background::frames(pictures.clone(), 2.0), Background::frames(pictures.clone(), 3.0));
    assert_ne!(Background::frames(pictures.clone(), 2.0), Background::frames(vec![plain(16, 9, RED)], 2.0));
    for fps in [f32::NAN, 0.0, -1.0, f32::INFINITY] {
        show(Background::frames(pictures.clone(), fps)).idle(0.1, &mut |_| {});
    }
}

#[test]
fn what_stands_still_does_not_draw() {
    let still = Background::image(plain(16, 9, RED));
    let shader = Background::shader("fn wallpaper(uv: vec2f, time: f32) -> vec3f { return vec3f(fract(time)); }", [Color::BLACK; 4]);
    for b in [still.drift(true), Background::scene(Scene::Aurora), shader, media("three.gif"), media("three.gif").drift(true)] {
        for b in [b.clone().playing(false), b.clone().speed(0.0), b.clone().pause_unfocused(true)] {
            let t = &mut show(b.clone());
            t.window.focused = false;
            t.idle(1.0, &mut |_| {});
            assert_eq!(t.idle(60.0, &mut |_| {}), 0, "{b:?}");
            // In the focus it goes on.
            t.window.focused = true;
            t.step(0.0, &mut |_| {});
            assert_eq!(t.idle(2.0, &mut |_| {}) > 0, b == b.clone().playing(true).pause_unfocused(true) && b != b.clone().speed(0.0), "{b:?}");
        }
        // Nobody sees a hidden one.
        let t = &mut show(b);
        t.window.hidden = true;
        t.idle(1.0, &mut |_| {});
        assert_eq!(t.idle(60.0, &mut |_| {}), 0);
    }
}

/// The theme takes its accent from the film, but does not keep the window moving with it.
#[test]
fn between_two_pictures_nothing_moves() {
    // Slowly from one red to another, ten pictures per second.
    let reds: Vec<Image> = (0..40).map(|i| plain(16, 9, [200, 40 + i / 4, 30])).collect();
    let t = &mut show(Background::frames(reds, 10.0));
    t.ui.set_accent(None);
    let mut ui = |ui: &mut Ui| _ = ui.primary_button("Save");
    t.idle(1.5, &mut ui);
    let frames = t.idle(2.0, &mut ui);
    assert!((19..=22).contains(&frames), "{frames} frames for 20 pictures");
    // The knob of a player creeps along with the film and needs no pictures of its own.
    let greys: Vec<Image> = (0..240).map(|i| plain(16, 9, [90 + i % 2; 3])).collect();
    let t = &mut show(Background::frames(greys, 30.0));
    let mut player = |ui: &mut Ui| {
        let mut at = ui.background_playback().unwrap().position;
        Slider::new(0.0..=8.0).hidden_label("Place").hide_value().width(120.0).show(ui, &mut at);
    };
    t.idle(1.5, &mut player);
    let frames = t.idle(2.0, &mut player);
    assert!((58..=64).contains(&frames), "{frames} frames for 60 pictures");
    // A clear change is followed at once, and then it rests again.
    let two = [plain(16, 9, [220, 40, 30]), plain(16, 9, [30, 60, 220])];
    let t = &mut show(Background::frames(two, 0.5));
    t.ui.set_accent(None);
    t.idle(1.5, &mut ui);
    let red = t.ui.theme().accent;
    t.idle(1.5, &mut ui);
    let blue = t.ui.theme().accent;
    assert!(red.r > red.b && blue.b > blue.r, "{red:?} {blue:?}");
}

#[test]
fn a_shader_fills_the_window_at_every_scale() {
    let code = "fn wallpaper(uv: vec2f, time: f32) -> vec3f { return vec3f(uv, 0.5); }";
    for scale in [1.0, 1.5] {
        let picture = |fit| {
            let mut t = Harness::with_scale(161.0, 90.0, scale);
            t.background(Background::shader(code, [Color::BLACK; 4]).fit(fit));
            t.step(0.0, &mut |_| {});
            t.snapshot()
        };
        assert!(picture(Fit::Tile).pixels() == picture(Fit::Stretch).pixels(), "{scale}");
    }
}

#[test]
fn two_shaders_that_do_not_work_at_once() {
    let bad = |what: &str| Background::shader(format!("fn wallpaper(uv: vec2f, time: f32) -> vec3f {{ return {what}; }}"), [Color::hex(0x204060); 4]);
    let t = &mut show(Background::color(Color::BLACK));
    t.ui.set_background(bad("first"));
    t.ui.set_background(bad("second"));
    t.step(0.02, &mut |_| {});
    t.snapshot();
    let e = t.ui.background_error().unwrap_or_default().to_string();
    assert!(e.contains("second"), "{e}");
    t.run(2.0, &mut |_| {});
    same(at(t, 80, 45), [0x20, 0x40, 0x60]);
    assert_eq!(t.idle(10.0, &mut |_| {}), 0);
}

/// Only the smaller copies of a picture that can be seen are made, which nobody must see.
#[test]
fn a_film_looks_exactly_like_a_picture() {
    let mut seed = 7u32;
    let mut noise = |w: u32, h: u32| {
        let px = (0..w * h).flat_map(|i| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let (v, clear) = ((seed >> 24) as u8 / 2, (i % w / 8 + i / w / 8) % 2 == 0);
            [v + (i % w * 127 / w) as u8, v + (i / w * 127 / h) as u8, v.wrapping_mul(3), if clear { 100 } else { 255 }]
        });
        Image::from_rgba(w, h, px.collect()).unwrap()
    };
    for picture in [noise(640, 360), noise(333, 517), noise(40, 30)] {
        for (w, h, scale) in [(320.0, 180.0, 1.0), (640.0, 360.0, 1.0), (300.0, 200.0, 1.5)] {
            let all = [Background::image(picture.clone()), Background::frames(vec![picture.clone(); 2], 1.0).playing(false)];
            let mut windows = all.clone().map(|b| {
                let mut t = Harness::with_scale(w, h, scale);
                t.background(b);
                t
            });
            for fit in [Fit::Cover, Fit::Contain, Fit::Stretch, Fit::Tile] {
                // Later ones need more or less than the one before, of the same picture.
                for (zoom, blur, behind) in [(3.0, 0.0, false), (1.0, 0.0, false), (1.0, 0.4, true), (1.7, 40.0, false), (1.0, 6.0, true), (1.0, 6.0, false)] {
                    let mut shots = Vec::new();
                    for (t, b) in windows.iter_mut().zip(&all) {
                        let b = b.clone().fit(fit).zoom(zoom).blur(blur);
                        t.ui.set_background(if behind { b.behind(Color::hex(0x336699)) } else { b });
                        t.step(0.0, &mut |_| {});
                        shots.push(t.snapshot());
                    }
                    let same = shots[0].pixels() == shots[1].pixels();
                    assert!(same, "{} pixels wide in {w} x {h} at {scale}: {fit:?}, zoom {zoom}, blur {blur}, behind {behind}", picture.width());
                }
            }
        }
    }
}

#[test]
fn the_theme_follows_what_is_shown() {
    let t = &mut show(Background::frames([plain(8, 8, [250; 3]), plain(8, 8, [5; 3])], 0.4));
    t.ui.set_scheme(Scheme::Auto);
    pass(t, 1.0);
    let light = t.ui.theme().text.luminance();
    pass(t, 1.8);
    t.ui.set_background(t.ui.background().clone().playing(false));
    pass(t, 1.0);
    let dark = t.ui.theme().text.luminance();
    assert!(light < 0.3, "{light}, {dark}");
}

/// Twelve bars, compressed in the two usual ways, and what ffmpeg makes of them.
#[cfg(windows)]
#[test]
fn videos_have_the_right_colours() {
    let bars = [
        [191, 191, 191],
        [191, 191, 0],
        [0, 191, 191],
        [0, 191, 0],
        [191, 0, 191],
        [191, 0, 0],
        [0, 0, 191],
        [16, 16, 16],
        [255, 255, 255],
        [230, 120, 40],
        [60, 140, 220],
        [120, 60, 90u8],
    ];
    for name in ["bars709.mp4", "bars601.mp4"] {
        let t = &mut show(media(name).fit(Fit::Stretch));
        assert_eq!(t.ui.background_playback().unwrap().size, vec2(1280.0, 720.0));
        let i = t.snapshot();
        for (k, want) in bars.into_iter().enumerate() {
            let p = (45 * 160 + (k * 160 + 80) / 12) * 4;
            let got = &i.pixels()[p..p + 3];
            assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3), "{name}, bar {k}: {got:?} instead of {want:?}");
        }
    }
}

/// A file of ours for each thing that is not as usual.
#[cfg(windows)]
#[test]
fn unusual_videos() {
    // Red up to 1, then nothing up to 3, and green up to 4.
    let t = &mut show(media("gap.mp4"));
    for (secs, want) in [(0.5, RED), (2.0, RED), (1.0, LIME), (1.0, RED)] {
        t.idle(secs, &mut |_| {});
        check(t, want, "with a gap");
    }
    assert!((t.ui.background_playback().unwrap().length.unwrap() - 4.0).abs() < 0.03);
    // A place in the middle of the gap, and a part that is nothing else.
    t.ui.seek_background(2.0);
    pass(t, 0.5);
    check(t, RED, "in the gap");
    let p = position(t);
    assert!((p - 2.5).abs() < 0.03, "{p}");
    pass(t, 0.7);
    check(t, LIME, "after the gap");
    let t = &mut show(media("gap.mp4").part(1.5, 2.5));
    for i in 0..15 {
        let (p, want) = (position(t), 1.5 + (i as f32 * 0.3) % 1.0);
        assert!((p - want).abs() < 0.03, "{i}: {p} instead of {want}");
        check(t, RED, "in the gap");
        t.idle(0.3, &mut |_| {});
    }

    // The sound is a second longer than the picture, which does not matter.
    let t = &mut show(media("sound.mp4"));
    t.idle(2.5, &mut |_| {});
    check(t, BLUE, "with sound");
    t.idle(1.0, &mut |_| {});
    check(t, RED, "with sound");
    assert!((t.ui.background_playback().unwrap().length.unwrap() - 3.0).abs() < 0.03);
    let t = &mut show(media("sound.mp4").part(3.4, 3.8));
    check(t, RED, "a part with nothing but sound");
    assert_eq!(t.ui.background_error(), None);

    // Another size after half a second.
    let t = &mut show(media("grows.ts"));
    for i in 0..4 {
        t.idle(if i == 0 { 0.25 } else { 0.48 }, &mut |_| {});
        let (want, size) = if i % 2 == 0 { (RED, vec2(160.0, 90.0)) } else { (LIME, vec2(320.0, 240.0)) };
        check(t, want, "of two sizes");
        assert_eq!(t.ui.background_playback().unwrap().size, size, "{i}");
    }
    assert_eq!(t.ui.background_error(), None);
}
