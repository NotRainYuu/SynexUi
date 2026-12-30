# SynexUI

[English](README.md)

用 Rust 写的原生界面库，围绕两件事设计：**你自己的壁纸**，和壁纸上面**有明确层次的液态玻璃**。

![首页](docs/images/home.jpg)

- **真正的液态玻璃**：每块玻璃都在显卡上实时折射、模糊、着色它下面的一切，包括下面的另一块玻璃。边缘有厚度、色散和随指针移动的高光，相邻的水滴会融合在一起。
- **层次分明**：壁纸 → 面板 → 卡片 → 控件 → 弹窗，每一层的玻璃都不同：面板最厚，折射最强；卡片和控件更薄；弹窗的投影最深，把下面的内容压住。
- **不只是液态玻璃**：毛玻璃、纯净玻璃、黑白玻璃、任意颜色的玻璃、几乎不占资源的干净薄片、纯色、渐变，整个程序或任何一个组件都能随时换。
- **壁纸是主角**：支持图片、GIF 等动图、视频、纯色和 5 种动态场景，可调模糊、明暗、饱和度、暗角、焦点、缩放和视差。文字深浅、强调色都能自动跟随壁纸。
- **一切都会动**：所有变化都由弹簧驱动，可以随时打断，不会跳变。系统或程序要求减少动态效果时直接到位。
- **组件齐全**：从按钮、表单到表格、图表、命令面板、日期和取色器，见[组件一览](#组件一览)。
- **原生**：不带浏览器内核。静止时不重绘，几乎不占 CPU 和显卡（不设置壁纸时默认是一个会动的场景，会一直重绘；换成图片、纯色，或 `Background::default().speed(0.0)` 就会静止）；一直在动的画面自动控制节奏，高刷新率屏幕上也不会白白多画。
- **照顾到每个人**：全部组件支持键盘操作和屏幕阅读器，支持中文输入法和高分屏。

## 先看效果

```powershell
cargo run --release --example gallery
```

第一次编译需要几分钟。画廊共 10 页，展示几乎全部组件（悬浮面板、悬浮按钮和胶囊在 `floating` 示例里，托盘在 `guard` 示例里）：`Ctrl+K` 打开命令面板，右上角可以换壁纸、切换深浅色。

![壁纸和玻璃](docs/images/wallpaper.jpg)

还有一个完整的小应用：音乐播放器，换歌时壁纸、强调色和玻璃一起变（只有界面，不发声）。源码在 [examples/music](examples/music)。

```powershell
cargo run --release --example music
```

![音乐播放器](docs/images/music.jpg)

想看所有材质，以及悬浮面板、悬浮按钮和按住说话的胶囊（可以浮到桌面上，盖在其他程序上面），源码在 [examples/floating](examples/floating)：

```powershell
cargo run --release --example floating
```

![悬浮面板、悬浮按钮和按住说话的胶囊，材质是干净薄片](docs/images/floating.jpg)

会动的背景（视频、GIF、程序自己画的画面、着色器），可以拖动进度、只放一段、限制每秒几张，也可以把自己的文件拖进窗口，源码在 [examples/wallpaper](examples/wallpaper)：

```powershell
cargo run --release --example wallpaper
```

![视频当壁纸](docs/images/moving.jpg)

## 开始使用

需要 Rust 1.92 以上和支持 Vulkan、DirectX 12 或 Metal 的显卡。目前只在 Windows 11 上实际运行和测试过；用到的底层库都支持 macOS 和 Linux，但还没有验证。

库没有发布到 crates.io，从 GitHub 引用：

```toml
[dependencies]
synex-ui = { git = "https://github.com/NotRainYuu/SynexUi" }

# 调试版默认不优化依赖，文字排版会慢好几倍。这两行要写在你自己程序的
# Cargo.toml 里；第一次编译会久一些，之后不受影响。
[profile.dev.package."*"]
opt-level = 2
```

最小的程序：

```rust,no_run
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    let mut name = String::new();
    let mut on = true;
    App::new("我的程序")
        .size(900.0, 600.0)
        .background(Background::file("壁纸.jpg").parallax(12.0))
        .run(move |ui| {
            ui.centered(|ui| {
                Panel::new().width(360.0).show(ui, |ui| {
                    ui.heading("你好");
                    TextField::new().label("名字").placeholder("怎么称呼你").show(ui, &mut name);
                    ui.switch("接收通知", &mut on);
                    if ui.primary_button("保存").clicked() {
                        ui.show_toast(Toast::success(format!("已保存，{name}")));
                    }
                });
            });
        })
}
```

界面就是一个普通的函数，每一帧从头执行一遍。数据归你自己管，组件用 `&mut` 直接修改它，不需要消息、回调或状态管理。动画、焦点、滚动位置这些由库记住。

## 壁纸

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    // 自己的图片。大图在后台读取，换壁纸时从指针处像水波一样展开。
    let picture = Background::file("D:/图片/山.jpg")
        .focus(0.5, 0.3)      // 裁切时保留哪里
        .blur(6.0)
        .dim(0.15)
        .saturation(1.1)
        .vignette(0.2)
        .parallax(12.0);      // 随指针轻微移动
    ui.set_background(picture);

    // GIF、APNG、动态 WebP 和视频（MP4、MOV、WMV、WebM……，没有声音），上面的调节都能用
    ui.set_background(Background::file("D:/视频/海浪.mp4").blur(4.0));

    // 或者会动的场景，颜色可以自己定
    ui.set_background(Background::scene(Scene::Aurora));

    ui.set_accent(None);              // 强调色取自壁纸
    ui.set_scheme(Scheme::Auto);      // 深浅跟随壁纸；现在是不是深色问 ui.is_dark()
    ui.set_glass_density(0.7);        // 0 最清透，1 最浓
}
```

这些设置会一直有效，放在 `App::setup` 里执行一次就够了。如果每一帧都写 `ui.set_scheme(Scheme::Auto)`，用户刚用按钮或 `WallpaperPicker` 选好的深浅，下一帧就又被盖掉，壁纸和强调色也一样。

想让用户自己挑，直接放一个 `WallpaperPicker`：带预览、焦点拖动、全部调节项、深浅和强调色选择。交给它的值必须是窗口现在的壁纸：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    let mut wall = ui.background().clone();
    if WallpaperPicker::new().show(ui, &mut wall).changed() {
        // 想在下次启动时恢复，就把 wall.to_text() 存起来
    }
}
```

## 玻璃

![层次和折射](docs/images/glass.jpg)

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    Panel::new().show(ui, |ui| {              // 第一层：面板
        ui.heading("相册");
        Panel::card().show(ui, |ui| {         // 第二层：卡片
            ui.label("放在面板上，比面板更亮、更薄");
            Button::new("打开").show(ui);      // 第三层：控件
        });
    });

    // 自己调材质
    let glass = ui.theme().glass_panel.blur(4.0).refraction(80.0).dispersion(0.6);
    Panel::new().glass(glass).show(ui, |ui| ui.label("更像水"));
}
```

直接写在壁纸上的文字用 `ui.on_wallpaper(..)`，它会按文字背后的壁纸选择深色或浅色。

## 换材质

液态玻璃只是其中一种。整个程序、一块区域、一个组件都能换，文字深浅会自动跟着走：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    ui.set_material(Material::FROSTED);                     // 整个程序，放在 App::setup 里也行
    ui.with_material(Material::BLACK, |ui| {                // 一块区域
        ui.card(|ui| ui.label("黑玻璃"));
    });
    Button::new("保存").material(Color::hex(0x7C3AED)).show(ui);       // 一个组件，纯色
    let sky = Material::gradient(Color::hex(0x1E3A8A), Color::hex(0x7C3AED), 0.8);
    Panel::new().material(sky).show(ui, |ui| ui.label("渐变"));
}
```

| 材质 | 样子 | 占用 |
|---|---|---|
| `LIQUID` `BLACK` `WHITE` `tinted(颜色)` | 液态玻璃，以及黑、白和任意颜色的版本 | 最高 |
| `FROSTED` | 毛玻璃，均匀柔和 | 高 |
| `CLEAR` | 几乎透明，只有边缘弯曲 | 低 |
| `CLEAN` `solid(颜色)` `gradient(..)` | 干净薄片、纯色、渐变，都不看背后的画面 | 几乎没有 |

![九种材质：液态玻璃、毛玻璃、纯净玻璃、黑玻璃、白玻璃、蓝玻璃、干净薄片、纯色、渐变](docs/images/materials.jpg)

## 悬浮和置顶

`FloatingPanel`（可以拖动、吸附、收成圆泡的小窗口）、`FloatingButton`（悬浮按钮）和 `Capsule`（说明正在发生什么的胶囊）默认浮在窗口里。加上 `.on_desktop(true)` 就浮在桌面上，盖在其他程序上面，主窗口隐藏了也还在：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, recording: bool, level: f32) {
    let voice = Waveform::new(level);
    Capsule::new().wave(voice).material(Material::CLEAN).on_desktop(true).show(ui, recording);

    let ball = FloatingButton::new(icons::HOME, "打开主窗口").draggable(true).on_desktop(true).show(ui);
    if ball.clicked() {
        ui.show_window();
    }
}
```

让窗口总在最前：`App::always_on_top(true)`、`ui.set_always_on_top(..)`，或者标题栏上的图钉 `TitleBar::pin_button()`。目前只有 Windows 能浮在桌面上，别的系统上改在窗口里浮动。

## 后台释放

窗口隐藏 8 秒后把显存还给系统，最小化 20 秒后归还一部分，回来时画面完全一样。不用写代码；想自己定，用 `App::background_release(BackgroundRelease::Deep(..))` 和 `App::minimized_release(..)`，刚关掉很大的东西时可以调用一次 `ui.release_memory()`。

## 组件一览

| 类别 | 组件 |
|---|---|
| 按钮和开关 | `Button` `ToggleButton` `ToggleGroup` `Switch` `Checkbox` `Radio` `RadioGroup` `Segmented` `Link` |
| 数值 | `Slider` `ThickSlider` `RangeSlider` `Stepper` `Knob` `Rating` |
| 文字输入 | `TextField` `TextArea` `NumberField` `PinField` `ComboBox` `TokenField` `ShortcutField` |
| 表单 | `Form` `FormRow` |
| 选择 | `Select` `MultiSelect` `WheelPicker` `Calendar` `DatePicker` `TimePicker` `ColorPicker` `ColorWell` `WallpaperPicker` `DropZone` |
| 菜单 | `MenuBar` `MenuButton` `SplitButton` `ContextMenu` `CommandPalette` |
| 弹出 | `Dialog` `Alert` `Sheet` `Popover` `HoverCard` `Tooltip` `Toast` `Banner` `LoadingOverlay` `Tour` |
| 悬浮 | `FloatingPanel` `FloatingButton` `Capsule` `Waveform` `DesktopLayer` |
| 系统 | `Tray` `Notification` `FileDialog` |
| 导航 | `TitleBar` `Toolbar` `LiquidToolbar` `Sidebar` `Tabs` `TabView` `BottomBar` `Breadcrumb` `Pagination` `Steps` `Timeline` `PageDots` `Dock` `SpeedDial` |
| 集合 | `List` `VirtualList` `Tree` `Table` `Accordion` `Collapsible` `Carousel` `ImageView` `Split` `ScrollArea` |
| 状态 | `ProgressBar` `ProgressRing` `Spinner` `Skeleton` `LiquidGauge` `Stat` `CountUp` `EmptyState` `KeyValue` |
| 图表 | `LineChart` `AreaChart` `BarChart` `DonutChart` `RadarChart` `CandleChart` `Heatmap` `Gauge` `Sparkline` |
| 阅读 | `Markdown` `Selectable` |
| 小件 | `Label` `Badge` `Chip` `Avatar` `AvatarGroup` `Kbd` |
| 容器 | `Panel` `Well` `Container` `Floating` |

每个组件都有链式写法 `Button::new("保存").prominent().show(ui)`，常用的还有简写 `ui.button("保存")`。用法见画廊里对应的页面，源码在 [examples/gallery/pages](examples/gallery/pages)。

任何组件都能拖到别的组件上：`ui.drag_source(..)` 说明拖的是什么，`ui.drop_target(..)` 收下它，见 [doc.md](doc.md) 第 7.2 节。

## 布局

`row()`、`column()` 和 `Style::grid_fit(300.0)`，再加 `gap`、`padding`、`grow`、`align`、`justify`。自适应网格的列数随宽度变化，适合卡片页面。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    Container::new(Style::grid_fit(280.0).gap(16.0)).show(ui, |ui| {
        for name in ["收入", "支出", "结余"] {
            Panel::new().show(ui, |ui| {
                row().show(ui, |ui| {
                    ui.label(name);
                    ui.spacer();
                    ui.secondary("本月");
                });
            });
        }
    });
}
```

## 无边框窗口

让壁纸和玻璃铺满整个窗口：用 `App::frameless()` 去掉系统的标题栏，再把 `TitleBar` 放在最上面。拖动窗口、双击最大化、最小化和关闭按钮都由它负责。

```rust,no_run
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    App::new("音乐").frameless().run(|ui| {
        column().fill().show(ui, |ui| {
            TitleBar::new("音乐")
                .icon(icons::MUSIC)
                .end(|ui| _ = ui.icon_button(icons::SEARCH, "搜索"))
                .show(ui);
            ScrollArea::vertical().fill().show(ui, |ui| ui.heading("最近播放"));
        });
    })
}
```

## 快捷键

`ui.shortcut(..)` 写在每一帧的最前面，在所有组件之前。这样焦点在按钮或列表上时快捷键也有效。它会自动让开：用户正在打字时，普通的键、复制粘贴撤销这类键、Ctrl+Alt 加字符，以及 Esc、Tab、Delete、方向键、PageUp、PageDown 这类键（带 Ctrl 也一样）归输入框，其他带 Ctrl 或 Alt 的字母、数字、回车和 F 键仍然有效；上面开着弹窗、菜单时，只有写在它们里面的快捷键有效。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, playing: &mut bool, find: &mut bool) {
    if ui.shortcut(Modifiers::NONE, Key::Space) {
        *playing = !*playing;
    }
    if ui.shortcut(Modifiers::COMMAND, Key::Char('f')) {
        *find = true;
    }
    // ……其余界面
}
```

## 右键菜单

任何组件返回的 `Response` 后面都可以接 `.context_menu(..)`。列表、表格和树也一样，菜单会告诉你点的是哪一行，键盘上的菜单键同样有效：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, songs: &mut Vec<String>, selected: &mut Option<String>) {
    let mut remove = None;
    List::new()
        .show(ui, selected, songs, |s| s.clone(), |ui, s, _| ui.label(s.as_str()))
        .context_menu(ui, |m, row| {
            m.header(songs[row].as_str());
            if m.item("删除").clicked() {
                remove = Some(row);
            }
        });
    if let Some(row) = remove {
        songs.remove(row);
    }
}
```

列表的每一行本身就是横排的。想把按钮推到最右边，直接在里面写 `ui.spacer()`；再套一层 `row()` 的话，它只有内容那么宽，`spacer` 推不动。

## 表格

表格可以排序、调整列宽，也可以像电子表格那样直接修改：

- `TableColumn::new("价格").editable()`：双击或按 F2 修改，Tab 到下一格，新内容在 `out.edited` 里。
- `Table::new().freeze(1)`：横向滚动时第一列不动。
- `Table::new().reorderable()`：拖动表头换位置。
- `show_tree(..)` 代替 `show(..)`：每一行可以展开子项。

只创建看得见的行，十万行也一样流畅。例子见画廊“集合”页的采购清单，写法见 [doc.md](doc.md) 第 22.4 节。

## 托盘和系统通知

`Tray` 在时钟旁边放一个图标，窗口关闭后程序继续运行；`Notification` 发系统通知。隐藏几秒后显存会还给系统。目前只支持 Windows，完整例子见 [examples/guard](examples/guard)：关闭窗口后留在托盘，右键图标可以开关保护或退出。

## 启动动画

想让程序启动时先播放一段动画，加一行；不加就完全不影响你的程序：

```rust,no_run
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    App::new("笔记").intro("Notes").run(|ui| ui.label("欢迎"))
}
```

文字融合成一滴水，再变成一种造型，光环散开后露出界面。点击或按 Esc 跳过。内置 8 种结尾、6 种粒子，可以任意搭配，想改什么写什么：

![启动动画的几种结尾](docs/images/intro.jpg)

```rust
use synex_ui::prelude::*;

fn opening() -> Intro {
    Intro::new("Notes")
        .ending(Ending::Planet)
        .particles(Particles::Stars)
        .glow(Color::hex(0x64D2FF))
        .speed(1.5)
}
```

也可以用自己的造型：图标、图片，或者几行着色器：

```rust
use synex_ui::prelude::*;

fn with_logo() -> Intro {
    let logo = Icon::fill("M12 2l3 7h7l-6 4 2 7-6-4-6 4 2-7-6-4h7z");
    Intro::new("Notes").ending(Ending::icon(logo))
}
```

预览全部效果：

```powershell
cargo run --release --example intro
```

自定义着色器、粒子和各阶段的时长见 [doc.md](doc.md) 第 1.2 节。

## 触摸屏

手指不用另外写代码，和鼠标共用同一套组件：

- 点一下就是点击；上下滑动滚动页面，松手后继续滑行。滑动从按钮、输入框或列表的某一行开始也一样，不会误点或误选。
- 按住半秒打开右键菜单。
- 开关、滑块和分段控件左右拖动；可以排序的列表和多行文本，先按住一小会儿再拖。

自己写的组件用 `Sense` 说明想要哪一种拖动，见 [docs/custom-widgets.md](docs/custom-widgets.md)。

## 离开之前先问一句

按 Esc、点击外面都会关闭弹窗，也就是把 `open` 变成 `false`。不想丢掉用户填的内容，就把它改回来，再问一句：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool, ask: &mut bool, name: &mut String) {
    let was = *open;
    Dialog::new("新建项目").show(ui, open, |ui| {
        TextField::new().label("名称").show(ui, name);
    });
    if was && !*open && !name.is_empty() {
        (*open, *ask) = (true, true);
    }
    let alert = Alert::new("放弃这个项目？").buttons(["继续编辑", "放弃"]).danger();
    if alert.show(ui, ask) == Some(1) {
        *open = false;
        name.clear();
    }
}
```

关闭整个窗口也是一样：在 `ui.close_requested()` 为真的那一帧调用 `ui.keep_open()`，用户确认后再执行 `ui.window_command(WindowCommand::Close)`。

## 和程序的其他部分配合

界面静止时不会重绘。别的线程有了新数据，用 `Waker` 叫醒窗口：

```rust
use std::sync::mpsc::{Receiver, channel};
use synex_ui::prelude::*;

fn start(ui: &Ui) -> Receiver<String> {
    let (send, news) = channel();
    let waker = ui.waker();
    std::thread::spawn(move || {
        // 下载、计算……
        _ = send.send("完成".to_string());
        waker.wake();
    });
    news
}
```

窗口底部有播放栏、状态栏时，给提示条留出位置：`ui.set_toast_options(ToastOptions { margin: Edges::new(20.0, 20.0, 20.0, 100.0), ..Default::default() })`。

## 语言

组件自带的文字（日历、右键菜单、按钮的朗读标签等）默认是英文，一行切换成中文：

```rust
use synex_ui::prelude::*;
fn build(ui: &mut Ui) {
    ui.set_locale(Locale::CHINESE);
}
```

放在 `App::setup` 里只执行一次即可。

## 占用

在 RTX 3060 笔记本、165 Hz 屏幕上，用 `cargo run --release --example music`（1200×800，壁纸 2560×1440）测得：

| | 静止的窗口 | 一直在播放 |
|---|---|---|
| 内存（任务管理器里的数字） | 约 55 MB | 约 63 MB |
| 显存 | 约 105 MB | 约 124 MB |
| 显卡使用率 | 0% | 约 12% |
| 整张显卡比待机多用的功率 | 接近 0 | 4 到 6 W |
| CPU | 接近 0 | 单个核心的 18% 左右 |

静止一栏是 `guard` 示例。它藏到托盘十几秒后，显存降到约 19 MB，内存约 31 MB。内存里属于界面库和程序自己的只有约 10 MB，其余是显卡驱动载入时占的。更新程序后第一次启动，驱动要编译着色器，那一次会多占约 30 MB。

视频壁纸另外占用解码的内存（`wallpaper` 示例，整个程序的数字）：720p 约 81 MB 内存、117 MB 显存；1080p 约 116 MB、148 MB；4K 60 帧约 246 MB、279 MB。窗口看不见时停止解码并释放。

- 自己画的、会一直动的内容用 `ui.request_repaint_endless()`，会停下来的用 `ui.request_repaint()`。前者在高刷新率屏幕上每秒画 50 到 100 帧；一旦有别的东西在动，就自动恢复满帧。
- 画面只有一部分在动时，只重画那一部分，其余沿用上一帧，画面逐像素相同。会动的小东西放在玻璃上面，不要放在大块玻璃下面，否则整块玻璃都要重算。动态壁纸会让整个窗口每帧重画。
- 壁纸交给显卡之后，内存里只留一张小图；从文件或字节载入的壁纸都是这样。用 `Background::image` 传入的图片由你的程序持有，不会被释放。

## 已知限制

- 真实的中文输入法、触摸屏、多显示器和屏幕阅读器还没有上手试过，相关行为只有自动测试。
- 样式、文字或尺寸一变，整个窗口的布局都要重新计算（颜色、悬停和滚动不算）。几千行以上的内容请用 `VirtualList` 或 `Table`，不要逐行摆放。
- 视频背景只支持 Windows，没有声音；能放哪些格式取决于系统里的解码器。GIF、WebP 和 APNG 在所有系统上都能放。
- 动态壁纸会让窗口持续重绘；想省电就用图片，把场景停住（`.speed(0.0)`），用 `.max_fps(..)` 少画几张，或者用 `App::low_power()` 改用集成显卡。
- 托盘和系统通知只支持 Windows；通知里不能放按钮。
- `Markdown` 不支持 HTML、脚注和公式，也不会联网下载图片。
- 日期只能点选，不能键入；几兆以上的长文本在多行输入框里会变慢。

## 更多

- [完整文档](doc.md)：全部规则、全部组件和全部公开调用，每个组件都有编译过的示例。让 AI 写界面时，把这个文件交给它。
- [自己写组件](docs/custom-widgets.md)：玻璃、弹簧、焦点和朗读的接口都是公开的，你可以写出质感一致的组件。
- 不开窗口测试界面：`synex_ui::testing::Harness` 可以按标签点击、打字、快进动画、存成图片。
- 接口文档：`cargo doc --open --no-deps`
- 运行测试：`cargo test`

许可：[MIT](LICENSE)。用它做的程序：[OpenSync](https://github.com/NotRainYuu/OpenSync)。
