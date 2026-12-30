# SynexUI

A native UI library for Rust, built around two things: **your own wallpaper**, and **layered liquid glass** on top of it.

[中文](README.zh-CN.md) · [Full reference (Chinese)](doc.md) · [Writing your own widgets (Chinese)](docs/custom-widgets.md)

![Gallery](docs/images/home.jpg)

- **Real liquid glass.** Every piece refracts, blurs and tints what is under it on the GPU, including other glass. Edges have thickness, dispersion and highlights that follow the pointer. Drops that touch melt together.
- **More than one material.** Liquid, frosted, clear, black, white, any tint, thin flat sheets, solid colors, gradients. Change the whole app, an area or a single widget.
- **Live wallpapers.** Pictures, GIFs, video, solid colors and five moving scenes, with blur, dimming, saturation, focus and parallax. Text and accent colors can follow the wallpaper.
- **Everything moves on springs** and can be interrupted. Reduced motion is respected.
- **About 100 widgets**, from buttons and forms to tables, charts, date and color pickers, a command palette, floating panels and a tray icon.
- **Light.** No browser engine. A still window isn't redrawn, so it uses almost no CPU or GPU.
- **For everyone.** Keyboard, screen readers, input methods and high DPI in every widget.

## See it

```powershell
cargo run --release --example gallery     # nearly every widget, Ctrl+K opens the command palette
cargo run --release --example music       # a small music player
cargo run --release --example floating    # materials, and panels that float on the desktop
cargo run --release --example wallpaper   # video, GIF, painted and shader backgrounds
cargo run --release --example intro       # opening animations
```

The examples are in Chinese. The first build takes a few minutes.

| | |
| --- | --- |
| ![Glass](docs/images/glass.jpg) | ![Music player](docs/images/music.jpg) |
| ![Moving wallpaper](docs/images/moving.jpg) | ![Light mode](docs/images/wallpaper.jpg) |

## Use it

You need Rust 1.92 or newer and a GPU with Vulkan, DirectX 12 or Metal. It has only been run and tested on Windows 11. The libraries under it support macOS and Linux, but nobody has tried that yet.

```toml
[dependencies]
synex-ui = { git = "https://github.com/NotRainYuu/SynexUi" }

# Text layout is several times slower without this in debug builds.
[profile.dev.package."*"]
opt-level = 2
```

```rust,no_run
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut name = String::new();
    let mut on = true;
    App::new("My app")
        .size(900.0, 600.0)
        .background(Background::file("wallpaper.jpg").parallax(12.0))
        .run(move |ui| {
            ui.centered(|ui| {
                Panel::new().width(360.0).show(ui, |ui| {
                    ui.heading("Hello");
                    TextField::new().label("Name").placeholder("What should we call you?").show(ui, &mut name);
                    ui.switch("Notifications", &mut on);
                    if ui.primary_button("Save").clicked() {
                        ui.show_toast(Toast::success(format!("Saved, {name}")));
                    }
                });
            });
        })
}
```

The interface is a plain function that runs every frame. You keep your data, widgets change it through `&mut`, and the library remembers animation, focus and scrolling.

**Working with an AI assistant?** Give it [doc.md](doc.md). It covers every rule, widget and public call, with examples that compile.

## Known limits

- Real input methods, touch screens, several monitors and screen readers are only covered by automatic tests so far.
- Video backgrounds, the tray and system notifications are Windows only. Video has no sound.
- For thousands of rows, use `VirtualList` or `Table`.

## License

[MIT](LICENSE). Made with SynexUI: [OpenSync](https://github.com/NotRainYuu/OpenSync), an open-source personal AI agent.
