//! What is allowed and what is not. Knows nothing about the interface or about any chat service:
//! hand it what happened and it answers what to do.
use std::collections::{HashMap, HashSet, VecDeque};

pub struct Message<'a> {
    pub text: &'a str,
    /// How sure a classifier is that the attached picture is indecent, 0 to 1.
    pub image: Option<f32>,
    /// Sent in a channel for adults.
    pub adult_channel: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Indecent {
    Word(String),
    Site(String),
    Image(f32),
}

pub struct AntiNsfw {
    pub on: bool,
    pub words: Vec<String>,
    pub sites: Vec<String>,
    pub check_images: bool,
    /// Pictures from this score on are removed.
    pub limit: f32,
    pub allow_adult_channels: bool,
    /// Index into [`AntiNsfw::ACTIONS`].
    pub action: usize,
}

impl Default for AntiNsfw {
    fn default() -> Self {
        let list = |s: &str| s.split(' ').map(String::from).collect();
        AntiNsfw {
            on: true,
            words: list("nsfw porn 色情 裸聊 约炮"),
            sites: list("pornhub.com xvideos.com"),
            check_images: true,
            limit: 0.7,
            allow_adult_channels: true,
            action: 1,
        }
    }
}

impl AntiNsfw {
    pub const ACTIONS: [&str; 3] = ["仅删除", "删除并警告", "删除并禁言 10 分钟"];

    /// Why this message has to go, or `None` if it may stay.
    pub fn check(&self, m: &Message) -> Option<Indecent> {
        if !self.on || (m.adult_channel && self.allow_adult_channels) {
            return None;
        }
        if let Some(site) = hosts(m.text).find_map(|h| self.sites.iter().find(|s| within(&h, s)).cloned()) {
            return Some(Indecent::Site(site));
        }
        let text = Plain::new(m.text);
        if let Some(word) = self.words.iter().find(|w| text.has(w)) {
            return Some(Indecent::Word(word.clone()));
        }
        m.image.filter(|s| self.check_images && *s >= self.limit).map(Indecent::Image)
    }
}

/// `m.example.com` belongs to `example.com`, `notexample.com` does not.
fn within(host: &str, site: &str) -> bool {
    let site = site.trim().trim_start_matches("www.").to_lowercase();
    !site.is_empty() && host.strip_suffix(site.as_str()).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn hosts(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| c.is_whitespace() || "<>()[]\"'，。（）".contains(c)).filter_map(|w| {
        let rest = w.split_once("://").map_or(w, |(_, r)| r);
        let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?;
        host.contains('.').then(|| host.trim_end_matches('.').to_lowercase())
    })
}

/// A text without the usual disguises: `Ｎ.S.F.W`, `p0rn`, `色 情`.
struct Plain {
    words: Vec<String>,
    joined: String,
}

fn plain_char(c: char) -> char {
    // Full width letters look the same as normal ones.
    let c = if ('！'..='～').contains(&c) { char::from_u32(c as u32 - 0xFEE0).unwrap_or(c) } else { c };
    match c.to_ascii_lowercase() {
        '0' => 'o',
        '1' | '!' => 'i',
        '3' => 'e',
        '4' | '@' => 'a',
        '5' | '$' => 's',
        c => c,
    }
}

impl Plain {
    fn new(text: &str) -> Plain {
        // Invisible characters inside of a word do not end it.
        let text: String = text.chars().filter(|c| !matches!(c, '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}' | '\u{AD}')).map(plain_char).collect();
        let mut words: Vec<String> = Vec::new();
        let mut spelled = String::new();
        for w in text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
            if w.len() == 1 {
                spelled.push_str(w);
            } else {
                words.extend((!spelled.is_empty()).then(|| std::mem::take(&mut spelled)));
                words.push(w.to_string());
            }
        }
        words.push(spelled);
        Plain { words, joined: text.chars().filter(|c| c.is_alphanumeric()).collect() }
    }
    fn has(&self, word: &str) -> bool {
        let word: String = word.chars().map(plain_char).filter(|c| c.is_alphanumeric()).collect();
        if word.is_empty() {
            false
        } else if word.is_ascii() {
            // Whole words only, or harmless ones that contain it would go as well.
            self.words.contains(&word)
        } else {
            self.joined.contains(&word)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    DeleteChannel,
    DeleteRole,
    Ban,
    Kick,
    AddBot,
}

impl Act {
    pub const ALL: [(Act, &str); 5] = [(Act::DeleteChannel, "删除频道"), (Act::DeleteRole, "删除身份组"), (Act::Ban, "封禁成员"), (Act::Kick, "踢出成员"), (Act::AddBot, "添加机器人")];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Fine,
    /// One too many: punish now.
    Stop,
    /// Was stopped before. Undo whatever still gets through.
    Blocked,
}

pub struct AntiNuke {
    pub on: bool,
    /// How often each of [`Act::ALL`] may happen within the window.
    pub limits: [i32; 5],
    pub window: f32,
    /// Index into [`AntiNuke::ACTIONS`].
    pub action: usize,
    pub trusted: Vec<String>,
    pub restore: bool,
    seen: HashMap<(String, Act), VecDeque<f64>>,
    stopped: HashSet<String>,
}

impl Default for AntiNuke {
    fn default() -> Self {
        AntiNuke { on: true, limits: [2, 2, 3, 3, 1], window: 10.0, action: 0, trusted: vec!["服主".into()], restore: true, seen: HashMap::new(), stopped: HashSet::new() }
    }
}

impl AntiNuke {
    pub const ACTIONS: [&str; 3] = ["收回全部权限", "踢出服务器", "封禁"];

    /// Somebody did something at this time, in seconds.
    pub fn record(&mut self, now: f64, who: &str, act: Act) -> Verdict {
        if !self.on || self.trusted.iter().any(|t| t.trim() == who) {
            return Verdict::Fine;
        }
        if self.stopped.contains(who) {
            return Verdict::Blocked;
        }
        let limit = Act::ALL.iter().position(|a| a.0 == act).map_or(0, |i| self.limits[i]).max(0) as usize;
        let times = self.seen.entry((who.to_string(), act)).or_default();
        times.push_back(now);
        while times.front().is_some_and(|t| now - t > self.window as f64) {
            times.pop_front();
        }
        if times.len() <= limit {
            return Verdict::Fine;
        }
        self.seen.retain(|(w, _), _| w != who);
        self.stopped.insert(who.to_string());
        Verdict::Stop
    }
    /// Give somebody a new start.
    pub fn forgive(&mut self, who: &str) {
        self.stopped.remove(who);
        self.seen.retain(|(w, _), _| w != who);
    }
}
