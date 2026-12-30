//! Text fields, combo boxes, the command palette and text to read.
use synex_ui::prelude::*;

const CITIES: [&str; 24] = [
    "北京 Beijing", "上海 Shanghai", "广州 Guangzhou", "深圳 Shenzhen", "成都 Chengdu", "杭州 Hangzhou", "武汉 Wuhan", "西安 Xi'an",
    "南京 Nanjing", "重庆 Chongqing", "苏州 Suzhou", "天津 Tianjin", "长沙 Changsha", "青岛 Qingdao", "厦门 Xiamen", "昆明 Kunming",
    "大连 Dalian", "哈尔滨 Harbin", "拉萨 Lhasa", "海口 Haikou", "香港 Hong Kong", "台北 Taipei", "东京 Tokyo", "新加坡 Singapore",
];
const FONTS: [&str; 6] = ["微软雅黑", "思源黑体", "霞鹜文楷", "Cascadia Code", "Inter", "Segoe UI Variable"];

const ARTICLE: &str = r#"### 冲一杯手冲咖啡

水温 **92 ℃** 左右，粉水比 `1 : 15`。第一次可以照着表格来，~~不用买很贵的壶~~，更多说明见 [精品咖啡协会](https://sca.coffee)。

| 步骤 | 注水 | 时间 |
| :-- | --: | --: |
| 闷蒸 | 30 g | 0:30 |
| 第一段 | 120 g | 1:15 |
| 第二段 | 225 g | 2:20 |

- [x] 磨豆，粗细像白砂糖
- [x] 滤纸先用热水冲一遍
- [ ] 分两段注水，绕圈要慢

> 味道太苦就磨粗一点，太酸就磨细一点。

```rust
fn water(coffee: f32) -> f32 {
    coffee * 15.0 // 克
}
```
"#;

pub struct TextPage {
    name: String,
    email: String,
    password: String,
    site: String,
    search: String,
    company: String,
    key: String,
    notes: String,
    width: f64,
    opacity: f64,
    angle: f64,
    code: String,
    city: String,
    font: String,
    people: Vec<String>,
    port: String,
    secure: bool,
    talk: Option<(Modifiers, Key)>,
    commands: Vec<Command>,
    pub palette: bool,
    last: Option<usize>,
}

impl Default for TextPage {
    fn default() -> Self {
        TextPage {
            name: "林清禾".into(),
            email: "qinghe@example".into(),
            password: "correct horse".into(),
            site: "synex.dev/zh".into(),
            search: String::new(),
            company: String::new(),
            key: "sk-7f3a-91c2-e05b".into(),
            notes: "液态玻璃会折射它下面的一切，包括另一层玻璃。\n试着在这里打字：文本框会跟着内容一起长高，超过六行以后在内部滚动。".into(),
            width: 1280.0,
            opacity: 0.85,
            angle: 45.0,
            code: "4071".into(),
            city: CITIES[5].into(),
            font: String::new(),
            people: vec!["周屿".into(), "design@synex.dev".into(), "陈思远".into()],
            port: "70000".into(),
            secure: true,
            talk: Some((Modifiers::COMMAND, Key::Char('k'))),
            commands: commands(),
            palette: false,
            last: None,
        }
    }
}

/// Keywords hold the pinyin, so that commands are found without switching the input method.
fn commands() -> Vec<Command> {
    vec![
        Command::new("new", "新建窗口").icon(icons::WINDOW).group("文件").shortcut("Ctrl+N").keywords("xinjian chuangkou new window"),
        Command::new("open", "打开文件…").icon(icons::FOLDER_OPEN).group("文件").shortcut("Ctrl+O").keywords("dakai wenjian open file"),
        Command::new("save", "保存全部").icon(icons::SAVE).group("文件").shortcut("Ctrl+Shift+S").keywords("baocun quanbu save all"),
        Command::new("wall", "更换壁纸").icon(icons::IMAGE).group("外观").subtitle("从图片或内置场景中选择").keywords("genghuan bizhi wallpaper"),
        Command::new("dark", "切换深色模式").icon(icons::MOON).group("外观").shortcut("Ctrl+Shift+D").keywords("qiehuan shense dark mode"),
        Command::new("glass", "调节玻璃厚度").icon(icons::DROP).group("外观").keywords("tiaojie boli glass"),
        Command::new("full", "进入全屏").icon(icons::MAXIMIZE).group("视图").shortcut("F11").keywords("jinru quanping fullscreen"),
        Command::new("side", "显示边栏").icon(icons::SIDEBAR).group("视图").shortcut("Ctrl+B").keywords("xianshi bianlan sidebar"),
        Command::new("keys", "键盘快捷键").icon(icons::KEYBOARD).group("帮助").shortcut("Ctrl+/").keywords("jianpan kuaijiejian shortcuts"),
        Command::new("about", "关于 SynexUI").icon(icons::INFO).group("帮助").keywords("guanyu about"),
    ]
}

impl TextPage {
    pub fn show(&mut self, ui: &mut Ui) {
        Panel::new().show(ui, |ui| self.fields(ui));
        Panel::new().show(ui, |ui| {
            ui.heading("多行文本");
            let note = TextArea::new().label("备注").placeholder("写点什么…").rows(3, 6).max_length(200).counter().help("Ctrl+Enter 提交").show(ui, &mut self.notes);
            if note.submitted {
                ui.show_toast(Toast::success("备注已提交").description(format!("共 {} 个字", self.notes.chars().count())));
            }
        });
        Panel::new().show(ui, |ui| self.numbers(ui));
        Panel::new().show(ui, |ui| self.choices(ui));
        Panel::new().show(ui, |ui| self.search(ui));
        Panel::new().show(ui, |ui| self.form(ui));
        Panel::new().show(ui, |ui| {
            head(ui, "可以选中的文字", "拖动选择，双击选词，三击选一段，Ctrl+C 复制，右键有菜单。选择可以跨过几段文字。");
            ui.selectable(|ui| {
                ui.label("普通文字默认不能选中，按钮和标题这样才像界面而不像网页。需要让人复制的内容放进同一个区域，就能连在一起选中。");
                let text = "文字里可以有链接，例如 Rust 官网，点击后用系统浏览器打开。";
                let at = text.find("Rust").unwrap_or(0);
                Label::new(text).link(at..at + "Rust 官网".len(), "https://www.rust-lang.org").show(ui);
                ui.secondary("订单号 SX-2026-1224-0817");
            });
        });
        Panel::new().show(ui, |ui| {
            head(ui, "Markdown", "一行代码显示整篇内容：标题、表格、任务、引用、代码和链接，都可以选中复制。");
            ui.markdown(ARTICLE);
        });
    }

    fn fields(&mut self, ui: &mut Ui) {
        head(ui, "文本框", "支持中文输入法、撤销重做、双击选词和拖动选择。");
        Container::new(Style::grid_fit(250.0).gap_xy(20.0, 16.0)).show(ui, |ui| {
            TextField::new().label("姓名").icon(icons::USER).placeholder("怎么称呼你").clearable().show(ui, &mut self.name);
            let bad = !self.email.is_empty() && !self.email.split_once('@').is_some_and(|(_, d)| d.contains('.'));
            TextField::new()
                .label("邮箱")
                .icon(icons::MAIL)
                .placeholder("name@example.com")
                .help("只用来找回账号")
                .error(bad.then_some("邮箱地址不完整"))
                .show(ui, &mut self.email);
            TextField::new().label("密码").icon(icons::LOCK).password().help("至少八个字符").show(ui, &mut self.password);
            TextField::new().label("网站").prefix("https://").placeholder("example.com").max_length(24).counter().show(ui, &mut self.site);
            TextField::new().label("公司").floating().show(ui, &mut self.company);
            TextField::new().label("接口密钥").floating().read_only(true).trailing_icon(icons::KEY).show(ui, &mut self.key);
            ui.search_field("搜索设置", &mut self.search);
            TextField::new().placeholder("暂时不可用").enabled(false).show(ui, &mut String::new());
        });
    }

    fn numbers(&mut self, ui: &mut Ui) {
        head(ui, "数字与验证码", "左右拖动标签可以快速调节数值，按住 Shift 走得更快。");
        Container::new(Style::grid_fit(180.0).gap(20.0)).show(ui, |ui| {
            NumberField::new().label("宽度").range(0.0..=4096.0).suffix("px").show(ui, &mut self.width);
            NumberField::new().label("不透明度").range(0.0..=1.0).step(0.05).show(ui, &mut self.opacity);
            NumberField::new().label("角度").range(-180.0..=180.0).suffix("°").show(ui, &mut self.angle);
        });
        PinField::new(6).group(3).label("短信验证码").help("可以直接粘贴").show(ui, &mut self.code);
    }

    fn choices(&mut self, ui: &mut Ui) {
        ui.heading("建议与标签");
        Container::new(Style::grid_fit(250.0).gap_xy(20.0, 16.0)).show(ui, |ui| {
            ComboBox::new(&CITIES).label("城市").icon(icons::MAP_PIN).placeholder("输入中文或拼音").empty_text("没有这个城市").show(ui, &mut self.city);
            ComboBox::new(&FONTS).label("字体").free_text().placeholder("选择或直接输入").empty_text("没有匹配的字体").show(ui, &mut self.font);
        });
        TokenField::new().label("收件人").placeholder("输入后按回车或逗号").icon(icons::USER).show(ui, &mut self.people);
    }

    fn form(&mut self, ui: &mut Ui) {
        head(ui, "表单和快捷键", "名称和控件左右对齐，窗口变窄时控件自动换到名称下面。点一下快捷键就能重新录制。");
        Form::new().show(ui, |ui| {
            FormRow::new("服务器").hint("域名或 IP 地址").required().show(ui, |ui| ui.text_field("example.com", &mut self.site));
            let bad = self.port.parse::<u16>().is_err();
            FormRow::new("端口").error(bad.then_some("端口号在 0 到 65535 之间")).show(ui, |ui| ui.text_field("443", &mut self.port));
            FormRow::new("加密连接").show(ui, |ui| ui.switch("", &mut self.secure));
            FormRow::new("呼出面板").show(ui, |ui| ShortcutField::new().require_modifier().id(Id::new("gallery-talk")).show(ui, &mut self.talk));
        });
        ui.separator_with("或者");
        ui.row(|ui| {
            if ui.button("从剪贴板导入").clicked() {
                ui.toast("剪贴板里没有配置");
            }
        });
    }

    fn search(&mut self, ui: &mut Ui) {
        head(ui, "命令面板", "点按钮打开，用几个字母找到任何命令。整个画廊的命令在 Ctrl+K。");
        ui.row(|ui| {
            if Button::new("打开命令面板").icon(icons::SEARCH).prominent().show(ui).clicked() {
                self.palette = true;
            }
            if let Some(c) = self.last.and_then(|i| self.commands.get(i)) {
                ui.secondary(format!("上次运行：{}", c.title()));
            }
        });
        let chosen = CommandPalette::new(&self.commands).placeholder("输入命令或拼音").empty_text("没有找到命令").show(ui, &mut self.palette);
        self.last = chosen.or(self.last);
    }
}

fn head(ui: &mut Ui, title: &str, hint: &str) {
    column().gap(4.0).show(ui, |ui| {
        ui.heading(title);
        ui.secondary(hint);
    });
}
