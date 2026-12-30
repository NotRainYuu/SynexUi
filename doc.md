# SynexUI 完整文档

这份文档是写给 AI 编程助手（也适合人）看的：只读它，不看源码，就能正确使用 SynexUI 的全部组件和全部公开调用。

SynexUI 是用 Rust 写的原生桌面界面库：即时模式（每帧重写一遍界面）、自定义壁纸、分层的液态玻璃、弹簧动画。窗口由 winit 提供，画面由 wgpu 绘制，不含浏览器内核。

## 怎样读这份文档

- 第 1～12 章讲规则，第 13～24 章逐个讲组件，第 25 章是底层类型，第 26 章是常见错误，第 27 章是“想做什么用什么”的速查表。
- 全文很长，不必一次读完：先看目录，再用标题（例如 `### 14.1`）或 `── 类型名` 搜索，跳到需要的地方。
- 写代码之前至少读完**第 1～4 章和第 26 章**，再按需要查组件。
- 每个组件一节：用途、示例、全部方法。示例都经过编译。方法清单从源码提取，`//` 后面的英文说明是源码里的原文。

方法清单为了简短，统一这样写：

| 写法 | 意思 |
|---|---|
| `Button::new(label: Text)` | 构造函数，返回 `Button` 自己（没写 `->` 就是返回自己） |
| `.icon(i: Icon)` | 链式设置：按值取走组件，返回同一个组件，可以接着写下一个 |
| `.show(ui, value: &mut bool) -> Response` | 最后一步：把组件放进界面，返回发生了什么。`ui` 就是 `ui: &mut Ui` |
| `ui.button(label: Text) -> Response` | `Ui` 上的方法，直接调用 |
| `Text` | 源码里是 `impl Into<Arc<str>>`：可以传 `&str`、`String`、`Arc<str>`，**不能**直接传 `&String`（写成 `s.as_str()`） |
| `+ 布局方法` | 还有 [3.3 节](#33-布局方法全部)的 `width`、`padding`、`grow` 等全部方法 |
| `+ 输入框共用方法` 等 | 还有对应小节里列出的那一组方法 |

除非另外注明，所有名字都来自 `use synex_ui::prelude::*;`。不在里面的，方法清单上方会写出完整路径。

## 目录

- [1. 建立项目](#1-建立项目)
  - [1.1 App：窗口和启动](#11-app窗口和启动)
  - [1.2 Intro：启动动画](#12-intro启动动画)
- [2. 每一帧发生什么（最重要的一章）](#2-每一帧发生什么最重要的一章)
  - [2.1 Response：组件发生了什么](#21-response组件发生了什么)
  - [2.2 id：谁是谁](#22-id谁是谁)
  - [2.3 闭包和借用](#23-闭包和借用)
  - [2.4 停用一部分界面](#24-停用一部分界面)
- [3. 布局](#3-布局)
  - [3.1 容器](#31-容器)
  - [3.2 必须知道的规则](#32-必须知道的规则)
  - [3.3 布局方法（全部）](#33-布局方法全部)
  - [3.4 容器的全部方法](#34-容器的全部方法)
- [4. 主题、颜色、玻璃](#4-主题颜色玻璃)
  - [4.1 四层表面](#41-四层表面)
  - [4.2 Material：换材质](#42-material换材质)
  - [4.3 颜色和字体](#43-颜色和字体)
  - [4.4 在运行中改变外观](#44-在运行中改变外观)
  - [4.5 壁纸](#45-壁纸)
- [5. 重绘、时间、后台线程](#5-重绘时间后台线程)
- [6. 动画](#6-动画)
- [7. 键盘、焦点、鼠标](#7-键盘焦点鼠标)
  - [7.1 中键和长按](#71-中键和长按)
  - [7.2 把一个组件拖到另一个组件上](#72-把一个组件拖到另一个组件上)
- [8. 剪贴板、文件、窗口](#8-剪贴板文件窗口)
  - [8.1 剪贴板和拖进来的文件](#81-剪贴板和拖进来的文件)
  - [8.2 系统文件对话框](#82-系统文件对话框)
  - [8.3 窗口](#83-窗口)
  - [8.4 Tray：系统托盘](#84-tray系统托盘)
  - [8.5 Notification：系统通知](#85-notification系统通知)
  - [8.6 DesktopLayer：浮在桌面上，盖在其他程序上面](#86-desktoplayer浮在桌面上盖在其他程序上面)
  - [8.7 BackgroundRelease：窗口看不见时释放资源](#87-backgroundrelease窗口看不见时释放资源)
- [9. 语言](#9-语言)
- [10. 保存组件自己的状态](#10-保存组件自己的状态)
- [11. 位置和滚动](#11-位置和滚动)
- [12. 不开窗口测试界面](#12-不开窗口测试界面)
- [13. 文字和小件](#13-文字和小件)
  - [13.1 Label：文字](#131-label文字)
  - [13.2 图标](#132-图标)
  - [13.3 Badge：角标](#133-badge角标)
  - [13.4 Chip：标签片](#134-chip标签片)
  - [13.5 Avatar、AvatarGroup：头像](#135-avataravatargroup头像)
  - [13.6 Kbd：键帽](#136-kbd键帽)
  - [13.7 Link：链接](#137-link链接)
  - [13.8 ui.selectable：可以选中复制的文字](#138-uiselectable可以选中复制的文字)
  - [13.9 Markdown：显示整篇内容](#139-markdown显示整篇内容)
- [14. 按钮](#14-按钮)
  - [14.1 Button](#141-button)
  - [14.2 ToggleButton、ToggleGroup：保持按下的按钮](#142-togglebuttontogglegroup保持按下的按钮)
  - [14.3 SpeedDial：展开更多操作的圆按钮](#143-speeddial展开更多操作的圆按钮)
- [15. 开关和单选](#15-开关和单选)
  - [15.1 Switch：开关](#151-switch开关)
  - [15.2 Checkbox：勾选框](#152-checkbox勾选框)
  - [15.3 Radio、RadioGroup：单选](#153-radioradiogroup单选)
  - [15.4 Segmented：分段选择](#154-segmented分段选择)
- [16. 数值](#16-数值)
  - [16.1 Slider、ThickSlider、RangeSlider：滑块](#161-sliderthicksliderrangeslider滑块)
  - [16.2 Stepper：加减按钮](#162-stepper加减按钮)
  - [16.3 Knob：旋钮](#163-knob旋钮)
  - [16.4 Rating：星级](#164-rating星级)
- [17. 文字输入](#17-文字输入)
  - [17.1 TextField：单行](#171-textfield单行)
  - [17.2 TextArea：多行](#172-textarea多行)
  - [17.3 NumberField：数字](#173-numberfield数字)
  - [17.4 PinField：验证码](#174-pinfield验证码)
  - [17.5 ComboBox：带建议的输入框](#175-combobox带建议的输入框)
  - [17.6 TokenField：多个标签](#176-tokenfield多个标签)
  - [17.7 Form、FormRow：对齐的表单](#177-formformrow对齐的表单)
  - [17.8 ShortcutField：录制快捷键](#178-shortcutfield录制快捷键)
- [18. 选择](#18-选择)
  - [18.1 Select、MultiSelect：下拉选择](#181-selectmultiselect下拉选择)
  - [18.2 WheelPicker：滚轮](#182-wheelpicker滚轮)
  - [18.3 Calendar、DatePicker：日期](#183-calendardatepicker日期)
  - [18.4 TimePicker：时间](#184-timepicker时间)
  - [18.5 ColorPicker、ColorWell：颜色](#185-colorpickercolorwell颜色)
  - [18.6 DropZone：拖放文件](#186-dropzone拖放文件)
  - [18.7 WallpaperPicker：选择壁纸](#187-wallpaperpicker选择壁纸)
- [19. 菜单和命令](#19-菜单和命令)
  - [19.1 菜单的内容：MenuUi](#191-菜单的内容menuui)
  - [19.2 MenuButton、SplitButton、Menu](#192-menubuttonsplitbuttonmenu)
  - [19.3 右键菜单：context_menu](#193-右键菜单context_menu)
  - [19.4 MenuBar：菜单栏](#194-menubar菜单栏)
  - [19.5 CommandPalette：命令面板](#195-commandpalette命令面板)
- [20. 弹出](#20-弹出)
  - [20.1 Dialog：弹窗](#201-dialog弹窗)
  - [20.2 Alert：必须回答的问题](#202-alert必须回答的问题)
  - [20.3 Sheet：从边缘滑出的抽屉](#203-sheet从边缘滑出的抽屉)
  - [20.4 Popover：贴着组件的气泡](#204-popover贴着组件的气泡)
  - [20.5 Tooltip：说明](#205-tooltip说明)
  - [20.6 Toast：角落里的短消息](#206-toast角落里的短消息)
  - [20.7 Banner：页面里的横幅](#207-banner页面里的横幅)
  - [20.8 Floating：自己做浮层](#208-floating自己做浮层)
  - [20.9 FloatingPanel：窗口里的小窗口](#209-floatingpanel窗口里的小窗口)
  - [20.10 FloatingButton：悬浮按钮](#2010-floatingbutton悬浮按钮)
  - [20.11 Capsule：说明此刻正在发生什么的胶囊](#2011-capsule说明此刻正在发生什么的胶囊)
  - [20.12 Waveform：声音的波形](#2012-waveform声音的波形)
  - [20.13 HoverCard：悬停卡片](#2013-hovercard悬停卡片)
  - [20.14 Tour：新手引导](#2014-tour新手引导)
- [21. 导航和窗口结构](#21-导航和窗口结构)
  - [21.1 TitleBar：标题栏](#211-titlebar标题栏)
  - [21.2 Toolbar、LiquidToolbar：工具栏](#212-toolbarliquidtoolbar工具栏)
  - [21.3 Sidebar：侧栏](#213-sidebar侧栏)
  - [21.4 Tabs、TabView：标签页](#214-tabstabview标签页)
  - [21.5 BottomBar、Dock：底部栏](#215-bottombardock底部栏)
  - [21.6 Breadcrumb、Pagination、PageDots、Steps](#216-breadcrumbpaginationpagedotssteps)
  - [21.7 Split：可以拖动的分栏](#217-split可以拖动的分栏)
  - [21.8 ScrollArea：滚动区域](#218-scrollarea滚动区域)
- [22. 集合](#22-集合)
  - [22.1 选中值：ListSelection](#221-选中值listselection)
  - [22.2 List：列表](#222-list列表)
  - [22.3 VirtualList：任意多行](#223-virtuallist任意多行)
  - [22.4 Table：表格](#224-table表格)
  - [22.5 Tree：树](#225-tree树)
  - [22.6 Collapsible、Accordion、ui.collapse：折叠](#226-collapsibleaccordionuicollapse折叠)
  - [22.7 Carousel：轮播](#227-carousel轮播)
  - [22.8 ImageView：图片](#228-imageview图片)
- [23. 进度和状态](#23-进度和状态)
  - [23.1 ProgressBar、ProgressRing、LiquidGauge：进度](#231-progressbarprogressringliquidgauge进度)
  - [23.2 Spinner、Skeleton、LoadingOverlay：等待](#232-spinnerskeletonloadingoverlay等待)
  - [23.3 Stat、CountUp、KeyValue、EmptyState](#233-statcountupkeyvalueemptystate)
  - [23.4 Timeline、TimelineEvent：时间线](#234-timelinetimelineevent时间线)
- [24. 图表](#24-图表)
- [25. 自己画、自己写组件](#25-自己画自己写组件)
  - [25.1 只画图：ui.canvas](#251-只画图uicanvas)
  - [25.2 完整的组件：interact → describe → add](#252-完整的组件interact--describe--add)
  - [25.3 文字排版](#253-文字排版)
  - [25.4 几何](#254-几何)
  - [25.5 图片](#255-图片)
  - [25.6 图标](#256-图标)
- [26. 常见错误](#26-常见错误)
- [27. 想做什么，用什么](#27-想做什么用什么)

---

# 第一部分：规则

## 1. 建立项目

需要 Rust 1.92 以上（edition 2024），显卡支持 Vulkan、DirectX 12 或 Metal。库没有发布到 crates.io，用路径引用：

```toml
[package]
name = "my-app"
version = "0.1.0"
edition = "2024"

[dependencies]
synex-ui = { git = "https://github.com/NotRainYuu/SynexUi" }

# 没有这两行，调试版会慢好几倍
[profile.dev.package."*"]
opt-level = 2
```

包名是 `synex-ui`，代码里写 `synex_ui`。完整的 `main.rs`：

```rust,no_run
// 正式版不弹出控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use synex_ui::prelude::*;

struct Item {
    id: u64,
    text: String,
}

/// 程序的全部数据。界面库不保存它，由你自己保存。
#[derive(Default)]
struct Notes {
    draft: String,
    items: Vec<Item>,
    next: u64,
}

impl Notes {
    /// 每一帧从头执行一遍。
    fn show(&mut self, ui: &mut Ui) {
        ui.centered(|ui| {
            Panel::new().width(420.0).show(ui, |ui| {
                ui.heading("便签");
                let field = TextField::new().placeholder("写点什么，按回车添加").show(ui, &mut self.draft);
                let add = ui.primary_button("添加").clicked();
                if (field.submitted || add) && !self.draft.trim().is_empty() {
                    self.items.push(Item { id: self.next, text: std::mem::take(&mut self.draft) });
                    self.next += 1;
                }

                let mut remove = None;
                for (i, item) in self.items.iter().enumerate() {
                    ui.push_id(item.id, |ui| {               // 循环里每个条目都要有自己的键
                        ui.row(|ui| {
                            ui.label(item.text.as_str());
                            ui.spacer();
                            if ui.icon_button(icons::TRASH, "删除").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
                }
                if let Some(i) = remove {
                    self.items.remove(i);
                }

                let mut dark = ui.is_dark();
                if ui.switch("深色", &mut dark).changed() {
                    ui.set_scheme(if dark { Scheme::Dark } else { Scheme::Light });
                }
            });
        });
    }
}

fn main() -> Result<(), synex_ui::Error> {
    let mut notes = Notes::default();
    App::new("便签")
        .size(900.0, 640.0)
        .background(Background::scene(Scene::Aurora))
        .setup(|ui| ui.set_locale(Locale::CHINESE))
        .run(move |ui| notes.show(ui))
}
```

### 1.1 `App`：窗口和启动

`App::new(标题)` → 链式设置 → `.run(每帧的函数)`。`run` 一直运行到窗口关闭。`setup` 只在第一帧之前执行一次，适合载入字体、设置语言、深浅色、强调色。

不写时的默认值：窗口 1180×760，可以改变大小；壁纸是会动的场景 `Scene::Mesh`（它让窗口一直重画，想省电就换成图片、纯色，或 `Background::default().speed(0.0)`）；`Scheme::Auto`；强调色 `0x0A84FF`。

```text
── App  // Settings for the window. Start here: A window at rest does not call your code. Work on another thread wakes it when it has news.
App::new(title: impl Into<String>)
.size(w: f32, h: f32)  // Initial size in logical pixels.
.min_size(w: f32, h: f32)  // How small the user can make the window. Without this it is 420 x 320, or the initial size if that is smaller.
.max_size(w: f32, h: f32)  // How large the user can make the window. Without this there is no limit. It counts for more than `min_size`.
.position(x: f32, y: f32)  // Where the window opens, in logical pixels from the top left corner of the main screen. A place that is on no screen, perhaps because one was unplugged, is left to the system, as it is without this.
.background(b: Background)
.scheme(s: Scheme)
.accent(c: Color)
.accent_from_background()  // Take the accent colour from the wallpaper.
.frameless()  // Hide the system title bar. Draw your own with `TitleBar`.
.resizable(on: bool)
.low_power()  // Prefer the integrated graphics card to save battery.
.start_hidden()  // Start without showing the window, for a program that starts with the system and waits in the `Tray`. Show it with `Ui::show_window`. Before that, the graphics card is not used.
.always_on_top(on: bool)  // Keep the window above all others from the beginning. `Ui::set_always_on_top` changes it later, and `TitleBar::pin_button` leaves it to the user.
.skip_taskbar(on: bool)  // Do not show the window on the taskbar, for a small tool that is reached in another way, such as a `Tray`. Windows only.
.background_release(r: BackgroundRelease)  // What a hidden window gives back, and when. Without this it is `BackgroundRelease::Full` after 8 seconds.
.minimized_release(r: BackgroundRelease)  // The same for a minimised window: `BackgroundRelease::Light` after 20 seconds unless you say something else. One that is on another virtual desktop goes by this as well, but gives back no more than `Light` would, and not before a minute has passed.
.icon(img: Image)  // Picture of the window in its title bar and on the taskbar, and of the `Tray` unless that has its own.
.intro(i: impl Into<Intro>)  // Play an opening over the interface when the window appears. The name of the program is enough, and `Intro` has everything that can be changed. Without this there is none, and it costs nothing.
.setup(f: impl FnOnce(&mut Ui) + 'static)  // Runs once before the first frame: load fonts, change the theme.
.run(ui: impl FnMut(&mut Ui) + 'static) -> Result<(), Error>  // Open the window and call `ui` for every frame until it is closed.
```

`Error` 不在 prelude 里，写 `synex_ui::Error`（其中的 `GpuError` 写 `synex_ui::GpuError`）：

```text
── Error  （synex_ui::Error）  // Why the app could not run.
enum Error {
    EventLoop(winit::error::EventLoopError),
    Window(winit::error::OsError),
    Surface(wgpu::CreateSurfaceError),
    Gpu(GpuError),
    Unsupported,  // The graphics card cannot draw to this window.
}
实现: Display Error
```

`GpuError` 有两种：`Adapter(..)` 没有可用的显卡，`Device(..)` 打不开显卡。两种错误都能直接用 `{}` 显示。

### 1.2 `Intro`：启动动画

可选。不调用就不会运行：不多占内存，不影响启动，只是程序文件会大 0.25 MB 左右。调用后，程序启动时先播放动画：文字一个个出现，融合成一滴水，水滴变成一种造型，然后光环散开，露出界面。

**默认用法，一行：**

```rust,no_run
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    App::new("笔记").intro("Notes").run(|ui| ui.label("欢迎"))
}
```

**改参数：** 把文字换成 `Intro::new(..)`，只写想改的，其余用默认值。颜色不写时，由结尾和粒子自带的配色决定。

```rust
use synex_ui::prelude::*;

fn opening() -> Intro {
    Intro::new("Notes")
        .ending(Ending::Bloom)
        .particles(Particles::Petals)
        .particle_amount(1.5)
        .color(Color::hex(0xFFF3E0))
        .font("Georgia")
        .speed(1.4)
        .timing(IntroTiming { read: 0.8, ..Default::default() })
}
```

| 结尾 `Ending` | 样子 | 粒子 `Particles` | 样子 |
|---|---|---|---|
| `Snowflake`（默认） | 结晶成雪花 | `Snow`（默认） | 雪 |
| `Drop` | 保持水滴，然后散开 | `Petals` | 翻转着飘落的花瓣 |
| `Plain` | 不变形，文字直接散开 | `Rain` | 雨丝 |
| `Bloom` | 花瓣一层层绽放 | `Embers` | 从下面升起的火星 |
| `Nova` | 收成一个亮点，然后爆开 | `Fireflies` | 一明一暗的萤火虫 |
| `Ripple` | 落进水里，下面的界面随波起伏 | `Stars` | 星空，偶尔有流星 |
| `Planet` | 带光环的行星 | `None` | 没有 |
| `Ink` | 宣纸上晕开的墨，背景是浅色 | | |

任何结尾都能搭配任何粒子。用 `cargo run --release --example intro` 逐个预览、调参数，还能复制对应的代码。

**自己的造型：** 三种办法，从简单到自由，都不用改库的源码。粒子也一样。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, logo: Image) {
    // 1. 图标：一段 SVG 路径，适合单色的标志。
    let icon = Ending::icon(Icon::fill("M12 2l3 7h7l-6 4 2 7-6-4-6 4 2-7-6-4h7z"));
    // 2. 图片：透明的地方不算造型。
    let picture = Ending::image(logo);
    // 3. 着色器：返回到边缘的距离，里面是负数。这是一个慢慢转的圆角方块。
    let square = Ending::shader("
        fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
            let q = abs(intro_turn(p, time)) - vec2f(0.34 * grow);
            return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - 0.06;
        }
        fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
            return vec4f(mix(intro_shape_color(), intro_glow_color(), 0.5 + p.y), 1.0);
        }
    ");
    // 自己的粒子：每一帧问一次每个粒子在哪里。p 里是这个粒子固定的随机数，都在 0 到 1 之间。
    let bubbles = Particles::custom(|p, time| {
        let y = 1.0 - (p.y + time * (0.05 + 0.1 * p.depth)).fract();
        Particle::at(p.x, y).size(4.0 + 10.0 * p.depth).alpha(0.3)
    });
    for (name, ending) in [("图标", icon), ("图片", picture), ("着色器", square)] {
        if ui.button(name).clicked() {
            // 启动以外的时候也能播放。
            ui.play_intro(Intro::new("Notes").ending(ending).particles(bubbles.clone()));
        }
    }
}
```

`Particles::icon(..)`、`Particles::image(..)` 让图标或图片飘落，后面加 `.motion(..)` 可以自己决定怎么动。`custom` 和 `motion` 里的函数每帧对每个粒子执行一次，不要在里面做慢的事。

**着色器的约定**（语言是 WGSL）：

```wgsl
// 必须有。p 到边缘的距离，里面是负数。p 从窗口中心量起，y 向下，1 是一个字高；
// 水滴的半径是 0.36，造型到 0.9 左右好看。grow 在成形时从 0 到 1，time 是成形开始后的秒数。
fn shape(p: vec2f, grow: f32, time: f32) -> f32
// 可以不写。里面的颜色，d 是到边缘的距离。不写就用 shape_color，上亮下暗。
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f
// 可以不写。加在上面、可以比造型大的东西。颜色要先乘以透明度；透明度写 0 就是光。
fn light(p: vec2f, grow: f32, time: f32) -> vec4f
```

水滴怎样过渡到造型由库负责。可以直接用这些函数：

| 函数 | 作用 |
|---|---|
| `intro_union(a, b, k)` | 两个形状柔和地连成一个，`k` 是接缝的宽度 |
| `intro_line(p, a, b, ra, rb)` | 圆头的线，两端粗细分别是 `ra`、`rb` |
| `intro_turn(p, 角度)` | 绕中心转动 |
| `intro_random(p)` `intro_noise(p)` `intro_cloud(p)` | 随机数、柔和的起伏、云，都在 0 到 1 之间 |
| `intro_leave()` | 离场时从 0 到 1 |
| `intro_screen()` | 窗口右下角的坐标 |
| `intro_text_color()` `intro_shape_color()` `intro_glow_color()` | `Intro` 里设置的颜色 |

自己的函数和常量不要用 `i_` 开头。更完整的例子（一个齿轮）见 `examples/intro/app.rs`。

要点：

- **界面从第一帧就在动画下面正常运行**，可以趁这段时间载入数据。程序启动时它一开始就在暗幕后面，不会先亮一下再变暗。`ui.intro_playing()` 告诉你是否还在播放。动画期间界面收不到鼠标和键盘；光环一散开就能用了，不用等到完全结束。
- 点击、触摸或按 Esc 跳过，0.3 秒淡出，这一下不会点到下面的按钮。程序自己跳过用 `ui.skip_intro()`。
- 系统或程序要求减少动态效果时，只有文字淡入淡出，约 2.4 秒，没有粒子。
- 出任何错都直接进入界面，原因写进日志（`log` 库）。着色器写错了会指出是第几行。
- 播完或跳过后，它占用的内存和显存全部释放。
- 默认约 8 秒；`.speed(1.5)` 约 5 秒。`Intro::duration(字数)` 返回两个秒数：界面可以用的时间，和完全结束的时间。
- 文字最多 24 个字符，任何语言都行；文字是空的就不播放。窗口小或文字长，字会自动缩小。
- 不想要光环：`.ring(Color::TRANSPARENT)`。

```text
── Intro  // Settings for an opening. Pass it to `App::intro`, or to `Ui::play_intro` at any other time. What you do not set has a default, and colours come from the `Ending` and the `Particles`.
Intro::new(text: impl Into<String>)  // `text` can have up to 24 characters in any language.
.ending(e: Ending)  // What the letters turn into.
.particles(p: Particles)  // What passes by in the background.
.font(name: impl Into<String>)  // Name of an installed font. Without it, or if it is not there: Jost, Century Gothic, Segoe UI or what the system has.
.font_data(data: impl AsRef<[u8]>)  // A font file (TTF, OTF) that comes with your program: `include_bytes!("my.ttf")`.
.weight(w: u16)  // From 100, thin, to 900, black. 500 by default.
.size(px: f32)  // Largest size of the font in logical pixels, 230 by default. It gets smaller by itself in a small window.
.fit(part: f32)  // How much of the width of the window the text may take, 0.78 by default.
.rise_from(ems: f32)  // How far below their place the letters start, in font sizes. Negative is above.
.color(c: Color)  // Colour of the letters.
.shape_color(c: Color)  // Colour of the drop and of what it turns into.
.glow(c: Color)  // Colour of the glow, and the second colour of some endings.
.glow_strength(k: f32)  // 1 by default, 0 for no glow around the letters.
.ring(c: Color)  // Colour of the ring that opens the view on the interface.
.tint(c: Color)  // Colour of the veil over the interface.
.dim(k: f32)  // How much the veil covers, from 0 to 1.
.particle_color(c: Color)
.particle_amount(times: f32)  // How many there are: 1 by default, 2 is twice as many, 0 is none.
.particle_size(times: f32)
.particle_speed(times: f32)
.wind(times: f32)  // Sideways wind: 1 by default, negative to the left.
.arms(n: u32)  // Arms of the `Ending::Snowflake`, 6 by default.
.speed(times: f32)  // How fast everything goes. 1 takes about 8 seconds.
.timing(t: IntroTiming)  // How long each part takes.
.duration(letters: usize) -> (f32, f32)  // Seconds until the interface can be used, and until the opening is over, for a name of so many letters.
可由这些类型转换（From）: &str, String
实现: Clone PartialEq

── IntroTiming  // How long each part of an `Intro` takes in seconds, in the order in which they happen. What comes after a part moves along with it.
struct IntroTiming {
    dim: f32,  // The interface gets dark. When a program starts with it, it is dark from the first frame.
    first_delay: f32,  // Until the first letter appears.
    first_in: f32,  // The first letter fades in.
    first_hold: f32,  // It rests in the middle.
    slide: f32,  // It moves to its place.
    rise_delay: f32,  // From the start of that until the other letters rise.
    rise: f32,  // How long each of them rises.
    stagger: f32,  // Between one letter and the next. Less for long names.
    read: f32,  // The whole name can be read.
    gather: f32,  // The letters flow together.
    drop: f32,  // The drop swings.
    form: f32,  // The drop turns into the `Ending`. Some take longer: `Ending::Bloom`, `Ending::Ripple` and `Ending::Ink` about 1.6 times this, `Ending::Planet` twice.
    show: f32,  // The ending rests.
    out: f32,  // Everything leaves and the interface appears.
}
实现: Copy Clone Default PartialEq

── Ending  // What the drop turns into at the end of an `Intro`.
enum Ending {
    Snowflake,  // It freezes into a snowflake.
    Drop,  // It stays a drop and falls apart.
    Plain,  // The letters do not flow together at all, they just fade.
    Bloom,  // A bud whose petals turn open, one ring after the other, until the wind takes them.
    Nova,  // It falls into one bright point, and after a moment of rest the point bursts.
    Ripple,  // It falls into still water. A crown stands up, and waves run over the interface.
    Planet,  // It starts to spin and becomes a planet, and grains form its rings.
    Ink,  // Ink on paper: it unrolls into clouds that dissolve.
    Own(OwnEnding),  // Something of your own, see `Ending::icon`, `Ending::image` and `Ending::shader`.
}
Ending::ALL: [Ending; 8]  // All that are built in.
.name() -> &'static str
Ending::icon(icon: Icon) -> Ending  // The drop takes the shape of an icon, for example your logo as `Icon::fill("M12 2l3 7h7l-6 4 2 7-6-4-6 4 2-7-6-4h7z")`.
Ending::image(img: Image) -> Ending  // The drop takes the shape of a picture and then its colours. What is transparent in the picture is not part of the shape.
Ending::shader(wgsl: Text) -> Ending  // A shape of your own as a piece of [WGSL](https://www.w3.org/TR/WGSL/). It has to have `p` is measured from the middle of the window, y points down, and 1 is the size of the font, or more when a long name makes the font small. The drop has a radius of 0.36, and shapes up to 0.9 look good. `grow` goes from 0 to 1 while the shape forms, `time` counts the seconds since it began. The way from the drop to the shape is made for you. It may also have one or both of these: These are there to help: `intro_union(a, b, k)` joins two shapes softly, `intro_line(p, a, b, ra, rb)` is a line with round ends, `intro_turn(p, angle)` turns a point, `intro_random(p)`, `intro_noise(p)` and `intro_cloud(p)` are numbers from 0 to 1, `intro_leave()` goes from 0 to 1 while everything leaves, `intro_screen()` is the corner of the window, and `intro_text_color()`, `intro_shape_color()` and `intro_glow_color()` are the colours of the `Intro`. Names that start with `i_` are taken. When there is a mistake in it, the log says where, and the interface appears without an opening.
实现: Clone Default PartialEq

── Particles  // What passes by in the background of an `Intro`. Every kind goes with every `Ending`.
enum Particles {
    None,
    Snow,
    Petals,  // They tumble down and show both sides.
    Rain,
    Embers,  // Glowing sparks that rise and die away.
    Fireflies,  // Lights that wander and breathe.
    Stars,  // A quiet sky with a falling star now and then.
    Own(OwnParticles),  // Something of your own, see `Particles::icon`, `Particles::image` and `Particles::custom`.
}
Particles::ALL: [Particles; 7]  // All that are built in.
.name() -> &'static str
Particles::icon(icon: Icon) -> Particles  // Icons that fall like leaves, in the `particle_color`.
Particles::image(img: Image) -> Particles  // Pictures that fall like leaves.
Particles::custom(motion: impl Fn(ParticleSeed, f32) -> Particle + Send + Sync + 'static) -> Particles  // Dots that move the way you say. `motion` is asked for every particle in every frame: it gets the numbers of the particle and the seconds that have passed.
.motion(motion: impl Fn(ParticleSeed, f32) -> Particle + Send + Sync + 'static) -> Particles  // Move icons or pictures the way you say. The kinds that are built in become dots.
实现: Clone Default PartialEq

── ParticleSeed  // Numbers from 0 to 1 that make each particle different. They stay the same all the time.
struct ParticleSeed {
    x: f32,  // Where it could start, in parts of the window.
    y: f32,
    depth: f32,  // How near it is. Those from 0.84 on are drawn in front of the letters.
    random: f32,
}
实现: Copy Clone PartialEq

── Particle  // One particle in one frame, see `Particles::custom`.
Particle::at(x: f32, y: f32)  // In parts of the window: 0, 0 is the top left corner and 1, 1 the bottom right one.
.size(px: f32)  // Diameter in logical pixels.
.stretch(times: f32)  // How many times longer than wide. Turn it with `angle`.
.angle(radians: f32)  // Clockwise, in radians.
.alpha(a: f32)
.soft(k: f32)  // How blurred the edge of a dot is, from 0 to 1.
.color(c: Color)  // Instead of the `particle_color`.
实现: Copy Clone PartialEq

── OwnEnding  （synex_ui::intro::OwnEnding）  // Made by `Ending::icon`, `Ending::image` and `Ending::shader`.
实现: Clone PartialEq

── OwnParticles  （synex_ui::intro::OwnParticles）  // Made by `Particles::icon`, `Particles::image` and `Particles::custom`.
实现: Clone PartialEq

ui.play_intro(i: impl Into<crate::intro::Intro>)  // Play an opening now, for example to show it again. When the program starts, `App::intro` is simpler. Call it once, not in every frame.
ui.skip_intro()  // Let the opening fade out, as a click does.
ui.intro_playing() -> bool  // An opening is there, or is about to start. It is over in the frame in which this is `false` again.
```

## 2. 每一帧发生什么（最重要的一章）

1. 你的函数从头到尾执行一遍，每个组件往树上加一个节点。
2. 布局，然后绘制。
3. 有东西在动就马上画下一帧；全部静止后**停止执行你的函数**，直到有输入，或者有人要求重画。

由此得出必须遵守的规则：

- **数据归你。** 组件通过 `&mut` 直接改你的变量，没有消息、回调、`setState`。变量必须放在帧函数之外（结构体字段，或者被 `move` 进闭包的变量）；写在帧函数里面的 `let mut` 每帧都会重置。
- **结果当场就有。** `if ui.button("保存").clicked() { … }`。`Response` 描述的是用户对**上一帧画面**做了什么。
- **不要阻塞。** 读大文件、联网、长时间计算都放到别的线程，完成后用 [`Waker`](#5-重绘时间后台线程) 叫醒窗口。
- **动画、焦点、滚动位置、菜单是否打开由库记住**，存放在组件的 id 下面，所以 id 必须稳定（2.2）。
- **条件写法就是显示和隐藏：** `if self.logged_in { … }`。要带动画出现和消失，用 `ui.collapse(..)`、`TabView` 或 `ui.presence(..)`。弹窗、抽屉、气泡（`Dialog`、`Alert`、`Sheet`、`Popover`）要**每一帧都调用 `show`**，由 `open: &mut bool` 控制；放进 `if open` 里就没有关闭动画了。

### 2.1 `Response`：组件发生了什么

几乎每个组件的 `show` 都返回它。最常用的三个：`clicked()`（按钮类）、`changed()`（带 `&mut 值` 的组件，用户在这一帧改了值）、`hovered()`。同名的字段和方法意思一样。

```text
── Response  // What happened to a widget since the last frame.
struct Response {
    id: Id,
    rect: Rect,  // Where the widget was drawn last frame. Empty the first time it appears.
    hovered: bool,  // The pointer is over it and nothing covers it.
    pressed: bool,  // Held down by the pointer or the keyboard. However short a press is, this is set in at least one frame.
    press_started: bool,  // The press began in this frame.
    clicked: bool,
    double_clicked: bool,
    secondary_clicked: bool,
    drag_started: bool,
    dragged: bool,
    drag_stopped: bool,
    drag_delta: Vec2,  // Pointer movement in this frame while dragging.
    pointer: Option<Vec2>,  // Pointer position in the same coordinates as `rect`.
    focused: bool,
    focus_visible: bool,  // Focused through the keyboard, so a focus ring should be shown.
    changed: bool,  // The value the widget edits was changed by the user in this frame.
    enabled: bool,
}
.clicked() -> bool
.double_clicked() -> bool
.secondary_clicked() -> bool
.hovered() -> bool
.changed() -> bool
.union(o: &Response) -> Response  // Combine two parts of one widget. Its place, id and pointer stay those of the first part.
.context_menu<R>(ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response  // A menu for a right click on the widget, the menu key or Shift+F10.
.tooltip(ui, text: Text) -> Response  // Explain the widget when the pointer rests on it.
实现: Copy Clone
```

返回类型不是 `Response` 的组件（`TextResponse`、`ListResponse`、`TabsResponse`、`ChipResponse`…）都在各自的小节里列出，其中的 `response` 字段就是普通的 `Response`。

### 2.2 id：谁是谁

- 组件的 id 由它的标签（或种类）加上所在的作用域算出来。同一作用域里重复的标签会按出现的顺序自动区分。
- **循环里一律用 `ui.push_id(条目自己的键, |ui| …)`**。键要用数据本身的编号，不要用下标；否则删除一行之后，动画和焦点会跑到别的行上。
- 标签会变化的组件（例如 `format!("已选 {n} 项")` 的按钮），用 `.id(Id::new("固定的名字"))` 固定身份，否则标签一变就被当成新组件，动画会断。
- 需要从别处找到某个组件（取位置、设焦点、滚动过去）时，也给它固定的 id。

```rust
use synex_ui::prelude::*;

struct Task { id: u64, name: String, done: bool }

fn build(ui: &mut Ui, tasks: &mut [Task]) {
    for task in tasks {
        ui.push_id(task.id, |ui| {
            ui.checkbox(task.name.as_str(), &mut task.done);
        });
    }
    let done = 3;
    if Button::new(format!("清除 {done} 项")).id(Id::new("clear")).show(ui).clicked() { /* … */ }
}
```

```text
── Id  // Identifies one widget across frames. Built by hashing a label or key together with the id of the parent, so equal labels in different places do not clash.
struct Id(u64);
Id::ROOT: Id = Id(0x5359_4e45_585f_5549)
Id::new(key: impl Hash) -> Id
.with(key: impl Hash) -> Id  // A child id: `id.with("thumb")`.
实现: Copy Clone PartialEq Eq Hash PartialOrd Ord

ui.make_id(key: impl Hash) -> Id  // An id for a widget: `key` combined with the enclosing scope. Equal keys in one scope get distinct ids in the order they appear.
ui.push_id<R>(key: impl Hash, f: impl FnOnce(&mut Ui) -> R) -> R  // Give everything inside its own namespace. Use this in loops, with a key that stays with the item, so state follows items that are moved or removed.
ui.with_scope<R>(id: Id, f: impl FnOnce(&mut Ui) -> R) -> R  // Like `Ui::push_id`, with an id that already exists.
```

### 2.3 闭包和借用

- 容器都接收 `|ui| { … }`，闭包里用的是**里面那个 `ui`**。闭包的返回值会原样传出来：`let clicked = ui.row(|ui| ui.button("好").clicked());`
- 遍历集合时不能同时修改它：先记下要做的事，循环之后再做（见第 1 章的 `remove`）。
- 同一个闭包里要改 `self` 的两个字段没有问题；如果同时调用 `self.method()` 就会借用冲突，把方法改成接收字段的普通函数。
- `.danger(ui)`、`Tone::color(ui)`、`StatusKind::color(ui)` 只是读取主题：`Button::new("删除").danger(ui).show(ui)`。

### 2.4 停用一部分界面

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, busy: bool, name: &mut String) {
    ui.disabled(busy, |ui| {
        ui.text_field("名字", name);
        ui.button("提交");
    });
}
```

```text
ui.disabled<R>(disabled: bool, f: impl FnOnce(&mut Ui) -> R) -> R  // Run `f` with everything inside switched off and faded.
ui.is_enabled() -> bool
```

## 3. 布局

### 3.1 容器

| 写法 | 效果 |
|---|---|
| `ui.row(\|ui\| …)` / `row()` | 横排，垂直居中，间距 10 |
| `ui.column(\|ui\| …)` / `column()` | 竖排，子项撑满宽度，间距 10 |
| `stack()` | 叠在一起，每个都占满整个盒子 |
| `ui.grid(3, \|ui\| …)` / `grid(3)` | 三列等宽，间距 12 |
| `grid_fit(280.0)` | 自适应列数，每列至少 280 宽 |
| `ui.centered(\|ui\| …)` | 放在剩余空间的正中间 |
| `Panel::new()` | 大块玻璃，内边距 24，间距 14，竖排 |
| `Panel::card()` / `ui.card(..)` | 面板上的小块玻璃，内边距 16，间距 10，竖排 |
| `Well::new()` | 面板里没有玻璃、颜色略深的凹槽，内边距 14，间距 10 |
| `ScrollArea::vertical()` | 可以滚动的区域，见 [21.8](#218-scrollarea滚动区域) |

`row()`、`column()` 是自由函数，返回 `Container`，可以接着写布局方法：`row().gap(16.0).justify(Justify::SpaceBetween).show(ui, |ui| …)`。`ui.row(..)` 是不需要调整时的简写。

### 3.2 必须知道的规则

- 单位都是**逻辑像素**，与屏幕缩放无关。`Len` 有三种：`Px`（直接写 `120.0`）、`Len::Pct(0.5)`（父容器的一半）、`Len::Auto`；`Len::FULL` 是 100%。
- **“占满剩下的地方”用 `.grow(1.0)`**，它同时允许自己缩到比内容小。`.fill()` 等于宽高都是 100%，用在窗口最外层。
- 横排里把后面的东西推到最右边：中间放 `ui.spacer()`。前提是这一行本身有多余的宽度；放在竖排里的行会自动撑满宽度。
- 多个栏目平分宽度时，写 `.grow(1.0).width(0.0)`，这样宽度不受内容影响。
- 竖排里要让某一块滚动，它的每一层父容器都要有确定的高度：最外层 `.fill()`，中间 `.grow(1.0).min_height(0.0)`，里面 `ScrollArea::vertical().fill()`。
- 竖排会把子项拉满宽度，按钮也一样。要保持按钮自己的宽度，放进 `ui.row(..)`，或加 `.align_self(Align::Start)`。
- 固定宽度的栏不想被挤窄：`.shrink(0.0)`。
- 文字默认自动换行。放在横排里又很长的文字，给它 `Label::new(..).grow(1.0).show(ui)`；只要一行就加 `.ellipsis()`。
- 横排默认垂直居中；带标签的输入框和按钮放在一行时用 `.align(Align::End)`；各栏一样高用 `.align(Align::Stretch)`。

典型的程序骨架：顶栏、侧栏、可以滚动的内容。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, place: &mut usize) {
    column().fill().gap(0.0).align(Align::Stretch).show(ui, |ui| {
        TitleBar::new("我的程序").show(ui);
        row().grow(1.0).min_height(0.0).padding(16.0).gap(16.0).align(Align::Stretch).show(ui, |ui| {
            Sidebar::new().show(ui, place, |s| {
                s.item(icons::HOME, "首页");
                s.item(icons::SETTINGS, "设置");
            });
            ScrollArea::vertical().grow(1.0).height(Len::FULL).show(ui, |ui| {
                grid_fit(260.0).gap(16.0).show(ui, |ui| {
                    for i in 0..12 {
                        ui.push_id(i, |ui| Panel::new().show(ui, |ui| ui.subheading(format!("卡片 {i}"))));
                    }
                });
            });
        });
    });
}
```

### 3.3 布局方法（全部）

`Style` 和所有标着“+ 布局方法”的组件都有这些方法（来自 trait `Styled`）。注意 `gap_xy` 和 `reverse` 只在 `Style` 上有；组件要用时写 `.styled(|s| s.gap_xy(8.0, 4.0))`。

有些组件的大小由内容或自己的尺寸方法决定，`.width(..)` 和 `.height(..)` 对它们不起作用：`ProgressRing`、`Spinner`、`LiquidGauge`、`Avatar`（用 `.size(..)`）、`AvatarGroup`（用 `.avatar_size(..)`）、`Rating`（用 `.star_size(..)`）、`SpeedDial`（用 `.diameter(..)`）、`Waveform`（用 `.scale(..)`、`.bars(..)`）、`Dock`（用 `.tile_size(..)`）、`Button::icon_only`（用 `.control_height(..)`）、`ToggleButton::icon_only`（用 `.control_size(..)`）、`Badge`、`Breadcrumb`、`PageDots`、`Pagination`、`Toolbar`、`LiquidToolbar`。

```text
── Styled  // Layout modifiers shared by every widget and container, so that `Button::new("OK").width(120.0)` and `Panel::new().width(120.0)` read the same.
fn style_mut(&mut self) -> &mut Style  // 自己的组件实现 Styled 时只需要写这一个
.styled(f: impl FnOnce(Style) -> Style)
.material(m: impl Into<Material>)
.gap(v: f32)
.padding(e: impl Into<Edges>)
.margin(e: impl Into<Edges>)
.width(v: impl Into<Len>)
.height(v: impl Into<Len>)
.size(w: impl Into<Len>, h: impl Into<Len>)
.fill()
.min_width(v: impl Into<Len>)
.min_height(v: impl Into<Len>)
.max_width(v: impl Into<Len>)
.max_height(v: impl Into<Len>)
.grow(v: f32)
.shrink(v: f32)
.align(a: Align)
.justify(j: Justify)
.align_self(a: Align)
.justify_self(a: Align)
.wrap()
.col_span(n: usize)
.row_span(n: usize)
.aspect(r: f32)
.absolute(left: Option<f32>, top: Option<f32>, right: Option<f32>, bottom: Option<f32>)

── Len  // A length along one axis.
enum Len {
    Px(f32),  // Logical pixels. An infinite width or height takes all the room there is.
    Pct(f32),  // Fraction of the parent, 0..=1.
    Auto,  // Decided by content and the parent.
}
Len::FULL: Len = Len::Pct(1.0)
可由这些类型转换（From）: f32
实现: Copy Clone PartialEq

── Align  // Placement across the main axis (`align-items`).
enum Align { Start, Center, End, Stretch, Baseline }
实现: Copy Clone Default PartialEq Eq

── Justify  // Placement along the main axis (`justify-content`).
enum Justify { Start, Center, End, SpaceBetween, SpaceAround, SpaceEvenly }
实现: Copy Clone Default PartialEq Eq
```

`Style` 用在 `Container::new(style)`、`Node::new(id, style)` 和 `.content(|s| …)` 里：

```text
── Style  // How a node sizes itself and arranges its children.
.material(m: impl Into<Material>)  // What a widget is made of, and everything in it: see `Styled::material`. For a box that only arranges things it counts for what is in it.
Style::row()  // Children run left to right, centred vertically.
Style::column()  // Children run top to bottom and fill the width.
Style::stack()  // Children lie on top of each other, each filling the box.
Style::grid(columns: usize)  // `columns` equal columns.
Style::grid_fit(min_column: f32)  // As many equal columns as fit, each at least `min_column` wide. Fewer children than that share the whole width. A child that spans more columns than there are takes all of them.
Style::grid_columns(columns: &[Len])  // Columns with explicit widths: `Px` is fixed, `Pct(n)` takes `n` shares of the free space, `Auto` follows the content.
.gap(v: f32)
.gap_xy(x: f32, y: f32)
.padding(e: impl Into<Edges>)
.margin(e: impl Into<Edges>)
.width(v: impl Into<Len>)
.height(v: impl Into<Len>)
.size(w: impl Into<Len>, h: impl Into<Len>)
.fill()
.min_width(v: impl Into<Len>)
.min_height(v: impl Into<Len>)
.max_width(v: impl Into<Len>)
.max_height(v: impl Into<Len>)
.grow(v: f32)  // Share of the free space to take. Also lets the node shrink below its content, which is what "fill the rest" nearly always means.
.shrink(v: f32)
.align(a: Align)
.justify(j: Justify)
.align_self(a: Align)
.justify_self(a: Align)  // Horizontal placement inside a grid or stack cell.
.wrap()
.col_span(n: usize)  // Let a grid child cover several columns.
.row_span(n: usize)
.aspect(ratio: f32)  // Width divided by height.
.absolute(left: Option<f32>, top: Option<f32>, right: Option<f32>, bottom: Option<f32>)  // Take the node out of the flow; `None` leaves that side free.
.reverse()  // Reverse the main axis.
实现: Clone Default PartialEq
```

### 3.4 容器的全部方法

```text
── Container  // An invisible box that arranges its children.
Container::new(style: Style)
.id(id: Id)
.glide()  // Glide to the new place when the layout changes. Give it a stable id.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法

── Panel  // A sheet of liquid glass. `Panel::new` makes a large surface that sits on the wallpaper, `Panel::card` a smaller one that sits on a panel and bends it in turn.
Panel::new()
Panel::card()
.glass(g: Glass)  // Use your own material.
.radius(r: impl Into<Radii>)
.tint(c: Color)  // Colour the glass; the alpha is the strength.
.horizontal()  // Arrange the children in a row instead of a column.
.id(id: Id)
.hover_lift()  // Rise slightly towards the pointer.
.appear(delay: f32)  // Condense out of the wallpaper when first shown, `delay` seconds late. Use growing delays to let several panels arrive one after another.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法
实现: Default

── Well  // A quiet box without glass, for grouping things inside a panel.
Well::new()
.radius(r: f32)
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法
实现: Default

row() -> Container  // Children side by side, 10 px apart. Like every gap and padding that a widget brings along, it grows with `Theme::scaled`; one of your own is taken as it is.
column() -> Container  // Children below each other, 10 px apart.
stack() -> Container  // Children on top of each other.
grid(columns: usize) -> Container  // Equal columns.
grid_fit(min: f32) -> Container  // As many equal columns as fit, each at least `min` wide.

ui.row<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // Children side by side, vertically centred.
ui.column<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // Children below each other.
ui.grid<R>(columns: usize, f: impl FnOnce(&mut Ui) -> R) -> R  // Equal columns.
ui.panel<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // A large glass surface on the wallpaper.
ui.card<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // A smaller glass surface on a panel.
ui.centered<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // Put something in the middle of the free space.
ui.separator()  // A thin line between groups: horizontal in a column, vertical in a row.
ui.separator_with(label: Text)  // A thin line with a few quiet words in the middle, such as "or" between two ways to sign in. In a row the line is upright.
ui.spacer()  // Width follows the content; an empty stretchable gap pushes things apart.
ui.space(px: f32)  // A fixed gap along both axes.
```

`ui.separator()` 在竖排里是横线，在横排里是竖线；`ui.separator_with("或")` 在线的中间写几个字。`ui.spacer()` 是会伸展的空白，`ui.space(8.0)` 是固定的空白。

`Panel` 的 `.appear(秒)` 让它第一次出现时从壁纸里凝结出来；几个面板依次写 `0.0`、`0.08`、`0.16` 就会先后入场。`.hover_lift()` 让它在指针下微微抬起。

## 4. 主题、颜色、玻璃

### 4.1 四层表面

层次固定为：壁纸 → 面板 → 卡片 → 控件 → 浮层。默认的材质是液态玻璃：每一块都会实时折射、模糊它下面的一切，包括下面的玻璃。换成别的材质见 [4.2](#42-material换材质)。

| 层 | 材质 | 用在 |
|---|---|---|
| 面板 | `theme.glass_panel` | `Panel::new()`、`Sidebar` |
| 卡片 | `theme.glass_card` | `Panel::card()`、`Accordion` |
| 控件 | `theme.glass_control` | 按钮、开关的滑块 |
| 浮层 | `theme.glass_overlay` | 菜单、弹窗、提示 |

- 一处界面最多三层玻璃，不要把卡片放进卡片。面板里要再分组，用 `Well` 或 `ui.separator()`。
- 重复几十次的小元素用半透明色块（`theme.fill`、`theme.well`），不用玻璃：好看，也省显卡。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    let glass = ui.theme().glass_panel.blur(4.0).refraction(80.0).dispersion(0.6);
    Panel::new().glass(glass).radius(32.0).show(ui, |ui| ui.label("更像水"));
}
```

```text
── Glass  // The material of one surface. `Material` sets those of all. Lengths are logical pixels. Every glass surface samples what was already drawn below it, bends it near the rim like a thick lens, blurs it, tints it, and adds a lit edge and a soft shadow.
struct Glass {
    blur: f32,  // Blur radius of the backdrop. 0 is perfectly clear.
    refraction: f32,  // How far the rim bends the backdrop. Negative values bend outwards.
    bezel: f32,  // Width of the curved rim.
    dispersion: f32,  // Colour fringing at the rim, 0..=1.
    tint: Color,  // Colour laid over the backdrop; its alpha is the strength.
    saturation: f32,  // 1 keeps the backdrop's saturation, higher is more vivid.
    brightness: f32,  // Added to the backdrop's brightness, -1..=1.
    rim: f32,  // Strength of the lit edge. On a `Body::Fill` it is a fine line, brightest at the top. Use 0 where you draw a line of your own around it: where both meet in a round corner, the light shows through between the pixels of the line, like beads.
    glow: f32,  // Strength of the soft light just inside the rim. On a `Body::Fill` it lies over the whole surface and fades downwards.
    shadow: f32,  // Shadow opacity, blur radius and downward offset.
    shadow_blur: f32,
    shadow_y: f32,
    legibility: f32,  // How firmly extreme brightness is held back so that text stays readable, 0..=1: bright areas get darker in dark mode, dark ones lighter in light mode.
    grain: f32,  // Strength of the fine grain of frosted glass, 0..=1.
    body: Body,  // What it shows: what is behind it, or colours of its own.
}
Glass::CLEAR: Glass  // Nearly transparent: the wallpaper stays sharp and only the rim bends it.
Glass::solid(c: Color) -> Glass  // A plain surface in one colour, without glass, light or shadow. Add what you like, for example `rim` for a fine line around it.
.fill(f: impl Into<Fill>)  // Show a colour or a gradient instead of what is behind.
.wash(f: impl Into<Fill>)  // Lay a colour or a gradient over what shows through.
.is_fill() -> bool  // Whether it does without what is behind it.
.tint(c: Color)
.blur(v: f32)
.refraction(v: f32)
.bezel(v: f32)
.dispersion(v: f32)
.saturation(v: f32)
.brightness(v: f32)
.grain(v: f32)
.rim(v: f32)
.glow(v: f32)
.shadow(alpha: f32, blur: f32, y: f32)  // Shadow opacity, blur radius and downward offset.
.legibility(v: f32)
.no_shadow()
.lerp(o: &Glass, t: f32) -> Glass
可由这些类型转换（From）: Glass, Color, Fill
实现: Copy Clone PartialEq

── Body  // What a surface shows inside its outline.
enum Body {
    Glass,  // What is behind it, bent and blurred.
    Wash(Fill),  // The same with a colour or a gradient laid over it, as strong as its alpha says.
    Fill(Fill),  // This colour or gradient instead. Nothing behind it is bent or blurred, which makes it by far the cheapest; where it is translucent, what is behind shows through as it is.
}
.fill() -> Option<Fill>  // The colours laid on, if any.
实现: Copy Clone Default PartialEq
```

### 4.2 `Material`：换材质

液态玻璃只是其中一种。**所有组件都能换材质**，可以换整个程序、换一块区域，也可以只换一个组件：

| 材质 | 样子 | 显卡开销 |
|---|---|---|
| `Material::LIQUID` | 液态玻璃（默认）：边缘弯曲背后的画面 | 最高 |
| `Material::FROSTED` | 毛玻璃：均匀柔和，带细颗粒，不弯曲 | 高 |
| `Material::CLEAR` | 纯净玻璃：几乎透明，只有边缘弯曲 | 低 |
| `Material::BLACK`、`WHITE` | 黑玻璃（浅色字）、白玻璃（深色字） | 最高 |
| `Material::tinted(颜色)` | 任意颜色的玻璃 | 最高 |
| `Material::CLEAN` | 干净的薄片：柔光加一圈细亮边，不看背后 | 几乎没有 |
| `Material::solid(颜色)` | 纯色 | 几乎没有 |
| `Material::gradient(颜色, 颜色, 角度)` | 渐变色 | 几乎没有 |
| `Material::glass(Glass)` | 自己调的玻璃 | 看参数 |

```rust
use synex_ui::prelude::*;

/// 交给 App::setup：整个程序
fn look(ui: &mut Ui) {
    ui.set_material(Material::FROSTED);
}

fn build(ui: &mut Ui) {
    // 一块区域，在里面打开的菜单和弹窗也跟着变
    ui.with_material(Material::BLACK, |ui| {
        ui.card(|ui| ui.button("黑玻璃"));
    });
    // 一个组件
    Button::new("保存").material(Color::hex(0x7C3AED)).show(ui);
    Panel::new().material(Material::gradient(Color::hex(0x1E3A8A), Color::hex(0x7C3AED), 0.8)).show(ui, |ui| ui.label("渐变"));
    // 在现成的材质上再调
    Panel::new().material(Material::FROSTED.tint(Color::hex(0x0EA5E9)).blur(1.5).shadow(0.5)).show(ui, |ui| ui.label("淡蓝毛玻璃"));
}
```

- 颜色和渐变可以直接当材质传：`ui.set_material(Color::hex(0x15171C))`。
- 颜色够浓的材质（黑、白玻璃、纯色、渐变，以及不透明度 0.5 以上的染色）自己决定上面用深色字还是浅色字；其余材质跟随界面的深浅。要自己定就用 `.scheme(Scheme::Dark)`。
- 换材质时会平滑过渡。想省内存、省显卡就用 `CLEAN`、`solid`、`gradient`：没有任何一块表面需要背后的画面时，模糊用的显存也不会分配。
- 没有 `.material()` 的零件（列表里的一行、菜单里的一项）放进 `ui.with_material(..)`，或者把材质给整个列表。

```text
── Material  // What surfaces are made of. Take one of the constants, or `solid`, `gradient` or `tinted`, and change what you like. It sets the glass of panels, cards, controls and overlays so that they go together and can be told from each other, and picks light or dark text where the material asks for it.
Material::LIQUID: Material = Material::of(Base::Liquid)  // Thick glass that bends what is behind it. This is what the library looks like by itself.
Material::FROSTED: Material = Material::of(Base::Frosted)  // Frosted glass: even and soft, with a fine grain, and without bending.
Material::CLEAR: Material = Material::of(Base::Clear)  // Clear glass, all but invisible except for its bent rim. Best over calm wallpapers.
Material::BLACK: Material  // Black glass with light text, whatever is behind it.
Material::WHITE: Material  // White glass with dark text, whatever is behind it.
Material::CLEAN: Material = Material::of(Base::Clean)  // A clean sheet with a soft sheen and a fine bright line around it. It does not look at what is behind, so it costs next to nothing: no blurring, and no memory for it.
Material::solid(c: Color) -> Material  // A plain colour. Cards and controls are a little lighter or darker, so that they show.
Material::gradient(from: Color, to: Color, angle: f32) -> Material  // A gradient; `angle` in radians: 0 runs left to right, `PI / 2` runs top to bottom.
Material::tinted(c: Color) -> Material  // Liquid glass in your own colour, as strong as its alpha says. A colour without transparency counts as half strong, or it would not be glass.
Material::glass(g: Glass) -> Material  // Your own glass on every surface, thinner on small ones.
.tint(c: Color)  // Colour it, as in `tinted`: `Material::FROSTED.tint(..)`.
.blur(times: f32)  // Blur more (above 1) or less.
.refraction(times: f32)  // Bend what is behind more (above 1) or less.
.rim(times: f32)  // A brighter (above 1) or fainter edge; 0 for none.
.glow(times: f32)  // More or less light on the surface; 0 for none.
.shadow(times: f32)  // Deeper or fainter shadows; 0 for none.
.grain(v: f32)  // Strength of the grain, 0..=1. Frosted glass has a little of it by itself.
.scheme(s: Scheme)  // Light or dark text on it. By itself, a material with a strong colour of its own takes what can be read on it, and the others follow the rest of the interface.
.is_plain() -> bool  // Whether it does without what is behind it, and with that without any blurring.
可由这些类型转换（From）: Color, Fill, Glass
实现: Copy Clone Default PartialEq

ui.set_material(m: impl Into<Material>)  // What all surfaces are made of: glass of several kinds, plain colours or gradients. Black, white and strongly coloured ones also decide between light and dark text.
ui.material() -> Material  // The material in use here.
ui.with_material<R>(m: impl Into<Material>, f: impl FnOnce(&mut Ui) -> R) -> R  // Build part of the interface from another material. Menus, dialogs and other things that are opened in there are made of it as well. For a single widget use `Styled::material`.
```

### 4.3 颜色和字体

颜色一律取自 `ui.theme()`，不要写死黑白：主题会随壁纸变深变浅。

- 文字：`text`、`text_secondary`、`text_tertiary`；带颜色的文字用 `theme.ink(theme.danger)`，它保证在玻璃上看得清。
- 色块：`fill`（和 `fill_hover`、`fill_pressed`）、`well`、`separator`、`accent`。强调色上面的文字用 `on_accent`。
- 字体：`caption`、`body`、`body_strong`、`title3`、`title2`、`title1`、`large_title`、`mono`。
- 组件上四个和颜色有关的词各有各的意思：按钮类组件的 `tinted` 给玻璃本身染色（`Panel`、`Glass`、`Material` 上做同一件事的叫 `tint`）；开关、滑块、星级这类控件的 `tint` 是被选中或已填充的部分；`color` 是画出来的东西（文字、图标、线条）；`tone` 是主题里的含义（成功、警告、危险）。整块区域换强调色用 `ui.with_accent(..)`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    let t = ui.theme();
    Label::new("错误 3 个").font(t.title3.clone()).color(t.ink(t.danger)).show(ui);
}
```

圆角、控件高度和其他细节也在主题里：

- `control_radius`：`None` 时按钮、分段选择、下拉框等是胶囊形；`Some(8.0)` 让它们全部变成 8 像素圆角。
- `glass_knob`：开关和滑块的旋钮用什么材质。`backdrop`：弹窗后面压暗、模糊的程度，0 是不变。`disabled_opacity`：停用的组件还看得见多少。

```text
── Theme
struct Theme {
    dark: f32,  // 1 for dark, 0 for light, in between while switching.
    accent: Color,
    on_accent: Color,  // Text and icons on top of the accent colour.
    danger: Color,
    warning: Color,
    success: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    fill: Color,  // Quiet fill for controls inside a panel, and its hover and pressed states.
    fill_hover: Color,
    fill_pressed: Color,
    well: Color,  // Recessed areas: tracks, wells, text fields.
    separator: Color,
    outline: Color,
    focus: Color,
    selection: Color,
    glass_panel: Glass,  // Large surfaces: panels and sidebars.
    glass_card: Glass,  // Surfaces inside a panel: cards and groups.
    glass_control: Glass,  // Small controls: buttons, thumbs, switches.
    glass_overlay: Glass,  // Menus, dialogs and everything floating on top.
    glass_knob: Option<Glass>,  // The knobs of switches and sliders. `None` for the white drops that turn into lenses when they are held.
    surface: Option<Color>,  // The colour of panels, where their material has one of its own.
    radius_sm: f32,
    radius_md: f32,
    radius_lg: f32,
    radius_xl: f32,
    control_height: f32,  // Height of a normal control.
    control_radius: Option<f32>,  // Corners of buttons, choices and other controls that are fully round while this is `None`.
    scale: f32,  // How large everything is compared to the design, see `Theme::scaled`. Widgets use it for what has no field of its own: icons, padding and rows.
    backdrop: f32,  // How much a dialog dims and blurs what is behind it: 1 is as designed, 0 not at all.
    disabled_opacity: f32,  // How much of a disabled widget can still be seen, 0..=1.
    caption: TextStyle,
    body: TextStyle,
    body_strong: TextStyle,
    title3: TextStyle,
    title2: TextStyle,
    title1: TextStyle,
    large_title: TextStyle,
    mono: TextStyle,
}
Theme::DEFAULT_ACCENT: Color = Color::hex(0x0A84FF)
Theme::dark(accent: Color) -> Theme
Theme::light(accent: Color) -> Theme
.ink(c: Color) -> Color  // A colour such as `danger` made readable as words or small icons on glass: lighter in dark mode, darker in light mode.
Theme::lerp(a: &Theme, b: &Theme, t: f32) -> Theme  // Blend two themes; used to fade between light and dark.
.glass_density(d: f32) -> Theme  // Make all glass clearer (towards 0) or milkier (towards 1). 0.5 is as designed.
.is_dark() -> bool
.control_corners() -> Radii  // Corners of controls: fully round, or as `control_radius` says.
.text_on(g: &Glass) -> Color  // The colour for words on something of this material.
.map_glass(f: impl Fn(Glass) -> Glass) -> Theme  // Change the materials of all surfaces at once.
.scaled(k: f32) -> Theme  // Everything larger or smaller: text, controls, icons, their padding and corners. 1 is as designed; about 0.85 suits dense tools.
实现: Clone PartialEq

── Scheme  // Which colour scheme to use.
enum Scheme {
    Auto,  // Follow the wallpaper: light text on dark images, dark text on bright ones.
    Light,
    Dark,
}
实现: Copy Clone Default PartialEq Eq

── Quality  // Glass quality, for weaker graphics hardware.
enum Quality {
    High,  // Every glass surface refracts what is below it.
    Balanced,  // Panels and larger overlays refract. Glass less than 64 pixels high or wide that lies on other glass or in an overlay is drawn flat.
}
实现: Copy Clone Default PartialEq Eq

── Color
struct Color {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}
Color::TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0)
Color::WHITE: Color = Color::rgb(1.0, 1.0, 1.0)
Color::BLACK: Color = Color::rgb(0.0, 0.0, 0.0)
Color::rgb(r: f32, g: f32, b: f32)
Color::rgba(r: f32, g: f32, b: f32, a: f32)
Color::hex(v: u32)  // `Color::hex(0x0A84FF)`
Color::white(a: f32)
Color::black(a: f32)
Color::parse_hex(s: &str) -> Option<Self>  // Parses `#rgb`, `#rrggbb` and `#rrggbbaa`; the `#` is optional.
.to_hex() -> String  // `#RRGGBB`, plus `AA` when not opaque.
.to_u8() -> [u8; 4]
.to_array() -> [f32; 4]
.with_alpha(a: f32)
.fade(k: f32)  // Multiply the current alpha.
.lerp(o: Color, t: f32) -> Color
.lighten(t: f32) -> Color
.darken(t: f32) -> Color
.luminance() -> f32  // WCAG relative luminance (linear light), 0 black to 1 white.
.contrast(o: Color) -> f32  // WCAG contrast ratio, 1 to 21.
.over(below: Color) -> Color  // What it looks like on top of another colour.
.on_color() -> Color  // Black or white, whichever reads better on top of this colour. White wins close calls, which is what people expect on saturated accents.
Color::from_hsv(h: f32, s: f32, v: f32) -> Color  // Hue 0..360, saturation and value 0..=1.
.to_hsv() -> (f32, f32, f32)
可由这些类型转换（From）: Color
实现: Copy Clone Default PartialEq

── Fill  // A solid colour or a two-stop linear gradient.
enum Fill {
    Solid(Color),
    Linear { from: Color, to: Color, angle: f32 },  // `angle` in radians: 0 runs left to right, `PI / 2` runs top to bottom.
}
Fill::vertical(from: Color, to: Color)
Fill::horizontal(from: Color, to: Color)
.ends() -> [Color; 2]  // The colours at its two ends, which are the same for a solid one.
.map(f: impl Fn(Color) -> Color)  // Change both colours in the same way.
.fade(k: f32)  // Multiply the current alpha.
.lerp(o: Fill, t: f32) -> Fill
.over(below: Fill) -> Fill  // What it looks like on top of another one.
可由这些类型转换（From）: Color, Fill
实现: Copy Clone PartialEq
```

`synex_ui::color` 里还有两个换算函数：

```text
srgb_to_linear(c: f32) -> f32
linear_to_srgb(c: f32) -> f32
```

### 4.4 在运行中改变外观

这些设置**会一直有效**，放在 `App::setup` 里或者用户操作的那一刻执行一次。每帧都写会把用户的选择盖掉。它们从下一帧起生效；值变了会自动再画一帧（`customize_theme` 除外：不是在 `setup` 或用户操作时调用，就在后面加一句 `ui.request_repaint()`）。

- 判断现在是不是深色：`ui.is_dark()`。不要用 `ui.theme().is_dark()`，它在标题栏里按壁纸决定。
- 直接写在壁纸上、下面没有玻璃的文字，放进 `ui.on_wallpaper(区域, |ui| …)`，会按那块壁纸的明暗选择深色或浅色文字。
- `ui.customize_theme(|t| …)` 修改圆角、字体、材质，深浅切换之后仍然有效。只记住最后一次：再调用一次会替换上一次的修改，所以要改的东西都写在同一个闭包里。
- 只改一块区域：`ui.with_theme(|t| …, |ui| …)`、`ui.with_accent(颜色, |ui| …)`。整体变大变小：`Theme::scaled`。要套在整个列表外面，不要套在每一行外面，因为每套一次就要算一份主题。
- `Theme::scaled(k)` 对所有组件都有效：文字、控件、图标、列表和表格的行、侧栏、工具栏、图表、日历、对话框、引导，以及在里面打开的菜单、下拉列表和命令面板。规则只有一条：**组件自己的默认尺寸跟着变，你写的数字按你写的算**。
  - 你写的 `width(300.0)`、`gap(8.0)`、`padding(12.0)`、`min_width(..)`、`thickness(..)`、`diameter(..)`、`menu_width(..)`，以及图表的 `height(..)`、`radius(..)`、`cell_size(..)` 不变，需要的话乘上 `ui.theme().scale`。
  - 给了旋钮、圆环、仪表或滑块粗细一个尺寸，它里面的刻度、线宽、小字也按这个尺寸来，和不缩放时一样。你做得很小的圆环图、饼图和半圆仪表图在放大的主题里会自己限制内部的比例，不会消失。
  - 只有 1 像素的细线、焦点框的粗细、滚动条、玻璃的折射和阴影不变。`TitleBar` 的高度固定是 44，想要更高写 `.height(..)`。
  - 通知（`show_toast`）和 `show_capsule` 的胶囊属于整个窗口，用的是窗口的主题，在 `with_theme` 里面调用也不会跟着那块区域变。要连它们一起变，在 `ui.customize_theme(..)` 的闭包里写 `*t = t.clone().scaled(1.2);`。`DesktopLayer` 和各种浮动面板写在哪块区域里就跟着哪块区域。
  - `ToastOptions` 的 `width` 等于默认的 356 时跟着变，写成别的数字就按那个数字。
  - 0、负数、无穷大和 NaN 都不会出错：每次调用的倍数限制在 0.4 到 4 之间，无穷大和 NaN 当作 1。一层套一层时倍数相乘。
- 整个程序变大变小，像浏览器的 Ctrl 加减号：`ui.set_zoom(1.25)`，文字和玻璃仍然清晰，窗口大小不变。
- 动效快慢：`ui.set_motion_speed(1.5)` 是 1.5 倍速；`ui.with_motion_speed(0.5, |ui| …)` 只管一块区域。

```rust
use synex_ui::prelude::*;

/// 交给 App::setup
fn look(ui: &mut Ui) {
    ui.set_locale(Locale::CHINESE);
    ui.set_scheme(Scheme::Auto);
    ui.set_accent(Some(Color::hex(0xFF375F)));   // None：取自壁纸
    ui.set_glass_density(0.6);                   // 0 最清透，1 最浓
    ui.customize_theme(|t| {
        t.radius_xl = 28.0;
        t.body.size = 15.0;
    });
}

/// 紧凑、方角的工具条
fn dense(ui: &mut Ui) {
    ui.with_theme(
        |t| {
            *t = t.clone().scaled(0.85);
            t.control_radius = Some(6.0);
        },
        |ui| ui.row(|ui| ui.button("剪切")),
    );
}

fn button(ui: &mut Ui) {
    let dark = ui.is_dark();
    if ui.button(if dark { "浅色" } else { "深色" }).clicked() {
        ui.set_scheme(if dark { Scheme::Light } else { Scheme::Dark });
    }
}
```

```text
ui.theme() -> Rc<Theme>
ui.scheme() -> Scheme
ui.is_dark() -> bool  // Whether the window is dark now, by its `scheme` or, with `Scheme::Auto`, by the wallpaper. This is what a button that switches between light and dark has to ask. `ui.theme().is_dark()` gives another answer in a title bar and in `on_wallpaper`, where the theme goes by the picture behind it.
ui.set_scheme(s: Scheme)
ui.set_accent(c: Option<Color>)  // The accent colour, or `None` to take it from the wallpaper.
ui.accent() -> Option<Color>  // The accent colour in use, or `None` while it is taken from the wallpaper.
ui.set_glass_density(d: f32)  // How milky all glass is: 0 is nearly clear, 0.5 as designed, 1 nearly solid.
ui.glass_density() -> f32
ui.customize_theme(f: impl Fn(&mut Theme) + 'static)  // Change the theme after it was computed: radii, fonts, glass, anything. There is one such change: the next call takes the place of this one.
ui.with_theme<R>(change: impl Fn(&mut Theme) + 'static, f: impl FnOnce(&mut Ui) -> R) -> R  // Build part of the interface with a changed theme: other colours, corners, fonts or sizes. Put it around a list rather than around each of its rows: every use makes a theme.
ui.with_accent<R>(c: Color, f: impl FnOnce(&mut Ui) -> R) -> R  // Build part of the interface in another accent colour.
ui.set_zoom(k: f32)  // Show everything in the window larger or smaller, like Ctrl and plus in a browser: 1 is as the system says, and it goes from 0.5 to 4. Text and glass are drawn anew and stay sharp. The window keeps its size, so there is less room in it at 1.5. Set it once, not in every frame. For a part of the window see `Ui::with_theme` and `Theme::scaled`.
ui.zoom() -> f32  // See `Ui::set_zoom`.
ui.set_motion_speed(times: f32)  // How fast everything moves: 1 is as designed, 2 twice as fast. It counts for springs and fades, not for what a finger throws and not for pictures and videos.
ui.motion_speed() -> f32  // How fast everything moves here.
ui.with_motion_speed<R>(times: f32, f: impl FnOnce(&mut Ui) -> R) -> R  // Let part of the interface move faster or slower than the rest: `times` as fast as designed.
ui.quality() -> Quality
ui.set_quality(q: Quality)
ui.on_wallpaper<R>(area: Rect, f: impl FnOnce(&mut Ui) -> R) -> R  // For what stands right on the wallpaper, without glass in between. Inside the closure the theme is light or dark by the wallpaper behind `area` (window coordinates, for example last frame's `Response::rect`), so that text can be read whatever the rest looks like.
```

### 4.5 壁纸

壁纸可以是图片、动图、视频、纯色、动态场景、自己给的一帧一帧的画面，或者自己写的着色器。图片在后台读取，读好才出现；换壁纸时像水波一样展开。

```rust
use synex_ui::prelude::*;

/// 执行一次即可
fn wallpaper(ui: &mut Ui) {
    let picture = Background::file("D:/图片/山.jpg").focus(0.5, 0.3).blur(6.0).dim(0.15).parallax(12.0);
    ui.set_background(picture);
    ui.set_background_with(Background::scene(Scene::Silk), Transition::Fade);
}

/// 动图和视频也是 Background::file
fn film(ui: &mut Ui) {
    let film = Background::file("D:/视频/海浪.mp4").part(2.0, 12.0).speed(0.8).max_fps(30.0).pause_unfocused(true);
    ui.set_background(film);
}

/// 存进设置文件，下次启动恢复
fn save(ui: &Ui) -> Option<String> {
    ui.background().to_text()                    // Background::from_text(&s) 读回来
}
```

**动图和视频**

- 动图：GIF、动态 PNG、动态 WebP，所有系统都能放。视频：MP4、MOV、M4V、WMV、AVI、MKV、WebM 等，由 Windows 自带的解码器播放，所以只支持 Windows；能不能放某种编码取决于系统（H.264 一定可以，HEVC、AV1 可能要装微软商店里的扩展）。放不了时 `ui.background_error()` 说明原因，原来的壁纸留在屏幕上；程序启动时还没有壁纸，窗口就是深色底（`#0C0E14`）。`.behind(颜色)` 只用在图片透明的地方和 `Fit::Contain` 留出的边上。
- 视频**没有声音**。
- 默认就会动。播放控制：`.playing(false)` 停在当前这一张，再设为 `true` 从那里接着放（一开始就写 `false` 则停在第一张），`.repeat(Repeat::Forever)` 一直循环（默认），`.repeat(Repeat::Times(3))` 放三遍后停在最后一张，`.part(从, 到)` 只放一段，`ui.background_playback()` 问进度，`ui.seek_background(秒)` 跳转。
- `.part(从, 到)` 精确到毫秒，那里没有画面开始也一样；`到` 不比 `从` 晚时一直放到片尾，整段都在片尾之后时放整部片子。
- `ui.background_playback()` 里的 `length` 一开始是文件自己写的长度（常常是声音的长度），放完一遍后变成画面真正的长度。`ended` 在放完的那一刻就是 `true`，没人碰窗口也看得到。
- 想省电：`.max_fps(24.0)`（上限，除不尽时会略低一点）、`.pause_unfocused(true)`（对场景、着色器和 `.drift(true)` 也有效）。窗口最小化或隐藏时自动停止解码。系统设置了“减少动画”时只显示第一帧。
- 暂停或放完超过 10 秒，解码器和画面缓存会自动释放；继续播放时从原来的位置接着放，第一张要多等一会儿。
- 播放中途出错（文件被删、`FrameSource` 崩溃），最后一张画面留在屏幕上，`ui.background_error()` 说明原因。文件可以用 `ui.seek_background(0.0)` 重试；`frames_from` 要重新调用一次 `Background::frames_from(..)`，把得到的新壁纸设置上去才会再开始；再设置一次原来那个（或它的 clone）没有作用。
- 深浅（`Scheme::Auto`）和取自壁纸的强调色（`ui.set_accent(None)`）会跟着画面走：停留一秒以上的画面立刻跟上，更快的片子慢慢变，不会一闪一闪。强调色只在看得出区别时才换，最多每秒一次，所以界面不会因为它一直重画。
- 窗口只在片子有新画面时重画：30 帧的视频每秒画 30 次。界面上只有播放条这类慢慢移动的东西时，它们跟着片子的节拍走，不另外多画。

```rust
use synex_ui::prelude::*;

/// 开场只放一遍，放完换成图片。每帧都可以调用：同样的壁纸不会重新开始
fn opening(ui: &mut Ui, done: &mut bool) {
    if *done {
        ui.set_background(Background::file("D:/图片/山.jpg"));
        return;
    }
    ui.set_background(Background::file("D:/视频/开场.mp4").repeat(Repeat::Times(1)));
    *done = ui.background_playback().is_some_and(|p| p.ended) || ui.background_error().is_some();
}
```

**画面调整**，对图片、动图、视频和场景都有效：`.flip(..)`、`.dim(..)`、`.brightness(..)`、`.contrast(..)`、`.saturation(..)`、`.hue(..)`、`.tint(..)`、`.vignette(..)`、`.parallax(..)`。只对图片、动图、视频有效，对内置场景（`Background::scene`）没有作用：`.fit(..)`、`.focus(..)`、`.zoom(..)`、`.blur(..)`、`.drift(..)`。

**自己给画面**有三种办法：

- `Background::frames(图片们, 每秒几张)`：每秒 `0.2` 张就是五秒换一张的幻灯片，可以每帧都设置。
- `Background::frames_from(..)`：一边算一边给，实现 `FrameSource`。它在单独的线程里执行，不会卡住界面。`frames_from` 只调用一次，要保留结果就 `clone`，不要每帧重新调用。
- `Background::shader(代码, 颜色)`：直接写 WGSL，在显卡上算。代码里必须有 `fn wallpaper(uv: vec2f, time: f32) -> vec3f`：`uv` 从左上角 (0, 0) 到右下角 (1, 1)，`time` 是秒数，返回颜色（和图片里的写法一样，`vec3f(0.5)` 是中灰）。还可以用 `color(0)`～`color(3)`、`aspect()`、`pointer()`、`noise(p)`、`fbm(p)`、`hash(p)`、`rotate(p, 角度)`。写错了只显示第一个颜色，`ui.background_error()` 说明在第几行；自己声明 `@group/@binding` 也会报错。

```rust
use synex_ui::prelude::*;

struct Pulse(u32);

impl FrameSource for Pulse {
    fn size(&self) -> (u32, u32) {
        (64, 64)
    }
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
        self.0 += 1;
        let light = ((self.0 as f32 * 0.1).sin() * 60.0 + 120.0) as u8;
        pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[light, 40, 160, 255]));
        Some(1.0 / 30.0)                              // 这一张停留几秒
    }
}

/// 在 setup 里或用户选择的那一刻执行一次
fn pulse(ui: &mut Ui) {
    ui.set_background(Background::frames_from(|| Pulse(0)).blur(8.0));
}

/// 可以每帧都设置：代码和颜色没变就不会重新开始
fn waves(ui: &mut Ui) {
    ui.set_background(Background::shader(
        "fn wallpaper(uv: vec2f, time: f32) -> vec3f {
            let wave = noise(uv * vec2f(aspect(), 1.0) * 4.0 + time * 0.2);
            return mix(color(0), color(1), smoothstep(0.3, 0.7, wave));
        }",
        [Color::hex(0x101430), Color::hex(0x5B5BFF), Color::WHITE, Color::WHITE],
    ));
}
```

- 动态场景、动图、视频会让窗口一直重画。想省电：用图片，或者 `.speed(0.0)` 停住场景。`.drift(true)` 同样会一直重画。
- 让用户自己选：[`WallpaperPicker`](#187-wallpaperpicker选择壁纸)。

```text
── Background  // What is drawn behind the interface.
Background::file(path: impl Into<PathBuf>)  // A picture or a video. It is decoded on another thread and appears when ready. While it is the wallpaper, setting it again with another look does not read it again. - Pictures: PNG, JPEG, WebP, BMP, GIF. - Animated pictures: GIF, WebP and PNG with more than one picture move by themselves. - Videos: on Windows whatever the system can decode: MP4 and MOV with H.264 always, and usually also WebM, MKV, AVI and WMV. They run without sound. On other systems use `Background::frames_from` with a decoder of your choice.
Background::bytes(data: impl Into<Arc<[u8]>>)  // The same from memory, such as `include_bytes!("wall.jpg").as_slice()`.
Background::image(image: Image)
Background::color(c: Color)
Background::scene(s: Scene)
Background::scene_with_colors(s: Scene, colors: [Color; 4])
Background::frames(pictures: impl Into<Vec<Image>>, fps: f32)  // Pictures one after another, so many in a second. For a slide show use less than one: `0.2` shows each for five seconds. Those of another size are stretched to the first. The same pictures again are the same wallpaper, so this can be set in every frame.
Background::frames_from<S: FrameSource + 'static>(make: impl Fn() -> S + Send + Sync + 'static)  // Pictures your program makes while they are shown, see `FrameSource`. `make` runs once each time the wallpaper is shown. Two calls of this function are two different wallpapers, so keep the result and clone it instead of making it in every frame.
Background::shader(code: Text, colors: [Color; 4])  // A scene of your own, computed on the graphics card. `code` is WGSL with a function `fn wallpaper(uv: vec2f, time: f32) -> vec3f`: `uv` goes from (0, 0) at the top left to (1, 1). It returns the colour as it is written in a picture, so `vec3f(0.5)` is a medium grey. There are also `color(i)` with the four colours, `aspect()`, `pointer()` in the same coordinates as `uv` (outside of them if there is none), `noise(p)`, `fbm(p)`, `hash(p)` and `rotate(p, angle)`. A mistake in it leaves the first colour, and `Ui::background_error` says in which line it is.
.fit(f: Fit)
.focus(x: f32, y: f32)  // The part of the picture to keep when cropping: (0,0) top-left to (1,1) bottom-right.
.blur(v: f32)  // Blur radius in logical pixels.
.dim(v: f32)  // Darken, 0..=1.
.saturation(v: f32)
.vignette(v: f32)  // Darken towards the corners, 0..=1.
.zoom(v: f32)
.parallax(px: f32)  // How many pixels the wallpaper moves against the pointer, for depth.
.speed(v: f32)  // Speed of whatever moves, 1 is normal; 0 freezes it and lets the window go idle.
.drift(on: bool)  // Slowly zoom a picture in and out. Keeps the window redrawing.
.brightness(v: f32)  // Lighter or darker, -1..=1. Unlike `dim` it can also make it brighter.
.contrast(v: f32)  // 1 leaves it as it is, 0 is plain grey.
.hue(degrees: f32)  // Turn all colours by so many degrees.
.tint(c: Color)  // A colour laid over it; its alpha is the strength.
.behind(c: Color)  // What shows behind transparent parts of a picture and in the bars of `Fit::Contain`. Without it the bars show a blurred copy of the picture.
.flip(horizontal: bool, vertical: bool)  // Mirror it: left and right, top and bottom.
.playing(on: bool)  // Whether animated pictures, videos and scenes move. While they stand still the window can go idle, and they go on where they were.
.repeat(r: Repeat)  // How often an animated picture or a video runs; normally for ever.
.part(from: f32, to: f32)  // Show only a part of an animated picture or a video, in seconds from its beginning. Use `f32::INFINITY` as `to` for the rest of it, which is also what comes if `to` is not after `from`.
.max_fps(v: f32)  // Leave out pictures of an animated picture or a video, so that there are at most so many in a second. That saves power. 0 shows them all.
.pause_unfocused(on: bool)  // Stand still while the window is not the one in use. Behind a minimised or hidden window everything stands still anyway.
.dimming() -> f32  // How much it is darkened, see `dim`.
.path() -> Option<&std::path::Path>  // The file this wallpaper comes from, if it is one.
.to_text() -> Option<String>  // A short text for a settings file, such as `scene:Aurora;dim=0.2`. Read it again with `Background::from_text`. `None` for what exists only in the program (`Background::image`, `Background::bytes`, `Background::frames` and `Background::shader`) and for paths that are not valid Unicode.
Background::from_text(text: &str) -> Option<Background>  // Read what `Background::to_text` wrote. Parts that make no sense are ignored, so settings from another version still work; `None` if there is no wallpaper in it.
实现: Clone Default PartialEq

── Scene  // Built-in scenes. They are computed on the graphics card and move slowly.
enum Scene {
    Mesh,  // Soft patches of colour flowing into each other.
    Aurora,  // Northern lights over a dark sky.
    Silk,  // Folds of silk.
    Orbs,  // Glossy spheres floating in the dark.
    Hills,  // Layered hills under a low sun.
}
Scene::ALL: [Scene; 5] = [Scene::Mesh, Scene::Aurora, Scene::Silk, Scene::Orbs, Scene::Hills]
.name() -> &'static str
.default_colors() -> [Color; 4]  // The colours used unless you pass your own.
实现: Copy Clone PartialEq Eq Hash

── Transition  // How one wallpaper gives way to the next.
enum Transition {
    Ripple,  // A wave spreads from the pointer, or from the given point.
    RippleFrom(Vec2),
    Fade,
    None,
}
实现: Copy Clone Default PartialEq

── Repeat  // How often a moving wallpaper runs.
enum Repeat {
    Forever,
    Times(u32),  // So many times. Then the last picture stays, and the window can go idle.
}
实现: Copy Clone Default PartialEq Eq

── Playback  // Where a moving wallpaper is, see `Ui::background_playback`.
struct Playback {
    position: f32,  // Seconds from the beginning of the file.
    length: Option<f32>,  // Length of the whole file in seconds. Of animated pictures it is known after the first round.
    size: Vec2,  // Width and height in pixels.
    playing: bool,  // It moves at the moment.
    ended: bool,  // It has run as often as it should, see `Background::repeat`.
}
实现: Copy Clone PartialEq

── FrameSource  // Pictures an app makes itself, one after another: another video decoder, a camera, a simulation. Pass it to `Background::frames_from`.
trait FrameSource: Send {
    fn size(&self) -> (u32, u32);  // Width and height of all pictures.
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32>;  // Paint the next picture: RGBA, 8 bits, sRGB, rows from top to bottom. Returns how many seconds it stays, or `None` after the last one. This runs on a thread of its own.
    fn rewind(&mut self) {}  // Start again from the first picture. Needed if `next` ever returns `None`.
}

ui.set_background(bg: Background)  // Change the wallpaper with a wave spreading from the pointer.
ui.set_background_with(bg: Background, t: Transition)
ui.background() -> &Background
ui.background_loading() -> bool
ui.background_error() -> Option<&str>  // Why the last wallpaper could not be loaded, or why it stopped later: a file that is gone, or a `FrameSource` that panicked. The last picture stays then, and `seek_background` tries a file again.
ui.background_playback() -> Option<Playback>  // Where the animated picture or video in the background is. `None` for everything else.
ui.seek_background(secs: f32)  // Go to a place in the animated picture or video in the background, in seconds from its beginning. It also works while it stands still.
ui.background_accent() -> Option<Color>  // The colour that stands out in the wallpaper.
ui.background_luminance(r: Rect) -> f32  // Average brightness of the wallpaper below a rectangle, 0..=1.
```

## 5. 重绘、时间、后台线程

静止的窗口不执行你的代码，也不占 CPU 和显卡。所以：

| 情况 | 要做的 |
|---|---|
| 用户操作、库里的动画 | 什么都不用做 |
| 别的线程有了新数据 | 在那个线程调用 `waker.wake()` |
| 每秒更新一次的时钟 | 每帧调用 `ui.request_repaint_after(1.0)` |
| 窗口隐藏或最小化时也要定时做的事（查邮件、轮询） | 每帧调用 `ui.request_repaint_after(秒)`，看不见时照样按时运行，间隔最短 0.1 秒，最长 1 小时（写得更长也会在 1 小时后运行一次，所以要自己看时间到了没有） |
| 自己用 `ui.time()` 画、会停下来的动作 | 动的时候每帧调用 `ui.request_repaint()` |
| 一直在动的内容（播放进度、频谱） | 动的时候每帧调用 `ui.request_repaint_endless()`，在高刷新率屏幕上省电得多 |

```rust
use std::sync::mpsc::{Receiver, channel};
use synex_ui::prelude::*;

struct Loader { news: Option<Receiver<String>>, text: String }

fn build(ui: &mut Ui, state: &mut Loader) {
    if ui.button("读取").clicked() {
        let (send, news) = channel();
        let waker = ui.waker();                  // 可以 clone，可以送到别的线程
        std::thread::spawn(move || {
            let text = std::fs::read_to_string("notes.txt").unwrap_or_default();
            _ = send.send(text);
            waker.wake();                        // 没有这一句，窗口要等到下次有输入才会更新
        });
        state.news = Some(news);
    }
    if let Some(text) = state.news.as_ref().and_then(|n| n.try_recv().ok()) {
        (state.text, state.news) = (text, None);
    }
    LoadingOverlay::new(state.news.is_some()).show(ui, |ui| ui.label(state.text.as_str()));
}
```

使用 tokio 等异步运行时也一样：运行时放在别的线程，用通道传结果，再 `wake()`。

**一帧要花多少**

- 布局只在它依赖的东西变了才重新计算：样式、文字、尺寸、组件的数量和顺序、窗口大小、字体。颜色、悬停效果、滚动和画布里画的一切都不算，所以这类动画在很大的界面上也很轻（例外：`Span` 里的颜色算作文字的一部分，不要让它每帧变化）。
- 两种情况每帧都要重算布局：节点用了 `Node::measure` 闭包，弹出层用了 `match_width: true`。自己的组件知道多大，就写 `content_size`；要量过文字才知道，就用 `measure_by(依据, |依据, ts, 可用宽度| 大小)`，把影响大小的东西都放进“依据”，它没变就沿用：

```rust
use synex_ui::prelude::*;

/// 会动的音量条：只有画的部分依赖 level，布局原样沿用
fn meter(ui: &mut Ui, level: f32) {
    let id = ui.make_id("meter");
    let color = ui.theme().accent;
    ui.leaf(Node::new(id, Style::row()).content_size(vec2(120.0, 8.0)).paint(move |p, r| {
        p.rect(Rect::from_min_size(r.min(), vec2(r.w * level.clamp(0.0, 1.0), r.h)), 4.0, color);
    }));
}
```

- 最后一次活动大约 5 秒后还会多跑一帧，归还只有动画才需要的内存和显存。之后什么都不做，直到有事发生。
- `load_font`、`set_ui_family` 放在 `App::setup` 里：运行中再换，所有文字都要重新排一遍。

```text
ui.time() -> f64  // Seconds since the app started. Call `Ui::request_repaint` when you draw with it.
ui.dt() -> f32  // Length of this frame in seconds.
ui.request_repaint()  // Draw another frame right after this one, as often as the screen shows a new picture.
ui.request_repaint_endless()  // Like `request_repaint`, for motion that goes on all the time: a player, a running spectrum, a scene. It stays smooth, but a screen with 120 hertz or more does not get every picture: between 50 and 100 in a second. That costs a fraction of the power. While something else moves or the pointer is used, there are as many frames as ever.
ui.request_repaint_after(secs: f32)  // Draw another frame in `secs` seconds. That also counts while the window is hidden or minimised, so it is good for work that has to go on in the background.
ui.waker() -> Waker  // For other threads: a window at rest does not run your code until something happens in it, so call `Waker::wake` when there is something new to show.

── Waker  // Asks for a new frame from another thread. Get one from `Ui::waker`.
.wake()
实现: Clone
```

## 6. 动画

所有组件自带动画。自己的数值也可以交给弹簧：传入**目标值**，得到这一帧的值。库负责在动的时候重画。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: bool, share: f32) {
    let id = Id::new("meter");
    let w = ui.animate(id.with("w"), share, Spring::SMOOTH);            // 平滑移动
    let on = ui.animate_bool(id.with("on"), open, Spring::BOUNCY);      // 0 和 1 之间
    let color = ui.theme().accent.fade(on.clamp(0.0, 1.0));             // 弹簧会冲过头，透明度要先 clamp
    ui.canvas(200.0, 12.0, Sense::NONE, move |p, r| {
        p.rect(Rect { w: r.w * w.clamp(0.0, 1.0), ..r }, Radii::PILL, color);
    });

    // 带动画地出现和消失
    if let Some(v) = ui.presence(id.with("hint"), open, Spring::SNAPPY) {
        let node = Node::new(id.with("box"), Style::row()).opacity(v.clamp(0.0, 1.0)).scale(0.9 + 0.1 * v);
        ui.add(node, |ui| ui.label("你好"));
    }
}
```

- 一个 id 对应一个动画：同一组件的多个动画用 `id.with("名字")` 分开。
- 选哪个弹簧：颜色、悬停用 `SMOOTH`；开关、选中用 `SNAPPY`；弹出、松手用 `BOUNCY`；液滴变形用 `LIQUID`；跟随指针用 `TIGHT`；大面积移动用 `GENTLE`。
- 用户要求减少动态效果时，这些调用自动直接到位。自己用 `ui.time()` 画的循环动画要检查 `ui.reduced_motion()`。

```text
ui.animate(id: Id, target: f32, spring: Spring) -> f32  // Spring towards `target`. The first call starts at the target, without moving.
ui.animate_from(id: Id, initial: f32, target: f32, spring: Spring) -> f32  // Spring towards `target`, starting from `initial` when first shown.
ui.animate_bool(id: Id, on: bool, spring: Spring) -> f32  // 0 when off, 1 when on, springing in between.
ui.animate_color(id: Id, c: Color, spring: Spring) -> Color
ui.tween(id: Id, target: f32, secs: f32, easing: Easing) -> f32  // Move over a fixed time instead of with a spring.
ui.tween_from(id: Id, initial: f32, target: f32, secs: f32, easing: Easing) -> f32
ui.impulse(id: Id, velocity: f32)  // Push a running spring; it wobbles and settles where it was heading.
ui.velocity(id: Id) -> f32  // How fast a spring is moving, in units per second.
ui.set_animation(id: Id, value: f32)  // Jump to a value without animating.
ui.presence(id: Id, open: bool, spring: Spring) -> Option<f32>  // Animate something in and out. Returns 0..=1 (with overshoot, depending on the spring) while any of it should be drawn and `None` once it is gone.
ui.reduced_motion() -> bool  // The user or the app asked for less motion.
ui.set_reduced_motion(on: bool)  // Without this the setting of the system counts (on Windows).

── Spring  // A spring described the way designers think about it. `response` is roughly how long, in seconds, it takes to reach the target; `damping` is 1.0 for no overshoot and lower for more bounce.
struct Spring {
    response: f32,
    damping: f32,
}
Spring::new(response: f32, damping: f32)
Spring::SMOOTH: Spring = Spring::new(0.35, 1.0)  // Quiet state changes: colours, hover, fades.
Spring::SNAPPY: Spring = Spring::new(0.32, 0.78)  // Quick with a hint of life: toggles, thumbs, selections.
Spring::BOUNCY: Spring = Spring::new(0.45, 0.6)  // Clearly bouncy: popups, press release.
Spring::LIQUID: Spring = Spring::new(0.55, 0.52)  // Liquid wobble: glass blobs that stretch and settle.
Spring::TIGHT: Spring = Spring::new(0.15, 0.9)  // Follows the pointer almost directly.
Spring::GENTLE: Spring = Spring::new(0.6, 0.95)  // Slow, for large surfaces such as drawers.
实现: Copy Clone PartialEq

── Easing  // Easing curves for fixed-duration animations.
enum Easing {
    Linear,
    InCubic,
    OutCubic,
    InOutCubic,
    OutQuint,
    OutExpo,
    OutBack,
    Bezier(f32, f32, f32, f32),  // CSS-style cubic bezier.
}
.apply(t: f32) -> f32
实现: Copy Clone Default PartialEq
```

不带 `Ui` 也能用的弹簧，在 `synex_ui::anim` 里：

```text
── SpringState  （synex_ui::anim::SpringState）  // Position and velocity of a spring. Stepped with the exact solution of the damped oscillator, so it is stable for any frame time.
struct SpringState {
    value: f32,
    velocity: f32,
}
SpringState::at(value: f32)
.step(target: f32, spring: Spring, dt: f32)
.settled(target: f32, eps: f32) -> bool
实现: Copy Clone Default PartialEq
```

## 7. 键盘、焦点、鼠标

- **快捷键**用 `ui.shortcut(..)`，写在每帧的最前面。用户在打字时，还有效的只有 F 键，以及带 Ctrl 或 Alt（macOS 上是 Command 或 Ctrl）的字母、数字、符号、空格和回车。始终归输入框的有：复制、剪切、粘贴、撤销、重做、全选；Ctrl+Alt 加字符（等于 AltGr，用来打字；macOS 上没有这一条）；Esc、Tab、退格、Delete、方向键、Home、End、PageUp、PageDown，带 Ctrl 也一样（macOS 以外的系统上，带 Alt 时有效）。所以 Ctrl+Tab、Ctrl+PageDown 这类快捷键在打字时不会触发；开着弹窗或菜单时，只有写在它里面的快捷键有效。`Modifiers::COMMAND` 在 Windows 上是 Ctrl，在 macOS 上是 Command。
- `ui.is_key_down(..)` 问某个键现在是不是按着，适合“按住说话”。别的程序有键盘时永远是 `false`。
- `ui.consume_key(..)` 只看按键本身，不管焦点；写自己的组件时，在 `resp.focused` 为真时使用。
- `Key::Char` 一律小写。
- 所有自带组件都支持 Tab、方向键、空格、回车和 Esc，不需要自己写。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, playing: &mut bool, find: &mut String) {
    if ui.shortcut(Modifiers::NONE, Key::Space) {
        *playing = !*playing;
    }
    let search = Id::new("search");
    if ui.shortcut(Modifiers::COMMAND, Key::Char('f')) {
        ui.focus(search);
    }
    TextField::new().search().id(search).placeholder("搜索").show(ui, find);
}
```

```text
ui.shortcut(mods: Modifiers, key: Key) -> bool  // Whether a shortcut of the app was pressed, using it up: `ui.shortcut(Modifiers::NONE, Key::Space)` to play and pause, `ui.shortcut(Modifiers::COMMAND, Key::Char('s'))` to save. Ask at the start of the frame, before the widgets: then it also works while a button or a list has the keyboard. It stays out of the way when something else needs the key: - While the user types in a text field, only the F keys count, and characters, Space or Enter together with Ctrl, Alt or Command. Copy, paste, undo, characters with Ctrl and Alt together (AltGr), Escape, Tab, Backspace, Delete and the keys that move the caret always belong to the field, with Ctrl as well. - While a dialog, a menu or the like is open, only shortcuts asked for inside it count. - A key that is held down counts once. Use `consume_key` for something that goes on and on.
ui.is_key_down(key: Key) -> bool  // Whether this key is held down right now, for example to speak for as long as it is. While another program has the keyboard, no key is. Nothing is used up: ask `is_typing` as well when the key could also write something.
ui.consume_key(mods: Modifiers, key: Key) -> bool  // Whether this key was pressed, using it up. Modifiers must match exactly.
ui.consume_events(mut f: impl FnMut(&Event, Modifiers) -> bool)  // Go through keyboard and input-method events in order. Return `true` to use one up.
ui.is_typing() -> bool  // Whether a text field has the keyboard.
ui.is_modal_open() -> bool  // Whether a dialog, a menu or something else that keeps the rest out of reach is open, as of the last frame.
ui.modifiers() -> Modifiers
ui.pointer() -> Option<Vec2>
ui.is_pointer_down() -> bool  // Something is being held or dragged with the pointer.
ui.wheel(id: Id) -> Vec2  // Wheel movement for a node with `Sense::SCROLL`: every one under the pointer sees it. Handle it after adding the children, so that inner areas come first, and use `Ui::take_wheel` to mark it as used. Disabled widgets get none.
ui.take_wheel(x: bool, y: bool)  // Use up part of the wheel movement, so outer scroll areas do not move as well.
ui.set_cursor(c: CursorIcon)
ui.focus(id: Id)  // Give a widget the keyboard focus. It may also be one that is shown from the next frame on.
ui.clear_focus()
ui.focused() -> Option<Id>
ui.has_focus(id: Id) -> bool
ui.focusable_in(id: Id) -> Vec<Id>  // Everything inside a node that can have the keyboard focus, in Tab order, as of the last frame.
ui.keep_escape(id: Id)  // Say in every frame in which it is true that a widget has a use for Escape itself, such as giving up a drag or taking back what was typed. A dialog around it asks for the key first and would close otherwise.
ui.set_ime_area(caret: Rect)  // Tell the input method where the caret is. Needed while text is being edited.

── Modifiers
struct Modifiers {
    shift: bool,
    ctrl: bool,
    alt: bool,
    logo: bool,  // Windows key or Command.
}
Modifiers::NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false, logo: false }
Modifiers::SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::NONE }
Modifiers::ALT: Modifiers = Modifiers { alt: true, ..Modifiers::NONE }
Modifiers::CTRL: Modifiers = Modifiers { ctrl: true, ..Modifiers::NONE }
Modifiers::COMMAND: Modifiers  // Ctrl on Windows and Linux, Command on macOS.
.command() -> bool  // The platform's main shortcut key is held.
.with_shift()
实现: Copy Clone Default PartialEq Eq Hash

── Key
enum Key {
    Char(char),  // A printable key without modifiers applied, always lowercase. On keyboards without Latin letters it is what a US keyboard has in that place, so that shortcuts work there too.
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    ContextMenu,  // The key that opens the context menu, next to the right Ctrl key.
    F(u8),  // F1 to F24.
}
实现: Copy Clone PartialEq Eq Hash

── CursorIcon  // Pointer shape requested by the widget under the pointer.
enum CursorIcon { Default, Pointer, Text, Grab, Grabbing, ResizeH, ResizeV, NotAllowed, Crosshair, Move }
实现: Copy Clone Default PartialEq Eq
```

原始事件。`Event` 在 prelude 里，`PointerButton` 和 `TouchPhase` 要写 `synex_ui::input::…`：

```text
── Event  // One thing that happened. Positions are logical pixels.
enum Event {
    PointerMoved(Vec2),
    PointerLeft,
    PointerButton { button: PointerButton, pressed: bool },
    Touch { phase: TouchPhase, at: Vec2 },  // A finger on the screen. It is the pointer and its button in one, and it scrolls what it is dragged across.
    Wheel(Vec2),  // Positive y scrolls towards the start of the content (wheel up).
    Key { key: Key, pressed: bool, repeat: bool },
    Modifiers(Modifiers),
    Text(String),  // Typed text, already composed by the keyboard layout.
    ImePreedit { text: String, cursor: Option<(usize, usize)> },  // Text an input method is still composing, with the cursor range in bytes.
    ImeCommit(String),
    FileHovered(PathBuf),
    FileHoverLeft,
    FileDropped(PathBuf),
    WindowFocus(bool),
}
实现: Clone PartialEq

── PointerButton  （synex_ui::input::PointerButton）
enum PointerButton { Primary, Secondary, Middle }
实现: Copy Clone PartialEq Eq Hash

── TouchPhase  （synex_ui::input::TouchPhase）
enum TouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,  // The system took the finger over for a gesture of its own.
}
实现: Copy Clone PartialEq Eq Hash
```

触摸屏不用另外写代码：轻点是点击，滑动是滚动，在有右键菜单（`context_menu`）的组件上按住半秒打开菜单（能拖动的组件要等松手才打开）。没有右键菜单的组件按住不会得到 `secondary_clicked`，要用 `ui.long_pressed(..)`。

### 7.1 中键和长按

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, selecting: &mut bool) {
    let photo = ui.button("照片");
    if ui.middle_clicked(photo.id) {
        println!("在后台打开");
    }
    if ui.long_pressed(&photo, 0.45) {
        *selecting = true;                 // 每次按住只有一次
    } else if photo.clicked() {
        println!("短按");                  // 长按之后松手不会再算点击
    }
}
```

- `long_pressed` 要每一帧都调用，不要只在按着的时候调用。鼠标、手指、空格键都算；移动超过 8 像素就取消。
- 在触摸屏上，有右键菜单的组件按住半秒会打开菜单。想让长按优先，时间要小于 0.5 秒。

```text
ui.middle_clicked(id: Id) -> bool  // The middle button was clicked on this widget, or on something inside of it.
ui.long_pressed(r: &Response, secs: f32) -> bool  // The widget has been held down for `secs` seconds without moving, with the pointer, a finger or the space bar. True once for each press. Letting go after that is no click, so nothing happens twice: `clicked` stays false. It can still be dragged with the mouse. Call it in every frame, not only while it is held. A finger that rests on something with a `ContextMenu` opens that after half a second. A long press that is shorter comes before it, and then the menu stays closed.
```

### 7.2 把一个组件拖到另一个组件上

`drag_source` 让已经显示的组件可以拖走，`drop_target` 收下它。载荷用自己的类型，这样别的东西放不进来。

```rust
use synex_ui::prelude::*;

struct TaskId(usize);

fn build(ui: &mut Ui, tasks: &mut Vec<String>, done: &mut Vec<String>) {
    for (i, name) in tasks.iter().enumerate() {
        let r = ui.button(name.as_str());
        ui.drag_source(&r, || TaskId(i), |ui| ui.button(name.as_str()));   // 最后一个闭包画跟着指针走的样子
    }
    let bin = Id::new("done");
    let over = ui.drop_hovered::<TaskId>(bin);
    Panel::card().id(bin).tint(Color::white(if over { 0.3 } else { 0.1 })).show(ui, |ui| ui.label("完成"));
    if let Some(TaskId(i)) = ui.drop_target::<TaskId>(bin) {
        done.push(tasks.remove(i));
    }
}
```

- 放到没人要的地方，它会飞回去。Esc 取消，外面的弹窗不会因此关掉。
- 先写来源还是先写目标都可以；松手的那一帧就能收到。目标套着目标时，最里面的收下。
- `ui.dragged(|t: &TaskId| ..)` 查看正在拖的是什么：可以把所有放得下的地方点亮，或者只在允许时才调用 `drop_target`。
- 在滚动区域里，手指要先按住一会儿才能拖；拖到区域的边缘，区域会自己滚动。
- 来源不再显示时拖动就结束，例如 `VirtualList` 里滚出去的行。
- 键盘不能拖，同样的操作要在菜单里也放一份。
- 同一个列表里改顺序不用它：`List` 和 `Tabs` 自己就有 `.reorderable()`（`Table` 的 `.reorderable()` 移动的是列；`Tree` 没有这个方法）。从资源管理器拖进来的文件见 [8.1](#81-剪贴板和拖进来的文件)。

```text
ui.drag_source<T: 'static, R>(r: &Response, payload: impl FnOnce() -> T, ghost: impl FnOnce(&mut Ui) -> R) -> bool  // Let a widget be dragged to a `drop_target`. Call it in every frame, right after the widget was shown. `payload` is asked for once, when the user begins to drag, and `ghost` draws what follows the pointer: usually the same widget again, or a card with a few words. It is as wide as the widget, does not react to anything and keeps out of the way of the pointer. Returns whether the widget is in the hand. Meanwhile it is faded; let go where nobody wants it, the ghost flies back to it. Escape gives up. A finger has to rest on it for a moment first in something that scrolls. The drag ends when the widget goes away, for example because its row in a `VirtualList` is scrolled out of view. The keyboard has no way to drag, so offer the same in a menu or with a shortcut.
ui.drop_target<T: 'static>(id: Id) -> Option<T>  // What was dropped on this widget in this frame, if it is a `T`. The widget may be any node with this id, also a `Panel` or a `Container`. Ask in every frame, before or after the widget is shown: only who asks is a target. Of targets inside each other the innermost one gets it. Use a type of your own for what is dragged, such as `struct TaskId(u64)`, so that nothing else fits. See `drag_source` for an example.
ui.drop_hovered<T: 'static>(id: Id) -> bool  // Whether something is held above this `drop_target` that it would get now. For lighting it up.
ui.dragged<T: 'static, R>(f: impl FnOnce(&T) -> R) -> Option<R>  // Look at what is being dragged, if it is a `T`: to show where it can go, or to ask for it only where it fits. `None` while nothing is dragged.
```

## 8. 剪贴板、文件、窗口

### 8.1 剪贴板和拖进来的文件

```text
ui.copy_text(text: impl Into<String>)
ui.clipboard_text() -> Option<String>
ui.dropped_files() -> &[PathBuf]  // Files dropped on the window in this frame.
ui.files_hovering() -> bool  // Files are being dragged over the window.
```

### 8.2 系统文件对话框

对话框在另一个线程运行：按下时打开，**每一帧**都问一次结果。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, text: &str) {
    let id = Id::new("save as");
    if ui.button("另存为…").clicked() {
        ui.open_file_dialog(id, FileDialog::save().file_name("笔记.txt").filter("文本", &["txt", "md"]));
    }
    if let Some(files) = ui.file_dialog_result(id) {     // 取消时一直是 None
        if let Err(e) = std::fs::write(&files[0], text) {
            ui.show_toast(Toast::danger("保存失败").description(e.to_string()));
        }
    }
}
```

```text
── FileDialog  // What to ask the user for. Show it with `Ui::open_file_dialog`.
FileDialog::open()  // Choose an existing file.
FileDialog::save()  // Choose a name and a place to save to. The system asks before replacing a file.
FileDialog::folder()  // Choose a folder.
FileDialog::images()  // Choose pictures `Image::open` can read, one or several.
FileDialog::wallpapers()  // Choose what `Background::file` can show: pictures, animated pictures, and videos where the system can play them.
.multiple()  // Allow more than one. Has no effect on `FileDialog::save`.
.title(t: impl Into<String>)
.directory(p: impl Into<PathBuf>)  // Where to start looking. The system decides if there is no such folder.
.file_name(n: impl Into<String>)  // Suggested name when saving.
.filter(name: impl Into<String>, endings: &[&str])  // Show only files with one of these endings, given without a dot. Several filters give the user a choice.
.accepts(file: &Path) -> bool  // Whether a file passes one of the filters. Without filters everything does.
实现: Clone PartialEq

ui.open_file_dialog(id: Id, dialog: FileDialog)  // Show a file dialog of the system. It runs on another thread; get what the user chose from `Ui::file_dialog_result`. Does nothing while one with this id is open.
ui.file_dialog_result(id: Id) -> Option<Vec<PathBuf>>  // What the user chose, once, in the first frame after the dialog closed. The list is never empty: `None` also means that the dialog was cancelled or is still open.
ui.file_dialog_open(id: Id) -> bool  // The dialog with this id is on the screen, or its result has not been fetched yet.
```

### 8.3 窗口

```rust
use synex_ui::prelude::*;

/// 关闭之前先问一句
fn build(ui: &mut Ui, unsaved: bool, ask: &mut bool) {
    if unsaved && ui.close_requested() {
        ui.keep_open();
        *ask = true;
    }
    if Alert::new("还没有保存，要关闭吗？").buttons(["继续编辑", "关闭"]).danger().show(ui, ask) == Some(1) {
        ui.window_command(WindowCommand::Close);         // 直接关闭，不再询问
    }
}
```

`ui.open_url(..)` 用系统浏览器打开网页，只接受 `http`、`https`、`mailto` 开头的地址，所以可以放心传入别人写的内容。

**置顶、大小限制、位置、不占任务栏**

```rust,no_run
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    App::new("便签")
        .size(360.0, 480.0)
        .max_size(600.0, 900.0)
        .position(40.0, 40.0)             // 这个位置不在任何屏幕上时，由系统决定
        .frameless()
        .always_on_top(true)
        .skip_taskbar(true)               // 只在 Windows 上有效；记得留一个托盘图标
        .run(|ui| {
            TitleBar::new("便签").pin_button().show(ui);        // 标题栏上的图钉，由用户决定要不要置顶
            let mut top = ui.is_always_on_top();
            if Switch::new("总在最前").show(ui, &mut top).changed() {
                ui.set_always_on_top(top);
            }
        })
}
```

`pin_button` 和别的窗口按钮一样，只在无边框窗口里出现。窗口隐藏或最小化时改置顶，要等它再次出现才生效。

```text
ui.window_size() -> Vec2  // Size of the window in logical pixels.
ui.scale_factor() -> f32  // Pixels of the screen for every logical pixel. The zoom is part of it.
ui.window_state() -> WindowState
ui.title_bar_height() -> f32  // Height of a `TitleBar` at the top of a frameless window, otherwise 0. What floats above everything stays below it.
ui.window_command(c: WindowCommand)
ui.close_requested() -> bool  // The user wants to close the window, with its close button or Alt+F4 for example. It closes after this frame, unless you call `Ui::keep_open`.
ui.keep_open()  // Do not close the window now, although the user asked for it.
ui.request_close()  // Do what the close button of the window does. `WindowCommand::Close` closes the window without asking.
ui.hide_window()  // Take the window off the screen and the taskbar; the program goes on. Only do this while something can bring it back, such as a `Tray`. While it is hidden, nothing is drawn, the memory of the graphics card is given back after some seconds, and the frame function runs only for timers, other threads and the tray.
ui.show_window()  // Bring the window to the front, whether it is hidden, minimised or behind others.
ui.open_url(url: impl Into<String>)  // Open a page in the browser, or a letter in the mail program. Only `http`, `https` and `mailto` addresses are opened, so texts from others cannot start programs.
ui.set_always_on_top(on: bool)  // Keep the window above all others, or let them cover it again. Something that fills the whole screen and other windows of this kind may still be above it.
ui.is_always_on_top() -> bool  // Whether the window is to stay above all others.

── WindowCommand  // Something the window should do.
enum WindowCommand {
    Close,
    Minimize,
    ToggleMaximize,
    SetFullscreen(bool),
    SetTitle(String),
    Show,  // Bring the window to the front, whether it is hidden, minimised or behind others.
    Hide,  // Take it off the screen and the taskbar, see `Ui::hide_window`.
    OpenUrl(String),  // See `Ui::open_url`.
    StartDrag,  // Move the window with the pointer; call while the button goes down.
}
实现: Clone PartialEq

── WindowState  // What the window looks like at the moment.
struct WindowState {
    focused: bool,
    maximized: bool,
    fullscreen: bool,
    frameless: bool,  // The window has no system title bar, so the interface should draw one.
    hidden: bool,  // Hidden, while the program goes on.
}
实现: Copy Clone Default PartialEq Eq
```

### 8.4 `Tray`：系统托盘

时钟旁边的图标，右键打开系统菜单。**每一帧都要调用**，不再调用时图标就消失；窗口隐藏时帧函数仍会在菜单被点击、定时器到时、后台线程 `wake()` 时执行，但不画任何东西，几秒后连显存也还给系统。只支持 Windows，别的系统上 `available` 是 `false`，这时不要隐藏窗口，否则用户再也找不回来。

```rust
use synex_ui::prelude::*;

struct State { icon: Image, watching: bool }       // icon 只做一次：Image::tile(icons::SHIELD, 64, Color::hex(0x0A84FF))

fn build(ui: &mut Ui, s: &mut State) {
    let tray = Tray::new("我的程序").icon(s.icon.clone()).show(ui, |m| {
        if m.item("打开").bold().clicked() {
            m.ui().show_window();
        }
        m.toggle("继续监视", &mut s.watching);
        m.separator();
        if m.item("退出").clicked() {
            m.ui().window_command(WindowCommand::Close);      // 不经过 close_requested，直接退出
        }
    });
    if tray.clicked {
        ui.show_window();
    }
    if tray.available && ui.close_requested() {               // 关闭按钮只是藏起来
        ui.keep_open();
        ui.hide_window();
    }
}
```

菜单项 `m.item(..)` 要以 `.clicked()` 结尾才会加进去。开机自启这类程序可以用 `App::start_hidden()`，从头就不显示窗口。

```text
── Tray  // An icon beside the clock, in the notification area of the taskbar, for programs that go on while their window is hidden. Call it in every frame; when it is not called any more, the icon goes away. The menu is the one of the system, so it also opens while the window is hidden, and the frame function runs when something in it is chosen. Windows only so far: elsewhere nothing is shown and `TrayResponse::available` is `false`.
Tray::new(tip: Text)  // `tip` is shown when the pointer rests on the icon.
.icon(img: Image)  // A square picture, at least 32 pixels wide. Without one it is the icon of the window.
.symbol(icon: crate::icons::Icon, c: crate::color::Color)  // A built-in icon in white on a tile of this colour, see `Image::tile`.
.show(ui, f: impl FnOnce(&mut TrayMenu)) -> TrayResponse  // Show the icon with this menu for a right click.

── TrayMenu  // Fills the menu of a `Tray`.
.item(label: Text) -> TrayItem<'_, 'a>  // A command. It is added when you ask whether it was `clicked`.
.toggle(label: Text, on: &mut bool) -> bool  // An item with a check mark. Returns whether the user just switched it.
.radio<T: PartialEq>(label: Text, value: &mut T, this: T) -> bool  // One of several items of which one is chosen. Returns whether the user just chose it.
.submenu(label: Text, f: impl FnOnce(&mut TrayMenu))  // An item that opens another menu beside it.
.separator()  // A line between groups. Lines at the start and next to each other are left out.
.ui() -> &mut Ui  // The interface, for `Ui::show_window` and the like.

── TrayItem  // A command in the menu of a `Tray`.
.enabled(on: bool)
.bold()  // For the command that a click on the icon runs as well.
.id(id: Id)  // A fixed identity for a label that changes while the menu may be open, such as a countdown.
.clicked() -> bool  // Add it, and tell whether the user chose it.

── TrayResponse  // What happened to the icon beside the clock.
struct TrayResponse {
    available: bool,  // The system can show the icon. Without it, do not hide the window: nobody could get it back.
    clicked: bool,  // Clicked with the left button. The right one opens the menu.
    double_clicked: bool,
}
实现: Copy Clone Default PartialEq Eq
```

### 8.5 `Notification`：系统通知

窗口隐藏或被挡住时也能看到。在事情发生的那一刻调用一次，不要每帧调用。点击通知时窗口会自己回到最前面。没有写 `.id(..)` 的通知（包括 `ui.notify(..)`）共用 `Id::new("notification")`；要分清点的是哪一条，就各给一个 id，再用 `ui.notification_clicked(id)` 问。没有按钮，也不能更新已经发出的通知；窗口里面的提示用 [`Toast`](#206-toast角落里的短消息)。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, finished: bool, page: &mut usize) {
    let id = Id::new("backup");
    if finished {
        if ui.window_state().hidden {
            Notification::new("备份完成").body("1284 个文件").id(id).show(ui);
        } else {
            ui.toast("备份完成");
        }
    }
    if ui.notification_clicked(id) {
        *page = 2;
    }
}
```

```text
── Notification  // A message of the system that also appears while the window is hidden or behind others. For something inside of the window use `Toast`. Clicking it brings the window to the front. Windows only so far; it shows the name of the program's file above the message, cuts long texts, and stays silent while the user does not want to be disturbed.
Notification::new(title: Text)
.body(s: Text)  // The text below the title.
.icon(img: Image)  // A square picture beside the text. Without one it is the icon of the `Tray` or the window.
.silent()  // Without a sound.
.id(id: Id)  // What `Ui::notification_clicked` asks for.
.show(ui) -> bool  // Send it. Call this once, not in every frame. `false` if this system is not supported.
实现: Clone

ui.notify(title: Text, body: Text) -> bool  // Send a message of the system, see `Notification`.
ui.notification_clicked(id: Id) -> bool  // The user clicked the `Notification` with this id. The window comes to the front by itself.
```

### 8.6 `DesktopLayer`：浮在桌面上，盖在其他程序上面

悬浮按钮、录音胶囊、迷你播放器：主窗口最小化或隐藏了也还在，点它不会抢走别的程序的键盘焦点。`ui.on_desktop(名字, |ui| …)` 里面的坐标是**整个屏幕**（不含任务栏），窗口里能浮动的东西在这里都能用：菜单、提示、可以拖动的面板。

```rust
use synex_ui::prelude::*;

/// 每一帧都调用，没有内容时也要，这样才能淡出
fn status(ui: &mut Ui, recording: bool) {
    ui.on_desktop("status", |ui| {
        let id = Id::new("status");
        if let Some(shown) = ui.presence(id, recording, Spring::SNAPPY) {
            let style = Style::row().gap(8.0).padding((16.0, 10.0));
            let node = Node::new(id, style).overlay(Placement::At(vec2(24.0, 24.0))).opacity(shown);
            let glass = ui.theme().glass_overlay;
            ui.add(node.glass(glass, 16.0, GlassState::default()), |ui| ui.label("正在录音"));
        }
    });
}
```

- 只是想把现成的悬浮组件放到桌面上，不用自己写这一层：`FloatingPanel`、`FloatingButton`、`Capsule` 都有 `.on_desktop(true)`（见 20.9 到 20.11）。
- 默认是 `Material::CLEAN` 那样的干净薄片，几乎不占资源；纯色和渐变保持原样。`DesktopLayer::new(..).live_glass(true)` 让玻璃真的模糊、折射背后的桌面，代价是一直要看那一小块屏幕，而且这一层**不会出现在截图和录屏里**。
- 旁边的地方照样能点到下面的程序。`.click_through(true)` 让鼠标穿过整个层，适合只看不点的东西。
- `.screen(DesktopScreen::Pointer)` 出现在鼠标所在的屏幕，适合按快捷键弹出的胶囊。
- 系统窗口只有内容那么大。相隔很远的东西各用一层。
- 只有 Windows 能浮在桌面上；别的系统上内容改在程序窗口里浮动，`ui.has_desktop()` 是 `false`。
- 键盘平时留给下面的程序。只有正在这一层里打字，或者打开了菜单、弹窗时才拿过来，用完（或按 Esc 关掉）就还给原来的程序。
- 读屏软件能读到这一层，每一层是一个单独的窗口。
- 在这一层里调用 `ui.toast(..)`，消息出现在主窗口里；主窗口隐藏时就看不到。桌面上的短消息用 `ui.show_capsule(Capsule::text("已复制").on_desktop(true))`。
- 在这一层里，`ui.window_command(..)` 的 `StartDrag`、`ToggleMaximize`、`Minimize` 不起作用；别的命令作用在程序的主窗口上。
- 主窗口隐藏以后显卡会一直开着，直到最后一层消失后再过 8 秒。

```text
── DesktopLayer  // A see-through layer over the whole screen, above the windows of all programs. Inside, `Ui::window_size` is the size of the screen without the taskbar, and everything that floats works as in the window: panels that are carried around, menus, tooltips, sheets. Whatever the user does beside of it reaches the programs below. The window of the program may be hidden or minimised meanwhile, and nothing is taken from the desktop while the layer is empty. The system gets a window that is just as large as what is on the layer. So give things that are far apart, like a button at the bottom and a panel at the top, layers of their own. On systems other than Windows the content floats inside the window of the program instead.
DesktopLayer::new(key: impl Hash)  // Layers are told apart by their keys.
.live_glass(on: bool)  // Let glass blur and bend what is on the desktop behind it, also while that moves. Without this it is of `Material::CLEAN`, which costs next to nothing; plain colours stay what they are. For this the program looks at that part of the screen all the time. The pictures stay on the graphics card and in memory and go nowhere else. The layer itself is then missing from screenshots and recordings of the screen, or it would see itself. Needs Windows 10 version 2004; before that it is as if this were off.
.click_through(on: bool)  // Let the pointer pass through everything, for something that is only looked at.
.always_on_top(on: bool)  // Whether it stays above the windows of other programs. On unless set.
.screen(s: DesktopScreen)
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R  // Build what is on it. Call it in every frame, also while nothing is there, so that things can fade out.
实现: Copy Clone PartialEq

── DesktopScreen  // Which screen a `DesktopLayer` appears on. It is asked again whenever the layer comes back after nothing was to be seen on it.
enum DesktopScreen {
    App,  // The one with the window of the program.
    Pointer,  // The one with the pointer, where the user is working now.
    Main,  // The main one.
}
实现: Copy Clone Default PartialEq Eq

ui.on_desktop<R>(key: impl Hash, f: impl FnOnce(&mut Ui) -> R) -> R  // Let something float on the desktop, above the windows of all programs. This is short for a `DesktopLayer` without changes.
ui.has_desktop() -> bool  // Whether a `DesktopLayer` really floats above other programs here. Otherwise it is part of the window.
```

### 8.7 `BackgroundRelease`：窗口看不见时释放资源

不用写任何代码就有：隐藏的窗口 8 秒后归还显卡上的全部内容，最小化的窗口 20 秒后归还和窗口一样大的那部分。回来时样子完全一样。

| 规则 | 归还什么 | 回来要多久 |
| --- | --- | --- |
| `Keep` | 不归还 | 立刻 |
| `Light(多久以后)` | 和窗口一样大的缓冲，以及内存里还有一份的图片 | 几乎立刻，显卡没有关 |
| `Full(多久以后)` | 显卡上的全部内容 | 零点几秒；离开超过一分钟时约一秒 |
| `Deep(多久以后)` | 再加上画好的字、排好的文本、组件从文件读来的图片 | 比上面再久一点，图片会重新淡入 |

```rust,no_run
use std::time::Duration;
use synex_ui::prelude::*;

fn main() -> Result<(), synex_ui::Error> {
    App::new("播放器")
        .background_release(BackgroundRelease::Deep(Duration::from_secs(30)))   // 隐藏时
        .minimized_release(BackgroundRelease::Keep)                             // 最小化时
        .run(|ui| {
            if ui.button("关闭相册").clicked() {
                // 刚关掉很大的东西时调用一次，画面不会变
                ui.release_memory();
            }
        })
}
```

- 运行中可以改：`ui.set_background_release(..)`、`ui.set_minimized_release(..)`。
- 窗口在另一个虚拟桌面上时不再绘制（仅 Windows），规则和最小化相同，但最多只做到 `Light`，并且至少等一分钟。
- 只是被别的窗口挡住不算看不见。
- 一直藏在后台、要随时弹出胶囊的程序（按住说话之类）：默认会把显卡一起关掉，隔了一会儿再弹出时要等显卡重新打开。想让它立刻出现，用 `.background_release(BackgroundRelease::Light(Duration::from_secs(8)))`，显卡保持打开；和 `App::start_hidden()` 一起用时，启动时就先打开。
- 隐藏期间每帧的函数仍会按需要运行（`ui.request_repaint_after(..)` 和 `waker.wake()` 照常有效），但不绘制；动态壁纸、视频和永不停止的动画都停住，角落里的短消息也停止倒计时，窗口回来后接着数。

```text
── BackgroundRelease  // What a window gives back while nobody sees it, and after how long. Set it with `App::background_release` for a hidden window and with `App::minimized_release` for a minimised one. All of it is made again when the window comes back, and looks the same.
enum BackgroundRelease {
    Keep,  // Nothing, so that it is back at once.
    Light(Duration),  // What is as large as the window, and pictures that are in memory as well. The graphics card stays open, so it is back within some hundredths of a second.
    Full(Duration),  // All that is on the graphics card. Opening that again takes a few tenths of a second, and about a second when the window was away for more than a minute.
    Deep(Duration),  // Also what is in memory only to save time: drawn letters, laid out text, and pictures that widgets have from files. The first picture afterwards takes a little longer still, and pictures from files fade in once they are read again.
}
实现: Copy Clone PartialEq Eq

ui.set_background_release(r: BackgroundRelease)  // Change what a hidden window gives back, see `App::background_release`.
ui.set_minimized_release(r: BackgroundRelease)  // The same for a minimised window, see `App::minimized_release`.
ui.release_memory()  // Give back all memory that can be filled again when it is needed: drawn letters, laid out text, pictures that are not in use, and what the graphics card has for them. Nothing on the screen changes, but the next frame takes a little longer, so do this once after something large was closed, and not all the time. A hidden or minimised window gives back everything, as with `BackgroundRelease::Deep`.
```

## 9. 语言

组件自带的文字（日历、右键菜单、朗读标签等）默认是英文。`ui.set_locale(Locale::CHINESE)` 换成简体中文，在 `App::setup` 里执行一次。别的语言从预设开始改，只写不同的地方：`Locale { week_start: Weekday::Monday, ..Locale::ENGLISH }`（英文预设从星期日开始，中文预设从星期一开始）。模式里的 `{year}`、`{month}`、`{day}`、`{weekday}` 会被填上。

```text
ui.set_locale(l: Locale)  // Language of everything the library writes itself: calendars, pickers, menus of text fields and the labels for screen readers. English unless you change it.
ui.locale() -> Locale
ui.tr(english: &str) -> Arc<str>  // One of the library's own English words in the language of the interface. Everything else comes back as it is.

── Locale  // Names of months and days, how dates are written, and the words the pickers use. Choose one for the whole interface with `Ui::set_locale`. For another language start from a preset and replace what differs. In patterns `{year}`, `{month}`, `{day}` and `{weekday}` are filled in.
struct Locale {
    months: [&'static str; 12],
    months_short: [&'static str; 12],  // For narrow places.
    weekdays: [&'static str; 7],  // Monday first.
    weekdays_short: [&'static str; 7],  // One or two letters, for the top of a calendar.
    week_start: Weekday,
    year: &'static str,  // Pattern for the year alone.
    year_month: &'static str,  // Pattern for the title of a calendar.
    date: &'static str,  // Pattern for a whole date.
    month_day: &'static str,  // Pattern for a date without the year.
    hour12: bool,  // Clocks show 1 to 12 and a half of the day.
    dates: DateText,
    drop: DropText,
    color: super::ColorText,
    wallpaper: super::WallpaperText,
    prices: [&'static str; 4],  // Opening, highest, lowest and closing price in a `CandleChart`.
    words: &'static [(&'static str, &'static str)],  // The other words that come with the library, such as the labels of close buttons, and what to write instead. `{}` stands for a name.
}
Locale::ENGLISH: Locale
Locale::CHINESE: Locale  // Simplified Chinese.
.format_date(d: Date) -> String  // The date written out, by the pattern `Locale::date`.
.format_range(r: DateRange) -> String  // A period; the year is left out at the start if it is the same.
实现: Copy Clone Default PartialEq Eq

── DateText  // Words calendars and clocks use. Part of `Locale`.
struct DateText {
    today: &'static str,
    choose_date: &'static str,
    choose_range: &'static str,
    clear: &'static str,
    previous: &'static str,
    next: &'static str,
    week: &'static str,  // Heading of the week numbers.
    hour: &'static str,
    minute: &'static str,
    am: &'static str,
    pm: &'static str,
}
实现: Copy Clone PartialEq Eq
```

## 10. 保存组件自己的状态

写组件时需要跨帧保存、又不想让调用者操心的东西，存在 id 下面。同一个 id 下每种类型各存一份，用别的类型去读只会得到默认值。组件不再显示时也不会删除，再出现时还是原来的状态。`DesktopLayer` 里存的，主窗口里读不到，反过来也一样。普通程序的数据不要放在这里，放进自己的结构体。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    let id = Id::new("details");
    let mut open: bool = ui.state(id);
    if ui.button("详情").clicked() {
        open = !open;
        ui.set_state(id, open);
    }
    ui.collapse("details", open, |ui| ui.label("很长的说明"));
}
```

```text
ui.state<T: Clone + Default + 'static>(id: Id) -> T  // A copy of the value stored under `id`.
ui.set_state<T: 'static>(id: Id, value: T)
ui.with_state<T: Default + 'static, R>(id: Id, f: impl FnOnce(&mut T) -> R) -> R  // Work on a value stored under `id`. It is created on first use and kept.
```

## 11. 位置和滚动

```text
ui.rect_of(id: Id) -> Option<Rect>  // What a node with this id looked like last frame, in layout coordinates.
ui.visible_rect(id: Id) -> Option<Rect>  // The part of a node that was visible last frame, in the same coordinates as `Ui::rect_of`. Long lists build only what lies in it.
ui.content_size_of(id: Id) -> Vec2  // Size of a clipping node's content last frame, padding included.
ui.scroll_into_view(id: Id)  // Bring a node into view in all scroll areas around it.
ui.scroll_offset(area: Id) -> Vec2  // How far an area is scrolled right now.
ui.scroll_to(area: Id, offset: Vec2)  // Scroll an area to an offset, smoothly.
ui.scroll_to_row(list: Id, row: usize)  // Bring a row of a `VirtualList` with this id into the middle of the view.
```

位置都是上一帧的。组件第一次出现时，`rect_of` 和 `visible_rect` 是 `None`，`content_size_of` 和 `scroll_offset` 是零。

## 12. 不开窗口测试界面

`synex_ui::testing::Harness` 在内存里运行界面：按标签点击、打字、快进动画、存成图片。时间只在你推动它的时候才走。

```rust
use synex_ui::prelude::*;
use synex_ui::testing::Harness;

fn counter(ui: &mut Ui, n: &mut u32) {
    if ui.button("加一").clicked() {
        *n += 1;
    }
}

// 在自己的项目里给它加上 #[test]
fn clicking_adds_one() {
    let mut n = 0;
    let mut build = |ui: &mut Ui| counter(ui, &mut n);
    let mut t = Harness::new(400.0, 300.0);
    t.settle(&mut build);                 // 等到什么都不再动
    t.click("加一", &mut build);           // 标签就是组件的名字
    assert!(t.get("加一").is_some());
    assert_eq!(n, 1);
}
```

- `t.save_png("shot.png")` 存下画面，需要显卡。`t.animating` 在界面静止后应当是 `false`；不是的话，有东西在不停地要求重画。
- 提示条的倒计时不算动画，要用 `t.run(秒数, ..)` 才会过去。
- 检查界面有没有真的停下来，没有偷偷耗电：`assert_eq!(t.idle(60.0, &mut build), 0)`。`idle` 让时间按真实窗口的方式过去，只在需要时才画，返回画了几帧。先调用一次 `t.settle(..)`。
- 测试里不会出现真的文件对话框，用 `t.answer_file_dialog(&["a.png"])` 回答；要模拟用户按了取消，写 `t.answer_file_dialog(&[""; 0])`（没有元素的列表；直接写 `&[]` 编译不过，因为推断不出类型）。它自己不运行界面，之后再调用一次 `t.settle(&mut build)`，程序才收到结果。没有打开的对话框时会 panic。
- 也没有真的托盘和通知：`t.tray()` 列出菜单，`t.choose_in_tray("退出", ..)` 点其中一项，`t.notifications` 是发出过的通知。打开过的网页在 `t.commands` 里。

清单里的 `Build` 就是 `&mut dyn FnMut(&mut Ui)`，也就是上面的 `&mut build`。

```text
── Harness  （synex_ui::testing::Harness）  // An interface without a window. Time only passes when you step it.
struct Harness {
    ui: Ui,
    window: WindowState,  // Pretend state of the window. It has the frame of the system at first; set `window.frameless` when the app is frameless, so that its title bar shows the title and the buttons.
    commands: Vec<WindowCommand>,  // Everything the interface asked the window to do.
    cursor: CursorIcon,
    ime: Option<Rect>,  // Caret position reported to the input method in the last frame.
    animating: bool,  // Whether the last frame asked for another one right away. The time that a toast has left does not count.
    notifications: Vec<(String, String)>,  // Messages of the system that the interface sent: title and text.
}
Harness::new(w: f32, h: f32)  // Size in logical pixels, one physical pixel each.
Harness::with_scale(w: f32, h: f32, scale: f32)
.wakes() -> usize  // How often other threads asked for a new frame, through `Ui::waker` or in the library itself.
.background(b: Background)  // Set the wallpaper at once, waiting for pictures to load.
.resize(w: f32, h: f32)
.step(dt: f32, build: Build)  // Run one frame that lasts `dt` seconds.
.idle(secs: f32, build: Build) -> usize  // Let `secs` seconds pass as in a window that nobody touches: there is only a frame when something moves, when a timer runs out, or when another thread asks for one. Returns how many there were, which is none for an interface that rests.
.run(secs: f32, build: Build)  // Run at 60 frames per second for `secs` seconds.
.settle(build: Build)  // Run until nothing moves any more, for at most ten seconds. Toasts stay where they are; use `run` to let their time pass.
.event(e: Event)
.move_to(p: Vec2)
.press()
.release()
.click_at(p: Vec2, build: Build)  // Click a point and let the interface settle.
.click(label: &str, build: Build)  // Click the widget with this label. Panics when there is none, listing all labels.
.right_click_at(p: Vec2, build: Build)
.drag(from: Vec2, to: Vec2, build: Build)  // Drag from one point to another in ten steps.
.key(mods: Modifiers, key: Key, build: Build)
.type_text(text: &str, build: Build)  // Type text, one character per frame.
.tray() -> Option<Vec<String>>  // The menu of the tray icon, one line each: `[x]` stands before what is checked, `(…)` around what is disabled, and what is in a submenu is indented. `None` while there is no icon.
.click_tray(build: Build)  // Click the tray icon with the left button.
.choose_in_tray(label: &str, build: Build)  // Choose something in the menu of the tray icon. Panics when it is not there or disabled.
.click_notification(title: &str, build: Build)  // Click the last notification with this title.
.file_dialog() -> Option<FileDialog>  // The file dialog that is open, if any. No real one ever appears in a test.
.answer_file_dialog(files: &[impl AsRef<Path>])  // Choose these files in the open file dialog; none cancel it. Panics when no dialog is open.
.with_desktop(w: f32, h: f32)  // Pretend that there is a desktop of this size for `DesktopLayer`s to float on, as on Windows. Without this they are part of the window, as on other systems.
.layer(key: impl Hash) -> Option<Rect>  // The part of the desktop that a layer covers, `None` while there is nothing on it.
.find_on_layer(key: impl Hash, label: &str) -> Rect  // Visible rectangle of the last widget with this label on a layer, on the desktop. Panics when there is none.
.layers() -> usize  // How many layers there are, also those with nothing on them.
.wants_keyboard(key: impl Hash) -> bool  // Whether a layer takes the keyboard from the program that has it: somebody types there, or something is open that Escape would close.
.layer_event(key: impl Hash, e: Event)  // Let something happen on a layer. Places are on the desktop. A pointer beside of what is on the layer goes to other programs, so it does not arrive.
.click_on_layer(key: impl Hash + Copy, label: &str, build: Build)  // Click the widget with this label on a layer and let the interface settle.
.layer_snapshot(key: impl Hash, desktop: Option<&Image>) -> Option<Image>  // Draw a layer as it looks on this desktop, or without one on nothing: a picture as large as `Harness::layer`. `None` while there is nothing on it.
.semantics() -> Vec<Semantics>  // Everything widgets said about themselves in the last frame.
.get(label: &str) -> Option<Semantics>
.id_of(label: &str) -> Option<Id>  // Id of the last widget with this label, for use with `Ui::rect_of`.
.find(label: &str) -> Rect  // Visible rectangle of the last widget with this label (the topmost, if several).
.draw()  // Draw the last frame and wait for the graphics card, without reading the picture back.
.snapshot() -> Image  // Draw the last frame to a picture. Needs a graphics card or a software driver.
.filmstrip(path: impl AsRef<Path>, area: Rect, frames: usize, dt: f32, build: Build)  // Record motion: `frames` pictures of `area`, `dt` seconds apart, side by side in one PNG file. Start the motion first, for example with `Harness::press`.
.save_png(path: impl AsRef<Path>)  // Save `Harness::snapshot` as a PNG file.
```

---

# 第二部分：组件

每个组件都是同一种写法：`组件::new(..)` → 链式设置 → `.show(ui, ..)`。常用的还有 `ui.xxx(..)` 简写，效果与默认设置相同。**忘记写 `.show(ui)` 就什么都不会出现**（菜单项 `MenuItem` 和 `ui.xxx` 简写除外）。

## 13. 文字和小件

### 13.1 `Label`：文字

简写按用途分：`ui.title` 最大标题，`ui.heading` 面板标题，`ui.subheading` 卡片标题，`ui.label` 正文，`ui.secondary` 较淡的说明，`ui.caption` 小字，`ui.code` 等宽。它们没有返回值。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, path: &str) {
    ui.heading("设置");
    ui.secondary("修改会立即生效");
    Label::new(path).ellipsis().tone(Tone::Secondary).show(ui);           // 一行，放不下就用 … 结尾
    Label::new("重要").text_size(20.0).weight(700).tone(Tone::Danger).show(ui);

    // 一段文字里的不同样式：range 是字节下标，必须落在字符边界上
    let text = "按 Enter 发送";
    let at = text.find("Enter").unwrap();
    let key = Span { weight: Some(700), mono: true, ..Span::new(at..at + 5) };
    Label::new(text).spans(vec![key]).show(ui);

    // 文字中间的链接：点击后用系统浏览器打开
    let text = "详见使用说明。";
    let at = text.find("使用说明").unwrap();
    Label::new(text).link(at..at + "使用说明".len(), "https://example.com/help").show(ui);
}
```

链接的目标不是网页时（例如 `"page:3"`），用 `show_links(ui)` 代替 `show(ui)`，它返回被点击的目标，由你处理。普通文字不能选中，需要让用户复制时见 [13.8](#138-uiselectable可以选中复制的文字)。

```text
── Label  // A piece of text.
Label::new(text: Text)
.font(f: TextStyle)  // A complete text style, usually one from the theme.
.text_size(s: f32)
.weight(w: u16)  // 100 (thin) to 900 (black).
.tone(t: Tone)
.color(c: Color)
.text_align(a: TextAlign)
.ellipsis()  // Stay on one line, ending with `…` when there is not enough room.
.max_lines(n: usize)  // Wrap, but cut off after this many lines.
.spans(s: Vec<Span>)  // Style parts of the text differently.
.selectable()  // Let the user select the text with the pointer and copy it. For several texts at once put them into `Ui::selectable`.
.link(range: Range<usize>, target: Text)  // Make part of the text a link; `range` is in bytes, like the one of a `Span`. A click opens `http`, `https` and `mailto` addresses in the browser. Use `Label::show_links` for links to somewhere inside of the app.
.id(id: Id)  // Give the label a fixed id.
.show(ui)
.show_links(ui) -> Option<Arc<str>>  // Like `Label::show`, but what a `link` does is up to you: returns the address of the one that was clicked.
+ 布局方法

── Tone  // Which text colour of the theme to use.
enum Tone { Primary, Secondary, Tertiary, Accent, Danger, Success, Warning, Custom(Color) }
.color(ui: &Ui) -> Color
实现: Copy Clone Default PartialEq

── Span  // Overrides for part of a text. `range` is in bytes and must lie on character boundaries.
struct Span {
    range: Range<usize>,
    color: Option<Color>,
    weight: Option<u16>,
    italic: bool,
    mono: bool,
    underline: bool,
    strike: bool,  // A line through the text.
}
Span::new(range: Range<usize>)
实现: Clone PartialEq

ui.title(text: Text)  // The biggest title.
ui.heading(text: Text)  // Title of a panel or section.
ui.subheading(text: Text)  // Title of a card or group.
ui.label(text: Text)  // Body text that wraps.
ui.secondary(text: Text)  // Quieter body text for explanations.
ui.caption(text: Text)  // Small print.
ui.code(text: Text)  // Fixed-width text.
```

### 13.2 图标

内置图标都是 `icons::名字` 常量（清单见 [25.6 节](#256-图标)）。也可以用 SVG 的 path 数据自己做，画布是 24×24。

```rust
use synex_ui::prelude::*;

const STAR: Icon = Icon::fill("M12 2l3 7h7l-6 4 2 7-6-4-6 4 2-7-6-4h7z");

fn build(ui: &mut Ui) {
    ui.icon(icons::HEART, 20.0);
    ui.icon_colored(STAR, 20.0, Color::hex(0xFFB800));
}
```

```text
ui.icon(icon: Icon, size: f32)  // An icon in the text colour.
ui.icon_colored(icon: Icon, size: f32, color: Color)
```

### 13.3 `Badge`：角标

数量为 0 时自动消失。`.on(ui, &响应)` 贴在刚放好的组件的角上，`.show(ui)` 单独放。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, unread: u64) {
    let inbox = ui.icon_button(icons::MAIL, "收件箱");
    Badge::count(unread).on(ui, &inbox);
    Badge::text("NEW").tone(Tone::Accent).show(ui);
}
```

```text
── Badge  // A dot, a number or a word that asks for attention. It pops when the number changes and disappears at zero.
Badge::dot()  // Only a dot: there is something new, no matter how much.
Badge::count(n: u64)  // A number; hidden at zero.
Badge::text(s: Text)  // A short word such as "NEW".
.tone(t: Tone)  // Red unless set.
.max(m: u64)  // Larger numbers are shown as this one with a plus. 99 unless set.
.show_zero()  // Show a zero instead of hiding.
.visible(on: bool)  // Pops in and out.
.corner(c: BadgeCorner)  // Where `Badge::on` puts it.
.offset(x: f32, y: f32)  // Move it from its usual place on the corner.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.on(ui, widget: &Response)  // Attach it to a corner of a widget that was just shown.
.show(ui)  // Show it by itself, in a row for example.
+ 布局方法

── BadgeCorner  // The corner of a widget a `Badge` sits on.
enum BadgeCorner { TopRight, TopLeft, BottomRight, BottomLeft }
实现: Copy Clone Default PartialEq Eq
```

### 13.4 `Chip`：标签片

用于标签、筛选、选项。`.removable()` 加一个叉；它先缩小消失，然后 `removed` 才为真，这时再从数据里删掉。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, only_mine: &mut bool, tags: &mut Vec<String>) {
    row().wrap().gap(8.0).show(ui, |ui| {
        ui.chip("未读", only_mine);
        Chip::new("只看我的").icon(icons::USER).toggle(ui, only_mine);
        tags.retain(|tag| !Chip::new(tag.as_str()).removable().show(ui).removed);
    });
}
```

```text
── Chip  // A small pill for tags, filters and choices.
Chip::new(label: Text)  // A chip with this label, which also is its identity.
.icon(i: Icon)  // Shown before the label.
.tint(c: Color)  // A colour of its own instead of the neutral fill and the accent colour.
.selected(on: bool)  // Filled with the accent colour or its tint. For choices you keep yourself; see also `Chip::toggle`.
.removable()  // Adds a cross. Delete and Backspace work too. The chip shrinks away first and then reports `ChipResponse::removed`.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.toggle(ui, on: &mut bool) -> ChipResponse  // Switch `on` with every click.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui) -> ChipResponse  // Show it and learn whether it was clicked or removed.
+ 布局方法

── ChipResponse  // What happened to a `Chip`.
struct ChipResponse {
    response: Response,  // Pointer and keyboard on the chip itself.
    removed: bool,  // The chip was removed and has finished leaving: take it out of your list now.
}
.clicked() -> bool  // Short for `response.clicked`.
实现: Copy Clone

ui.chip(label: Text, on: &mut bool) -> Response  // A pill that is on or off. See `Chip` for icons, colours and removing.
```

### 13.5 `Avatar`、`AvatarGroup`：头像

没有图片时显示名字的缩写：中文名是最后两个字（“王小明”显示“小明”），西文名是第一个和最后一个词的首字母；头像很小或在 `AvatarGroup` 里时只有一个字。颜色由名字决定。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    Avatar::new("Ada Lovelace").size(48.0).status(AvatarStatus::Online).show(ui);
    AvatarGroup::new(["Ada", "Grace", "Alan", "Edsger", "Barbara"]).max(4).show(ui);
}
```

```text
── Avatar  // A round picture of a person, or their initials on a colour that belongs to the name.
Avatar::new(name: Text)  // The name decides the initials and the colour.
.image(i: Image)  // A picture instead of the initials.
.size(s: f32)  // Diameter, 40 unless set.
.status(s: AvatarStatus)  // A coloured dot at the lower right.
.ring(c: Color)  // A coloured ring with a gap, for a story or whoever is speaking.
.color(c: Color)  // Instead of the colour derived from the name.
.clickable()  // React to clicks and take the keyboard focus.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.show(ui) -> Response  // The response only reports clicks when it is `clickable`.
+ 布局方法
实现: Clone

── AvatarStatus  // Whether somebody can be reached; the dot on an `Avatar`.
enum AvatarStatus { Online, Away, Busy, Offline }
实现: Copy Clone PartialEq Eq

── AvatarGroup  // Several avatars that overlap to save space and spread out under the pointer.
AvatarGroup::new<T: Into<Arc<str>>>(names: impl IntoIterator<Item = T>)  // Takes names; use `AvatarGroup::avatars` for pictures.
AvatarGroup::avatars(people: impl IntoIterator<Item = Avatar>)  // Takes finished avatars, with pictures or colours of their own.
.avatar_size(s: f32)  // Diameter of each avatar, 36 unless set.
.max(n: usize)  // Show this many at most and the number of the others in a last circle. 5 unless set.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.show(ui) -> Response  // The response tells whether the group as a whole is hovered or clicked.
+ 布局方法

ui.avatar(name: Text) -> Response  // A round avatar with the initials of a name.
```

### 13.6 `Kbd`：键帽

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    ui.kbd("Ctrl+K");
    Kbd::new("Ctrl+Shift+P").small().show(ui);
}
```

```text
── Kbd  // Key caps for a shortcut: `Kbd::new("Ctrl+Shift+K")`. Names of arrow keys, Enter and the like become their signs.
Kbd::new(shortcut: impl AsRef<str>)  // Keys joined by `+`. A plus key itself is written last, as in `Ctrl++`.
.pressed(on: bool)  // Draw the caps pushed down, for example while the keys are held.
.small()  // For menus and tooltips.
.show(ui)  // Draws one key cap after the other.
+ 布局方法

ui.kbd(shortcut: impl AsRef<str>)  // Key caps: `ui.kbd("Ctrl+K")`.
```

### 13.7 `Link`：链接

只报告被点击，要不要打开网页由你决定，用 `ui.open_url(..)`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    if Link::new("查看说明").icon(icons::LINK).external().show(ui).clicked() {
        ui.open_url("https://example.com/help");
    }
}
```

```text
── Link  // Text that leads somewhere. An underline grows below it under the pointer and leaves on the other side.
Link::new(label: Text)  // A link with this text.
.icon(i: Icon)  // Icon before the text.
.external()  // An arrow that says the target is outside of this app.
.font(f: TextStyle)  // Another font, to match the text around it.
.color(c: Color)  // The accent colour by default.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui) -> Response  // Draw the link; `clicked` tells when to follow it.
+ 布局方法

ui.link(label: Text) -> Response  // Text that leads somewhere when it is clicked.
```

### 13.8 `ui.selectable`：可以选中复制的文字

里面的所有文字连成一片：拖动选择，双击选词，三击选一段，`Shift` 加点击延长，`Ctrl+A`、`Ctrl+C`，右键菜单。里面可以照常放布局和别的组件，按钮、输入框上的文字不参与选择。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, answer: &str) {
    ui.selectable(|ui| {
        ui.subheading("回答");
        ui.label(answer);
        ui.caption("由程序生成");
    });
    Label::new("订单号 20261224").selectable().show(ui);      // 只有这一段
    if let Some(text) = ui.selected_text() {
        ui.caption(format!("选中了 {} 个字", text.chars().count()));
    }
}
```

需要自己的布局或固定的 id 时用 `Selectable::new()`。

```text
── Selectable  // Everything inside can be selected with the pointer and copied, across several texts, as on a web page. For a single text there is `Label::selectable`. Dragging selects, a double click takes a word and a third click the paragraph, Shift goes on from where the selection began. Ctrl+C copies, Ctrl+A takes everything in the area, and a right click offers both. Buttons and other widgets inside work as usual.
Selectable::new()  // Children below each other, 10 px apart.
.id(id: Id)
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法
实现: Default

ui.selectable<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // Texts below each other that can be selected and copied together, see `Selectable`.
ui.selected_text() -> Option<String>  // What the user selected outside of text fields, if anything.
```

### 13.9 `Markdown`：显示整篇内容

标题、粗体、斜体、删除线、行内代码、链接、列表、任务、引用、表格、分隔线、图片和带颜色的代码块（带复制按钮）。文字可以选中复制。适合更新日志、帮助、AI 的回答；内容一边增加一边显示也没有问题。很长的内容放在 `ScrollArea` 里，只排版看得见的部分。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, answer: &str) {
    ScrollArea::vertical().fill().show(ui, |ui| {
        ui.markdown(answer);                                  // 最简单的写法

        // 自己处理一部分链接；网页仍由库打开
        if let Some(target) = Markdown::new("看[第三页](page:3)").text_size(16.0).show(ui) {
            println!("{target}");                             // page:3
        }
    });
}
```

- 网页链接直接用系统浏览器打开。内容不可信、又想先问一句时，用 `.open_links(false)`，所有链接都由 `show` 返回。
- 图片默认只显示为链接。`.folder("文档目录")` 允许显示该目录里的图片，`.images(|url| ..)` 自己提供。库不会联网下载图片。
- 不支持 HTML（原样显示）、脚注和数学公式。

```text
── Markdown  // A text with Markdown: headings, **bold**, *italic*, ~~struck through~~, `code`, links, lists in lists, tasks, quotes, tables, pictures and blocks of code with colours and a button to copy them. All of it can be selected and copied, see `Selectable`. A text that is still growing, such as the answer of an assistant, can be shown while it arrives. It is as high as its content; put it into a `ScrollArea` if that may be more than fits. Web addresses open in the browser. Any other link is returned when it is clicked, so that `[settings](page:settings)` can lead to a place in the app: HTML is shown as text and formulas are not drawn. Nothing is loaded from the internet: pictures come from `folder` or `images`, and others are shown as a link.
Markdown::new(text: Text)
.text_size(px: f32)  // Size of the normal text; headings and distances follow. 14 in the themes of the library.
.line_breaks()  // Every line break in the text is one on the screen, as in a chat. Otherwise it takes an empty line to begin a new paragraph.
.selectable(on: bool)  // `false`: the text cannot be selected, for example on a card that is clicked as a whole.
.open_links(on: bool)  // `false`: also return web addresses instead of opening them.
.folder(path: impl Into<PathBuf>)  // Where the files of pictures are, `![](chart.png)`. Only files inside of it are shown.
.images(find: impl Fn(&str) -> Option<Image> + 'a)  // Pictures by their address. It is asked in every frame, so keep them in a map.
.id(id: Id)
.show(ui) -> Option<Arc<str>>  // Returns the address of a link that was clicked and that the library did not open.
+ 布局方法

ui.markdown(text: Text) -> Option<Arc<str>>  // A text with Markdown, see `Markdown`. Returns the link that was clicked, unless it is a web address, which opens in the browser.
```

## 14. 按钮

### 14.1 `Button`

一个页面只有一个主要操作用 `.prominent()`（简写 `ui.primary_button`）。会造成破坏的操作用 `.danger(ui)`。工具栏、表格行里用 `.plain()` 或 `.small()`。只有图标的按钮必须给出名字，供朗读和测试使用。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, ready: bool) {
    ui.row(|ui| {
        if ui.primary_button("保存").clicked() { /* … */ }
        ui.button("取消");
        Button::new("删除").icon(icons::TRASH).danger(ui).show(ui);
        Button::new("继续").trailing_icon(icons::ARROW_RIGHT).enabled(ready).show(ui);
        ui.icon_button(icons::SETTINGS, "设置").tooltip(ui, "打开设置");
        Button::icon_only(icons::PLAY, "播放").prominent().large().show(ui);
    });
}

/// 自己的样子
fn own(ui: &mut Ui, saving: bool) {
    Button::new("保存").loading(saving).show(ui);                                   // 文字换成转圈，点不动，大小不变
    Button::new("开始").control_height(56.0).radius(14.0).show(ui);
    Button::new("渐变").glass(Fill::horizontal(Color::hex(0x7C3AED), Color::hex(0xDB2777))).show(ui);
}
```

`.material(..)` 换材质但保留按钮的层次感，`.glass(..)` 则原样使用你给的玻璃、颜色或渐变，文字颜色会自动选看得清的。

```text
── Button  // A push button made of glass. It lights up under the pointer, gives way when pressed and wobbles back.
Button::new(label: Text)
Button::icon_only(icon: Icon, label: Text)  // A round button with only an icon. The label is for screen readers.
.icon(i: Icon)  // Icon before the text.
.trailing_icon(i: Icon)  // Icon after the text.
.prominent()  // The main action: glass tinted with the accent colour.
.danger(ui: &Ui)  // An action that destroys something.
.tinted(c: Color)  // Glass in your own colour.
.plain()  // No surface until the pointer is over it.
.glass(g: impl Into<Glass>)  // Your own glass or colour for it. The words are light or dark to match. To change what it is made of and keep the rest, use `Styled::material`.
.control_height(h: f32)  // Another height than the three sizes have. Words, icon and padding follow.
.loading(on: bool)  // Something is going on: a spinner takes the place of the words, and clicks do nothing. The button stays as large as it is.
.control_size(s: ControlSize)
.small()
.large()
.radius(r: f32)  // Corner radius; buttons are fully round by default. For all of them there is `Theme::control_radius`.
.enabled(on: bool)
.id(id: Id)
.show(ui) -> Response
+ 布局方法

── ControlSize  // Size of a control.
enum ControlSize { Small, Medium, Large }
实现: Copy Clone Default PartialEq Eq

ui.button(label: Text) -> Response
ui.primary_button(label: Text) -> Response  // The main action of a view.
ui.icon_button(icon: Icon, label: Text) -> Response  // A round button with an icon. The label is for screen readers.
```

### 14.2 `ToggleButton`、`ToggleGroup`：保持按下的按钮

`ToggleGroup` 是一条玻璃里的几个互相独立的开关，适合粗体、斜体。几个选项里只能选一个的，用 [`Segmented`](#154-segmented分段选择)。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, pinned: &mut bool, bold: &mut bool, italic: &mut bool) {
    ToggleButton::new("置顶").icon(icons::BOOKMARK).show(ui, pinned);
    ToggleGroup::new().label("格式").show(ui, |bar| {
        bar.toggle(icons::BOLD, "粗体", bold);
        bar.toggle(icons::ITALIC, "斜体", italic);
    });
}
```

```text
── ToggleButton  // A glass button that stays lit until it is pressed again.
ToggleButton::new(label: Text)  // A button with this label.
ToggleButton::icon_only(icon: Icon, label: Text)  // A round button with only an icon. The label is for screen readers.
.icon(i: Icon)  // Icon before the text.
.tint(c: Color)  // Colour while on; the accent colour by default.
.control_size(s: ControlSize)  // Height and text size.
.small()  // For tight places.
.large()  // For the main control of a view.
.radius(r: f32)  // Corner radius. Unless set it is that of the theme, which is fully round by default.
.show(ui, on: &mut bool) -> Response  // Show it. A click flips `on`.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

── ToggleGroup  // Independent toggles side by side in one bar of glass, as for text formatting. Neighbours that are on flow together into one drop.
ToggleGroup::new()  // An empty bar.
.label(text: Text)  // Name of the bar for assistive technology.
.control_size(s: ControlSize)  // Height and text size.
.show<R>(ui, f: impl FnOnce(&mut ToggleGroupBar) -> R) -> R  // Add the toggles inside `f`.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法
实现: Default

── ToggleGroupBar  // Adds toggles to a `ToggleGroup`.
.toggle(icon: Icon, label: Text, on: &mut bool) -> Response  // One toggle. The label is for screen readers.
.separator()  // A thin line between groups of toggles.

ui.toggle_button(label: Text, on: &mut bool) -> Response  // A button that stays lit until it is pressed again. See `ToggleButton`.
```

### 14.3 `SpeedDial`：展开更多操作的圆按钮

`open` 由你保存。`picked` 是选中的操作的序号，从 0 开始。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool) {
    let dial = SpeedDial::new(icons::PLUS, "新建")
        .action(icons::EDIT, "笔记")
        .action(icons::CAMERA, "照片")
        .show(ui, open);
    if dial.picked == Some(0) { /* 新建笔记 */ }
}
```

```text
── SpeedDial  // A round button from which further actions bud off like drops of liquid.
SpeedDial::new(icon: Icon, label: Text)  // The label is for screen readers.
.action(icon: Icon, label: Text)  // Add an action. The first one ends up closest to the button; at most twelve are shown, fewer in a small window.
.side(s: Side)  // Where the actions go; up by default.
.diameter(px: f32)  // Diameter of the button.
.tinted(c: Color)  // Colour of the button; the accent colour by default.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui, open: &mut bool) -> SpeedDialResponse  // Draw the button, and its actions while `open`. Escape, a click elsewhere and choosing an action set `open` back to `false`.
+ 布局方法

── SpeedDialResponse  // What happened to a `SpeedDial`.
struct SpeedDialResponse {
    response: Response,  // The round button itself.
    picked: Option<usize>,  // The action the user chose.
}
实现: Copy Clone
```

## 15. 开关和单选

### 15.1 `Switch`：开关

标签在前，开关在后；在竖排里会撑满一行，适合设置页。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, wifi: &mut bool, dnd: &mut bool) {
    if ui.switch("Wi-Fi", wifi).changed() { /* *wifi 已经是新的值 */ }
    Switch::new("勿扰模式").description("不显示通知").show(ui, dnd);
}
```

```text
── Switch  // An on/off switch. The knob is a drop of glass that can be clicked or dragged; while it is held it swells, turns clear and bends the track below it.
Switch::new(label: Text)  // The label is shown in front of the switch. It may be empty, but then assistive technology has no name for it.
.description(text: Text)  // A quieter line below the label.
.label_end()  // Put the label behind the switch.
.tint(c: Color)  // Colour of the track when on; the accent colour by default.
.show(ui, on: &mut bool) -> Response  // Show it. A click or a drag flips `on`.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.switch(label: Text, on: &mut bool) -> Response  // An on/off switch behind a label. See `Switch`.
```

### 15.2 `Checkbox`：勾选框

“全选”用 `.mixed(部分选中)`：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, agree: &mut bool, files: &mut [bool]) {
    ui.checkbox("我同意", agree);
    let n = files.iter().filter(|f| **f).count();
    let mut all = n == files.len();
    if Checkbox::new("全部文件").mixed(n > 0 && !all).show(ui, &mut all).changed() {
        files.fill(all);
    }
}
```

```text
── Checkbox  // A box to tick. The check mark is drawn like with a pen.
Checkbox::new(label: Text)  // A box with this label.
.description(text: Text)  // A quieter line below the label.
.mixed(on: bool)  // Show a dash that means "partly", whatever the value is. A click then ticks the box.
.show(ui, on: &mut bool) -> Response  // Show it. A click flips `on`.
.show_mixed(ui, value: &mut Option<bool>) -> Response  // For a value that can be on, off or partly on (`None`). Clicks lead from `None` to on.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.checkbox(label: Text, on: &mut bool) -> Response  // A box to tick. See `Checkbox`.
```

### 15.3 `Radio`、`RadioGroup`：单选

选项是一串文字时用 `RadioGroup`（值是 `usize` 下标，支持方向键）；值是枚举时用 `Radio`。

```rust
use synex_ui::prelude::*;

#[derive(Clone, PartialEq)]
enum Sort { Name, Date }

fn quality(ui: &mut Ui, quality: &mut usize) {
    RadioGroup::new(["低", "中", "高"]).label("画质").show(ui, quality);
}

fn sort(ui: &mut Ui, sort: &mut Sort) {
    ui.radio("按名称", sort, Sort::Name);
    ui.radio("按日期", sort, Sort::Date);
}
```

```text
── Radio  // One of several options that exclude each other. For a plain list of options, `RadioGroup` is shorter and also understands the arrow keys.
Radio::new(label: Text)  // One option with this label.
.description(text: Text)  // A quieter line below the label.
.show<T: PartialEq + Clone>(ui, value: &mut T, this: T) -> Response  // Selected while `value` equals `this`; a click sets it.
.show_selected(ui, selected: bool) -> Response  // Without a value: `changed` of the response is set when the user picks it.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

── RadioGroup  // Several radio buttons for one choice. Tab enters and leaves the group, the arrow keys move inside it.
RadioGroup::new(options: impl IntoIterator<Item = Text>)  // One radio button per option.
.label(text: Text)  // Name of the whole group for assistive technology.
.descriptions(texts: impl IntoIterator<Item = Text>)  // A quieter line below each option.
.disabled_options(which: impl IntoIterator<Item = usize>)  // These options are shown faintly and cannot be chosen.
.horizontal()  // Options side by side, wrapping when there is no room.
.show(ui, selected: &mut usize) -> Response  // `selected` is the index of the chosen option; anything out of range selects none.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.radio<T: PartialEq + Clone>(label: Text, value: &mut T, this: T) -> Response  // One of several options: selected while `value` equals `this`. See `Radio`.
```

### 15.4 `Segmented`：分段选择

2～5 个短选项里选一个，高亮是一滴会流动的玻璃。`.disabled_options([2])` 停用其中几个，`RadioGroup` 也有；方向键和拖动都会跳过它们。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, range: &mut usize, view: &mut usize) {
    Segmented::new(["日", "周", "月"]).show(ui, range);
    Segmented::new(["列表", "网格"]).icons([icons::LIST, icons::GRID]).hide_labels().show(ui, view);
}
```

```text
── Segmented  // A row of options, one of which is chosen. The highlight is a drop of glass that flows to the new option and can be dragged across all of them.
Segmented::new(options: impl IntoIterator<Item = Text>)  // One segment per option.
.icons(icons: impl IntoIterator<Item = Icon>)  // One icon per option, in front of its label.
.hide_labels()  // Show only the icons. Options without an icon keep their label.
.label(text: Text)  // Name of the control for assistive technology.
.disabled_options(which: impl IntoIterator<Item = usize>)  // These options are shown faintly and cannot be chosen.
.fit()  // Every option as wide as its content. By default all are equally wide.
.tinted()  // Highlight in the accent colour.
.control_size(s: ControlSize)  // Height and text size.
.small()  // For tight places.
.large()  // For the main control of a view.
.show(ui, selected: &mut usize) -> Response  // `selected` is the index of the chosen option; anything out of range selects none.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法
```

## 16. 数值

滑块类的值是 `f32`，`Stepper` 是 `i32`，`NumberField` 是 `f64`。拖动过程中每一帧 `changed()` 都可能为真。只想在改完以后处理一次（例如保存），不要只看 `resp.drag_stopped`：按一下轨道、用键盘、滚轮、双击复位都不算拖动。先记下改过，等松开了再处理：`if resp.changed() { *dirty = true; }`，然后 `if *dirty && !resp.pressed { *dirty = false; /* 保存 */ }`。

### 16.1 `Slider`、`ThickSlider`、`RangeSlider`：滑块

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, volume: &mut f32, size: &mut f32, light: &mut f32, price: &mut (f32, f32)) {
    ui.slider("音量", volume, 0.0..=1.0);
    Slider::new(8.0..=48.0)
        .label("字号")
        .step(1.0)
        .format(|v| format!("{v:.0} px"))
        .default_value(14.0)                 // 双击回到这个值
        .show(ui, size);
    ThickSlider::new(0.0..=1.0).label("亮度").icon(icons::SUN).show(ui, light);        // 控制中心那种粗滑条
    RangeSlider::new(0.0..=500.0).label("价格").format(|v| format!("¥{v:.0}")).show(ui, price);
}
```

竖着的 `Slider`（`.vertical()`）把名称写在下面，不显示当前的值（拖动时的气泡除外）。

```text
── Slider  // Picks a value from a range. The knob is a drop of glass that swells and turns into a clear magnifying lens while it is dragged. Click the track to move the knob there, double-click to go back to `default_value`. With the keyboard: arrow keys (with Shift in larger steps), Page Up and Page Down, Home and End.
Slider::new(range: RangeInclusive<f32>)  // A slider over this range.
.label(text: Text)  // Shown above the slider, with the current value at the other end of the line. A vertical one has it below, without the value.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.hide_value()  // Do not show the value next to the label.
.hide_bubble()  // Do not show the value above the knob while dragging.
.step(v: f32)  // Only allow multiples of `v`, counted from the start of the range.
.ticks()  // Mark the steps on the track.
.icons(low: Icon, high: Icon)  // Pictures for the low and the high end.
.format(f: impl Fn(f32) -> String + 'static)  // How the value is written.
.default_value(v: f32)  // A double click goes back to this value.
.fill_from(v: f32)  // Colour the track from this value to the knob instead of from the start, for values that go both ways from a neutral middle.
.vertical()  // Bottom to top. Give it a height if 160 px is not right.
.tint(c: Color)  // Colour of the track; the accent colour by default.
.show(ui, value: &mut f32) -> Response  // Show it. The value only changes when the user changes it.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

── ThickSlider  // The tall bar of a control centre, for volume or brightness. Drag anywhere on it; pulled past its end it stretches a little.
ThickSlider::new(range: RangeInclusive<f32>)  // A vertical bar over this range.
.horizontal()  // Left to right instead of bottom to top.
.thickness(v: f32)  // Width of a vertical bar, height of a horizontal one.
.label(text: Text)  // Name for assistive technology; it is not drawn.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.icon(i: Icon)  // Shown at the low end.
.step(v: f32)  // Only allow multiples of `v`, counted from the start of the range.
.tint(c: Color)  // Colour of the filled part; white by default.
.format(f: impl Fn(f32) -> String + 'static)  // How the value is written for assistive technology.
.show(ui, value: &mut f32) -> Response  // Show it. The value only changes when the user changes it.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

── RangeSlider  // Picks a lower and an upper value with two knobs, which cannot pass each other.
RangeSlider::new(range: RangeInclusive<f32>)  // A slider over this range.
.label(text: Text)  // Shown above the slider, with both values at the other end of the line.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.hide_value()  // Do not show the values next to the label.
.step(v: f32)  // Only allow multiples of `v`, counted from the start of the range.
.ticks()  // Mark the steps on the track.
.min_gap(v: f32)  // Smallest distance between the two values.
.format(f: impl Fn(f32) -> String + 'static)  // How a value is written.
.tint(c: Color)  // Colour of the track; the accent colour by default.
.show(ui, value: &mut (f32, f32)) -> Response  // Show it with its lower and upper value.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.slider(label: Text, value: &mut f32, range: RangeInclusive<f32>) -> Response  // Picks a value from a range. See `Slider`.
ui.range_slider(label: Text, value: &mut (f32, f32), range: RangeInclusive<f32>) -> Response  // Picks a lower and an upper value. See `RangeSlider`.
```

### 16.2 `Stepper`：加减按钮

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, guests: &mut i32, delay: &mut i32) {
    ui.stepper("人数", guests, 1..=12);
    Stepper::new(0..=500).label("延迟").step(10).format(|v| format!("{v} ms")).show(ui, delay);
}
```

```text
── Stepper  // A whole number between a minus and a plus button, in one pill of glass. Holding a button repeats faster and faster; the digits roll like those of an odometer.
Stepper::new(range: RangeInclusive<i32>)  // A stepper over this range.
.label(text: Text)  // Shown in front of the stepper.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.description(text: Text)  // A quieter line below the label.
.step(v: i32)  // How much one click adds.
.format(f: impl Fn(i32) -> String + 'static)  // How the value is written. Digits roll wherever they are in the text.
.control_size(s: ControlSize)  // Height and text size.
.small()  // For tight places.
.show(ui, value: &mut i32) -> Response  // Show it. The value only changes when the user changes it.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.stepper(label: Text, value: &mut i32, range: RangeInclusive<i32>) -> Response  // A whole number with minus and plus buttons. See `Stepper`.
```

### 16.3 `Knob`：旋钮

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, gain: &mut f32) {
    Knob::new(-12.0..=12.0).label("增益").fill_from(0.0).default_value(0.0).show(ui, gain);
}
```

```text
── Knob  // A rotary control. Drag up or down (with Shift for fine steps), turn the wheel over it, or use the arrow keys. A double click goes back to `default_value`.
Knob::new(range: RangeInclusive<f32>)  // A knob over this range.
.label(text: Text)  // Shown below the knob.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.diameter(v: f32)  // Diameter including the arc.
.step(v: f32)  // Only allow multiples of `v`, counted from the start of the range.
.format(f: impl Fn(f32) -> String + 'static)  // How the value in the middle is written.
.default_value(v: f32)  // A double click goes back to this value.
.fill_from(v: f32)  // Light the arc from this value instead of from the start.
.tint(c: Color)  // Colour of the arc; the accent colour by default.
.show(ui, value: &mut f32) -> Response  // Show it. The value only changes when the user changes it.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.knob(label: Text, value: &mut f32, range: RangeInclusive<f32>) -> Response  // A rotary control. See `Knob`.
```

### 16.4 `Rating`：星级

再点一次当前的分数会清零。只显示时用 `.read_only()`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, stars: &mut f32) {
    Rating::new(5).label("评分").half_steps().show(ui, stars);
    Rating::new(5).read_only().show(ui, &mut 4.3);
}
```

```text
── Rating  // Stars to give a mark with. They light up under the pointer, and a small bounce runs through them when one is clicked. Clicking the current mark again takes it back.
Rating::new(max: usize)  // Up to `max` stars, at most 50.
.label(text: Text)  // Name for assistive technology; it is not drawn.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.half_steps()  // Allow half stars.
.read_only()  // Only show the value, which may be any fraction.
.star_size(v: f32)  // Size of a star.
.icons(empty: Icon, full: Icon)  // Other pictures, such as hearts.
.tint(c: Color)  // Colour of the lit stars.
.show(ui, value: &mut f32) -> Response  // Show it. The value goes from 0 to the number of stars.
.enabled(on: bool)  // `false` fades the control and makes it ignore the user.
.id(id: Id)  // Use this id instead of one made from the label.
+ 布局方法

ui.rating(label: Text, stars: &mut f32) -> Response  // One to five stars. See `Rating`.
```

## 17. 文字输入

`show` 返回 `TextResponse`：可以直接当 `Response` 用（`.changed()`），另外有 `submitted`（按了回车）和 `lost_focus`（刚离开，适合这时校验或保存）。支持中文输入法、选择、撤销、复制粘贴。

```text
── TextResponse  // What a text field reports.
struct TextResponse {
    response: Response,  // `changed` is set in the frame in which the user changed the text.
    submitted: bool,  // Enter was pressed.
    lost_focus: bool,  // The keyboard focus went elsewhere in this frame.
}
实现: Copy Clone Deref
```

`TextField`、`TextArea`、`NumberField`、`ComboBox`、`TokenField`、`ShortcutField` 都有这一组**输入框共用方法**（`PinField` 只有 17.4 里列出的几个）：

```text
.placeholder(s: Text)  // Shown while the field is empty.
.label(s: Text)  // Name of the field, above it.
.help(s: Text)  // An explanation below the field.
.error(s: Option<Text>)  // What is wrong with the value, in place of the help. The field shakes when it appears.
.enabled(on: bool)
.glass()  // Made of glass instead of a recess, for use directly on the wallpaper.
.bare()  // Without a surface, a line or a light of its own: only the text and the caret. For a field inside a capsule or a bar that already is its frame. An error still shakes it and shows its message.
.autofocus()  // Take the keyboard focus when shown for the first time.
.control_size(s: ControlSize)
.radius(r: f32)  // Corner radius; by default it follows the height.
.small()  // For tight places.
.large()  // For the main field of a view.
.id(id: Id)
```

### 17.1 `TextField`：单行

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, name: &mut String, port: &mut String, pass: &mut String) {
    let r = TextField::new().label("名字").placeholder("怎么称呼你").show(ui, name);
    if r.submitted { /* 按了回车 */ }

    let bad = !port.is_empty() && port.parse::<u16>().is_err();
    TextField::new().label("端口").filter(|c| c.is_ascii_digit()).error(bad.then_some("0 到 65535")).show(ui, port);

    ui.password_field("密码", pass);
}
```

`.search()` 是圆形的搜索框，按 Esc 清空。`.glass()` 用在没有面板、直接放在壁纸上的时候。

```text
── TextField  // A line of text the user can edit.
TextField::new()
.floating()  // Keep the label inside the field; it moves up when there is text.
.icon(i: Icon)  // Icon before the text.
.trailing_icon(i: Icon)  // Icon after the text.
.prefix(s: Text)  // Fixed text before the value, such as `https://`.
.suffix(s: Text)  // Fixed text after the value, such as a unit.
.clearable()  // A small button empties the field.
.password()  // Show dots, with a button that reveals the text. It can only be copied while it is revealed, and input methods stay off so that they cannot learn it.
.search()  // A round field with a magnifying glass. Escape empties it.
.max_length(n: usize)  // Longest text in characters. More cannot be typed or pasted.
.counter()  // Show how long the text is, together with the maximum.
.filter(f: impl Fn(char) -> bool + 'static)  // Only accept some characters. Full-width forms of accepted ones are converted.
.read_only(on: bool)  // The text can be selected and copied but not changed.
.font(f: TextStyle)  // Another font for the text.
.show(ui, value: &mut String) -> TextResponse
+ 输入框共用方法
+ 布局方法
实现: Default

ui.text_field(placeholder: Text, value: &mut String) -> TextResponse  // A line of text the user can edit.
ui.password_field(placeholder: Text, value: &mut String) -> TextResponse  // A text field that shows dots.
ui.search_field(placeholder: Text, value: &mut String) -> TextResponse  // A round field with a magnifying glass.
```

### 17.2 `TextArea`：多行

默认回车换行、Ctrl+回车提交；聊天输入框用 `.submit_on_enter()`，这时 Shift+回车换行。不写 `.rows(..)` 时至少显示 3 行，超过 8 行开始滚动。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, note: &mut String, message: &mut String) {
    TextArea::new().placeholder("备注").rows(3, 8).max_length(500).counter().show(ui, note);
    if TextArea::new().rows(1, 5).submit_on_enter().show(ui, message).submitted {
        message.clear();
    }
}
```

```text
── TextArea  // Text of several lines. It wraps, grows with its content and then scrolls.
TextArea::new()
.rows(min: usize, max: usize)  // Lines that are always shown, and lines after which the text scrolls: 3 and 8 unless set.
.counter()  // Show how long the text is, together with the maximum.
.max_length(n: usize)  // Longest text in characters. More cannot be typed or pasted.
.filter(f: impl Fn(char) -> bool + 'static)  // Only accept some characters.
.read_only(on: bool)  // The text can be selected and copied but not changed.
.font(f: TextStyle)  // Another font for the text, for example `theme.mono`.
.submit_on_enter()  // Enter submits, as in a chat, and Shift+Enter breaks the line. Without this Ctrl+Enter submits.
.show(ui, value: &mut String) -> TextResponse
+ 输入框共用方法
+ 布局方法
实现: Default

ui.text_area(placeholder: Text, value: &mut String) -> TextResponse  // Text of several lines that grows with its content.
```

### 17.3 `NumberField`：数字

打字时，只要读得出数字并且在范围内，就立刻写进 `value`（`changed()` 为真）；超出范围的数到按回车或离开时才改成最近的允许值，留空或读不出数字时，回到最后一个读得出并且在范围内的数，也就是 `value` 现在的值（不一定是开始编辑时的值：没有范围时，把 120 一个字一个字删空再按回车，得到的是 1）。Esc 回到开始编辑时的值。左右拖动名称也能改，按住 Shift 快十倍，按住 Alt 细十倍。不写 `.range(..)` 就没有上下限，`.step(..)` 默认是 1，小数位数由它决定。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, width: &mut f64) {
    NumberField::new().label("宽度").range(0.0..=4096.0).step(1.0).suffix("px").show(ui, width);
}
```

```text
── NumberField  // A number with small buttons to step it. The label can be dragged sideways to change the value, Up and Down step it, and Shift makes steps ten times larger.
NumberField::new()
.range(r: impl RangeBounds<f64>)  // Smallest and largest value; either end may be left open.
.step(s: f64)  // How much one step changes the value.
.decimals(n: usize)  // Digits after the point. Taken from the step if not set.
.prefix(s: Text)  // A short text inside the field before the number. It can be dragged as well.
.suffix(s: Text)  // The unit.
.hide_steppers()  // Leave out the step buttons.
.show(ui, value: &mut f64) -> TextResponse
+ 输入框共用方法
+ 布局方法
实现: Default
```

### 17.4 `PinField`：验证码

填满最后一格的那一帧 `submitted` 为真。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, code: &mut String, wrong: &mut bool) {
    let r = PinField::new(6).group(3).error(wrong.then_some("验证码不对")).show(ui, code);
    if r.submitted {
        *wrong = code != "123456";
    }
}
```

```text
── PinField  // Separate boxes for a one-time code. Pasting fills all of them. `submitted` is reported in the frame in which the last box is filled.
PinField::new(length: usize)  // `length` boxes, at most 32.
.label(s: Text)  // Name of the field, above it.
.help(s: Text)  // An explanation below the boxes.
.error(s: Option<Text>)  // What is wrong with the code. The boxes shake when it appears.
.group(n: usize)  // A dash after every `n` boxes.
.letters()  // Accept letters as well as digits. They are turned into capitals.
.masked()  // Show dots.
.enabled(on: bool)
.autofocus()  // Take the keyboard focus when shown for the first time.
.id(id: Id)
.show(ui, value: &mut String) -> TextResponse
+ 布局方法
```

### 17.5 `ComboBox`：带建议的输入框

值是 `String`。默认只能是选项之一或空：打字只是筛选，点一项、按回车，或者打字后按 Tab 才会写进 `value`；没有选就点到别处，文字恢复成原来的值。例外：把文字全部删掉会立刻把 `value` 写成空字符串（`changed()` 为真），之后不选就点到别处，也不会回到以前的选项；不允许为空时，自己记住上一个值。`.free_text()` 允许任意文字，每打一个字都写进 `value`。列表默认最多露出 7 行（`.max_rows(n)`）。选项固定、不需要打字时用 [`Select`](#181-selectmultiselect下拉选择)。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, city: &mut String) {
    ComboBox::new(&["北京", "上海", "深圳"]).label("城市").placeholder("选择或输入").show(ui, city);
}
```

```text
── ComboBox  // A text field with a list of suggestions that shrinks while typing. The value is always one of the options, or empty, unless `ComboBox::free_text` allows anything. `changed` is set when it changes and `submitted` when the user settles on a value with Enter or a click.
ComboBox::new<S: AsRef<str>>(options: &'a [S])
.icon(i: Icon)  // Icon before the text.
.free_text()  // Accept text that is not among the options.
.empty_text(s: Text)  // Shown when nothing matches.
.max_rows(n: usize)  // Rows that are visible without scrolling.
.show(ui, value: &mut String) -> TextResponse
+ 输入框共用方法
+ 布局方法
```

### 17.6 `TokenField`：多个标签

回车或逗号（`,` `，` `;` `；` `、` 和粘贴进来的换行都算）添加，离开输入框时没添加的文字也会加进去；已经有的不会重复添加。在空的输入框里按退格删掉最后一个。`changed` 只在标签增减时为真；用来添加的那次回车不算提交，`submitted` 只在输入框为空时按回车才为真。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, tags: &mut Vec<String>) {
    TokenField::new().label("标签").placeholder("添加标签").max_tokens(8).show(ui, tags);
}
```

```text
── TokenField  // Several values as chips inside one field, for tags or addresses. Enter or a comma adds what was typed, Backspace in an empty field removes the last one.
TokenField::new()
.icon(i: Icon)  // Icon inside every chip.
.max_tokens(n: usize)  // Take no more than `n` values.
.show(ui, tokens: &mut Vec<String>) -> TextResponse
+ 输入框共用方法
+ 布局方法
实现: Default
```

### 17.7 `Form`、`FormRow`：对齐的表单

每行左边是名称，右边是控件；最宽的名称或说明（`.hint(..)`）决定左列的宽度，名称超过 260、说明超过 200 就换行。放不下时，控件自动换到名称下面。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, name: &mut String, port: &mut String, tls: &mut bool) {
    Form::new().show(ui, |ui| {
        FormRow::new("名字").hint("别人会看到").show(ui, |ui| ui.text_field("小林", name));
        let bad = port.parse::<u16>().is_err();
        FormRow::new("端口").required().error(bad.then_some("这不是端口号")).show(ui, |ui| ui.text_field("443", port));
        FormRow::new("加密").show(ui, |ui| ui.switch("", tls));
        FormRow::new("").show(ui, |ui| ui.row(|ui| {
            ui.button("取消");
            ui.primary_button("保存");
        }));
    });
}
```

- 控件自己的名称留空：这一行会把名称给它（屏幕阅读器也读得到）；`Segmented`、`RadioGroup`、`ToggleGroup`、`WheelPicker` 和 `RangeSlider` 例外，要自己写名称：前四个用 `.label(..)`（不会画出来），`RangeSlider` 用 `.hidden_label(..)`（它的 `.label(..)` 会再画一遍文字）。点名称会切换开关和勾选框；别的控件只得到键盘焦点，输入框可以直接打字，`Select` 不会打开，按钮不会按下。
- 输入框会占满右列；按钮放进 `ui.row(..)` 才保持自己的宽度。
- `.error(..)` 是 `None` 时错误会滑走，不需要另外写动画。
- `FormRow` 不放在 `Form` 里也能用，只是各行不对齐。

```text
── Form  // Lines up the `FormRow`s inside: the widest label sets the width for all. Anything else may be between the rows, such as headings and separators.
Form::new()
.label_width(w: f32)  // Width of the labels in pixels, instead of that of the widest one.
.control_width(w: f32)  // How much room the controls need, 220 unless set. With less than that, each control goes below its label.
.stacked()  // Always put the controls below their labels.
.label_align(a: TextAlign)  // `TextAlign::End` moves the labels up to the controls.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法
实现: Default

── FormRow  // A label, perhaps with a hint below it, and the control it belongs to. The control goes below when there is no room for both side by side. Fields fill the width of their column, so leave out their own label; the row gives them its name for screen readers. Put buttons into `ui.row(..)` to keep them small. A click on the label goes to the control. See `Form` for an example.
FormRow::new(label: Text)
.hint(s: Text)  // A few quiet words below the label.
.error(s: Option<Text>)  // What is wrong, below the control. It slides in and out, and a field in the row turns red.
.required()  // Mark the label with a star.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法
```

### 17.8 `ShortcutField`：录制快捷键

点一下，或按回车、空格开始录制；Esc 保持原样，退格清除，Tab 走到下一个。录制时窗口里别的地方收不到任何按键。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, search: &mut Option<(Modifiers, Key)>) {
    if let Some((mods, key)) = *search && ui.shortcut(mods, key) {
        println!("打开搜索");
    }
    let taken = *search == Some((Modifiers::COMMAND, Key::Char('s')));
    ShortcutField::new()
        .label("搜索")
        .require_modifier()
        .error(taken.then_some("已经用来保存了"))
        .show(ui, search);

    let saved = search.map(|(m, k)| shortcut_text(m, k));      // "Ctrl+K"，写进设置文件
    let back = saved.as_deref().and_then(parse_shortcut);      // 读回来
    assert_eq!(back, *search);
}
```

系统留给自己的组合（例如 Alt+Tab）到不了程序，录不下来。它只在自己的窗口里有效；全局热键不属于界面库。

```text
── ShortcutField  // Records a shortcut of the app and shows it as key caps. A click, Enter or Space starts it, and the next combination that is pressed is the new one. Meanwhile no key gets anywhere else, so the shortcuts of the app do not fire. Escape leaves everything as it was, Backspace takes the shortcut away and Tab goes on to the next widget. Combinations that the system keeps for itself, such as Alt+Tab, never arrive. `changed` is set when there is another one, or none any more. The value goes right into `Ui::shortcut`. `shortcut_text` and `parse_shortcut` help to save it.
ShortcutField::new()
.require_modifier()  // Only take combinations with Ctrl, Alt or Command, and the F keys. For shortcuts that also have to work while the user types.
.filter(f: impl Fn(Modifiers, Key) -> bool + 'a)  // Decide which combinations may be recorded. The field shakes its head at the others and goes on waiting.
.required()  // There always has to be a shortcut: no button to clear it, and Backspace can be recorded.
.show(ui, value: &mut Option<(Modifiers, Key)>) -> Response
+ 输入框共用方法
+ 布局方法
实现: Default

shortcut_text(mods: Modifiers, key: Key) -> String  // How a shortcut is written, such as `Ctrl+Shift+K`: for menus, tooltips, `Kbd` and settings files.
parse_shortcut(text: &str) -> Option<(Modifiers, Key)>  // Read what `shortcut_text` wrote, or a person: `ctrl + shift + k`. `None` if it is not one key with the modifiers before it.
```

## 18. 选择

### 18.1 `Select`、`MultiSelect`：下拉选择

`Select` 的值是 `usize`，或 `Option<usize>`（可以还没选）。`MultiSelect` 的值是 `Vec<usize>`、`HashSet<usize>`、`BTreeSet<usize>` 或 `Vec<bool>`。选项可以是字符串、`SelectOption`，或者自己的类型（实现 `SelectItem`）。

```rust
use synex_ui::prelude::*;

struct City { name: String, country: String }
impl SelectItem for City {
    fn label(&self) -> &str { &self.name }
    fn group(&self) -> Option<&str> { Some(&self.country) }
}

fn build(ui: &mut Ui, size: &mut usize, font: &mut Option<usize>, days: &mut Vec<usize>) {
    ui.select("尺寸", size, &["小", "中", "大"]);
    let fonts = [
        SelectOption::new("Inter").description("中性").group("无衬线"),
        SelectOption::new("Georgia").description("温和").group("衬线"),
    ];
    Select::new(&fonts).label("字体").placeholder("选择字体").searchable().show(ui, font);
    MultiSelect::new(&["一", "二", "三", "四", "五"])
        .label("重复")
        .select_all("每天")
        .summary(|n| format!("已选 {n} 天"))
        .show(ui, days);
}

fn cities(ui: &mut Ui, cities: &[City], city: &mut Option<usize>) {
    Select::new(cities)
        .label("城市")
        .clearable(true)                                        // 选了之后出现叉号；Delete 键也可以
        .max_rows(6)                                            // 列表最多这么高，再多就滚动
        .error(city.is_none().then_some("请选择城市"))
        .show(ui, city);
}
```

`.help(..)` 和 `.error(..)` 是下面的一行小字，`.small()`、`.large()`、`.radius(..)` 改大小和圆角，`DatePicker` 也有这些。

两者共用的方法（都有布局方法）：

```text
.label(text: Text)  // A label in front of the control, which also names it for screen readers.
.hidden_label(text: Text)  // Name the control for screen readers without showing the label.
.placeholder(text: Text)  // Shown while nothing is chosen.
.searchable()  // Typing filters the list. It then opens below the control, or above it if there is more room.
.search_text(text: Text)  // Hint in the empty search field.
.empty_text(text: Text)  // Shown instead of an empty list.
.max_rows(n: usize)  // Most rows to show before the list scrolls.
.clearable(on: bool)  // A cross that takes the choice away again, and the keys Delete and Backspace do so too.
.help(text: Text)  // An explanation below the control.
.error(text: Option<Text>)  // What is wrong with the choice, in place of the help.
.control_size(s: ControlSize)  // Height and text size of the control.
.small()  // For tight places.
.large()  // For the main control of a view.
.radius(r: f32)  // Corner radius of the control. Unless set it is that of the theme, which is fully round by default.
.enabled(on: bool)  // A disabled control is shown faintly and does not open.
.id(id: Id)  // Use this id instead of one made from the label.

── Select  // Chooses one of several options from a list that opens over the control, with the current one exactly where it was. Up and down, Home, End and letters change the choice without opening the list.
Select::new(items: &'a [T])  // A control that offers `items`.
.show(ui, value: &mut impl SelectIndex) -> Response  // `value` is a `usize` or an `Option<usize>`. An index without an option shows the placeholder.
+ 选择框共用方法
+ 布局方法

── MultiSelect  // Chooses any number of options. The list stays open until you click elsewhere or press Escape.
MultiSelect::new(items: &'a [T])  // A control that offers `items`.
.select_all(label: Text)  // Add a first row that switches all options on or off.
.summary(f: impl Fn(usize) -> String + 'a)  // Text for more than two chosen options; "3 selected" by default. When all are chosen and there is a `select_all`, its label is shown.
.show(ui, chosen: &mut impl SelectIndices) -> Response  // `chosen` is a list or set of indices, or a `Vec<bool>`.
+ 选择框共用方法
+ 布局方法

── SelectOption  // An option with everything a `Select` can show.
SelectOption::new(label: Text)  // An option with this label.
.icon(i: Icon)  // A symbol in front of the label.
.description(text: Text)  // A quieter second line.
.enabled(on: bool)  // A disabled option is shown faintly and cannot be chosen.
.group(name: Text)  // Neighbours with the same group are listed below its name.
实现: Clone PartialEq

── SelectItem  // Something a `Select` can offer. Strings will do; `SelectOption` adds icons, descriptions and groups; or implement it for a type of your own.
trait SelectItem {
    fn label(&self) -> &str;  // The text to show. Typing jumps to the option that starts with it.
    fn icon(&self) -> Option<Icon> {  // A symbol in front of the label.
        None
    }
    fn description(&self) -> Option<&str> {  // A quieter second line.
        None
    }
    fn enabled(&self) -> bool {  // Whether it can be chosen.
        true
    }
    fn group(&self) -> Option<&str> {  // Neighbours with the same group are listed below its name.
        None
    }
}

── SelectIndex  // What a `Select` edits: a `usize`, or an `Option<usize>` when nothing may be chosen yet.
trait SelectIndex {
    fn index(&self) -> Option<usize>;  // The option that is chosen, if there is one.
    fn set_index(&mut self, i: usize);  // Choose option `i`.
    fn clear(&mut self) -> bool {  // Choose nothing. Returns whether that is possible.
        false
    }
    fn can_clear(&self) -> bool {  // Whether `clear` does something. `Select::clearable` shows its cross only then, so a type of your own needs both.
        false
    }
}

── SelectIndices  // What a `MultiSelect` edits: a list or set of indices, or one `bool` per option.
trait SelectIndices {
    fn has(&self, i: usize) -> bool;  // Whether option `i` is chosen.
    fn set(&mut self, i: usize, on: bool);  // Choose option `i` or leave it out.
}

ui.select<T: SelectItem>(label: Text, value: &mut impl SelectIndex, options: &[T]) -> Response  // Choose one of `options`, with a label in front.
ui.multi_select<T: SelectItem>(label: Text, chosen: &mut impl SelectIndices, options: &[T]) -> Response  // Choose any number of `options`, with a label in front.
```

### 18.2 `WheelPicker`：滚轮

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, hour: &mut usize, minute: &mut usize) {
    WheelPickerGroup::new().show(ui, |ui| {
        WheelPicker::from_fn(24, |h| format!("{h:02}")).label("时").looping().show(ui, hour);
        WheelPicker::from_fn(60, |m| format!("{m:02}")).label("分").looping().show(ui, minute);
    });
}
```

```text
── WheelPicker  // A drum that rolls through values, as on a phone: throw it, turn the mouse wheel, click a row, use the arrow keys or type a number.
WheelPicker::new<T: SelectItem>(items: &'a [T])  // A drum with one row per item.
WheelPicker::from_fn(count: usize, text: impl Fn(usize) -> String + 'a)  // `count` rows whose text is computed when they come into view.
.label(text: Text)  // Name for screen readers.
.unit(text: Text)  // Something that stays behind the chosen value, such as "min".
.rows(n: usize)  // How many rows are visible, an odd number from 3 to 9.
.looping()  // The last row is followed by the first one.
.id(id: Id)  // Use this id instead of one made from the label.
.enabled(on: bool)  // A disabled drum is shown faintly and does not move.
.show(ui, value: &mut usize) -> Response  // Show the drum. `value` changes as soon as it is clear where the drum will stop.
+ 布局方法

── WheelPickerGroup  // Several `WheelPicker`s side by side under one strip of glass. Left and right move from wheel to wheel.
WheelPickerGroup::new()  // An empty group.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R  // Show the group. Add the wheels in `f`.
+ 布局方法
实现: Default
```

### 18.3 `Calendar`、`DatePicker`：日期

`Calendar` 直接显示整月，`DatePicker` 是点开日历的输入框。选一天用 `Option<Date>`，选一段用 `show_range` 和 `Option<DateRange>`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, birthday: &mut Option<Date>, trip: &mut Option<DateRange>) {
    ui.date_picker("生日", birthday);
    let calendar = Calendar::new().min(Date::today()).disabled(|d| d.weekday() == Weekday::Sunday);
    DatePicker::new("行程").placeholder("选择日期").calendar(calendar).show_range(ui, trip);
    if let Some(d) = birthday {
        let text = ui.locale().format_date(*d);         // 按当前语言；d.to_string() 是 2024-02-28
        ui.label(text);
    }
}
```

```text
── Calendar  // A month at a glance, for choosing a day or a period. A click on the title zooms out to months and years. With the keyboard: arrows move by days and weeks, Page Up and Page Down by months (with Shift by years), Home and End within the week, Enter chooses.
Calendar::new()
.min(d: Date)  // First day that can be chosen.
.max(d: Date)  // Last day that can be chosen.
.disabled(f: impl Fn(Date) -> bool + 'static)  // Days for which this returns `true` cannot be chosen. A period may still span them.
.week_start(d: Weekday)  // First column; the locale decides unless you do.
.week_numbers(on: bool)  // Show the number of each week at the left.
.today(d: Date)  // The day marked as today; `Date::today` unless you know better.
.locale(l: Locale)
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, value: &mut Option<Date>) -> Response  // Choose one day.
.show_range(ui, value: &mut Option<DateRange>) -> Response  // Choose a period with two clicks. After the first one it covers a single day.
+ 布局方法
实现: Clone Default

── DatePicker  // A field that shows a date and opens a `Calendar`.
DatePicker::new(label: Text)  // The label is for assistive technology; it is not shown.
.placeholder(t: Text)  // Shown while nothing is chosen.
.calendar(c: Calendar)  // Limits, week numbers and so on.
.clearable(on: bool)  // Whether the user may remove the date again. They may by default.
.help(text: Text)  // An explanation below the field.
.error(text: Option<Text>)  // What is wrong with the date, in place of the help.
.control_size(s: ControlSize)  // Height and text size of the field.
.small()  // For tight places.
.large()  // For the main field of a view.
.radius(r: f32)  // Corner radius; by default it follows the height.
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, value: &mut Option<Date>) -> Response
.show_range(ui, value: &mut Option<DateRange>) -> Response  // Choose a period.
+ 布局方法

── Date  // A day in the Gregorian calendar, which is also used for the time before it was introduced. Years run from 1 to 9999; arithmetic stops at both ends.
Date::MIN: Date = Date { year: 1, month: 1, day: 1 }
Date::MAX: Date = Date { year: 9999, month: 12, day: 31 }
Date::new(year: i32, month: u32, day: u32) -> Option<Date>  // `None` if there is no such day. Months and days count from 1.
Date::nearest(year: i32, month: u32, day: u32) -> Date  // The closest day there is, so 31 February becomes the last of February.
.year() -> i32
.month() -> u32  // 1 to 12.
.day() -> u32  // 1 to 31.
Date::is_leap_year(year: i32) -> bool
Date::days_in_month(year: i32, month: u32) -> u32  // Length of a month, or 0 if `month` is not 1 to 12.
.to_unix_days() -> i32  // Days since 1 January 1970, negative before that.
Date::from_unix_days(days: i32) -> Date  // The reverse of `Date::to_unix_days`, held within the years 1 to 9999.
.add_days(n: i32) -> Date
.add_months(n: i32) -> Date  // The same day in another month, or the last one if that month is shorter.
.weekday() -> Weekday
.iso_week() -> u32  // Number of the week, 1 to 53, by the international rule: weeks start on Monday, and the first one of a year contains its first Thursday.
Date::parse(s: &str) -> Option<Date>  // Reads `2024-02-28`.
Date::today() -> Date  // Today, where the user is. Rust's standard library only knows the time in UTC, so the library looks up the local offset itself: in `/etc/localtime` (or `TZ`) on Unix, from the system on Windows. It looks again every quarter of an hour, because summer time may begin or end while the app runs. If that fails the day in UTC is returned; use `Date::at_offset` if you know better.
Date::at_offset(minutes: i32) -> Date  // The day it is now, `minutes` east of UTC: 480 in China, -300 in New York in winter.
实现: Copy Clone PartialEq Eq Hash PartialOrd Ord Display

── DateRange  // From one day to another, both included.
struct DateRange {
    start: Date,
    end: Date,
}
DateRange::new(a: Date, b: Date)  // Puts the two days into the right order.
.days() -> u32  // How many days it covers, at least 1.
.contains(d: Date) -> bool
实现: Copy Clone PartialEq Eq Hash

── Weekday  // A day of the week.
enum Weekday { Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday }
Weekday::ALL: [Weekday; 7]
.index() -> usize  // 0 for Monday to 6 for Sunday.
实现: Copy Clone Default PartialEq Eq Hash

ui.calendar(value: &mut Option<Date>) -> Response  // A calendar for choosing one day.
ui.date_picker(label: Text, value: &mut Option<Date>) -> Response  // A field that opens a calendar.
```

### 18.4 `TimePicker`：时间

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, alarm: &mut TimeOfDay) {
    TimePicker::new().minute_step(5).show(ui, alarm);
}
```

```text
── TimePicker  // Hours and minutes on wheels that turn under a lens and snap to the numbers. Drag or flick a wheel, use the mouse wheel, click a number, or press the arrow keys.
TimePicker::new()
.minute_step(n: u32)  // Offer only every n-th minute. A value in between stays until the user turns the wheel.
.hour12(on: bool)  // 1 to 12 with a wheel for the half of the day. The locale decides unless you do.
.locale(l: Locale)
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, value: &mut TimeOfDay) -> Response
+ 布局方法
实现: Default

── TimeOfDay  // Hours and minutes.
TimeOfDay::new(hour: u32, minute: u32)  // Out-of-range values are cut off at 23:59.
TimeOfDay::now()  // The time it is now, here.
.hour() -> u32  // 0 to 23.
.minute() -> u32
实现: Copy Clone Default PartialEq Eq Hash PartialOrd Ord Display

ui.time_picker(value: &mut TimeOfDay) -> Response  // Wheels for hours and minutes.
```

### 18.5 `ColorPicker`、`ColorWell`：颜色

`ColorPicker` 直接展开，`ColorWell` 是点开取色器的小色块。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, brush: &mut Color, fill: &mut Color) {
    ui.color_well("画笔", brush);
    if ColorPicker::new().alpha(true).presets([Color::hex(0xFF375F), Color::hex(0x0A84FF)]).show(ui, fill).changed() {
        println!("{}", fill.to_hex());
    }
}
```

```text
── ColorPicker  // A field for saturation and brightness, a bar for the hue, and swatches. Every part works with the arrow keys; Shift makes the steps larger.
ColorPicker::new()
.alpha(on: bool)  // Let the user change the opacity too. Without this it stays as it is.
.presets(c: impl IntoIterator<Item = Color>)  // Your own swatches; none hide the row.
.recent(on: bool)  // Show the colours chosen lately. On by default.
.wallpaper_colors(on: bool)  // Show colours found in the wallpaper. On by default.
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, color: &mut Color) -> Response
+ 布局方法
实现: Default

── ColorWell  // A small patch of colour that opens a `ColorPicker`.
ColorWell::new(label: Text)  // The label is for assistive technology; it is not shown.
.alpha(on: bool)  // Let the user change the opacity too.
.presets(c: impl IntoIterator<Item = Color>)  // Your own swatches.
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, color: &mut Color) -> Response
+ 布局方法

── ColorText  // Words the colour picker uses. Part of `Locale`.
struct ColorText {
    shade: &'static str,
    hue: &'static str,
    opacity: &'static str,
    copy: &'static str,
    copied: &'static str,
    presets: &'static str,
    recent: &'static str,
    from_wallpaper: &'static str,
}
ColorText::ENGLISH: ColorText
ColorText::CHINESE: ColorText
实现: Copy Clone PartialEq Eq

ui.color_picker(color: &mut Color) -> Response  // Choose a colour, without changing its opacity.
ui.color_well(label: Text, color: &mut Color) -> Response  // A small patch of colour that opens a picker.
```

### 18.6 `DropZone`：拖放文件

拖到窗口任何地方都算数；点击会打开文件对话框，过滤条件对两者都有效。对话框没有 `.multiple()` 时，拖进来的也只取第一个；不写 `.dialog(..)` 时是任意多个、任何种类的文件。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, pictures: &mut Vec<std::path::PathBuf>) {
    let drop = DropZone::new().title("把图片拖到这里").dialog(FileDialog::images()).show(ui);
    pictures.extend(drop.files);
}
```

```text
── DropZone  // A dashed area for dropping files on. A click opens a file dialog. The system does not tell where over the window files are held, so files dropped anywhere on the window count.
DropZone::new()
.title(t: Text)
.hint(t: Text)
.icon(i: Icon)
.dialog(d: FileDialog)  // The dialog a click opens. Its filters also apply to dropped files, and without `multiple` only the first file counts. Unless set it takes all files, any number of them.
.id(id: Id)
.enabled(on: bool)  // A disabled one is shown faintly and takes nothing.
.show(ui) -> DropZoneResponse
+ 布局方法
实现: Default

── DropZoneResponse  // What happened to a `DropZone`.
struct DropZoneResponse {
    response: Response,
    files: Vec<PathBuf>,  // Files that were dropped or chosen in this frame.
}
实现: Clone

── DropText  // Words a `DropZone` uses unless you give it your own. Part of `Locale`.
struct DropText {
    title: &'static str,
    hint: &'static str,
    release: &'static str,  // Shown while files are held over the window.
    rejected: &'static str,  // Shown after a file of the wrong kind was dropped.
}
DropText::ENGLISH: DropText
DropText::CHINESE: DropText
实现: Copy Clone PartialEq Eq
```

### 18.7 `WallpaperPicker`：选择壁纸

带预览、焦点、模糊、明暗、深浅色、强调色、玻璃浓度。它直接改窗口的壁纸，所以交给它的值必须是窗口现在的壁纸。

```rust
use std::path::PathBuf;
use synex_ui::prelude::*;

fn build(ui: &mut Ui, recent: &mut Vec<PathBuf>) {
    let mut wall = ui.background().clone();
    if WallpaperPicker::new().recent(recent).show(ui, &mut wall).changed() {
        let _settings = wall.to_text();      // 存起来，下次 Background::from_text
    }
}
```

`changed()` 和 `to_text()` 只包括壁纸本身。面板里还能改深浅色、强调色和玻璃浓度，它们直接改在窗口上，要自己另外存：`ui.scheme()`、`ui.accent()`、`ui.glass_density()`，下次启动时用 `ui.set_scheme(..)`、`ui.set_accent(..)`、`ui.set_glass_density(..)` 设回去。不想让用户改这些就写 `.appearance(false)`。

```text
── WallpaperPicker  // A glass panel for choosing the wallpaper and tuning how it looks. It shows the built-in scenes, pictures your app offers and pictures the user added with the file dialog or by dropping them on the window. Every change is applied to the window at once; `bg` holds it, so that you can save it with `Background::to_text`. The value must be what the window shows: set it with `Ui::set_background` when your app starts.
WallpaperPicker::new()
.scenes(s: impl IntoIterator<Item = Scene>)  // The built-in scenes to offer. All of them by default.
.picture(name: Text, bg: Background)  // Offer a wallpaper of any kind under a name. If it has a look of its own, such as a blur, choosing it sets that look; otherwise the user's settings stay.
.files(f: &'a [PathBuf])  // Offer picture files. Only those on the screen are read, so there may be thousands.
.recent(r: &'a mut Vec<PathBuf>)  // Pictures the user added, the last one first, 24 at most: the picker cuts off the rest. It changes the list; save it if it should be there next time. Without this it is kept until the app ends. For a list of your own use `files`.
.can_add(on: bool)  // Whether the user may add pictures. On by default.
.accept_drops(on: bool)  // Whether pictures dropped anywhere on the window become the wallpaper. On by default, and always off with `can_add(false)`.
.appearance(on: bool)  // Whether to show light and dark, the accent colour and the glass. On by default.
.default_look(bg: Background)  // Blur, dimming, depth and so on that the reset button brings back; what is on this wallpaper does not matter. For apps that do not start with a plain one.
.frameless()  // Leave out the glass and the padding, to put the picker on a panel of your own.
.id(id: Id)
.show(ui, bg: &mut Background) -> Response
+ 布局方法
实现: Default

── WallpaperText  // Words the wallpaper picker uses. Part of `Locale`.
struct WallpaperText {
    title: &'static str,
    reset: &'static str,
    scenes: &'static str,
    pictures: &'static str,
    recent: &'static str,
    add: &'static str,
    remove: &'static str,
    drop: &'static str,  // Shown while files are held over the window.
    scene_names: [&'static str; 5],  // Names of `Scene::ALL`, in that order.
    plain_color: &'static str,
    picture: &'static str,
    fits: [&'static str; 4],  // Fill, fit, stretch, tile.
    preview: &'static str,
    focus: &'static str,
    blur: &'static str,
    dim: &'static str,
    saturation: &'static str,
    vignette: &'static str,
    zoom: &'static str,
    parallax: &'static str,
    speed: &'static str,
    playing: &'static str,  // For animated pictures and videos.
    adjust: &'static str,  // Heading of the settings below.
    brightness: &'static str,
    contrast: &'static str,
    hue: &'static str,
    tint: &'static str,
    mirror: &'static str,
    colors: &'static str,
    schemes: [&'static str; 3],  // Automatic, light, dark.
    accent_from_wallpaper: &'static str,
    accent: &'static str,
    glass: &'static str,
    missing: &'static str,  // Messages about a file; `{}` stands for its name.
    unreadable: &'static str,
    not_a_picture: &'static str,
    close: &'static str,
}
WallpaperText::ENGLISH: WallpaperText
WallpaperText::CHINESE: WallpaperText
实现: Copy Clone PartialEq Eq

ui.wallpaper_picker(bg: &mut Background) -> Response  // A panel for choosing and tuning the wallpaper, with the built-in scenes.
```

## 19. 菜单和命令

### 19.1 菜单的内容：`MenuUi`

所有菜单（按钮菜单、右键菜单、菜单栏）的闭包都拿到 `m: &mut MenuUi`。`m.item(..)` 返回 `MenuItem`，**它不需要 `.show()`**，写完就会出现；`.clicked()` 问是否被选中。

```rust
use synex_ui::prelude::*;

#[derive(PartialEq)]
enum Sort { Name, Date }

fn edit_menu(m: &mut MenuUi, grid: &mut bool, sort: &mut Sort) {
    m.header("编辑");
    if m.item("复制").icon(icons::COPY).shortcut("Ctrl+C").clicked() {
        m.ui().copy_text("内容");
    }
    if m.item("删除").icon(icons::TRASH).danger().clicked() { /* … */ }
    m.separator();
    m.toggle("显示网格", grid);
    m.radio("按名称", sort, Sort::Name);
    m.radio("按日期", sort, Sort::Date);
    m.submenu("分享", |m| {
        if m.item("复制链接").clicked() { /* … */ }
    });
}
```

`.shortcut("Ctrl+C")` 只是显示文字，按键要自己用 `ui.shortcut(..)` 处理，因为菜单关着的时候它不在界面上。

```text
── MenuUi  // What you put into a menu. You get one in the closure of `Menu`, `ContextMenu`, `MenuButton`, `SplitButton` and `MenuBar`.
.item(label: Text) -> MenuItem<'_, 'a>  // A command. Shown when the returned `MenuItem` is dropped or asked for `MenuItem::clicked`.
.toggle<'m>(label: Text, on: &'m mut bool) -> MenuItem<'m, 'a>  // An item with a check mark that is switched on and off.
.radio<'m, T: PartialEq + 'm>(label: Text, value: &'m mut T, this: T) -> MenuItem<'m, 'a>  // One of several items of which one is chosen. Choosing it stores `this`.
.submenu<R>(label: Text, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R>  // An item that opens another menu beside this one. Use `MenuItem::submenu` to give it an icon.
.separator()  // A thin line between groups. Lines at the start, at the end and next to each other are left out.
.header(text: Text)  // A small title above a group.
.custom<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // Any other widgets, for example a slider. They keep the menu open.
.close()  // Close the menu, for buttons in `MenuUi::custom` content.
.ui() -> &mut Ui  // The interface, for everything but adding widgets, such as `Ui::copy_text` when an item is clicked.

── MenuItem  // An item of a menu, built by `MenuUi::item`, `MenuUi::toggle` and `MenuUi::radio`. It adds itself to the menu when it goes out of scope.
.icon(i: Icon)  // A symbol in front of the label.
.shortcut(keys: Text)  // The shortcut to show at the end. Handling the keys is up to you, because the menu is not there to hear them while it is closed.
.description(text: Text)  // A quieter second line.
.enabled(on: bool)  // A disabled item is shown faintly and cannot be chosen.
.danger()  // An action that destroys something.
.keep_open()  // Leave the menu open when the item is chosen.
.show() -> Response  // Show the item. `clicked` is set in the frame in which it is chosen.
.clicked() -> bool  // Show the item and tell whether it was chosen.
.changed() -> bool  // Show the item and tell whether the value of a toggle or radio item changed.
.submenu<R>(f: impl FnOnce(&mut MenuUi) -> R) -> Option<R>  // Show the item with a menu that opens beside it. Returns `None` while that is closed.
```

### 19.2 `MenuButton`、`SplitButton`、`Menu`

打开和关闭都由库管理，不需要 `open` 变量。`Menu::new(&响应)` 给任何已经放好的组件加上菜单。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, by_date: &mut bool) {
    MenuButton::new("排序").icon(icons::SORT).show(ui, |m| {
        m.radio("按名称", by_date, false);
        m.radio("按日期", by_date, true);
    });
    let save = SplitButton::new("保存").prominent().show(ui, |m| {
        if m.item("另存为…").clicked() { /* … */ }
    });
    if save.clicked() { /* 主按钮被点击 */ }

    let more = ui.icon_button(icons::MORE, "更多");
    Menu::new(&more).show(ui, |m| {
        if m.item("重命名").icon(icons::EDIT).clicked() { /* … */ }
    });
}
```

两种按钮都有 `.prominent()`、`.danger()`、`.glass(..)`、`.radius(..)`，也都能换材质。

```text
── MenuButton  // A button that opens a menu, with a chevron that turns when it does.
MenuButton::new(label: Text)  // A button with this label and a chevron.
MenuButton::icon_only(icon: Icon, label: Text)  // Only an icon and a chevron. The label is for screen readers.
.icon(i: Icon)  // Icon before the text.
.no_chevron()  // Leave out the chevron. An icon alone becomes a round button.
.prominent()  // Glass tinted with the accent colour.
.tinted(c: Color)  // Glass in your own colour.
.plain()  // No surface until the pointer is over it.
.glass(g: impl Into<Glass>)  // Your own glass or colour for it. The words are light or dark to match.
.danger()  // An action that destroys something.
.radius(r: f32)  // Corner radius. Unless set it is that of the theme, which is fully round by default.
.control_size(s: ControlSize)  // Small, regular or large.
.small()  // For tight places.
.large()  // For the main control of a view.
.id(id: Id)  // Use this id instead of one made from the label.
.enabled(on: bool)  // A disabled button is shown faintly and does not open.
.align_to(a: f32)  // 0 lines up the starts of button and menu, 0.5 the centres, 1 the ends.
.menu_width(w: f32)  // Least width of the menu.
.show<R>(ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response  // Show the button, and its menu while it is open. The response is that of the button.
+ 布局方法

── SplitButton  // A button for the usual action with a second half that opens a menu of others.
SplitButton::new(label: Text)  // A button with this label for the main action.
.icon(i: Icon)  // Icon before the text.
.menu_label(label: Text)  // What screen readers call the half with the menu.
.prominent()  // Glass tinted with the accent colour.
.tinted(c: Color)  // Glass in your own colour.
.plain()  // No surface until the pointer is over it.
.glass(g: impl Into<Glass>)  // Your own glass or colour for it. The words are light or dark to match.
.danger()  // An action that destroys something.
.radius(r: f32)  // Corner radius. Unless set it is that of the theme, which is fully round by default.
.control_size(s: ControlSize)  // Small, regular or large.
.small()  // For tight places.
.large()  // For the main control of a view.
.id(id: Id)  // Use this id instead of one made from the label.
.enabled(on: bool)  // A disabled button is shown faintly; both halves do nothing.
.show<R>(ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response  // Returns the response of the main half.
+ 布局方法

── Menu  // A menu that opens when a button is pressed. Pressing, dragging onto an item and letting go works as well as clicking twice. Every key does what it does in a native menu.
Menu::new(anchor: &Response)  // A menu that belongs to `anchor`, usually a button. Pressing it opens the menu.
.side(s: Side)  // Preferred side; the opposite one is used when there is no room.
.align_to(a: f32)  // 0 lines up the starts, 0.5 the centres, 1 the ends.
.min_width(w: f32)  // Menus are as wide as their items need, but at least this wide (0 to 600). They get no wider than 340 px, or than this if it is more; longer labels are cut off.
Menu::is_open(ui: &Ui, anchor: Id) -> bool  // Whether the menu of this widget is open.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show<R>(ui, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R>  // Returns what the closure returns, `None` while the menu is closed.

ui.menu_button<R>(label: Text, f: impl FnOnce(&mut MenuUi) -> R) -> Response  // A button that opens a menu.
```

### 19.3 右键菜单：`context_menu`

任何 `Response` 后面都可以接。列表、表格、树的返回值也有同名方法，闭包会多给一个参数，说明是哪一行。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    ui.button("照片").context_menu(ui, |m| {
        if m.item("复制").clicked() { /* … */ }
    });
}
```

```text
── ContextMenu  // A menu at the pointer, opened with a right click on a widget, the menu key or Shift+F10. `Response::context_menu` is the short form. Lists, tables and trees have a `context_menu` of their own that knows which row it is for.
ContextMenu::new(target: &Response)  // A menu for a right click on `target`.
.min_width(w: f32)  // Menus are as wide as their items need, but at least this wide (0 to 600). They get no wider than 340 px, or than this if it is more; longer labels are cut off.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show<R>(ui, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R>  // Returns what the closure returns, `None` while the menu is closed.
```

### 19.4 `MenuBar`：菜单栏

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, grid: &mut bool) {
    MenuBar::new().show(ui, |bar| {
        bar.menu("文件(F)", |m| {
            if m.item("打开…").shortcut("Ctrl+O").clicked() { /* … */ }
        });
        bar.menu("查看(V)", |m| {
            m.toggle("显示网格", grid);
        });
    });
}
```

```text
── MenuBar  // A row of menus, as at the top of a desktop application. Once a menu is open, moving to another title is enough to open that one. Alt or F10 takes the keyboard there; the arrow keys do the rest.
MenuBar::new()  // An empty bar.
.no_shortcuts()  // Do not listen to Alt and F10, for a second bar in the same window.
.show<R>(ui, f: impl FnOnce(&mut MenuBarUi) -> R) -> R  // Show the bar. Add its menus in `f`.
+ 布局方法
实现: Default

── MenuBarUi  // Takes the menus of a `MenuBar`.
.menu<R>(title: Text, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R>  // A menu with its title. The first letter opens it together with Alt, or the one in brackets: `文件(F)`.

ui.menu_bar<R>(f: impl FnOnce(&mut MenuBarUi) -> R) -> R  // A row of menus.
```

### 19.5 `CommandPalette`：命令面板

输入几个字母找到并执行命令。`show` 返回被选中的下标，并自动关闭。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool) {
    // 面板开着时 shortcut 不响应，所以这里只负责打开；关闭按 Esc 或点外面
    if ui.shortcut(Modifiers::COMMAND, Key::Char('k')) {
        *open = true;
    }
    let commands = [
        Command::new("new", "新窗口").icon(icons::WINDOW).group("文件").shortcut("Ctrl+N").keywords("xin chuangkou"),
        Command::new("dark", "深色模式").icon(icons::MOON).group("外观").keywords("night"),
    ];
    if let Some(i) = CommandPalette::new(&commands).placeholder("输入命令").show(ui, open) {
        match commands[i].key() {
            "dark" => ui.set_scheme(Scheme::Dark),
            _ => {}
        }
    }
}
```

```text
── Command  // One entry of a `CommandPalette`.
Command::new(id: Text, title: Text)  // `id` must be different for every command; it tells them apart when the list changes.
.icon(i: Icon)
.group(s: Text)  // Heading under which the command is listed.
.subtitle(s: Text)  // A quiet remark after the title. It is not searched; put words that should find the command into `keywords`.
.shortcut(s: Text)  // Keys to show on the right, joined with `+`. Handling them is up to the app.
.keywords(s: Text)  // More words that find this command, separated by spaces: synonyms, or pinyin.
.title() -> &str
.key() -> &str  // The id given to `Command::new`.
实现: Clone

── CommandPalette  // Finds and runs commands by typing a few letters of them, like Spotlight. Open it with a shortcut of your choice.
CommandPalette::new(commands: &'a [Command])
.placeholder(s: Text)  // Shown while nothing is typed.
.empty_text(s: Text)  // Shown when nothing matches.
.width(w: f32)  // Width of the sheet, if the window is wide enough.
.id(id: Id)
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show(ui, open: &mut bool) -> Option<usize>  // Returns the index of the command that was chosen in this frame, and closes. Escape and clicks beside the sheet close it as well.
```

## 20. 弹出

共同规则：

- 弹窗、抽屉、气泡由 `open: &mut bool` 控制。**每一帧都调用 `show`**，关闭动画才放得完。`open` 变成 `false` 之后，闭包还会执行到淡出结束（不到半秒），完全消失后才不再执行。
- 按 Esc、点外面、点关闭按钮，都由组件自己把 `open` 改成 `false`。例外：`Alert` 点外面只会弹一下，必须选一个按钮（Esc 等于取消按钮）；抽屉还可以拖着标题或小横条拖出去关掉；`.modeless()` 的抽屉点外面不关，只有按 Esc、点关闭按钮或拖出去才关（没有标题也没有图标时默认没有关闭按钮，要的话写 `.close_button(true)`）；写了 `.dismissable(false)` 时，Esc、点外面和拖出去都不关，抽屉默认也没有关闭按钮。
- 在闭包里想关闭：`open` 正被借用，不能直接改。用一个局部变量记下来，`show` 之后再改。

### 20.1 `Dialog`：弹窗

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool, name: &mut String) {
    if ui.button("新建项目").clicked() {
        *open = true;
    }
    let mut close = false;
    Dialog::new("新建项目").icon(icons::FOLDER).width(420.0).show(ui, open, |ui| {
        TextField::new().label("名称").autofocus().show(ui, name);
        ui.dialog_footer(|ui| {                      // 固定在底部，主按钮放最后
            close |= ui.button("取消").clicked();
            if ui.primary_button("创建").clicked() {
                close = true;
            }
        });
    });
    if close {
        *open = false;
    }
}
```

关闭之前先问一句：

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool, ask: &mut bool, name: &mut String) {
    let was = *open;
    Dialog::new("新建项目").show(ui, open, |ui| {
        TextField::new().label("名称").show(ui, name);
    });
    if was && !*open && !name.is_empty() {
        (*open, *ask) = (true, true);                // 同一帧改回来，弹窗不会关
    }
    if Alert::new("放弃修改？").buttons(["继续编辑", "放弃"]).danger().show(ui, ask) == Some(1) {
        name.clear();
        *open = false;
    }
}
```

```text
── Dialog  // A sheet of glass in the middle of the window that has to be dealt with first. It takes the keyboard focus (the first text field, otherwise the main button) and gives it back when it closes. Escape and clicks beside it close it, unless `dismissable` is off. The content scrolls when the window is too low. Call `show` in every frame, also while the dialog is closed, so that it can fade out. Escape and a click outside set `open` to false. To ask before something is lost, set it back to true in the same frame and show an `Alert` on top.
Dialog::new(title: Text)  // An empty title leaves out the header, unless there is an icon.
.subtitle(s: Text)  // A quieter line below the title.
.icon(i: Icon)  // Shown before the title.
.width(w: f32)  // 440 by default, and never wider than the window.
.dismissable(on: bool)  // Whether Escape and clicks outside close it. If not, it bounces instead and has no close button unless you ask for one.
.close_button(on: bool)  // The round button in the corner.
.content(f: impl FnOnce(Style) -> Style)  // Arrange the content, for example `.content(|s| s.gap(20.0))`.
.id(id: Id)  // Dialogs are told apart by the order they are shown in. Give them ids when some of them are only shown now and then.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show<R>(ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Returns `None` while nothing is drawn.

ui.dialog_footer<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // Buttons at the bottom of the `Dialog` or `Sheet` this is called in. They stay in place while the content scrolls. The main button goes last.
```

### 20.2 `Alert`：必须回答的问题

返回被按下的按钮的下标，只在那一帧。第一个按钮是取消（Esc），最后一个是默认（回车）。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, asking: &mut bool) {
    let answer = Alert::new("删除“假期.mov”？")
        .message("删除后无法恢复。")
        .icon(icons::TRASH)
        .danger()
        .buttons(["取消", "删除"])
        .show(ui, asking);
    if answer == Some(1) { /* 删除 */ }
}
```

```text
── Alert  // A short question that must be answered with one of its buttons. The last button is the default: it is highlighted and Enter presses it. The first one cancels: Escape presses it. Both can be changed.
Alert::new(title: Text)  // An alert with this question as its title.
.message(m: Text)  // What happens and why, in a sentence or two.
.icon(i: Icon)  // Shown on a coloured tile above the title.
.danger()  // The default button destroys something: show it in red.
.buttons<T: Into<Arc<str>>>(labels: impl IntoIterator<Item = T>)  // One to about four short labels. Without any there is a single "OK".
.default_button(index: usize)  // The button that Enter presses; the last one unless set.
.cancel_button(index: usize)  // The button that Escape presses; the first one unless set.
.width(w: f32)  // 320 by default.
.id(id: Id)  // See `Dialog::id`.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show(ui, open: &mut bool) -> Option<usize>  // Returns the index of the chosen button in the frame it is chosen, and sets `open` to false.
```

### 20.3 `Sheet`：从边缘滑出的抽屉

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, queue: &mut bool, settings: &mut bool) {
    Sheet::new(Edge::Bottom)
        .title("播放队列")
        .detents([Len::Pct(0.4), Len::Pct(0.9)])     // 可以停在两个高度
        .show(ui, queue, |ui| ui.label("下一首"));
    Sheet::new(Edge::Right).title("设置").size(360.0).modeless().show(ui, settings, |ui| ui.label("…"));
}
```

```text
── Sheet  // A floating panel that slides in from an edge. Drag it by its handle or header: it follows the pointer, closes when it is thrown or pulled back far enough, gives way like rubber in the other direction and snaps to the nearest of its `detents`. Call `show` in every frame, also while it is closed, so that it can slide out. `Ui::dialog_footer` works inside.
Sheet::new(edge: Edge)  // A sheet that comes in from this side of the window.
.title(t: Text)  // Shown at the top, next to the close button.
.subtitle(t: Text)  // A quieter line below the title.
.icon(i: Icon)  // Shown before the title.
.size(s: impl Into<Len>)  // How far it reaches into the window. Sheets at the sides are 340 pixels wide, those at the top and bottom as high as their content unless set.
.detents<T: Into<Len>>(sizes: impl IntoIterator<Item = T>)  // Several sizes to snap to, smallest first: pixels, a fraction of the window (`Len::Pct`) or the size of the content (`Len::Auto`).
.max_breadth(w: f32)  // Sheets at the top and bottom are never wider than this. 640 unless set.
.margin(m: f32)  // Distance from the edges of the window. 12 unless set.
.modeless()  // Leave the rest of the window usable instead of dimming it.
.dismissable(on: bool)  // Whether dragging it out, Escape and clicks outside close it. Clicks outside never close a `modeless` one.
.close_button(on: bool)  // The round button in the corner. Unless set it is shown when there is a title or an icon and the sheet can be dismissed.
.handle(on: bool)  // The small bar to drag it by. A click on it, or the arrow keys, goes to the next of the `detents`. On unless set.
.content(f: impl FnOnce(Style) -> Style)  // Arrange the content, for example `.content(|s| s.gap(20.0))`.
.id(id: Id)  // See `Dialog::id`.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show<R>(ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Returns `None` while nothing is drawn.
.show_at<R>(ui, open: &mut bool, detent: &mut usize, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Like `Sheet::show`, with the index of the current detent in your hands: read it, or change it to move the sheet.

── Edge  // A side of the window.
enum Edge { Left, Right, Top, Bottom }
实现: Copy Clone Default PartialEq Eq
```

### 20.4 `Popover`：贴着组件的气泡

内容任意。只是一串命令时用菜单（第 19 章）。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool, volume: &mut f32) {
    let button = ui.button("音量");
    if button.clicked() {
        *open = !*open;
    }
    Popover::new(&button).side(Side::Bottom).show(ui, open, |ui| ui.slider("音量", volume, 0.0..=1.0));
}
```

`.glass(..)` 换材质，`.spring(..)` 和 `.close_spring(..)` 换出现和消失的动效。

```text
── Popover  // A floating panel attached to a widget, usually a button.
Popover::new(anchor: &Response)
.side(s: Side)  // Preferred side; the opposite one is used when there is no room.
.align_to(a: f32)  // 0 lines up the starts, 0.5 the centres, 1 the ends.
.distance(gap: f32)
.match_width()  // At least as wide as the anchor.
.radius(r: f32)
.glass(g: Glass)  // Your own glass for it.
.spring(s: Spring)  // How it comes in.
.close_spring(s: Spring)  // How it leaves.
.show<R>(ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Closes itself (by setting `open` to false) on Escape and on clicks outside, when it is disabled and when its widget is scrolled out of sight. Then the widget gets the keyboard focus back.
+ 布局方法

── Side  // The side of the anchor a popup opens on. It flips when there is no room.
enum Side { Bottom, Top, Left, Right }
实现: Copy Clone Default PartialEq Eq
```

### 20.5 `Tooltip`：说明

`.tooltip(ui, "文字")` 可以接在任何 `Response` 后面，它把 `Response` 原样还回来：`if ui.icon_button(icons::SAVE, "保存").tooltip(ui, "Ctrl+S").clicked() { … }`。文字超过 280 像素宽会自动换行。默认出现在组件上方，指针停 0.5 秒；禁用的组件也会显示，可以用来说明为什么不能点。

```text
── Tooltip  // Explains a widget while the pointer rests on it or the keyboard is at it.
Tooltip::new(anchor: &Response)
.side(s: Side)
.delay(secs: f32)  // Seconds the pointer must rest first, 0.5 unless set.
.text(ui, text: Text)
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show(ui, f: impl FnOnce(&mut Ui))  // A tooltip with any content. It cannot be interacted with.
```

`Response` 上来自菜单和提示的两个方法：`.context_menu(ui, |m| …) -> Response`、`.tooltip(ui, text: Text) -> Response`，见 [2.1](#21-response组件发生了什么)。

### 20.6 `Toast`：角落里的短消息

在任何地方调用一次就行，不用每帧调用。同一个 `id` 的提示会原地更新，适合进度。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, progress: Option<f32>) {
    let undo = Id::new("undo");
    if ui.button("删除").clicked() {
        ui.toast("已保存");                              // 最简单的写法
        ui.show_toast(Toast::success("已删除").description("3 张照片").action("撤销").id(undo));
    }
    if ui.toast_action(undo) { /* 用户按了“撤销” */ }

    let upload = Id::new("upload");
    if ui.button("上传").clicked() {
        ui.show_toast(Toast::loading("正在上传…").id(upload));
    }
    if let Some(p) = progress && ui.has_toast(upload) {   // 用户关掉了就不要再弹出来
        ui.show_toast(Toast::loading("正在上传…").progress(p).id(upload));
    }
}
```

`Toast::loading` 不会自己离开，进度到 100% 也一样。做完时用同一个 `id` 换掉它：`ui.show_toast(Toast::success("已上传").id(upload))`，或者 `ui.dismiss_toast(upload)`。

默认在右下角，最多同时露出 3 条（`max_visible` 可以是 1 到 8），其余的藏在后面。停留 4 秒；有说明、有按钮或者是 `danger` 时 6 秒；鼠标停在上面、键盘焦点在里面、窗口隐藏时不计时。

窗口底部有播放栏时，给提示让出位置：`ui.set_toast_options(ToastOptions { margin: Edges::new(20.0, 20.0, 20.0, 100.0), ..Default::default() })`。

```text
── Toast  // A short message in a corner of the window. Show it with `Ui::show_toast`.
Toast::new(title: Text)  // Without an icon.
Toast::info(title: Text)  // With the blue sign for something worth knowing.
Toast::success(title: Text)  // With the green tick for something that worked.
Toast::warning(title: Text)  // With the orange sign for something to look at.
Toast::danger(title: Text)  // With the red sign for something that failed.
Toast::loading(title: Text)  // With a spinner. It stays until you replace or dismiss it, so give it an `id`.
.description(s: Text)  // A quieter line below the title.
.icon(i: Icon)  // Instead of the sign that belongs to the kind.
.action(label: Text)  // A button. Ask `Ui::toast_action` whether it was pressed.
.progress(p: f32)  // How far the work it reports about has come, 0 to 1. Takes the place of the line that shows the remaining time. Show it again with the same id as the work goes on, but only while `Ui::has_toast` says yes: otherwise it comes back when the user throws it away.
.duration(secs: f32)  // Seconds until it leaves: 4 unless set, and longer when there is more to read or do.
.persistent()  // Stay until it is closed.
.id(id: Id)  // A toast with the id of one that is still there takes its place.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
实现: Clone

── ToastOptions  // How all toasts of the window behave. See `Ui::set_toast_options`.
struct ToastOptions {
    position: ToastPosition,  // The corner or edge they gather at.
    max_visible: usize,  // Older ones are hidden behind the others: 3 unless set, 8 at most.
    margin: Edges,  // Distance from the edges of the window, `Edges::all(20.0)` by default. Give an edge more when there is a bar that toasts must not cover.
    width: f32,  // Narrower in windows that have no room for it. The default of 356 follows a scaled theme, another width is taken as it is.
}
实现: Copy Clone Default PartialEq

── ToastPosition  // Where toasts appear.
enum ToastPosition { TopLeft, TopCenter, TopRight, BottomLeft, BottomCenter, BottomRight }
实现: Copy Clone Default PartialEq Eq

ui.toast(text: Text) -> Id  // Say something in passing: `ui.toast("Saved")`. Works anywhere in the frame.
ui.show_toast(toast: Toast) -> Id  // Show a toast, or change the one with the same id. Returns its id.
ui.toast_action(id: Id) -> bool  // Whether the button of this toast was pressed. Says so once.
ui.dismiss_toast(id: Id)  // Close a toast early.
ui.dismiss_all_toasts()  // Close all of them.
ui.has_toast(id: Id) -> bool  // Whether this toast is still there.
ui.set_toast_options(o: ToastOptions)  // Position, number and size of all toasts. Call it once or in every frame.
```

### 20.7 `Banner`：页面里的横幅

一直留在页面里，直到用户关掉。`clicked()` 是按了操作按钮，`changed()` 是被关闭。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool) {
    let offline = Banner::warning("网络已断开").text("修改会先存在本机。").action("重试").show(ui, open);
    if offline.clicked() { /* 重新连接 */ }
}
```

```text
── Banner  // A message inside a page that stays until it is dealt with. The response is `clicked` when the action was pressed and `changed` when the banner was closed. Keep calling `show` while it is closed, so that its space can close up.
Banner::new(kind: StatusKind, title: Text)  // A banner of any kind; see also the four shortcuts.
Banner::info(title: Text)  // Something worth knowing, in blue.
Banner::success(title: Text)  // Something that worked, in green.
Banner::warning(title: Text)  // Something to look at, in orange.
Banner::danger(title: Text)  // Something that failed, in red.
.text(t: Text)  // Details below the title.
.action(label: Text)  // A button that helps.
.icon(i: Icon)  // Instead of the icon that belongs to the kind.
.closable(on: bool)  // Whether there is a cross to close it. On by default.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show(ui, open: &mut bool) -> Response  // The response is `clicked` when the action was pressed and `changed` when the banner was closed.
+ 布局方法

── StatusKind  // How good or bad the news is. Used by `Banner` and `Toast`.
enum StatusKind { Info, Success, Warning, Danger }
.color(ui: &Ui) -> Color  // The colour of this kind in the current theme.
.icon() -> Icon  // The sign of this kind.
实现: Copy Clone Default PartialEq Eq
```

### 20.8 `Floating`：自己做浮层

`Popover`、`Tooltip`、`HoverCard` 和 `ComboBox` 的列表都建立在它上面；菜单和 `Select` 的列表不是。只有上面的组件都不合适时才用。

`.priority(..)` 越大越靠上，`Floating` 默认是 0。其他浮层：悬浮的 `BottomBar` 和 `Dock` 是 -10，`Popover` 0，`.modeless()` 的抽屉 5，`FloatingPanel` 6，`FloatingButton` 7，`Capsule` 8，菜单和弹窗从 10 开始，`CommandPalette` 30，`Toast` 50，`Tooltip` 100。在某个浮层里面打开的浮层，至少和它一样高。

```text
── Floating  // A sheet of glass above everything else that condenses out of the place it belongs to. `Popover`, `Tooltip` and `HoverCard` are built on this; use it directly for your own floating widgets.
Floating::new(id: Id, placement: Placement)
Floating::beside(id: Id, anchor: Id, side: Side, align: f32)  // Next to a widget, starts or centres or ends aligned (0, 0.5, 1).
.glass(g: Glass)
.radius(r: f32)
.priority(p: i32)
.passive()  // Leave `Ui::dismissed` and the pointer alone, as tooltips do.
.spring(s: Spring)  // How it comes in.
.close_spring(s: Spring)  // How it leaves; by default quickly. It never comes back on the way, so only the time counts.
.show<R>(ui, open: bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Show the content while `open`, and while it fades out afterwards. Returns `None` when nothing is drawn.
+ 布局方法

── Placement  // Where an overlay goes.
enum Placement {
    Fill,  // Covers the window; arrange the content with a `Style`.
    Anchor {  // Next to another node.
        to: Id,
        side: Side,
        align: f32,  // 0 aligns the starts, 0.5 the centres, 1 the ends.
        gap: f32,
        match_width: bool,  // At least as wide as the anchor.
    },
    At(Vec2),  // Top-left corner at a point, for context menus.
}
实现: Copy Clone PartialEq

ui.dismissed(id: Id, anchor: Option<Id>) -> bool  // Whether the user wants a dismissable overlay to go away: Escape while it is the topmost one, or a press outside of it. Presses on `anchor` do not count, because the anchor toggles the overlay itself.
ui.escape_pressed(id: Id) -> bool  // Escape was pressed while this dismissable overlay was the topmost one. For overlays that decide themselves what a press outside means.
ui.overlay_side(id: Id) -> Option<Side>  // The side an anchored overlay ended up on.
```

### 20.9 `FloatingPanel`：窗口里的小窗口

工具面板、检查器、聊天窗。用户抓住标题拖动、甩出去，会吸附到边和角；拖边缘改大小；内容太高时滚动。旁边的东西照常能点。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, open: &mut bool, size: &mut f32) {
    let panel = FloatingPanel::new("画笔")
        .icon(icons::PALETTE)
        .place(FloatPlace::TopRight)
        .collapsible(FloatCollapse::Bubble)          // 双击标题或点按钮，收成一个圆泡
        .footer(|ui| {
            ui.button("重置");
        })
        .show(ui, open, |ui| {
            Slider::new(1.0..=80.0).label("大小").show(ui, size);
        });
    if panel.moved {
        println!("{:?}", panel.rect);                // 想记住位置就自己存起来
    }
}
```

- 每一帧都调用，`open` 是 `false` 时也要，这样才能淡出。
- `rect` 是它最后停下的位置和大小（收起时是小的那个）。库不写磁盘：在 `panel.moved || panel.resized` 且没有 `collapsed` 时存下来，下次启动时写 `.at(rect.min()).size(rect.w, rect.h)`。`.at(..)` 要写在 `.place(..)` 后面，或者不写 `.place(..)`，否则不起作用。写了 `.size(宽, 高)` 后高度不再跟着内容变。
- 用标题区分不同的面板。标题会变或者重复时给 `.id(..)`。
- 两个面板不要用同一个 `.place(..)`，否则会正好叠在一起。
- 键盘：Tab 走到面板，方向键移动，Shift + 方向键改大小，Esc 关闭。
- `.material(Material::CLEAN)` 换材质；`.on_desktop(true)` 放到桌面上，盖在其他程序上面，主窗口隐藏了也还在。

```text
── FloatingPanel  // A small window inside the window: tools, a player, notes, anything that should stay at hand while the user goes on working beside it. It is carried around by its header, can be thrown, snaps to edges and corners and stays in its place when the window changes its size. A press brings it to the front of other panels. Clicks beside it go to what is there. Content that is higher than the panel scrolls. With the keyboard: once Tab has reached the panel itself, the arrow keys move it, together with Shift they change its size, and Escape closes it.
FloatingPanel::new(title: Text)  // A panel in the top right corner, as high as its content. Panels are told apart by their titles; give them ids when those change.
.icon(i: Icon)  // Before the title, and on the bubble.
.id(id: Id)
.at(p: impl Into<Vec2>)  // Where its top left corner is when it is shown for the first time. After that the user decides.
.place(p: FloatPlace)  // The corner or side it begins at, top right unless set.
.margin(m: impl Into<Edges>)  // Distance it keeps from the edges of the window, 14 unless set. Give an edge more when there is a bar that must not be covered.
.size(w: f32, h: impl Into<Len>)  // Size it begins with. A height of `Len::Auto`, which is the default, follows the content.
.min_size(w: f32, h: f32)  // The user cannot make it smaller than this.
.max_size(w: f32, h: f32)  // It never gets larger than this, whatever is in it.
.resizable(on: bool)  // Whether its edges and corners can be pulled. On unless set.
.draggable(on: bool)  // Whether it can be carried around by its header. On unless set.
.drag_anywhere()  // Also carry it by everything in it that has no use for a drag itself.
.snap(distance: f32)  // Let go this close to an edge or a corner, it moves right there. 24 unless set; 0 turns it off.
.keep_inside(on: bool)  // `false`: it may be pushed out of the window as far as something is left to grab it by.
.collapsible(to: FloatCollapse)  // A double click on the header, or the button in it, makes it small. The same brings a header back; a bubble opens with one click.
.start_collapsed(on: bool)  // Begin small. Needs `collapsible`.
.closable(on: bool)  // The round button in the corner, and Escape while the panel has the focus. On unless set.
.header(f: impl FnOnce(&mut Ui) + 'a)  // Something of your own in the header, after the title: a switch, a menu, tabs.
.footer(f: impl FnOnce(&mut Ui) + 'a)  // A row at the bottom that stays while the content scrolls.
.content(f: impl FnOnce(Style) -> Style)  // Arrange the content, for example `.content(|s| s.gap(20.0))`.
.padding(e: impl Into<Edges>)  // Space around the content, 16 unless set. The header has its own.
.radius(r: f32)
.glass(g: Glass)  // Your own material instead of the one of everything that floats.
.material(m: impl Into<Material>)  // Make it, and everything in it, of another material than the rest, for example `Material::CLEAN`. See `Styled::material`.
.on_desktop(on: bool)  // Put it on the desktop, above the windows of all programs, instead of into this window. It stays there while the window is hidden. For more choices, like glass that bends what is behind it, show it in a `DesktopLayer` of your own.
.priority(p: i32)  // Draw above overlays of lower priority: 6 unless set. Dialogs begin at 10.
.show<R>(ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> FloatingPanelResponse<R>  // Call it in every frame, also while it is closed, so that it can fade out. The user closes it by setting `open` to `false`.

── FloatingPanelResponse  // What happened to a `FloatingPanel`.
struct FloatingPanelResponse<R> {
    rect: Rect,  // Where it lies, or comes to rest. Keep it to open the panel at the same place the next time. Empty while nothing is drawn.
    collapsed: bool,  // It is only a header or a bubble now.
    moved: bool,  // The user moved it in this frame.
    resized: bool,  // The user changed its size in this frame.
    closed: bool,  // The user closed it in this frame.
    inner: Option<R>,  // What the content returned; `None` while it is not shown.
}
实现: Copy Clone

── FloatPlace  // Nine places in the window for something that floats.
enum FloatPlace { TopLeft, Top, TopRight, Left, Center, Right, BottomLeft, Bottom, BottomRight }
实现: Copy Clone Default PartialEq Eq

── FloatCollapse  // What is left of a `FloatingPanel` that was collapsed.
enum FloatCollapse {
    Header,  // Its header.
    Bubble,  // A round bubble with its icon, at the side of the window where the panel lies.
}
实现: Copy Clone Default PartialEq Eq
```

### 20.10 `FloatingButton`：悬浮按钮

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, unread: u64, done: Option<f32>) {
    let new = FloatingButton::new(icons::PLUS, "新建")
        .prominent()
        .action(icons::EDIT, "笔记")                 // 有子操作时，点一下像水滴一样分出来
        .action(icons::CAMERA, "照片")
        .show(ui);
    if new.picked == Some(0) { /* 新建笔记 */ }

    let help = FloatingButton::new(icons::CHAT, "帮助")
        .place(FloatPlace::BottomLeft)
        .draggable(true)                             // 可以拖走（默认不行），松手吸附到左边或右边，哪边近去哪边
        .half_hidden(true)                           // 没人用时缩进边缘一半，鼠标靠近再出来
        .badge(Badge::count(unread))
        .progress(done)
        .show(ui);
    help.response.tooltip(ui, "帮助");
    if help.clicked() { /* 打开对话 */ }
}
```

- 不参与布局，在哪里调用都一样。
- 移动 4 像素以内仍算点击；拖动不会算成点击。
- 有子操作时点击只负责展开和收起，这时看 `picked`，不要看 `clicked()`。
- 圆按钮不显示文字，用 `response.tooltip(..)` 说明；`.extended(true)` 把文字展开。
- `.on_desktop(true)` 变成桌面悬浮球：主窗口隐藏了也还在，点它可以 `ui.show_window()`。

```text
── FloatingButton  // A round button that floats above the content, for the one thing people do most. It can be carried around, also with the arrow keys, and comes to rest at the nearest side. With `action`s in it, a click lets them bud off like drops of liquid. Call it in every frame, anywhere: it does not take part in the layout.
FloatingButton::new(icon: Icon, label: Text)  // Only the icon is shown, unless the button is `extended`.
.extended(on: bool)  // Show the label beside the icon. It flows open and closed, for example while scrolling.
.place(p: FloatPlace)  // Where it lies, or where it begins when it can be dragged. Bottom right unless set.
.margin(m: impl Into<Edges>)  // Distance from the edges of the window, 20 unless set.
.control_size(s: ControlSize)  // 40, 56 or 72 pixels.
.small()
.large()
.draggable(on: bool)  // Let the user carry it to another place. Off unless set.
.snap(on: bool)  // Whether it goes to the nearest side when it is let go. On unless set.
.half_hidden(on: bool)  // Slip halfway out of the window when nobody uses it, and come back when the pointer is near.
.idle_opacity(o: f32)  // How much of it can be seen while nobody uses it: 1 unless set.
.visible(on: bool)  // Shrinks away and pops up again.
.badge(b: Badge)  // A number or a dot on its corner: `Badge::count(3)`, `Badge::dot()`.
.progress(p: impl Into<Option<f32>>)  // A ring around it that closes as the work goes on, 0 to 1. `None` takes it away.
.prominent()  // Glass tinted with the accent colour.
.tinted(c: Color)  // Glass in your own colour.
.glass(g: Glass)  // Your own material.
.material(m: impl Into<Material>)  // Make it, and everything in it, of another material than the rest, for example `Material::CLEAN`. See `Styled::material`.
.on_desktop(on: bool)  // Put it on the desktop, above the windows of all programs, instead of into this window. It stays there while the window is hidden, so that a click can bring the window back. For more choices show it in a `DesktopLayer` of your own.
.action(icon: Icon, label: Text)  // Add an action. The first one ends up closest to the button; at most twelve are shown, fewer in a small window.
.priority(p: i32)  // Draw above overlays of lower priority: 7 unless set. Dialogs begin at 10.
.id(id: Id)  // Buttons are told apart by their labels. Give them ids when those change.
.show(ui) -> FloatingButtonResponse  // Draw the button above everything around it.

── FloatingButtonResponse  // What happened to a `FloatingButton`.
struct FloatingButtonResponse {
    response: Response,  // The button itself.
    picked: Option<usize>,  // The action the user chose.
    open: bool,  // Its actions are out.
    rect: Rect,  // Where it lies, or comes to rest.
}
.clicked() -> bool  // It was clicked. Moving it does not count.
实现: Copy Clone
```

### 20.11 `Capsule`：说明此刻正在发生什么的胶囊

录音中、正在听写、已复制。从小到大弹出，内容变长时跟着变宽，换字时旧的上移、新的接上。

```rust
use synex_ui::prelude::*;

/// 按住空格说话：桌面下方出现胶囊，盖在其他程序上面
fn build(ui: &mut Ui, level: f32, busy: bool) {
    let talking = ui.is_key_down(Key::Space);
    let wave = Waveform::new(level).thinking(busy);
    Capsule::new().wave(wave).material(Material::CLEAN).on_desktop(true).show(ui, talking || busy);

    if ui.button("复制").clicked() {
        ui.show_capsule(Capsule::text("已复制").icon(icons::CHECK));      // 调用一次，2 秒后自己离开
    }

    let stop = Capsule::new().id(Id::new("timer")).place(FloatPlace::Top).padding((16.0, 0.0, 5.0, 0.0)).show_with(ui, talking, |ui| {
        ui.label("0:07");
        Button::icon_only(icons::STOP, "停止").small().show(ui).clicked()
    });
    if stop == Some(true) { /* 停止录音 */ }
}
```

- `show` 和 `show_with` 每一帧都调用；`ui.show_capsule(..)` 只调用一次，`.duration(秒)` 改停留时间，新的会接替旧的。
- 同一个位置的几个胶囊自动排成一列，一个离开后其他的滑过去。
- `.on_desktop(true)` 出现在鼠标所在的屏幕上。用 `show` 的胶囊让点击穿过去；用 `show_with` 的可以点里面的按钮。
- 要更长的文字或者需要回答时，用 `Toast`。

```text
── Capsule  // A small pill that says what is going on right now: recording, thinking, copied. It springs up at the bottom of the window and is as wide as its content, also when that changes. Show it for as long as something goes on, or for a moment with `Ui::show_capsule`. One that comes to a place where there is one already lines up beside it.
Capsule::new()  // An empty one, at the bottom centre of the window.
Capsule::text(s: Text)  // With a few words in it. When they change, the new ones take over from the old ones.
.icon(i: Icon)  // Before the words.
.wave(w: Waveform)  // The bars of a voice, before the words.
.place(p: FloatPlace)  // One of nine places in the window, the middle of the bottom unless set.
.margin(m: impl Into<Edges>)  // Distance from the edges of the window, 26 unless set.
.height(px: f32)  // 38 unless set. It can be round at any height.
.content(f: impl FnOnce(Style) -> Style)  // Arrange the content, for example `.content(|s| s.gap(16.0))`.
.padding(e: impl Into<Edges>)  // Space around the content. Give a round button at an end as much as it has above and below.
.glass(g: Glass)  // Your own material instead of the one of everything that floats.
.material(m: impl Into<Material>)  // Make it, and everything in it, of another material than the rest, for example `Material::CLEAN`. See `Styled::material`.
.on_desktop(on: bool)  // Put it on the desktop, above the windows of all programs and on the screen where the user is working, instead of into this window. The window may be hidden meanwhile. Clicks on one that is shown with `show` reach what is below it. For more choices show it in a `DesktopLayer` of your own.
.duration(secs: f32)  // Seconds that `Ui::show_capsule` shows it for: 2 unless set.
.priority(p: i32)  // Draw above overlays of lower priority: 8 unless set. Dialogs begin at 10.
.id(id: Id)  // Capsules are told apart by the order they are shown in. Give them ids when some of them are only shown now and then.
.show(ui, open: bool)  // Show words, icon and bars while `open`. Call it in every frame, also while it is closed, so that it can leave.
.show_with<R>(ui, open: bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Show anything while `open`: buttons, a clock, a picture. Returns `None` when nothing is drawn.
实现: Clone Default

ui.show_capsule(c: Capsule)  // Show a `Capsule` for a moment: `ui.show_capsule(Capsule::text("Copied").icon(icons::CHECK))`. Call it once; it leaves by itself. Another one takes over from it. For messages that need more words, or an answer, there are toasts.
ui.hide_capsule()  // Let it leave early.
```

### 20.12 `Waveform`：声音的波形

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, level: f32, busy: bool) {
    Waveform::new(level).thinking(busy).scale(2.0).bars(25).show(ui);
}
```

每一帧给它麦克风的音量（0 到 1）。安静时是一排不动的圆点，不占资源；`thinking` 时一道光从左到右流过，表示正在处理。库本身不录音。大小只由 `.scale(..)` 和 `.bars(..)` 决定，写 `.width(..)`、`.height(..)` 不起作用。

```text
── Waveform  // Round bars that dance to a voice, tallest in the middle. Give it the loudness of the microphone in every frame; it follows at once when it gets louder and calms down slowly. While the app works on what was said, turn on `thinking`: a light runs through the bars. In silence they are a row of dots that costs nothing.
Waveform::new(level: f32)  // `level` is how loud it is, from 0 to 1.
.thinking(on: bool)  // Let a light run through quiet bars instead, whatever the level is.
.bars(n: usize)  // How many bars; 17 unless set.
.scale(k: f32)  // Larger or smaller. At 1 it is 24 pixels high; unless set it follows a scaled theme.
.color(c: Color)  // Colour to use instead of the one of text.
.label(s: Text)  // For screen readers.
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
.show(ui) -> Response  // Draw the bars.
+ 布局方法
实现: Clone
```

### 20.13 `HoverCard`：悬停卡片

指针停在组件上时，旁边出现一张可以操作的卡片。几个字的说明用 `Tooltip`，要点一下才打开的用 `Popover`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, following: &mut bool) {
    let person = Avatar::new("Ada Lovelace").show(ui);
    HoverCard::new(&person).width(260.0).show(ui, |ui| {
        ui.subheading("Ada Lovelace");
        ui.switch("关注", following);
    });
}
```

指针可以移进卡片。键盘走到组件时也会打开，按 Tab 进入卡片；手指按住组件打开，点别处关闭；Esc 或点一下组件关闭。每一帧都要调用。

```text
── HoverCard  // Any content beside a widget the pointer rests on. Unlike in a `Tooltip` the pointer may move into it, to press a button or follow a link there. It also opens when the keyboard gets to the widget, and Tab leads on into the card. A finger opens it by resting on the widget, unless that opens a `ContextMenu`; then it stays until something else is touched. Escape, a click on the widget and dragging it close it; while the user types in it, it stays.
HoverCard::new(anchor: &Response)
.side(s: Side)  // Preferred side; the opposite one is used when there is no room.
.align_to(a: f32)  // 0 lines up the starts, 0.5 the centres, 1 the ends.
.distance(gap: f32)
.delay(secs: f32)  // Seconds the pointer must rest first, 0.4 unless set. On the way from one card to the next it does not have to.
.linger(secs: f32)  // Seconds the card stays after the pointer has left, 0.25 unless set. It has to be long enough for the way from the widget to the card.
.radius(r: f32)
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Call it in every frame, right after the widget. Returns `None` while nothing is drawn.
+ 布局方法
```

### 20.14 `Tour`：新手引导

除了正在讲的组件，其他都变暗；旁边的卡片说明它是什么。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, tour: &mut Option<usize>, seen: &mut bool) {   // None 是没有在引导，从 Some(0) 开始
    let new = ui.button("新建");
    let search = ui.button("搜索");
    let end = Tour::new([
        TourStep::new("欢迎").text("每天都会用到的两件事。"),
        TourStep::new("从这里开始").text("新建一个项目。").target(new.id),
        TourStep::new("什么都能找到").text("也可以按 Ctrl+F。").target(search.id).side(Side::Right),
    ])
    .show(ui, tour);
    if end.is_some() {
        *seen = true;                      // TourEnd::Finished 看完了，TourEnd::Skipped 跳过了
    }
}
```

- 每一帧都要调用，写在组件的后面。
- 回车和右方向键往后，左方向键往前，Esc 离开。
- 目标会自动滚动到看得见的地方；目标不在时，卡片在窗口中间。
- 文字写短一点。窗口太矮放不下时，卡片里的文字可以滚动，按钮一直看得见。

```text
── Tour  // Leads through the most important widgets of a window. The rest is dark and out of reach meanwhile. `step` is the stop it is at, counted from 0, and `None` while there is no tour. Call it in every frame, after the widgets. Enter and the right arrow key go on, the left one goes back and Escape leaves.
Tour::new(steps: impl IntoIterator<Item = TourStep>)
.id(id: Id)
.show(ui, step: &mut Option<usize>) -> Option<TourEnd>  // Returns how it ended, in the frame in which it does.
+ 布局方法

── TourStep  // One stop of a `Tour`.
TourStep::new(title: Text)  // Without a `target` the card is in the middle of the window, for a welcome.
.target(id: Id)  // The widget it is about: the `id` of its `Response`, or of a panel. It is scrolled into view. If it is not there, the card is in the middle.
.text(s: Text)
.side(s: Side)  // Where the card goes if there is room.
.radius(r: f32)  // Radius of the corners of the widget.
实现: Clone

── TourEnd  // How a `Tour` ended.
enum TourEnd {
    Finished,  // The user saw all of it.
    Skipped,  // With the button or with Escape.
}
实现: Copy Clone PartialEq Eq
```

## 21. 导航和窗口结构

### 21.1 `TitleBar`：标题栏

配合 `App::frameless()`：拖动、双击最大化、最小化和关闭都由它负责。窗口有系统标题栏时，标题和窗口按钮自动省略，所以同一段代码两种情况都能用。放在界面最上面。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, query: &mut String) {
    TitleBar::new("笔记")
        .icon(icons::EDIT)
        .middle(|ui| _ = TextField::new().search().small().width(260.0).show(ui, query))
        .end(|ui| _ = ui.icon_button(icons::SETTINGS, "设置"))
        .show(ui);
}
```

```text
── TitleBar  // The title bar of a window made with `App::frameless`: it moves the window when dragged and maximises it on a double click. When the window has a system title bar, the title, the icon and the window buttons are left out, so the same code works for both. Without any slots nothing is shown then.
TitleBar::new(title: Text)  // A bar with this title, which may be empty.
.icon(i: Icon)  // The icon of the app or document, before the title.
.buttons(b: TitleBarButtons)  // How the window buttons look; as on this system by default.
.start(f: impl FnOnce(&mut Ui) + 'a)  // Content after the title, or after the lights of macOS.
.middle(f: impl FnOnce(&mut Ui) + 'a)  // Content in the middle of the window, such as tabs or a search field.
.end(f: impl FnOnce(&mut Ui) + 'a)  // Content at the end, before the window buttons.
.glass()  // Put a pane of frosted glass behind the bar, for a window whose content or wallpaper reaches up to its top edge.
.pin_button()  // A button before those of the window that keeps it above all others, for a small tool or a note. It does what `Ui::set_always_on_top` does, also in a `manual` bar, and like the other buttons it is left out when the window has a system title bar.
.manual()  // Do not send commands to the window; act on `TitleBarResponse::command` yourself, for example to ask about unsaved changes before closing.
.window(s: WindowState)  // Pretend the window is in this state, for previews.
.button_labels(l: [&str; 4])  // What screen readers call the buttons: minimise, maximise, restore, close.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui) -> TitleBarResponse  // Draw the bar. Without content of its own it takes no room in a window that has a system title bar.
+ 布局方法

── TitleBarButtons  // How the buttons of a `TitleBar` look and where they are.
enum TitleBarButtons {
    Auto,  // What people are used to on this system.
    Windows,  // Three wide buttons at the end.
    Mac,  // Red, yellow and green lights at the start.
    Hidden,  // None, for example because the content draws its own.
}
实现: Copy Clone Default PartialEq Eq

── TitleBarResponse  // What happened to a `TitleBar`.
struct TitleBarResponse {
    response: Response,  // The bar itself.
    command: Option<WindowCommand>,  // What the user asked of the window. It was already carried out, unless the bar is `manual`.
}
实现: Clone
```

### 21.2 `Toolbar`、`LiquidToolbar`：工具栏

`Toolbar` 放不下的按钮自动收进 `…` 里（`.custom(..)` 放进去的组件放不下时直接不显示）。`LiquidToolbar` 的按钮可以像水滴一样从栏里分离出来；它没有 `…`，放不下时按钮变窄，所以只放几个（最多 16 个）。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, bold: &mut bool, selecting: bool) {
    Toolbar::new().show(ui, |t| {
        if t.button(icons::UNDO, "撤销").clicked() { /* … */ }
        t.separator();
        t.group(|t| {
            t.toggle(icons::BOLD, "粗体", bold);
            t.button(icons::LINK, "链接");
        });
        t.spacer();
        t.button(icons::SHARE, "分享");
    });
    let bar = LiquidToolbar::new()
        .item(icons::SHARE, "分享")
        .item(icons::HEART, "喜欢")
        .item(icons::CHECK, "完成")
        .detached(selecting)                         // 只对刚加的这一个有效
        .show(ui);
    if bar.picked == Some(2) { /* 完成 */ }
}
```

```text
── Toolbar  // A bar of glass with icon buttons. What does not fit moves into a list behind a `…` button; choosing it there counts as a click on the button.
Toolbar::new()  // A bar of glass, as wide as its buttons.
.flat()  // A quiet ground instead of glass, for use inside a panel.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui, f: impl FnOnce(&mut ToolbarList<'_>)) -> Response  // Draw the bar; `f` adds the buttons in order.
+ 布局方法
实现: Default

── ToolbarList  // Collects the content of a `Toolbar`.
.button(icon: Icon, label: Text) -> Response  // An icon button. The label shows as a tooltip and in the list of what did not fit.
.toggle(icon: Icon, label: Text, on: &mut bool) -> Response  // A button that stays on until it is clicked again.
.selectable(icon: Icon, label: Text, on: bool) -> Response  // A button that is drawn as selected while `on`.
.separator()  // A thin line between groups.
.spacer()  // Push what follows to the far end. The bar gets as wide as it can.
.group(f: impl FnOnce(&mut ToolbarList<'_>))  // Buttons that belong together, on a common ground.
.custom(f: impl FnOnce(&mut Ui))  // Any other widget. It is left out when there is no room.
.disabled(disabled: bool, f: impl FnOnce(&mut ToolbarList<'_>))  // Switch off the buttons inside.

── LiquidToolbar  // Buttons in one bar of glass. A detached button splits off into a drop of its own, pulling a neck behind it, and flows back when it is attached again.
LiquidToolbar::new()  // An empty bar.
.item(icon: Icon, label: Text)  // Add a button. At most sixteen are shown.
.detached(on: bool)  // Whether the button added last floats on its own.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui) -> LiquidToolbarResponse  // Draw the bar and report which button was clicked.
+ 布局方法
实现: Default

── LiquidToolbarResponse  // What happened to a `LiquidToolbar`.
struct LiquidToolbarResponse {
    response: Response,  // The whole bar.
    picked: Option<usize>,  // The button that was clicked.
}
实现: Copy Clone
```

### 21.3 `Sidebar`：侧栏

`s.item(..)` 按出现的顺序编号（0、1、2…，嵌套的也算），选中值是 `usize`。条目会增减时用 `s.entry(键, ..)`，选中值就是键本身。

```rust
use synex_ui::prelude::*;

#[derive(Clone, PartialEq, Hash)]
enum Place { Home, Inbox, Project(u32) }

fn simple(ui: &mut Ui, place: &mut usize, collapsed: &mut bool) {
    Sidebar::new().collapsible(collapsed).resizable(200.0, 340.0).show(ui, place, |s| {
        s.item(icons::HOME, "首页");
        s.item(icons::MAIL, "收件箱").badge("3");
        s.group("资料库");
        s.item(icons::FOLDER, "项目");
        s.nested(|s| {
            s.item(icons::FILE, "SynexUI");
        });
    });
}

fn keyed(ui: &mut Ui, place: &mut Place, projects: &[(u32, String)]) {
    Sidebar::new()
        .footer(|ui, open| ui.sidebar_card(open, "Ada", "在线", |ui| _ = Avatar::new("Ada").size(28.0).show(ui)))
        .show(ui, place, |s| {
            s.entry(Place::Home, icons::HOME, "首页");
            s.entry(Place::Inbox, icons::MAIL, "收件箱");
            s.group("项目");
            for (id, name) in projects {
                s.entry(Place::Project(*id), icons::FOLDER, name.as_str());
            }
        });
}
```

```text
── Sidebar  // A floating glass column with the places of an app, in groups, with badges and nested items. A tinted drop glides to the current one. It can collapse to a narrow rail of icons and be resized by its edge.
Sidebar::new()  // A column of 240 px that cannot be resized or collapsed. In a scaled theme it is wider or narrower, with all in it.
.width(w: f32)  // Width when it is not collapsed.
.resizable(min: f32, max: f32)  // Let the user drag its edge. A double click on the edge restores the width.
.collapsed(on: bool)  // Show only the icons.
.collapsible(collapsed: &'a mut bool)  // Add a button that collapses it to a rail. Dragging the edge far enough does the same.
.header(f: impl FnOnce(&mut Ui, f32) + 'a)  // Something above the list, such as the name of the app. The number goes from 1 (wide) to 0 (collapsed); use it to fade what does not fit the rail.
.footer(f: impl FnOnce(&mut Ui, f32) + 'a)  // Something below the list, such as the account. See `Sidebar::header`.
.glass(g: Glass)  // Another kind of glass than that of panels.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show<'l, K>(ui, selected: &mut K, f: impl FnOnce(&mut SidebarList<'l, K>)) -> Response where K: PartialEq + Clone + Hash,  // Returns `changed` when the user went to another place.
+ 布局方法
实现: Default

── SidebarList  // Collects the content of a `Sidebar`.
.group(title: impl Into<Cow<'l, str>>)  // The title of the items that follow. An empty one only leaves a gap.
.entry(key: K, icon: impl Into<Option<Icon>>, label: impl Into<Cow<'l, str>>) -> &mut SidebarItem<'l, K>  // A place that is known by `key`.
.nested(f: impl FnOnce(&mut Self))  // Items that belong to the one before and can be folded away.
.item(icon: Icon, label: impl Into<Cow<'l, str>>) -> &mut SidebarItem<'l, usize>  // A place known by its number: the first item is 0, the next one 1 and so on, nested items included.

── SidebarItem  // One place in a `Sidebar`, or the title of a group. You get it from `SidebarList::item` to add details.
.badge(b: impl Into<Cow<'l, str>>) -> &mut Self  // A small counter at the end; an empty text shows a dot.
.color(c: Color) -> &mut Self  // Colour of the icon.
.enabled(on: bool) -> &mut Self  // A disabled item is faint and cannot be chosen.
.expanded(on: bool) -> &mut Self  // Whether nested items are visible before the user folds or unfolds them. They are by default.

ui.sidebar_card(open: f32, title: Text, detail: Text, mark: impl FnOnce(&mut Ui))  // A row for the header or footer of a `Sidebar`: a mark of 28 px that stays in the rail, and two lines of text that fade away. `open` is what the slot was given. In a scaled theme the mark is larger or smaller.
```

### 21.4 `Tabs`、`TabView`：标签页

`Tabs` 是标签栏，`TabView` 让页面随之滑动。标签可以关闭、拖动时，对自己的列表调用 `.apply(&mut 列表)`。`.closable()` 的标签用按钮、Delete 键或鼠标中键关闭。

页面里有滚动区域、或要占满剩余空间时，给 `TabView` 加 `.grow(1.0)`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, tab: &mut usize, files: &mut Vec<String>, file: &mut usize) {
    ui.tabs(["日", "周"], tab);
    TabView::new().show_pages(ui, *tab, |ui, page| match page {
        0 => ui.label("一天"),
        _ => ui.label("七天"),
    });
    Tabs::new([(icons::HOME, "首页"), (icons::USER, "我")]).underline().show(ui, tab);
    Tabs::new(&*files).closable().reorderable().show(ui, file).apply(files);
}
```

```text
── Tabs  // A row of tabs. A drop of glass marks the current one and flows over to the next.
Tabs::new<T: Into<TabItem>>(items: impl IntoIterator<Item = T>)  // One tab for each item: a label, an `(icon, label)` pair or a `TabItem`.
.underline()  // Mark the current tab with a line instead of a drop, for the top of a page.
.closable()  // Give every tab a button that closes it. The Delete key and a click with the middle button do the same.
.reorderable()  // Let the user drag tabs to another place, or move them with Ctrl+Shift+arrow.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, selected: &mut usize) -> TabsResponse  // Draw the row. An index past the end means that no tab is selected.
+ 布局方法

── TabItem  // One tab of `Tabs` or `BottomBar`. Plain strings and `(icon, text)` pairs convert to it.
TabItem::new(label: Text)  // A tab with this label.
.icon(i: Icon)  // An icon before the label.
.badge(b: Text)  // A small counter; an empty text shows a dot.
.key(k: impl Hash)  // What identifies the tab when the list changes; its label by default. Needed when labels change or repeat.
.closable(on: bool)  // Overrides `Tabs::closable` for this tab.
.enabled(on: bool)  // A disabled tab is faint and cannot be chosen.
可由这些类型转换（From）: &str, &&str, String, &String, Arc<str>, &Arc<str>, &TabItem, (Icon, &str), &(Icon, &str)
实现: Clone PartialEq

── TabsResponse  // What happened to `Tabs`. The selection is already adjusted to the new order; repeat the change on your list with `TabsResponse::apply`.
struct TabsResponse {
    response: Response,  // `changed` is set when another tab was selected.
    closed: Option<usize>,  // The user closed this tab.
    moved: Option<(usize, usize)>,  // The user moved a tab from one place to another.
}
.changed() -> bool  // Another tab was selected.
.apply<T>(list: &mut Vec<T>) -> Option<T>  // Remove the closed tab from `list` and move the dragged one. Returns the removed entry.
实现: Copy Clone

── TabView  // Slides its content in the direction of travel whenever the page changes: forward when the key gets larger, back when it gets smaller. The height follows smoothly. The view is as high as its page. For pages that fill the rest of a window, and above all for pages that scroll, let it grow: a `ScrollArea` in a view that follows its content has nothing to scroll.
TabView::new()  // Pages that move sideways.
.distance(px: f32)  // How far pages travel, in pixels; 36 unless set.
.vertical()  // Pages move up and down, as fits a sidebar.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show<K, R>(ui, key: K, f: impl FnOnce(&mut Ui) -> R) -> R where K: PartialOrd + Hash + Clone + 'static,  // Show the content of page `key`. The page before it disappears at once.
.show_pages<K, R>(ui, key: K, mut f: impl FnMut(&mut Ui, &K) -> R) -> R where K: PartialOrd + Hash + Clone + 'static,  // Show the content of page `key` while the page before it slides out. For that `f` is called for both; the page on its way out does not react to anything.
+ 布局方法
实现: Default

ui.tabs<T: Into<TabItem>>(items: impl IntoIterator<Item = T>, selected: &mut usize) -> Response  // A row of tabs with a glass drop on the current one.
ui.page_transition<K, R>(key: K, f: impl FnOnce(&mut Ui) -> R) -> R where K: PartialOrd + Hash + Clone + 'static,  // Slide the content in when `key` changes, in the direction of travel. See `TabView`.
```

### 21.5 `BottomBar`、`Dock`：底部栏

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, place: &mut usize, mail_open: bool) {
    BottomBar::new([(icons::HOME, "首页"), (icons::SEARCH, "搜索"), (icons::USER, "我")]).floating().show(ui, place);
    Dock::new().show(ui, |d| {
        if d.item(icons::HOME, "主页", Color::hex(0x2F80ED)).clicked() { /* 打开 */ }
        d.add(DockItem::new(icons::MAIL, "邮件", Color::hex(0x34C759)).running(mail_open).badge("2"));
        d.separator();
        d.item(icons::TRASH, "废纸篓", Color::hex(0x8E8E93));
    });
}
```

`BottomBar` 默认按内容决定宽度；写了 `.width(..)`（像素、`Len::FULL` 或 `Len::Pct(0.5)`）就用你给的宽度，各项平分。

```text
── BottomBar  // A floating bar of glass with the main places of an app. The highlight is a drop of clear glass: press the bar to lift it, drag it across the icons, which it magnifies, and let go to choose.
BottomBar::new<T: Into<TabItem>>(items: impl IntoIterator<Item = T>)  // One place for each item; give them short labels and an icon.
.label(text: Text)  // What screen readers call the bar.
.compact(on: bool)  // Shrink to the current item, for example while the page is being scrolled. A click on the small bar is reported as `clicked`, so you can open it again.
.floating()  // Float at the bottom of the window, above the page and below all other overlays.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui, selected: &mut usize) -> Response  // Draw the bar. `changed` is set when the user went to another place.
+ 布局方法

── Dock  // A glass shelf with tiles that swell under the pointer and push each other aside.
Dock::new()  // A dock along the bottom with tiles of 48 px, in a scaled theme larger or smaller ones.
.side(s: Side)  // The edge of the window it belongs to; tiles swell away from it.
.tile_size(px: f32)  // Size of a tile at rest. Tiles get smaller when there is not enough room.
.magnification(k: f32)  // How many times as large the tile under the pointer gets: 1.7 unless set, and 4 at most. 1 turns this off.
.floating()  // Float at its edge of the window, above the page and below all other overlays.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui, f: impl FnOnce(&mut DockList)) -> Response  // Draw the dock; `f` adds the tiles in order.
+ 布局方法
实现: Default

── DockItem  // One app in a `Dock`.
DockItem::new(icon: Icon, label: Text, color: Color)  // An icon on a tile of this colour: white, or dark on a light colour.
DockItem::picture(image: Image, label: Text)  // A picture cut to the shape of a tile.
.running(on: bool)  // Show a dot below it.
.launching(on: bool)  // Keep jumping until this is off again. Without it an item that is not running jumps twice when it is clicked.
.badge(b: Text)  // A small red mark on the corner; an empty text is just a dot.
.key(k: impl Hash)  // What identifies the item when the dock changes; its label by default.
实现: Clone

── DockList  // Collects the content of a `Dock`.
.item(icon: Icon, label: Text, color: Color) -> Response  // An icon on a tile of this colour: white, or dark on a light colour.
.add(item: DockItem) -> Response  // Add a tile. The response tells whether it was clicked.
.separator()  // A thin line between groups.
```

### 21.6 `Breadcrumb`、`Pagination`、`PageDots`、`Steps`

页码都从 0 开始。横向的 `Steps` 放不下时（每步不到 52 像素），只显示当前这一步、计数和一条进度，这时不能点。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, path: &mut Vec<String>, page: &mut usize, step: &mut usize) {
    if let Some(level) = Breadcrumb::new(&*path).show(ui).picked {
        path.truncate(level + 1);
    }
    if ui.pagination(42, page).changed() { /* 载入这一页 */ }
    ui.page_dots(5, page);
    Steps::new([("购物车", "3 件"), ("地址", ""), ("付款", "")]).clickable().show(ui, step);   // step == 3 表示全部完成
}
```

```text
── Breadcrumb  // The way from the start to the current place. When there is not enough room the middle folds into a `…` button that lists the hidden levels.
Breadcrumb::new<T: Into<BreadcrumbItem>>(items: impl IntoIterator<Item = T>)  // The path from the outermost level to the current one.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui) -> BreadcrumbResponse  // Draw the path and report which level was clicked.
+ 布局方法

── BreadcrumbItem  // One level of a `Breadcrumb`. Plain strings and `(icon, text)` pairs convert to it.
BreadcrumbItem::new(label: Text)  // A level with this name.
.icon(i: Icon)  // An icon before the name.
可由这些类型转换（From）: &str, &&str, String, &String, Arc<str>, &Arc<str>, &BreadcrumbItem, (Icon, &str), &(Icon, &str)
实现: Clone PartialEq

── BreadcrumbResponse  // What happened to a `Breadcrumb`.
struct BreadcrumbResponse {
    response: Response,  // The whole path.
    picked: Option<usize>,  // The level the user wants to go to.
}
实现: Copy Clone

── Pagination  // Choose one of many pages. The first page is 0. A glass drop slides to the current one, and long lists are shortened with an ellipsis that jumps ahead.
Pagination::new(pages: usize)  // For this many pages.
.siblings(n: usize)  // Pages to show on each side of the current one; 1 by default.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, page: &mut usize) -> Response  // Draw the pages; `page` counts from 0.
+ 布局方法

── PageDots  // Which page of a few is showing. The current dot stretches over to its neighbour like a drop. Click beside it, drag across it or use the arrow keys.
PageDots::new(count: usize)  // One dot for each page; with many pages only the ones around the current show.
.label(l: Text)  // What screen readers call it.
.backdrop()  // Put the dots in a small glass capsule, for use on pictures and the wallpaper.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.show(ui, page: &mut usize) -> Response  // Draw the dots. Click or drag to go to a page; `page` counts from 0.
+ 布局方法

── Steps  // Progress through a few steps. The value is the current step, counted from 0; the number of steps means everything is done. When it changes the line fills up and check marks are drawn one after another.
Steps::new<T: Into<StepsItem>>(items: impl IntoIterator<Item = T>)  // One step for each item: a title, a `(title, description)` pair or a `StepsItem`.
.vertical()  // One below the other, with room for longer descriptions. Of very long lists only the part around the current step is shown.
.clickable()  // Let the user go back to steps that are done. Not while the row is too narrow for all steps and only the current one is shown.
.id(id: Id)  // Use this id instead of one made from the place in the code, for example to keep the state when the widget moves.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, current: &mut usize) -> Response  // Draw the steps. `current` counts from 0; the number of steps means all are done.
+ 布局方法

── StepsItem  // One step of `Steps`. Plain strings and `(title, description)` pairs convert to it.
StepsItem::new(title: Text)  // A step with this title.
.description(d: Text)  // A second, quieter line.
.icon(i: Icon)  // Shown instead of the number until the step is done.
.failed(on: bool)  // Something went wrong in this step.
可由这些类型转换（From）: &str, &&str, String, &String, Arc<str>, &Arc<str>, &StepsItem, (Icon, &str), &(Icon, &str), (&str, &str), &(&str, &str)
实现: Clone PartialEq

ui.pagination(pages: usize, page: &mut usize) -> Response  // Choose one of `pages` pages; the first is 0.
ui.page_dots(count: usize, page: &mut usize) -> Response  // Dots that show which of `count` pages is current.
```

### 21.7 `Split`：可以拖动的分栏

值是第一栏的比例（0～1），加 `.pixels()` 后是像素。它默认就占满竖排里剩下的地方（自带 `.grow(1.0)`），前提是父容器的高度确定；否则写 `.height(300.0)`。两栏默认最小各 80 像素，用 `.min_sizes(..)` 改。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, share: &mut f32) {
    Split::horizontal().fill().min_sizes(160.0, 240.0).collapsible(true, false).show(
        ui,
        share,
        |ui| ui.label("文件"),
        |ui| ui.label("正文"),
    );
}
```

```text
── Split  // Two panes side by side or on top of each other, with a divider the user can drag. The value you pass is the share of the first pane, 0..=1, or its size in pixels with `pixels`. Double-clicking the divider goes back to the default. Panes marked as `collapsible` close when the divider is dragged well past their least size; the value is then 0, or everything for the second pane. The box needs a height, for example `.grow(1.0)` in a column or `.height(300.0)`.
Split::horizontal()  // Panes next to each other.
Split::vertical()  // Panes below each other.
.pixels()  // The value is the size of the first pane in pixels, which it keeps when the window is resized.
.min_sizes(first: f32, second: f32)  // Least sizes of the first and the second pane, 80 each unless set.
.collapsible(first: bool, second: bool)  // Which panes close when dragged past their least size.
.default_value(v: f32)  // The value a double click on the divider goes back to; otherwise it is the one of the first frame.
.divider(width: f32)  // Space between the panes, which is also the area that can be grabbed.
.no_line()  // Leave out the thin line, for panes that have edges of their own.
.label(text: Text)  // What screen readers call the divider.
.id(id: Id)
.show<A, B>(ui, value: &mut f32, first: impl FnOnce(&mut Ui) -> A, second: impl FnOnce(&mut Ui) -> B) -> Response  // The response is that of the divider; `changed` is set when the user moved it.
+ 布局方法
```

### 21.8 `ScrollArea`：滚动区域

- 竖向滚动要有确定的高度：写 `.height(300.0)`，或者让父容器的高度确定（见 3.2）。`ScrollArea::vertical()` 自带 `.grow(1.0)`，在竖排里会占满剩余空间，`ui.scroll(|ui| …)` 就是它的简写。`ScrollArea::horizontal()` 的高度由内容决定，不用写。
- 内边距写在 `.content(|s| s.padding(20.0))` 里，会跟着一起滚动；写在外面会把内容裁掉一圈。
- 几百行以上用 `VirtualList` 或 `Table`；`List`、`Tree` 放进 `ScrollArea` 也只构建看得见的行。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, log: &[String]) {
    let id = Id::new("log");
    ScrollArea::vertical().id(id).height(300.0).stick_to_end().content(|s| s.padding(16.0).gap(6.0)).show(ui, |ui| {
        for (i, line) in log.iter().enumerate() {
            ui.push_id(i, |ui| ui.code(line.as_str()));
        }
    });
    if ui.button("回到顶部").clicked() {
        ui.scroll_to(id, Vec2::ZERO);
    }
}
```

```text
── ScrollArea  // An area whose content can be larger than itself. Scrolls smoothly, with bars that float over the content and fade away. Page Up, Page Down, Home and End scroll the area around the keyboard focus or under the pointer, unless a widget uses them. An area with nothing inside that could have the focus, a long text for example, takes it itself. It takes the room that is left in a column. With a height in pixels it is exactly that high; use `min_height` for one that may grow. Everything in it is built and laid out in every frame, also what cannot be seen. For thousands of rows use `VirtualList`, which builds only those in view.
ScrollArea::vertical()
ScrollArea::horizontal()
ScrollArea::both()
.content(f: impl FnOnce(Style) -> Style)  // Arrange the content; padding belongs here so it scrolls along.
.radius(r: f32)  // Round the corners that cut off the content.
.id(id: Id)
.stick_to_end()  // Keep showing the end when content is added there, as in a chat or a log.
.hide_bars()
.sticky_top(height: f32)  // The content keeps something `height` tall at the top of the view, such as a table header: nothing fades out there, the bar starts below it, and what gets the focus is scrolled clear of it.
.label(text: Text)  // What screen readers call the area when it has the focus itself.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R
+ 布局方法
实现: Default

ui.scroll<R>(f: impl FnOnce(&mut Ui) -> R) -> R  // A vertical scroll area that fills the free space.
```

## 22. 集合

### 22.1 选中值：`ListSelection`

`List`、`Table`、`VirtualList` 的选中值保存的是**行的键**，类型决定用户能怎么选：

| 类型 | 效果 |
|---|---|
| `Option<K>` | 单选 |
| `HashSet<K>`、`BTreeSet<K>`、`Vec<K>` | 多选，支持 Ctrl、Shift、Ctrl+A |
| `()`，写 `&mut ()` | 不能选 |

`Tree` 只能单选，选中值总是 `&mut Option<K>`；要在树里多选，用 `Table::show_tree`。

```text
── ListSelection  // Where a list, virtual list or table keeps the keys of the selected rows. The type you pass decides what the user can do: `Option<K>` holds one row, `HashSet<K>`, `BTreeSet<K>` and `Vec<K>` hold many (with Ctrl, Shift and Ctrl+A), and `()` none at all.
trait ListSelection<K> {
    const MULTIPLE: bool;
    fn is_selected(&self, key: &K) -> bool;
    fn selected_count(&self) -> usize;
    fn select(&mut self, key: K, on: bool);
    fn select_none(&mut self);
}
```

### 22.2 `List`：列表

`show(ui, 选中值, 数据, 取键的函数, 画一行的函数)`。每一行本身就是横排，直接写内容，`ui.spacer()` 会把后面的推到最右。常规内容用 `ListRow`。返回值里的数字都是数据的下标。

```rust
use synex_ui::prelude::*;

#[derive(Clone)]
struct Mail { id: u32, from: String, subject: String }

fn build(ui: &mut Ui, mails: &mut Vec<Mail>, selected: &mut Option<u32>) {
    let mut remove = None;
    let out = List::new()
        .reorderable()
        .empty(icons::MAIL, "没有邮件", "新邮件会出现在这里")
        .show(ui, selected, mails, |m| m.id, |ui, m, _row| {
            ListRow::new(m.from.as_str()).detail(m.subject.as_str()).icon(icons::MAIL).chevron().show(ui);
        })
        .context_menu(ui, |menu, i| {
            if menu.item("删除").danger().clicked() {
                remove = Some(i);
            }
        });
    if let Some(i) = out.activated { println!("打开 {}", mails[i].subject); }   // 双击或回车
    if let Some(m) = out.moved { m.apply(mails); }                              // 用户拖动了一行
    if let Some(i) = remove { mails.remove(i); }
}
```

拖动排序后必须 `apply`，否则行会弹回去。

**不能选的行**：`.disabled_rows(下标)`，`List`、`VirtualList`、`Table` 都有。这些行变淡，点不了、打不开、拖不动、不能编辑，也没有右键菜单；方向键、Shift 连选和 Ctrl+A 会跳过它们，行里的组件也一起停用。

```rust
use synex_ui::prelude::*;
use std::collections::BTreeSet;

#[derive(Clone)]
struct File { id: u32, name: String, locked: bool }

fn build(ui: &mut Ui, files: &[File], chosen: &mut BTreeSet<u32>) {
    let locked = files.iter().enumerate().filter(|(_, f)| f.locked).map(|(i, _)| i);
    List::new().disabled_rows(locked).show(ui, chosen, files, |f| f.id, |ui, f, _| ListRow::new(f.name.as_str()).show(ui));
}
```

下标按你给的数据算：表格排序之后要按新的顺序重新算一次。已经选中的行后来被停用，会保持选中，直到用户选了别的。

```text
── List  // Rows of any content that can be selected, reordered, added and removed, all with motion. Every item needs a key that stays with it. The selection holds such keys, so it follows the items when they move. See `ListSelection` for one or many. Only rows that can be seen are built, so ten thousand items in a `ScrollArea` are fine. For even more use `VirtualList`.
List::new()
.label(text: Text)  // What the list shows, for screen readers.
.id(id: Id)
.row_gap(v: f32)  // Space between the rows.
.row_height(v: f32)  // Least height of a row; content can make it higher. 44 unless set, and more or less in a scaled theme.
.radius(r: f32)  // Corner radius of the highlight. Make it the radius of the surrounding box minus the distance to it.
.separators(inset: f32)  // Thin lines between the rows, starting `inset` pixels from the left.
.reorderable()  // Let the user drag rows, or move them with Alt and the arrow keys.
.passive()  // Rows that only show something: no highlight and no keyboard focus. Widgets inside them work as usual.
.disabled_rows(rows: impl IntoIterator<Item = usize>)  // These rows, by the index of the item, are shown faintly and cannot be chosen, opened or dragged. The keyboard passes over them. One that is selected already stays selected until the user selects something else.
.empty(icon: Icon, title: Text, hint: Text)  // Shown when there are no items.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show<T, K, S>(ui, selection: &mut S, items: &[T], key: impl Fn(&T) -> K, mut row: impl FnMut(&mut Ui, &T, ListRowInfo)) -> ListResponse where T: Clone + 'static, K: Hash + PartialEq + Clone + 'static, S: ListSelection<K>,  // `row` fills one row, from left to right: `ui.spacer()` pushes what follows to the end.
+ 布局方法
实现: Default

── ListRow  // The usual content of a row: icon, title, second line, and something at the end. Place your own widgets at either side with `leading` and `trailing`.
ListRow::new(title: Text)
.detail(s: Text)  // A quieter second line.
.icon(i: Icon)
.icon_tile(i: Icon, c: Color)  // A white icon on a small coloured tile.
.value(s: Text)  // Quiet text at the end.
.leading(f: impl FnOnce(&mut Ui) + 'a)  // Any widgets before the title.
.trailing(f: impl FnOnce(&mut Ui) + 'a)  // Any widgets at the end.
.tone(t: Tone)  // Colour of the title and of a plain icon, for example `Tone::Danger` for "Delete".
.chevron()  // A small arrow that says there is more behind it.
.grip()  // A handle that shows the row can be dragged.
.show(ui)  // Fill the row of a `List` or `VirtualList`. It works in any other row as well.

── ListRowInfo  // What a row should know about itself while it is built.
struct ListRowInfo {
    id: Id,  // Id of the row, for `Ui::rect_of` or as the anchor of a popover.
    index: usize,  // Index of the item. For a row that is just sliding out it is where it used to be.
    selected: bool,
    hovered: bool,
    dragged: bool,
}
实现: Copy Clone

── ListResponse  // What happened in a list. The numbers are indices of your items.
struct ListResponse {
    response: Response,  // `changed` is set when the user changed the selection.
    clicked: Option<usize>,
    activated: Option<usize>,  // Double-clicked, or Enter was pressed: open it.
    secondary_clicked: Option<usize>,  // Clicked with the right button, for a context menu.
    moved: Option<ListMove>,  // Apply it to your items with `ListMove::apply`.
}
.context_menu<R>(ui, f: impl FnOnce(&mut MenuUi, usize) -> R)  // A menu for a row, opened with a right click on it, or with the menu key or Shift+F10 for the row the keyboard is at. The closure gets the index of the item.
实现: Copy Clone

── ListMove  // A row that was dragged, or moved with Alt and the arrow keys, to another place.
struct ListMove {
    from: usize,
    to: usize,  // Index of the row once it has moved.
}
.apply<T>(items: &mut Vec<T>)  // Do to your items what the user did to the rows.
实现: Copy Clone PartialEq Eq
```

### 22.3 `VirtualList`：任意多行

自己会滚动，只构建看得见的行，十万行也一样快。行用下标识别。要么用 `.height(..)` 给高度，要么放在有确定高度的容器里，它会占满剩下的空间；`Table` 也是这样。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, log: &[String], line: &mut Option<usize>) {
    VirtualList::new(log.len()).row_height(28.0).height(300.0).show(ui, line, |ui, i| {
        Label::new(log[i].as_str()).ellipsis().show(ui);
    });
}
```

```text
── VirtualList  // A scrolling list for any number of rows. Only the visible ones are built, so 100 000 cost as much as 20. Rows are known by their index. Pass an `Option<usize>` or a set of them as the selection, or `&mut ()` if there is nothing to select. Give the list a height, or put it in a box that has one.
VirtualList::new(count: usize)
.label(text: Text)  // What the list shows, for screen readers.
.row_height(v: f32)  // All rows have this height. 36 unless set, and more or less in a scaled theme.
.measured(guess: f32)  // Rows are as high as their content. `guess` is used for those that were never seen, so it should be about the average.
.sections(s: &'a [VirtualSection])  // Headings that stick to the top.
.row_gap(v: f32)  // Space between the rows.
.radius(r: f32)  // Corner radius of the highlight.
.inset(v: f32)  // Space around all rows, inside of the scrolling area.
.separators(inset: f32)  // Thin lines between the rows, starting `inset` pixels from the left.
.passive()  // Rows that only show something: no highlight and no keyboard focus.
.disabled_rows(rows: impl IntoIterator<Item = usize>)  // These rows are shown faintly and cannot be chosen or opened, see `List::disabled_rows`.
.id(id: Id)  // Needed for `Ui::scroll_to_row`.
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show<S: ListSelection<usize>>(ui, selection: &mut S, row: impl FnMut(&mut Ui, usize)) -> VirtualListResponse
+ 布局方法

── VirtualListResponse  // What happened in a `VirtualList`.
struct VirtualListResponse {
    response: Response,  // `changed` is set when the user changed the selection.
    clicked: Option<usize>,
    activated: Option<usize>,  // Double-clicked, or Enter was pressed.
    secondary_clicked: Option<usize>,
    first: usize,  // First row in view, and the one after the last.
    last: usize,
}
.context_menu<R>(ui, f: impl FnOnce(&mut MenuUi, usize) -> R)  // A menu for a row, see `ListResponse::context_menu`.
实现: Copy Clone

── VirtualSection  // A group of rows in a `VirtualList` with a heading that stays at the top while any of its rows is in view.
struct VirtualSection {
    start: usize,  // Index of the first row that belongs to it.
    title: Arc<str>,
}
VirtualSection::new(start: usize, title: Text)
实现: Clone PartialEq

ui.virtual_list(count: usize, row_height: f32, row: impl FnMut(&mut Ui, usize)) -> VirtualListResponse  // A plain scrolling list of `count` rows, of which only the visible ones are built.
```

### 22.4 `Table`：表格

表格不会动你的数据：点击表头时它在 `sorted` 里报告新的顺序，由你排序，行会滑到新位置。画单元格的闭包最后一个参数是列号。单元格里的文字用 `ui.table_text(..)`，太长会自动省略。

```rust
use synex_ui::prelude::*;

struct File { id: u32, name: String, size: u64 }

fn build(ui: &mut Ui, files: &mut Vec<File>, sort: &mut Option<TableSort>, selected: &mut Option<u32>) {
    let out = Table::new()
        .column(TableColumn::new("名称").share(2.0).sortable())
        .column(TableColumn::new("大小").width(90.0).align_end().sortable())
        .sort(*sort)
        .height(320.0)
        .show(ui, selected, files, |f| f.id, |ui, f, column| match column {
            0 => ui.table_text(f.name.as_str()),
            _ => ui.table_text(format!("{} KB", f.size / 1024)),
        });
    if let Some(s) = out.sorted {
        *sort = Some(s);
        files.sort_by(|a, b| s.order(if s.column == 0 { a.name.cmp(&b.name) } else { a.size.cmp(&b.size) }));
    }
}
```

**修改单元格**：给列加 `.editable()`。用户双击单元格，或选中一行按 F2 开始；Enter 或点别处完成，Tab 到下一格，Esc 放弃。新内容在 `edited` 里，由你写回数据；不写回，表格就继续显示原来的。编辑框里的初始内容是 `ui.table_text` 显示的文字；显示的和要改的不一样时，再写一行 `ui.table_value`。双击可以修改的单元格只开始修改，不会出现在 `activated` 里（回车仍然会）。单元格里既没有 `ui.table_text` 也没有 `ui.table_value` 时不能修改。文字没有变化就不会有 `edited`。

**冻结、移动列**：`.freeze(n)` 让左边 n 列在横向滚动时不动（表格太窄时会少冻结几列，至少给滚动的部分留 90 像素）；`.reorderable()` 让用户拖动表头换位置（键盘是 Alt+左右）。列号始终是你添加时的号码，换了位置也不变。

```rust
use synex_ui::prelude::*;

struct Item { id: u32, name: String, price: f64 }

fn build(ui: &mut Ui, items: &mut [Item], order: &mut Vec<usize>, selected: &mut Option<u32>) {
    let out = Table::new()
        .column(TableColumn::new("名称").width(200.0).editable())
        .column(TableColumn::new("价格").width(120.0).align_end().editable())
        .column(TableColumn::new("编号").width(400.0))
        .freeze(1)
        .reorderable()
        .column_order(order)                                  // 上次保存的顺序，可以不写
        .height(320.0)
        .show(ui, selected, items, |i| i.id, |ui, i, column| match column {
            0 => ui.table_text(i.name.as_str()),
            1 => {
                ui.table_text(format!("¥{:.2}", i.price));
                ui.table_value(i.price.to_string());          // 编辑时不带 ¥
            }
            _ => ui.table_text(i.id.to_string()),
        });
    if let Some(e) = out.edited {
        match e.column {
            0 => items[e.row].name = e.text,
            _ => if let Ok(p) = e.text.trim().parse() { items[e.row].price = p },
        }
    }
    if let Some(new) = out.reordered {
        *order = new;                                         // 例如 [0, 2, 1]
    }
}
```

**树形表格**：`show_tree` 代替 `show`，多传三样东西：展开的行 `open`、最上层的项、怎样取得子项。返回的都是 key，不是下标。箭头在第 0 列。双击或 Enter 展开，左右方向键展开、收起、进出。

```rust
use std::collections::HashSet;
use synex_ui::prelude::*;

struct Part { id: u32, name: String, price: u32, parts: Vec<Part> }

fn build(ui: &mut Ui, parts: &[Part], open: &mut HashSet<u32>, selected: &mut Option<u32>) {
    let out = Table::new()
        .column(TableColumn::new("零件").share(2.0))
        .column(TableColumn::new("价格").width(90.0).align_end())
        .height(320.0)
        .show_tree(ui, selected, open, parts, |p| p.id, |p| &p.parts, |ui, p, column| match column {
            0 => ui.table_text(p.name.as_str()),
            _ => ui.table_text(p.price.to_string()),
        });
    if let Some(id) = out.activated { println!("打开 {id}"); }  // 没有子项的行
}
```

```text
── Table  // Rows and columns with headings that stay in view. The table never touches your data: when the user clicks a heading it reports the new order, you sort, and the rows glide to their new places. Every row needs a key that stays with it. Only visible cells are built, so 100 000 rows are fine. See `ListSelection` for selecting one row or many.
Table::new()
.column(c: TableColumn)
.columns(c: impl IntoIterator<Item = TableColumn>)
.sort(s: Option<TableSort>)  // The current order, for the arrow in the heading.
.row_height(v: f32)  // 40 unless set, and more or less in a scaled theme.
.disabled_rows(rows: impl IntoIterator<Item = usize>)  // These rows are shown faintly and cannot be chosen, opened or edited; the keyboard passes over them. The numbers are indices of your items as you give them, so after sorting they are other ones. In `show_tree` they count the rows that are unfolded, from the top, and the arrow of such a row still works.
.zebra()  // Shade every other row.
.lines()  // Thin lines between the rows.
.radius(r: f32)  // Corner radius of highlights.
.freeze(n: usize)  // The first `n` columns stay in view when the table scrolls sideways.
.reorderable()  // The user can move columns by dragging their headings, or with Alt+Left and Alt+Right. Your columns keep their numbers wherever they are.
.column_order(order: &[usize])  // Columns from left to right, by their numbers, such as an order the user left last time. The user can change it again; giving the same one in every frame does not undo that.
.label(s: Text)  // What the table shows, for screen readers.
.empty(icon: Icon, title: Text, hint: Text)  // Shown when there are no rows.
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show<T, K, S>(ui, selection: &mut S, items: &[T], key: impl Fn(&T) -> K, cell: impl FnMut(&mut Ui, &T, usize)) -> TableResponse where K: Hash + PartialEq + Clone + 'static, S: ListSelection<K>,
.show_tree<'t, T, K, S>(ui, selection: &mut S, open: &mut HashSet<K>, roots: &'t [T], key: impl Fn(&T) -> K, children: impl Fn(&'t T) -> &'t [T], mut cell: impl FnMut(&mut Ui, &T, usize)) -> TableTreeResponse<K> where K: Hash + Eq + Clone + 'static, S: ListSelection<K>,  // Rows that unfold: every item can have children, which are items of the same kind. The arrow is in column 0. `open` holds the keys of the rows that are unfolded. A double click or Enter unfolds a row with children. Right unfolds as well or goes to the first child, Left folds or goes to the row around.
+ 布局方法
实现: Default

── TableColumn  // One column of a `Table`. Without a width it takes one share of the free space.
TableColumn::new(title: Text)
.width(px: f32)  // A fixed number of pixels, until the user drags the edge.
.share(n: f32)  // Shares of the space the other columns leave.
.fit()  // As wide as the widest cell seen so far.
.min_width(px: f32)  // It never gets narrower; when that does not fit, the table scrolls sideways.
.align_end()  // Line up at the right, for numbers.
.centered()
.sortable()  // A click on the heading sorts by this column.
.editable()  // The user can change the cells: with a double click, or with F2 in the row the keyboard is at. Enter, Tab or a click elsewhere finishes and Escape gives up; Tab goes on to the next cell that can be edited. `TableResponse::edited` tells the new text. What is edited is the text the cell shows with `Ui::table_text`. When that is not what the user should type, give the cell a `Ui::table_value`.
.fixed()  // The user cannot change the width.
实现: Clone

── TableSort  // The column a table is sorted by.
struct TableSort {
    column: usize,
    descending: bool,
}
TableSort::ascending(column: usize)
.order(o: Ordering) -> Ordering  // Turn a comparison around if the order is descending. Use it in `sort_by`.
实现: Copy Clone Default PartialEq Eq

── TableResponse  // What happened in a table. The numbers are indices of your items.
struct TableResponse {
    response: Response,  // `changed` is set when the user changed the selection.
    sorted: Option<TableSort>,  // The user chose another order. Sort your items by it.
    clicked: Option<usize>,
    activated: Option<usize>,  // Double-clicked, or Enter was pressed.
    secondary_clicked: Option<usize>,  // Clicked with the right button.
    edited: Option<TableEdit>,  // The user changed the text of a cell, see `TableColumn::editable`.
    reordered: Option<Vec<usize>>,  // The user moved a column: all of them from left to right. The table remembers it by itself; keep it only to give it to `Table::column_order` the next time.
}
.context_menu<R>(ui, f: impl FnOnce(&mut MenuUi, usize) -> R)  // A menu for a row, opened with a right click on it, or with the menu key or Shift+F10 for the row the keyboard is at. The closure gets the index of the item.
实现: Clone

── TableEdit  // A cell the user changed. Put the text into your item, or leave it if it makes no sense: the table goes on to show what your items say.
struct TableEdit<K = usize> {
    row: K,  // Index of the item, or its key in a table with rows that unfold.
    column: usize,
    text: String,
}
实现: Clone PartialEq Eq

── TableTreeResponse  // What happened in a table whose rows unfold, see `Table::show_tree`.
struct TableTreeResponse<K> {
    response: Response,  // `changed` is set when the user changed the selection.
    sorted: Option<TableSort>,  // The user chose another order. Sort your items by it, on every level.
    clicked: Option<K>,
    activated: Option<K>,  // Double-clicked, or Enter was pressed, on a row without children.
    secondary_clicked: Option<K>,  // Clicked with the right button.
    toggled: Option<(K, bool)>,  // Folded (`false`) or unfolded (`true`) by the user. The set of open rows is up to date.
    edited: Option<TableEdit<K>>,  // The user changed the text of a cell.
    reordered: Option<Vec<usize>>,  // The user moved a column, see `TableResponse::reordered`.
}
.context_menu<R>(ui, f: impl FnOnce(&mut MenuUi, &K) -> R)  // A menu for a row, see `TableResponse::context_menu`. The closure gets the key of the row.
实现: Clone

ui.table_text(text: Text)  // One line of text in a table cell, shortened when the column is too narrow.
ui.table_value(value: Text)  // What the user edits in a table cell, when it is not the text the cell shows: the cell says `¥1,200.00` and its value is `1200`. See `TableColumn::editable`.
```

### 22.5 `Tree`：树

子项写在闭包里，只在父项展开时执行。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, selected: &mut Option<&'static str>) {
    let out = Tree::new().show(ui, selected, |t| {
        t.branch(TreeItem::new("src", "src").start_open(), |t| {
            t.leaf(TreeItem::new("main", "main.rs"));
            t.leaf(TreeItem::new("lib", "lib.rs").detail("4 KB"));
        });
    });
    if let Some(key) = out.activated { println!("打开 {key}"); }
}
```

`TreeItem::enabled(false)` 停用一项：不能选、不能打开；它的箭头仍然可以展开，里面的项照常能选。

```text
── Tree  // Nested rows that fold and unfold, with one of them selected. Children are described in closures that only run while their parent is open, so expensive ones, such as reading a folder, cost nothing before. Only visible rows are built; put a large tree into a `ScrollArea`. Keyboard: up, down, Home and End move, right unfolds or goes to the first child, left folds or goes to the parent, typing jumps to a name.
Tree::new()
.row_height(v: f32)  // 30 unless set, and more or less in a scaled theme.
.indent(v: f32)  // How much further right children start.
.no_guides()  // Leave out the lines that connect children.
.click_toggles()  // A single click anywhere on a row with children folds it, not only the arrow.
.radius(r: f32)  // Corner radius of the highlight.
.label(text: Text)  // What the tree shows, for screen readers.
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show<K: Clone + PartialEq + Hash>(ui, selected: &mut Option<K>, f: impl FnOnce(&mut TreeUi<K>)) -> TreeResponse<K>
+ 布局方法
实现: Default

── TreeItem  // One row of a `Tree`: a key that is unique among its siblings and in the selection, and a label.
TreeItem::new(key: K, label: &'a str)
.detail(s: &'a str)  // Quiet text at the end, for example a size.
.icon(i: Icon)  // Instead of the folder or the sheet of paper.
.icon_pair(closed: Icon, open: Icon)  // One icon while closed and one while open.
.tint(c: Color)  // Colour of the icon.
.start_open()  // Unfolded when it appears for the first time.
.enabled(on: bool)  // `false` fades the row, and it cannot be chosen or opened; the keyboard passes over it. Its arrow still works, and what is in it can be chosen.
.trailing(f: impl FnOnce(&mut Ui) + 'a)  // Any widgets at the end of the row. Only called while the row can be seen.

── TreeUi  // Adds rows to a `Tree`.
.leaf(item: TreeItem<K>)  // A row without children.
.branch(item: TreeItem<K>, children: impl FnOnce(&mut Self))  // A row with children. The closure adds them; it only runs while they can be seen.

── TreeResponse  // What happened in a tree.
struct TreeResponse<K> {
    response: Response,  // `changed` is set when the user changed the selection.
    activated: Option<K>,  // Double-clicked, or Enter was pressed on a row without children: open it.
    toggled: Option<(K, bool)>,  // Folded (`false`) or unfolded (`true`) by the user.
    secondary_clicked: Option<K>,  // Clicked with the right button.
}
.context_menu<R>(ui, f: impl FnOnce(&mut MenuUi, &K) -> R)  // A menu for a row, opened with a right click on it, or with the menu key or Shift+F10 for the selected one. The closure gets the key of the row.
实现: Clone
```

### 22.6 `Collapsible`、`Accordion`、`ui.collapse`：折叠

`ui.collapse(键, open, ..)` 只负责高度动画；`Collapsible` 带标题和箭头；`Accordion` 是一组。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, advanced: &mut bool, open: &mut AccordionOpen) {
    Collapsible::new("高级").icon(icons::SLIDERS).show(ui, advanced, |ui| ui.label("不常用的设置"));
    Accordion::new().exclusive().show(ui, open, |a| {
        a.section("通用", |ui| ui.label("…"));
        a.section(Collapsible::new("网络").icon(icons::WIFI).value("已连接"), |ui| ui.label("…"));
    });
}
```

`AccordionOpen` 可以用 `AccordionOpen::default().with("通用")` 指定一开始展开哪一节。

```text
── Collapsible  // A heading that unfolds what belongs to it. Also describes one section of an `Accordion`.
Collapsible::new(title: Text)
.subtitle(s: Text)  // A quieter second line.
.value(s: Text)  // A short summary at the end of the heading, for example the current setting.
.icon(i: Icon)
.icon_tile(i: Icon, c: Color)  // Put the icon on a small coloured tile.
.key(key: impl Hash)  // Tells apart sections with the same title, and keeps the state when a title changes.
.plain()  // Without a box around it, the arrow in front.
.show(ui, open: &mut bool, f: impl FnOnce(&mut Ui)) -> Response  // `changed` is set when the user opened or closed it.
+ 布局方法
可由这些类型转换（From）: S
实现: Clone

── Accordion  // Sections in one sheet of glass that unfold below their headings.
Accordion::new()
.exclusive()  // Opening one section closes the others.
.glass(g: Glass)  // The material; a card by default.
.radius(r: f32)
.id(id: Id)
.show(ui, open: &mut AccordionOpen, f: impl FnOnce(&mut AccordionUi)) -> Response  // `changed` is set when the user opened or closed a section.
+ 布局方法
实现: Default

── AccordionUi  // Adds sections to an `Accordion`.
.section(head: impl Into<Collapsible>, f: impl FnOnce(&mut Ui)) -> Response  // A heading and what it unfolds. Pass a title, or a `Collapsible` with an icon and more. The content is only built while it can be seen.

── AccordionOpen  // Which sections of an `Accordion` are open. Sections are known by their title, or by their key if they have one.
.with(key: impl Hash)  // Start with this section open.
.is_open(key: impl Hash) -> bool
.set(key: impl Hash, open: bool)
.close_all()
实现: Clone Default PartialEq Eq

ui.collapse<R>(key: impl Hash, open: bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R>  // Show something while `open`. Its height springs between nothing and whatever the content needs, and everything below moves along. Nothing is built while closed.
```

### 22.7 `Carousel`：轮播

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, page: &mut usize) {
    Carousel::new(4).card_height(180.0).auto_advance(5.0).show(ui, page, |ui, i| {
        Panel::card().grow(1.0).show(ui, |ui| ui.heading(format!("第 {} 张", i + 1)));
    });
}
```

```text
── Carousel  // Pages or cards in a row, one of them in the middle. They follow the pointer, keep their momentum and snap into place; the neighbours peek in from the sides, a little smaller.
Carousel::new(count: usize)
.card_height(v: f32)
.card_width(v: f32)  // Width of a card. Without it a card takes the whole width, except for what the neighbours show.
.card_gap(v: f32)  // Space between the cards.
.peek(v: f32)  // How much of the neighbours is visible.
.side_scale(v: f32)  // Size of the cards beside the middle one, 1 for the same.
.radius(r: f32)  // Corner radius of the cards, for the shade and the focus ring.
.hide_arrows()
.hide_dots()
.endless()  // The first card follows the last one. Needs at least three.
.cover_flow()  // Cards overlap like records on a shelf, the middle one in front. Meant for cards one cannot see through, such as pictures.
.auto_advance(secs: f32)  // Go on by itself every few seconds (at least 0.5), and from the last card back to the first. It waits while the pointer or the keyboard is on it, while something is held down, while the window is not the one in use, and when the user prefers less motion.
.label(s: Text)  // What it shows, for screen readers.
.id(id: Id)
.enabled(on: bool)  // `false` fades it and makes it ignore the user.
.show(ui, index: &mut usize, mut card: impl FnMut(&mut Ui, usize)) -> Response  // `changed` is set when the user went to another card, `clicked` when the one in the middle was clicked.
+ 布局方法
```

### 22.8 `ImageView`：图片

`ImageView::file(路径)` 在后台读取，读好后淡入。内存里的图片用 `Image`（见 [25.5](#255-图片)）；`Image` 只解码一次，保存在自己的数据里，不要每帧 `Image::open`。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, cover: &Image) {
    ImageView::file("照片.jpg").label("日落").aspect(1.6).radius(16.0).show(ui);
    ImageView::file("地图.png").zoomable().height(400.0).show(ui);
    ImageView::new(cover).size(64.0, 64.0).radius(12.0).show(ui);
}
```

```text
── ImageView  // A picture with rounded corners. Files are loaded in the background: light glides over the empty frame until the picture fades in. Showing another one fades between them.
ImageView::new(image: &Image)
ImageView::file(path: impl Into<PathBuf>)
.fit(f: Fit)  // How the picture fills its frame. `Fit::Tile` is for wallpapers and works like `Fit::Cover` here.
.radius(r: impl Into<Radii>)
.zoomable()  // Look closer: the wheel zooms where the pointer is, dragging moves, a double click goes in and out again. Plus, minus, 0 and the arrow keys do the same.
.max_zoom(times: f32)  // Like `zoomable`, with a limit other than 8 times.
.clickable()  // It can be clicked and reacts to the pointer. Without this, clicks go to whatever the picture is part of, such as a row of a list.
.label(s: Text)  // What can be seen on it, for screen readers.
.id(id: Id)
.show(ui) -> Response
+ 布局方法

ui.image(image: &Image) -> Response  // A picture as wide as there is room for, with rounded corners.
```

## 23. 进度和状态

### 23.1 `ProgressBar`、`ProgressRing`、`LiquidGauge`：进度

值都是 0～1。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, done: f32) {
    ProgressBar::new(done).label("正在上传").percent().show(ui);
    ProgressBar::indeterminate().show(ui);
    ProgressRing::new(done).size(88.0).check_when_done().show(ui);
    LiquidGauge::new(0.64).label("电量").size(140.0).show(ui);
}
```

```text
── ProgressBar  // A glass tube that fills with glowing liquid.
ProgressBar::new(value: f32)  // `value` runs from 0 to 1.
ProgressBar::indeterminate()  // A drop that runs back and forth. When the length becomes known, switch to `ProgressBar::new` with the same label or id; the drop turns into the bar.
.label(s: Text)  // Text above the bar.
.percent()  // Show the percentage above the end of the bar.
.value_text(s: Text)  // Show this text there instead, such as `3.2 of 8 MB`.
.color(c: Color)  // Colour to use instead of the one from the theme.
.thickness(px: f32)  // Height of the tube, 14 by default.
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
.show(ui) -> Response  // Draw the bar.
+ 布局方法

── ProgressRing  // Progress as an arc, with the percentage in the middle.
ProgressRing::new(value: f32)  // `value` runs from 0 to 1.
ProgressRing::indeterminate()  // An arc that runs in circles while nobody knows how long it takes.
.label(s: Text)  // Small text below the value, also read by screen readers.
.value_text(s: Text)  // Text in the middle instead of the percentage.
.hide_value()  // Leave the middle empty.
.check_when_done()  // Replace the value with a tick once it reaches 1.
.color(c: Color)  // Colour of the arc; it gets lighter towards its end.
.gradient(from: Color, to: Color)  // Colours at the start and at the end of the arc.
.size(px: f32)  // Diameter, 64 by default.
.thickness(px: f32)  // Width of the arc; by default it follows from the size.
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
.show(ui) -> Response  // Draw the ring.
+ 布局方法

── LiquidGauge  // A round glass vessel. The liquid in it shows the value, and it sloshes when the value changes or the pointer stirs it.
LiquidGauge::new(value: f32)  // `value` runs from 0 to 1.
.label(s: Text)  // Small text below the value.
.value_text(s: Text)  // Text in the middle instead of the percentage.
.color(c: Color)  // Colour of the liquid.
.size(px: f32)  // Diameter, 120 by default.
.flowing()  // Never let the waves rest. This keeps the window drawing as long as the gauge can be seen.
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show(ui) -> Response  // Draw the vessel.
+ 布局方法

ui.progress(value: f32) -> Response  // A progress bar; `value` runs from 0 to 1.
ui.progress_ring(value: f32) -> Response  // A small round progress indicator with the percentage.
```

### 23.2 `Spinner`、`Skeleton`、`LoadingOverlay`：等待

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, busy: bool, text: Option<&str>) {
    Spinner::new().look(SpinnerStyle::Dots).size(36.0).show(ui);
    match text {
        Some(t) => ui.label(t),
        None => ui.skeleton(3),
    }
    LoadingOverlay::new(busy).label("正在同步").show(ui, |ui| ui.button("立即同步"));
}
```

```text
── Spinner  // Shows that something is going on.
Spinner::new()  // A small arc in the accent colour.
.look(s: SpinnerStyle)  // Choose how it moves.
.size(px: f32)  // Width and height, 22 by default.
.color(c: Color)  // Colour to use instead of the one from the theme.
.label(s: Text)  // For screen readers.
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
.material(m: impl Into<crate::material::Material>)  // Make it, and what is in it, of another material than the rest. See `Styled::material`.
.show(ui) -> Response  // Draw the spinner.
+ 布局方法
实现: Default

── SpinnerStyle  // How a `Spinner` moves.
enum SpinnerStyle {
    Arc,  // An arc that chases its own tail.
    Dots,  // Drops of tinted glass that circle, merge and part.
    Bars,  // Bars that rise and fall in a wave.
}
实现: Copy Clone Default PartialEq Eq

── Skeleton  // Stands in for content that is still loading. One wave of light runs through all skeletons of the window at the same time.
Skeleton::text(lines: usize)  // Lines of body text; the last one is shorter.
Skeleton::circle(diameter: f32)  // A picture of a person or an icon.
Skeleton::block(height: f32)  // A box as wide as there is room, for pictures and buttons.
Skeleton::card()  // A picture with a title and two lines of text below it.
.radius(r: f32)  // Corner radius of a `Skeleton::block`.
.show(ui)  // Draw the placeholder.
+ 布局方法

── LoadingOverlay  // Covers a part of the interface with frosted glass and a spinner while it loads. What is below cannot be used until then, but stays recognisable.
LoadingOverlay::new(loading: bool)  // Cover the content while `loading` is true.
.label(s: Text)  // Text below the spinner.
.look(s: SpinnerStyle)  // Choose how the spinner moves.
.progress(v: f32)  // Show how far it is (0..1) instead of a spinner.
.radius(r: f32)  // Corner radius of the glass. Use the one of the content.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R  // Draw the content, and the glass above it while it loads.
+ 布局方法

ui.spinner() -> Response  // Shows that something is going on.
ui.skeleton(lines: usize)  // Placeholder for some lines of text.
```

### 23.3 `Stat`、`CountUp`、`KeyValue`、`EmptyState`

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, revenue: f64) {
    ui.card(|ui| Stat::new("收入", revenue).icon(icons::CHART_LINE).prefix("¥").delta(12.5).note("比上月").show(ui));
    CountUp::new(revenue).prefix("¥").decimals(2).show(ui);
    ui.key_value("版本", "1.4.2");
    KeyValue::new("校验值", "9f86d081884c7d65").mono().copyable().show(ui);
    let add = EmptyState::new(icons::IMAGE, "还没有照片").text("把图片拖到这里，或者选择文件。").action("选择照片").show(ui);
    if add.clicked() { /* … */ }
}
```

```text
── Stat  // A key figure: a label, a large number that counts up and how much it changed.
Stat::new(label: Text, value: f64)  // What is counted, and how much of it.
.icon(i: Icon)  // Shown before the label.
.prefix(s: Text)  // See `CountUp::prefix`.
.suffix(s: Text)  // See `CountUp::suffix`.
.decimals(n: usize)  // See `CountUp::decimals`.
.format(f: impl Fn(f64) -> String + 'static)  // See `CountUp::format`.
.delta(d: f64)  // Change since last time, shown with an arrow. In percent unless `Stat::delta_suffix` says otherwise.
.delta_suffix(s: Text)  // Put after the change instead of the percent sign.
.note(s: Text)  // Quiet words after the change, such as "vs. last month".
.lower_is_better()  // A falling number is good news.
.show(ui)  // Draws no background; put it into a card.
.show_with(ui, slot: impl FnOnce(&mut Ui))  // With something of your own below the number.
+ 布局方法

── CountUp  // A number that runs from its old value to the new one.
CountUp::new(value: f64)  // Runs to this number, and on to the next one when it changes.
.from(v: f64)  // Where to start when it is shown for the first time. 0 unless set; the value itself means no animation.
.decimals(n: usize)  // Digits after the point, at most 9.
.prefix(s: Text)  // Put before the number, for example a currency.
.suffix(s: Text)  // Put after the number, for example a unit.
.format(f: impl Fn(f64) -> String + 'static)  // Write the number yourself, for example as "1.2 k" or as a time.
.duration(secs: f32)  // Seconds the change takes. 0.9 unless set.
.font(f: TextStyle)  // The large title font unless set.
.tone(t: Tone)  // The colour of the text.
.text_align(a: TextAlign)  // Where the number stands when there is more room than it needs.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.show(ui)  // Screen readers and tests see the final number right away.
+ 布局方法

── KeyValue  // One fact: what it is on the left, its value on the right.
KeyValue::new(key: Text, value: Text)  // A name on the left and its value on the right.
.icon(i: Icon)  // Shown before the key.
.tone(t: Tone)  // Colour of the value.
.mono()  // Write the value with letters of equal width.
.copyable()  // A click copies the value.
.id(id: Id)  // Its identity. By default that comes from the order or label; set one when several look the same or come and go.
.show(ui) -> Response  // The response is `clicked` when a copyable value was copied.
+ 布局方法

── EmptyState  // What to show where a list has nothing in it: what this place is for and what to do. The response is `clicked` when the action was pressed.
EmptyState::new(icon: Icon, title: Text)  // What belongs here, and the news that there is none of it.
.text(t: Text)  // What the user can do about it.
.action(label: Text)  // The button that fills the place.
.action_icon(i: Icon)  // Shown on that button.
.show(ui) -> Response  // The response is `clicked` when the action was pressed.
+ 布局方法

ui.count_up(value: f64)  // A number that counts to its new value when it changes.
ui.key_value(key: Text, value: Text) -> Response  // One fact: `ui.key_value("Version", "1.4.2")`.
```

### 23.4 `Timeline`、`TimelineEvent`：时间线

沿着一条线列出发生过的事。用户要一步步完成的用 [`Steps`](#216-breadcrumbpaginationpagedotssteps)。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui) {
    Timeline::new().show(ui, |ui| {
        TimelineEvent::new("已下单").time("09:12").icon(icons::CART).show(ui);
        TimelineEvent::new("已发货").time("14:30").icon(icons::PACKAGE).tone(Tone::Accent)
            .content(|ui| _ = ui.button("查看物流"))
            .show(ui);
        TimelineEvent::new("已送达").text("明天中午前").pending(true).show(ui);   // 还没发生：空心点、虚线
    });
}
```

```text
── Timeline  // A list of events along a line, each a `TimelineEvent`.
Timeline::new()
.times_first()  // Put the times before the line, where they are lined up, instead of at the end.
.spacing(px: f32)  // Space between the events, 22 unless set.
.show<R>(ui, f: impl FnOnce(&mut Ui) -> R) -> R  // Show the events that `f` adds.
+ 布局方法
实现: Default

── TimelineEvent  // One event of a `Timeline`: a dot or an icon, a title, and what belongs to it.
TimelineEvent::new(title: Text)
.text(s: Text)  // A quieter text below the title.
.time(s: Text)  // When it happened, in your own words.
.icon(i: Icon)  // An icon on a disc in place of the dot.
.tone(t: Tone)  // Colour of the dot or the icon.
.pending(on: bool)  // It has not happened yet: an empty dot at the end of a dotted line.
.content(f: impl FnOnce(&mut Ui) + 'a)  // Any widgets below the texts.
.show(ui) -> Response
```

## 24. 图表

`LineChart`、`AreaChart`、`BarChart`、`RadarChart` 写法一样：`图表::new()` → `.labels(..)` 横轴名称 → `.series(ChartSeries::new(名字, 数值))` → `.show(ui)`。其余的把数据直接给出：`DonutChart::new().slice(名字, 数值)`、`Gauge::new(数值, 范围)`、`Heatmap::new(数值)`、`CandleChart::new(蜡烛)`、`Sparkline::new(数值)`。

- `ChartSeries::new`、`DonutChart::slice`、`Heatmap::new`、`Sparkline::new` 的数值可以是 `f64`、`f32`、`i32`、`u32` 以及更小的整数（`Into<f64>`）；`usize`、`u64`、`i64` 要先写 `as f64`。`Gauge::new`、`ChartCandle::new`、`ChartSeries::xy` 以及 `.min`、`.max`、`.rule`、`.zones` 只接受 `f64`。
- `f64::NAN` 表示缺数据：`LineChart`、`BarChart`、`Heatmap`、`Sparkline` 会留出空隙；`AreaChart` 和 `RadarChart` 把它当作 0，`DonutChart` 忽略它，所以这几种图要自己先补好数据。
- 图表自带提示、动画和方向键操作，有多个序列时还有图例；`Gauge` 和 `Sparkline` 只显示，没有提示、图例和键盘操作，`CandleChart` 没有图例。
- 不写高度时：折线、面积、柱状和蜡烛图 240，环形和饼图 200，雷达图 260，`Gauge` 210×150，`Sparkline` 96×28，`Heatmap` 由格子决定；这些默认值随 `Theme::scaled` 变大。自己定用 `.height(..)`，照原样使用。

```rust
use synex_ui::prelude::*;

fn lines(ui: &mut Ui, history: &[(f64, f64)]) {
    let out = LineChart::new()
        .name("一周访问量")
        .labels(["一", "二", "三", "四"])
        .series(ChartSeries::new("访问", [820.0, 932.0, 901.0, 1290.0]))
        .series(ChartSeries::new("订单", [120.0, 182.0, 191.0, 234.0]).dashed())
        .rule(1000.0, "目标")
        .height(240.0)
        .show(ui);
    if let Some(hit) = out.clicked { println!("第 {} 组，第 {} 个", hit.series, hit.index); }

    // 横轴是数字（时间）
    LineChart::new()
        .series(ChartSeries::xy("CPU", history.iter().copied()))
        .area()
        .format(|v| format!("{v:.0} %"))
        .format_x(|t| format!("{t:.0} s"))
        .show(ui);
}

fn bars(ui: &mut Ui) {
    let year = |name: &str, v: [i32; 4]| ChartSeries::new(name, v);
    BarChart::new().labels(["Q1", "Q2", "Q3", "Q4"]).series(year("2024", [42, 51, 63, 58])).series(year("2025", [55, 61, 70, 84])).stacked().show(ui);
    AreaChart::new().labels(["Q1", "Q2", "Q3", "Q4"]).series(year("A", [3, 4, 5, 6])).series(year("B", [2, 2, 3, 5])).total("合计").show(ui);
    RadarChart::new().labels(["速度", "续航", "舒适", "价格", "安全"]).series(ChartSeries::new("A", [80, 90, 70, 40, 95])).max(100.0).show(ui);
}

fn others(ui: &mut Ui, load: f64, commits: &[f64]) {
    DonutChart::new().slice("照片", 128.0).slice("应用", 86.0).slice("系统", 24.0).center("已用").format(|v| format!("{v:.0} GB")).show(ui);
    let t = ui.theme();
    Gauge::new(load, 0.0..=100.0).label("CPU").zones([(60.0, t.success), (85.0, t.warning), (100.0, t.danger)]).needle().show(ui);
    Heatmap::new(commits.iter().copied()).offset(3).cell_name(|i| format!("第 {i} 天")).scale("少", "多").show(ui);
    CandleChart::new([ChartCandle::new(10.0, 14.0, 9.0, 13.0), ChartCandle::new(13.0, 13.5, 11.0, 11.5)]).labels(["一", "二"]).show(ui);
    Sparkline::new([3.0, 4.0, 3.5, 6.0, 8.0]).area().show(ui);
}
```

共用的方法分三组。所有图表（`Sparkline` 除外）都有**图表共用方法**。其中 `.palette`、`.tooltip`、`.empty_text` 对 `Gauge` 不起作用，它的颜色用 `.color` 或 `.zones`；`.palette` 对 `CandleChart` 不起作用，它的颜色用 `.colors`：

```text
.name(name: Text)  // What the chart shows, for screen readers.
.format(f: impl Fn(f64) -> String + 'static)  // How to write values, on the axis and in the tooltip.
.palette(p: ChartPalette)  // Use your own colours.
.empty_text(s: Text)  // Shown in place of the data when there is none.
.tooltip(on: bool)  // Show a tooltip at the value under the pointer (on by default).
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
```

`LineChart`、`AreaChart`、`BarChart`、`RadarChart` 还有**序列方法**：

```text
.series(s: ChartSeries)  // Add a series.
.all_series(s: impl IntoIterator<Item = ChartSeries>)  // Add several series.
.labels<L: Into<Arc<str>>>(labels: impl IntoIterator<Item = L>)  // Names of the positions along the axis. State and motion follow them: when "Mon" moves one place to the left, its value slides along.
.legend(l: ChartLegend)  // Where the legend goes.
```

图例可以点：点一下隐藏或显示这个序列，双击只看这一个，再双击恢复全部。不用自己写开关。

`LineChart`、`AreaChart`、`BarChart`、`CandleChart` 还有**数值轴方法**：

```text
.format_axis(f: impl Fn(f64) -> String + 'static)  // How to write values on the axis, if different from `Self::format`.
.min(v: f64)  // Lowest value of the axis. Without it the axis follows the data.
.max(v: f64)  // Highest value of the axis.
.ticks(n: usize)  // About how many steps the value axis has.
.grid(on: bool)  // Show the grid lines (on by default).
.axes(on: bool)  // Labels along both axes.
.rule(value: f64, label: Text)  // A dashed line at a value, for a target, a limit or an average. Its name stands at the end. Where there are more names than fit, the first ones are shown.
```

数据、返回值和颜色：

```text
── ChartSeries  // One line, area or set of bars: a name and its values. `NaN` stands for a missing value: it leaves a gap in a line or bar chart, and counts as 0 in an `AreaChart` or a `RadarChart`.
ChartSeries::new<V: Into<f64>>(name: Text, values: impl IntoIterator<Item = V>)  // Values at equal distances, one per label of the chart.
ChartSeries::xy(name: Text, points: impl IntoIterator<Item = (f64, f64)>)  // Points anywhere along a numeric axis. They are sorted by x; points without a finite x are dropped. For `LineChart`.
.color(c: Color)  // Use this colour instead of the next one of the palette.
.dashed()  // Draw a dashed line, for forecasts and comparisons.
.name() -> &str  // What the legend and the tooltip call it.
.values() -> &[f64]  // The numbers; `NaN` where there is a gap.
实现: Clone

── ChartResponse  // What happened to a chart.
struct ChartResponse {
    response: Response,  // Pointer and keyboard state of the chart as a whole.
    hovered: Option<ChartHit>,  // The value under the pointer or selected with the arrow keys.
    clicked: Option<ChartHit>,  // The value that was clicked, or confirmed with Enter.
}
实现: Copy Clone

── ChartHit  // One value of a chart.
struct ChartHit {
    series: usize,  // Position in the list of series.
    index: usize,  // Position in the values of that series.
}
实现: Copy Clone PartialEq Eq

── ChartLegend  // Where a chart puts its legend.
enum ChartLegend {
    Auto,  // Above the chart if there is more than one series; beside a donut, or below it where that leaves more room for the ring.
    Hidden,  // No legend.
    Top,  // In a row above the chart.
    Bottom,  // In a row below the chart.
    Right,  // In a column to the right.
}
实现: Copy Clone Default PartialEq Eq

── ChartPalette  // Eight colours for data series that belong together. The first one is the accent colour, made lighter or darker where it needs to be to stand out from the glass. The others follow in an order in which neighbours can be told apart by colour-blind people too; there is one such order for every accent. Dark and light themes have their own shades.
struct ChartPalette([Color; 8]);
ChartPalette::new(colors: [Color; 8])  // Use your own colours, in the order in which series get them.
ChartPalette::from_theme(t: &Theme)  // The palette that goes with a theme.
ChartPalette::with_accent(accent: Color, dark: f32)  // `dark` is 1 for dark glass and 0 for light glass.
.color(i: usize) -> Color  // Colour of the series at `i`. After eight they repeat in a different shade.
实现: Copy Clone PartialEq
```

各种图表：

```text
── LineChart  // One or more lines over time or over categories. The value axis starts at zero only when the data comes near it; use `min(0.0)` to force it.
LineChart::new()  // An empty chart; add at least one series.
.straight()  // Straight lines from point to point instead of smooth ones.
.area()  // Fill the space below the lines with a gradient.
.points()  // Mark every point, not only the ones that are pointed at.
.format_x(f: impl Fn(f64) -> String + 'static)  // How to write positions of `ChartSeries::xy`, on the axis and in the tooltip.
.show(ui) -> ChartResponse  // Draw the chart. The response tells which value is pointed at.
+ 图表共用方法
+ 序列方法
+ 数值轴方法
+ 布局方法
实现: Default

── AreaChart  // Areas on top of each other, showing how parts add up. All series share the labels.
AreaChart::new()  // An empty chart; add at least one series.
.straight()  // Connect the values with straight lines instead of smooth curves.
.total(name: Text)  // Add the sum to the tooltip, under this name.
.show(ui) -> ChartResponse  // Draw the chart. The response tells which value is pointed at.
+ 图表共用方法
+ 序列方法
+ 数值轴方法
+ 布局方法
实现: Default

── BarChart  // Bars for comparing categories: side by side, stacked, upright or lying down.
BarChart::new()  // An empty chart; add at least one series.
.stacked()  // Put the series on top of each other instead of side by side.
.horizontal()  // Bars that run to the right, with room for long labels.
.values()  // Write each value at the end of its bar, or the sum if they are stacked. Leaves out those that do not fit.
.thickness(px: f32)  // Greatest thickness of a bar, 28 by default.
.radius(r: f32)  // Radius of the outer end, 6 by default.
.total(name: Text)  // Add the sum to the tooltip, under this name.
.show(ui) -> ChartResponse  // Draw the chart. The response tells which bar is pointed at.
+ 图表共用方法
+ 序列方法
+ 数值轴方法
+ 布局方法
实现: Default

── DonutChart  // Shares of a whole, as a ring with text in the middle or as a pie. The slice under the pointer swells, and the middle shows its value. Values must not be negative; those that are count as nothing.
DonutChart::new()  // A ring without slices.
DonutChart::pie()  // A full circle without a hole.
.slice(name: Text, value: impl Into<f64>)  // Add a slice.
.colored_slice(name: Text, value: impl Into<f64>, color: Color)  // Add a slice with its own colour.
.slices<N: Into<Arc<str>>, V: Into<f64>>(items: impl IntoIterator<Item = (N, V)>)  // Add several slices.
.center(caption: Text)  // Caption in the middle, below the sum of all values.
.hole(share: f32)  // Size of the hole as a share of the radius: 0 is a pie, 0.68 the default.
.fold(n: usize, name: Text)  // Show at most `n` slices and sum up the smallest ones under this name. More than about eight colours cannot be told apart. Without this, it happens at 24 slices.
.percent(on: bool)  // Show percentages in the legend and in the tooltip (on by default).
.legend(l: ChartLegend)  // Where the legend goes.
.show(ui) -> ChartResponse  // Draw the chart. The series in the response is the position of the slice.
+ 图表共用方法
+ 布局方法
实现: Default

── RadarChart  // Compares several properties of a few things, one axis per label.
RadarChart::new()  // An empty chart; add labels and at least one series.
.max(v: f64)  // Value at the outer ring. Without it the rings follow the data. Values below zero are drawn in the centre.
.show(ui) -> ChartResponse  // Draw the chart. The response tells which value is pointed at.
+ 图表共用方法
+ 序列方法
+ 布局方法
实现: Default

── CandleChart  // Opening, highest, lowest and closing price per period.
CandleChart::new(candles: impl IntoIterator<Item = ChartCandle>)  // A chart of these candles, from old to new.
.labels<L: Into<Arc<str>>>(labels: impl IntoIterator<Item = L>)  // One label per candle.
.colors(up: Color, down: Color)  // Colours of rising and falling candles, green and red by default.
.names(names: [&str; 4])  // Words for open, high, low and close in the tooltip.
.show(ui) -> ChartResponse  // Draw the chart. The index in the response is the one of the candle.
+ 图表共用方法
+ 数值轴方法
+ 布局方法

── ChartCandle  // Prices of one period.
struct ChartCandle {
    open: f64,  // First price.
    high: f64,  // Highest price.
    low: f64,  // Lowest price.
    close: f64,  // Last price.
}
ChartCandle::new(open: f64, high: f64, low: f64, close: f64)  // Prices in the usual order.
实现: Copy Clone PartialEq

── Heatmap  // Small cells whose strength shows a value. They are filled column by column, so with seven rows every column is a week. The cells shrink a little in a narrow place; if that is not enough, the oldest columns are left out.
Heatmap::new<V: Into<f64>>(values: impl IntoIterator<Item = V>)  // `NaN` marks a cell without data.
.rows(n: usize)  // Cells in one column, 7 by default.
.offset(cells: usize)  // Empty cells before the first value, such as the days before the first of the year.
.cell_size(px: f32)  // Side of a cell, 14 by default.
.levels(n: usize)  // Number of shades, 5 by default; 0 for a smooth scale.
.max(v: f64)  // Value of the strongest shade. Without it the largest value counts.
.color(c: Color)  // Colour of the strongest shade.
.row_labels<L: Into<Arc<str>>>(l: impl IntoIterator<Item = L>)  // Labels to the left of the rows; leave some empty to save space.
.column_labels<L: Into<Arc<str>>>(l: impl IntoIterator<Item = (usize, L)>)  // Labels above some of the columns, such as the months.
.cell_name(f: impl Fn(usize) -> String + 'static)  // Title of the tooltip for the value at an index.
.scale(less: Text, more: Text)  // Explain the shades below the cells, with these words at both ends.
.show(ui) -> ChartResponse  // Draw the cells. The index in the response is the position in the values.
+ 图表共用方法
+ 布局方法

── Gauge  // One value on a half circle, like a speedometer.
Gauge::new(value: f64, range: RangeInclusive<f64>)  // Values outside of the range stop at its ends.
.label(s: Text)  // Text below the value.
.zones(zones: impl IntoIterator<Item = (f64, Color)>)  // Colours for parts of the range. Each zone ends at its value.
.needle()  // Point at the value with a needle instead of filling the arc.
.color(c: Color)  // Colour of the arc or the needle where there are no zones.
.steps(n: usize)  // How many steps the ticks mark, 10 by default; 0 for none.
.show(ui) -> Response  // Draw the gauge.
+ 图表共用方法
+ 布局方法

── Sparkline  // A small line that shows a trend beside a number.
Sparkline::new<V: Into<f64>>(values: impl IntoIterator<Item = V>)  // `NaN` leaves a gap.
.name(s: Text)  // What it shows, for screen readers.
.color(c: Color)  // Colour to use instead of the one from the theme.
.area()  // Fill the space below the line with a gradient.
.bars()  // Small bars instead of a line; the last one is the strongest.
.dot(on: bool)  // Mark the latest value (on by default).
.id(id: Id)  // A fixed id, for widgets that change their place or share their name.
.show(ui) -> Response  // Draw the line.
+ 布局方法

ui.sparkline<V: Into<f64>>(values: impl IntoIterator<Item = V>) -> Response  // A small trend line.

chart_number(v: f64) -> String  // A number the way people write it: `1,234.5`. At most two decimals from 1 up and three significant digits below.
chart_number_compact(v: f64) -> String  // A short number for axes: `12K`, `3.4M`. Below ten thousand it is written in full.
```

---

# 第三部分：底层

## 25. 自己画、自己写组件

### 25.1 只画图：`ui.canvas`

闭包在布局之后执行，拿不到 `ui`：需要的颜色和动画值先算好，再 `move` 进去。`r` 是它得到的矩形，坐标是窗口坐标，所以一切都要从 `r.x`、`r.y` 算起。画布不会说明自己是什么；能点的画布要自己加一句 `ui.describe(resp.id, Semantics::new(Role::Button, "名字"))`，读屏软件和 `Harness` 才找得到它。

```rust
use synex_ui::prelude::*;

fn build(ui: &mut Ui, levels: &[f32]) {
    let color = ui.theme().accent;
    let levels = levels.to_vec();
    let resp = ui.canvas(Len::FULL, 120.0, Sense::CLICK, move |p, r| {
        let w = r.w / levels.len().max(1) as f32;
        for (i, v) in levels.iter().enumerate() {
            let h = r.h * v.clamp(0.0, 1.0);
            p.rect(rect(r.x + i as f32 * w, r.bottom() - h, w - 2.0, h), 3.0, color);
        }
    });
    if resp.clicked() && let Some(at) = resp.pointer {
        println!("{}", (at.x - resp.rect.x) / resp.rect.w);
    }
}
```

```text
ui.canvas(w: impl Into<Len>, h: impl Into<Len>, sense: Sense, draw: impl FnOnce(&mut Painter, Rect) + 'static) -> Response  // An empty box you draw into yourself.

── Painter  // Draws shapes, text, pictures and glass. Coordinates are logical pixels in the window, the same space as the rectangle a widget is given.
.scale_factor() -> f32  // Physical pixels per logical pixel. One physical pixel is `1.0 / scale_factor()`.
.opacity() -> f32  // Opacity from enclosing transforms.
.raised<R>(f: impl FnOnce(&mut Self) -> R) -> R  // Draw on the next layer up, so glass drawn inside bends what is around it.
.with_opacity<R>(opacity: f32, f: impl FnOnce(&mut Self) -> R) -> R
.with_scale<R>(origin: Vec2, scale: f32, f: impl FnOnce(&mut Self) -> R) -> R
.with_transform<R>(t: Transform, f: impl FnOnce(&mut Self) -> R) -> R
.with_clip<R>(r: Rect, radii: impl Into<Radii>, f: impl FnOnce(&mut Self) -> R) -> R
.is_visible(r: Rect) -> bool  // Whether a rectangle can be seen at all; skip expensive drawing if not.
.rect(r: Rect, radii: impl Into<Radii>, fill: impl Into<Fill>)
.stroke(r: Rect, radii: impl Into<Radii>, width: f32, fill: impl Into<Fill>)  // An outline drawn inside the rectangle.
.circle(center: Vec2, radius: f32, fill: impl Into<Fill>)
.shadow(r: Rect, radii: impl Into<Radii>, s: Shadow)
.inset_shadow(r: Rect, radii: impl Into<Radii>, s: Shadow)  // A shadow falling into the shape from its edges.
.spotlight(r: Rect, radii: impl Into<Radii>, center: Vec2, radius: f32, color: Color)  // A soft round light at `center`, clipped to the rectangle.
.spotlight_stroke(r: Rect, radii: impl Into<Radii>, width: f32, center: Vec2, radius: f32, color: Color)  // An outline that is only lit near `center`.
.arc(center: Vec2, radius: f32, width: f32, start: f32, sweep: f32, fill: impl Into<Fill>)  // Part of a ring with round ends. Angles in radians, clockwise, 0 at the right. The fill runs along the arc.
.line(a: Vec2, b: Vec2, width: f32, color: impl Into<Color>)
.polyline(points: &[Vec2], width: f32, color: Color)  // A connected, anti-aliased line through the points.
.polyline_colored(points: &[Vec2], width: f32, color: impl Fn(usize) -> Color)  // Like `Painter::polyline`, with a colour per point.
.mesh(vertices: &[(Vec2, Color)], indices: &[u32])  // Triangles with a colour per corner. Edges are not smoothed.
.layout_text(spec: &TextSpec, max_width: Option<f32>) -> Rc<TextLayout>  // Lay out text without drawing it.
.text(layout: &TextLayout, pos: Vec2, color: Color)  // Draw laid-out text with its top-left corner at `pos`.
.text_centered(spec: &TextSpec, r: Rect, color: Color)  // Draw a single line of text centred in a rectangle, shortened if needed.
.icon(icon: Icon, r: Rect, color: Color)  // Draw an icon in the largest centred square.
.icon_rotated(icon: Icon, r: Rect, color: Color, angle: f32)  // `angle` in radians, clockwise around the centre.
.image(img: &Image, r: Rect, radii: impl Into<Radii>, fit: Fit)
.image_tinted(img: &Image, r: Rect, radii: impl Into<Radii>, fit: Fit, tint: Color)  // Draw a picture multiplied by a colour.
.glass(r: Rect, radii: impl Into<Radii>, glass: &Glass, state: GlassState)  // A single glass surface.
.glass_group(blobs: &[Blob], merge: f32, glass: &Glass, state: GlassState)  // Several drops sharing one material. Drops closer than about `merge` pixels flow into each other like liquid. At most 16 in one call; more are left out.
.glass_flat(r: Rect, radii: impl Into<Radii>, glass: &Glass, amount: f32)  // A cheap stand-in for glass: tint, rim light and shadow without refraction.

── Shadow  // A soft shadow.
struct Shadow {
    color: Color,
    blur: f32,
    offset: Vec2,
    spread: f32,
}
Shadow::new(color: Color, blur: f32, offset_y: f32)
实现: Copy Clone PartialEq

── Blob  // One drop of glass inside a group. Drops that come close flow together.
struct Blob {
    rect: Rect,
    radii: Radii,
    tint: Option<Color>,  // Replaces the material's tint for this drop; colours mix where drops meet.
}
Blob::new(rect: Rect, radii: impl Into<Radii>)
.tint(c: Color)
实现: Copy Clone PartialEq

── GlassState  // State of a glass surface that changes from frame to frame.
struct GlassState {
    amount: f32,  // 0 is invisible, 1 is fully formed. In between the glass condenses out of the backdrop instead of fading like a picture.
    touch: Option<(Vec2, f32)>,  // Light that follows the pointer: position and strength.
}
实现: Copy Clone Default PartialEq

── Transform  // Moves, scales and fades everything drawn while it is active.
struct Transform {
    scale: f32,
    translate: Vec2,
    opacity: f32,
}
Transform::IDENTITY: Transform = Transform { scale: 1.0, translate: Vec2::ZERO, opacity: 1.0 }
Transform::about(origin: Vec2, scale: f32, offset: Vec2, opacity: f32)  // Scale around `origin`, then move by `offset`.
.then_inner(inner: &Transform) -> Transform  // Apply `inner` first, then `self`.
.point(p: Vec2) -> Vec2
.rect(r: Rect) -> Rect
.inverse_point(p: Vec2) -> Vec2
实现: Copy Clone PartialEq
```

同一层里总是先画玻璃，再画形状和文字。要让形状盖住同层的玻璃，用 `p.raised(..)` 或 `Node::raised()`。

### 25.2 完整的组件：`interact` → `describe` → `add`

顺序固定：算 id，`ui.interact(id, sense)` 得到响应，修改值，`ui.describe(..)` 说明自己是什么（朗读和测试都靠它），最后 `ui.add(node, 子项)` 或 `ui.leaf(node)`。

```rust
use synex_ui::prelude::*;

pub fn pill(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let id = ui.make_id(("pill", label));
    let mut resp = ui.interact(id, Sense::CLICK);              // 自带 Tab、空格和回车
    if resp.clicked() {
        *on = !*on;
        resp.changed = true;
    }
    ui.describe(id, Semantics::new(Role::Switch, label).toggled(*on));

    let t = ui.theme();
    let m = PressMotion::new(ui, &resp);                       // 统一的悬停和按压手感
    let v = ui.animate_bool(id.with("on"), *on, Spring::SNAPPY).clamp(0.0, 1.0);
    let glass = m.light(t.glass_control).tint(t.accent.with_alpha(0.8 * v));
    let style = Style::row().padding((14.0, 0.0)).height(32.0);
    ui.add(Node::new(id, style).glass(glass, Radii::PILL, m.glass_state(&resp)).scale(m.scale), |ui| ui.label(label));
    resp
}
```

`Node` 的 `.priority`、`.modal`、`.dismissable` 只对浮层有效，必须写在 `.overlay(..)` **后面**，写在前面会被忽略。

更多规则和可以拖动的例子见 [docs/custom-widgets.md](docs/custom-widgets.md)。

```text
ui.interact(id: Id, sense: Sense) -> Response  // Declare what a widget reacts to and find out what happened to it. Call this before adding the node with the same id.
ui.describe(id: Id, mut s: Semantics)  // Describe a widget to assistive technology and tests.
ui.add<R>(node: Node, children: impl FnOnce(&mut Ui) -> R) -> R  // Add a node and build its children.
ui.leaf(node: Node)  // Add a node without children.
ui.text_node(id: Id, style: Style, spec: TextSpec, color: Color)  // A node that shows text.
ui.extend_node<R>(id: Id, children: impl FnOnce(&mut Ui) -> R) -> R  // Add children to a node that was already added in this frame: a badge on a finished button, or a footer that content further down fills in. Without such a node they are added here.
ui.click(id: Id)  // Click a widget from code, as assistive technology does. The widget reports the click in the next frame.
ui.layout_text(spec: &TextSpec, max_width: Option<f32>) -> Rc<TextLayout>  // Lay out text now, for example to size a widget by it.
ui.text_system() -> &mut TextSystem

── Sense  // What a node reacts to. Combine with `|`.
Sense::NONE: Sense = Sense(0)
Sense::HOVER: Sense = Sense(1)  // Knows when the pointer is over it, and shields what lies below.
Sense::CLICK: Sense = Sense(1 | 2 | 8)  // Clicks, and the keyboard focus that goes with them.
Sense::TAP: Sense = Sense(1 | 2)  // Clicks without keyboard focus.
Sense::DRAG: Sense = Sense(1 | 4)
Sense::DRAG_SIDEWAYS: Sense = Sense(1 | 4 | 32)  // Drags to the left and right only. A finger that goes up or down scrolls the page instead.
Sense::DRAG_HELD: Sense = Sense(1 | 4 | 64)  // Drags, but a finger has to rest on it for a moment first. A quick one scrolls the page instead. For rows that can be reordered.
Sense::FOCUS: Sense = Sense(1 | 8)
Sense::SCROLL: Sense = Sense(1 | 16)  // Receives the mouse wheel.
.has(o: Sense) -> bool
支持的运算: BitOr
实现: Copy Clone Default PartialEq Eq

── Node  // One box of the interface: a layout style plus how to draw it. Widgets are made of these; see `docs/custom-widgets.md`.
Node::new(id: Id, style: Style)
.measure_text(spec: TextSpec)  // Size the node by this text. Drawing it is up to you; `Ui::text_node` does both.
.content_size(size: Vec2)  // Natural size of the content.
.measure(f: impl Fn(&mut TextSystem, Option<f32>) -> Vec2 + 'static)  // Compute the content size from the width that is available, if it is limited. Nobody knows what `f` looks at, so every box of the window is computed again in each frame with such a node. `measure_by` saves that.
.measure_by<T: PartialEq + 'static>(by: T, f: fn(&T, &mut TextSystem, Option<f32>) -> Vec2)  // Like `measure`, with everything the size depends on in `by`. As long as it is equal to that of the frame before, the size stays the same and `f` is not called.
.glass(g: Glass, radii: impl Into<Radii>, state: GlassState)  // Make the node a glass surface. It and its children move one layer up, so the glass bends everything below, other glass included.
.paint(f: impl FnOnce(&mut Painter, Rect) + 'static)  // Draw below the children.
.paint_over(f: impl FnOnce(&mut Painter, Rect) + 'static)  // Draw above the children.
.clip(radii: impl Into<Radii>)  // Cut children off at the edge.
.clip_fade(fade: impl Into<Edges>)  // Let clipped children fade out near the edges instead of ending abruptly.
.clip_bleed(x: f32, y: f32)  // Let the shadows of clipped children reach beyond the edge.
.scroll(offset: Vec2)  // Move the children by `-offset`.
.scale(s: f32)  // Scale when drawing, without affecting layout.
.origin(x: f32, y: f32)  // Fixed point for `scale`, in fractions of the node.
.offset(d: Vec2)  // Move when drawing, without affecting layout.
.opacity(o: f32)
.inert(on: bool)  // Ignore the pointer and the keyboard, children included. For things that are on their way out.
.raised()  // Draw on the next layer up, above glass of the current layer.
.glide(spring: Spring)  // Glide to the new place when layout moves the node.
.overlay(placement: Placement)  // Take the node out of its parent and float it above everything else. `priority`, `modal` and `dismissable` only count after this.
.priority(p: i32)  // Draw above overlays of lower priority. Tooltips use 100, toasts 50.
.modal()  // Keep keyboard focus inside this overlay.
.dismissable()  // Take part in `Ui::dismissed`.

── Semantics
struct Semantics {
    role: Role,
    label: String,
    value: Option<String>,
    toggled: Option<bool>,  // On or off, selected or not.
    expanded: Option<bool>,
    enabled: bool,
    active: Option<Id>,  // The item inside that the arrow keys are at, for widgets that keep the keyboard focus to themselves. It has to be described as well.
}
Semantics::new(role: Role, label: impl Into<String>)
.value(v: impl Into<String>)
.toggled(v: bool)
.expanded(v: bool)
.active(item: Option<Id>)
实现: Clone PartialEq

── Role  // What a widget is, for assistive technology and tests.
enum Role { Label, Heading, Button, Link, Checkbox, Radio, Switch, Slider, TextField, ComboBox, ListItem, MenuItem, Tab, Dialog, Tooltip, Alert, Progress, Image, Group, Table, TreeItem, List, Menu }
实现: Copy Clone PartialEq Eq

── PressMotion  // The shared feel of everything that can be pressed.
struct PressMotion {
    hover: f32,  // 0..1, pointer over it.
    press: f32,  // 0..1, held down.
    scale: f32,  // Scale to draw at.
}
PressMotion::new(ui, resp: &Response)
.light(mut g: Glass) -> Glass  // Glass brightens on hover.
.glass_state(resp: &Response) -> GlassState  // Light and a dent under the pointer.
实现: Copy Clone

focus_ring(p: &mut Painter, r: Rect, radii: impl Into<Radii>, color: Color)  // A ring around a widget that has keyboard focus.
```

### 25.3 文字排版

`TextLayout` 和 `TextSystem` 在 `synex_ui::text` 里。载入自己的字体：在 `setup` 里执行 `ui.text_system().load_font(字节)`，再 `ui.text_system().set_ui_family("字体名")` 设成默认字体。

```text
── TextStyle
struct TextStyle {
    size: f32,
    weight: u16,  // 100 (thin) to 900 (black).
    italic: bool,
    family: FontFamily,
    line_height: f32,  // Line height as a multiple of `size`.
    letter_spacing: f32,  // Extra space between letters, in em.
}
TextStyle::new(size: f32, weight: u16)
.mono()
.italic()
.size(s: f32)
.weight(w: u16)
.line_height(l: f32)
.letter_spacing(l: f32)
实现: Clone Default PartialEq

── FontFamily
enum FontFamily {
    Ui,  // The system interface font.
    Mono,  // Fixed width, for code and numbers in columns.
    Named(Arc<str>),
}
实现: Clone Default PartialEq Eq Hash

── TextAlign
enum TextAlign { Start, Center, End }
实现: Copy Clone Default PartialEq Eq Hash

── TextSpec  // Everything that decides how a piece of text is laid out.
struct TextSpec {
    text: Arc<str>,
    style: TextStyle,
    align: TextAlign,
    wrap: bool,  // Break lines at the available width.
    max_lines: Option<usize>,  // Cut off after this many lines and end with an ellipsis.
    spans: Vec<Span>,
}
TextSpec::new(text: Text, style: TextStyle)
.wrap()
.align(a: TextAlign)
.ellipsis()  // Stay on one line and end with `…` when there is not enough room.
实现: Clone PartialEq

── TextLayout  （synex_ui::text::TextLayout）  // Laid-out text. Byte indices refer to the original string.
struct TextLayout {
    size: Vec2,
    truncated: bool,
}
.line_count() -> usize
.line_height() -> f32
.caret(index: usize) -> Rect  // Caret rectangle (zero width) for a byte index.
.hit(p: Vec2) -> usize  // The byte index closest to a position.
.move_line(index: usize, dir: i32, x: f32) -> usize  // Index one line up (`-1`) or down (`1`) at horizontal position `x`. Moving past the first or last line goes to the start or end of the text.
.line_range(index: usize) -> Range<usize>  // Byte range of the visual line containing `index`.
.selection(range: Range<usize>) -> Vec<Rect>  // Highlight rectangles for a byte range.
实现: Clone

── TextSystem  （synex_ui::text::TextSystem）  // Fonts, layout cache and glyph atlases.
TextSystem::new()  // Loads the system fonts, which takes a moment. Create one and share it.
.load_font(data: Vec<u8>)  // Add a font file (TTF, OTF, TTC). Use it with `FontFamily::Named`.
.set_ui_family(name: &str) -> bool  // Replace the default interface font. Returns `false` if it is not installed.
.layout(spec: &TextSpec, max_width: Option<f32>) -> Rc<TextLayout>  // Lay out text. `max_width` only matters for wrapping, alignment and ellipsis.
实现: Default
```

### 25.4 几何

```text
── Vec2
struct Vec2 {
    x: f32,
    y: f32,
}
Vec2::ZERO: Vec2 = vec2(0.0, 0.0)
Vec2::ONE: Vec2 = vec2(1.0, 1.0)
Vec2::splat(v: f32)
.length() -> f32
.distance(other: Vec2) -> f32
.normalized() -> Vec2
.dot(o: Vec2) -> f32
.lerp(o: Vec2, t: f32) -> Vec2
.min(o: Vec2) -> Vec2
.max(o: Vec2) -> Vec2
Vec2::from_angle(radians: f32) -> Vec2  // Unit vector at `radians`, clockwise from the positive x axis (y points down).
.angle() -> f32
可由这些类型转换（From）: (f32, f32)
支持的运算: Add, Sub, Mul, Div, Neg, AddAssign, SubAssign
实现: Copy Clone Default PartialEq

── Rect  // An axis-aligned rectangle: top-left corner plus size.
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
Rect::ZERO: Rect = rect(0.0, 0.0, 0.0, 0.0)
Rect::EVERYTHING: Rect = rect(-1.0e6, -1.0e6, 2.0e6, 2.0e6)  // Practically infinite; used as the "no clip" value.
Rect::from_min_max(min: Vec2, max: Vec2) -> Rect
Rect::from_min_size(min: Vec2, size: Vec2) -> Rect
Rect::from_center_size(center: Vec2, size: Vec2) -> Rect
.right() -> f32
.bottom() -> f32
.min() -> Vec2
.max() -> Vec2
.size() -> Vec2
.center() -> Vec2
.is_empty() -> bool
.contains(p: Vec2) -> bool
.intersects(o: &Rect) -> bool
.intersect(o: &Rect) -> Rect  // The overlap of both rectangles, or an empty one (never negative in size).
.union(o: &Rect) -> Rect
.expand(d: f32) -> Rect  // Grow (or shrink, when negative) by `d` on every side.
.expand2(dx: f32, dy: f32) -> Rect
.inset(e: Edges) -> Rect
.translate(d: Vec2) -> Rect
.scale_about(origin: Vec2, s: f32) -> Rect
.lerp(o: &Rect, t: f32) -> Rect
.at(u: f32, v: f32) -> Vec2  // Position inside the rectangle, (0,0) top-left to (1,1) bottom-right.
.centered_square(size: f32) -> Rect  // A centred square whose side is `size`.
.clamp_point(p: Vec2) -> Vec2  // Closest point inside the rectangle.
实现: Copy Clone Default PartialEq

── Radii  // Corner radii: top-left, top-right, bottom-right, bottom-left.
struct Radii([f32; 4]);
Radii::ZERO: Radii = Radii([0.0; 4])
Radii::PILL: Radii = Radii([1.0e4; 4])  // Fully round ends: always clamped to half the shorter side.
Radii::all(r: f32)
Radii::new(tl: f32, tr: f32, br: f32, bl: f32)
Radii::top(r: f32)
Radii::bottom(r: f32)
Radii::left(r: f32)
Radii::right(r: f32)
.scale(s: f32)
.inset(d: f32)  // Radii for a shape inset by `d`, so nested corners stay concentric.
.clamp_to(size: Vec2)
.max() -> f32
可由这些类型转换（From）: f32
实现: Copy Clone Default PartialEq

── Edges  // Per-side distances for padding, margin and insets.
struct Edges {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}
Edges::ZERO: Edges = Edges::all(0.0)
Edges::all(v: f32)
Edges::xy(x: f32, y: f32)  // Horizontal, then vertical.
Edges::new(left: f32, top: f32, right: f32, bottom: f32)
可由这些类型转换（From）: f32, (f32, f32), (f32, f32, f32, f32)
实现: Copy Clone Default PartialEq

vec2(x: f32, y: f32) -> Vec2
rect(x: f32, y: f32, w: f32, h: f32) -> Rect
lerp(a: f32, b: f32, t: f32) -> f32
remap(v: f32, from: std::ops::RangeInclusive<f32>, to: std::ops::RangeInclusive<f32>) -> f32  // Map `v` from one range to another without clamping.
```

`lerp` 和 `remap` 在 `synex_ui::geom` 里。

### 25.5 图片

`ImageError` 在 `synex_ui::image_data` 里。`Image::open` 和 `Image::decode` 会把长边超过 4096 像素的图片缩小到 4096，这时 `.width()`、`.height()` 和 `.pixels()` 是缩小以后的；要保留原来的大小，用 `Image::from_rgba`，但每一边不要超过 16384 像素（显卡的上限更小时以显卡为准）：超出的部分会被裁掉，剩下的被拉伸，也不会报错。照片按它自带的方向信息转正。

```text
── Image  // A decoded picture. Cloning is cheap: the pixels are shared.
Image::open(path: impl AsRef<Path>) -> Result<Image, ImageError>  // PNG, JPEG, WebP, BMP or GIF (first frame). A side of more than 4096 pixels is scaled down to that.
Image::decode(bytes: &[u8]) -> Result<Image, ImageError>
Image::from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Image>  // Straight-alpha RGBA rows, top to bottom. `None` if the size does not match.
.width() -> u32
.height() -> u32
.size() -> Vec2
.pixels() -> &[u8]
Image::from_icon(icon: crate::icons::Icon, px: u32, c: crate::color::Color) -> Image  // A built-in icon as a picture of `px` x `px` pixels, for places that take only pictures.
Image::tile(icon: crate::icons::Icon, px: u32, c: crate::color::Color) -> Image  // The same in white on a tile with round corners, as an icon for the window or the `Tray`.
实现: Clone PartialEq

── Fit  // How a picture fills a box.
enum Fit {
    Cover,  // Fill the box and crop what sticks out.
    Contain,  // Show everything, leaving empty bars.
    Stretch,  // Ignore the aspect ratio.
    Tile,  // Repeat at original size (wallpapers only).
}
实现: Copy Clone Default PartialEq Eq

── ImageError  （synex_ui::image_data::ImageError）  // Why a picture could not be loaded.
enum ImageError { Io(std::io::Error), Decode(String) }
实现: Display Error
```

### 25.6 图标

```text
── Icon  // A single-colour icon.
Icon::stroke(d: &'static str)  // Outlined: every sub-path of this SVG path data, on a 24 x 24 grid, is drawn as a line with round ends. It is 1.7 units wide and grows with the icon, but is never thinner than 1.25 pixels.
Icon::fill(d: &'static str)  // Solid.
Icon::mixed(stroke: &'static str, fill: &'static str)  // Outlined parts plus solid parts.
实现: Copy Clone PartialEq Eq Hash
```

全部内置图标（`icons::ALL` 是名字和图标的清单）：

```text
CHECK MINUS PLUS CLOSE CHEVRON_DOWN CHEVRON_UP CHEVRON_LEFT CHEVRON_RIGHT SEARCH SETTINGS HOME IMAGE ARROW_UP ARROW_DOWN ARROW_LEFT ARROW_RIGHT CHEVRONS_UP_DOWN CARET_DOWN CARET_RIGHT MENU MORE MORE_VERTICAL GRIP GEAR SLIDERS FILTER SORT USER USERS MAIL CHAT BELL PHONE CALENDAR CLOCK HEART HEART_FILLED STAR STAR_FILLED BOOKMARK TAG FLAG LOCK UNLOCK KEY SHIELD EYE EYE_OFF TRASH EDIT COPY CUT PASTE SAVE UNDO REDO REFRESH DOWNLOAD UPLOAD SHARE LINK EXTERNAL FILE FILE_TEXT FOLDER FOLDER_OPEN ARCHIVE CLOUD SUN MOON RAIN SNOW WIND DROP PLAY PAUSE STOP NEXT PREVIOUS RECORD VOLUME VOLUME_OFF MIC MUSIC SHUFFLE REPEAT HEADPHONES CAMERA VIDEO INFO WARNING ERROR SUCCESS HELP MAP_PIN GLOBE COMPASS LAYERS GRID LIST SIDEBAR COLUMNS MAXIMIZE MINIMIZE CHART_BAR CHART_LINE CHART_PIE ACTIVITY TREND_UP TREND_DOWN CPU DATABASE TERMINAL CODE WIFI BLUETOOTH BATTERY POWER MONITOR ZAP SPARKLES PALETTE PIPETTE CROP LAYOUT WINDOW KEYBOARD MOUSE CART CARD GIFT PACKAGE ROCKET BOLD ITALIC UNDERLINE ALIGN_LEFT ALIGN_CENTER ALIGN_RIGHT THUMBS_UP SEND PAPERCLIP PIN PIN_FILLED SMILE
```

## 26. 常见错误

| 现象 | 原因和做法 |
|---|---|
| 什么都没出现 | 链式写法最后少了 `.show(ui)` |
| 值改了又变回去 | 变量写在帧函数里面，每帧都重置；放到结构体里 |
| 每帧 `ui.set_scheme(..)`、`ui.set_background(..)` 之后用户的选择被盖掉 | 只在 `setup` 或用户操作的那一刻设置 |
| 删除一行后，动画、焦点跑到别的行 | 循环里用 `ui.push_id(数据自己的编号, ..)`，不用下标 |
| 弹窗直接消失，没有动画 | 不要写 `if open { Dialog…show }`，每帧都调用 `show` |
| 弹窗里关不掉：借用错误 | 用局部变量 `close` 记下来，`show` 之后再 `*open = false` |
| 后台线程的结果不出现 | 完成后调用 `waker.wake()` |
| 窗口静止时仍在占用显卡 | 有东西每帧请求重画：动态壁纸（**不写 `.background(..)` 时默认就是会动的 `Scene::Mesh`**，想让窗口静止就换成图片、纯色或 `Background::default().speed(0.0)`）、`.drift(true)`、`LiquidGauge::flowing()`、自己写的 `request_repaint`。用 `Harness` 的 `animating` 检查界面；它用的是静止的壁纸，查不出 `App::background` 里的动态壁纸 |
| 不能滚动，或内容溢出 | 某一层父容器没有确定的高度，见 3.2 |
| `ui.spacer()` 不起作用 | 这一行只有内容那么宽，给它 `.width(Len::FULL)`；`List` 的行里直接写，不要再套 `row()` |
| 文字把按钮挤出去 | 文字用 `Label::new(..).ellipsis().grow(1.0)` |
| `the trait From<&String> is not implemented` | 需要 `Text` 的地方不能传 `&String`，写 `s.as_str()` |
| 托盘图标不出现，或一闪就没了 | `Tray::new(..).show(ui, ..)` 要每帧调用，不能写在 `if clicked` 里 |
| 隐藏窗口后程序“消失”了 | 只在 `tray.available` 为真时隐藏 |
| 系统通知弹个不停 | `Notification` 只在事情发生的那一帧调用一次 |
| 表格改完单元格又变回去 | 把 `out.edited` 里的文字写回你的数据 |
| 文字不能选中 | 默认如此；放进 `ui.selectable(..)`，或用 `Label::selectable()` |
| 帧函数卡顿 | 每帧在读文件、解码图片或联网；移到别的线程，或只做一次并保存结果 |
| 弹簧值当透明度时闪烁 | 弹簧会冲过头，先 `.clamp(0.0, 1.0)` |
| 调试版很慢 | `Cargo.toml` 里加 `[profile.dev.package."*"] opt-level = 2` |
| `Pagination`、`Alert`、`Steps` 差一 | 下标都从 0 开始 |

### 省显卡的写法

库自己会做的：静止时不画；画面只有一部分在动时，只重画那一部分；窗口只有指针在移动时，高刷新率屏幕上隔一帧画一次。要让它发挥作用：

- 一直在动的小东西（频谱、进度）尽量放在玻璃上面，不要放在大块玻璃**下面**：下面的内容一变，上面整块玻璃都要重算。
- 动态壁纸会让整个窗口一直重画。想省电就用图片，或 `.speed(0.0)` 停住场景；视频和动图可以用 `.max_fps(..)` 少画几张；`.pause_unfocused(true)` 在用户使用别的程序时停下来。
- 一直在动的内容用 `ui.request_repaint_endless()`，不用 `ui.request_repaint()`；停下来就不要再请求。
- 不要堆叠玻璃，重复的小元素用 `theme.fill`。
- 笔记本上可以用 `App::low_power()` 改用集成显卡；配置低的机器用 `ui.set_quality(Quality::Balanced)`，但短边不到 64 像素、又在别的玻璃上面或在浮层里的玻璃不再折射：面板里的小控件、`Segmented` 里的水滴，还有悬浮的 `BottomBar`、`FloatingButton`、`Capsule`、`Tooltip` 和只有一行的 `Toast`。更大的面板和弹窗，以及直接写在页面里、下面就是壁纸的按钮和输入框不变。

## 27. 想做什么，用什么

| 想做 | 用 | 节 |
|---|---|---|
| 主要操作、普通操作、图标按钮 | `ui.primary_button` `ui.button` `ui.icon_button` | 14.1 |
| 开关一个设置 | `ui.switch` | 15.1 |
| 勾选同意、多选几项 | `ui.checkbox` | 15.2 |
| 2～5 个里选一个 | `Segmented` | 15.4 |
| 3～7 个里选一个，要写说明 | `RadioGroup` | 15.3 |
| 很多个里选一个 | `Select`，加 `.searchable()` | 18.1 |
| 选几个 | `MultiSelect` | 18.1 |
| 大概的数值 | `ui.slider` | 16.1 |
| 准确的数值 | `NumberField`、`Stepper` | 17.3、16.2 |
| 搜索框 | `TextField::new().search()` | 17.1 |
| 聊天输入框 | `TextArea::new().submit_on_enter()` | 17.2 |
| 选日期、时间、颜色、文件 | `DatePicker` `TimePicker` `ColorWell` `FileDialog` | 18、8.2 |
| 几条命令的菜单 | `MenuButton`、`.context_menu(..)` | 19 |
| 填一张小表单 | `Dialog` | 20.1 |
| 确认危险操作 | `Alert…danger()` | 20.2 |
| 告诉用户“已保存” | `ui.toast` | 20.6 |
| 页面里的持续提醒 | `Banner` | 20.7 |
| 窗口关了也要提醒 | `Notification` | 8.5 |
| 关闭后留在后台 | `Tray` 加 `ui.hide_window()` | 8.4 |
| 打开网页 | `ui.open_url`，文字中间的用 `Label::link` | 8.3、13.1 |
| 让用户复制一段文字 | `ui.selectable` | 13.8 |
| 帮助、更新日志、AI 的回答 | `ui.markdown` | 13.9 |
| 解释一个按钮 | `.tooltip(ui, ..)` | 20.5 |
| 停在头像、链接上时预览，里面还能操作 | `HoverCard` | 20.13 |
| 第一次打开时介绍界面 | `Tour` | 20.14 |
| 名称和控件对齐的设置、表单 | `Form`、`FormRow` | 17.7 |
| 让用户自己设定快捷键 | `ShortcutField` | 17.8 |
| 把东西从一处拖到另一处 | `ui.drag_source`、`ui.drop_target` | 7.2 |
| 长按、鼠标中键 | `ui.long_pressed`、`ui.middle_clicked` | 7.1 |
| 物流、历史记录、更新记录 | `Timeline` | 23.4 |
| 程序主导航 | `Sidebar`、`BottomBar`、`Tabs` | 21 |
| 几十行、可拖动排序 | `List` | 22.2 |
| 成千上万行 | `VirtualList`、`Table` | 22.3、22.4 |
| 像电子表格那样直接改内容 | `Table` 加 `TableColumn::editable()` | 22.4 |
| 列很多，名称列要一直看得见 | `Table::freeze(1)` | 22.4 |
| 文件夹结构 | `Tree`；还有别的列时用 `Table::show_tree` | 22.5、22.4 |
| 收起不常用的设置 | `Collapsible`、`Accordion` | 22.6 |
| 等待 | `Skeleton`、`Spinner`、`LoadingOverlay` | 23.2 |
| 关键数字 | `Stat` | 23.3 |
| 趋势、比较、占比 | `LineChart`、`BarChart`、`DonutChart` | 24 |
| 自己画 | `ui.canvas` | 25.1 |
| 启动时播放一段动画 | `App::intro` | 1.2 |
| GIF、视频、自己画的动态背景 | `Background::file` `Background::frames_from` `Background::shader` | 4.5 |
| 毛玻璃、黑白玻璃、纯色、渐变，整个程序或一个组件 | `ui.set_material`、`.material(..)` | 4.2 |
| 窗口里可以拖动、收起的小窗口 | `FloatingPanel` | 20.9 |
| 悬浮按钮，贴边、展开几个操作 | `FloatingButton` | 20.10 |
| “正在听”“已复制”这样的小胶囊 | `Capsule`、`Waveform`、`ui.show_capsule` | 20.11 |
| 让它们浮在其他程序上面 | `.on_desktop(true)`，任意内容用 `DesktopLayer` | 8.6 |
| 窗口总在最前 | `App::always_on_top`、`ui.set_always_on_top` | 8.3 |
| 隐藏后少占内存和显存 | 自动；用 `BackgroundRelease` 调整 | 8.7 |
| 隐藏时也要定时做事 | `ui.request_repaint_after` | 5 |

完整的程序可以参考：`examples/hello.rs`（最小）、`examples/guard`（设置菜单、托盘和通知）、`examples/intro`（启动动画的全部效果）、`examples/music`（播放器，自绘频谱）、`examples/floating`（九种材质、悬浮面板和按钮、按住说话）、`examples/wallpaper`（视频、GIF、自绘和着色器背景）、`examples/gallery/pages`（每个组件）。
