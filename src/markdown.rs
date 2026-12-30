//! Reads Markdown: the usual kind with tables, task lists and struck-through text. A text that
//! is still being written reads as well as it can, so an answer can be shown while it arrives.
//!
//! One thing differs from CommonMark on purpose. There, `**注意：**请` is not bold, because the
//! mark stands between punctuation and a letter. Chinese and Japanese do not put spaces between
//! words, so next to their characters a mark always counts.

use crate::text::TextAlign;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<Arc<str>>,
}

/// Text without its marks, and what they meant. Ranges are sorted and do not overlap.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Words {
    pub text: Arc<str>,
    pub looks: Vec<(Range<usize>, Look)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    Heading(u8, Words),
    Paragraph(Words),
    Code { lang: Arc<str>, text: Arc<str>, tokens: Vec<(Range<usize>, Token)> },
    Quote(Vec<Block>),
    List { start: Option<u64>, tight: bool, items: Vec<Item> },
    Table { align: Vec<TextAlign>, rows: Vec<Vec<Words>> },
    Picture { url: Arc<str>, alt: Arc<str> },
    Rule,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    /// For a list of tasks, whether it is done.
    pub done: Option<bool>,
    pub blocks: Vec<Block>,
}

struct Reader {
    /// A line break in the text is one on the screen.
    breaks: bool,
    /// Addresses that are written elsewhere: `[name]: https://…`
    named: HashMap<String, Arc<str>>,
}

pub(crate) fn parse(text: &str, breaks: bool) -> Vec<Block> {
    let lines: Vec<String> = text.lines().map(untab).collect();
    let mut r = Reader { breaks, named: HashMap::new() };
    let mut fence = None;
    let mut kept = Vec::with_capacity(lines.len());
    for l in &lines {
        // Not inside of code.
        match (&fence, fence_of(l)) {
            (None, Some(f)) => fence = Some(f),
            (Some(f), Some(g)) if g.0 == f.0 && g.1 >= f.1 && g.2.is_empty() => fence = None,
            _ => {}
        }
        match definition(l).filter(|_| fence.is_none()) {
            Some((name, url)) => _ = r.named.entry(name).or_insert(url),
            None => kept.push(l.as_str()),
        }
    }
    r.blocks(&kept, 0)
}

/// Tabs at the start as spaces.
fn untab(l: &str) -> String {
    let l = l.trim_end_matches('\r');
    let end = l.find(|c| c != ' ' && c != '\t').unwrap_or(l.len());
    if !l[..end].contains('\t') {
        return l.to_string();
    }
    let mut out = String::with_capacity(l.len() + 8);
    for c in l[..end].chars() {
        match c {
            '\t' => (0..4 - out.len() % 4).for_each(|_| out.push(' ')),
            c => out.push(c),
        }
    }
    out + &l[end..]
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start_matches(' ').len()
}
fn blank(l: &str) -> bool {
    l.trim().is_empty()
}

/// The character and length of a line that begins or ends code, and what follows it.
fn fence_of(l: &str) -> Option<(char, usize, String)> {
    let t = l.trim_start_matches(' ');
    let c = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = t.chars().take_while(|d| *d == c).count();
    let rest = t[n..].trim();
    (indent(l) < 4 && n >= 3 && !(c == '`' && rest.contains('`'))).then(|| (c, n, rest.to_string()))
}

fn definition(l: &str) -> Option<(String, Arc<str>)> {
    let t = l.trim_start_matches(' ').strip_prefix('[')?;
    let (name, rest) = t.split_once("]:")?;
    let url = rest.split_whitespace().next()?;
    let good = indent(l) < 4 && !name.trim().is_empty() && !name.contains(['[', ']']) && !name.starts_with('^');
    good.then(|| (key(name), url.trim_start_matches('<').trim_end_matches('>').into()))
}
fn key(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn heading(l: &str) -> Option<(u8, &str)> {
    let t = l.trim_start_matches(' ');
    let n = t.bytes().take_while(|c| *c == b'#').count();
    let rest = &t[n..];
    if indent(l) > 3 || !(1..=6).contains(&n) || !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let rest = rest.trim();
    // Marks at the end only frame it.
    let bare = rest.trim_end_matches('#');
    Some((n as u8, if bare.is_empty() || bare.ends_with(' ') { bare.trim_end() } else { rest }))
}

fn rule(l: &str) -> bool {
    let marks = || l.chars().filter(|c| *c != ' ');
    let Some(c) = marks().next().filter(|c| matches!(c, '-' | '*' | '_')) else { return false };
    indent(l) < 4 && marks().all(|d| d == c) && marks().count() >= 3
}

/// The mark of a list item: its number, the character that ends it, where the content begins.
fn marker(l: &str) -> Option<(Option<u64>, char, usize)> {
    let at = indent(l);
    let t = &l[at..];
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    let c = t[digits..].chars().next()?;
    let good = if digits == 0 { matches!(c, '-' | '*' | '+') } else { digits < 10 && matches!(c, '.' | ')') };
    let after = &t[digits..][c.len_utf8()..];
    if at > 3 || !good || !(after.is_empty() || after.starts_with(' ')) || rule(l) {
        return None;
    }
    let gap = indent(after);
    // Much room means that the item begins with indented code; nothing after it is one space.
    let gap = if after.trim().is_empty() || gap > 4 { 1 } else { gap };
    Some((t[..digits].parse().ok(), c, at + digits + 1 + gap))
}

fn cells(l: &str) -> Vec<String> {
    let t = l.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let mut out = vec![String::new()];
    let mut chars = t.chars().peekable();
    let mut code = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => out.last_mut().unwrap().extend(chars.next()),
            '`' => {
                code = !code && chars.clone().any(|d| d == '`');
                out.last_mut().unwrap().push(c);
            }
            '|' if !code => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    if out.len() > 1 && blank(out.last().unwrap()) {
        out.pop();
    }
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// The line below the headings of a table, which says how columns are aligned.
fn alignment(l: &str) -> Option<Vec<TextAlign>> {
    if !l.contains('-') || !l.contains(['|', ':']) || indent(l) > 3 {
        return None;
    }
    let one = |c: &String| {
        let dashes = c.trim_start_matches(':').trim_end_matches(':');
        if dashes.is_empty() || dashes.bytes().any(|b| b != b'-') {
            return None;
        }
        Some(match (c.starts_with(':'), c.ends_with(':')) {
            (true, true) => TextAlign::Center,
            (false, true) => TextAlign::End,
            _ => TextAlign::Start,
        })
    };
    cells(l).iter().map(one).collect()
}

fn quoted(l: &str) -> Option<&str> {
    let t = l.trim_start_matches(' ').strip_prefix('>').filter(|_| indent(l) < 4)?;
    Some(t.strip_prefix(' ').unwrap_or(t))
}

/// Whether a line begins something else and so ends the paragraph before it.
fn interrupts(l: &str) -> bool {
    let list = marker(l).is_some_and(|(n, _, at)| n.is_none_or(|n| n == 1) && at <= l.len() && !blank(&l[at.min(l.len())..]));
    heading(l).is_some() || rule(l) || fence_of(l).is_some() || quoted(l).is_some() || list
}

impl Reader {
    fn blocks(&self, lines: &[&str], depth: usize) -> Vec<Block> {
        let mut out = Vec::new();
        let mut i = 0;
        // Deeper than anybody writes; the rest is plain text.
        let nested = depth < 24;
        while i < lines.len() {
            let l = lines[i];
            if blank(l) {
                i += 1;
            } else if indent(l) >= 4 {
                let start = i;
                while i < lines.len() && (blank(lines[i]) || indent(lines[i]) >= 4) {
                    i += 1;
                }
                let mut code: Vec<&str> = lines[start..i].iter().map(|l| l.get(4..).unwrap_or("")).collect();
                while code.last().is_some_and(|l| blank(l)) {
                    code.pop();
                }
                out.push(code_block("", code.join("\n")));
            } else if let Some((c, n, about)) = fence_of(l) {
                let strip = indent(l);
                let start = i + 1;
                i = start;
                while i < lines.len() && !fence_of(lines[i]).is_some_and(|(d, m, rest)| d == c && m >= n && rest.is_empty()) {
                    i += 1;
                }
                let code: Vec<&str> = lines[start..i].iter().map(|l| &l[strip.min(indent(l))..]).collect();
                out.push(code_block(about.split_whitespace().next().unwrap_or(""), code.join("\n")));
                i += 1;
            } else if let Some((n, text)) = heading(l) {
                out.push(Block::Heading(n, self.words(text)));
                i += 1;
            } else if rule(l) {
                out.push(Block::Rule);
                i += 1;
            } else if nested && quoted(l).is_some() {
                let mut inner = Vec::new();
                while i < lines.len() {
                    match quoted(lines[i]) {
                        Some(t) => inner.push(t),
                        // A paragraph may go on without the mark.
                        None if !blank(lines[i]) && !interrupts(lines[i]) && inner.last().is_some_and(|l| !blank(l) && !interrupts(l)) => inner.push(lines[i]),
                        None => break,
                    }
                    i += 1;
                }
                out.push(Block::Quote(self.blocks(&inner, depth + 1)));
            } else if let Some(m) = marker(l).filter(|_| nested) {
                out.push(self.list(lines, &mut i, m, depth));
            } else if let Some(align) = lines.get(i + 1).and_then(|n| alignment(n)).filter(|a| l.contains('|') && cells(l).len() == a.len()) {
                let row = |l: &str| {
                    let mut c: Vec<Words> = cells(l).iter().take(align.len()).map(|c| self.words(c)).collect();
                    c.resize(align.len(), Words::default());
                    c
                };
                let mut rows = vec![row(l)];
                i += 2;
                while i < lines.len() && !blank(lines[i]) && !interrupts(lines[i]) {
                    rows.push(row(lines[i]));
                    i += 1;
                }
                out.push(Block::Table { align, rows });
            } else {
                let start = i;
                let mut level = None;
                i += 1;
                while i < lines.len() && !blank(lines[i]) {
                    let t = lines[i].trim();
                    if indent(lines[i]) < 4 && (t.bytes().all(|b| b == b'=') || t.bytes().all(|b| b == b'-')) {
                        level = Some(if t.starts_with('=') { 1 } else { 2 });
                        break;
                    }
                    if interrupts(lines[i]) {
                        break;
                    }
                    i += 1;
                }
                let text = lines[start..i].iter().map(|l| l.trim_start()).collect::<Vec<_>>().join("\n");
                match level {
                    Some(n) => {
                        out.push(Block::Heading(n, self.words(&text)));
                        i += 1;
                    }
                    None => self.paragraph(&text, &mut out),
                }
            }
        }
        out
    }

    /// Pictures that stand alone get a place of their own.
    fn paragraph(&self, text: &str, out: &mut Vec<Block>) {
        let nodes = self.scan(text.trim_end(), 0);
        let alone = nodes.iter().all(|n| match n {
            Node::Picture { .. } | Node::Break => true,
            Node::Text(t) => blank(t),
            _ => false,
        });
        if !alone {
            return out.push(Block::Paragraph(render(nodes)));
        }
        out.extend(nodes.into_iter().filter_map(|n| match n {
            Node::Picture { url, alt } => Some(Block::Picture { url, alt: alt.into() }),
            _ => None,
        }));
    }

    fn list(&self, lines: &[&str], i: &mut usize, first: (Option<u64>, char, usize), depth: usize) -> Block {
        let mut items: Vec<Vec<&str>> = Vec::new();
        let mut at = first.2;
        let mut loose = false;
        // A blank line only counts when the list goes on after it.
        let mut gap = false;
        while *i < lines.len() {
            let l = lines[*i];
            let mark = marker(l).filter(|m| m.1 == first.1 && m.0.is_some() == first.0.is_some());
            if blank(l) {
                gap = true;
                if let Some(it) = items.last_mut() {
                    it.push("");
                }
            } else if !items.is_empty() && indent(l) >= at {
                loose |= gap && items.last().is_some_and(|it| it.iter().rposition(|l| !blank(l)).is_none_or(|n| indent(it[n]) == 0));
                gap = false;
                items.last_mut().unwrap().push(&l[at..]);
            } else if let Some(m) = mark {
                loose |= gap && !items.is_empty();
                gap = false;
                at = m.2;
                items.push(vec![l.get(at..).unwrap_or("")]);
            } else if !gap && !interrupts(l) && items.last().and_then(|it| it.last()).is_some_and(|l| !blank(l)) {
                items.last_mut().unwrap().push(l.trim_start());
            } else {
                break;
            }
            *i += 1;
        }
        let read = |mut it: Vec<&str>| {
            let done = it[0].get(..4).and_then(|t| match t {
                "[ ] " => Some(false),
                "[x] " | "[X] " => Some(true),
                _ => None,
            });
            if done.is_some() {
                it[0] = &it[0][4..];
            }
            Item { done, blocks: self.blocks(&it, depth + 1) }
        };
        Block::List { start: first.0, tight: !loose, items: items.into_iter().map(read).collect() }
    }

    fn words(&self, s: &str) -> Words {
        render(self.scan(s.trim(), 0))
    }

    /// Text in its parts, marks not matched yet.
    fn scan(&self, s: &str, depth: usize) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut i = 0;
        let mut plain = String::new();
        macro_rules! push {
            ($n:expr) => {{
                if !plain.is_empty() {
                    out.push(Node::Text(std::mem::take(&mut plain)));
                }
                out.push($n);
            }};
        }
        while let Some(c) = s[i..].chars().next() {
            let rest = &s[i..];
            let before = s[..i].chars().next_back();
            match c {
                '\\' => {
                    match rest[1..].chars().next() {
                        Some('\n') => push!(Node::Break),
                        Some(d) if d.is_ascii_punctuation() => plain.push(d),
                        d => {
                            plain.push('\\');
                            plain.extend(d);
                        }
                    }
                    i += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
                    continue;
                }
                '`' => {
                    let n = run(rest, '`');
                    if let Some(end) = closing(&rest[n..], n) {
                        let code = rest[n..n + end].replace('\n', " ");
                        let framed = code.len() > 2 && code.starts_with(' ') && code.ends_with(' ') && !blank(&code);
                        push!(Node::Code(if framed { code[1..code.len() - 1].to_string() } else { code }));
                        i += end + 2 * n;
                    } else {
                        plain.push_str(&rest[..n]);
                        i += n;
                    }
                    continue;
                }
                '*' | '_' | '~' => {
                    let n = run(rest, c);
                    let after = rest[n..].chars().next();
                    let (open, close) = sides(c, before, after);
                    if c == '~' && n > 2 {
                        plain.push_str(&rest[..n]);
                    } else {
                        push!(Node::Mark { c, n, all: n, open, close });
                    }
                    i += n;
                    continue;
                }
                '!' | '[' if depth < 8 => {
                    let skip = (c == '!') as usize;
                    if let Some((label, url, len)) = rest[skip..].starts_with('[').then(|| self.link(&rest[skip..])).flatten() {
                        if skip == 1 {
                            push!(Node::Picture { url, alt: render(self.scan(label, depth + 1)).text.to_string() });
                        } else {
                            push!(Node::Link { url, inside: render(self.scan(label, depth + 1)) });
                        }
                        i += skip + len;
                        continue;
                    }
                }
                '<' => {
                    if let Some(end) = rest.find('>') {
                        let inner = &rest[1..end];
                        let tag = inner.trim_end_matches('/').trim().to_ascii_lowercase();
                        let address = !inner.contains([' ', '\n', '<']) && (inner.contains("://") || inner.starts_with("mailto:"));
                        let mail = !inner.contains([' ', '\n', '/', ':']) && inner.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'));
                        if tag == "br" {
                            push!(Node::Break);
                        } else if address || mail {
                            let url = if mail { format!("mailto:{inner}") } else { inner.to_string() };
                            push!(Node::Link { url: url.into(), inside: Words { text: inner.into(), looks: Vec::new() } });
                        } else {
                            plain.push(c);
                            i += 1;
                            continue;
                        }
                        i += end + 1;
                        continue;
                    }
                }
                'h' | 'w' if before.is_none_or(|b| !b.is_ascii_alphanumeric()) => {
                    if let Some(n) = bare_address(rest) {
                        let url = if c == 'w' { format!("https://{}", &rest[..n]) } else { rest[..n].to_string() };
                        push!(Node::Link { url: url.into(), inside: Words { text: rest[..n].into(), looks: Vec::new() } });
                        i += n;
                        continue;
                    }
                }
                '&' => {
                    if let Some((d, n)) = entity(rest) {
                        plain.push(d);
                        i += n;
                        continue;
                    }
                }
                '\n' => {
                    let hard = self.breaks || plain.ends_with("  ");
                    plain.truncate(plain.trim_end_matches(' ').len());
                    let next = rest[1..].chars().find(|c| *c != ' ');
                    if hard {
                        push!(Node::Break);
                    } else if !(before.is_some_and(east_asian) && next.is_some_and(east_asian)) {
                        // Between Chinese characters there is no space.
                        plain.push(' ');
                    }
                    i += 1 + indent(&rest[1..]);
                    continue;
                }
                _ => {}
            }
            plain.push(c);
            i += c.len_utf8();
        }
        if !plain.is_empty() {
            out.push(Node::Text(plain));
        }
        out
    }

    /// `[label](address "title")`, `[label][name]` or `[name]` at the start of a text: the
    /// label, the address and the length of it all.
    fn link<'s>(&self, s: &'s str) -> Option<(&'s str, Arc<str>, usize)> {
        let (mut depth, mut end, mut i) = (0, None, 0);
        while let Some(c) = s[i..].chars().next() {
            match c {
                '\\' => i += s[i + 1..].chars().next().map_or(0, char::len_utf8),
                '`' => {
                    let n = run(&s[i..], '`');
                    i += n - 1 + closing(&s[i + n..], n).map_or(0, |e| e + n);
                }
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
            i += c.len_utf8();
        }
        let end = end?;
        let (label, rest) = (&s[1..end], &s[end + 1..]);
        if let Some(r) = rest.strip_prefix('(') {
            let t = r.trim_start();
            let lead = r.len() - t.len();
            let (url, used) = match t.strip_prefix('<') {
                Some(t) => t.find('>').map(|e| (&t[..e], e + 2))?,
                None => {
                    let mut open = 0;
                    let e = t.char_indices().find(|(_, c)| {
                        open += (*c == '(') as i32 - (*c == ')') as i32;
                        open < 0 || c.is_whitespace()
                    });
                    let e = e.map_or(t.len(), |e| e.0);
                    (&t[..e], e)
                }
            };
            let after = t[used..].trim_start();
            let titled = match after.chars().next() {
                Some(q @ ('"' | '\'')) => after[1..].find(q).map(|e| after[e + 2..].trim_start())?,
                _ => after,
            };
            if titled.starts_with(')') {
                let total = end + 2 + lead + used + (t.len() - used - titled.len()) + 1;
                return Some((label, url.replace('\\', "").into(), total));
            }
        }
        if let Some(e) = rest.strip_prefix('[').and_then(|r| r.find(']')) {
            let name = if e == 0 { label } else { &rest[1..=e] };
            return self.named.get(&key(name)).map(|u| (label, u.clone(), end + e + 3));
        }
        self.named.get(&key(label)).map(|u| (label, u.clone(), end + 1))
    }
}

enum Node {
    Text(String),
    Code(String),
    Break,
    Link { url: Arc<str>, inside: Words },
    Picture { url: Arc<str>, alt: String },
    /// `n` of the `all` characters are still to be matched.
    Mark { c: char, n: usize, all: usize, open: bool, close: bool },
}

fn run(s: &str, c: char) -> usize {
    s.chars().take_while(|d| *d == c).count()
}
/// Where the next run of exactly `n` backticks begins.
fn closing(s: &str, n: usize) -> Option<usize> {
    let mut i = 0;
    while let Some(at) = s[i..].find('`') {
        let m = run(&s[i + at..], '`');
        if m == n {
            return Some(i + at);
        }
        i += at + m;
    }
    None
}

pub(crate) fn east_asian(c: char) -> bool {
    matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}' | '\u{F900}'..='\u{FAFF}' | '\u{FE30}'..='\u{FE4F}' | '\u{FF00}'..='\u{FFEF}' | '\u{20000}'..='\u{3FFFF}')
}

/// Whether a run of marks can begin and end something, by what stands beside it.
fn sides(c: char, before: Option<char>, after: Option<char>) -> (bool, bool) {
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let punct = |c: Option<char>| c.is_some_and(|c| c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace()));
    let asian = |c: Option<char>| c.is_some_and(east_asian);
    let left = !space(after) && (!punct(after) || space(before) || punct(before) || asian(before));
    let right = !space(before) && (!punct(before) || space(after) || punct(after) || asian(after));
    match c {
        // Names such as snake_case stay as they are.
        '_' => (left && (!right || punct(before)), right && (!left || punct(after))),
        _ => (left, right),
    }
}

/// Length of an address that stands in the text without any marks.
fn bare_address(s: &str) -> Option<usize> {
    let start = ["https://", "http://", "www."].into_iter().find(|p| s.starts_with(p))?;
    let stop = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '`' | '|' | '\\') || east_asian(c) || matches!(c, '“' | '”' | '‘' | '’' | '…');
    let mut n = s.find(stop).unwrap_or(s.len());
    // Punctuation at the end belongs to the sentence, and so does a bracket that was not opened.
    while let Some(c) = s[..n].chars().next_back() {
        let extra = matches!(c, '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*' | '_' | '~') || c == ')' && s[..n].matches(')').count() > s[..n].matches('(').count();
        if !extra {
            break;
        }
        n -= c.len_utf8();
    }
    (n > start.len()).then_some(n)
}

fn entity(s: &str) -> Option<(char, usize)> {
    let end = s.find(';').filter(|e| *e <= 10)?;
    let name = &s[1..end];
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{A0}',
        "copy" => '©',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        _ => {
            let n = name.strip_prefix('#')?;
            let n = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(n).filter(|c| !c.is_control())?
        }
    };
    Some((c, end + 1))
}

/// Match the marks and put the text together.
fn render(mut nodes: Vec<Node>) -> Words {
    // Pairs of nodes and what they do to everything between them.
    let mut pairs: Vec<(usize, usize, char, usize)> = Vec::new();
    // Marks that may still be opened, so that each is looked at only once.
    let mut openers: Vec<usize> = Vec::new();
    for j in 0..nodes.len() {
        loop {
            let Node::Mark { c, n, all, open, close } = nodes[j] else { break };
            if n == 0 || !close {
                break;
            }
            let fits = |i: &usize| match nodes[*i] {
                // Three marks are not one and two, unless both sides could be.
                Node::Mark { c: d, n: m, all: b, open: true, close: both } => d == c && m > 0 && if c == '~' { m == n } else { !((both || open) && (b + all) % 3 == 0 && !(b % 3 == 0 && all % 3 == 0)) },
                _ => false,
            };
            let Some(k) = openers.iter().rposition(fits) else { break };
            let i = openers[k];
            let Node::Mark { n: m, .. } = nodes[i] else { break };
            let used = if c == '~' { n } else { n.min(m).min(2) };
            pairs.push((i, j, c, used));
            for x in [i, j] {
                if let Node::Mark { n, .. } = &mut nodes[x] {
                    *n -= used;
                }
            }
            // What was opened in between cannot be closed any more.
            openers.truncate(if used == m { k } else { k + 1 });
        }
        if matches!(nodes[j], Node::Mark { n, open: true, .. } if n > 0) {
            openers.push(j);
        }
    }
    let mut change = vec![[0i32; 3]; nodes.len() + 1];
    for (i, j, c, used) in pairs {
        let kind = if c == '~' { 2 } else { (used == 1) as usize };
        change[i + 1][kind] += 1;
        change[j][kind] -= 1;
    }
    let mut text = String::new();
    let mut looks: Vec<(Range<usize>, Look)> = Vec::new();
    let mut on = [0i32; 3];
    for (n, node) in nodes.into_iter().enumerate() {
        for k in 0..3 {
            on[k] += change[n][k];
        }
        let base = Look { bold: on[0] > 0, italic: on[1] > 0, strike: on[2] > 0, ..Look::default() };
        let mut add = |s: &str, look: Look| {
            let at = text.len();
            text.push_str(s);
            if s.is_empty() || look == Look::default() {
                return;
            }
            match looks.last_mut() {
                Some((r, l)) if r.end == at && *l == look => r.end = text.len(),
                _ => looks.push((at..text.len(), look)),
            }
        };
        match node {
            Node::Text(t) => add(&t, base),
            Node::Code(t) => add(&t, Look { code: true, ..base }),
            Node::Break => add("\n", Look::default()),
            Node::Mark { c, n, .. } => add(&c.to_string().repeat(n), base),
            Node::Picture { url, alt } => add(if alt.is_empty() { &url } else { &alt }, Look { link: Some(url.clone()), ..base }),
            Node::Link { url, inside } => {
                let mut at = 0;
                let own = |l: &Look| Look { bold: l.bold || base.bold, italic: l.italic || base.italic, strike: l.strike || base.strike, code: l.code, link: Some(url.clone()) };
                for (r, l) in &inside.looks {
                    add(&inside.text[at..r.start], own(&Look::default()));
                    add(&inside.text[r.clone()], own(l));
                    at = r.end;
                }
                add(&inside.text[at..], own(&Look::default()));
            }
        }
    }
    Words { text: text.into(), looks }
}

// --- Code ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Keyword,
    Text,
    Number,
    Comment,
    Name,
}

fn code_block(lang: &str, text: String) -> Block {
    let lang = lang.trim_matches(['{', '}', '.']);
    let tokens = tokens(&lang.to_ascii_lowercase(), &text);
    Block::Code { lang: lang.into(), text: text.into(), tokens }
}

/// Words that mean something in one of the common languages.
const KEYWORDS: &[&str] = &[
    "abstract", "and", "as", "async", "await", "base", "bool", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "constexpr", "continue", "crate", "def", "default", "defer", "del", "delete", "do", "double", "dyn", "elif", "else",
    "elseif", "end", "enum", "except", "export", "extends", "extern", "false", "False", "final", "finally", "float", "fn", "for", "foreach", "from", "func", "function", "global", "go", "if", "impl", "implements", "import", "in", "include", "inline",
    "instanceof", "int", "interface", "internal", "is", "lambda", "let", "local", "long", "loop", "match", "mod", "module", "move", "mut", "namespace", "new", "nil", "None", "nonlocal", "not", "null", "nullptr", "of", "operator", "or", "out", "override",
    "package", "pass", "private", "protected", "pub", "public", "raise", "readonly", "ref", "repeat", "require", "return", "sealed", "select", "self", "Self", "short", "signed", "sizeof", "static", "string", "struct", "super", "switch", "template", "then",
    "this", "throw", "throws", "trait", "true", "True", "try", "type", "typedef", "typename", "typeof", "undefined", "union", "unless", "unsafe", "unsigned", "until", "use", "using", "val", "var", "virtual", "void", "volatile", "when", "where", "while",
    "with", "yield",
];

/// Colours for code: enough to read it, without knowing every language in detail.
fn tokens(lang: &str, s: &str) -> Vec<(Range<usize>, Token)> {
    let is = |names: &[&str]| names.contains(&lang);
    // Without a name it may be anything, also the output of a program.
    if is(&["", "text", "txt", "plain", "plaintext", "log", "output", "console", "diff", "md", "markdown"]) {
        return Vec::new();
    }
    let hash = is(&["python", "py", "sh", "bash", "shell", "zsh", "ruby", "rb", "yaml", "yml", "toml", "ini", "conf", "r", "perl", "make", "makefile", "dockerfile", "powershell", "ps1", "elixir", "nix"]);
    let dashes = is(&["sql", "lua", "luau", "haskell", "hs"]);
    let slashes = !hash && !dashes && !is(&["html", "xml", "css", "json"]);
    let block = slashes || is(&["css", "sql"]);
    let any_case = is(&["sql", "powershell", "ps1"]);
    let data = is(&["json", "yaml", "yml", "toml", "ini", "html", "xml", "css"]);
    let rust = is(&["rust", "rs"]);
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = s[i..].chars().next() {
        let rest = &s[i..];
        let line = rest.find('\n').unwrap_or(rest.len());
        let before = s[..i].chars().next_back();
        let mut take = |n: usize, t: Token| {
            out.push((i..i + n, t));
            n
        };
        let n = if (hash && c == '#' && before.is_none_or(char::is_whitespace)) || (slashes && rest.starts_with("//")) || (dashes && rest.starts_with("--")) {
            take(line, Token::Comment)
        } else if block && rest.starts_with("/*") {
            take(rest[2..].find("*/").map_or(rest.len(), |e| e + 4), Token::Comment)
        } else if is(&["html", "xml"]) && rest.starts_with("<!--") {
            take(rest.find("-->").map_or(rest.len(), |e| e + 3), Token::Comment)
        } else if rust && c == '\'' && !rest[1..].starts_with('\\') && rest[1..].chars().nth(1) != Some('\'') {
            // A lifetime.
            1
        } else if matches!(c, '"' | '\'' | '`') && !(c == '\'' && before.is_some_and(char::is_alphanumeric)) {
            let long = rest.get(..3).unwrap_or("");
            let triple = is(&["python", "py"]) && matches!(long, "\"\"\"" | "'''");
            let (skip, end) = if triple { (3, long) } else { (1, &rest[..1]) };
            // Strings of most languages end with the line.
            let limit = if triple || c == '`' || rust { rest.len() } else { line };
            let mut j = skip;
            while j < limit && !rest[j..].starts_with(end) {
                j += if rest[j..].starts_with('\\') { 1 + rest[j + 1..].chars().next().map_or(0, char::len_utf8) } else { rest[j..].chars().next().map_or(1, char::len_utf8) };
            }
            take((j + skip).min(limit.max(1)).max(1), Token::Text)
        } else if c.is_ascii_digit() {
            let n = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).unwrap_or(rest.len());
            // The dots of a range are not part of it.
            take(rest[..n].find("..").unwrap_or(n), Token::Number)
        } else if c.is_alphabetic() || c == '_' {
            let n = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let word = &rest[..n];
            let constant = matches!(word, "true" | "false" | "null");
            if constant || !data && (KEYWORDS.contains(&word) || any_case && SQL.contains(&word.to_ascii_lowercase().as_str())) {
                take(n, Token::Keyword)
            } else if !data && rest[n..].starts_with(['(', '!']) && !rest[n..].starts_with("!=") {
                take(n, Token::Name)
            } else {
                n
            }
        } else {
            c.len_utf8()
        };
        i += n;
    }
    out
}
const SQL: &[&str] = &[
    "add", "all", "alter", "and", "as", "asc", "begin", "between", "by", "case", "commit", "create", "delete", "desc", "distinct", "drop", "else", "elseif", "end", "exists", "foreach", "from", "function", "group", "having", "if", "in", "index", "inner",
    "insert", "into", "is", "join", "key", "left", "like", "limit", "not", "null", "on", "or", "order", "outer", "param", "primary", "return", "right", "select", "set", "table", "then", "union", "unique", "update", "values", "when", "where", "while", "with",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Marks again, in one form, so that a test shows what was understood.
    fn show(w: &Words) -> String {
        let mut out = String::new();
        let mut at = 0;
        for (r, l) in &w.looks {
            out += &w.text[at..r.start];
            let mut s = w.text[r.clone()].to_string();
            for (on, m) in [(l.code, "`"), (l.strike, "~"), (l.italic, "/"), (l.bold, "*")] {
                if on {
                    s = format!("{m}{s}{m}");
                }
            }
            if let Some(u) = &l.link {
                s = format!("[{s}]({u})");
            }
            out += &s;
            at = r.end;
        }
        out + &w.text[at..]
    }
    fn line(s: &str) -> String {
        match &parse(s, false)[..] {
            [Block::Paragraph(w)] => show(w),
            b => panic!("{b:?}"),
        }
    }
    /// The outline of a document.
    fn outline(blocks: &[Block]) -> String {
        let one = |b: &Block| match b {
            Block::Heading(n, w) => format!("h{n}({})", show(w)),
            Block::Paragraph(w) => format!("p({})", show(w)),
            Block::Code { lang, text, .. } => format!("code:{lang}({})", text.replace('\n', "⏎")),
            Block::Quote(b) => format!("quote({})", outline(b)),
            Block::List { start, tight, items } => {
                let items: Vec<_> = items.iter().map(|i| format!("{}{}", i.done.map_or("", |d| if d { "[x]" } else { "[ ]" }), outline(&i.blocks))).collect();
                format!("{}{}({})", start.map_or("ul".into(), |n| format!("ol{n}")), if *tight { "" } else { "+" }, items.join(" | "))
            }
            Block::Table { align, rows } => {
                let rows: Vec<_> = rows.iter().map(|r| r.iter().map(show).collect::<Vec<_>>().join(",")).collect();
                format!("table{:?}({})", align.iter().map(|a| *a as u8).collect::<Vec<_>>(), rows.join(" | "))
            }
            Block::Picture { url, alt } => format!("img({alt},{url})"),
            Block::Rule => "hr".into(),
        };
        blocks.iter().map(one).collect::<Vec<_>>().join(" ")
    }
    fn doc(s: &str) -> String {
        outline(&parse(s, false))
    }

    #[test]
    fn marks_in_a_line() {
        for (s, want) in [
            ("plain", "plain"),
            ("**b** *i* __b__ _i_ ~~s~~ ~s~ `c`", "*b* /i/ *b* /i/ ~s~ ~s~ `c`"),
            ("***both***", "*/both/*"),
            ("**bold *and italic* text**", "*bold **/and italic/** text*"),
            ("*a **b** c*", "/a /*/b/*/ c/"),
            ("snake_case_name and 2 * 3 * 4", "snake_case_name and 2 * 3 * 4"),
            ("**open and *lost", "**open and *lost"),
            ("a ** b ** c", "a ** b ** c"),
            ("\\*not\\* \\a `\\n`", "*not* \\a `\\n`"),
            ("``a ` b`` and ` x `", "`a ` b` and `x`"),
            ("`unclosed **b**", "`unclosed *b*"),
            ("a &amp; b &lt;c&gt; &#20013; &nope; &", "a & b <c> 中 &nope; &"),
            ("one\ntwo  \nthree\\\nfour<br>five", "one two\nthree\nfour\nfive"),
        ] {
            assert_eq!(line(s), want, "{s}");
        }
    }

    #[test]
    fn marks_count_next_to_chinese() {
        for (s, want) in [
            ("**注意：**请先备份", "*注意：*请先备份"),
            ("这是**“重点”**内容", "这是*“重点”*内容"),
            ("中文*斜体*中文~~删除~~。", "中文/斜体/中文~删除~。"),
            ("用`cargo run`运行**（必须）**。", "用`cargo run`运行*（必须）*。"),
            ("第一行\n第二行 end\nnext", "第一行第二行 end next"),
        ] {
            assert_eq!(line(s), want, "{s}");
        }
        assert_eq!(outline(&parse("一\n二", true)), "p(一\n二)");
    }

    #[test]
    fn links() {
        for (s, want) in [
            ("[a](https://x.y)", "[a](https://x.y)"),
            ("[**a** b](<u v> \"title\") c", "[*a*](u v)[ b](u v) c"),
            ("[a](x(1)y) [b]( z 't' )", "[a](x(1)y) [b](z)"),
            ("**[a](u)**", "[*a*](u)"),
            ("[a `]` b](u)", "[a ](u)[`]`](u)[ b](u)"),
            ("[not a link] and [a](b", "[not a link] and [a](b"),
            ("看https://a.b/c?d=1，再看 www.x.y.", "看[https://a.b/c?d=1](https://a.b/c?d=1)，再看 [www.x.y](https://www.x.y)."),
            ("(https://a.b/c_(d)) https://", "([https://a.b/c_(d)](https://a.b/c_(d))) https://"),
            ("<https://a.b> <me@x.y> <b>", "[https://a.b](https://a.b) [me@x.y](mailto:me@x.y) <b>"),
            ("text ![alt](p.png) text", "text [alt](p.png) text"),
        ] {
            assert_eq!(line(s), want, "{s}");
        }
        assert_eq!(doc("[a][Ref] [ref] [other]\n\n[REF]: https://x.y 'T'"), "p([a](https://x.y) [ref](https://x.y) [other])");
    }

    #[test]
    fn blocks() {
        for (s, want) in [
            ("", ""),
            ("# One\ntext\n## Two ##\n#no\n\nThree\n===\nFour\n---", "h1(One) p(text) h2(Two) p(#no) h1(Three) h2(Four)"),
            ("a\n\n---\n***\nb", "p(a) hr hr p(b)"),
            ("```rust x\nfn a() {\n\n  b\n```\nafter", "code:rust(fn a() {⏎⏎  b) p(after)"),
            ("~~~\n```\n~~~", "code:(```)"),
            ("```py\nstill arriving", "code:py(still arriving)"),
            ("    a\n\n      b\nc", "code:(a⏎⏎  b) p(c)"),
            ("> a\nb\n> > c\n\nd", "quote(p(a b) quote(p(c))) p(d)"),
            ("![a](b.png)", "img(a,b.png)"),
            ("![a](b.png)\n![c](d.png)", "img(a,b.png) img(c,d.png)"),
            ("| a | b |\n|:--|--:|\n| 1 | `x|y` |\n| 2 \\| 3 |\n\nend", "table[0, 2](a,b | 1,`x|y` | 2 | 3,) p(end)"),
            ("a | b\n---|:-:\n1|2|3", "table[0, 1](a,b | 1,2)"),
            ("a | b\nc", "p(a | b c)"),
        ] {
            assert_eq!(doc(s), want, "{s}");
        }
    }

    #[test]
    fn lists() {
        for (s, want) in [
            ("- a\n- b\n  more\nlazy\n- c", "ul(p(a) | p(b more lazy) | p(c))"),
            ("1. a\n2. b\n\ntext", "ol1(p(a) | p(b)) p(text)"),
            ("7) a\n8) b", "ol7(p(a) | p(b))"),
            ("- a\n\n- b", "ul+(p(a) | p(b))"),
            ("- a\n  - b\n    - c\n- d", "ul(p(a) ul(p(b) ul(p(c))) | p(d))"),
            ("- a\n\n  second\n- b", "ul+(p(a) p(second) | p(b))"),
            ("- a\n* b", "ul(p(a)) ul(p(b))"),
            ("- [ ] a\n- [x] b\n- [y] c", "ul([ ]p(a) | [x]p(b) | p([y] c))"),
            ("1. a\n   ```\n   x\n     y\n   ```\n2. b", "ol1(p(a) code:(x⏎  y) | p(b))"),
            ("text\n- a", "p(text) ul(p(a))"),
            ("born in\n1984. A year", "p(born in 1984. A year)"),
            ("-\n- a", "ul( | p(a))"),
            ("\t- a", "code:(- a)"),
            ("- a\n\t- b", "ul(p(a) ul(p(b)))"),
        ] {
            assert_eq!(doc(s), want, "{s}");
        }
    }

    #[test]
    fn code_is_coloured() {
        let look = |lang: &str, s: &str| tokens(lang, s).into_iter().map(|(r, t)| (s[r].to_string(), t)).collect::<Vec<_>>();
        let t = |s: &str, t| (s.to_string(), t);
        use Token::*;
        assert_eq!(look("rust", "let x: &'a str = f(\"a\\\"b\", 'c', 0..12); // no"), [t("let", Keyword), t("f", Name), t("\"a\\\"b\"", Text), t("'c'", Text), t("0", Number), t("12", Number), t("// no", Comment)]);
        assert_eq!(look("python", "x = '''a\nb''' # c"), [t("'''a\nb'''", Text), t("# c", Comment)]);
        assert_eq!(look("json", "{\"a\": true, \"for\": -1.5}"), [t("\"a\"", Text), t("true", Keyword), t("\"for\"", Text), t("1.5", Number)]);
        assert_eq!(look("sql", "SELECT a -- x"), [t("SELECT", Keyword), t("-- x", Comment)]);
        assert!(look("", "if x").is_empty());
    }

    /// Whatever arrives, also half of it, must be read without a panic, and ranges must fit.
    #[test]
    fn nothing_breaks_it() {
        let bits = ["*", "**", "_", "~~", "`", "```", "\n", "\n\n", "[", "](", ")", "]", "!", "<", ">", "> ", "- ", "1. ", "# ", "|", "|-|", "---", "    ", "\t", "\\", "&#x4e2d;", "&", "中", "。", "a", " ", "é😀", "http://a.b", "www.", "[x] ", "\r\n", "'", "\"", "/*", "//"];
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        fn check(blocks: &[Block]) {
            let words = |w: &Words| {
                let mut at = 0;
                for (r, _) in &w.looks {
                    assert!(r.start >= at && r.end > r.start && w.text.get(r.clone()).is_some(), "{w:?}");
                    at = r.end;
                }
            };
            for b in blocks {
                match b {
                    Block::Heading(_, w) | Block::Paragraph(w) => words(w),
                    Block::Quote(b) => check(b),
                    Block::List { items, .. } => items.iter().for_each(|i| check(&i.blocks)),
                    Block::Table { align, rows } => rows.iter().for_each(|r| {
                        assert_eq!(r.len(), align.len());
                        r.iter().for_each(words);
                    }),
                    Block::Code { text, tokens, .. } => assert!(tokens.iter().all(|(r, _)| text.get(r.clone()).is_some())),
                    Block::Picture { .. } | Block::Rule => {}
                }
            }
        }
        for round in 0..6000 {
            let s: String = (0..1 + next(24)).map(|_| bits[next(bits.len())]).collect();
            let s = if round % 3 == 0 { format!("```rust\n{s}") } else { s };
            check(&parse(&s, round % 2 == 0));
        }
        // Long rows of marks must not take for ever.
        let start = std::time::Instant::now();
        for s in ["*a ".repeat(20_000), "[".repeat(5_000), "> ".repeat(5_000), "`a``".repeat(5_000), "- ".repeat(5_000), "a**b".repeat(20_000)] {
            check(&parse(&s, false));
        }
        assert!(start.elapsed().as_secs_f32() < 10.0, "{:?}", start.elapsed());
    }
}
