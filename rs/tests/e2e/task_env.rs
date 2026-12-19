//! What the kit task sections (sec/task.rs, task2.rs … task12.rs) share, each with #[path = "../task_env.rs"] mod task_env;
//! (not a section of its own): ctx's task_setup with its paths, the card and JSON key lists, kit task run in a tab, and a
//! small JSON reader (arrays, keys in order, null) for what python3 (mj) and ConvertFrom-Json checked.
#![allow(dead_code)]
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};

pub const CARD: &[&str] = &["id", "title", "channel", "state", "level", "agents", "tabs", "since", "at", "last", "said", "pages", "design", "private", "asks", "acts", "meets", "asking", "shas", "stuck", "stuck_you", "for_you", "for_you_why"];
pub const MEET: &[&str] = &["m", "topic", "with", "open", "at", "replies", "step", "members", "options", "conclusion"];
pub const ACT: &[&str] = &["k", "text", "agent", "after", "done", "proof", "at", "wait", "now"];
pub const EV: &[&str] = &["at", "kind", "agent", "tab", "text", "extra"];
/// show --json: the card's fields, then these
pub const SHOW: &[&str] = &["members", "verified", "goal", "goal_card", "proof", "verify", "why", "bounds", "thread", "shots", "decisions", "health"];

pub struct Tk {
    /// $TK
    pub tk: PathBuf,
    /// $W: the git repo kit task runs in
    pub w: PathBuf,
    /// $TK/conf (AGENTKIT_CONFIG)
    pub conf: PathBuf,
    /// $TD: the cards
    pub td: PathBuf,
    /// $FHC: the fake hc's folder (its log)
    pub fhc: PathBuf,
}

/// task_setup (ctx's: the tabs, My.Repo as the folder kit runs in, AGENTKIT_CONFIG, TASK_ACTMANY, the fake hc off) and its paths
pub fn task_setup(t: &mut Ctx) -> Tk {
    t.task_setup();
    let tk = t.task_dir();
    let (w, conf) = (tk.join("My.Repo"), tk.join("conf"));
    Tk { td: conf.join("notes/tasks"), fhc: tk.join("fakehc"), tk, w, conf }
}

impl Tk {
    /// : > "$FHC/log" (t.hc_log() reads it)
    pub fn log_clear(&self) {
        std::fs::write(self.fhc.join("log"), "").unwrap();
    }
    /// the card file N
    pub fn card(&self, n: impl std::fmt::Display) -> PathBuf {
        self.td.join(format!("{n}.tsv"))
    }
    /// the task in a tab's tab.tsv ("" when none)
    pub fn tab_task(&self, tab: &str) -> String {
        let s = std::fs::read_to_string(self.conf.join("tabs").join(tab).join("tab.tsv")).unwrap_or_default();
        s.lines().find_map(|l| l.strip_prefix("task\t")).unwrap_or("").to_string()
    }
}

/// tk ARGS (2>&1): kit task ARGS in W
pub fn tk(t: &mut Ctx, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    t.kit(&v)
}
/// tk ARGS 2>/dev/null
pub fn tko(t: &mut Ctx, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    t.kit_out(&v)
}
/// HC_TERMINAL_ID=TAB kit ARGS (2>&1)
pub fn at(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    t.env("HC_TERMINAL_ID", tab);
    let o = t.kit(a);
    t.unenv("HC_TERMINAL_ID");
    o
}
/// HC_TERMINAL_ID=TAB kit ARGS 2>/dev/null
pub fn at_out(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    t.env("HC_TERMINAL_ID", tab);
    let o = t.kit_out(a);
    t.unenv("HC_TERMINAL_ID");
    o
}

/// the last line of a file (its new line taken off)
pub fn last_line(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default().trim_end_matches('\n').rsplit('\n').next().unwrap_or("").to_string()
}
/// cut -f F,G… of a line (1-based)
pub fn cut(l: &str, f: &[usize]) -> String {
    let c: Vec<&str> = l.split('\t').collect();
    f.iter().filter_map(|&i| c.get(i - 1).copied()).collect::<Vec<_>>().join("\t")
}
/// cut -f F,G… of every line of a file, joined by \n (its last new line off, as $(…) does)
pub fn cut_file(p: &Path, f: &[usize]) -> String {
    std::fs::read_to_string(p).unwrap_or_default().lines().map(|l| if l.contains('\t') { cut(l, f) } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}
/// grep -c TEXT FILE
pub fn count_in(p: &Path, s: &str) -> usize {
    std::fs::read_to_string(p).unwrap_or_default().lines().filter(|l| l.contains(s)).count()
}
/// the lines of a file whose column 2 is KIND
pub fn kind_lines(p: &Path, kind: &str) -> Vec<String> {
    std::fs::read_to_string(p).unwrap_or_default().lines().filter(|l| l.split('\t').nth(1) == Some(kind)).map(String::from).collect()
}
/// the ids of the cards in TD, numbers in order
pub fn card_ids(td: &Path) -> Vec<u64> {
    let mut v: Vec<u64> = std::fs::read_dir(td).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".tsv")?.parse().ok()).collect();
    v.sort();
    v
}
/// every line's time (column 1) moved by D seconds (python's rewrite of a card)
pub fn shift_times(p: &Path, d: i64) {
    map_times(p, |x| x + d);
}
/// every line's time set to T
pub fn set_times(p: &Path, tm: i64) {
    map_times(p, |_| tm);
}
fn map_times(p: &Path, f: impl Fn(i64) -> i64) {
    let s = std::fs::read_to_string(p).unwrap();
    let o: Vec<String> = s.split('\n').map(|l| match l.split_once('\t') { Some((a, b)) if !l.is_empty() => format!("{}\t{}", f(a.parse().unwrap()), b), _ => l.to_string() }).collect();
    std::fs::write(p, o.join("\n")).unwrap();
}
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}
/// today's midnight here (python's time.mktime(date.today())): the local offset from `date +%z`, as the tests' machine has it
pub fn today0() -> i64 {
    let n = now();
    let z = std::process::Command::new("date").arg("+%z").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let off = if z.len() == 5 { let v: i64 = z[1..3].parse::<i64>().unwrap_or(0) * 3600 + z[3..5].parse::<i64>().unwrap_or(0) * 60; if z.starts_with('-') { -v } else { v } } else { 0 };
    (n + off).div_euclid(86400) * 86400 - off
}

// ---------- JSON ----------
/// a JSON value, for checks python3 did (arrays, keys in order, null, true): J::parse(text), j.at("tasks.0.id")
#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
    /// not there, or not JSON
    No,
}
static NO: J = J::No;
impl J {
    pub fn parse(s: &str) -> J {
        let c: Vec<char> = s.trim_start_matches('\u{feff}').chars().collect();
        let mut i = 0;
        match val(&c, &mut i) {
            Some(v) => {
                ws(&c, &mut i);
                if i == c.len() {
                    v
                } else {
                    J::No
                }
            }
            None => J::No,
        }
    }
    /// at "a.0.b": keys and array indexes (from 0) joined by .
    pub fn at(&self, p: &str) -> &J {
        let mut n = self;
        if p.is_empty() {
            return n;
        }
        for k in p.split('.') {
            n = match n {
                J::Obj(v) => v.iter().find(|(x, _)| x == k).map(|(_, v)| v).unwrap_or(&NO),
                J::Arr(v) => k.parse::<usize>().ok().and_then(|i| v.get(i)).unwrap_or(&NO),
                _ => &NO,
            };
        }
        n
    }
    pub fn keys(&self) -> Vec<String> {
        match self {
            J::Obj(v) => v.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        }
    }
    /// list(d)==[…]
    pub fn keys_are(&self, k: &[&str]) -> bool {
        matches!(self, J::Obj(_)) && self.keys() == k
    }
    pub fn s(&self) -> &str {
        match self {
            J::Str(s) => s,
            _ => "",
        }
    }
    pub fn is_s(&self, s: &str) -> bool {
        matches!(self, J::Str(x) if x == s)
    }
    pub fn n(&self) -> f64 {
        match self {
            J::Num(x) => *x,
            _ => f64::NAN,
        }
    }
    pub fn is_n(&self, x: f64) -> bool {
        matches!(self, J::Num(v) if *v == x)
    }
    pub fn null(&self) -> bool {
        matches!(self, J::Null)
    }
    pub fn there(&self) -> bool {
        !matches!(self, J::No)
    }
    pub fn t(&self) -> bool {
        matches!(self, J::Bool(true))
    }
    pub fn f(&self) -> bool {
        matches!(self, J::Bool(false))
    }
    pub fn arr(&self) -> &[J] {
        match self {
            J::Arr(v) => v,
            _ => &[],
        }
    }
    pub fn is_arr(&self) -> bool {
        matches!(self, J::Arr(_))
    }
    /// the strings of an array (["a","b"] == strs)
    pub fn strs(&self) -> Vec<&str> {
        self.arr().iter().map(|x| x.s()).collect()
    }
    /// an array of strings equal to V
    pub fn strs_are(&self, v: &[&str]) -> bool {
        self.is_arr() && self.arr().iter().all(|x| matches!(x, J::Str(_))) && self.strs() == v
    }
    /// field K of each element
    pub fn each(&self, k: &str) -> Vec<&J> {
        self.arr().iter().map(|x| x.at(k)).collect()
    }
    /// the numbers of field K of each element (ids)
    pub fn ids(&self, k: &str) -> Vec<i64> {
        self.arr().iter().map(|x| x.at(k).n() as i64).collect()
    }
    /// the element whose K is the number N
    pub fn find(&self, k: &str, n: f64) -> &J {
        self.arr().iter().find(|x| x.at(k).is_n(n)).unwrap_or(&NO)
    }
    /// the element whose K is the string S
    pub fn find_s(&self, k: &str, s: &str) -> &J {
        self.arr().iter().find(|x| x.at(k).is_s(s)).unwrap_or(&NO)
    }
}
pub fn jp(o: &Out) -> J {
    J::parse(&o.text())
}
fn ws(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i].is_whitespace() {
        *i += 1;
    }
}
fn val(c: &[char], i: &mut usize) -> Option<J> {
    ws(c, i);
    let ch = *c.get(*i)?;
    match ch {
        '{' => {
            *i += 1;
            let mut v = Vec::new();
            ws(c, i);
            if c.get(*i) == Some(&'}') {
                *i += 1;
                return Some(J::Obj(v));
            }
            loop {
                ws(c, i);
                let J::Str(k) = string(c, i)? else { return None };
                ws(c, i);
                if c.get(*i) != Some(&':') {
                    return None;
                }
                *i += 1;
                v.push((k, val(c, i)?));
                ws(c, i);
                match c.get(*i)? {
                    ',' => *i += 1,
                    '}' => {
                        *i += 1;
                        return Some(J::Obj(v));
                    }
                    _ => return None,
                }
            }
        }
        '[' => {
            *i += 1;
            let mut v = Vec::new();
            ws(c, i);
            if c.get(*i) == Some(&']') {
                *i += 1;
                return Some(J::Arr(v));
            }
            loop {
                v.push(val(c, i)?);
                ws(c, i);
                match c.get(*i)? {
                    ',' => *i += 1,
                    ']' => {
                        *i += 1;
                        return Some(J::Arr(v));
                    }
                    _ => return None,
                }
            }
        }
        '"' => string(c, i),
        't' | 'f' | 'n' => {
            for (w, j) in [("true", J::Bool(true)), ("false", J::Bool(false)), ("null", J::Null)] {
                let wc: Vec<char> = w.chars().collect();
                if c.len() >= *i + wc.len() && c[*i..*i + wc.len()] == wc[..] {
                    *i += wc.len();
                    return Some(j);
                }
            }
            None
        }
        _ => {
            let st = *i;
            while *i < c.len() && (c[*i].is_ascii_digit() || "+-.eE".contains(c[*i])) {
                *i += 1;
            }
            c[st..*i].iter().collect::<String>().parse().ok().map(J::Num)
        }
    }
}
fn string(c: &[char], i: &mut usize) -> Option<J> {
    if c.get(*i) != Some(&'"') {
        return None;
    }
    *i += 1;
    let mut s = String::new();
    loop {
        let ch = *c.get(*i)?;
        *i += 1;
        match ch {
            '"' => return Some(J::Str(s)),
            '\\' => {
                let e = *c.get(*i)?;
                *i += 1;
                match e {
                    'n' => s.push('\n'),
                    't' => s.push('\t'),
                    'r' => s.push('\r'),
                    'b' => s.push('\u{8}'),
                    'f' => s.push('\u{c}'),
                    'u' => {
                        let h: String = c.get(*i..*i + 4)?.iter().collect();
                        *i += 4;
                        let mut u = u32::from_str_radix(&h, 16).ok()?;
                        if (0xD800..0xDC00).contains(&u) && c.get(*i) == Some(&'\\') && c.get(*i + 1) == Some(&'u') {
                            let h2: String = c.get(*i + 2..*i + 6)?.iter().collect();
                            let l = u32::from_str_radix(&h2, 16).ok()?;
                            *i += 6;
                            u = 0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00);
                        }
                        s.push(char::from_u32(u).unwrap_or('\u{fffd}'));
                    }
                    x => s.push(x),
                }
            }
            x => s.push(x),
        }
    }
}
/// CARD without level (status --json)
pub fn card_nolevel() -> Vec<&'static str> {
    CARD.iter().copied().filter(|k| *k != "level").collect()
}
/// CARD + SHOW (show --json)
pub fn card_show() -> Vec<&'static str> {
    CARD.iter().chain(SHOW.iter()).copied().collect()
}
impl J {
    /// python's ==: objects equal whatever their keys' order; 1 == 1.0
    pub fn py_eq(&self, o: &J) -> bool {
        match (self, o) {
            (J::Obj(a), J::Obj(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v.py_eq(v2))),
            (J::Arr(a), J::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.py_eq(y)),
            (J::No, _) | (_, J::No) => false,
            _ => self == o,
        }
    }
    /// == the JSON text S (python's d=={…})
    pub fn is(&self, s: &str) -> bool {
        let e = J::parse(s);
        assert!(e.there(), "not JSON: {s}");
        self.py_eq(&e)
    }
}
/// the JSON in an output that has stderr's lines too (2>&1): the whole, else a line that is JSON
pub fn json_in(o: &Out) -> J {
    let t = o.text();
    let j = J::parse(&t);
    if j.there() {
        return j;
    }
    t.lines().map(J::parse).find(|j| j.there()).unwrap_or(J::No)
}
/// LINE is PRE, digits:digits, POST (grep -xE "PRE[0-9]+:[0-9]+POST")
pub fn key_line(l: &str, pre: &str, post: &str) -> bool {
    let Some(m) = l.strip_prefix(pre).and_then(|r| r.strip_suffix(post)) else { return false };
    let Some((a, b)) = m.split_once(':') else { return false };
    !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit())
}
/// the lines of a file
pub fn file_lines(p: &Path) -> Vec<String> {
    std::fs::read_to_string(p).unwrap_or_default().lines().map(String::from).collect()
}
/// wc -l
pub fn wc_l(p: &Path) -> usize {
    std::fs::read(p).unwrap_or_default().iter().filter(|&&c| c == b'\n').count()
}
/// a new card's id (tk new … --json | mj 'print(d["id"])')
pub fn new_id(t: &mut Ctx, a: &[&str]) -> String {
    let mut v = vec!["new"];
    v.extend_from_slice(a);
    v.push("--json");
    let j = jp(&tko(t, &v));
    format!("{}", j.at("id").n() as i64)
}
/// show N --json
pub fn show(t: &mut Ctx, n: &str) -> J {
    jp(&tko(t, &["show", n, "--json"]))
}
/// kit status --json
pub fn status(t: &mut Ctx) -> J {
    jp(&t.kit_out(&["status", "--json"]))
}
