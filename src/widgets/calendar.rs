//! Dates and times: a small [`Date`] type, calendars, and pickers for days, ranges and hours.

use super::button::{icon_node, tinted_glass};
use super::list::row_scale;
use super::text_field::Note;
use super::{Button, ControlSize, Popover, PressMotion, focus_ring, styled};
use crate::anim::Spring;
use crate::color::Color;
use crate::file_dialog::DropText;
use crate::geom::{Edges, Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons;
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{Blob, GlassState, Painter};
use crate::style::{Align, Len, Style, Styled};
use crate::text::{TextSpec, TextStyle};
use crate::theme::{Glass, Theme};
use crate::ui::{Node, Response, Role, Semantics, Sense, Side, Ui};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

// --- Dates -------------------------------------------------------------------

/// A day of the week.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Weekday {
    #[default]
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    /// 0 for Monday to 6 for Sunday.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A day in the Gregorian calendar, which is also used for the time before it was
/// introduced. Years run from 1 to 9999; arithmetic stops at both ends.
///
/// ```
/// use synex_ui::prelude::*;
/// let d = Date::new(2024, 2, 28).unwrap();
/// assert_eq!(d.add_days(2).to_string(), "2024-03-01");
/// assert_eq!(d.weekday(), Weekday::Wednesday);
/// assert!(Date::new(2023, 2, 29).is_none());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    pub const MIN: Date = Date { year: 1, month: 1, day: 1 };
    pub const MAX: Date = Date { year: 9999, month: 12, day: 31 };

    /// `None` if there is no such day. Months and days count from 1.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        let ok = (1..=9999).contains(&year) && (1..=12).contains(&month) && (1..=Date::days_in_month(year, month)).contains(&day);
        ok.then_some(Date { year, month: month as u8, day: day as u8 })
    }
    /// The closest day there is, so 31 February becomes the last of February.
    pub fn nearest(year: i32, month: u32, day: u32) -> Date {
        let (y, m) = (year.clamp(1, 9999), month.clamp(1, 12));
        Date { year: y, month: m as u8, day: day.clamp(1, Date::days_in_month(y, m)) as u8 }
    }
    pub fn year(self) -> i32 {
        self.year
    }
    /// 1 to 12.
    pub fn month(self) -> u32 {
        self.month as u32
    }
    /// 1 to 31.
    pub fn day(self) -> u32 {
        self.day as u32
    }
    pub fn is_leap_year(year: i32) -> bool {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }
    /// Length of a month, or 0 if `month` is not 1 to 12.
    pub fn days_in_month(year: i32, month: u32) -> u32 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if Date::is_leap_year(year) => 29,
            2 => 28,
            _ => 0,
        }
    }
    /// Days since 1 January 1970, negative before that.
    pub fn to_unix_days(self) -> i32 {
        // Years start in March here, so that the leap day comes last.
        let (m, d) = (self.month as i32, self.day as i32);
        let y = self.year - (m <= 2) as i32;
        let era = y.div_euclid(400);
        let of_era = y.rem_euclid(400);
        let of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
        era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
    }
    /// The reverse of [`Date::to_unix_days`], held within the years 1 to 9999.
    pub fn from_unix_days(days: i32) -> Date {
        let z = days.clamp(-719_162, 2_932_896) + 719_468;
        let era = z.div_euclid(146_097);
        let of_era = z.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let mp = (5 * of_year + 2) / 153;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        Date {
            year: year + era * 400 + (month <= 2) as i32,
            month: month as u8,
            day: (of_year - (153 * mp + 2) / 5 + 1) as u8,
        }
    }
    pub fn add_days(self, n: i32) -> Date {
        Date::from_unix_days(self.to_unix_days().saturating_add(n))
    }
    /// The same day in another month, or the last one if that month is shorter.
    pub fn add_months(self, n: i32) -> Date {
        let m = (self.month_number().saturating_add(n)).clamp(Date::MIN.month_number(), Date::MAX.month_number());
        Date::nearest(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, self.day())
    }
    pub fn weekday(self) -> Weekday {
        // 1 January 1970 was a Thursday.
        Weekday::ALL[(self.to_unix_days() + 3).rem_euclid(7) as usize]
    }
    /// Number of the week, 1 to 53, by the international rule: weeks start on Monday,
    /// and the first one of a year contains its first Thursday.
    pub fn iso_week(self) -> u32 {
        let thursday = self.to_unix_days() - self.weekday().index() as i32 + 3;
        let year = Date::from_unix_days(thursday).year;
        ((thursday - Date { year, month: 1, day: 1 }.to_unix_days()) / 7 + 1) as u32
    }
    /// Reads `2024-02-28`.
    pub fn parse(s: &str) -> Option<Date> {
        let mut it = s.trim().split('-');
        let d = Date::new(it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
        d.filter(|_| it.next().is_none())
    }
    /// Today, where the user is.
    ///
    /// Rust's standard library only knows the time in UTC, so the library looks up the
    /// local offset itself: in `/etc/localtime` (or `TZ`) on Unix, from the system on
    /// Windows. It looks again every quarter of an hour, because summer time may begin or
    /// end while the app runs. If that fails the day in UTC is returned; use
    /// [`Date::at_offset`] if you know better.
    pub fn today() -> Date {
        Date::at(unix_now(), here())
    }
    /// The day it is now, `minutes` east of UTC: 480 in China, -300 in New York in winter.
    pub fn at_offset(minutes: i32) -> Date {
        Date::at(unix_now(), minutes.clamp(-1440, 1440) * 60)
    }
    fn at(unix: i64, offset: i32) -> Date {
        Date::from_unix_days((unix + offset as i64).div_euclid(86_400).clamp(i32::MIN as i64, i32::MAX as i64) as i32)
    }
    /// Months since the year 0.
    fn month_number(self) -> i32 {
        self.year * 12 + self.month as i32 - 1
    }
    fn first_of(month_number: i32) -> Date {
        Date::nearest(month_number.div_euclid(12), month_number.rem_euclid(12) as u32 + 1, 1)
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// From one day to another, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateRange {
    pub start: Date,
    pub end: Date,
}

impl DateRange {
    /// Puts the two days into the right order.
    pub fn new(a: Date, b: Date) -> Self {
        DateRange { start: a.min(b), end: a.max(b) }
    }
    /// How many days it covers, at least 1.
    pub fn days(&self) -> u32 {
        self.start.to_unix_days().abs_diff(self.end.to_unix_days()) + 1
    }
    pub fn contains(&self, d: Date) -> bool {
        self.start <= d && d <= self.end
    }
}

/// Hours and minutes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay {
    hour: u8,
    minute: u8,
}

impl TimeOfDay {
    /// Out-of-range values are cut off at 23:59.
    pub fn new(hour: u32, minute: u32) -> Self {
        TimeOfDay { hour: hour.min(23) as u8, minute: minute.min(59) as u8 }
    }
    /// The time it is now, here.
    pub fn now() -> Self {
        let minutes = (unix_now() + here() as i64).rem_euclid(86_400) / 60;
        TimeOfDay::new(minutes as u32 / 60, minutes as u32 % 60)
    }
    /// 0 to 23.
    pub fn hour(self) -> u32 {
        self.hour as u32
    }
    pub fn minute(self) -> u32 {
        self.minute as u32
    }
}

impl std::fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

// --- Local time --------------------------------------------------------------

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Seconds east of UTC where the user is. Looked up again every quarter of an hour, because
/// summer time may begin or end while the app runs.
fn here() -> i32 {
    static OFFSET: Mutex<Option<(i64, i32)>> = Mutex::new(None);
    let (now, mut known) = (unix_now(), OFFSET.lock().unwrap_or_else(|e| e.into_inner()));
    match *known {
        Some((quarter, v)) if quarter == now / 900 => v,
        _ => {
            let v = local_offset(now).unwrap_or(0);
            *known = Some((now / 900, v));
            v
        }
    }
}

/// Seconds east of UTC, from the time zone files every Unix has.
#[cfg(not(windows))]
fn local_offset(now: i64) -> Option<i32> {
    let tz = std::env::var("TZ").ok().filter(|v| !v.is_empty());
    let Some(tz) = tz else { return zone_file_offset(&std::fs::read("/etc/localtime").ok()?, now) };
    let name = tz.trim_start_matches(':');
    let path = if name.starts_with('/') { name.into() } else { std::path::Path::new("/usr/share/zoneinfo").join(name) };
    match std::fs::read(path) {
        Ok(data) => zone_file_offset(&data, now),
        Err(_) => zone_rule_offset(name, now),
    }
}

#[cfg(windows)]
fn local_offset(_: i64) -> Option<i32> {
    crate::system::utc_offset()
}

/// Offset at `now` in a compiled time zone file (RFC 8536).
#[cfg(any(not(windows), test))]
fn zone_file_offset(data: &[u8], now: i64) -> Option<i32> {
    let int = |at: usize| Some(i32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let counts = |at: usize| -> Option<[usize; 6]> {
        let mut c = [0; 6];
        for (i, c) in c.iter_mut().enumerate() {
            *c = usize::try_from(int(at + 20 + i * 4)?).ok()?;
        }
        (data.get(at..at + 4)? == b"TZif").then_some(c)
    };
    let size = |[ut, std, leap, times, types, chars]: [usize; 6], word: usize| times * (word + 1) + types * 6 + chars + leap * (word + 4) + std + ut;
    let (mut at, mut word, mut c) = (0, 4, counts(0)?);
    if data.get(4).is_some_and(|v| *v >= b'2') {
        // The second part repeats everything with 64-bit times.
        at = 44 + size(c, 4);
        (word, c) = (8, counts(at)?);
    }
    let body = at + 44;
    let (times, types) = (c[3], c[4]);
    let time = |i: usize| -> Option<i64> {
        let b = data.get(body + i * word..body + (i + 1) * word)?;
        Some(if word == 8 { i64::from_be_bytes(b.try_into().ok()?) } else { i32::from_be_bytes(b.try_into().ok()?) as i64 })
    };
    let offset = |kind: usize| (kind < types).then(|| int(body + times * (word + 1) + kind * 6)).flatten();
    let past = (0..times).take_while(|i| time(*i).is_some_and(|t| t <= now)).count();
    if past == times && word == 8 {
        // After the last entry a rule at the end of the file takes over.
        let rule = data.get(body + size(c, 8)..).and_then(|r| std::str::from_utf8(r).ok()).map(str::trim);
        if let Some(v) = rule.filter(|r| !r.is_empty()).and_then(|r| zone_rule_offset(r, now)) {
            return Some(v);
        }
    }
    offset(if past == 0 { 0 } else { *data.get(body + times * word + past - 1)? as usize })
}

/// Offset at `now` by a rule such as `CET-1CEST,M3.5.0,M10.5.0/3`.
#[cfg(any(not(windows), test))]
fn zone_rule_offset(rule: &str, now: i64) -> Option<i32> {
    /// Cuts off a name: letters, or anything in angle brackets.
    fn name(s: &str) -> Option<&str> {
        let end = if s.starts_with('<') { s.find('>')? + 1 } else { s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len()) };
        (end >= 3).then(|| &s[end..])
    }
    /// `[+-]h[:mm[:ss]]` in seconds.
    fn clock(s: &str) -> Option<i32> {
        let (sign, s) = match s.strip_prefix('-') {
            Some(s) => (-1, s),
            None => (1, s.strip_prefix('+').unwrap_or(s)),
        };
        let mut v = 0;
        for (i, p) in s.split(':').enumerate().take(3) {
            v += p.parse::<i32>().ok().filter(|p| (0..=167).contains(p))? * [3600, 60, 1][i];
        }
        Some(v * sign)
    }
    /// Seconds from the start of the year to a change, by the clock on the wall.
    fn change(s: &str, year: i32) -> Option<i64> {
        let (day, at) = s.split_once('/').unwrap_or((s, "2"));
        let first = Date::new(year, 1, 1)?;
        let day = if let Some(m) = day.strip_prefix('M') {
            let mut it = m.split('.').map(|v| v.parse::<i32>().ok());
            let (month, week, wd) = (it.next()??, it.next()??, it.next()??);
            let start = Date::new(year, u32::try_from(month).ok()?, 1)?;
            // Days are counted from Sunday here.
            let to = (wd - (start.weekday().index() as i32 + 1) % 7).rem_euclid(7);
            let mut d = to + (week - 1) * 7;
            if d >= Date::days_in_month(year, month as u32) as i32 {
                d -= 7;
            }
            start.to_unix_days() + d - first.to_unix_days()
        } else if let Some(n) = day.strip_prefix('J') {
            // Counts from 1 and leaves out the leap day.
            let n = n.parse::<i32>().ok()?;
            n - 1 + (n >= 60 && Date::is_leap_year(year)) as i32
        } else {
            day.parse().ok()?
        };
        Some(day as i64 * 86_400 + clock(at)? as i64)
    }
    let mut parts = rule.split(',');
    let rest = name(parts.next()?)?;
    let end = rest.find(|c: char| c.is_ascii_alphabetic() || c == '<').unwrap_or(rest.len());
    let std = -clock(&rest[..end])?;
    if end == rest.len() {
        return Some(std);
    }
    let rest = name(&rest[end..])?;
    let dst = if rest.is_empty() { std + 3600 } else { -clock(rest)? };
    let year = Date::at(now, std).year;
    let from = change(parts.next()?, year)? - std as i64;
    let to = change(parts.next()?, year)? - dst as i64;
    let t = now - Date::new(year, 1, 1)?.to_unix_days() as i64 * 86_400;
    let summer = if from < to { from <= t && t < to } else { t < to || from <= t };
    Some(if summer { dst } else { std })
}

// --- Words -------------------------------------------------------------------

/// Words calendars and clocks use. Part of [`Locale`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateText {
    pub today: &'static str,
    pub choose_date: &'static str,
    pub choose_range: &'static str,
    pub clear: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
    /// Heading of the week numbers.
    pub week: &'static str,
    pub hour: &'static str,
    pub minute: &'static str,
    pub am: &'static str,
    pub pm: &'static str,
}

/// Names of months and days, how dates are written, and the words the pickers use.
///
/// Choose one for the whole interface with [`Ui::set_locale`]. For another language start
/// from a preset and replace what differs. In patterns `{year}`, `{month}`, `{day}` and
/// `{weekday}` are filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locale {
    pub months: [&'static str; 12],
    /// For narrow places.
    pub months_short: [&'static str; 12],
    /// Monday first.
    pub weekdays: [&'static str; 7],
    /// One or two letters, for the top of a calendar.
    pub weekdays_short: [&'static str; 7],
    pub week_start: Weekday,
    /// Pattern for the year alone.
    pub year: &'static str,
    /// Pattern for the title of a calendar.
    pub year_month: &'static str,
    /// Pattern for a whole date.
    pub date: &'static str,
    /// Pattern for a date without the year.
    pub month_day: &'static str,
    /// Clocks show 1 to 12 and a half of the day.
    pub hour12: bool,
    pub dates: DateText,
    pub drop: DropText,
    pub color: super::ColorText,
    pub wallpaper: super::WallpaperText,
    /// Opening, highest, lowest and closing price in a [`CandleChart`](super::CandleChart).
    pub prices: [&'static str; 4],
    /// The other words that come with the library, such as the labels of close buttons, and
    /// what to write instead. `{}` stands for a name.
    pub words: &'static [(&'static str, &'static str)],
}

impl Default for Locale {
    fn default() -> Self {
        Locale::ENGLISH
    }
}

impl Locale {
    pub const ENGLISH: Locale = Locale {
        months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        months_short: ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
        weekdays: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
        weekdays_short: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
        week_start: Weekday::Sunday,
        year: "{year}",
        year_month: "{month} {year}",
        date: "{month} {day}, {year}",
        month_day: "{month} {day}",
        hour12: true,
        dates: DateText {
            today: "Today",
            choose_date: "Choose a date",
            choose_range: "Choose a period",
            clear: "Clear",
            previous: "Previous",
            next: "Next",
            week: "Wk",
            hour: "Hour",
            minute: "Minute",
            am: "AM",
            pm: "PM",
        },
        drop: DropText::ENGLISH,
        color: super::ColorText::ENGLISH,
        wallpaper: super::WallpaperText::ENGLISH,
        prices: ["Open", "High", "Low", "Close"],
        words: &[],
    };
    /// Simplified Chinese.
    pub const CHINESE: Locale = Locale {
        months: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
        months_short: ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
        weekdays: ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"],
        weekdays_short: ["一", "二", "三", "四", "五", "六", "日"],
        week_start: Weekday::Monday,
        year: "{year}年",
        year_month: "{year}年{month}",
        date: "{year}年{month}{day}日",
        month_day: "{month}{day}日",
        hour12: false,
        dates: DateText {
            today: "今天",
            choose_date: "选择日期",
            choose_range: "选择时间段",
            clear: "清除",
            previous: "上一页",
            next: "下一页",
            week: "周",
            hour: "小时",
            minute: "分钟",
            am: "上午",
            pm: "下午",
        },
        drop: DropText::CHINESE,
        color: super::ColorText::CHINESE,
        wallpaper: super::WallpaperText::CHINESE,
        prices: ["开盘", "最高", "最低", "收盘"],
        words: &[
            ("Area chart", "面积图"),
            ("Bar chart", "柱状图"),
            ("Carousel", "轮播"),
            ("Clear", "清除"),
            ("Close", "关闭"),
            ("Close {}", "关闭{}"),
            ("Collapse", "收起"),
            ("Collapse sidebar", "收起侧栏"),
            ("Copied", "已复制"),
            ("Copy", "复制"),
            ("Cut", "剪切"),
            ("Decrease", "减少"),
            ("Decrease {}", "减少{}"),
            ("Divider", "分隔条"),
            ("Done", "完成"),
            ("Donut chart", "环形图"),
            ("Expand", "展开"),
            ("Expand sidebar", "展开侧栏"),
            ("Gauge", "仪表"),
            ("Heatmap", "热力图"),
            ("Hide password", "隐藏密码"),
            ("Image", "图片"),
            ("Increase", "增加"),
            ("Increase {}", "增加{}"),
            ("Keep on top", "窗口置顶"),
            ("Level", "液位"),
            ("Line chart", "折线图"),
            ("List", "列表"),
            ("Loading", "正在加载"),
            ("Maximize", "最大化"),
            ("Menu bar", "菜单栏"),
            ("Minimize", "最小化"),
            ("More", "更多"),
            ("More options", "更多选项"),
            ("Navigation", "导航"),
            ("Next", "下一个"),
            ("Next page", "下一页"),
            ("Next step", "下一步"),
            ("No data", "没有数据"),
            ("No matches", "没有匹配项"),
            ("No results", "没有结果"),
            ("Nothing here", "这里还没有内容"),
            ("OK", "确定"),
            ("Options", "选项"),
            ("Options for {}", "{}的选项"),
            ("Other", "其他"),
            ("Page", "页"),
            ("Panel", "面板"),
            ("Paste", "粘贴"),
            ("Pie chart", "饼图"),
            ("Previous", "上一个"),
            ("Previous page", "上一页"),
            ("Press the keys", "请按下快捷键"),
            ("Previous step", "上一步"),
            ("Price chart", "K 线图"),
            ("Progress", "进度"),
            ("Radar chart", "雷达图"),
            ("Record a shortcut", "录制快捷键"),
            ("Redo", "重做"),
            ("Remove {}", "移除{}"),
            ("Resize", "调整大小"),
            ("Restore", "还原"),
            ("Row {}", "第 {} 行"),
            ("Scroll area", "滚动区域"),
            ("Search", "搜索"),
            ("Select all", "全选"),
            ("Select…", "请选择"),
            ("Show password", "显示密码"),
            ("Sidebar width", "侧栏宽度"),
            ("Skip back", "向前跳"),
            ("Skip forward", "向后跳"),
            ("Skip tour", "跳过引导"),
            ("Table", "表格"),
            ("Tree", "树形列表"),
            ("Trend", "趋势"),
            ("Type a command", "输入命令"),
            ("Undo", "撤销"),
            ("Verification code", "验证码"),
            ("Voice", "语音"),
            ("ascending", "升序"),
            ("away", "离开"),
            ("busy", "忙碌"),
            ("current", "当前"),
            ("descending", "降序"),
            ("done", "已完成"),
            ("failed", "出错"),
            ("loading", "正在加载"),
            ("mixed", "部分选中"),
            ("offline", "离线"),
            ("online", "在线"),
            ("running", "已打开"),
            ("upcoming", "未开始"),
            ("{} of {}", "第 {} 步，共 {} 步"),
            ("{} rows", "{} 行"),
            ("{} selected", "已选 {} 项"),
        ],
    };

    fn fill(&self, pattern: &str, d: Date) -> String {
        pattern
            .replace("{year}", &d.year.to_string())
            .replace("{month}", self.months[d.month as usize - 1])
            .replace("{day}", &d.day.to_string())
            .replace("{weekday}", self.weekdays[d.weekday().index()])
    }
    /// The date written out, by the pattern [`Locale::date`].
    pub fn format_date(&self, d: Date) -> String {
        self.fill(self.date, d)
    }
    /// A period; the year is left out at the start if it is the same.
    pub fn format_range(&self, r: DateRange) -> String {
        if r.start == r.end {
            return self.format_date(r.start);
        }
        let first = if r.start.year == r.end.year { self.month_day } else { self.date };
        // Where the year comes first it belongs to the start instead.
        if r.start.year == r.end.year && self.date.starts_with("{year}") {
            return format!("{} – {}", self.format_date(r.start), self.fill(self.month_day, r.end));
        }
        format!("{} – {}", self.fill(first, r.start), self.format_date(r.end))
    }
}

impl Ui {
    /// Language of everything the library writes itself: calendars, pickers, menus of text
    /// fields and the labels for screen readers. English unless you change it.
    pub fn set_locale(&mut self, l: Locale) {
        self.words = l.words;
        self.set_state(Id::new("synex-locale"), l);
    }
    pub fn locale(&mut self) -> Locale {
        self.state(Id::new("synex-locale"))
    }
    /// One of the library's own English words in the language of the interface. Everything
    /// else comes back as it is.
    pub fn tr(&self, english: &str) -> Arc<str> {
        self.words.iter().find(|w| w.0 == english).map_or(english, |w| w.1).into()
    }
    /// Like [`Ui::tr`], for words with a `{}` where a name goes.
    pub(crate) fn tr_with(&self, english: &str, name: impl std::fmt::Display) -> String {
        self.tr(english).replace("{}", &name.to_string())
    }
}

// --- Motion shared by the pickers --------------------------------------------

/// Moves a highlight like a drop of liquid: the edge in front hurries, the one behind
/// follows, so it stretches on the way. Returns where to draw it and how much of it is
/// there. Units are up to the caller.
pub(super) fn drop_rect(ui: &mut Ui, id: Id, target: Option<Rect>) -> Option<(Rect, f32)> {
    let before: Option<Rect> = ui.state(id);
    let Some(v) = ui.presence(id, target.is_some(), Spring::SNAPPY) else {
        if before.is_some() {
            ui.set_state(id, None::<Rect>);
        }
        return None;
    };
    let to = target.or(before)?;
    let mut edge = |key: &str, v: f32, spring: Spring| {
        let id = id.with(key);
        if before.is_none() {
            ui.set_animation(id, v);
        }
        ui.animate(id, v, spring)
    };
    let (lead, trail) = (Spring::new(0.24, 0.80), Spring::new(0.36, 0.88));
    let d = to.center() - before.unwrap_or(to).center();
    // Stretched along the longer way only, or it would swell into a big ball.
    let pick = |d: f32, other: f32| match () {
        _ if d.abs() < other.abs() => (lead, lead),
        _ if d < 0.0 => (lead, trail),
        _ => (trail, lead),
    };
    let ((l, r), (t, b)) = (pick(d.x, d.y), pick(d.y, d.x));
    let (x0, x1) = (edge("l", to.x, l), edge("r", to.right(), r));
    let (y0, y1) = (edge("t", to.y, t), edge("b", to.bottom(), b));
    let at = Rect::from_min_max(vec2(x0, y0).min(vec2(x1, y1)), vec2(x1, y1).max(vec2(x0, y0)));
    ui.set_state(id, Some(at));
    // It gets thinner as it gets longer.
    let thin = |len: f32, rest: f32| (rest.max(1e-3) / len.max(1e-3)).clamp(0.3, 1.0).sqrt();
    let size = vec2(at.w * thin(at.h, to.h), at.h * thin(at.w, to.w));
    Some((Rect::from_center_size(at.center(), size), v))
}

/// Pages side by side that slide when another one is asked for.
#[derive(Clone, Default)]
struct Pager {
    /// Position on the strip and what is shown there.
    pages: Vec<(i32, i32)>,
    at: i32,
}

/// Turn to page `key`, forwards if it is greater than the last one. Returns where on the
/// strip we are, and position and key of each page that can be seen. `id` must be that of
/// the node that shows them.
fn turn_to(ui: &mut Ui, id: Id, key: i32) -> (f32, Vec<(i32, i32)>) {
    let mut s: Pager = ui.state(id);
    if ui.rect_of(id).is_none() {
        // Nobody saw the old page, so there is nothing to slide away from.
        s.pages.clear();
        ui.set_animation(id.with("page"), s.at as f32);
    }
    let now = s.pages.iter().find(|p| p.0 == s.at).map(|p| p.1);
    if now != Some(key) {
        s.at += now.map_or(0, |n| if key > n { 1 } else { -1 });
        let at = s.at;
        s.pages.retain(|p| p.0 != at);
        s.pages.push((at, key));
    }
    let pos = ui.animate(id.with("page"), s.at as f32, Spring::new(0.44, 0.9));
    s.pages.retain(|p| p.0 == s.at || (p.0 as f32 - pos).abs() < 1.0);
    let shown = s.pages.iter().copied().filter(|p| (p.0 as f32 - pos).abs() < 1.0).collect();
    ui.set_state(id, s);
    (pos, shown)
}

// --- A grid of cells ---------------------------------------------------------

/// One cell of a page: a day, a month or a year.
struct Cell {
    text: Arc<str>,
    /// For assistive technology.
    name: String,
    /// Belongs to a neighbouring page.
    faint: bool,
    enabled: bool,
    /// Today, or what contains it.
    now: bool,
}

/// A stripe over the cells from `a` to `b`, counted from the first cell of the page.
#[derive(Clone, Copy)]
struct Stripe {
    a: f32,
    b: f32,
    color: Color,
}

struct Page {
    /// Distance from the middle, in pages.
    offset: f32,
    cells: Vec<Cell>,
    stripes: Vec<Stripe>,
}

/// Everything a grid needs to know that differs between days, months and years.
struct CellGrid<'a> {
    id: Id,
    cols: usize,
    rows: usize,
    cell_h: f32,
    /// Highlights are as wide as the cell instead of round.
    wide: bool,
    key: i32,
    cells: &'a dyn Fn(i32) -> Vec<Cell>,
    stripes: &'a dyn Fn(i32) -> Vec<Stripe>,
    /// Index of the selected cells on a page: the start, and the end of a range.
    selected: &'a dyn Fn(i32) -> [Option<usize>; 2],
    /// Follows the pointer as the other end of a range that is being chosen.
    tentative: bool,
    cursor: Option<usize>,
    font: TextStyle,
}

#[derive(Clone, Copy, Default)]
struct Picked {
    clicked: Option<usize>,
    hovered: Option<usize>,
}

impl CellGrid<'_> {
    fn show(self, ui: &mut Ui) -> Picked {
        let id = self.id;
        let (t, k) = (ui.theme(), row_scale(ui));
        let (pos, shown) = turn_to(ui, id, self.key);
        let (cols, rows) = (self.cols, self.rows);
        let count = cols * rows;
        let slot = shown.iter().find(|p| p.1 == self.key).map_or(0, |p| p.0);

        // Input first: only the page that is coming to rest reacts.
        let settled = (slot as f32 - pos).abs() < 0.5;
        let front = (self.cells)(self.key);
        let mut out = Picked::default();
        if settled {
            for (i, c) in front.iter().enumerate().take(count) {
                let r = ui.interact(id.with(("cell", i)), Sense::TAP);
                if r.hovered {
                    ui.set_cursor(if c.enabled { CursorIcon::Pointer } else { CursorIcon::NotAllowed });
                }
                if c.enabled {
                    out.clicked = out.clicked.or(r.clicked.then_some(i));
                    out.hovered = out.hovered.or(r.hovered.then_some(i));
                }
            }
        }

        // Highlights, in cells along the whole strip.
        let cell = |slot: i32, i: usize| rect((slot * cols as i32) as f32 + (i % cols) as f32, (i / cols) as f32, 1.0, 1.0);
        let mut ends = [None, None];
        for (slot, key) in &shown {
            for (e, i) in ends.iter_mut().zip((self.selected)(*key)) {
                *e = e.or(i.filter(|i| *i < count).map(|i| cell(*slot, i)));
            }
        }
        let hover = out.hovered.map(|i| cell(slot, i));
        if self.tentative {
            ends[1] = hover.or(ends[1]);
        }
        let start = drop_rect(ui, id.with("start"), ends[0]);
        let end = drop_rect(ui, id.with("end"), ends[1]);
        let hover = drop_rect(ui, id.with("hover"), hover.filter(|h| !self.tentative && !ends.contains(&Some(*h))));
        let cursor = drop_rect(ui, id.with("cursor"), self.cursor.map(|i| cell(slot, i)));
        ui.set_state(id.with("active"), self.cursor.map(|i| id.with(("cell", i))));

        let pages: Vec<Page> = shown
            .iter()
            .map(|(slot, key)| Page {
                offset: *slot as f32 - pos,
                cells: if *key == self.key { Vec::new() } else { (self.cells)(*key) },
                stripes: (self.stripes)(*key),
            })
            .collect();
        // Described here, where the cells of the front page still are.
        let chosen = (self.selected)(self.key);
        for (i, c) in front.iter().enumerate().take(count) {
            let mut s = Semantics::new(Role::Button, c.name.as_str()).toggled(chosen.contains(&Some(i)));
            s.enabled = c.enabled;
            ui.describe(id.with(("cell", i)), s);
        }
        let mut pages = pages;
        if let Some(p) = pages.iter_mut().zip(&shown).find(|(_, s)| s.1 == self.key).map(|(p, _)| p) {
            p.cells = front;
        }
        let pages = Rc::new(pages);

        let moving = pages.iter().map(|p| p.offset.abs().min(1.0 - p.offset.abs())).fold(0.0, f32::max);
        let fade = (moving * 60.0).min(18.0) * k;
        let wide = self.wide;
        // From cells to pixels.
        let to_px = move |r: Rect, area: Rect| {
            let (w, h) = (area.w / cols as f32, area.h / rows as f32);
            let c = vec2(area.x + (r.x - pos * cols as f32) * w, area.y + r.y * h);
            let full = rect(c.x, c.y, r.w * w, r.h * h);
            if wide {
                return full.expand2(-3.0 * k, -(h - 38.0 * k).max(4.0 * k) * 0.5);
            }
            // As round as the cell allows, but stretching with it.
            let d = (w.min(h) - 3.0 * k).max(8.0 * k);
            Rect::from_center_size(full.center(), vec2(d + (r.w - 1.0) * w, d + (r.h - 1.0) * h).max(Vec2::splat(4.0 * k)))
        };
        let radius = if wide { t.radius_sm + 4.0 * k } else { 1.0e4 };

        let style = Style::stack().height(self.cell_h * rows as f32).width(Len::FULL);
        let mut stage = Node::new(id, style).clip(0.0);
        if fade > 0.1 {
            stage = stage.clip_fade(Edges::xy(fade, 0.0));
        }
        ui.add(stage, |ui| {
            let (below, fill) = (pages.clone(), t.fill_hover);
            ui.leaf(Node::new(id.with("below"), Style::row()).paint(move |p, area| {
                for page in below.iter() {
                    p.with_opacity(1.0 - page.offset.abs() * 0.7, |p| {
                        let x = area.x + page.offset * area.w;
                        for s in &page.stripes {
                            paint_stripe(p, rect(x, area.y, area.w, area.h), cols, rows, *s, k);
                        }
                    });
                }
                if let Some((r, v)) = hover {
                    p.rect(to_px(r, area), radius, fill.fade(v.min(1.0)));
                }
            }));
            if settled {
                ui.add(Node::new(id.with("cells"), Style::grid(cols)), |ui| {
                    for i in 0..count {
                        ui.leaf(Node::new(id.with(("cell", i)), Style::row().height(self.cell_h)));
                    }
                });
            }
            // Drops are glass, and the numbers lie on top of them.
            let glass = tinted_glass(t.glass_control, t.accent).no_shadow();
            let on = t.accent.on_color();
            let soft = if self.tentative { 0.6 } else { 1.0 };
            let theme = t.clone();
            let font = self.font;
            ui.leaf(Node::new(id.with("above"), Style::row()).raised().paint(move |p, area| {
                let drops = [start.map(|(r, v)| (to_px(r, area), v)), end.map(|(r, v)| (to_px(r, area), v * soft))];
                let amount = drops.iter().flatten().map(|d| d.1).fold(0.0, f32::max);
                let blobs: Vec<Blob> = drops
                    .iter()
                    .flatten()
                    .map(|(r, v)| {
                        let k = (v / amount.max(0.01)).clamp(0.0, 1.0);
                        Blob::new(r.scale_about(r.center(), 0.7 + 0.3 * v.min(1.15)), radius).tint(glass.tint.fade(0.25 + 0.75 * k))
                    })
                    .collect();
                p.glass_group(&blobs, 10.0 * k, &glass, GlassState { amount: amount.min(1.0), touch: None });
                let (w, h) = (area.w / cols as f32, area.h / rows as f32);
                for page in pages.iter() {
                    let fade = 1.0 - page.offset.abs() * 0.85;
                    for (i, c) in page.cells.iter().enumerate().take(count) {
                        let at = rect(area.x + page.offset * area.w + (i % cols) as f32 * w, area.y + (i / cols) as f32 * h, w, h);
                        // Text takes the colour for the drop as far as it is covered by it.
                        let under = drops.iter().flatten().map(|(r, v)| covered(*r, at.center(), k) * v.min(1.0)).fold(0.0, f32::max);
                        paint_cell(p, c, at, &font, &theme, under, on, fade, k);
                    }
                }
                if let Some((r, v)) = cursor {
                    p.with_opacity(v.min(1.0), |p| focus_ring(p, to_px(r, area).expand(-1.0), radius, theme.focus));
                }
            }));
        });
        out
    }
}

/// How much of a small label at `c` lies in `r`, 0..=1.
fn covered(r: Rect, c: Vec2, k: f32) -> f32 {
    let side = |lo: f32, hi: f32, v: f32| ((v - lo).min(hi - v) / (6.0 * k) + 0.5).clamp(0.0, 1.0);
    side(r.x, r.right(), c.x) * side(r.y, r.bottom(), c.y)
}

#[allow(clippy::too_many_arguments)]
fn paint_cell(p: &mut Painter, c: &Cell, at: Rect, font: &TextStyle, t: &Theme, under: f32, on: Color, fade: f32, k: f32) {
    if fade <= 0.0 || !p.is_visible(at) {
        return;
    }
    let color = match c {
        Cell { enabled: false, .. } => t.text_tertiary.fade(0.6),
        Cell { faint: true, .. } => t.text_tertiary.fade(0.8),
        Cell { now: true, .. } => t.ink(t.accent),
        _ => t.text,
    };
    let color = color.lerp(on, under).fade(fade);
    let mut font = font.clone();
    if c.now || under > 0.5 {
        font.weight = font.weight.max(650);
    }
    let l = p.layout_text(&TextSpec::new(c.text.clone(), font).ellipsis(), Some(at.w));
    p.text(&l, at.center() - l.size * 0.5, color);
    if c.now && !c.faint {
        p.circle(at.center() + vec2(0.0, 12.0 * k), 1.75 * k, color);
    }
    if !c.enabled && !c.faint {
        let half = (l.size.x * 0.5 + 2.0 * k).min(at.w * 0.4);
        let y = at.center().y + 0.5;
        p.line(vec2(at.center().x - half, y), vec2(at.center().x + half, y), 1.0, color.fade(0.8));
    }
}

/// Draw a stripe over consecutive cells, one rounded piece per row.
fn paint_stripe(p: &mut Painter, area: Rect, cols: usize, rows: usize, s: Stripe, k: f32) {
    let (w, h) = (area.w / cols as f32, area.h / rows as f32);
    let d = (w.min(h) - 3.0 * k).max(8.0 * k);
    let side = (w - d) * 0.5;
    for row in 0..rows {
        let first = (row * cols) as f32;
        let (a, b) = (s.a.max(first) - first, s.b.min(first + cols as f32) - first);
        if b - a <= 0.02 {
            continue;
        }
        let y = area.y + (row as f32 + 0.5) * h;
        let (x0, x1) = (area.x + a * w + side, area.x + b * w - side);
        p.rect(rect(x0, y - d * 0.5, (x1 - x0).max(d * 0.5), d), d * 0.5, s.color);
    }
}

// --- Calendar ----------------------------------------------------------------

type DayTest = Rc<dyn Fn(Date) -> bool>;

/// What a click in a calendar means.
enum Target<'a> {
    Day(&'a mut Option<Date>),
    Range(&'a mut Option<DateRange>),
}

#[derive(Clone, Copy, Debug)]
struct CalendarState {
    /// Month on show, counted from the year 0.
    month: i32,
    /// 0 days, 1 months, 2 years.
    level: u8,
    /// Where the arrow keys are.
    cursor: Date,
    /// The arrow keys were used after the last click.
    keyed: bool,
    /// First end of a range whose second one is still to be chosen.
    picking: Option<Date>,
    /// Last value seen, to notice changes from outside.
    seen: Option<Date>,
    /// The band that was replaced, fading out: from, to.
    ghost: Option<(f32, f32)>,
}

/// A month at a glance, for choosing a day or a period.
///
/// A click on the title zooms out to months and years. With the keyboard: arrows move by
/// days and weeks, Page Up and Page Down by months (with Shift by years), Home and End
/// within the week, Enter chooses.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, day: &mut Option<Date>, trip: &mut Option<DateRange>) {
/// Calendar::new().min(Date::today()).show(ui, day);
/// Calendar::new().week_numbers(true).disabled(|d| d.weekday() == Weekday::Sunday).show_range(ui, trip);
/// # }
/// ```
#[derive(Clone)]
pub struct Calendar {
    min: Date,
    max: Date,
    disabled: Option<DayTest>,
    week_start: Option<Weekday>,
    week_numbers: bool,
    today: Option<Date>,
    locale: Option<Locale>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Calendar);

impl Default for Calendar {
    fn default() -> Self {
        Calendar::new()
    }
}

/// Years on one page of the year view.
const YEARS: i32 = 12;
const DAY_H: f32 = 37.0;

impl Calendar {
    pub fn new() -> Self {
        Calendar {
            min: Date::MIN,
            max: Date::MAX,
            disabled: None,
            week_start: None,
            week_numbers: false,
            today: None,
            locale: None,
            enabled: true,
            id: None,
            style: Style::column().gap(8.0).width(294.0).max_width(Len::FULL).designed(),
        }
    }
    /// First day that can be chosen.
    pub fn min(mut self, d: Date) -> Self {
        self.min = d;
        self
    }
    /// Last day that can be chosen.
    pub fn max(mut self, d: Date) -> Self {
        self.max = d;
        self
    }
    /// Days for which this returns `true` cannot be chosen. A period may still span them.
    pub fn disabled(mut self, f: impl Fn(Date) -> bool + 'static) -> Self {
        self.disabled = Some(Rc::new(f));
        self
    }
    /// First column; the locale decides unless you do.
    pub fn week_start(mut self, d: Weekday) -> Self {
        self.week_start = Some(d);
        self
    }
    /// Show the number of each week at the left.
    pub fn week_numbers(mut self, on: bool) -> Self {
        self.week_numbers = on;
        self
    }
    /// The day marked as today; [`Date::today`] unless you know better.
    pub fn today(mut self, d: Date) -> Self {
        self.today = Some(d);
        self
    }
    pub fn locale(mut self, l: Locale) -> Self {
        self.locale = Some(l);
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Choose one day.
    pub fn show(mut self, ui: &mut Ui, value: &mut Option<Date>) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        self.build(ui, Target::Day(value))
    }
    /// Choose a period with two clicks. After the first one it covers a single day.
    pub fn show_range(mut self, ui: &mut Ui, value: &mut Option<DateRange>) -> Response {
        crate::widgets::dressed!(self, ui, show_range(value));
        self.build(ui, Target::Range(value))
    }

    fn allows(&self, d: Date) -> bool {
        self.min <= d && d <= self.max && !self.disabled.as_ref().is_some_and(|f| f(d))
    }
    /// The calendar has something to choose between these days.
    fn reaches(&self, from: Date, to: Date) -> bool {
        self.min <= to && from <= self.max
    }

    fn build(mut self, ui: &mut Ui, mut target: Target) -> Response {
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).build(ui, target));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("calendar"));
        let (t, k) = (ui.theme(), row_scale(ui));
        let words = self.locale.unwrap_or_else(|| ui.locale());
        if self.min > self.max {
            self.max = self.min;
        }
        let today = self.today.unwrap_or_else(Date::today);
        let first_col = self.week_start.unwrap_or(words.week_start).index() as i32;
        let grid = id.with("grid");
        let mut resp = ui.interact(grid, Sense::FOCUS);
        resp.rect = ui.rect_of(id).unwrap_or_default();

        let value = match &target {
            Target::Day(d) => d.map(|d| DateRange::new(d, d)),
            Target::Range(r) => **r,
        };
        let home = value.map_or(today.clamp(self.min, self.max), |v| v.start);
        let mut s = ui.state::<Option<CalendarState>>(id).unwrap_or(CalendarState {
            month: home.month_number(),
            level: 0,
            cursor: home,
            keyed: false,
            picking: None,
            seen: value.map(|v| v.start),
            ghost: None,
        });
        if s.seen != value.map(|v| v.start) {
            // The app changed the value: show it.
            s.seen = value.map(|v| v.start);
            (s.cursor, s.month, s.picking) = (home, home.month_number(), None);
        }

        // --- Input ---
        let mut chosen = None;
        if resp.focused {
            chosen = self.keys(ui, &mut s, first_col);
        }
        let level = ui.animate(id.with("level"), s.level as f32, Spring::new(0.42, 0.92));
        let bounds = (self.min.month_number(), self.max.month_number());
        let step = [1, 12, 12 * YEARS][s.level.min(2) as usize];

        let range_mode = matches!(target, Target::Range(_));
        let root = Node::new(id, self.style.clone().scaled(k));
        ui.add(root, |ui| {
            ui.with_scope(id, |ui| {
                self.header(ui, &mut s, &words, today, step, bounds, level);
                let stage = Style::stack().height((24.0 + DAY_H * 6.0) * k);
                ui.add(Node::new(grid, stage).clip(0.0).clip_bleed(6.0 * k, 0.0), |ui| {
                    // Each view shrinks into, or grows out of, its cell in the next one.
                    for (n, at) in [(0u8, s.month % 12), (1, (s.month / 12).rem_euclid(YEARS)), (2, 0)] {
                        let d = level - n as f32;
                        if d.abs() >= 0.98 && s.level != n {
                            continue;
                        }
                        // The cell between this view and the one we come from.
                        let at = if d < 0.0 && n > 0 { [0, s.month.rem_euclid(12), (s.month / 12).rem_euclid(YEARS)][n as usize] } else { at };
                        let origin = vec2(((at % 3) as f32 + 0.5) / 3.0, ((at / 3) as f32 + 0.5) / 4.0);
                        let scale = if d > 0.0 { 1.0 - 0.68 * d } else { 1.0 - 1.3 * d };
                        let view = Node::new(id.with(("view", n)), Style::column())
                            .opacity((1.0 - d.abs() * 1.7).clamp(0.0, 1.0))
                            .scale(scale)
                            .origin(origin.x, origin.y)
                            .inert(s.level != n);
                        ui.add(view, |ui| match n {
                            0 => {
                                if let Some(d) = self.days(ui, id, &t, &words, &mut s, value, today, first_col, range_mode, resp.focus_visible) {
                                    chosen = Some(d);
                                }
                            }
                            1 => self.months(ui, id, &t, &words, &mut s, value, today, resp.focus_visible),
                            _ => self.years(ui, id, &t, &mut s, value, today, resp.focus_visible),
                        });
                    }
                });
            });
        });

        // --- What was chosen ---
        if let Some(d) = chosen.filter(|d| self.allows(*d)) {
            s.cursor = d;
            s.month = d.month_number();
            match &mut target {
                Target::Day(v) => {
                    resp.changed = **v != Some(d);
                    resp.clicked = true;
                    **v = Some(d);
                }
                Target::Range(v) => {
                    let new = match s.picking.take() {
                        Some(first) => {
                            resp.clicked = true;
                            DateRange::new(first, d)
                        }
                        None => {
                            s.picking = Some(d);
                            // The old band fades where it was; a new one starts here.
                            s.ghost = v.map(|v| (v.start.to_unix_days() as f32, v.end.to_unix_days() as f32 + 1.0));
                            ui.set_animation(id.with("ghost"), 1.0);
                            let n = d.to_unix_days() as f32;
                            ui.set_animation(id.with("band-a"), n);
                            ui.set_animation(id.with("band-b"), n + 1.0);
                            DateRange::new(d, d)
                        }
                    };
                    resp.changed = **v != Some(new);
                    **v = Some(new);
                }
            }
            s.seen = match &target {
                Target::Day(v) => **v,
                Target::Range(v) => v.map(|v| v.start),
            };
            ui.request_repaint();
        }
        let mut about = Semantics::new(Role::Table, if range_mode { words.dates.choose_range } else { words.dates.choose_date });
        about.value = value.map(|v| words.format_range(v));
        about.active = ui.state(id.with(["days", "months", "years"][s.level.min(2) as usize]).with("active"));
        ui.describe(grid, about);
        ui.set_state(id, Some(s));
        resp
    }

    /// Arrow keys and the like. Returns a day chosen with Enter or Space.
    fn keys(&self, ui: &mut Ui, s: &mut CalendarState, first_col: i32) -> Option<Date> {
        let before = s.cursor;
        let c = s.cursor;
        // Months and years are laid out in three columns.
        let move_by = |d: i32, m: i32| if s.level == 0 { c.add_days(d) } else { c.add_months(if s.level == 1 { m } else { m * 12 }) };
        let col = (c.weekday().index() as i32 - first_col).rem_euclid(7);
        let page = |n: i32| c.add_months(n * [1, 12, 12 * YEARS][s.level.min(2) as usize]);
        let mut used = false;
        for (mods, key, to) in [
            (Modifiers::NONE, Key::Left, move_by(-1, -1)),
            (Modifiers::NONE, Key::Right, move_by(1, 1)),
            (Modifiers::NONE, Key::Up, move_by(-7, -3)),
            (Modifiers::NONE, Key::Down, move_by(7, 3)),
            (Modifiers::NONE, Key::PageUp, page(-1)),
            (Modifiers::NONE, Key::PageDown, page(1)),
            (Modifiers::SHIFT, Key::PageUp, c.add_months(-12)),
            (Modifiers::SHIFT, Key::PageDown, c.add_months(12)),
            (Modifiers::NONE, Key::Home, move_by(-col, -(c.month() as i32 - 1) % 3)),
            (Modifiers::NONE, Key::End, move_by(6 - col, 2 - (c.month() as i32 - 1) % 3)),
        ] {
            if ui.consume_key(mods, key) {
                (s.cursor, used) = (to.clamp(self.min, self.max), true);
            }
        }
        if used {
            s.keyed = true;
            if s.cursor != before {
                s.month = s.cursor.month_number();
            }
        }
        if ui.consume_key(Modifiers::NONE, Key::Enter) || ui.consume_key(Modifiers::NONE, Key::Space) {
            s.keyed = true;
            if s.level > 0 {
                s.level -= 1;
            } else {
                return Some(s.cursor);
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn header(&self, ui: &mut Ui, s: &mut CalendarState, words: &Locale, today: Date, step: i32, (lo, hi): (i32, i32), level: f32) {
        let (id, k) = (ui.make_id("header"), row_scale(ui));
        let small = ui.rect_of(id).is_some_and(|r| r.w < 250.0 * k);
        ui.add(Node::new(id, Style::row().gap(2.0 * k)), |ui| {
            let title = match s.level {
                0 => words.fill(words.year_month, Date::first_of(s.month)),
                1 => words.fill(words.year, Date::first_of(s.month)),
                _ => {
                    let y = years_page(s.month / 12);
                    format!("{} – {}", y.max(1), (y + YEARS - 1).min(9999))
                }
            };
            if calendar_title(ui, title, s.month, level).clicked && s.level < 2 {
                s.level += 1;
            }
            ui.spacer();
            // Only offered when today is out of sight.
            let away = s.month != today.month_number() && self.reaches(today, today);
            let id = ui.make_id("today");
            let v = ui.animate_bool(id.with("away"), away, Spring::SMOOTH).clamp(0.0, 1.0);
            if v > 0.01 {
                let node = Node::new(id, Style::row().shrink(0.0)).opacity(v).inert(!away).offset(vec2(6.0 * k * (1.0 - v), 0.0));
                ui.add(node, |ui| {
                    let b = if small { Button::icon_only(icons::CALENDAR, words.dates.today) } else { Button::new(words.dates.today) };
                    if b.plain().small().show(ui).clicked {
                        (s.month, s.level, s.cursor) = (today.month_number(), 0, today);
                    }
                });
            }
            for (icon, name, d) in [(icons::CHEVRON_LEFT, words.dates.previous, -step), (icons::CHEVRON_RIGHT, words.dates.next, step)] {
                // A page of years counts as long as any of its years can be chosen.
                let page = |m: i32| if step > 12 { years_page(m.div_euclid(12)) } else { m.div_euclid(step) };
                let ok = if d < 0 { page(s.month) > page(lo) } else { page(s.month) < page(hi) };
                if Button::icon_only(icon, name).plain().small().enabled(ok).show(ui).clicked {
                    s.month = (s.month + d).clamp(lo, hi);
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn days(
        &self,
        ui: &mut Ui,
        id: Id,
        t: &Rc<Theme>,
        words: &Locale,
        s: &mut CalendarState,
        value: Option<DateRange>,
        today: Date,
        first_col: i32,
        range_mode: bool,
        focus_visible: bool,
    ) -> Option<Date> {
        // First cell of a page: the start of the week that contains the first.
        let origin = |month: i32| {
            let first = Date::first_of(month);
            first.to_unix_days() - (first.weekday().index() as i32 - first_col).rem_euclid(7)
        };
        let k = row_scale(ui);
        let gutter = if self.week_numbers { 26.0 * k } else { 0.0 };
        self.weekday_row(ui, t, words, first_col, gutter);
        let on_page = move |month: i32, d: Date| (d.month_number() == month).then(|| (d.to_unix_days() - origin(month)) as usize);

        // The band: both ends run along the weeks, in days.
        let grid = id.with("days");
        let hovered: Option<Date> = ui.state(grid.with("hovered"));
        let picking = s.picking.filter(|_| range_mode);
        let preview = picking.and_then(|p| hovered.map(|h| DateRange::new(p, h)));
        let band = if range_mode { preview.or(value) } else { None };
        let spring = Spring::new(0.30, 0.95);
        let ends = band.map(|b| {
            let (a, z) = (b.start.to_unix_days() as f32, b.end.to_unix_days() as f32 + 1.0);
            (ui.animate(id.with("band-a"), a, spring), ui.animate(id.with("band-b"), z, spring))
        });
        let ghost = ui.animate(id.with("ghost"), 0.0, Spring::new(0.22, 1.0)).clamp(0.0, 1.0);
        if ghost <= 0.0 {
            s.ghost = None;
        }
        let ghosts = s.ghost;
        let strength = lerp(0.20, 0.30, t.dark) * if picking.is_some() { 0.8 } else { 1.0 };
        let strength = ui.animate(id.with("band-strength"), strength, Spring::SMOOTH);
        let accent = t.accent;
        let stripes = move |month: i32| {
            let (d0, first) = (origin(month) as f32, Date::first_of(month));
            let lo = first.to_unix_days() as f32 - d0;
            let hi = lo + Date::days_in_month(first.year, first.month()) as f32;
            let cut = |(a, b): (f32, f32), k: f32| Stripe { a: (a - d0).max(lo), b: (b - d0).min(hi), color: accent.with_alpha(strength * k) };
            [ends.map(|e| cut(e, 1.0)), ghosts.map(|g| cut(g, ghost))].into_iter().flatten().filter(|s| s.b > s.a).collect()
        };
        let cells = |month: i32| {
            let d0 = origin(month);
            (0..42)
                .map(|i| {
                    let d = Date::from_unix_days(d0 + i);
                    // Before the first and after the last year the calendar has empty cells.
                    let real = d.to_unix_days() == d0 + i;
                    Cell {
                        text: if real { day_text(d.day()) } else { Arc::from("") },
                        name: if real { words.format_date(d) } else { String::new() },
                        faint: d.month_number() != month,
                        enabled: real && self.allows(d),
                        now: d == today,
                    }
                })
                .collect()
        };
        let selected = |month: i32| match (value, picking) {
            (_, Some(p)) => [on_page(month, p), None],
            (Some(v), _) if range_mode => [on_page(month, v.start), on_page(month, v.end)],
            (Some(v), _) => [on_page(month, v.start), None],
            _ => [None, None],
        };
        let cursor = (s.level == 0 && (focus_visible || s.keyed) && ui.has_focus(id.with("grid"))).then(|| on_page(s.month, s.cursor)).flatten();
        let month = s.month;
        let show = |ui: &mut Ui| {
            CellGrid {
                id: grid,
                cols: 7,
                rows: 6,
                cell_h: DAY_H * k,
                wide: false,
                key: month,
                cells: &cells,
                stripes: &stripes,
                selected: &selected,
                tentative: picking.is_some(),
                cursor,
                font: t.body.clone(),
            }
            .show(ui)
        };
        let picked = if self.week_numbers {
            ui.add(Node::new(id.with("weeks-row"), Style::row().align(Align::Start)), |ui| {
                self.week_column(ui, t, id, month, origin, gutter);
                ui.add(Node::new(id.with("days-box"), Style::column().grow(1.0)), show)
            })
        } else {
            show(ui)
        };
        let date = |i: usize| Date::from_unix_days(origin(month) + i as i32);
        let now = picked.hovered.map(date);
        if now != hovered {
            ui.set_state(grid.with("hovered"), now);
            ui.request_repaint();
        }
        if picked.clicked.is_some() {
            s.keyed = false;
        }
        picked.clicked.map(date)
    }

    fn weekday_row(&self, ui: &mut Ui, t: &Rc<Theme>, words: &Locale, first_col: i32, gutter: f32) {
        let names = words.weekdays_short;
        let (font, color) = (t.caption.clone().weight(500), t.text_tertiary);
        let week = (gutter > 0.0).then_some(words.dates.week);
        let (id, k) = (ui.make_id("weekdays"), row_scale(ui));
        ui.leaf(Node::new(id, Style::row().height(24.0 * k).shrink(0.0)).paint(move |p, r| {
            if let Some(w) = week {
                p.text_centered(&TextSpec::new(w, font.clone().size(10.5 * k)), rect(r.x, r.y, gutter, r.h), color.fade(0.8));
            }
            let w = (r.w - gutter) / 7.0;
            for i in 0..7 {
                let name = names[(first_col as usize + i) % 7];
                p.text_centered(&TextSpec::new(name, font.clone()), rect(r.x + gutter + i as f32 * w, r.y, w, r.h), color);
            }
        }));
    }

    /// Numbers of the weeks, moving in step with the pages.
    fn week_column(&self, ui: &mut Ui, t: &Rc<Theme>, id: Id, month: i32, origin: impl Fn(i32) -> i32, w: f32) {
        let (pos, shown) = turn_to(ui, id.with("weeks"), month);
        // The Thursday decides which week a row belongs to.
        let pages: Vec<(f32, [u32; 6])> = shown
            .iter()
            .map(|(slot, m)| (*slot as f32 - pos, std::array::from_fn(|i| Date::from_unix_days(origin(*m) + i as i32 * 7 + 3).iso_week())))
            .collect();
        let k = row_scale(ui);
        let (font, color, line, day_h) = (t.caption.clone().size(10.5 * k), t.text_tertiary, t.separator, DAY_H * k);
        ui.leaf(Node::new(id.with("weeks"), Style::row().size(w, day_h * 6.0).shrink(0.0)).paint(move |p, r| {
            for (off, weeks) in &pages {
                let c = color.fade((1.0 - off.abs() * 2.0).max(0.0) * 0.9);
                for (i, n) in weeks.iter().enumerate() {
                    p.text_centered(&TextSpec::new(n.to_string(), font.clone()), rect(r.x + off * 14.0 * k, r.y + i as f32 * day_h, r.w - 4.0 * k, day_h), c);
                }
            }
            p.rect(rect(r.right() - 2.0 * k, r.y + 8.0 * k, 1.0 / p.scale_factor(), r.h - 16.0 * k), 0.0, line);
        }));
    }

    #[allow(clippy::too_many_arguments)]
    fn months(&self, ui: &mut Ui, id: Id, t: &Rc<Theme>, words: &Locale, s: &mut CalendarState, value: Option<DateRange>, today: Date, focus_visible: bool) {
        let cells = |year: i32| {
            (0..12)
                .map(|i| {
                    let first = Date::first_of(year * 12 + i);
                    Cell {
                        text: words.months_short[i as usize].into(),
                        name: words.fill(words.year_month, first),
                        faint: false,
                        enabled: self.reaches(first, first.add_months(1).add_days(-1).max(first)),
                        now: today.month_number() == year * 12 + i,
                    }
                })
                .collect()
        };
        let selected = |year: i32| [value.map(|v| v.start).filter(|d| d.year == year).map(|d| d.month as usize - 1), None];
        let cursor = (s.level == 1 && (focus_visible || s.keyed) && ui.has_focus(id.with("grid"))).then_some(s.cursor.month as usize - 1);
        let picked = self.coarse(ui, id.with("months"), t, s.month.div_euclid(12), &cells, &selected, cursor);
        if let Some(i) = picked.clicked {
            s.month = s.month.div_euclid(12) * 12 + i as i32;
            s.cursor = Date::nearest(s.month.div_euclid(12), i as u32 + 1, s.cursor.day()).clamp(self.min, self.max);
            (s.level, s.keyed) = (0, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn years(&self, ui: &mut Ui, id: Id, t: &Rc<Theme>, s: &mut CalendarState, value: Option<DateRange>, today: Date, focus_visible: bool) {
        let cells = |page: i32| {
            (0..YEARS)
                .map(|i| {
                    let y = page + i;
                    let real = (1..=9999).contains(&y);
                    Cell {
                        text: if real { y.to_string().into() } else { Arc::from("") },
                        name: if real { y.to_string() } else { String::new() },
                        faint: false,
                        enabled: real && self.reaches(Date::nearest(y, 1, 1), Date::nearest(y, 12, 31)),
                        now: today.year == y,
                    }
                })
                .collect()
        };
        let index = |page: i32, y: i32| (years_page(y) == page).then(|| (y - page) as usize);
        let selected = |page: i32| [value.and_then(|v| index(page, v.start.year)), None];
        let page = years_page(s.month.div_euclid(12));
        let cursor = (s.level == 2 && (focus_visible || s.keyed) && ui.has_focus(id.with("grid"))).then(|| index(page, s.cursor.year)).flatten();
        let picked = self.coarse(ui, id.with("years"), t, page, &cells, &selected, cursor);
        if let Some(i) = picked.clicked {
            let y = page + i as i32;
            s.month = (y * 12 + s.month.rem_euclid(12)).clamp(self.min.month_number(), self.max.month_number());
            s.cursor = Date::nearest(y, s.cursor.month(), s.cursor.day()).clamp(self.min, self.max);
            (s.level, s.keyed) = (1, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn coarse(
        &self,
        ui: &mut Ui,
        id: Id,
        t: &Rc<Theme>,
        key: i32,
        cells: &dyn Fn(i32) -> Vec<Cell>,
        selected: &dyn Fn(i32) -> [Option<usize>; 2],
        cursor: Option<usize>,
    ) -> Picked {
        let k = row_scale(ui);
        CellGrid {
            id,
            cols: 3,
            rows: 4,
            cell_h: (24.0 + DAY_H * 6.0) * k / 4.0,
            wide: true,
            key,
            cells,
            stripes: &|_| Vec::new(),
            selected,
            tentative: false,
            cursor,
            font: t.body.clone().size(15.0 * k),
        }
        .show(ui)
    }
}

/// First year of the page of the year view that contains `year`.
fn years_page(year: i32) -> i32 {
    year.div_euclid(YEARS) * YEARS
}

/// "1" to "31" without allocating every frame.
fn day_text(d: u32) -> Arc<str> {
    static DAYS: OnceLock<Vec<Arc<str>>> = OnceLock::new();
    DAYS.get_or_init(|| (0..32).map(|i| i.to_string().into()).collect())[(d as usize).min(31)].clone()
}

#[derive(Clone)]
struct TitleState {
    now: Arc<str>,
    old: Arc<str>,
    month: i32,
    /// Which way the pages turned: -1, 0 or 1.
    dir: f32,
}

/// Title of a calendar: a quiet button whose text slides along with the pages.
fn calendar_title(ui: &mut Ui, title: String, month: i32, level: f32) -> Response {
    let id = ui.make_id("title");
    let (t, k) = (ui.theme(), row_scale(ui));
    let resp = ui.interact(id, Sense::CLICK);
    ui.describe(id, Semantics::new(Role::Button, title.as_str()).expanded(level > 0.5));
    if resp.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &resp);
    // The old text leaves on one side while the new one comes in on the other.
    let mut s = ui.state::<Option<TitleState>>(id).unwrap_or_else(|| {
        let now: Arc<str> = title.as_str().into();
        TitleState { old: now.clone(), now, month, dir: 0.0 }
    });
    if *s.now != *title {
        s.dir = (month - s.month).signum() as f32;
        s.old = std::mem::replace(&mut s.now, title.into());
        ui.set_animation(id.with("swap"), 0.0);
    }
    s.month = month;
    ui.set_state(id, Some(s.clone()));
    let v = ui.animate_from(id.with("swap"), 1.0, 1.0, Spring::new(0.36, 0.95)).clamp(0.0, 1.0);
    let spec = |s: &Arc<str>| TextSpec::new(s.clone(), t.title3.clone().size(16.0 * k)).ellipsis();
    let (new, old, shift) = (spec(&s.now), spec(&s.old), 16.0 * k * s.dir);
    let (text, faint, fill, ring) = (t.text, t.text_secondary, t.fill_hover, resp.focus_visible.then_some(t.focus));
    // Pulled out by its padding, so that the text lines up with the days.
    let style = Style::row().height(30.0 * k).gap(5.0 * k).padding((8.0 * k, 0.0)).margin((-6.0 * k, 0.0, 0.0, 0.0)).shrink(1.0);
    let node = Node::new(id, style).scale(m.scale).paint(move |p, r| {
        p.rect(r, Radii::PILL, fill.fade(m.hover));
        if let Some(c) = ring {
            focus_ring(p, r, Radii::PILL, c);
        }
    });
    ui.add(node, |ui| {
        let text_id = ui.make_id("text");
        let s = new.clone();
        ui.leaf(Node::new(text_id, Style::row().shrink(1.0).min_width(0.0)).measure_text(new).paint(move |p, r| {
            for (s, a, x, w) in [(&old, 1.0 - v * 2.2, -shift * v, None), (&s, v, shift * (1.0 - v), Some(r.w + 0.5))] {
                if a > 0.01 {
                    let l = p.layout_text(s, w);
                    p.text(&l, vec2(r.x + x, r.center().y - l.size.y * 0.5), text.fade(a.min(1.0)));
                }
            }
        }));
        let turn = std::f32::consts::FRAC_PI_2 * level.clamp(0.0, 1.0);
        let id = ui.make_id("chevron");
        ui.leaf(Node::new(id, Style::row().size(13.0 * k, 13.0 * k).shrink(0.0)).paint(move |p, r| p.icon_rotated(icons::CHEVRON_RIGHT, r, faint, turn)));
    });
    resp
}

// --- Date picker -------------------------------------------------------------

/// A field that shows a date and opens a [`Calendar`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, birthday: &mut Option<Date>, trip: &mut Option<DateRange>) {
/// ui.date_picker("Birthday", birthday);
/// DatePicker::new("Trip").calendar(Calendar::new().min(Date::today())).show_range(ui, trip);
/// # }
/// ```
pub struct DatePicker {
    label: Arc<str>,
    placeholder: Option<Arc<str>>,
    calendar: Calendar,
    clearable: bool,
    note: Note,
    size: ControlSize,
    radius: Option<f32>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(DatePicker);

impl DatePicker {
    /// The label is for assistive technology; it is not shown.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        DatePicker {
            label: label.into(),
            placeholder: None,
            calendar: Calendar::new(),
            clearable: true,
            note: Note::default(),
            size: ControlSize::Medium,
            radius: None,
            enabled: true,
            id: None,
            style: Style::row().gap(9.0).padding((11.0, 0.0, 6.0, 0.0)).width(230.0).max_width(Len::FULL).designed(),
        }
    }
    /// Shown while nothing is chosen.
    pub fn placeholder(mut self, t: impl Into<Arc<str>>) -> Self {
        self.placeholder = Some(t.into());
        self
    }
    /// Limits, week numbers and so on.
    pub fn calendar(mut self, c: Calendar) -> Self {
        self.calendar = c;
        self
    }
    /// Whether the user may remove the date again. They may by default.
    pub fn clearable(mut self, on: bool) -> Self {
        self.clearable = on;
        self
    }
    /// An explanation below the field.
    pub fn help(mut self, text: impl Into<Arc<str>>) -> Self {
        self.note.help = Some(text.into());
        self
    }
    /// What is wrong with the date, in place of the help.
    pub fn error(mut self, text: Option<impl Into<Arc<str>>>) -> Self {
        self.note.error = text.map(Into::into);
        self
    }
    /// Height and text size of the field.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    /// For tight places.
    pub fn small(self) -> Self {
        self.control_size(ControlSize::Small)
    }
    /// For the main field of a view.
    pub fn large(self) -> Self {
        self.control_size(ControlSize::Large)
    }
    /// Corner radius; by default it follows the height.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show(mut self, ui: &mut Ui, value: &mut Option<Date>) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        self.build(ui, Target::Day(value))
    }
    /// Choose a period.
    pub fn show_range(mut self, ui: &mut Ui, value: &mut Option<DateRange>) -> Response {
        crate::widgets::dressed!(self, ui, show_range(value));
        self.build(ui, Target::Range(value))
    }

    fn build(self, ui: &mut Ui, mut target: Target) -> Response {
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).build(ui, target));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("date-picker", &self.label)));
        let (t, k) = (ui.theme(), row_scale(ui));
        let words = self.calendar.locale.unwrap_or_else(|| ui.locale());
        let mut resp = ui.interact(id, Sense::CLICK);
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let text = match &target {
            Target::Day(d) => d.map(|d| words.format_date(d)),
            Target::Range(Some(r)) if ui.rect_of(id).is_some_and(|b| b.w < 250.0 * k) && r.start != r.end => {
                Some(format!("{} – {}", words.fill(words.month_day, r.start), words.fill(words.month_day, r.end)))
            }
            Target::Range(r) => r.map(|r| words.format_range(r)),
        };
        let hint = self.placeholder.clone().unwrap_or_else(|| match &target {
            Target::Day(_) => words.dates.choose_date.into(),
            Target::Range(_) => words.dates.choose_range.into(),
        });
        let mut open: bool = ui.state(id);
        let calendar = id.with("calendar");
        if resp.clicked {
            open = !open;
            if open {
                // Start at the chosen date, not where the user looked last time.
                ui.set_state(calendar, None::<CalendarState>);
                ui.focus(calendar.with("grid"));
            }
        }
        let mut s = Semantics::new(Role::ComboBox, &*self.label).expanded(open);
        s.value = text.clone();
        ui.describe(id, s);

        let m = PressMotion::new(ui, &resp);
        let o = ui.animate_bool(id.with("open"), open, Spring::SMOOTH).clamp(0.0, 1.0);
        let (h, _, text_size, icon_size) = self.size.metrics(&t);
        let font = TextStyle { size: t.body.size * (text_size / ControlSize::Medium.metrics(&t).2), ..t.body.clone() };
        let bad = self.note.bad(ui, id);
        let radius = self.radius.unwrap_or((t.radius_sm + 4.0 * k) * (h / t.control_height)).clamp(0.0, h * 0.5);
        let (well, edge) = (t.well.lerp(t.fill_hover, 0.5 * m.hover), t.outline.lerp(t.focus, o).lerp(t.danger, bad));
        let wide = o.max(bad);
        let ring = resp.focus_visible.then_some(t.focus);
        let draw = move |p: &mut Painter, r: Rect| {
            p.rect(r, radius, well);
            p.stroke(r, radius, lerp(1.0 / p.scale_factor(), 1.5, wide), edge);
            if let Some(c) = ring {
                focus_ring(p, r, radius, c);
            }
        };
        let chosen = text.is_some();
        let mut clear = false;
        self.note.show(ui, id, self.style.scaled(k), false, |ui, style| ui.add(Node::new(id, style.height(h)).scale(m.scale).paint(draw), |ui| {
            icon_node(ui, icons::CALENDAR, icon_size, t.text_secondary.lerp(t.focus, o));
            let text_id = ui.make_id("text");
            let spec = TextSpec::new(text.map_or(hint, Into::into), font).ellipsis();
            ui.text_node(text_id, Style::row().grow(1.0), spec, if chosen { t.text } else { t.text_tertiary });
            let show = chosen && self.clearable;
            let v = ui.animate_bool(id.with("clear"), show, Spring::SMOOTH).clamp(0.0, 1.0);
            if v > 0.01 {
                let clear_id = id.with("clear-button");
                let r = ui.interact(clear_id, Sense::TAP);
                ui.describe(clear_id, Semantics::new(Role::Button, words.dates.clear));
                clear = r.clicked && show;
                let h = ui.animate_bool(clear_id.with("hover"), r.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
                let (fill, c) = (t.fill_hover, t.text_secondary.lerp(t.text, h));
                ui.leaf(Node::new(clear_id, Style::row().size(24.0 * k, 24.0 * k).shrink(0.0)).opacity(v * (0.55 + 0.45 * h)).paint(move |p, r| {
                    p.circle(r.center(), 10.0 * k, fill.fade(h));
                    p.icon(icons::CLOSE, r.centered_square(13.0 * k), c);
                }));
            }
            clear |= show && resp.focused && [Key::Delete, Key::Backspace].into_iter().any(|k| ui.consume_key(Modifiers::NONE, k));
        }));
        if clear {
            match &mut target {
                Target::Day(d) => **d = None,
                Target::Range(r) => **r = None,
            }
            (resp.changed, open) = (true, false);
        }

        let mut done = false;
        let cal = self.calendar.id(calendar);
        Popover::new(&resp).side(Side::Bottom).align_to(0.0).distance(8.0 * k).padding(14.0 * k).show(ui, &mut open, |ui| {
            let r = cal.build(ui, target);
            resp.changed |= r.changed;
            done = r.clicked;
        });
        if done {
            open = false;
            ui.focus(id);
        }
        ui.set_state(id, open);
        resp
    }
}

// --- Time picker -------------------------------------------------------------

/// Hours and minutes on wheels that turn under a lens and snap to the numbers.
///
/// Drag or flick a wheel, use the mouse wheel, click a number, or press the arrow keys.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, alarm: &mut TimeOfDay) {
/// TimePicker::new().minute_step(5).show(ui, alarm);
/// # }
/// ```
pub struct TimePicker {
    minute_step: u32,
    hour12: Option<bool>,
    locale: Option<Locale>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(TimePicker);

impl Default for TimePicker {
    fn default() -> Self {
        TimePicker::new()
    }
}

/// Height of a number on a wheel, and how many are visible.
const ROW: f32 = 34.0;
const ROWS: f32 = 5.0;

impl TimePicker {
    pub fn new() -> Self {
        TimePicker {
            minute_step: 1,
            hour12: None,
            locale: None,
            enabled: true,
            id: None,
            style: Style::stack().height(ROW * ROWS).width(216.0).max_width(Len::FULL).designed(),
        }
    }
    /// Offer only every n-th minute. A value in between stays until the user turns the wheel.
    pub fn minute_step(mut self, n: u32) -> Self {
        self.minute_step = n.clamp(1, 60);
        self
    }
    /// 1 to 12 with a wheel for the half of the day. The locale decides unless you do.
    pub fn hour12(mut self, on: bool) -> Self {
        self.hour12 = Some(on);
        self
    }
    pub fn locale(mut self, l: Locale) -> Self {
        self.locale = Some(l);
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show(mut self, ui: &mut Ui, value: &mut TimeOfDay) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, value));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("time-picker"));
        let (t, k) = (ui.theme(), row_scale(ui));
        let words = self.locale.unwrap_or_else(|| ui.locale());
        let half = self.hour12.unwrap_or(words.hour12);
        let mut resp = ui.interact(id, Sense::HOVER);
        let before = *value;
        let (hour, minute) = (value.hour(), value.minute());
        let pm = hour >= 12;
        ui.add(Node::new(id, self.style.scaled(k)), |ui| {
            ui.add(Node::new(id.with("wheels"), Style::row().padding((8.0 * k, 0.0))), |ui| {
                let ids = [id.with("hours"), id.with("minutes"), id.with("half")];
                let hours: Vec<Arc<str>> = if half {
                    (0..12).map(|h| Arc::from(((h + 11) % 12 + 1).to_string())).collect()
                } else {
                    (0..24).map(|h| Arc::from(format!("{h:02}"))).collect()
                };
                let count = hours.len() as u32;
                if let Some((h, rounds)) = (Wheel { id: ids[0], label: words.dates.hour, items: hours, endless: true, beside: [None, Some(ids[1])] }).show(ui, (hour % count) as usize) {
                    // Turning past 12 goes on into the other half of the day.
                    let pm = pm != (rounds % 2 != 0);
                    *value = TimeOfDay::new(h as u32 + if half && pm { 12 } else { 0 }, minute);
                }
                let step = self.minute_step;
                let minutes: Vec<Arc<str>> = (0..60).step_by(step as usize).map(|m| Arc::from(format!("{m:02}"))).collect();
                let last = minutes.len() - 1;
                let at = ((minute + step / 2) / step) as usize;
                let beside = [Some(ids[0]), half.then_some(ids[2])];
                if let Some((m, _)) = (Wheel { id: ids[1], label: words.dates.minute, items: minutes, endless: true, beside }).show(ui, at.min(last)) {
                    *value = TimeOfDay::new(value.hour(), m as u32 * step);
                }
                if half {
                    let items = vec![words.dates.am.into(), words.dates.pm.into()];
                    if let Some((h, _)) = (Wheel { id: ids[2], label: words.dates.am, items, endless: false, beside: [Some(ids[1]), None] }).show(ui, pm as usize) {
                        *value = TimeOfDay::new(value.hour() % 12 + 12 * h as u32, value.minute());
                    }
                }
            });
            // The lens lies on the numbers and bends them at its rim.
            let lens = Glass {
                blur: 0.0,
                refraction: 15.0 * k,
                bezel: 13.0 * k,
                dispersion: 0.5,
                tint: Color::white(lerp(0.12, 0.08, t.dark)),
                legibility: 0.0,
                brightness: 0.0,
                ..t.glass_control
            }
            .see_through();
            let (font, color) = (t.title3.clone().size(20.0 * k), t.text_secondary);
            let columns = if half { 3.0 } else { 2.0 };
            ui.leaf(Node::new(id.with("lens"), Style::row()).raised().paint(move |p, r| {
                p.glass(Rect::from_center_size(r.center(), vec2(r.w, (ROW + 4.0) * k)), 13.0 * k, &lens, GlassState::default());
                let x = r.x + 8.0 * k + (r.w - 16.0 * k) / columns;
                p.text_centered(&TextSpec::new(":", font), Rect::from_center_size(vec2(x, r.center().y - 1.5 * k), vec2(20.0 * k, 30.0 * k)), color);
            }));
        });
        ui.describe(id, Semantics::new(Role::Group, value.to_string()));
        resp.changed = *value != before;
        resp
    }
}

#[derive(Clone, Copy, Default)]
struct WheelState {
    known: bool,
    /// Turns count on, so that 59 is followed by 60 and not by 0.
    target: i32,
    at: f32,
    /// Rows per second while it is dragged.
    speed: f32,
    /// Mouse wheel movement that was not enough for a whole row.
    rest: f32,
}

/// One column of a [`TimePicker`].
struct Wheel {
    id: Id,
    label: &'static str,
    items: Vec<Arc<str>>,
    /// The first item follows the last one.
    endless: bool,
    /// Wheels to the left and right, for the arrow keys.
    beside: [Option<Id>; 2],
}

impl Wheel {
    /// Returns the new index if the user changed it, and how often that went past the end.
    fn show(self, ui: &mut Ui, index: usize) -> Option<(usize, i32)> {
        let id = self.id;
        let t = ui.theme();
        let k = row_scale(ui);
        let row = ROW * k;
        let resp = ui.interact(id, Sense::CLICK | Sense::DRAG);
        let n = self.items.len().max(1) as i32;
        let endless = self.endless;
        let item = move |v: i32| if endless { v.rem_euclid(n) } else { v.clamp(0, n - 1) };
        let limit = move |v: i32| if endless { v } else { v.clamp(0, n - 1) };
        let mut s: WheelState = ui.state(id);
        let index = index.min(n as usize - 1) as i32;
        if !s.known {
            s = WheelState { known: true, target: index, at: index as f32, ..s };
        } else if item(s.target) != index && !resp.dragged {
            // Changed by the app: take the short way round.
            let d = index - item(s.target);
            s.target += if endless && d.abs() > n / 2 { d - d.signum() * n } else { d };
        }
        let pos = id.with("at");
        let before = s.target;

        let wheel = ui.wheel_at_rest(id);
        // At its end the page goes on.
        if (wheel > 0.0 && (endless || s.target > 0)) || (wheel < 0.0 && (endless || s.target < n - 1)) {
            ui.take_wheel(true, true);
            // A notch is 60 pixels and turns by one; touch pads add up smaller steps.
            s.rest += wheel / 60.0;
            let whole = s.rest.trunc();
            s.rest -= whole;
            s.target = limit(s.target - whole as i32);
        }
        if resp.clicked && let Some(p) = resp.pointer {
            s.target = limit(s.target + unbend((p.y - resp.rect.center().y) / row).round() as i32);
        }
        if resp.focused {
            for (key, d) in [(Key::Up, -1), (Key::Down, 1), (Key::PageUp, -5), (Key::PageDown, 5)] {
                if ui.consume_key(Modifiers::NONE, key) {
                    s.target = limit(s.target + d);
                }
            }
            for (key, to) in [(Key::Left, self.beside[0]), (Key::Right, self.beside[1])] {
                if let Some(to) = to.filter(|_| ui.consume_key(Modifiers::NONE, key)) {
                    ui.focus(to);
                }
            }
        }
        if resp.hovered {
            ui.set_cursor(if resp.dragged { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        if resp.dragged || resp.drag_stopped {
            let d = -resp.drag_delta.y / row;
            s.at += d;
            if !endless {
                s.at = s.at.clamp(-0.4, n as f32 - 0.6);
            }
            s.speed = lerp(s.speed, (d / ui.dt().max(1.0 / 240.0)).clamp(-60.0, 60.0), 0.45);
            ui.set_animation(pos, s.at);
            s.target = limit(s.at.round() as i32);
            if resp.drag_stopped {
                // Roll on for a while and stop at a number.
                s.target = limit((s.at + s.speed * 0.22).round() as i32);
                ui.impulse(pos, s.speed);
                s.speed = 0.0;
            } else {
                // Keep measuring while the pointer rests.
                ui.request_repaint();
            }
        }
        if !resp.dragged {
            s.at = ui.animate(pos, s.target as f32, Spring::new(0.40, 0.80));
        }
        ui.set_state(id, s);
        let now = item(s.target);
        ui.describe(id, Semantics::new(Role::Slider, self.label).value(&*self.items[now as usize]));

        let (at, items, font) = (s.at, self.items, t.title3.clone().weight(550).size(21.0 * k));
        let (text, faint) = (t.text, t.text_secondary);
        let ring = resp.focus_visible.then_some(t.focus);
        let node = Node::new(id, Style::row().grow(1.0).height(row * ROWS)).clip(0.0).clip_fade(Edges::xy(0.0, 30.0 * k));
        ui.add(node, |ui| {
            ui.leaf(Node::new(id.with("numbers"), Style::row().fill()).paint(move |p, r| {
                for v in (at - 3.4).ceil() as i32..=(at + 3.4).floor() as i32 {
                    if !endless && !(0..n).contains(&v) {
                        continue;
                    }
                    // Numbers lie on a cylinder and turn away from the viewer.
                    let angle = (v as f32 - at) * BEND;
                    if angle.abs() > 1.45 {
                        continue;
                    }
                    let c = r.center() + vec2(0.0, angle.sin() / BEND * row);
                    let near = (1.0 - (v as f32 - at).abs()).clamp(0.0, 1.0);
                    let l = p.layout_text(&TextSpec::new(items[item(v) as usize].clone(), font.clone()).ellipsis(), Some(r.w));
                    let color = faint.lerp(text, near).fade(angle.cos().powi(2));
                    p.with_scale(c, 0.55 + 0.35 * angle.cos() + 0.10 * near, |p| p.text(&l, c - l.size * 0.5, color));
                }
                if let Some(c) = ring {
                    focus_ring(p, Rect::from_center_size(r.center(), vec2(r.w - 12.0 * k, row - 8.0 * k)), 8.0 * k, c);
                }
            }));
        });
        (s.target != before && now != index).then_some((now as usize, s.target.div_euclid(n) - before.div_euclid(n)))
    }
}

/// How far each number is turned away from the one before it, in radians.
const BEND: f32 = 0.42;

/// Rows from the middle for a distance on the screen, also in rows.
fn unbend(y: f32) -> f32 {
    (y * BEND).clamp(-1.0, 1.0).asin() / BEND
}

impl Ui {
    /// A calendar for choosing one day.
    pub fn calendar(&mut self, value: &mut Option<Date>) -> Response {
        Calendar::new().show(self, value)
    }
    /// A field that opens a calendar.
    pub fn date_picker(&mut self, label: impl Into<Arc<str>>, value: &mut Option<Date>) -> Response {
        DatePicker::new(label).show(self, value)
    }
    /// Wheels for hours and minutes.
    pub fn time_picker(&mut self, value: &mut TimeOfDay) -> Response {
        TimePicker::new().show(self, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    #[test]
    fn days_and_dates_agree() {
        assert_eq!(d("1970-01-01").to_unix_days(), 0);
        assert_eq!(d("2000-03-01").to_unix_days(), 11_017);
        assert_eq!(Date::MIN.to_unix_days(), -719_162);
        assert_eq!(Date::MAX.to_unix_days(), 2_932_896);
        let mut at = d("1896-12-30");
        for n in at.to_unix_days()..at.to_unix_days() + 150_000 {
            assert_eq!((at.to_unix_days(), Date::from_unix_days(n)), (n, at));
            let next = if at.day() < Date::days_in_month(at.year(), at.month()) {
                Date::new(at.year(), at.month(), at.day() + 1)
            } else if at.month() < 12 {
                Date::new(at.year(), at.month() + 1, 1)
            } else {
                Date::new(at.year() + 1, 1, 1)
            };
            at = next.unwrap();
        }
    }

    #[test]
    fn arithmetic_stops_at_the_ends() {
        assert_eq!(Date::MAX.add_days(1), Date::MAX);
        assert_eq!(Date::MIN.add_days(i32::MIN), Date::MIN);
        assert_eq!(Date::MAX.add_months(i32::MAX), d("9999-12-31"));
        assert_eq!(Date::MIN.add_months(-1), Date::MIN);
        assert_eq!(d("2024-01-31").add_months(1), d("2024-02-29"));
        assert_eq!(d("2024-03-31").add_months(-13), d("2023-02-28"));
        assert_eq!(Date::nearest(2023, 99, 0), d("2023-12-01"));
    }

    #[test]
    fn weekdays_and_weeks() {
        assert_eq!(d("2026-12-23").weekday(), Weekday::Wednesday);
        assert_eq!(d("2000-01-01").weekday(), Weekday::Saturday);
        for (day, week) in [("2026-12-23", 52), ("2026-12-31", 53), ("2027-01-01", 53), ("2027-01-04", 1), ("2024-12-30", 1), ("2023-01-01", 52)] {
            assert_eq!(d(day).iso_week(), week, "{day}");
        }
    }

    #[test]
    fn nonsense_is_not_a_date() {
        for s in ["", "2023-02-29", "2023-13-01", "0-1-1", "10000-01-01", "2023-01-01-01", "a-b-c", "2023-01"] {
            assert!(Date::parse(s).is_none(), "{s}");
        }
        assert_eq!(DateRange::new(d("2024-03-01"), d("2024-02-28")).days(), 3);
    }

    fn unix(day: &str, hour: i64) -> i64 {
        d(day).to_unix_days() as i64 * 86_400 + hour * 3600
    }

    #[test]
    fn summer_time_rules() {
        let berlin = "CET-1CEST,M3.5.0,M10.5.0/3";
        for (day, hour, want) in [("2026-01-10", 0, 1), ("2026-03-29", 0, 1), ("2026-03-29", 1, 2), ("2026-10-25", 0, 2), ("2026-10-25", 1, 1)] {
            assert_eq!(zone_rule_offset(berlin, unix(day, hour)), Some(want * 3600), "{day} {hour}");
        }
        // The south has its summer at the turn of the year.
        let sydney = "AEST-10AEDT,M10.1.0,M4.1.0/3";
        assert_eq!(zone_rule_offset(sydney, unix("2026-01-10", 0)), Some(11 * 3600));
        assert_eq!(zone_rule_offset(sydney, unix("2026-06-10", 0)), Some(10 * 3600));
        assert_eq!(zone_rule_offset("CST-8", 0), Some(8 * 3600));
        assert_eq!(zone_rule_offset("<+0530>-5:30", 0), Some(19_800));
        for bad in ["", "X", "CET", "CET-1CEST", "CET-1CEST,M3.5.0", "CET-1CEST,x,y", "CET-1CEST,M99.5.0,M10.5.0"] {
            assert_eq!(zone_rule_offset(bad, 0), None, "{bad}");
        }
    }

    #[test]
    fn zone_files() {
        // Two kinds of time, one change at 1000, and a rule for later.
        let header = |times: u32| {
            let mut h = b"TZif2".to_vec();
            h.extend([0; 15]);
            for n in [0, 0, 0, times, 2, 8] {
                h.extend(u32::to_be_bytes(n));
            }
            h
        };
        let kinds = |out: &mut Vec<u8>| {
            for off in [3600i32, 7200] {
                out.extend(off.to_be_bytes());
                out.extend([0, 0]);
            }
            out.extend(b"AAA\0BBB\0");
        };
        let mut f = header(0);
        kinds(&mut f);
        f.extend(header(1));
        f.extend(1000i64.to_be_bytes());
        f.push(1);
        kinds(&mut f);
        let plain = f.clone();
        f.extend(b"\nCST-8\n");
        assert_eq!(zone_file_offset(&f, 999), Some(3600));
        assert_eq!(zone_file_offset(&f, 1000), Some(8 * 3600));
        assert_eq!(zone_file_offset(&plain, 1000), Some(7200));
        for cut in 0..plain.len() {
            zone_file_offset(&plain[..cut], 1000);
        }
        assert_eq!(zone_file_offset(b"nonsense", 0), None);
    }

    #[test]
    fn today_is_close_to_utc() {
        let utc = Date::at_offset(0).to_unix_days();
        assert!((Date::today().to_unix_days() - utc).abs() <= 1);
        assert!(local_offset(unix_now()).is_some(), "the time zone can be read on this computer");
    }

    #[test]
    fn dates_in_words() {
        let r = |a, b| DateRange::new(d(a), d(b));
        assert_eq!(Locale::ENGLISH.format_date(d("2026-12-03")), "December 3, 2026");
        assert_eq!(Locale::CHINESE.format_date(d("2026-12-03")), "2026年12月3日");
        assert_eq!(Locale::ENGLISH.format_range(r("2026-12-03", "2026-12-09")), "December 3 – December 9, 2026");
        assert_eq!(Locale::CHINESE.format_range(r("2026-12-03", "2026-12-09")), "2026年12月3日 – 12月9日");
        assert_eq!(Locale::CHINESE.format_range(r("2026-12-30", "2027-01-02")), "2026年12月30日 – 2027年1月2日");
    }
}
