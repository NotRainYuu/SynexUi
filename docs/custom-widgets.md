# 自己写组件

玻璃、弹簧、焦点、键盘和朗读，自带组件用的这些接口都是公开的。这份指南说明怎样写出行为和质感都一致的组件。

## 每一帧发生什么

1. 你的闭包从头到尾执行一遍，每个组件往树上加一个 `Node`。
2. 布局（flex / grid），然后绘制。
3. 只要有东西在动，就立刻画下一帧；全部静止后停止绘制，不占 CPU 和显卡。

组件拿到的 `Response` 来自**上一帧**的位置，所以必须先 `interact` 再 `add`。

## 最小的完整组件

```rust
use synex_ui::prelude::*;

pub struct Pill { label: String, style: Style }

impl Styled for Pill {                       // 免费得到 width / padding / grow 等修饰方法
    fn style_mut(&mut self) -> &mut Style { &mut self.style }
}

impl Pill {
    pub fn new(label: impl Into<String>) -> Self {
        Pill { label: label.into(), style: Style::row().padding((14.0, 0.0)).height(32.0) }
    }
    pub fn show(self, ui: &mut Ui, on: &mut bool) -> Response {
        let id = ui.make_id(("pill", &self.label));      // 1. 稳定的 id
        let mut resp = ui.interact(id, Sense::CLICK);     // 2. 发生了什么
        if resp.clicked() { *on = !*on; resp.changed = true; }
        ui.describe(id, Semantics::new(Role::Switch, &*self.label).toggled(*on));

        let t = ui.theme();
        let m = PressMotion::new(ui, &resp);              // 3. 统一的悬停、按压手感
        let v = ui.animate_bool(id.with("on"), *on, Spring::SNAPPY);
        let glass = m.light(t.glass_control).tint(t.accent.with_alpha(0.8 * v.clamp(0.0, 1.0)));

        ui.add(                                           // 4. 画出来
            Node::new(id, self.style).glass(glass, Radii::PILL, m.glass_state(&resp)).scale(m.scale),
            |ui| Label::new(self.label).show(ui),
        );
        resp
    }
}
```

## 可以拖动的组件

滑块、进度条、画板一类的组件多了三件事：指针的位置、方向键、说出当前值。

```rust
use synex_ui::prelude::*;

/// 播放进度，0 到 1。点哪里到哪里，也可以按住拖动。
pub fn seek_bar(ui: &mut Ui, label: &str, value: &mut f32) -> Response {
    let id = ui.make_id(("seek", label));
    // DRAG 本身不带键盘焦点，要加上 FOCUS。手指上下滑动仍然滚动页面，所以用 DRAG_SIDEWAYS。
    let mut resp = ui.interact(id, Sense::DRAG_SIDEWAYS | Sense::FOCUS);

    let mut to = *value;
    if resp.pressed && let Some(p) = resp.pointer {
        // pointer 和 rect 是同一个坐标系，rect 是上一帧画出来的位置。
        to = (p.x - resp.rect.x) / resp.rect.w.max(1.0);
    }
    if resp.focused {
        for (key, by) in [(Key::Left, -0.05), (Key::Right, 0.05)] {
            if ui.consume_key(Modifiers::NONE, key) {
                to += by;
            }
        }
    }
    let to = to.clamp(0.0, 1.0);
    if to != *value {
        *value = to;
        resp.changed = true;
    }
    ui.describe(id, Semantics::new(Role::Slider, label).value(format!("{:.0}%", to * 100.0)));

    let t = ui.theme();
    let (track, fill, focus) = (t.fill, t.accent, t.focus);
    // 拖动时紧跟指针，松手和按方向键时用弹簧滑过去。
    let at = ui.animate(id.with("at"), to, if resp.pressed { Spring::TIGHT } else { Spring::SMOOTH });
    let thick = 5.0 + 3.0 * ui.animate_bool(id.with("held"), resp.pressed || resp.hovered, Spring::SNAPPY);
    let ring = resp.focus_visible;
    // 能点到的高度比看见的大得多。
    ui.leaf(Node::new(id, Style::row().height(28.0).width(Len::FULL)).paint(move |p, r| {
        let bar = rect(r.x, r.center().y - thick * 0.5, r.w, thick);
        p.rect(bar, Radii::PILL, track);
        p.rect(Rect { w: r.w * at.clamp(0.0, 1.0), ..bar }, Radii::PILL, fill);
        if ring {
            focus_ring(p, bar, thick * 0.5, focus);
        }
    }));
    resp
}
```

`Response` 里常用的还有：`press_started`（这一帧按下）、`dragged` 和 `drag_delta`（拖了多远）、`drag_stopped`（松手，适合这时才保存）、`double_clicked`、`secondary_clicked`。能朝各个方向拖的东西用 `Sense::DRAG`。

手指按在能滚动的页面里时，要等确定它不是在滚动页面（已经抬起、停住了一会儿，或者在 `DRAG_SIDEWAYS` 的组件上横着移动），才会报告按下。所以上面的代码不用自己分辨，滑过页面的手指不会改动进度。

## 规则

**身份**
- `ui.make_id(key)` 在同一作用域里自动去重。循环里用 `ui.push_id(条目自己的键, ..)`，状态才会跟着条目走，不会跟着下标走。
- 一个组件的内部状态、动画都挂在 `id.with("名字")` 上。

**动画**
- 一切变化都用弹簧：`animate`、`animate_bool`、`animate_color`；出现和消失用 `presence`；点一下抖一下用 `impulse`；位置跟着布局滑动用 `Node::glide`。
- 弹簧会冲过头：当作透明度、颜色比例用之前先 `clamp(0.0, 1.0)`，当作位移、缩放则保留过冲。
- 用户要求减少动态效果时，以上接口自动直接到位。自己用 `ui.time()` 画的循环动画要检查 `ui.reduced_motion()`，并在画的时候调用 `ui.request_repaint_endless()`：它在高刷新率屏幕上每秒画 50 到 100 帧，看起来一样流畅，耗电少得多。会自己停下来的动作才用 `ui.request_repaint()`，它跟满屏幕的刷新率。不动的时候不要请求重绘。

**玻璃和层次**
- `Node::glass(材质, 圆角, GlassState)` 会把节点抬高一层，它折射下面的一切，包括下面的玻璃。
- 材质取自主题：`glass_panel`（壁纸上的大面板）、`glass_card`（面板上的卡片）、`glass_control`（按钮一类的小控件）、`glass_overlay`（弹窗、菜单）。
- 层次要分明：一处界面最多三层玻璃（面板、卡片、控件）。列表里重复几十次的小元素用 `t.fill`、`t.fill_hover`、`t.well` 这样的半透明色块，不用玻璃。
- `GlassState::amount` 从 0 到 1 让玻璃从壁纸里凝结出来；`touch` 是指针处的亮点和凹陷。
- 会移动、融合的水滴（开关滑块、分段选择的高亮、dock）用 `Painter::glass_group`，靠近时像液体一样连在一起。
- 画在玻璃**上面**、又要盖住同层玻璃的东西，用 `Node::raised()` 或 `Painter::raised`。同一层里，玻璃总是先画。

**颜色和文字**
- 颜色只取自 `ui.theme()`，不写死。主题随壁纸明暗自动切换，每个组件在深色和浅色下都要好看、文字都要看得清。带颜色的文字用 `t.ink(t.danger)` 这样的写法，它会把颜色调到在玻璃上看得清。
- 直接画在壁纸上、下面没有玻璃的文字，放进 `ui.on_wallpaper(区域, ..)`，里面的主题按那块壁纸的明暗选择。标题栏里也是这样，所以切换深浅的按钮要问 `ui.is_dark()`，不要问 `ui.theme().is_dark()`。
- 字体样式同样取自主题（`caption`、`body`、`body_strong`、`title3` 等）。

**交互**
- 能点的东西都要能用键盘：`Sense::CLICK` 自带 Tab、空格和回车；方向键用 `ui.consume_key(..)`，并且只在 `resp.focused` 时处理。`resp.focus_visible` 时画 `focus_ring`。
- 无边框窗口里，浮层要让开标题栏：顶部至少留出 `ui.title_bar_height()`。
- 会改变调用者数据的组件接收 `&mut 值`，返回 `Response`，并在用户改动的那一帧把 `resp.changed` 设为 `true`。
- 每个组件都调用 `ui.describe(..)`，说明自己是什么、叫什么、当前值。辅助技术和测试都靠它。
- 焦点留在整体上、方向键只移动高亮的组件（列表、菜单），用 `Semantics::active(Some(行的 id))` 说明停在哪一行，读屏软件才会念出来。
- 禁用状态由 `ui.disabled(..)` 统一处理，组件里不需要特别画。
- 组件自己要用 Esc（清空、取消拖动）时，在用得上它的每一帧调用 `ui.keep_escape(id)`，外面的弹窗就不会抢先关闭；按键照常用 `consume_key` 取。

**浮层**
- 用 `Floating`（或 `Popover`）：定位、翻转、入场退场、Esc 和点击外部关闭都已处理好。
- `ui.dismissed(id, Some(锚点))` 判断用户是否想关掉它。

**大小**
- 没有子节点的东西自己说明多大：已经知道就用 `content_size(大小)`，一段文字用 `measure_text(..)`，要先量过才知道就用 `measure_by(依据, |依据, ts, 可用宽度| 大小)`。“依据”里放进所有影响大小的东西，它们没变时整个窗口的布局都不用重算。
- `measure(闭包)` 什么都能量，但没人知道闭包里看了什么，所以窗口每一帧都要重算布局。
- 会动的部分尽量只在 `paint` 里画，不去改节点的大小。

**绘制**
- `Node::paint(|p, r| ..)` 的闭包在布局之后执行，拿不到 `ui`；需要的值先算好再 `move` 进去。
- 坐标都是逻辑像素。细线用 `1.0 / p.scale_factor()`。

## 测试

`synex_ui::testing::Harness` 不开窗口就能运行界面：按标签点击、打字、拖动、快进时间、存成图片。

```rust,ignore
let mut t = Harness::new(400.0, 300.0);
t.settle(&mut ui);               // 等动画停下
t.click("保存", &mut ui);         // 按 describe 里的名字
t.save_png("shot.png");
```

- 时间只在你推动它的时候才走：`t.settle(..)` 走到动画停下为止，`t.run(3.0, ..)` 走三秒，`t.step(1.0 / 60.0, ..)` 走一帧。`click`、`click_at`、`right_click_at` 和 `drag` 结束时会自己等动画停下，`key` 和 `type_text` 只走几帧，看结果之前先 `settle`。
- 提示条的倒计时不算动画，所以点击之后它还在；想等它消失就用 `run`。
- `t.find("名字")` 给出位置，`t.get("名字")` 给出当前值和状态，没有就是 `None`；`t.semantics()` 是全部内容。`t.id_of("名字")` 配合 `t.ui.focused()` 检查焦点。
- 更细的动作用 `t.event(Event::…)`，再走一帧。
- 无边框的程序先设 `t.window.frameless = true`，标题栏才会显示标题和窗口按钮。
- `t.animating` 在界面静止之后应当是 `false`；不是的话，有东西在不停地请求重绘。
