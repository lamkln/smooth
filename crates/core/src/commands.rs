//! Power-user Start verbs: ports, system actions, clipboard transforms, web bangs, snippets.
//! Pure parsing — the shell runs the side effects.

use crate::search::{encode, score};
use std::collections::BTreeMap;
use std::io::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum Verb {
    /// Look up who listens on a TCP/UDP port.
    Port(u16),
    System(Sys),
    /// Kill processes whose name matches (case-insensitive substring).
    Kill(String),
    Clip(Clip),
    Bang {
        name: &'static str,
        url: String,
    },
    /// Paste a saved snippet (`:alias`).
    Snippet {
        alias: String,
        text: String,
    },
    /// Switch desktop profile.
    Profile(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sys {
    Sleep,
    Lock,
    Restart,
    Shutdown,
    EmptyBin,
    FlushDns,
    DarkMode,
    LightMode,
    GameMode,
    WorkMode,
    FocusMode,
    ChillMode,
}

impl Sys {
    pub fn name(self) -> &'static str {
        match self {
            Sys::Sleep => "Sleep",
            Sys::Lock => "Lock",
            Sys::Restart => "Restart",
            Sys::Shutdown => "Shut down",
            Sys::EmptyBin => "Empty Recycle Bin",
            Sys::FlushDns => "Flush DNS",
            Sys::DarkMode => "Dark mode",
            Sys::LightMode => "Light mode",
            Sys::GameMode => "Game Mode",
            Sys::WorkMode => "Work mode",
            Sys::FocusMode => "Focus mode",
            Sys::ChillMode => "Chill mode",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Sys::Sleep => "Put the computer to sleep",
            Sys::Lock => "Lock this session",
            Sys::Restart => "Restart Windows",
            Sys::Shutdown => "Shut down Windows",
            Sys::EmptyBin => "Empty the Recycle Bin",
            Sys::FlushDns => "Clear the DNS resolver cache",
            Sys::DarkMode => "Use a dark theme",
            Sys::LightMode => "Use a light theme",
            Sys::GameMode => "Turn Game Mode on",
            Sys::WorkMode => "Switch to the Work profile",
            Sys::FocusMode => "Switch to the Focus profile",
            Sys::ChillMode => "Switch to the Chill profile",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clip {
    Upper,
    Lower,
    Json,
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
    Strip,
    Count,
}

impl Clip {
    pub fn name(self) -> &'static str {
        match self {
            Clip::Upper => "UPPERCASE",
            Clip::Lower => "lowercase",
            Clip::Json => "Pretty JSON",
            Clip::Base64Encode => "Base64 encode",
            Clip::Base64Decode => "Base64 decode",
            Clip::UrlEncode => "URL encode",
            Clip::UrlDecode => "URL decode",
            Clip::Strip => "Strip formatting",
            Clip::Count => "Count words",
        }
    }
}

/// One match for Start, with a rank (higher first).
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub title: String,
    pub detail: String,
    pub verb: Verb,
    pub score: i32,
}

const BANGS: &[(&str, &str, &str)] = &[
    ("g", "Google", "https://www.google.com/search?q="),
    ("yt", "YouTube", "https://www.youtube.com/results?search_query="),
    ("gh", "GitHub", "https://github.com/search?q="),
    ("rs", "crates.io", "https://crates.io/search?q="),
    ("npm", "npm", "https://www.npmjs.com/search?q="),
    ("mw", "Modrinth", "https://modrinth.com/mods?q="),
    ("w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
];

const SYS: &[(&str, Sys)] = &[
    ("sleep", Sys::Sleep),
    ("lock", Sys::Lock),
    ("restart", Sys::Restart),
    ("reboot", Sys::Restart),
    ("shutdown", Sys::Shutdown),
    ("shut down", Sys::Shutdown),
    ("empty bin", Sys::EmptyBin),
    ("empty recycle bin", Sys::EmptyBin),
    ("flush dns", Sys::FlushDns),
    ("dark mode", Sys::DarkMode),
    ("dark", Sys::DarkMode),
    ("light mode", Sys::LightMode),
    ("light", Sys::LightMode),
    ("game mode", Sys::GameMode),
    ("work mode", Sys::WorkMode),
    ("focus mode", Sys::FocusMode),
    ("chill mode", Sys::ChillMode),
];

const CLIPS: &[(&str, Clip)] = &[
    ("upper", Clip::Upper),
    ("uppercase", Clip::Upper),
    ("lower", Clip::Lower),
    ("lowercase", Clip::Lower),
    ("json", Clip::Json),
    ("pretty json", Clip::Json),
    ("base64", Clip::Base64Encode),
    ("base64 encode", Clip::Base64Encode),
    ("base64 decode", Clip::Base64Decode),
    ("url encode", Clip::UrlEncode),
    ("urlencode", Clip::UrlEncode),
    ("url decode", Clip::UrlDecode),
    ("urldecode", Clip::UrlDecode),
    ("strip", Clip::Strip),
    ("count", Clip::Count),
    ("word count", Clip::Count),
];

/// Parse a Start query into power-user verbs. Empty when nothing matches.
pub fn parse(query: &str, snippets: &BTreeMap<String, String>) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    if let Some(h) = port(q) {
        out.push(h);
    }
    if let Some(h) = kill(q) {
        out.push(h);
    }
    out.extend(system(q));
    out.extend(clip(q));
    out.extend(bang(q));
    out.extend(snippet(q, snippets));
    out.extend(profile(q));
    out.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
    out
}

fn port(q: &str) -> Option<Hit> {
    let low = q.to_ascii_lowercase();
    let rest = low.strip_prefix("port ").or_else(|| low.strip_prefix("port:"))?.trim();
    let n: u16 = rest.parse().ok()?;
    (n > 0).then_some(Hit { title: format!("Port {n}"), detail: "Who is listening".into(), verb: Verb::Port(n), score: 970 })
}

fn kill(q: &str) -> Option<Hit> {
    let low = q.to_ascii_lowercase();
    let rest = low.strip_prefix("kill ")?.trim();
    (!rest.is_empty() && !rest.chars().all(|c| c.is_ascii_digit())).then(|| Hit { title: format!("End {rest}"), detail: "End matching processes".into(), verb: Verb::Kill(rest.into()), score: 960 })
}

fn norm(q: &str) -> String {
    q.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}

fn system(q: &str) -> Vec<Hit> {
    let f = norm(q);
    let mut v = vec![];
    for (name, sys) in SYS {
        if let Some(s) = score(q, name).max(score(&f, name)) {
            v.push(Hit { title: sys.name().into(), detail: sys.detail().into(), verb: Verb::System(*sys), score: s + 40 });
        }
    }
    v
}

fn clip(q: &str) -> Vec<Hit> {
    let f = norm(q);
    let mut v = vec![];
    for (name, c) in CLIPS {
        if let Some(s) = score(q, name).max(score(&f, name)) {
            if s >= 200 || name.starts_with(&f) || f.starts_with(name) || *name == f {
                v.push(Hit { title: c.name().into(), detail: "Clipboard".into(), verb: Verb::Clip(*c), score: s + 20 });
            }
        }
    }
    // Exact short verbs always show.
    let exact = f.replace(' ', "");
    for (name, c) in CLIPS {
        if norm(name).replace(' ', "") == exact {
            if !v.iter().any(|h| matches!(h.verb, Verb::Clip(x) if x == *c)) {
                v.push(Hit { title: c.name().into(), detail: "Clipboard".into(), verb: Verb::Clip(*c), score: 940 });
            }
        }
    }
    v
}

fn bang(q: &str) -> Vec<Hit> {
    let t = q.trim();
    let Some(rest) = t.strip_prefix('!') else { return vec![] };
    let (tag, query) = rest.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((rest, ""));
    let tag = tag.to_ascii_lowercase();
    let mut v = vec![];
    for (code, name, base) in BANGS {
        if *code == tag || score(&tag, code).is_some_and(|s| s > 200) {
            let url = if query.is_empty() { (*base).trim_end_matches(['=', '&', '?']).to_string() } else { format!("{base}{}", encode(query)) };
            let title = if query.is_empty() { (*name).into() } else { format!("{name}: {query}") };
            v.push(Hit { title, detail: format!("!{code}"), verb: Verb::Bang { name, url }, score: 955 });
        }
    }
    v
}

fn snippet(q: &str, snippets: &BTreeMap<String, String>) -> Vec<Hit> {
    let Some(rest) = q.trim().strip_prefix(':') else { return vec![] };
    let key = rest.trim();
    if key.is_empty() {
        return snippets.iter().map(|(a, t)| Hit { title: format!(":{a}"), detail: preview(t), verb: Verb::Snippet { alias: a.clone(), text: t.clone() }, score: 930 }).collect();
    }
    let mut v = vec![];
    for (a, t) in snippets {
        if let Some(s) = score(key, a) {
            v.push(Hit { title: format!(":{a}"), detail: preview(t), verb: Verb::Snippet { alias: a.clone(), text: t.clone() }, score: s + 50 });
        }
    }
    v
}

fn profile(q: &str) -> Vec<Hit> {
    let low = q.to_ascii_lowercase();
    let rest = low.strip_prefix("profile ").map(str::trim).unwrap_or(&low);
    let names = ["work", "game", "focus", "chill"];
    let mut v = vec![];
    if low.starts_with("profile") {
        for n in names {
            if rest.is_empty() || score(rest, n).is_some() || rest == n {
                v.push(Hit { title: format!("Profile: {}", title_case(n)), detail: "Desktop profile".into(), verb: Verb::Profile(n.into()), score: if rest == n { 980 } else { 900 } });
            }
        }
    }
    v
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

fn preview(t: &str) -> String {
    let one: String = t.chars().take(60).collect();
    if t.chars().count() > 60 {
        format!("{one}…")
    } else {
        one
    }
}

/// Apply a clipboard transform to text. Returns None when decode fails.
pub fn transform(clip: Clip, text: &str) -> Option<String> {
    match clip {
        Clip::Upper => Some(text.to_uppercase()),
        Clip::Lower => Some(text.to_lowercase()),
        Clip::Json => {
            let v: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
            Some(serde_json::to_string_pretty(&v).ok()?)
        }
        Clip::Base64Encode => {
            use std::io::Write;
            let mut out = Vec::new();
            {
                let mut enc = base64_encode_writer(&mut out);
                enc.write_all(text.as_bytes()).ok()?;
            }
            Some(String::from_utf8(out).ok()?)
        }
        Clip::Base64Decode => base64_decode(text.trim()),
        Clip::UrlEncode => Some(encode(text)),
        Clip::UrlDecode => Some(url_decode(text)),
        Clip::Strip => Some(text.split_whitespace().collect::<Vec<_>>().join(" ")),
        Clip::Count => {
            let words = text.split_whitespace().count();
            let chars = text.chars().count();
            let lines = text.lines().count().max(if text.is_empty() { 0 } else { 1 });
            Some(format!("{words} words · {chars} characters · {lines} lines"))
        }
    }
}

fn base64_encode_writer(out: &mut Vec<u8>) -> Base64Writer<'_> {
    Base64Writer { out, buf: [0; 3], n: 0 }
}

struct Base64Writer<'a> {
    out: &'a mut Vec<u8>,
    buf: [u8; 3],
    n: usize,
}
impl std::io::Write for Base64Writer<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        for &b in data {
            self.buf[self.n] = b;
            self.n += 1;
            if self.n == 3 {
                flush3(self.out, &self.buf, 3);
                self.n = 0;
            }
        }
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if self.n > 0 {
            flush3(self.out, &self.buf, self.n);
            self.n = 0;
        }
        Ok(())
    }
}
impl Drop for Base64Writer<'_> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn flush3(out: &mut Vec<u8>, buf: &[u8; 3], n: usize) {
    let (a, b, c) = (buf[0], if n > 1 { buf[1] } else { 0 }, if n > 2 { buf[2] } else { 0 });
    out.push(B64[(a >> 2) as usize]);
    out.push(B64[(((a & 3) << 4) | (b >> 4)) as usize]);
    out.push(if n > 1 { B64[(((b & 15) << 2) | (c >> 6)) as usize] } else { b'=' });
    out.push(if n > 2 { B64[(c & 63) as usize] } else { b'=' });
}

fn base64_decode(s: &str) -> Option<String> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            b'=' => Some(0),
            _ => None,
        }
    };
    let bytes = clean.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks_exact(4) {
        let (a, b, c, d) = (val(chunk[0])?, val(chunk[1])?, val(chunk[2])?, val(chunk[3])?);
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            out.push((b << 4) | (c >> 2));
        }
        if chunk[3] != b'=' {
            out.push((c << 6) | d);
        }
    }
    String::from_utf8(out).ok()
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < b.len() => {
                let h = |c: u8| match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                };
                if let (Some(hi), Some(lo)) = (h(b[i + 1]), h(b[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(b[i]);
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_and_kill() {
        assert!(matches!(parse("port 3000", &BTreeMap::new())[0].verb, Verb::Port(3000)));
        assert!(matches!(&parse("kill chrome", &BTreeMap::new())[0].verb, Verb::Kill(s) if s == "chrome"));
    }

    #[test]
    fn system_and_modes() {
        let v = parse("flush dns", &BTreeMap::new());
        assert!(v.iter().any(|h| h.verb == Verb::System(Sys::FlushDns)));
        assert!(parse("game mode", &BTreeMap::new()).iter().any(|h| h.verb == Verb::System(Sys::GameMode)));
        assert!(parse("work mode", &BTreeMap::new()).iter().any(|h| h.verb == Verb::System(Sys::WorkMode)));
    }

    #[test]
    fn bangs_and_snippets() {
        let h = parse("!g rust ownership", &BTreeMap::new());
        assert!(matches!(&h[0].verb, Verb::Bang { name: "Google", url } if url.contains("rust")));
        let mut sn = BTreeMap::new();
        sn.insert("sig".into(), "Best regards,\nAlex".into());
        let h = parse(":sig", &sn);
        assert!(matches!(&h[0].verb, Verb::Snippet { alias, text } if alias == "sig" && text.contains("Alex")));
    }

    #[test]
    fn clipboard_transforms() {
        assert_eq!(transform(Clip::Upper, "Hi").as_deref(), Some("HI"));
        assert_eq!(transform(Clip::Lower, "Hi").as_deref(), Some("hi"));
        let j = transform(Clip::Json, r#"{"a":1}"#).unwrap();
        assert!(j.contains('\n'));
        let enc = transform(Clip::Base64Encode, "hi").unwrap();
        assert_eq!(transform(Clip::Base64Decode, &enc).as_deref(), Some("hi"));
        assert_eq!(transform(Clip::Strip, "  a   b  ").as_deref(), Some("a b"));
        assert!(transform(Clip::Count, "one two").unwrap().starts_with("2 words"));
        assert_eq!(transform(Clip::UrlEncode, "a b").as_deref(), Some("a%20b"));
        assert_eq!(transform(Clip::UrlDecode, "a%20b").as_deref(), Some("a b"));
    }

    #[test]
    fn profile_command() {
        let h = parse("profile focus", &BTreeMap::new());
        assert!(matches!(&h[0].verb, Verb::Profile(s) if s == "focus"));
    }
}
