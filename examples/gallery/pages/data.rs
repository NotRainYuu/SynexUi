//! Charts and progress.

use synex_ui::prelude::*;

pub struct DataPage {
    /// Which set of made-up numbers is shown.
    round: usize,
    bars: usize,
    done: f32,
    uploading: bool,
    /// When the pretended synchronisation ends.
    busy_until: Option<f64>,
    synced: bool,
}

impl Default for DataPage {
    fn default() -> Self {
        DataPage { round: 0, bars: 0, done: 0.64, uploading: false, busy_until: None, synced: false }
    }
}

const DAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const MONTHS: [&str; 12] = ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"];

/// Repeatable numbers between 0 and 1.
fn noise(i: usize, seed: usize) -> f64 {
    let x = (i as f64 * 12.9898 + seed as f64 * 78.233).sin() * 43758.5453;
    x - x.floor()
}

fn card<R>(ui: &mut Ui, title: &str, note: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    Panel::new().show(ui, |ui| {
        Container::new(Style::column().gap(4.0)).show(ui, |ui| {
            ui.heading(title);
            ui.secondary(note);
        });
        f(ui)
    })
}

/// Two cards beside each other, or below each other where it is narrow.
fn pairs(ui: &mut Ui, name: &str, f: impl FnOnce(&mut Ui)) {
    let id = ui.make_id(name);
    let columns = if ui.rect_of(id).is_none_or(|r| r.w >= 620.0) { 2 } else { 1 };
    Container::new(Style::grid(columns).gap(16.0)).id(id).show(ui, f);
}

impl DataPage {
    pub fn show(&mut self, ui: &mut Ui) {
        Container::new(Style::column().gap(16.0)).show(ui, |ui| {
            self.overview(ui);
            self.trend(ui);
            pairs(ui, "charts", |ui| {
                self.sources(ui);
                self.storage(ui);
                self.revenue(ui);
                self.compare(ui);
            });
            self.activity(ui);
            pairs(ui, "status", |ui| {
                self.gauges(ui);
                self.price(ui);
                self.progress(ui);
                self.vessels(ui);
                self.waiting(ui);
                self.sync(ui);
            });
        });
    }

    fn overview(&mut self, ui: &mut Ui) {
        let t = ui.theme();
        let round = self.round;
        grid_fit(200.0).gap(16.0).show(ui, |ui| {
            let cards = [("今日访问", 8420.0, 0.0, t.success, false), ("下载次数", 1286.0, 0.4, t.accent, true), ("平均停留", 214.0, 0.8, t.warning, false)];
            for (i, (name, base, bend, color, bars)) in cards.into_iter().enumerate() {
                let line: Vec<f64> = (0..16).map(|k| base * (0.7 + 0.02 * k as f64 + 0.25 * noise(k, round + i) * (1.0 + bend))).collect();
                let last = line.last().copied().unwrap_or(0.0);
                let growth = (last / line[0] - 1.0) * 100.0;
                ui.push_id(i, |ui| {
                    Panel::new().padding(16.0).radius(20.0).show(ui, |ui| {
                        ui.secondary(name);
                        ui.row(|ui| {
                            Container::new(Style::column().gap(0.0).grow(1.0)).show(ui, |ui| {
                                ui.heading(if i == 2 { format!("{last:.0} 秒") } else { chart_number(last.round()) });
                                ui.caption(format!("较上月 {growth:+.1}%"));
                            });
                            let s = Sparkline::new(line).name(name).color(color);
                            if bars { s.bars().show(ui) } else { s.area().show(ui) };
                        });
                    });
                });
            }
        });
    }

    fn trend(&mut self, ui: &mut Ui) {
        let round = self.round;
        Panel::new().show(ui, |ui| {
            ui.row(|ui| {
                Container::new(Style::column().gap(4.0).grow(1.0).width(0.0)).show(ui, |ui| {
                    ui.heading("访问趋势");
                    ui.secondary("点击图例可隐藏系列，双击只看一项");
                });
                if Button::new("换一组数据").small().show(ui).clicked() {
                    self.round += 1;
                }
            });
            let wave = |i: usize, seed: usize, base: f64| (base * (1.0 + 0.35 * (i as f64 * 0.8 + seed as f64).sin() + 0.4 * noise(i, seed + round * 7))).round();
            LineChart::new()
                .name("访问趋势")
                .labels(MONTHS)
                .series(ChartSeries::new("访问", (0..12).map(|i| wave(i, 1, 9200.0 + 300.0 * i as f64))))
                .series(ChartSeries::new("注册", (0..12).map(|i| wave(i, 3, 4300.0))))
                .series(ChartSeries::new("去年访问", (0..12).map(|i| wave(i, 5, 6900.0))).dashed())
                .area()
                .format(chart_number)
                .height(260.0)
                .show(ui);
        });
    }

    fn sources(&mut self, ui: &mut Ui) {
        let round = self.round;
        card(ui, "流量来源", "最近七天，按渠道堆叠", |ui| {
            AreaChart::new()
                .name("流量来源")
                .labels(DAYS)
                .all_series(
                    [("搜索", 320.0), ("直接访问", 260.0), ("社交媒体", 180.0), ("邮件", 90.0)]
                        .into_iter()
                        .enumerate()
                        .map(|(k, (name, base))| ChartSeries::new(name, (0..7).map(move |i| (base * (0.7 + 0.7 * noise(i, k + round * 5))).round()))),
                )
                .total("合计")
                .show(ui);
        });
    }

    fn storage(&mut self, ui: &mut Ui) {
        let round = self.round;
        card(ui, "存储空间", "指向某一段查看用量", |ui| {
            DonutChart::new()
                .name("存储空间")
                .slices([("照片", 128.0), ("应用", 86.0), ("文档", 42.0), ("系统", 24.0), ("其他", 11.0)].into_iter().enumerate().map(|(i, (n, v))| (n, v * (0.6 + 0.8 * noise(i, round)))))
                .center("已使用")
                .format(|v| format!("{v:.0} GB"))
                .height(230.0)
                .show(ui);
        });
    }

    fn revenue(&mut self, ui: &mut Ui) {
        let round = self.round;
        card(ui, "季度收入", "单位：万元", |ui| {
            Container::new(Style::row().gap(8.0)).show(ui, |ui| {
                for (i, name) in ["分组", "堆叠", "横向"].into_iter().enumerate() {
                    let b = Button::new(name).small();
                    if if self.bars == i { b.prominent() } else { b }.show(ui).clicked() {
                        self.bars = i;
                    }
                }
            });
            let mut chart = BarChart::new()
                .name("季度收入")
                .labels(["一季度", "二季度", "三季度", "四季度"])
                .series(ChartSeries::new("硬件", (0..4).map(|i| (42.0 + 40.0 * noise(i, round + 1)).round())))
                .series(ChartSeries::new("软件", (0..4).map(|i| (55.0 + 38.0 * noise(i, round + 2)).round())))
                .series(ChartSeries::new("服务", (0..4).map(|i| (if i == 1 { -18.0 } else { 30.0 } + 30.0 * noise(i, round + 3)).round())))
                .height(210.0);
            match self.bars {
                0 => chart = chart.rule(75.0, "目标"),
                1 => chart = chart.stacked().total("合计"),
                _ => chart = chart.horizontal(),
            }
            chart.show(ui);
        });
    }

    fn compare(&mut self, ui: &mut Ui) {
        let round = self.round;
        card(ui, "机型对比", "满分 100", |ui| {
            let score = |seed: usize| (0..6).map(move |i| (45.0 + 52.0 * noise(i, seed + round * 3)).round());
            RadarChart::new()
                .name("机型对比")
                .labels(["性能", "续航", "屏幕", "拍照", "便携", "价格"])
                .series(ChartSeries::new("标准版", score(11)))
                .series(ChartSeries::new("专业版", score(23)))
                .max(100.0)
                .height(256.0)
                .show(ui);
        });
    }

    fn activity(&mut self, ui: &mut Ui) {
        let round = self.round;
        card(ui, "全年活动", "每一格是一天", |ui| {
            Heatmap::new((0..365).map(|i| {
                let quiet = if i % 7 >= 5 { 0.35 } else { 1.0 };
                ((noise(i, round) * 1.35 - 0.35).max(0.0) * 14.0 * quiet * (1.0 + 0.6 * (i as f64 / 40.0).sin())).round()
            }))
            .name("全年活动")
            .offset(2)
            .row_labels(["周一", "", "周三", "", "周五", "", ""])
            .column_labels(MONTHS.into_iter().enumerate().map(|(i, m)| ((i as f32 * 4.35) as usize, m)))
            .cell_name(|i| format!("第 {} 天", i + 1))
            .format(|v| if v > 0.0 { format!("{v:.0} 次提交") } else { "没有提交".into() })
            .scale("少", "多")
            .show(ui);
        });
    }

    fn gauges(&mut self, ui: &mut Ui) {
        let t = ui.theme();
        let round = self.round;
        card(ui, "系统状态", "仪表带一点惯性", |ui| {
            Container::new(Style::row().gap(16.0)).show(ui, |ui| {
                Gauge::new(35.0 + 60.0 * noise(4, round), 0.0..=100.0).label("处理器").format(|v| format!("{v:.0}%")).width(0.0).grow(1.0).height(156.0).show(ui);
                Gauge::new(40.0 + 58.0 * noise(9, round), 0.0..=100.0)
                    .label("温度")
                    .zones([(60.0, t.success), (82.0, t.warning), (100.0, t.danger)])
                    .needle()
                    .format(|v| format!("{v:.0}°"))
                    .width(0.0)
                    .grow(1.0)
                    .height(156.0)
                    .show(ui);
            });
        });
    }

    fn price(&mut self, ui: &mut Ui) {
        let round = self.round;
        card(ui, "股价", "近三十个交易日", |ui| {
            let mut last = 100.0;
            CandleChart::new((0..30).map(|i| {
                let open = last;
                let close = open + 14.0 * (noise(i, round + 40) - 0.46);
                last = close;
                let (a, b) = (4.0 * noise(i, round + 50), 4.0 * noise(i, round + 60));
                ChartCandle::new(open, open.max(close) + a, open.min(close) - b, close)
            }))
            .name("股价")
            .labels((1..=30).map(|d| format!("{d}日")))
            .names(["开盘", "最高", "最低", "收盘"])
            .format(|v| format!("{v:.2}"))
            .format_axis(|v| format!("{v:.0}"))
            .height(170.0)
            .show(ui);
        });
    }

    fn progress(&mut self, ui: &mut Ui) {
        let t = ui.theme();
        if self.uploading {
            self.done = (self.done + ui.dt() * 0.22).min(1.0);
            self.uploading = self.done < 1.0;
            ui.request_repaint();
        }
        card(ui, "进度", "管中的液体会流动", |ui| {
            ProgressBar::new(self.done).label(if self.done < 1.0 { "正在上传照片" } else { "照片已上传" }).percent().show(ui);
            ProgressBar::new(0.38).label("固件更新").value_text("3.1 / 8.2 MB").thickness(8.0).color(t.success).show(ui);
            ProgressBar::indeterminate().label("正在连接服务器").show(ui);
            Container::new(Style::row().gap(16.0).wrap()).show(ui, |ui| {
                ProgressRing::new(self.done).label("上传").size(84.0).check_when_done().show(ui);
                ProgressRing::new(0.82).label("内存").size(64.0).color(t.warning).show(ui);
                ProgressRing::indeterminate().label("加载中").size(44.0).show(ui);
                ui.spacer();
                if Button::new("重新上传").small().show(ui).clicked() {
                    (self.done, self.uploading) = (0.0, true);
                }
            });
        });
    }

    fn vessels(&mut self, ui: &mut Ui) {
        card(ui, "液体仪表", "移动指针可以晃动它", |ui| {
            Container::new(Style::row().gap(20.0).align(Align::Center).justify(Justify::Center).grow(1.0).wrap()).show(ui, |ui| {
                LiquidGauge::new(self.done).label("上传").size(148.0).show(ui);
                let level = 0.2 + 0.6 * noise(3, self.round) as f32;
                let color = if level < 0.35 { ui.theme().danger } else { ui.theme().success };
                LiquidGauge::new(level).label("电量").size(108.0).color(color).show(ui);
            });
        });
    }

    fn waiting(&mut self, ui: &mut Ui) {
        card(ui, "等待", "加载指示与骨架屏", |ui| {
            Container::new(Style::row().gap(24.0).wrap()).show(ui, |ui| {
                Spinner::new().size(32.0).label("弧线").show(ui);
                Spinner::new().look(SpinnerStyle::Dots).size(42.0).label("液滴").show(ui);
                Spinner::new().look(SpinnerStyle::Bars).size(30.0).label("音柱").show(ui);
                Spinner::new().size(18.0).label("小").show(ui);
            });
            Container::new(Style::row().gap(14.0)).show(ui, |ui| {
                Skeleton::circle(44.0).show(ui);
                Skeleton::text(2).grow(1.0).show(ui);
            });
            Skeleton::block(72.0).show(ui);
            Skeleton::text(3).show(ui);
        });
    }

    fn sync(&mut self, ui: &mut Ui) {
        let now = ui.time();
        if self.busy_until.is_some_and(|t| now >= t) {
            (self.busy_until, self.synced) = (None, true);
        }
        LoadingOverlay::new(self.busy_until.is_some()).label("正在同步").radius(ui.theme().radius_xl).show(ui, |ui| {
            card(ui, "同步", "加载时内容会隔着磨砂玻璃", |ui| {
                ui.label("所有设备上的照片、文档和设置都会保持一致。");
                ui.secondary(if self.synced { "上次同步：刚刚" } else { "上次同步：3 分钟前" });
                ui.spacer();
                if ui.primary_button("立即同步").clicked() {
                    self.busy_until = Some(now + 2.6);
                }
            });
        });
    }
}
