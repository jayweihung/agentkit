//! kit task say, act, new, take, set, done in Rust: the same lines appended to the same card file (a plain append, as bash's >>), the same hc
//! messages, the same words on stdout and stderr and the same exit code as unix/kit's cmd_task.
//! What it does not do itself (kit event: an ask answered, a review's verdict) it runs as bash does, through kit event
//! (KIT_RS_SH, the unix/kit that ran this). Not done here (Bail, exit 3, before anything is written or said): the cards on
//! another machine (task_far), --shot bytes sent from there, a tab only a parent process knows, a split-work meeting
//! settled by --agent, new --from-msg, set sent|reviewed|live.

use crate::card::Card;
use crate::sh::*;
use std::path::PathBuf;
use std::process::{Command, Stdio};

macro_rules! bb {
    ($($x:expr),* $(,)?) => {{ let mut v: Vec<u8> = Vec::new(); $( v.extend_from_slice(AsRef::<[u8]>::as_ref(&$x)); )* v }};
}

pub enum Stop {
    Die(&'static str, B),
    /// not done here: its code (a line of tests/rs-todo.txt starts with [code]) appended to KIT_RS_LOG
    Bail(&'static str),
}
/// exit 3 (unix/kit does it): CODE and the command on a line of KIT_RS_LOG, when set (the test runner counts them, #291)
pub fn fallback(code: &str) -> i32 {
    if let Some(f) = std::env::var_os("KIT_RS_LOG").filter(|v| !v.is_empty()) {
        use std::io::Write;
        let a: Vec<String> = std::env::args().skip(1).take(2).collect();
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(o, "{code}\t{}", a.join(" "));
        }
    }
    3
}
type R<T> = Result<T, Stop>;
fn die<T>(code: &'static str, m: B) -> R<T> {
    Err(Stop::Die(code, m))
}

const USE: &str = include_str!("task_use.txt");
const PEND_MAX: usize = 300;
const TASK_MAX: usize = 1500;
const SHOT_MAX: u64 = 5242880;
const PROOF_HOW: &str = "要附查得到的證據：commit（repo@sha 也行）、#號碼（PR、CI 那一輪，owner/repo#PR 也行）、網址、或檔案路徑（截圖、CI 日誌；別台的寫 機器:/路徑），例如 --proof \"跑了 X，看到 Y：abc1234 CI 綠\"";
const DROP_HOW: &str = "寫為什麼不做、別人看得懂能判斷的，例如 --why \"跟 #3 重複，那邊做了\" 或 --why \"需求取消：站長 12/9 在 #herdr 說不要了\"";

fn usage<T>() -> R<T> {
    die("usage", USE.as_bytes().to_vec())
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn n(x: impl ToString) -> B {
    x.to_string().into_bytes()
}
/// A card file's line as awk -F'\t' has it: its fields, and whether TASK_AWK takes it ($1 digits, NF >= 5).
fn fields(l: &[u8]) -> (Vec<&[u8]>, bool) {
    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
    let ok = f.len() >= 5 && digits(f[0]);
    (f, ok)
}
fn fd<'a>(f: &[&'a [u8]], i: usize) -> &'a [u8] {
    f.get(i).copied().unwrap_or(b"")
}
/// sub(/^[^|]*\|/, "", x): through the first |, else x as it is.
fn after_bar(x: &[u8]) -> &[u8] {
    match x.iter().position(|&c| c == b'|') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
/// split(x, P, "|"); P[i] (1-based)
fn pbar(x: &[u8], i: usize) -> &[u8] {
    if x.is_empty() {
        return b"";
    }
    x.split(|&c| c == b'|').nth(i - 1).unwrap_or(b"")
}
/// awk's X + 0 as a whole number (none: not a whole one)
fn k0(x: &[u8]) -> Option<i64> {
    crate::awk::key(x)
}
fn cell_same(a: &[u8], b: &[u8]) -> bool {
    let cut = |x: &[u8]| -> B { after_slash(x).to_vec() };
    !a.is_empty() && !b.is_empty() && (a == b || cut(a) == b || a == cut(b).as_slice())
}
/// ${x#*/}
fn after_slash(x: &[u8]) -> &[u8] {
    match x.iter().position(|&c| c == b'/') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
/// ${x##*/}
fn last_part(x: &[u8]) -> &[u8] {
    match x.iter().rposition(|&c| c == b'/') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
fn replace_all(s: &[u8], f: &[u8], t: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(f) && !f.is_empty() {
            o.extend_from_slice(t);
            i += f.len();
        } else {
            o.push(s[i]);
            i += 1;
        }
    }
    o
}
fn has(s: &[u8], t: &[u8]) -> bool {
    index_of(s, t).is_some()
}
/// [a-z0-9][a-z0-9-]*:/* | [a-z0-9][a-z0-9-]*:[A-Za-z]:* (case patterns: two characters, then anything): <machine>:<path>
fn mach_path(x: &[u8]) -> bool {
    if x.len() < 4 || !(x[0].is_ascii_lowercase() || x[0].is_ascii_digit()) || !(x[1].is_ascii_lowercase() || x[1].is_ascii_digit() || x[1] == b'-') {
        return false;
    }
    (2..x.len()).any(|i| x[i] == b':' && (x.get(i + 1) == Some(&b'/') || (x.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) && x.get(i + 2) == Some(&b':'))))
}
fn before_colon(x: &[u8]) -> &[u8] {
    &x[..x.iter().position(|&c| c == b':').unwrap_or(x.len())]
}
fn after_colon(x: &[u8]) -> &[u8] {
    match x.iter().position(|&c| c == b':') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
fn event_word(r: &[u8]) -> B {
    match r {
        b"ok" => "綠".into(),
        b"fail" => "紅".into(),
        _ => r.to_vec(),
    }
}
fn wait_hm(t: &[u8]) -> B {
    let x = s(t);
    date(&["-d", &format!("@{x}"), "+%H:%M"]).or_else(|| date(&["-r", &x, "+%H:%M"])).map(|v| v.into_bytes()).unwrap_or_else(|| t.to_vec())
}
fn json_or_null(x: &[u8]) -> B {
    if x.is_empty() {
        b"null".to_vec()
    } else {
        json_s(x)
    }
}
/// shot_base PATH : its file name, safe in a path (A-Z a-z 0-9 . _ -, not first . or -, the last 80)
fn shot_base(pth: &[u8]) -> B {
    let mut b: B = last_part(pth).iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'_' }).collect();
    if b.first().is_some_and(|c| *c == b'.' || *c == b'-') {
        b.remove(0);
    }
    if b.len() > 80 {
        b = b[b.len() - 80..].to_vec();
    }
    if b.is_empty() {
        b = b"shot".to_vec();
    }
    b
}
/// proof_shas : the words that look like a commit (7 to 40 hex, a digit and a letter a-f in it)
fn proof_shas(x: &[u8]) -> Vec<B> {
    x.split(|c| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 7 && w.len() <= 40 && w.iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)) && w.iter().any(u8::is_ascii_digit) && w.iter().any(|c| (b'a'..=b'f').contains(c)))
        .map(|w| w.to_vec())
        .collect()
}
fn blank(x: &[u8]) -> bool {
    x.iter().all(|c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
}
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// task_say_act's names: grep -oE '(等 *N(/N)? *(審|回)|給 *N(/N)? *審|請 *N(/N)?)' (N [a-z0-9][a-z0-9_-]*), the words around taken off
fn said_names(tx: &[u8]) -> Vec<B> {
    let name = |s: &[u8], mut i: usize| -> Option<usize> {
        let nm = |s: &[u8], i: usize| -> Option<usize> {
            if i < s.len() && (s[i].is_ascii_lowercase() || s[i].is_ascii_digit()) {
                let mut j = i + 1;
                while j < s.len() && (s[j].is_ascii_lowercase() || s[j].is_ascii_digit() || s[j] == b'_' || s[j] == b'-') {
                    j += 1;
                }
                Some(j)
            } else {
                None
            }
        };
        i = nm(s, i)?;
        if s.get(i) == Some(&b'/') {
            if let Some(j) = nm(s, i + 1) {
                i = j;
            }
        }
        Some(i)
    };
    let (deng, gei, qing, shen, hui) = ("等".as_bytes(), "給".as_bytes(), "請".as_bytes(), "審".as_bytes(), "回".as_bytes());
    let mut o = Vec::new();
    let mut i = 0;
    while i < tx.len() {
        let r = &tx[i..];
        let kind = if r.starts_with(deng) { 1 } else if r.starts_with(gei) { 2 } else if r.starts_with(qing) { 3 } else { 0 };
        if kind > 0 {
            let mut j = i + 3;
            while tx.get(j) == Some(&b' ') {
                j += 1;
            }
            let st = j;
            if let Some(e) = name(tx, j) {
                let mut m = e;
                while tx.get(m) == Some(&b' ') {
                    m += 1;
                }
                let end = match kind {
                    1 if tx[m..].starts_with(shen) || tx[m..].starts_with(hui) => Some(m + 3),
                    2 if tx[m..].starts_with(shen) => Some(m + 3),
                    3 => Some(e),
                    _ => None,
                };
                if let Some(end) = end {
                    o.push(tx[st..e].to_vec());
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    o
}

/// task_why's words taken out: the lazy ones and the punctuation (sed in a UTF-8 locale: 了* repeats 了)
fn why_left(w: &[u8]) -> B {
    let mut t: B = w.iter().copied().filter(|c| !b" \t\r\n.,!?;~".contains(c)).collect();
    for x in ["。", "，", "、", "！", "？", "；", "～", "…", "「", "」", "（", "）"] {
        t = replace_all(&t, x.as_bytes(), b"");
    }
    let le = "了".as_bytes();
    for (x, rep) in [("不做", true), ("不用", true), ("不需要", true), ("沒必要", false), ("不必要", false), ("算了", false), ("先不", false), ("不重要", false), ("沒空", false), ("太忙", false), ("跳過", false), ("略過", false), ("之後再說", false), ("以後再說", false), ("再說", false), ("不想", false), ("沒差", false)] {
        let f = x.as_bytes();
        let mut o = B::new();
        let mut i = 0;
        while i < t.len() {
            if t[i..].starts_with(f) {
                i += f.len();
                while rep && t[i..].starts_with(le) {
                    i += le.len();
                }
            } else {
                o.push(t[i]);
                i += 1;
            }
        }
        t = o;
    }
    // [Ss][Kk][Ii][Pp], [Ww][Oo][Nn][Tt][Ff][Ii][Xx], [Nn]\/*[Aa], [Nn][Oo][Nn][Ee], [Nn][Oo][Pp][Ee]
    let ci = |t: &B, w: &[u8]| -> B {
        let mut o = B::new();
        let mut i = 0;
        while i < t.len() {
            if i + w.len() <= t.len() && t[i..i + w.len()].eq_ignore_ascii_case(w) {
                i += w.len();
            } else {
                o.push(t[i]);
                i += 1;
            }
        }
        o
    };
    t = ci(&t, b"skip");
    t = ci(&t, b"wontfix");
    let mut o = B::new();
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'N' || t[i] == b'n' {
            let mut j = i + 1;
            while t.get(j) == Some(&b'/') {
                j += 1;
            }
            if t.get(j).is_some_and(|c| *c == b'A' || *c == b'a') {
                i = j + 1;
                continue;
            }
        }
        o.push(t[i]);
        i += 1;
    }
    t = ci(&o, b"none");
    ci(&t, b"nope")
}

/// nw: spaces and punctuation out (the act dup check)
fn nw(s: &[u8]) -> B {
    let mut t: B = s.iter().copied().filter(|c| !(is_space(*c) || c.is_ascii_punctuation())).collect();
    for x in ["，", "。", "、", "：", "；", "！", "？", "「", "」", "『", "』", "（", "）", "【", "】", "《", "》", "〈", "〉", "…", "—", "～", "·", "　"] {
        t = replace_all(&t, x.as_bytes(), b"");
    }
    t
}

/// wait_key's regexes, by hand: re2 ([01]?[0-9]|2[0-3]):([0-5][0-9])
fn hhmm(x: &[u8]) -> Option<(i64, i64)> {
    let c = x.iter().position(|&c| c == b':')?;
    let (h, m) = (&x[..c], &x[c + 1..]);
    let hok = match h.len() {
        1 => h[0].is_ascii_digit(),
        2 => (matches!(h[0], b'0' | b'1') && h[1].is_ascii_digit()) || (h[0] == b'2' && (b'0'..=b'3').contains(&h[1])),
        _ => false,
    };
    let mok = m.len() == 2 && (b'0'..=b'5').contains(&m[0]) && m[1].is_ascii_digit();
    (hok && mok).then(|| (n10(h), n10(m)))
}

pub struct Run<'a> {
    sh: &'a Sh,
    td: PathBuf,
    pd: PathBuf,
    json: bool,
    quiet: bool,
    silent: bool,
    htab: B,
    hagent: B,
    tn: B,
    tf: PathBuf,
    tt: i64,
    // the words
    p1: B,
    p2: B,
    p3: B,
    np: usize,
    w1: B,
    dd: bool,
    pg: Vec<B>,
    shots: Vec<B>,
    shb: Vec<B>,
    to: B,
    kind: B,
    ans: B,
    aft: Vec<B>,
    wt: B,
    eta: B,
    pf: B,
    wy: B,
    ch: B,
    fm: B,
    w2: B,
    flags: Vec<&'static str>,
    split: B,
    rvf: B,
    // a wait (wait_spec), a wake (task_wake1)
    wkind: B,
    wkey: B,
    weta: Option<i64>,
    wnext: bool,
    wsay: B,
    wtab: B,
    wok: bool,
}

/// kit task say|act ARGS (ARGS: the words after task) as unix/kit's cmd_task: its exit code; 3: not done here (nothing written).
pub fn main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    match r.task(args) {
        Ok(()) => 0,
        Err(Stop::Bail(c)) => fallback(c),
        Err(Stop::Die(c, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            if r.json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            1
        }
    }
}

/// kit pending done ID (#291 step 3): the question taken back, as unix/kit's cmd_pending done; 3: not its (unix/kit does it)
pub fn pending_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    match r.pending_done(args) {
        Ok(()) => 0,
        Err(Stop::Bail(c)) => fallback(c),
        Err(Stop::Die(_, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            1
        }
    }
}

impl<'a> Run<'a> {
    fn pending_done(&mut self, a: &[B]) -> R<()> {
        let id = match a {
            [x] if !x.is_empty() && x[0] != b'.' && x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) => x.clone(),
            _ => return die("usage", "用法：kit pending done <名字>".into()),
        };
        let f = self.pd.join(p(&id));
        if !f.is_file() {
            self.say(bb!("（沒有 ", id, " 這一項）"));
            return Ok(());
        }
        // (the tab before anything goes: a parent's tab not found here is unix/kit's)
        self.here_tab()?;
        if std::fs::remove_file(&f).is_err() {
            return die("no-write", bb!("寫不進 ", self.pd.as_os_str().as_encoded_bytes()));
        }
        self.say(bb!("拿掉了：", id));
        let mut w: Vec<B> = [self.htab.clone(), self.hagent.clone(), env("KIT_ANSWER_FROM")].into_iter().filter(|x| !x.is_empty()).collect();
        if w.is_empty() {
            w.push("不是在格子裡收的：面板、手機或終端機".into());
        }
        // taken back, not answered: progress on who waits for it, no one woken as if it came (#152)
        self.event(&[b"ask", &id, b"withdrawn", b"--note", &bb!("題目收掉了，沒回答（kit pending done，", w.join(&b" "[..]), "）")], &[("KIT_EVENT_PROG", b"1"), ("JSON_OUT", b"")]);
        Ok(())
    }
    fn new(sh: &'a Sh, quiet: bool, silent: bool) -> Run<'a> {
        let td = sh.conf.join("notes/tasks");
        let pd = sh.conf.join("notes/pending");
        Run {
            sh,
            td,
            pd,
            json: false,
            quiet,
            silent,
            htab: B::new(),
            hagent: B::new(),
            tn: B::new(),
            tf: PathBuf::new(),
            tt: 0,
            p1: B::new(),
            p2: B::new(),
            p3: B::new(),
            np: 0,
            w1: B::new(),
            dd: false,
            pg: Vec::new(),
            shots: Vec::new(),
            shb: Vec::new(),
            to: B::new(),
            kind: b"reply".to_vec(),
            ans: B::new(),
            aft: Vec::new(),
            wt: B::new(),
            eta: B::new(),
            pf: B::new(),
            wy: B::new(),
            ch: B::new(),
            fm: B::new(),
            w2: B::new(),
            flags: Vec::new(),
            split: B::new(),
            rvf: B::new(),
            wkind: B::new(),
            wkey: B::new(),
            weta: None,
            wnext: false,
            wsay: B::new(),
            wtab: B::new(),
            wok: false,
        }
    }

    // ---------- out ----------
    fn say(&self, m: B) {
        if !self.quiet {
            put(self.json, &bb!(m, "\n"));
        }
    }
    fn warn(&self, m: B) {
        if !self.silent {
            put(true, &bb!("kit: ", m, "\n"));
        }
    }
    fn out_json(&self, m: B) {
        if !self.silent {
            put(false, &bb!(m, "\n"));
        }
    }

    // ---------- the card ----------
    fn card(&self) -> Card {
        Card::from_bytes(&self.tn, &std::fs::read(&self.tf).unwrap_or_default())
    }
    fn data(&self) -> B {
        std::fs::read(&self.tf).unwrap_or_default()
    }
    /// task_cards tabs : the channel, (tab, agent) of each that has it
    fn tabs(&self) -> (B, Vec<(B, B)>) {
        self.card().tabs().unwrap_or_default()
    }
    fn chan(&self) -> B {
        self.tabs().0
    }
    /// [#ch #N] or [#N]
    fn tag(&self, ch: &[u8]) -> B {
        if ch.is_empty() {
            bb!("[#", self.tn, "]")
        } else {
            bb!("[#", ch, " #", self.tn, "]")
        }
    }
    /// the text of action K
    fn act_text(&self, k: i64) -> B {
        let d = self.data();
        let mut c = 0;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"act" {
                c += 1;
                if c == k {
                    return f[4].to_vec();
                }
            }
        }
        B::new()
    }
    fn count_acts(&self) -> i64 {
        lines(&self.data()).filter(|l| {
            let (f, ok) = fields(l);
            ok && f[1] == b"act"
        }).count() as i64
    }
    /// how many actions are not done
    fn open_count(&self) -> usize {
        let d = self.data();
        let mut o: std::collections::BTreeSet<i64> = Default::default();
        let mut k = 0;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                k += 1;
                o.insert(k);
            } else if f[1] == b"actdone" {
                if let Some(j) = k0(fd(&f, 5)) {
                    o.remove(&j);
                }
            }
        }
        o.len()
    }
    fn act_done(&self, k: i64) -> bool {
        lines(&self.data()).any(|l| {
            let (f, ok) = fields(l);
            ok && f[1] == b"actdone" && k0(fd(&f, 5)) == Some(k)
        })
    }
    /// task_open : (k, owner, what it waits for, text) of each action not done
    fn task_open(&self) -> Vec<(i64, B, B, B)> {
        let d = self.data();
        let (mut o, mut w, mut tx) = (std::collections::HashMap::<i64, B>::new(), std::collections::HashMap::<i64, B>::new(), Vec::<B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            let j = k0(pbar(e, 1));
            match f[1] {
                b"act" => {
                    tx.push(f[4].to_vec());
                    let x = after_bar(e);
                    o.insert(tx.len() as i64, if !x.is_empty() { x.to_vec() } else if !f[2].is_empty() { f[2].to_vec() } else { f[3].to_vec() });
                }
                b"give" => {
                    if let Some(j) = j {
                        o.insert(j, pbar(e, 2).to_vec());
                    }
                }
                b"wait" => {
                    if let Some(j) = j {
                        w.insert(j, f[4].to_vec());
                    }
                }
                b"met" => {
                    if let Some(j) = j {
                        w.remove(&j);
                    }
                }
                b"actdone" => {
                    if let Some(j) = j {
                        o.remove(&j);
                        w.remove(&j);
                    }
                }
                _ => {}
            }
        }
        (1..=tx.len() as i64).filter(|i| o.contains_key(i)).map(|i| (i, o[&i].clone(), w.get(&i).cloned().unwrap_or_default(), tx[i as usize - 1].clone())).collect()
    }

    /// task_add KIND TEXT EXTRA [AGENT TAB [PROOF]] : one line at the end of the card; TT its time
    fn add(&mut self, kind: &[u8], text: &[u8], extra: &[u8], who: Option<(&[u8], &[u8])>, proof: &[u8]) -> R<()> {
        self.add_at(None, kind, text, extra, who, proof)
    }
    fn add_at(&mut self, at: Option<i64>, kind: &[u8], text: &[u8], extra: &[u8], who: Option<(&[u8], &[u8])>, proof: &[u8]) -> R<()> {
        use std::io::Write as _;
        let tt_at = env("TT_AT");
        self.tt = match at {
            Some(t) => t,
            None if !tt_at.is_empty() => s(&tt_at).parse().unwrap_or(0),
            None => self.sh.now(),
        };
        let (a, b) = who.unwrap_or((&self.hagent, &self.htab));
        let mut l = bb!(n(self.tt), "\t", kind, "\t", a, "\t", b, "\t", text, "\t", extra);
        if !proof.is_empty() {
            l.extend_from_slice(&bb!("\t", proof));
        }
        l.push(b'\n');
        let ok = std::fs::OpenOptions::new().append(true).create(true).open(&self.tf).and_then(|mut f| f.write_all(&l)).is_ok();
        if !ok {
            return die("no-write", bb!("寫不進 ", pb(&self.tf)));
        }
        Ok(())
    }
    fn notice(&mut self, text: &[u8], extra: &[u8]) -> R<()> {
        self.add(b"notice", text, extra, None, b"")
    }

    // ---------- checks of what was typed ----------
    /// task_n N : TN TF of that task
    fn task_n(&mut self, v: &[u8]) -> R<()> {
        if !digits(v) {
            return die("usage", bb!("任務編號只能是數字：", v));
        }
        if v.len() > 9 {
            return die("not_found", bb!("沒有任務 #", v, "（打 kit task list 看有哪些）"));
        }
        self.tn = n(n10(v));
        self.tf = self.td.join(format!("{}.tsv", s(&self.tn)));
        if !self.tf.metadata().is_ok_and(|m| m.len() > 0) {
            return die("not_found", bb!("沒有任務 #", self.tn, "（打 kit task list 看有哪些）"));
        }
        Ok(())
    }
    /// task_text TEXT MAX [cut] : (TX, TCUT)
    fn task_text(&self, t: &[u8], m: usize, cut: bool) -> R<(B, B)> {
        let x: B = t.iter().map(|&c| if matches!(c, b'\t' | b'\r' | b'\n') { b' ' } else { c }).collect();
        let st = x.iter().position(|&c| c != b' ').unwrap_or(x.len());
        let en = x.iter().rposition(|&c| c != b' ').map_or(st, |e| e + 1);
        let tx = x[st..en.max(st)].to_vec();
        if tx.is_empty() {
            return usage();
        }
        if tx.len() <= m {
            return Ok((tx, B::new()));
        }
        if !cut {
            return die("too-long", bb!("太長（最多 ", n(m), " bytes）"));
        }
        Ok((bb!(office_cut(&tx, m - 21), "…（全文另存）"), office_cut(&tx, 20000)))
    }
    /// task_who : an agent's name, or a tab on another machine
    fn task_who(x: &[u8]) -> bool {
        valid_name(x) || far_tab(x)
    }
    /// task_reach NAME : a bare tab id hc here does not know: Err(the hint)
    fn task_reach(&self, x: &[u8]) -> Result<(), B> {
        if let Some(sl) = x.iter().position(|&c| c == b'/') {
            // <machine>/<tab id>: refused only when that machine has no such tab and here or another connected one has it (#152 action 63)
            let (m, t) = (&x[..sl], &x[sl + 1..]);
            if !(far_tab(x) && t.first() == Some(&b't') && t.get(1).is_some_and(u8::is_ascii_digit) && t.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())) {
                return Ok(());
            }
            if self.sh.hc_path().is_none() || self.sh.hc_code(&[b"get", x, b"--json"]) != 3 {
                return Ok(());
            }
            if self.sh.hc(&[b"get", t, b"--json"]).0 {
                return Err(bb!("，是不是 ", t, "？"));
            }
            for (mm, st) in self.machines() {
                if st == b"\"connected\"" && !mm.is_empty() && mm.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && mm != m && self.sh.hc(&[b"get", &bb!(mm, "/", t), b"--json"]).0 {
                    return Err(bb!("，是不是 ", mm, "/", t, "？"));
                }
            }
            return Ok(());
        }
        if x.contains(&b'/') || x.first() != Some(&b't') || x.len() == 1 || !x[1].is_ascii_digit() {
            return Ok(());
        }
        if self.sh.hc_path().is_none() || self.sh.agent_tab(x).is_some() || self.sh.hc(&[b"get", x, b"--json"]).0 {
            return Ok(());
        }
        for (m, st) in &self.machines() {
            if st == b"\"connected\"" && !m.is_empty() && m.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && self.sh.hc(&[b"get", &bb!(m, "/", x), b"--json"]).0 {
                return Err(bb!("，是不是 ", m, "/", x, "？"));
            }
        }
        Err(B::new())
    }
    /// hc machine ls --json: (name, raw state) of each, in its order
    fn machines(&self) -> Vec<(B, B)> {
        let (_, o, _) = self.sh.hc(&[b"machine", b"ls", b"--json"]);
        let mut nm: std::collections::BTreeMap<i64, (B, B)> = Default::default();
        for (p, v) in leaves(&o) {
            if p.len() == 3 && p[0] == b"machines" {
                let i = n10(&p[1]);
                if p[2] == b"name" {
                    nm.entry(i).or_default().0 = v.iter().copied().filter(|&c| c != b'"').collect();
                } else if p[2] == b"state" {
                    nm.entry(i).or_default().1 = v;
                }
            }
        }
        nm.into_values().collect()
    }
    /// task_owner AGENT : an action given to the owner is refused (#152 action 63: never woken)
    fn owner_or_die(&self, x: &[u8]) -> R<()> {
        if x == b"jay" || x.ends_with(b"/jay") || x == "站長".as_bytes() {
            return die("usage", bb!("行動不能派給站長（", x, "）：要站長做的事掛成題目，kit pending add \"…\" --task ", self.tn));
        }
        Ok(())
    }
    fn reach_or_die(&self, x: &[u8], ask: bool) -> R<()> {
        match self.task_reach(x) {
            Ok(()) => Ok(()),
            Err(h) if ask => die("usage", bb!("叫不到 ask:", x, "：這台的 hc 沒有這一格", h, "（別台的格子寫 ask:機器/格子）")),
            Err(h) => die("usage", bb!("叫不到 ", x, "：這台的 hc 沒有這一格", h, "（別台的格子寫 機器/格子）")),
        }
    }
    fn who_or_die(x: &[u8]) -> R<()> {
        if Self::task_who(x) {
            Ok(())
        } else {
            die("usage", bb!("agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：", x))
        }
    }
    /// task_shell NAME : its tab runs only a shell
    fn task_shell(&self, x: &[u8]) -> bool {
        if self.sh.hc_path().is_none() {
            return false;
        }
        let t = if x.contains(&b'/') || (x.first() == Some(&b't') && x.get(1).is_some_and(u8::is_ascii_digit)) {
            x.to_vec()
        } else {
            match self.sh.agent_tab(x) {
                Some(t) => t,
                None => return false,
            }
        };
        let (_, o, _) = self.sh.hc(&[b"get", &t, b"--json"]);
        let f: B = leaves(&o).into_iter().find(|(p, _)| p.len() == 2 && p[0] == b"foreground" && p[1] == b"name").map(|(_, v)| v.iter().copied().filter(|&c| c != b'"').map(|c| c.to_ascii_lowercase()).collect()).unwrap_or_default();
        let f = f.strip_suffix(b".exe").unwrap_or(&f);
        matches!(f, b"bash" | b"-bash" | b"zsh" | b"-zsh" | b"sh" | b"dash" | b"fish" | b"nu" | b"pwsh" | b"powershell" | b"cmd")
    }
    fn shell_or_die(&self, x: &[u8]) -> R<()> {
        if self.task_shell(x) {
            return die("usage", bb!(x, " 那格沒有 agent 在跑（只有 shell），派了沒人做：改派別格，或先在那格開 agent"));
        }
        Ok(())
    }

    /// page_arg FILE|URL
    fn page_arg(&mut self, v: &[u8]) -> R<()> {
        let mut pth = v.to_vec();
        if v.starts_with(b"http://") || v.starts_with(b"https://") {
            if v.iter().any(|&c| is_space(c)) {
                return die("usage", "--page 的網址不能有空白".into());
            }
            self.pg.push(v.to_vec());
            return Ok(());
        }
        if mach_path(&pth) {
            let m = before_colon(&pth).to_vec();
            if m.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
                if m == self.sh.office_get("machine") {
                    pth = after_colon(&pth).to_vec();
                } else {
                    self.pg.push(pth);
                    return Ok(());
                }
            }
        }
        if !pth.starts_with(b"/") {
            pth = bb!(pwd(), "/", pth);
        }
        if !p(&pth).is_file() {
            return die("not_found", bb!("沒有這個檔：", v, "（--page 給說明頁或設計稿的檔案）"));
        }
        if pth.contains(&b'\t') || pth.contains(&b'\n') {
            return die("usage", "--page 的路徑不能有 tab 或換行".into());
        }
        self.pg.push(pth);
        if self.pg.len() > 4 {
            return die("usage", "--page 最多 4 個".into());
        }
        Ok(())
    }
    /// shot_arg FILE
    fn shot_arg(&mut self, v: &[u8]) -> R<()> {
        let mut pth = v.to_vec();
        if !pth.starts_with(b"/") {
            pth = bb!(pwd(), "/", pth);
        }
        let f = p(&pth);
        if !f.is_file() || std::fs::File::open(&f).is_err() {
            return die("not_found", bb!("沒有這個檔（或讀不了）：", v, "（--shot 給截圖檔）"));
        }
        if pth.contains(&b'\t') || pth.contains(&b'\n') {
            return die("usage", "--shot 的路徑不能有 tab 或換行".into());
        }
        let ext = match pth.iter().rposition(|&c| c == b'.') {
            Some(i) => pth[i + 1..].to_ascii_lowercase(),
            None => pth.to_ascii_lowercase(),
        };
        if !matches!(ext.as_slice(), b"png" | b"jpg" | b"jpeg" | b"webp" | b"gif") {
            return die("usage", bb!("--shot 只收 png、jpg、jpeg、webp、gif 圖檔：", v));
        }
        let head: B = {
            use std::io::Read;
            let mut b = vec![0u8; 12];
            let mut k = 0;
            if let Ok(mut fh) = std::fs::File::open(&f) {
                while k < 12 {
                    match fh.read(&mut b[k..]) {
                        Ok(0) | Err(_) => break,
                        Ok(m) => k += m,
                    }
                }
            }
            b.truncate(k);
            b
        };
        let ok = head.starts_with(&[0x89, 0x50, 0x4e, 0x47]) || head.starts_with(&[0xff, 0xd8, 0xff]) || head.starts_with(&[0x47, 0x49, 0x46, 0x38]) || (head.len() == 12 && head.starts_with(b"RIFF") && head.ends_with(b"WEBP"));
        if !ok {
            return die("usage", bb!("--shot 不是圖檔（內容不是 png、jpg、webp、gif）：", v));
        }
        let sz = f.metadata().map(|m| m.len()).unwrap_or(0);
        if sz < 1 || sz > SHOT_MAX {
            return die("usage", bb!("--shot 的圖最多 5 MB：", v, "（", n(sz), " bytes）"));
        }
        let b = shot_base(&pth);
        if self.shb.contains(&b) {
            return die("usage", bb!("--shot 同一個檔名給了兩次：", b));
        }
        self.shots.push(pth);
        self.shb.push(b);
        Ok(())
    }
    /// task_shots K|say : each --shot copied to <N>.shots/<time>-<K or say>-<its name>, a shot line for it
    fn task_shots(&mut self, k: &[u8]) -> R<()> {
        if self.shots.is_empty() {
            return Ok(());
        }
        let d = self.td.join(format!("{}.shots", s(&self.tn)));
        if std::fs::create_dir_all(&d).is_err() {
            return die("no-write", bb!("寫不進 ", pb(&d)));
        }
        for sp in self.shots.clone() {
            let mut t = self.sh.now();
            let base = shot_base(&sp);
            while d.join(s(&bb!(n(t), "-", k, "-", base))).exists() {
                t += 1;
            }
            let b = bb!(n(t), "-", k, "-", base);
            let dst = d.join(p(&b));
            if std::fs::copy(p(&sp), &dst).is_err() {
                return die("no-write", bb!("寫不進 ", pb(&d), "/", b));
            }
            let sz = dst.metadata().map(|m| m.len()).unwrap_or(0);
            let kk: &[u8] = if k == b"say" { b"" } else { k };
            self.add(b"shot", &b, &bb!(kk, "|", n(sz)), None, b"")?;
        }
        Ok(())
    }
    /// task_full TEXT WHAT : the whole of a cut text as a notice, said
    fn task_full(&mut self, t: &[u8], what: &str) -> R<()> {
        let sep = "：".as_bytes();
        let rest = match index_of(t, sep) {
            Some(i) => &t[i + sep.len()..],
            None => t,
        };
        if rest.is_empty() {
            return Ok(());
        }
        self.notice(t, b"")?;
        let w = if what == "--proof" { format!("--proof 超過 {PEND_MAX} bytes") } else { format!("超過 {what} bytes") };
        self.warn(bb!(w, "：卡上記前面一段（…（全文另存）），全文另存成卡上一則"));
        Ok(())
    }

    // ---------- hc around a card ----------
    fn hc_here(&self) -> bool {
        self.sh.hc_path().is_some()
    }
    /// task_unqueue KEY... : what is still queued under those keys dropped, in each tab of the card
    fn unqueue(&self, keys: &[B]) {
        if !self.hc_here() || !self.sh.hc_has("unqueue", "") {
            return;
        }
        let mut ts: Vec<B> = self.tabs().1.into_iter().map(|(t, _)| t).collect();
        let d = self.data();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && (f[1] == b"act" || f[1] == b"give") {
                let x = after_bar(fd(&f, 5));
                if !x.is_empty() {
                    if let Some(t) = self.sh.agent_tab(x) {
                        ts.push(t);
                    }
                } else if f[1] == b"act" && !f[3].is_empty() {
                    ts.push(f[3].to_vec());
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for t in ts.into_iter().filter(|t| t.iter().any(|&c| !is_space(c))) {
            if !seen.insert(t.clone()) {
                continue;
            }
            for k in keys {
                self.sh.hc_code(&[b"unqueue", &t, b"--key", k]);
            }
        }
    }
    /// task_evkeys K... ("all": every one) : the hc keys an event woke those actions under
    fn evkeys(&self, ks: &[i64], all: bool) -> Vec<B> {
        let d = self.data();
        let mut w: Vec<(i64, B)> = Vec::new();
        let mut dn = std::collections::HashSet::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"wait" {
                let k = fd(&f, 5);
                let k = &k[..k.iter().position(|&c| c == b'|').unwrap_or(k.len())];
                let kk = crate::awk::num(k) as i64;
                match w.iter_mut().find(|(a, _)| *a == kk) {
                    Some(x) => x.1 = f[4].to_vec(),
                    None => w.push((kk, f[4].to_vec())),
                }
            } else if f[1] == b"actdone" {
                dn.insert(crate::awk::num(fd(&f, 5)) as i64);
            }
        }
        let mut m: Vec<B> = Vec::new();
        for (k, x) in &w {
            if (all || ks.contains(k)) && !m.contains(x) {
                m.push(x.clone());
            }
        }
        if !all {
            for (k, x) in &w {
                if !ks.contains(k) && !dn.contains(k) {
                    m.retain(|y| y != x);
                }
            }
        }
        let ev = self.td.join("events.tsv");
        if m.is_empty() || !ev.is_file() {
            return Vec::new();
        }
        let e = std::fs::read(&ev).unwrap_or_default();
        let mut o = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for l in lines(&e) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let (k2, k3) = (fd(&f, 1), fd(&f, 2));
            for x in &m {
                let c = x.iter().position(|&c| c == b':').unwrap_or(x.len());
                let (kd, y) = (&x[..c], if c < x.len() { &x[c + 1..] } else { &x[..0] });
                let hit = k2 == kd && if matches!(kd, b"ci" | b"scratch" | b"review") { crate::awk::index(k3, y) == 1 || crate::awk::index(y, k3) == 1 } else { k3 == y };
                if hit && seen.insert(bb!(k2, ":", k3)) {
                    o.push(bb!("task:", self.tn, ":event:", k2, ":", k3));
                }
            }
        }
        o
    }
    /// task_wake1 AGENT TAB NOTICE MESSAGE KEY : a notice line, then the message over hc (6 hours at most); wtab, wok
    fn wake1(&mut self, ag: &[u8], t: &[u8], nt: &[u8], msg: &[u8], key: &[u8]) -> R<()> {
        self.wtab = t.to_vec();
        self.wok = false;
        if self.wtab.is_empty() && !ag.is_empty() {
            self.wtab = self.sh.agent_tab(ag).unwrap_or_default();
        }
        self.notice(nt, ag)?;
        if !self.wtab.is_empty() {
            if self.hc_here() && self.sh.tell_send(&self.wtab, msg, Some(key), Some("21600")) {
                self.wok = true;
            } else {
                self.warn(bb!("沒送到 ", self.wtab, "（已經記在任務 #", self.tn, " 了）"));
            }
        }
        Ok(())
    }
    /// kit event ARGS run as bash runs cmd_event in a subshell (its words not kept); false: it failed
    fn event(&self, args: &[&[u8]], envs: &[(&str, &[u8])]) -> bool {
        self.kit(&[&[b"event".as_slice()][..], args].concat(), envs)
    }
    /// unix/kit ARGS (KIT_RS_SH: the one that ran this), its words not kept
    fn kit(&self, args: &[&[u8]], envs: &[(&str, &[u8])]) -> bool {
        use std::os::unix::ffi::OsStrExt;
        let k = std::env::var_os("KIT_RS_SH").filter(|v| !v.is_empty()).unwrap_or_else(|| "kit".into());
        let mut c = Command::new(k);
        for a in args {
            c.arg(std::ffi::OsStr::from_bytes(a));
        }
        for (k, v) in envs {
            c.env(k, std::ffi::OsStr::from_bytes(v));
        }
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }

    // ---------- the words typed (cmd_task's loop) ----------
    fn task(&mut self, a: &[B]) -> R<()> {
        let sub = a.first().cloned().unwrap_or_default();
        let rest = if a.is_empty() { &a[..] } else { &a[1..] };
        let mut pre: Vec<B> = Vec::new();
        let mut on = B::new();
        let mut i = 0;
        while i < rest.len() {
            if rest[i] == b"--" {
                pre.extend_from_slice(&rest[i..]);
                break;
            }
            if rest[i] == b"--on" {
                if i + 1 >= rest.len() {
                    return usage();
                }
                on = rest[i + 1].clone();
                i += 2;
                continue;
            }
            pre.push(rest[i].clone());
            i += 1;
        }
        if on.starts_with(b".") || on.starts_with(b"-") || on.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
            return die("usage", bb!("--on 只能是 hc 的機器名稱：", on));
        }
        // not here: the cards on another machine (kit task there over hc), --shot bytes from there, a tab a parent process has
        let mut task_on = env("TASK_ON");
        if !on.is_empty() && on != self.sh.office_get("machine") {
            task_on = on.clone();
        }
        let here = !env("KIT_TASKS_HERE").is_empty();
        if !here && (!task_on.is_empty() || !self.sh.office_get("tasks").is_empty()) {
            return Err(Stop::Bail("far-cards"));
        }
        if here && env("KIT_SHOT_IN") == b"1" {
            return Err(Stop::Bail("shot-in"));
        }
        self.here_tab()?;
        for x in &pre {
            if x == b"--" {
                break;
            }
            if x == b"--json" {
                self.json = true;
                break;
            }
        }
        let su = sub.as_slice();
        let mut w0 = B::new();
        let mut it = pre.into_iter();
        while let Some(x) = it.next() {
            if !self.dd {
                let arg = |it: &mut std::vec::IntoIter<B>| -> R<B> { it.next().ok_or(()).or_else(|_| usage()) };
                match (su, x.as_slice()) {
                    (b"say" | b"act" | b"new", b"--json") => continue,
                    (b"new", b"--private") | (b"new", b"--by-owner") | (b"take", b"--off") | (b"done", b"--all") | (b"done", b"--met") => {
                        self.flags.push(match x.as_slice() { b"--private" => "priv", b"--by-owner" => "bown", b"--off" => "off", b"--all" => "all", _ => "met" });
                        continue;
                    }
                    (b"set", b"--from" | b"--file" | b"--read" | b"--how" | b"--machine" | b"--tree") => return Err(Stop::Bail("set-sha")), // (a sha's set: bash's)
                    (b"new", b"--channel" | b"--from-msg" | b"--to") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--channel" => self.ch = v,
                            b"--from-msg" => self.fm = v,
                            _ => {
                                if !self.to.is_empty() {
                                    return die("usage", bb!(x, " 只能給一次（給了兩次，只會送給最後一格）：要告訴幾格就分開跑"));
                                }
                                self.to = self.sh.addr_here(&v);
                            }
                        }
                        continue;
                    }
                    (b"act" | b"done", b"--proof") => {
                        self.pf = arg(&mut it)?;
                        continue;
                    }
                    (b"act", b"--why") => {
                        self.wy = arg(&mut it)?;
                        continue;
                    }
                    (b"say", b"--page") => {
                        let v = arg(&mut it)?;
                        self.page_arg(&v)?;
                        continue;
                    }
                    (b"say" | b"act", b"--shot") => {
                        let v = arg(&mut it)?;
                        self.shot_arg(&v)?;
                        continue;
                    }
                    (b"say", b"--to" | b"--kind" | b"--answers") | (b"act", b"--agent" | b"--after" | b"--wait" | b"--eta") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--answers" => {
                                if v.is_empty() || v.starts_with(b",") || v.ends_with(b",") || has(&v, b",,") || v.iter().any(|c| !(c.is_ascii_digit() || *c == b',')) {
                                    return die("usage", bb!("--answers 只能是行動編號（幾個用 , 隔開）：", v));
                                }
                                self.ans = v;
                            }
                            b"--wait" => self.wt = v,
                            b"--eta" => self.eta = v,
                            b"--kind" => self.kind = v,
                            b"--to" => {
                                let a = self.sh.addr_here(&v);
                                self.to = if self.to.is_empty() { a } else { bb!(self.to, ",", a) };
                            }
                            b"--agent" => {
                                if !self.to.is_empty() {
                                    return die("usage", bb!(x, " 只能給一次（給了兩次，只會送給最後一格）：要告訴幾格就分開跑"));
                                }
                                self.to = self.sh.addr_here(&v);
                            }
                            _ => {
                                if !digits(&v) {
                                    return die("usage", bb!("行動編號只能是數字：", v));
                                }
                                self.aft.push(v);
                            }
                        }
                        continue;
                    }
                    (_, b"--") => {
                        self.dd = true;
                        continue;
                    }
                    (_, x) if x.starts_with(b"-") => return usage(),
                    _ => {}
                }
            }
            match self.np {
                0 => self.p1 = x.clone(),
                1 => self.p2 = x.clone(),
                2 => self.p3 = x.clone(),
                _ => {}
            }
            w0 = if w0.is_empty() { x.clone() } else { bb!(w0, " ", x) };
            if self.np >= 1 {
                self.w1 = if self.w1.is_empty() { x.clone() } else { bb!(self.w1, " ", x) };
            }
            if self.np >= 2 {
                self.w2 = if self.w2.is_empty() { x.clone() } else { bb!(self.w2, " ", x) };
            }
            self.np += 1;
        }
        let (np, p3) = (self.np, self.p3.clone());
        if !self.pf.is_empty() && su != b"done" && !(np == 3 && p3 == b"done") {
            return usage();
        }
        if !self.wy.is_empty() && !(np == 3 && p3 == b"drop") {
            return usage();
        }
        if !self.shots.is_empty() && su != b"say" && !(su == b"act" && np == 3 && p3 == b"done") {
            return die("usage", "--shot 只給 kit task act N K done 和 kit task say".into());
        }
        if su == b"act" && np == 3 && p3 == b"drop" && !self.dd {
            self.task_why()?;
        }
        if !self.pf.is_empty() {
            self.proof_ev()?;
        }
        if su == b"act" {
            if let Some(x) = self.wt.strip_prefix(b"review:") {
                if x.is_empty() || !x.iter().all(u8::is_ascii_hexdigit) {
                    // (#275) a file sent for review: its whole sha256, read here (one not there: bash says so, in its own words)
                    let Ok(fh) = std::fs::File::open(p(x)) else { return Err(Stop::Bail("review-file")) };
                    let h = sha256_of(fh);
                    self.rvf = last_part(x).to_vec();
                    self.wt = bb!("review:", &h[..h.len().min(64)]);
                }
            }
        }
        match su {
            b"say" => self.say_cmd(),
            b"act" => self.act_cmd(),
            b"new" => self.new_cmd(&w0),
            b"take" => self.take_cmd(),
            b"set" => self.set_cmd(),
            b"done" => self.done_cmd(),
            _ => Err(Stop::Bail("usage")),
        }
    }

    /// here_tab : the tab this runs in (KIT_TAB, else HC_TERMINAL_ID, else a parent's: KIT_RS_TOP from unix/kit) and its agent
    fn here_tab(&mut self) -> R<()> {
        let mut t = env("KIT_TAB");
        if t.is_empty() {
            t = env("HC_TERMINAL_ID");
        }
        if t.is_empty() && env("KIT_TAB_PARENTS") != b"0" && env("KIT_TASKS_HERE").is_empty() {
            match std::env::var_os("KIT_RS_TOP") {
                Some(v) => t = v.into_encoded_bytes(),
                None => return Err(Stop::Bail("no-tab")),
            }
        }
        self.hagent = B::new();
        if far_tab(&t) {
            let a = env("KIT_AGENT");
            self.hagent = if valid_name(&a) { a } else { B::new() };
            self.htab = t;
            return Ok(());
        }
        if t.is_empty() || t[0] == b'.' || t[0] == b'-' || t.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
            self.htab = B::new();
            return Ok(());
        }
        self.hagent = self.sh.tab_get(&t, b"agent");
        self.htab = t;
        Ok(())
    }

    // ---------- proof, why ----------
    fn proof_no(&self, m: B) {
        self.warn(bb!("提醒（之後會擋下）：", m));
        let mut tab = env("KIT_TAB");
        if tab.is_empty() {
            tab = env("HC_TERMINAL_ID");
        }
        let tn = if self.tn.is_empty() { self.p1.clone() } else { self.tn.clone() };
        let pl: B = self.pf.iter().map(|&c| if c == b'\t' || c == b'\n' { b' ' } else { c }).collect();
        let l: B = bb!(n(self.sh.now()), "\t", tn, "\t", tab, "\t", m, "\t", pl, "\n").into_iter().filter(|&c| c != b'\r').collect();
        use std::io::Write as _;
        let _ = std::fs::OpenOptions::new().append(true).create(true).open(self.td.join("proof-warn.tsv")).and_then(|mut f| f.write_all(&l));
    }
    fn proof_blank(&self) -> R<()> {
        if blank(&self.pf) {
            return die("usage", bb!("標做完要附驗證：--proof \"跑了什麼、看到什麼\"；", PROOF_HOW));
        }
        Ok(())
    }
    /// proof_ev : the proof points at something someone can check (else said)
    fn proof_ev(&self) -> R<()> {
        self.proof_blank()?;
        if far_tab(&env("KIT_TAB")) {
            return Ok(());
        }
        let pf = &self.pf;
        let mut ok = !proof_shas(pf).is_empty();
        // #[0-9]+ | [A-Za-z0-9._-]:/
        for i in 0..pf.len() {
            if (pf[i] == b'#' && pf.get(i + 1).is_some_and(u8::is_ascii_digit)) || ((pf[i].is_ascii_alphanumeric() || b"._-".contains(&pf[i])) && pf[i + 1..].starts_with(b":/")) {
                ok = true;
            }
        }
        let mut t = pf.clone();
        for x in ["（", "）", "，", "。", "、", "；", "：", "「", "」"] {
            t = replace_all(&t, x.as_bytes(), b" ");
        }
        let home = env("HOME");
        for (li, line) in t.split(|&c| c == b'\n').enumerate() {
            let line = if li == 0 { bb!(" ", line) } else { line.to_vec() };
            // [[:space:](](~/|/[^/[:space:]]+/)[^[:space:]]*
            let mut i = 0;
            while i < line.len() {
                let c = line[i];
                let mut m = None;
                if is_space(c) || c == b'(' {
                    let j = i + 1;
                    if line[j..].starts_with(b"~/") {
                        m = Some(j + 2);
                    } else if line.get(j) == Some(&b'/') {
                        let mut e = j + 1;
                        while e < line.len() && line[e] != b'/' && !is_space(line[e]) {
                            e += 1;
                        }
                        if e > j + 1 && line.get(e) == Some(&b'/') {
                            m = Some(e + 1);
                        }
                    }
                }
                let Some(mut e) = m else {
                    i += 1;
                    continue;
                };
                while e < line.len() && !is_space(line[e]) {
                    e += 1;
                }
                ok = true;
                let mut pp = line[i + 1..e].to_vec();
                if pp.starts_with(b"~/") {
                    pp = bb!(home, "/", &pp[2..]);
                }
                for _ in 0..2 {
                    if p(&pp).exists() {
                        break;
                    }
                    if pp.last().is_some_and(|c| b").,;:".contains(c)) {
                        pp.pop();
                    }
                }
                if !p(&pp).exists() {
                    self.proof_no(bb!("--proof 裡的檔案找不到：", pp, "（證據要是真的在的檔案；別台的寫 機器:/路徑）"));
                    return Ok(());
                }
                i = e;
            }
        }
        if !ok && !self.proof_more(pf, &t) {
            self.proof_no(bb!("只寫一句話不算驗證：", PROOF_HOW));
        }
        Ok(())
    }
    /// the other evidence proof_ev takes (#79 action 29): a --shot, a GitHub run id (run 48309121273), <machine>:<path>, a version and
    /// 出版/released, a page's file name (agent-page), an answered question's id (decisions.log). T: PF with its fullwidth punctuation spaces
    fn proof_more(&self, pf: &[u8], t: &[u8]) -> bool {
        let dg = |x: &[u8], i: usize| -> usize { x[i.min(x.len())..].iter().take_while(|c| c.is_ascii_digit()).count() };
        let pw = |c: u8| c.is_ascii_alphanumeric() || b"._-".contains(&c);
        if !self.shots.is_empty() {
            return true;
        }
        for i in 0..pf.len() {
            // [Rr]un[ #:]*[0-9]{8,}
            if pf[i..].starts_with(b"run") || pf[i..].starts_with(b"Run") {
                let j = i + 3 + pf[i + 3..].iter().take_while(|c| b" #:".contains(c)).count();
                if dg(pf, j) >= 8 {
                    return true;
                }
            }
            // [A-Za-z0-9_-]:(~/|[A-Za-z0-9._-]+/)
            if pf[i] == b':' && i > 0 && (pf[i - 1].is_ascii_alphanumeric() || b"_-".contains(&pf[i - 1])) {
                let r = &pf[i + 1..];
                let w = r.iter().take_while(|&&c| pw(c)).count();
                if r.starts_with(b"~/") || (w > 0 && r.get(w) == Some(&b'/')) {
                    return true;
                }
            }
        }
        // ([0-9]+\.[0-9]+\.[0-9]+|v[0-9]+\.[0-9]+) and 出版|發布|發佈|release (any case)
        let ver = (0..pf.len()).any(|i| {
            let a = dg(pf, i);
            if a > 0 && pf.get(i + a) == Some(&b'.') {
                let b = dg(pf, i + a + 1);
                if b > 0 && pf.get(i + a + 1 + b) == Some(&b'.') && dg(pf, i + a + b + 2) > 0 {
                    return true;
                }
            }
            let v = if pf[i] == b'v' { dg(pf, i + 1) } else { 0 };
            v > 0 && pf.get(i + 1 + v) == Some(&b'.') && dg(pf, i + v + 2) > 0
        });
        let lo = pf.to_ascii_lowercase();
        if ver && ["出版", "發布", "發佈", "release"].iter().any(|w| lo.windows(w.len()).any(|x| x == w.as_bytes())) {
            return true;
        }
        // [^[:space:]/()]+\.html? : a page's file name in some tab's folder
        let dir = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app/mods/agent-page/.pages");
        let tabs: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|x| x.is_dir()).collect()).unwrap_or_default();
        for run in t.split(|&c| is_space(c) || b"/()".contains(&c)) {
            if let Some(q) = (1..run.len()).rev().find(|&q| run[q..].starts_with(b".htm")) {
                let e = if run.get(q + 4) == Some(&b'l') { q + 5 } else { q + 4 };
                if tabs.iter().any(|d| d.join(p(&run[..e])).is_file()) {
                    return true;
                }
            }
        }
        // [A-Za-z0-9][A-Za-z0-9._-]{2,} : an answered question's id
        let ws: Vec<&[u8]> = pf.split(|&c| !pw(c)).filter_map(|r| r.iter().position(u8::is_ascii_alphanumeric).map(|s| &r[s..])).filter(|w| w.len() >= 3).collect();
        let d = std::fs::read(self.sh.conf.join("decisions.log")).unwrap_or_default();
        !ws.is_empty() && lines(&d).any(|l| l.split(|&c| c == b'\t').nth(1).is_some_and(|x| ws.contains(&x)))
    }
    /// task_proof : TPF, TPFULL (a commit CI here knows red or running: said)
    fn task_proof(&self) -> R<(B, B)> {
        self.proof_blank()?;
        let e = self.td.join("events.tsv");
        if e.is_file() {
            let ev = std::fs::read(&e).unwrap_or_default();
            let (mut g, mut b) = (false, B::new());
            for sh in proof_shas(&self.pf) {
                let (mut t, mut q) = (B::new(), false);
                for l in lines(&ev) {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    if fd(&f, 1) == b"ci" && crate::awk::index(fd(&f, 2), &sh) == 1 {
                        match fd(&f, 3) {
                            b"ok" | b"fail" => t = fd(&f, 3).to_vec(),
                            b"queued" | b"running" => q = true,
                            _ => {}
                        }
                    }
                }
                let sep: &[u8] = if b.is_empty() { b"" } else { "、".as_bytes() };
                match (t.as_slice(), q) {
                    (b"ok", _) => g = true,
                    (b"fail", _) => b = bb!(b, sep, sh, " CI 是紅的"),
                    (b"", true) => b = bb!(b, sep, sh, " CI 還在跑（等它：--wait ci:", sh, "）"),
                    _ => {}
                }
            }
            if !g && !b.is_empty() {
                self.proof_no(bb!("還不能標做完：", b, "；綠了再標"));
            }
        }
        self.task_text(&self.pf, PEND_MAX, true)
    }
    /// task_why : a drop's reason, long and plain enough
    fn task_why(&self) -> R<()> {
        if blank(&self.wy) {
            return die("usage", bb!("收掉要寫原因：kit task act N K drop --why \"為什麼不做\"；", DROP_HOW));
        }
        if why_left(&self.wy).len() < 10 {
            return die("usage", bb!("原因太短或太空泛：「", self.wy, "」。", DROP_HOW));
        }
        self.task_text(&self.wy, PEND_MAX, false).map(|_| ())
    }

    // ---------- kit task say ----------
    fn say_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let (tx, sf) = self.task_text(&self.w1, TASK_MAX, true)?;
        let kind = self.kind.clone();
        if !matches!(kind.as_slice(), b"reply" | b"fyi" | b"notice" | b"note" | b"hc") {
            return die("usage", bb!("--kind 只能是 reply、fyi、notice、note、hc：", kind));
        }
        let mut tl: Vec<B> = Vec::new();
        for x in self.to.split(|&c| c == b',') {
            if !x.is_empty() && !tl.iter().any(|y| y == x) {
                tl.push(x.to_vec());
            }
        }
        let mut to = tl.join(&b","[..]);
        for x in &tl {
            Self::who_or_die(x)?;
            if kind != b"hc" {
                self.reach_or_die(x, false)?;
            }
        }
        let (kx, sys) = (kind.as_slice(), matches!(kind.as_slice(), b"notice" | b"note" | b"hc"));
        let mut uq = false;
        if self.hagent.is_empty() && self.htab.is_empty() && !sys && !tx.starts_with("巡邏：".as_bytes()) {
            uq = true;
            if to.is_empty() {
                let t2 = self.tabs().1.into_iter().next().unwrap_or_default();
                to = if !t2.1.is_empty() { t2.1 } else { t2.0 };
                if to.is_empty() {
                    to = self.sh.boss().0;
                }
            }
        }
        self.add(kx, &tx, &to, None, b"")?; // kept first: a send that fails keeps it
        self.task_full(&bb!("上一則的全文：", sf), "1500")?;
        self.task_shots(b"say")?;
        if kx != b"notice" {
            let mut v = self.pg.clone();
            v.extend(self.page_find(&tx));
            let mut o: Vec<B> = Vec::new();
            for x in v {
                if x.iter().any(|&c| !is_space(c)) && !o.contains(&x) {
                    o.push(x);
                }
            }
            o.truncate(4);
            self.pg = o;
        }
        for x in self.pg.clone() {
            if x.starts_with(b"http://") || x.starts_with(b"https://") {
                self.add(b"page", &x, b"", None, b"")?;
            } else if mach_path(&x) {
                self.add(b"page", after_colon(&x), before_colon(&x), None, b"")?;
            } else if !x.is_empty() {
                self.add(b"page", &x, b"", None, b"")?;
            }
        }
        if kx == b"reply" {
            self.ask_met(&tx, &to);
        }
        let key = {
            let tk = env("TASK_KEY");
            if !tk.is_empty() {
                tk
            } else {
                bb!("task:", self.tn, ":", n(self.tt), ":", n(self.data().iter().filter(|&&c| c == b'\n').count()))
            }
        };
        let rv = if matches!(kx, b"notice" | b"note") || key.ends_with(b":patrol") {
            B::new()
        } else if kx == b"hc" {
            self.review_met(&tx, &to.clone())
        } else {
            let sp = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
            self.review_met(&tx, &sp)
        };
        let (mut sent, mut fail, mut tabs, mut fb) = (Vec::<B>::new(), false, Vec::<B>::new(), B::new());
        if !sys {
            let (ch, took) = self.tabs();
            if !to.is_empty() {
                for x in to.split(|&c| c == b',').filter(|x| !x.is_empty()) {
                    let t = took.iter().find(|(t, a)| a == x && !t.is_empty()).map(|(t, _)| t.clone()).or_else(|| self.sh.agent_tab(x));
                    if let Some(t) = t.filter(|t| !t.is_empty()) {
                        tabs.push(t);
                    }
                }
            } else {
                for (t, a) in &took {
                    if !t.is_empty() {
                        tabs.push(t.clone());
                    } else if let Some(t) = self.sh.agent_tab(a) {
                        tabs.push(t);
                    }
                }
            }
            if to.is_empty() && tabs.is_empty() {
                let d = self.data();
                let first = lines(&d).find_map(|l| {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    (digits(fd(&f, 0)) && fd(&f, 1) == b"new").then(|| fd(&f, 3).to_vec())
                });
                let t = first.unwrap_or_default();
                if !t.is_empty() && t != self.htab {
                    tabs = vec![t];
                } else {
                    let (ob, ok) = self.sh.boss();
                    tabs = if ok { self.sh.agent_tab(&ob).into_iter().collect() } else { vec![] };
                }
            }
            if to.is_empty() && kx == b"reply" && !tx.starts_with("巡邏：".as_bytes()) {
                // the one who said something last on the card (not this tab)
                let d = self.data();
                let mut w: Option<(B, B)> = None;
                for l in lines(&d) {
                    let (f, ok) = fields(l);
                    if ok && (f[1] == b"reply" || f[1] == b"fyi") && !(!self.htab.is_empty() && f[3] == self.htab.as_slice()) && !(self.htab.is_empty() && !self.hagent.is_empty() && f[2] == self.hagent.as_slice()) {
                        w = Some((f[3].to_vec(), f[2].to_vec()));
                    }
                }
                let (wt, wa) = w.unwrap_or_default();
                let t = if !wt.is_empty() { Some(wt) } else if !wa.is_empty() { self.sh.agent_tab(&wa) } else { None };
                if let Some(t) = t.filter(|t| !t.is_empty()) {
                    tabs.push(t);
                }
            }
            let mut seen = std::collections::HashSet::new();
            tabs = tabs.into_iter().filter(|t| t.iter().any(|&c| !is_space(c)) && *t != self.htab && seen.insert(t.clone())).collect();
            for t in tabs.clone() {
                let mut x = tx.clone();
                if uq {
                    x = bb!("站長問：", tx, "（回：kit task say ", self.tn, self.task_on(&t), " --kind reply '…'）");
                }
                if kx == b"fyi" && !(has(&x, "？".as_bytes()) || has(&x, b"?") || has(&x, "不用回".as_bytes())) {
                    x = bb!(x, "（通知，不用回）");
                }
                if !self.pg.is_empty() && far_tab(&t) {
                    for k in self.pg.clone() {
                        if k.is_empty() || k.starts_with(b"http://") || k.starts_with(b"https://") || mach_path(&k) {
                            continue;
                        }
                        let (ok, j, _) = self.sh.hc(&[b"put", &t, &k]);
                        if ok {
                            let pth = str_of(b"path", &j);
                            if !pth.is_empty() {
                                x = bb!(x, "（說明頁 ", last_part(&k), " 在你那台：", pth, "）");
                            }
                        }
                    }
                }
                if self.hc_here() && self.sh.tell_send(&t, &bb!(self.tag(&ch), " ", x), Some(&key), None) {
                    sent.push(t);
                } else {
                    fail = true;
                    self.warn(bb!("沒送到 ", t, "（話已經記在任務 #", self.tn, " 了）"));
                }
            }
            if uq && sent.is_empty() {
                let (ob, ok) = self.sh.boss();
                if ok && ob != to {
                    if let Some(t) = self.sh.agent_tab(&ob) {
                        if t != self.htab && self.hc_here() {
                            let m = bb!(self.tag(&ch), " 站長問：", tx, "（", to, " 沒收到，請你回或轉給人；回：kit task say ", self.tn, self.task_on(&t), " --kind reply '…'）");
                            if self.sh.tell_send(&t, &m, Some(&bb!(key, ":boss")), None) {
                                self.notice(&bb!("沒送到 ", to, "，改送主管 ", ob, "（", t, "）"), &ob)?;
                                fb = ob;
                            }
                        }
                    }
                }
            }
        }
        let mut aa: Option<(B, i64)> = None;
        if matches!(kx, b"reply" | b"fyi") {
            aa = self.say_act(&tx);
        }
        if self.json {
            let to_arr = {
                let mut o = b"[".to_vec();
                for (i, t) in sent.iter().enumerate() {
                    if i > 0 {
                        o.extend_from_slice(b", ");
                    }
                    o.extend_from_slice(&json_s(t));
                }
                o.push(b']');
                o
            };
            let aj = match &aa {
                Some((a, k)) => bb!("{\"agent\": ", json_s(a), ", \"k\": ", n(k), "}"),
                None => b"null".to_vec(),
            };
            self.out_json(bb!("{\"id\": ", self.tn, ", \"kind\": ", json_s(kx), ", \"sent\": ", if !sent.is_empty() && !fail { "true" } else { "false" }, ", \"to\": ", to_arr, ", \"asked\": ", if uq { json_s(&to) } else { b"null".to_vec() }, ", \"auto_act\": ", aj, "}"));
        } else if uq {
            let m = if !sent.is_empty() { bb!("送給 ", to, " 了，等 ", to, " 回") } else { bb!("沒送到 ", to, "（", if !tabs.is_empty() { "hc 沒收" } else { "它沒有格子" }, "）") };
            self.say(bb!("記在任務 #", self.tn, " 了，", m, if fb.is_empty() { B::new() } else { bb!("，改送主管 ", fb) }));
        } else {
            let m = if sent.is_empty() { B::new() } else { bb!("（送給 ", sent.join("、".as_bytes()), "）") };
            self.say(bb!("記在任務 #", self.tn, " 了", m));
        }
        if !self.json && !rv.is_empty() {
            self.say(rv);
        }
        if !self.json {
            if let Some((a, k)) = aa {
                self.say(bb!("（已補給 ", a, " 的行動 #", n(k), "）"));
            }
        }
        Ok(())
    }
    /// task_on TAB : " --on <this machine>" for a tab on another machine
    fn task_on(&self, t: &[u8]) -> B {
        let m = self.sh.office_get("machine");
        if far_tab(t) && !m.is_empty() {
            bb!(" --on ", m)
        } else {
            B::new()
        }
    }
    /// page_find TEXT : the pages its words name (說明頁 <name>), 4 at most
    fn page_find(&self, tx: &[u8]) -> Vec<B> {
        let dir = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app/mods/agent-page/.pages");
        if !dir.is_dir() {
            return Vec::new();
        }
        let mk = "說明頁".as_bytes();
        let mut names: Vec<B> = Vec::new();
        let mut st: &[u8] = tx;
        while let Some(pz) = index_of(st, mk) {
            st = &st[pz + mk.len()..];
            let mut t = st;
            loop {
                if t.is_empty() {
                    break;
                }
                if t[0] == b' ' || t[0] == b':' {
                    t = &t[1..];
                } else if ["「", "〈", "：", "　"].iter().any(|x| t.starts_with(x.as_bytes())) {
                    t = &t[3..];
                } else {
                    break;
                }
            }
            let mut o = B::new();
            while !t.is_empty() {
                if b" ),".contains(&t[0]) || ["」", "〉", "）", "，", "、", "。", "「", "　"].iter().any(|x| t.starts_with(x.as_bytes())) {
                    break;
                }
                o.push(t[0]);
                t = &t[1..];
            }
            if o.ends_with(b".html") {
                o.truncate(o.len() - 5);
            } else if o.ends_with(b".htm") {
                o.truncate(o.len() - 4);
            }
            if o.len() >= 4 {
                names.push(o);
            }
        }
        let mut out: Vec<B> = Vec::new();
        let mut subs: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()).filter(|e| !e.file_name().as_encoded_bytes().starts_with(b".")).map(|e| e.path()).collect()).unwrap_or_default();
        subs.sort();
        for nm in names {
            let mut hits: Vec<B> = Vec::new();
            for d in &subs {
                let Ok(r) = std::fs::read_dir(d) else { continue };
                for e in r.filter_map(|e| e.ok()) {
                    let f = e.file_name().into_encoded_bytes();
                    if f.starts_with(b".") {
                        continue;
                    }
                    // *NAME*.htm*
                    if let Some(i) = index_of(&f, &nm) {
                        if index_of(&f[i + nm.len()..], b".htm").is_some() && e.path().is_file() {
                            hits.push(pb(&e.path()));
                        }
                    }
                }
            }
            hits.sort();
            for h in hits {
                if !out.contains(&h) {
                    out.push(h);
                }
            }
        }
        out.truncate(4);
        out
    }
    /// ask_near NAME : the questions, agents and tabs here whose name is near it, the 3 nearest, 、 between
    fn ask_near(&self, k: &[u8]) -> B {
        let mut c: Vec<B> = std::fs::read_dir(&self.pd)
            .map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.file_name().into_encoded_bytes()).filter(|f| !f.starts_with(b".") && !f.ends_with(b".tmp")).collect())
            .unwrap_or_default();
        c.extend(self.sh.ask_agents().split(|&c| c == b' ').map(|x| x.to_vec()));
        c.extend(std::fs::read_dir(self.sh.conf.join("tabs")).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|f| !f.starts_with(b".")).collect::<Vec<_>>()).unwrap_or_default());
        let mut seen = std::collections::HashSet::new();
        let mut v: Vec<(i64, B)> = Vec::new();
        for x in c {
            if !x.iter().any(|&c| !is_space(c)) || !seen.insert(x.clone()) || x == k {
                continue;
            }
            let mut m = x.iter().zip(k.iter()).take_while(|(a, b)| a == b).count() as i64;
            if x.len() > 2 && (has(&x, k) || has(k, &x)) {
                m += 10;
            }
            if m >= 3 {
                v.push((m, x));
            }
        }
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().take(3).map(|x| x.1).collect::<Vec<_>>().join("、".as_bytes())
    }
    /// task_ask_met TO : this tab replied: its actions here waiting ask:<it> met (--answers K: those; else --to the one waiting: its
    /// actions), or progress on each (#152 action 64)
    fn ask_met(&self, tx: &[u8], to: &[u8]) {
        let d = self.data();
        let u = last_part(&self.htab).to_vec();
        let mut w: std::collections::BTreeMap<i64, B> = Default::default();
        // each action's owner (its --agent, else the tab that wrote it), each open wait's (text, agent, tab)
        let (mut o, mut wa): (Vec<B>, std::collections::BTreeMap<i64, (B, B, B)>) = (vec![B::new()], Default::default());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            let jj = k0(pbar(e, 1));
            if f[1] == b"act" {
                let x = after_bar(e);
                o.push(if x.is_empty() { f[3].to_vec() } else { x.to_vec() });
            } else if f[1] == b"give" {
                let j = jj.unwrap_or(0);
                if j >= 0 && (j as usize) < o.len() {
                    o[j as usize] = pbar(e, 2).to_vec();
                }
            }
            let Some(j) = jj else { continue };
            if f[1] == b"wait" {
                w.insert(j, f[4].strip_prefix(b"ask:").map(|x| x.to_vec()).unwrap_or_default());
                wa.insert(j, (f[4].to_vec(), f[2].to_vec(), f[3].to_vec()));
            } else if f[1] == b"met" || f[1] == b"actdone" {
                w.remove(&j);
                wa.remove(&j);
            }
        }
        let tl: Vec<&[u8]> = to.split(|&c| c == b',').collect();
        let tw = |c: &[u8]| tl.iter().any(|t| cell_same(c, t));
        let mut seen: Vec<B> = Vec::new();
        for x in w.into_values() {
            if !x.is_empty() && (x == self.hagent || x == self.htab || x == u) && !seen.contains(&x) {
                seen.push(x);
            }
        }
        for k in seen {
            let note: B = if tx.len() <= 200 { tx.to_vec() } else { "回覆在卡上".into() };
            let mut ws = self.ans.clone();
            if ws.is_empty() && !to.is_empty() {
                // (--to the one waiting: its answer)
                let mut v: Vec<B> = Vec::new();
                for (j, (x, a, b)) in &wa {
                    if *j >= 1 && (*j as usize) < o.len() && *x == bb!("ask:", k) && (tw(a) || tw(b) || tw(&o[*j as usize])) {
                        v.push(n(*j));
                    }
                }
                ws = v.join(&b","[..]);
            }
            if !ws.is_empty() {
                self.event(&[b"ask", &k, b"answered", b"--note", &note], &[("KIT_EVENT_CARD", &self.tn), ("KIT_EVENT_ACTS", &ws)]);
            } else {
                self.event(&[b"ask", &k, b"progress", b"--note", &note], &[("KIT_EVENT_CARD", &self.tn), ("KIT_EVENT_PROG", b"1")]);
            }
        }
    }
    /// task_review_met SPEAKER : the words name the one sha an open action waits review:<it> for and say it passed or not: kit event review; the line to say
    fn review_met(&self, tx: &[u8], speaker: &[u8]) -> B {
        let o: Vec<(i64, B, B, B)> = self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect();
        if o.is_empty() {
            return B::new();
        }
        let ws: Vec<B> = o.iter().flat_map(|x| x.2.get(7..).unwrap_or(b"").split(|&c| is_space(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect::<Vec<_>>()).collect();
        let mut kk: Vec<B> = Vec::new();
        for w in tx.split(|c| !c.is_ascii_alphanumeric()) {
            let w: B = w.iter().map(|&c| if (b'A'..=b'F').contains(&c) { c + 32 } else { c }).collect();
            if w.len() >= 7 && w.len() <= 64 && w.iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)) {
                for x in &ws {
                    // (a file sent for review: its whole sha256 only)
                    if (if x.len() == 64 { *x == w } else { x.starts_with(&w) || w.starts_with(x) }) && !kk.contains(x) {
                        kk.push(x.clone());
                    }
                }
            }
        }
        if kk.len() != 1 {
            return B::new();
        }
        let k = kk.remove(0);
        let pat = "巡邏：".as_bytes();
        if tx.starts_with(pat) || (tx.starts_with(b"[") && has(tx, &bb!("] ", pat))) {
            return B::new();
        }
        let mut r = tx.to_vec();
        if has(&r, "嗎".as_bytes()) || has(&r, "？".as_bytes()) || has(&r, b"?") {
            r = replace_all(&r, "可以".as_bytes(), b"");
        }
        let fails = ["要改", "不給過", "不過", "沒過", "退", "不行", "不可以", "沒通過", "不通過", "未通過", "不能放", "先別", "別合", "不要合", "改好", "再改"];
        let res: &[u8] = if fails.iter().any(|f| has(&r, f.as_bytes())) {
            b"fail"
        } else if ["給過", "通過", "可以"].iter().any(|f| has(&r, f.as_bytes())) || r.windows(4).any(|w| w.eq_ignore_ascii_case(b"lgtm")) {
            b"ok"
        } else {
            return B::new();
        };
        let d = self.data();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"set" && fd(&f, 5) == b"reviewed" {
                let s1 = crate::awk::words(f[4]).first().copied().unwrap_or(b"");
                if crate::awk::index(s1, &k) == 1 || crate::awk::index(&k, s1) == 1 {
                    return B::new();
                }
            }
        }
        if !self.event(&[b"review", &k, res, b"--note", &office_cut(tx, 200)], &[("QUIET", b"1"), ("KIT_EVENT_CARD", &self.tn), ("KIT_EVENT_FROM", speaker)]) {
            return B::new();
        }
        let rk = bb!("review:", k);
        let w: Vec<B> = o.iter().filter(|x| x.2 == rk).map(|x| bb!(if x.1.is_empty() { "你".as_bytes().to_vec() } else { x.1.clone() }, "（行動 ", n(x.0), "）")).collect();
        bb!("記下審查：", &k[..k.len().min(8)], " ", if res == b"ok" { "給過" } else { "要改" }, " → 叫醒 ", w.join("、".as_bytes()))
    }
    /// task_say_act : what was said waits for or asks a cell (等 <它> 審|回、請 <它>、給 <它> 審) with no open action here: an action for it
    fn say_act(&self, tx: &[u8]) -> Option<(B, i64)> {
        for a in said_names(tx) {
            if cell_same(&a, &self.htab) || (!self.hagent.is_empty() && a == self.hagent) {
                continue;
            }
            let known = far_tab(&a)
                || self.sh.agent_tab(&a).is_some()
                || has(&bb!(" ", self.sh.ask_agents()), &bb!(" ", a, " "))
                || (a.starts_with(b"t") && a.get(1).is_some_and(u8::is_ascii_digit) && self.hc_here() && self.sh.hc(&[b"get", &a, b"--json"]).0);
            if !known {
                continue;
            }
            // (task_open read by bash's `IFS=TAB read -r k o w t`: empty fields fold, so o is the second one there)
            if self.task_open().iter().any(|(k, o, w, t)| {
                let kb = n(k);
                let parts: Vec<&[u8]> = [kb.as_slice(), o, w, t].into_iter().filter(|x| !x.is_empty()).collect();
                cell_same(parts.get(1).copied().unwrap_or(b""), &a)
            }) {
                continue;
            }
            let x = self.count_acts() + 1;
            let mut sub = Run::new(self.sh, true, true);
            let args = vec![b"act".to_vec(), self.tn.clone(), office_cut(tx, 300), b"--agent".to_vec(), a.clone()];
            match sub.task(&args) {
                Ok(()) => {}
                Err(Stop::Bail(_)) => {
                    // (not done here: bash's own, as it runs it)
                    let r: Vec<&[u8]> = args[1..].iter().map(|x| x.as_slice()).collect();
                    if !self.kit(&[&[b"task".as_slice(), b"act"][..], &r].concat(), &[("QUIET", b"1"), ("KIT_RS", b"off")]) {
                        continue;
                    }
                }
                Err(_) => continue,
            }
            return Some((a, x));
        }
        None
    }

    // ---------- kit task act ----------
    fn act_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let nk = self.count_acts();
        if !self.eta.is_empty() && self.wt.is_empty() {
            return usage();
        }
        if !self.wt.is_empty() {
            self.wait_spec()?;
            if self.wkind == b"act" {
                // act:#K: this card; the card and its action there
                if self.wkey.starts_with(b"#") {
                    self.wkey = bb!(self.tn, self.wkey);
                }
                let h = self.wkey.iter().position(|&c| c == b'#').unwrap_or(0);
                let (x, y) = (self.wkey[..h].to_vec(), self.wkey[h + 1..].to_vec());
                let f = self.td.join(format!("{}.tsv", s(&x)));
                let c = lines(&std::fs::read(&f).unwrap_or_default()).filter(|l| {
                    let (f, ok) = fields(l);
                    ok && f[1] == b"act"
                }).count() as i64;
                if !f.is_file() || c < n10(&y) {
                    return die("not_found", bb!("等不到 act:", self.wkey, "：任務 #", x, " 沒有行動 #", y));
                }
            }
            if self.wkind == b"ask" {
                let k = self.wkey.clone();
                if k.first() == Some(&b't') && k.get(1).is_some_and(u8::is_ascii_digit) && k.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) && !self.pd.join(p(&k)).exists() {
                    self.reach_or_die(&k, true)?;
                }
                let known = self.pd.join(p(&k)).exists()
                    || self.sh.agent_tab(&k).is_some()
                    || has(&bb!(" ", self.sh.ask_agents()), &bb!(" ", k, " "))
                    || (self.hc_here() && self.sh.hc(&[b"get", &k, b"--json"]).0);
                if !known {
                    let x = self.ask_near(&k);
                    let x = if x.is_empty() { x } else { bb!("是不是 ", x, "？") };
                    return die("usage", bb!("ask:", k, " 不是待答的題（kit pending），也不是叫得到的格或 agent：等不到。", x, "等站長答題先 kit pending add --id ", k, " 掛題；等別台的格寫 ask:機器/格子"));
                }
            }
        }
        let (np, p2, p3, dd) = (self.np, self.p2.clone(), self.p3.clone(), self.dd);
        let p2d = digits(&p2);
        let in_range = |v: &[u8]| v.len() <= 9 && n10(v) >= 1 && n10(v) <= nk;
        if np == 2 && !self.wt.is_empty() && !dd && p2d {
            // K --wait: on an action there
            if !self.aft.is_empty() || !self.to.is_empty() {
                return usage();
            }
            if !in_range(&p2) {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
            }
            let k = n10(&p2);
            if self.act_done(k) {
                return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
            }
            self.task_wait(k)?;
            self.askwho(k)?;
            self.autotake(k)?;
            if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), "}"));
            } else {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 等 ", self.wait_show(&bb!(self.wkind, ":", self.wkey)), self.wsay));
            }
        } else if np == 3 && (p3 == b"done" || p3 == b"drop") && !dd {
            self.act_done_cmd(nk)?;
        } else if np == 2 && !self.aft.is_empty() && self.wt.is_empty() && !dd && self.to.is_empty() && p2d {
            self.act_after(nk, &p2)?;
        } else if np == 2 && !self.to.is_empty() && self.wt.is_empty() && !dd && self.aft.is_empty() && p2d {
            // K --agent X: action K given to X
            if !in_range(&p2) {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
            }
            let k = n10(&p2);
            if self.act_done(k) {
                return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
            }
            let to = self.to.clone();
            self.owner_or_die(&to)?;
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
            self.shell_or_die(&to)?;
            let tx = self.act_text(k);
            self.unqueue(&[bb!("task:", self.tn, ":act:", n(k))]);
            self.add(b"give", &tx, &bb!(n(k), "|", to), None, b"")?;
            let ch = self.chan();
            let tag = self.tag(&ch);
            self.wake1(&to, b"", &bb!("行動 #", n(k), " 改給 ", to), &bb!(tag, " 行動 #", n(k), " 改給你了：", tx), &bb!("task:", self.tn, ":act:", n(k)))?;
            if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), ", \"agent\": ", json_s(&to), ", \"sent\": ", if self.wok { "true" } else { "false" }, "}"));
            } else {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 改給 ", to, "：", tx, if self.wok { bb!("（送給 ", self.wtab, "）") } else { "（沒送到）".into() }));
            }
        } else {
            self.act_new(nk)?;
        }
        Ok(())
    }

    /// K --after J: action K waits for J now (one it waited for dropped, #152 action 59)
    fn act_after(&mut self, nk: i64, p2: &[u8]) -> R<()> {
        if !(p2.len() <= 9 && n10(p2) >= 1 && n10(p2) <= nk) {
            return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
        }
        let k = n10(p2);
        if self.act_done(k) {
            return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
        }
        let mut j: Vec<i64> = Vec::new();
        for x in self.aft.clone() {
            if x.len() > 9 {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", x));
            }
            let v = n10(&x);
            if v == k {
                return die("usage", bb!("行動不能等自己（它是 #", n(v), "）"));
            }
            if v < 1 || v > nk {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", n(v)));
            }
            if !j.contains(&v) {
                j.push(v);
            }
        }
        let tx = self.act_text(k);
        let js = |sep: &str| j.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(sep);
        self.add(b"after", &tx, &bb!(n(k), "|", js(",")), None, b"")?;
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), "}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 改等 #", js("、#"), " 做完：", tx));
        }
        Ok(())
    }
    /// the actions not done that wait --after K (an after line applied)
    fn after_waiters(&self, k: i64) -> Vec<i64> {
        let d = self.data();
        let (mut a, mut dn): (Vec<B>, std::collections::HashSet<i64>) = (Vec::new(), Default::default());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            match f[1] {
                b"act" => a.push(pbar(e, 1).to_vec()),
                b"after" => {
                    if let Some(x) = k0(pbar(e, 1)).filter(|x| *x >= 1 && *x <= a.len() as i64) {
                        a[x as usize - 1] = pbar(e, 2).to_vec();
                    }
                }
                b"actdone" => {
                    if let Some(x) = k0(e) {
                        dn.insert(x);
                    }
                }
                _ => {}
            }
        }
        let kk = bb!(",", n(k), ",");
        (1..=a.len() as i64).filter(|j| !dn.contains(j) && has(&bb!(",", a[*j as usize - 1], ","), &kk)).collect()
    }
    fn act_new(&mut self, nk: i64) -> R<()> {
        // a split-work meeting this tab opened and still open, settled by handing a piece out: not here (split_chan)
        if !self.to.is_empty() && !self.htab.is_empty() {
            let d = self.data();
            let (mut mn, mut open) = (0i64, std::collections::BTreeSet::<i64>::new());
            for l in lines(&d) {
                let (f, ok) = fields(l);
                if ok && f[1] == b"meet" {
                    mn += 1;
                    if f[4] == "分工".as_bytes() && f[3] == self.htab.as_slice() {
                        open.insert(mn);
                    }
                } else if ok && f[1] == b"meetend" {
                    if let Some(j) = k0(fd(&f, 5)) {
                        open.remove(&j);
                    }
                }
            }
            if !open.is_empty() {
                return Err(Stop::Bail("split-meeting"));
            }
        }
        let (np, p2, dd) = (self.np, self.p2.clone(), self.dd);
        if np >= 3 && !dd && digits(&p2) && !(p2.len() > 9 || n10(&p2) < 1 || n10(&p2) > nk) {
            let v = n(n10(&p2));
            return die("usage", bb!("行動 #", v, " 已經有了：kit task act ", self.tn, " ", v, " 後面只能接 done --proof \"跑了什麼、看到什麼\"、--wait 種類:鍵 或 --agent 格；要開新行動，整句加引號"));
        }
        let (tx, _) = self.task_text(&self.w1, TASK_MAX, false)?;
        if digits(&tx) {
            if tx.len() <= 9 && n10(&tx) >= 1 && n10(&tx) <= nk {
                let v = n(n10(&tx));
                return die("usage", bb!("行動 #", v, " 已經有了：要標做完用 kit task act ", self.tn, " ", v, " done --proof \"跑了什麼、看到什麼\"；要等什麼用 --wait；真的要開內容是數字的行動，加引號以外的字"));
            }
            return die("usage", bb!("行動的內容只有數字（", tx, "）：任務 #", self.tn, " 沒有行動 #", tx, "；要開新行動，寫要做什麼"));
        }
        let to = self.to.clone();
        if !to.is_empty() {
            self.owner_or_die(&to)?;
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
            self.shell_or_die(&to)?;
        }
        let mut k: Vec<i64> = Vec::new();
        for x in self.aft.clone() {
            if x.len() > 9 {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", x));
            }
            let v = n10(&x);
            if v == nk + 1 {
                return die("usage", bb!("行動不能等自己（它是 #", n(v), "）"));
            }
            if v < 1 || v > nk {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", n(v)));
            }
            if !k.contains(&v) {
                k.push(v);
            }
        }
        let ks: B = k.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",").into_bytes();
        let t = nw(&tx);
        if !t.is_empty() {
            if let Some((j, o, _, _)) = self.task_open().into_iter().find(|x| nw(&x.3) == t) {
                self.warn(bb!("提醒：任務 #", self.tn, " 的行動 #", n(j), " 已經有了（", if o.is_empty() { "沒指定給誰".as_bytes().to_vec() } else { o }, " 的），一樣的事不用再開；還是記下了"));
            }
        }
        self.add(b"act", &tx, &bb!(ks, "|", to), None, b"")?;
        let d = self.data();
        let mut dn = false;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && (f[1] == b"done" || (f[1] == b"set" && fd(&f, 5) == b"state")) {
                dn = f[1] == b"done" || f[4] == b"done";
            }
        }
        if dn {
            self.add(b"set", b"doing", b"state", None, b"")?;
            self.notice("卡已經做完了又加了行動，改回 doing".as_bytes(), b"")?;
            self.warn(bb!("任務 #", self.tn, " 本來做完了：加了新行動，改回 doing"));
        }
        let no = self.open_count();
        let many: usize = s(&env("TASK_ACTMANY")).parse().unwrap_or(8);
        if no > many {
            self.warn(bb!("提醒：任務 #", self.tn, " 已有 ", n(no), " 個沒做完的行動；跟這張卡不同的事，請 kit task new 另開一張（一件事一張卡，#90）"));
        }
        self.wsay = B::new();
        if !self.wt.is_empty() {
            self.task_wait(nk + 1)?;
            self.askwho(nk + 1)?;
        }
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(nk + 1), "}"));
        } else {
            let a = if ks.is_empty() { B::new() } else { bb!("（等 #", replace_all(&ks, b",", "、#".as_bytes()), " 做完）") };
            let w = if self.wt.is_empty() { B::new() } else { bb!("（等 ", self.wait_show(&bb!(self.wkind, ":", self.wkey)), self.wsay, "）") };
            self.say(bb!("任務 #", self.tn, " 記下行動 #", n(nk + 1), "：", tx, a, w));
        }
        Ok(())
    }

    fn act_done_cmd(&mut self, nk: i64) -> R<()> {
        if !self.aft.is_empty() || !self.to.is_empty() || !self.wt.is_empty() {
            return usage();
        }
        let drop = self.p3 == b"drop";
        if drop {
            self.pf = bb!("不做：", self.wy);
        }
        let p2 = self.p2.clone();
        if !digits(&p2) {
            return die("usage", bb!("行動編號只能是數字：", p2));
        }
        if !(p2.len() <= 9 && n10(&p2) >= 1 && n10(&p2) <= nk) {
            return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
        }
        let k = n10(&p2);
        if self.act_done(k) {
            return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
        }
        let (tpf, tpfull) = if drop { (self.task_text(&self.pf, PEND_MAX, false)?.0, B::new()) } else { self.task_proof()? };
        if far_tab(&self.htab) {
            // another machine's tab: only an action given to it
            let d = self.data();
            let (mut c, mut o) = (0, B::new());
            for l in lines(&d) {
                let (f, ok) = fields(l);
                if !ok {
                    continue;
                }
                let e = fd(&f, 5);
                if f[1] == b"act" {
                    c += 1;
                    if c == k {
                        o = after_bar(e).to_vec();
                        if o.is_empty() {
                            o = f[3].to_vec();
                        }
                    }
                } else if f[1] == b"give" {
                    if let Some(pz) = e.iter().position(|&c| c == b'|') {
                        if pz > 0 && crate::awk::num(&e[..pz]) == k as f64 {
                            o = e[pz + 1..].to_vec();
                        }
                    }
                }
            }
            if !(!o.is_empty() && (o == self.htab || o == last_part(&self.htab) || (!self.hagent.is_empty() && o == self.hagent))) {
                return die("usage", bb!("別台的格只能標派給自己的行動：行動 #", n(k), " 是 ", if o.is_empty() { "沒指定給誰".as_bytes().to_vec() } else { o }, " 的"));
            }
        }
        let tx = self.act_text(k);
        let (ha, ht) = (self.hagent.clone(), self.htab.clone());
        self.add(b"actdone", &tx, &n(k), Some((&ha, &ht)), &tpf)?;
        self.task_full(&bb!("行動 #", n(k), " 的驗證全文：", tpfull), "--proof")?;
        self.task_shots(&n(k))?;
        self.autotake(k)?;
        let mut keys = vec![bb!("task:", self.tn, ":act:", n(k))];
        keys.extend(self.evkeys(&[k], false));
        self.unqueue(&keys);
        // an action on a card waiting act:<this>: met (kit event act, not by a reply)
        let x = bb!(self.tn, "#", n(k));
        if crate::Kit::from_env().task_files().iter().any(|(id, d)| Card::from_bytes(id, d).waits_on(b"act", &x)) {
            let p3 = self.p3.clone();
            self.event(&[b"act", &x, &p3, b"--note", &office_cut(&bb!("#", self.tn, " 行動 #", n(k), "：", tx), 200)], &[("QUIET", b"1")]);
        }
        // another tab wrote it and was on this card minutes ago: told
        let d = self.data();
        let (mut c, mut w, mut tt) = (0, B::new(), std::collections::HashMap::<B, B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                c += 1;
                if c == k {
                    w = f[3].to_vec();
                }
            }
            if !f[3].is_empty() {
                tt.insert(f[3].to_vec(), f[0].to_vec());
            }
        }
        let (cw, cl): (B, Option<i64>) = if !w.is_empty() && w != self.htab { (w.clone(), Some(crate::awk::num(tt.get(&w).map(|v| v.as_slice()).unwrap_or(b"")) as i64)) } else { (B::new(), None) };
        let who = if !self.hagent.is_empty() { self.hagent.clone() } else if !self.htab.is_empty() { self.htab.clone() } else { "有人".into() };
        if drop {
            let mut seen: Vec<B> = Vec::new();
            for (ag, t) in self.drop_told(k) {
                if ag.is_empty() && t.is_empty() {
                    continue;
                }
                if (!t.is_empty() && t == self.htab) || (!ag.is_empty() && ag == self.hagent) {
                    continue;
                }
                let x = if t.is_empty() { ag.clone() } else { t.clone() };
                if seen.contains(&x) {
                    continue;
                }
                seen.push(x);
                let x = if ag.is_empty() { t.clone() } else { ag.clone() };
                self.wake1(&ag, &t, &bb!("告訴 ", x, "：行動 #", n(k), " 收掉了"), &bb!("[#", self.tn, "] ", who, " 把行動 #", n(k), " 收掉不做：", tx, "。原因：", self.wy, "。不同意就在卡上說（kit task say ", self.tn, " …），要做就再開一項"), &bb!("task:", self.tn, ":drop:", n(k)))?;
                if !self.json {
                    self.say(bb!("  告訴 ", x, if self.wok { bb!("（送給 ", self.wtab, "）") } else { "（沒送到）".into() }));
                }
            }
        } else if let Some(cl) = cl {
            let now = self.sh.now();
            if now - cl < 300 {
                if !self.json {
                    self.warn(bb!("行動 #", n(k), " 是 ", cw, " 寫的，它 ", n((self.sh.now() - cl) / 60), " 分鐘內才動過這張卡：已經告訴它，不對就再開一項"));
                }
                if self.hc_here() {
                    self.sh.tell_tier("digest", &cw, &bb!("[#", self.tn, "] ", who, " 把你寫的行動 #", n(k), " 標成做完了：", tx, "（不對就說一聲、再開一項）"), Some(&bb!("task:", self.tn, ":closed:", n(k))), None);
                }
            }
        }
        let (ch, woke) = self.card().wake(&n(k)).unwrap_or_default();
        let tag = self.tag(&ch);
        if !self.json {
            if drop {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 收掉了（", tpf, "）：", tx));
                for j in self.after_waiters(k) {
                    self.say(bb!("  行動 #", n(j), " 在等 #", n(k), "，#", n(k), " 收掉了不會叫醒它：改接別的行動用 kit task act ", self.tn, " ", n(j), " --after <行動>"));
                }
            } else {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 做完了：", tx));
            }
        }
        let mut a = B::new();
        for (j, ag, t, x) in woke {
            let who = if !ag.is_empty() { ag.clone() } else if !t.is_empty() { t.clone() } else { "你".into() };
            self.wake1(&ag, &t, &bb!("叫醒 ", who, " 做行動 #", n(j), "：", x), &bb!(tag, " 輪到你了：", x, "（等的 #", n(k), " 做完了）"), &bb!("task:", self.tn, ":act:", n(j)))?;
            let (t, ok) = (self.wtab.clone(), self.wok);
            if !a.is_empty() {
                a.extend_from_slice(b", ");
            }
            a.extend_from_slice(&bb!("{\"k\": ", n(j), ", \"agent\": ", json_or_null(&ag), ", \"tab\": ", json_or_null(&t), ", \"sent\": ", if ok { "true" } else { "false" }, "}"));
            if !self.json {
                let who = if !ag.is_empty() { ag.clone() } else if !t.is_empty() { t.clone() } else { "你".into() };
                self.say(bb!("  輪到行動 #", n(j), "（", who, "）：", x, if ok { bb!("（送給 ", t, "）") } else { "（沒送到）".into() }));
            }
        }
        if self.open_count() == 0 {
            for (ag, t) in self.takers() {
                if ag.is_empty() && t.is_empty() {
                    continue;
                }
                if (!t.is_empty() && t == self.htab) || (!ag.is_empty() && ag == self.hagent) {
                    if !self.json {
                        self.say(bb!("  行動都做完了：照卡上的驗證驗過就 kit task done ", self.tn, " \"下次怎麼改\" --proof \"…\"，還有事就加下一項"));
                    }
                    continue;
                }
                let x = if ag.is_empty() { t.clone() } else { ag.clone() };
                self.wake1(&ag, &t, &bb!("行動都做完了，告訴接卡的 ", x, " 收卡"), &bb!(tag, " 行動都做完了（最後一項 #", n(k), "：", tx, "）：照卡上的驗證驗過就 kit task done ", self.tn, " \"下次怎麼改\" --proof \"…\"，還有事就加下一項"), &bb!("task:", self.tn, ":alldone"))?;
                if !self.json {
                    self.say(bb!("  行動都做完了：告訴接卡的 ", x, if self.wok { bb!("（送給 ", self.wtab, "）") } else { "（沒送到）".into() }));
                }
            }
        }
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), ", \"woken\": [", a, "]}"));
        }
        Ok(())
    }
    /// who a drop tells: the one who wrote action K, then each that has the card (agent, tab)
    fn drop_told(&self, k: i64) -> Vec<(B, B)> {
        let d = self.data();
        let (mut c, mut o) = (0, Vec::new());
        let mut on: Vec<(B, (B, B))> = Vec::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            match f[1] {
                b"act" => {
                    c += 1;
                    if c == k {
                        o.push((B::new(), f[3].to_vec()));
                    }
                }
                b"take" | b"from" | b"off" => {
                    let w = if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) };
                    if f[1] == b"off" {
                        on.retain(|x| x.0 != w);
                    } else if let Some(x) = on.iter_mut().find(|x| x.0 == w) {
                        x.1 = (f[2].to_vec(), f[3].to_vec());
                    } else {
                        // shortcut: awk's for (w in on) order is its own; kept here in the order they took it
                        on.push((w, (f[2].to_vec(), f[3].to_vec())));
                    }
                }
                _ => {}
            }
        }
        o.extend(on.into_iter().map(|x| x.1));
        o
    }
    /// the ones that have the card (agent, tab), in the order they first took it
    fn takers(&self) -> Vec<(B, B)> {
        let d = self.data();
        let mut ord: Vec<B> = Vec::new();
        let mut on: std::collections::HashMap<B, (B, B)> = Default::default();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok || !matches!(f[1], b"take" | b"off" | b"from") {
                continue;
            }
            let w = if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) };
            if f[1] == b"off" {
                on.remove(&w);
            } else {
                if !ord.contains(&w) {
                    ord.push(w.clone());
                }
                on.insert(w, (f[2].to_vec(), f[3].to_vec()));
            }
        }
        ord.into_iter().filter_map(|w| on.get(&w).cloned()).collect()
    }
    /// task_autotake K : the card no one has taken and K given to this tab, now done or waiting: a take line
    fn autotake(&mut self, k: i64) -> R<()> {
        let d = self.data();
        let (mut c, mut o) = (0, B::new());
        let mut on: std::collections::HashSet<B> = Default::default();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            match f[1] {
                b"act" => {
                    c += 1;
                    if c == k {
                        o = after_bar(e).to_vec();
                        if o.is_empty() {
                            o = f[3].to_vec();
                        }
                    }
                }
                b"give" => {
                    if let Some(pz) = e.iter().position(|&c| c == b'|') {
                        if crate::awk::num(&e[..pz]) == k as f64 {
                            o = e[pz + 1..].to_vec();
                        }
                    }
                }
                b"take" | b"from" => {
                    on.insert(if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) });
                }
                b"off" => {
                    on.remove(&if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) });
                }
                _ => {}
            }
        }
        if !on.is_empty() {
            return Ok(());
        }
        if o.is_empty() || !(o == self.htab || o == last_part(&self.htab) || (!self.hagent.is_empty() && o == self.hagent)) {
            return Ok(());
        }
        self.add(b"take", b"", b"", None, b"")?;
        if !self.json {
            let w = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
            self.say(bb!("  這張卡還沒人接：記成 ", w, " 接（做它的行動）"));
        }
        Ok(())
    }

    // ---------- kit task new, take, set, done ----------
    fn flag(&self, f: &str) -> bool {
        self.flags.contains(&f)
    }
    fn new_cmd(&mut self, w0: &[u8]) -> R<()> {
        if !self.fm.is_empty() {
            return Err(Stop::Bail("from-msg")); // (--from-msg: a channel's message, bash's)
        }
        let (tx, _) = self.task_text(w0, PEND_MAX, false)?;
        let (ch, to) = (self.ch.clone(), self.to.clone());
        if !ch.is_empty() && !valid_name(&ch) {
            return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", ch));
        }
        if !to.is_empty() {
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
        }
        // task_make: the next number, taken with O_EXCL (set -C), the next one when another took it
        let tc = if !ch.is_empty() { ch } else { self.task_chan() };
        let nd = || die::<()>("no-write", bb!("寫不進 ", pb(&self.td)));
        if std::fs::create_dir_all(&self.td).is_err() {
            return nd();
        }
        let mut n0: i64 = std::fs::read_dir(&self.td)
            .map(|r| {
                r.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let f = e.file_name().into_encoded_bytes();
                        let s = f.strip_suffix(b".tsv")?.to_vec();
                        (digits(&s) && s[0] != b'0' && s.len() <= 18).then(|| n10(&s))
                    })
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0)
            + 1;
        let mut tries = 0;
        loop {
            let f = self.td.join(format!("{n0}.tsv"));
            if std::fs::OpenOptions::new().write(true).create_new(true).open(&f).is_ok() {
                break;
            }
            tries += 1;
            if tries >= 100 {
                return nd();
            }
            n0 += 1;
        }
        self.tn = n(n0);
        self.tf = self.td.join(format!("{n0}.tsv"));
        self.add(b"new", &tx, &tc, None, b"")?;
        if self.flag("priv") {
            self.add(b"set", b"1", b"private", None, b"")?;
        }
        if self.flag("bown") {
            self.add(b"set", b"1", b"byowner", None, b"")?;
        }
        if !to.is_empty() {
            let t = self.sh.agent_tab(&to).unwrap_or_default();
            self.add(b"take", b"", b"", Some((&to, &t)), b"")?;
            if !t.is_empty() {
                self.take_tab(&t, &self.tn.clone());
            }
        } else {
            self.task_split()?;
        }
        if self.json {
            let k = crate::Kit::from_env();
            put(false, &k.task_show(&self.tn).unwrap_or_default());
        } else {
            self.say(bb!("開了任務 #", self.tn, "：", tx));
            if !self.split.is_empty() {
                self.say(self.split.clone());
            }
        }
        Ok(())
    }
    /// task_chan : this folder's channel (the first whose repos= has its git repo), else the repo's name
    fn task_chan(&self) -> B {
        let mut r = env("KIT_REPO");
        if !valid_name(&r) {
            let Some(top) = cmd_out("git", &["rev-parse", "--show-toplevel"]) else { return B::new() };
            let b = last_part(&top).to_ascii_lowercase();
            let mut o = B::new();
            for c in b {
                let c = if c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' { c } else { b'-' };
                if !(c == b'-' && o.last() == Some(&b'-')) {
                    o.push(c);
                }
            }
            let st = o.iter().position(|&c| c != b'-').unwrap_or(o.len());
            let en = o.iter().rposition(|&c| c != b'-').map_or(st, |e| e + 1);
            r = o[st..en.max(st)].to_vec();
        }
        let mut chans = self.chan_conf();
        chans.sort();
        for (name, repos, _) in chans {
            if has(&bb!(",", repos, ","), &bb!(",", r, ",")) {
                return name;
            }
        }
        r
    }
    /// chan_conf : (name, repos, agents) of each channel office.conf names (a key twice: the first)
    fn chan_conf(&self) -> Vec<(B, B, B)> {
        let d = std::fs::read(self.sh.conf.join("office.conf")).unwrap_or_default();
        let mut v: Vec<(B, B, B, [bool; 2])> = Vec::new();
        for l in lines(&d) {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            let Some(r) = l.strip_prefix(b"channel.") else { continue };
            let Some(dot) = r.iter().position(|&c| c == b'.') else { continue };
            let nm = &r[..dot];
            if nm.is_empty() || !(nm[0].is_ascii_lowercase() || nm[0].is_ascii_digit()) || !nm.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
                continue;
            }
            let rest = &r[dot + 1..];
            let (fi, val) = if let Some(x) = rest.strip_prefix(b"repos=") {
                (0, x)
            } else if let Some(x) = rest.strip_prefix(b"agents=") {
                (1, x)
            } else if rest.starts_with(b"lead=") {
                (2, &b""[..])
            } else {
                continue;
            };
            let i = match v.iter().position(|x| x.0 == nm) {
                Some(i) => i,
                None => {
                    v.push((nm.to_vec(), B::new(), B::new(), [false; 2]));
                    v.len() - 1
                }
            };
            if fi < 2 && !v[i].3[fi] {
                v[i].3[fi] = true;
                if fi == 0 {
                    v[i].1 = val.to_vec();
                } else {
                    v[i].2 = val.to_vec();
                }
            }
        }
        v.into_iter().map(|x| (x.0, x.1, x.2)).collect()
    }
    /// task_split : this tab started the card in a channel with other members: a split-work meeting is due (a splitdue line)
    fn task_split(&mut self) -> R<()> {
        self.split = B::new();
        if self.htab.is_empty() {
            return Ok(());
        }
        let ch = self.chan();
        if ch.is_empty() {
            return Ok(());
        }
        let ag = self.chan_conf().into_iter().find(|x| x.0 == ch).map(|x| x.2).unwrap_or_default();
        let mut a: Vec<B> = Vec::new();
        for x in ag.split(|&c| c == b',') {
            if x.iter().any(|&c| !is_space(c)) && x != self.hagent.as_slice() && !a.iter().any(|y| y == x) && a.len() < 6 {
                a.push(x.to_vec());
            }
        }
        if a.is_empty() {
            return Ok(());
        }
        let d = self.data();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            let e = fd(&f, 5);
            if ok && ((f[1] == b"meet" && f[4] == "分工".as_bytes()) || (f[1] == b"act" && e.iter().position(|&c| c == b'|').is_some_and(|p| p + 1 < e.len())) || (f[1] == b"set" && e == b"event") || f[1] == b"splitdue") {
                return Ok(());
            }
        }
        self.add(b"splitdue", b"", b"", None, b"")?;
        self.split = bb!("這一輪停下來時還沒派人，就在 #", ch, " 開分工會議（問 ", a.join("、".as_bytes()), "）；先派好（kit task act ", self.tn, " \"…\" --agent …）就不開會，只在 #", ch, " 說誰做什麼");
        Ok(())
    }
    /// task_take_tab TABID N : the tab's tab.tsv says task N (N empty: none; a tab on another machine: its kit does that)
    fn take_tab(&self, tab: &[u8], v: &[u8]) {
        if far_tab(tab) {
            return;
        }
        let d = self.sh.tab_dir(tab);
        let f = d.join("tab.tsv");
        let ok = std::fs::create_dir_all(&d).is_ok() && (f.is_file() || std::fs::write(&f, bb!("agent\t\nmade\t", n(self.sh.now()), "\n")).is_ok()) && {
            match std::fs::read(&f) {
                Ok(x) => {
                    let mut o = B::new();
                    let mut done = false;
                    for l in lines(&x) {
                        if l.split(|&c| c == b'\t').next() == Some(b"task") {
                            if !done {
                                o.extend_from_slice(&bb!("task\t", v, "\n"));
                            }
                            done = true;
                        } else {
                            o.extend_from_slice(&bb!(l, "\n"));
                        }
                    }
                    if !done {
                        o.extend_from_slice(&bb!("task\t", v, "\n"));
                    }
                    let tmp = d.join(format!("tab.tsv.{}", std::process::id()));
                    std::fs::write(&tmp, &o).is_ok() && std::fs::rename(&tmp, &f).is_ok()
                }
                Err(_) => false,
            }
        };
        if !ok {
            self.warn(bb!("寫不進 ", pb(&d), "/tab.tsv"));
        }
    }
    fn take_cmd(&mut self) -> R<()> {
        if self.np != 1 {
            return usage();
        }
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        if self.htab.is_empty() {
            return die("no_tab", "不知道是哪一格：kit task take 要在 Herdr 的格子裡跑".into());
        }
        let ht = self.htab.clone();
        let tn = self.tn.clone();
        if self.flag("off") {
            self.add(b"off", b"", b"", None, b"")?;
            if self.sh.tab_get(&ht, b"task") == tn {
                self.take_tab(&ht, b"");
            }
            self.say(bb!("放下任務 #", tn));
        } else {
            self.add(b"take", b"", b"", None, b"")?;
            self.take_tab(&ht, &tn);
            self.task_split()?;
            self.say(bb!("接下任務 #", tn, "（這格的 task 是 ", tn, "）"));
            if !self.split.is_empty() {
                self.say(self.split.clone());
            }
        }
        Ok(())
    }
    fn set_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let (p2, w2) = (self.p2.clone(), self.w2.clone());
        let tx = match p2.as_slice() {
            b"state" => {
                if !matches!(w2.as_slice(), b"new" | b"doing" | b"review" | b"verify" | b"done") {
                    return die("usage", bb!("狀態只能是 new、doing、review、verify、done：", w2));
                }
                w2
            }
            b"channel" => {
                if !valid_name(&w2) {
                    return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", w2));
                }
                w2
            }
            b"title" => self.task_text(&w2, PEND_MAX, false)?.0,
            b"goal" | b"verify" | b"why" | b"bounds" => self.task_text(&w2, TASK_MAX, false)?.0,
            b"sent" | b"reviewed" | b"live" => return Err(Stop::Bail("set-sha")), // (a sha, a file's hash, git: bash's)
            _ => return usage(),
        };
        self.add(b"set", &tx, &p2, None, b"")?;
        self.say(bb!("任務 #", self.tn, " 的 ", p2, " 改成：", tx));
        Ok(())
    }
    fn done_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let (tpf, tpfull) = self.task_proof()?;
        let (tx, _) = self.task_text(&self.w1, TASK_MAX, false)?;
        let all = self.flag("all");
        let mut x = B::new();
        for (k, o, w, t) in self.task_open() {
            x.extend_from_slice(&bb!("#", n(k), " ", t, "（", if o.is_empty() { "沒指定給誰".as_bytes().to_vec() } else { o }, if w.is_empty() { B::new() } else { bb!("，等 ", w) }, "）、"));
        }
        let xs = x.strip_suffix("、".as_bytes()).unwrap_or(&x).to_vec();
        if !x.is_empty() && !all {
            return die("usage", bb!("任務 #", self.tn, " 還有沒做完的行動：", xs, "。先標做完（kit task act ", self.tn, " K done --proof …），別格的請它標或改派（kit task act ", self.tn, " K --agent …）；真的整張不做了，加 --all 一起關"));
        }
        let d = self.data();
        let mut y = B::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && (f[1] == b"reply" || f[1] == b"fyi") && f[2].is_empty() && f[3].is_empty() && !f[4].starts_with("事件：".as_bytes()) && !f[4].starts_with("巡邏：".as_bytes()) && ["也要", "一定要", "還要", "記得要", "務必", "必須"].iter().any(|w| has(f[4], w.as_bytes())) {
                y.extend_from_slice(&bb!("「", &f[4][..f[4].len().min(120)], "」"));
            }
        }
        if !y.is_empty() && !self.flag("met") && !all {
            return die("usage", bb!("任務 #", self.tn, " 站長在卡上要求過：", y, "。每一項都做到了再收（--proof 寫怎麼驗的），再加 --met；還沒做到就加成行動（kit task act ", self.tn, " \"…\"）"));
        }
        let (ha, ht) = (self.hagent.clone(), self.htab.clone());
        self.add(b"done", &tx, b"", Some((&ha, &ht)), &tpf)?;
        self.task_full(&bb!("驗證全文：", tpfull), "--proof")?;
        // its questions to jay still open go with it (not its 驗收)
        let d = self.data();
        let mut asks: Vec<B> = Vec::new();
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if digits(fd(&f, 0)) && fd(&f, 1) == b"ask" && !fd(&f, 5).is_empty() && !fd(&f, 4).starts_with("驗收".as_bytes()) {
                asks.push(fd(&f, 5).to_vec());
            }
        }
        asks.sort();
        asks.dedup();
        let mut yq: Vec<B> = Vec::new();
        for k in asks {
            if k.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) || !self.pd.join(p(&k)).is_file() {
                continue;
            }
            if self.kit(&[b"pending", b"done", &k], &[("QUIET", b"1")]) {
                yq.push(k);
            }
        }
        let mut keys = vec![bb!("task:", self.tn, ":patrol")];
        let (mut c, mut ws) = (0, Vec::<B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                c += 1;
                keys.push(bb!("task:", self.tn, ":act:", n(c)));
            } else if f[1] == b"wait" && !ws.contains(&f[4].to_vec()) {
                ws.push(f[4].to_vec());
                keys.push(bb!("task:", self.tn, ":event:", f[4]));
            }
        }
        let more: Vec<B> = self.evkeys(&[], true).into_iter().filter(|k| !keys.contains(k)).collect();
        keys.extend(more);
        self.unqueue(&keys);
        for (t, _) in self.tabs().1 {
            if !t.is_empty() && self.sh.tab_get(&t, b"task") == self.tn {
                self.take_tab(&t, b"");
            }
        }
        self.say(bb!("任務 #", self.tn, " 做完了，記下了下次怎麼改"));
        if !x.is_empty() {
            self.say(bb!("沒做完的行動跟著關了（不會再叫醒、不會再列）：", xs));
        }
        if !yq.is_empty() {
            self.say(bb!("卡上還沒回的題跟著收了：", yq.join("、".as_bytes())));
        }
        Ok(())
    }

    // ---------- waits ----------
    /// wait_spec KIND:KEY [ETA] : wkind wkey weta wnext
    fn wait_spec(&mut self) -> R<()> {
        let mut w = self.wt.clone();
        self.wnext = false;
        if (w.starts_with(b"ci:") || w.starts_with(b"scratch:")) && w.ends_with(b"@next") {
            self.wnext = true;
            w.truncate(w.len() - 5);
        }
        let Some(c) = w.iter().position(|&c| c == b':') else {
            return die("usage", bb!("--wait 要寫成 種類:鍵（ci:<sha>、pr:<號碼>、deploy:<PR 號碼>、review:<sha>、ask:<名字>、on:<名字>、act:<卡>#<行動>、time:<HH:MM、明天 HH:MM、12/10 15:30>）：", w));
        };
        self.wkind = w[..c].to_vec();
        let key = w[c + 1..].to_vec();
        self.wait_key(&key)?;
        let e = self.eta.clone();
        self.weta = if e.is_empty() {
            match self.wkind.as_slice() {
                b"ci" | b"scratch" => Some(40),
                b"pr" => Some(60),
                b"review" | b"deploy" => Some(180),
                _ => None,
            }
        } else if !digits(&e) {
            return die("usage", bb!("--eta 只能是數字（分鐘）：", e));
        } else if self.wkind == b"time" {
            return die("usage", "time 不用 --eta：時間到了就叫醒".into());
        } else if e.len() <= 5 && n10(&e) >= 1 {
            Some(n10(&e))
        } else {
            return die("usage", bb!("--eta 要 1 到 99999 分鐘：", e));
        };
        Ok(())
    }
    /// wait_key KIND KEY : wkey, the key as kept
    fn wait_key(&mut self, key: &[u8]) -> R<()> {
        let kind = self.wkind.clone();
        let bad = || die::<()>("usage", bb!("不對的鍵：", kind, ":", key, "（ci、scratch、review：7 到 40 位的 sha，或檔案的整串 sha256（64 位）；pr、deploy：PR 號碼；ask：kit pending 的名字、agent、格子或 <機器>/<格>；on：小寫英文字母、數字、-，最多 40 個字；act：<卡>#<行動>（同一張卡 #<行動>）；time：HH:MM、明天 HH:MM、12/10 15:30、2026-12-10 15:30 或 Unix 秒）"));
        self.wkey = key.to_vec();
        match kind.as_slice() {
            b"ci" | b"scratch" | b"review" => {
                if key.is_empty() || !key.iter().all(u8::is_ascii_hexdigit) || key.len() < 7 || (key.len() > 40 && !(kind.as_slice() == b"review" && key.len() == 64)) {
                    return bad();
                }
                self.wkey = key.iter().map(|&c| if (b'A'..=b'F').contains(&c) { c + 32 } else { c }).collect();
            }
            b"pr" | b"deploy" => {
                if !digits(key) || key[0] == b'0' || key.len() > 9 {
                    return bad();
                }
            }
            b"ask" => {
                self.wkey = self.sh.addr_here(key);
                if !far_tab(key) && (key.is_empty() || key[0] == b'.' || key.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c)))) {
                    return bad();
                }
                if key.len() > 64 {
                    return bad();
                }
            }
            b"on" => {
                if key.is_empty() || key.iter().any(|&c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')) || key.len() > 40 {
                    return bad();
                }
            }
            b"act" => {
                // <card>#<action>, done or dropped; #<action>: this card (act_cmd adds it)
                let Some(h) = key.iter().position(|&c| c == b'#') else { return bad() };
                let (x, nn) = (&key[..h], &key[h + 1..]);
                if x.iter().chain(nn).any(|c| !c.is_ascii_digit()) || nn.is_empty() || x.len() > 9 || nn.len() > 9 || n10(nn) < 1 || (!x.is_empty() && n10(x) < 1) {
                    return bad();
                }
                self.wkey = bb!(if x.is_empty() { B::new() } else { n(n10(x)) }, "#", n(n10(nn)));
            }
            b"time" => {
                let mut x = key;
                let (mt, jt) = ("明天".as_bytes(), "今天".as_bytes());
                let d = if x.starts_with(mt) { Some(86400) } else if x.starts_with(jt) { Some(0) } else { None };
                if d.is_some() {
                    x = x.strip_prefix(mt).unwrap_or(x);
                    x = x.strip_prefix(jt).unwrap_or(x);
                    x = x.strip_prefix(b" ").unwrap_or(x);
                }
                if d.is_none() && x.len() >= 9 && x.len() <= 11 && digits(x) {
                    self.wkey = n(n10(x));
                } else if let Some((h, m)) = hhmm(x) {
                    let v = date(&["+%s %H %M %S"]).unwrap_or_default();
                    let f: Vec<i64> = v.split_whitespace().map(|w| n10(w.as_bytes())).collect();
                    let (s0, hh, mm, ss) = (f.first().copied().unwrap_or(0), f.get(1).copied().unwrap_or(0), f.get(2).copied().unwrap_or(0), f.get(3).copied().unwrap_or(0));
                    let mut k = s0 - hh * 3600 - mm * 60 - ss + h * 3600 + m * 60;
                    match d {
                        Some(d) => k += d,
                        None if k <= s0 => k += 86400,
                        None => {}
                    }
                    self.wkey = n(k);
                } else if let (None, Some((y, mo, da, h, mi))) = (d, Self::ymd(x)) {
                    let y = if y < 0 { n10(date(&["+%Y"]).unwrap_or_default().as_bytes()) } else { y };
                    let xs = format!("{y:04}-{mo:02}-{da:02} {h:02}:{mi:02}");
                    let w = date(&["-j", "-f", "%Y-%m-%d %H:%M:%S", &format!("{xs}:00"), "+%s"]).or_else(|| date(&["-d", &xs, "+%s"])).unwrap_or_default();
                    let back = if w.is_empty() { None } else { date(&["-r", &w, "+%Y-%m-%d %H:%M"]).or_else(|| date(&["-d", &format!("@{w}"), "+%Y-%m-%d %H:%M"])) };
                    if w.is_empty() || back.as_deref() != Some(xs.as_str()) {
                        return bad();
                    }
                    self.wkey = w.into_bytes();
                } else {
                    return bad();
                }
            }
            _ => return die("usage", bb!("等的種類只能是 ci、scratch、pr、deploy、review、ask、on、act、time：", kind)),
        }
        Ok(())
    }
    /// re3 YYYY[-/]M[-/]D[ T]+H:MM, re4 M/D +H:MM (year -1: this year)
    fn ymd(x: &[u8]) -> Option<(i64, i64, i64, i64, i64)> {
        let s = s(x);
        let num = |t: &str, a: usize, b: usize| t.len() >= a && t.len() <= b && t.bytes().all(|c| c.is_ascii_digit());
        // re3
        if s.len() > 4 && s.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
            let y = &s[..4];
            let r = &s[4..];
            if let Some(sep) = r.chars().next().filter(|c| *c == '-' || *c == '/') {
                let r = &r[1..];
                if let Some(i) = r.find(['-', '/']) {
                    let _ = sep;
                    let (mo, r) = (&r[..i], &r[i + 1..]);
                    if let Some(j) = r.find([' ', 'T']) {
                        let (da, r) = (&r[..j], &r[j..]);
                        let r = r.trim_start_matches([' ', 'T']);
                        if num(mo, 1, 2) && num(da, 1, 2) {
                            if let Some((h, m)) = hhmm(r.as_bytes()) {
                                return Some((n10(y.as_bytes()), n10(mo.as_bytes()), n10(da.as_bytes()), h, m));
                            }
                        }
                    }
                }
            }
        }
        // re4
        let i = s.find('/')?;
        let (mo, r) = (&s[..i], &s[i + 1..]);
        let j = r.find(' ')?;
        let (da, r) = (&r[..j], r[j..].trim_start_matches(' '));
        if num(mo, 1, 2) && num(da, 1, 2) {
            let (h, m) = hhmm(r.as_bytes())?;
            return Some((-1, n10(mo.as_bytes()), n10(da.as_bytes()), h, m));
        }
        None
    }
    /// wait_show KIND:KEY : for people
    fn wait_show(&self, w: &[u8]) -> B {
        if let Some(k) = w.strip_prefix(b"time:") {
            let x = s(k);
            let Some(v) = date(&["-d", &format!("@{x}"), "+%m/%d %H:%M"]).or_else(|| date(&["-r", &x, "+%m/%d %H:%M"])) else { return w.to_vec() };
            let v = v.strip_prefix('0').unwrap_or(&v).to_string();
            let v = v.replacen("/0", "/", 1);
            return bb!("time:", v);
        }
        if let Some(k) = w.strip_prefix(b"ask:") {
            if k.first() == Some(&b't') && k.get(1).is_some_and(u8::is_ascii_digit) {
                let m = if k.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) { self.sh.office_get("machine") } else { B::new() };
                return bb!("ask:", if m.is_empty() { B::new() } else { bb!(m, "/") }, k);
            }
        }
        if let Some(k) = w.strip_prefix(b"act:") {
            if let Some(h) = k.iter().position(|&c| c == b'#') {
                return bb!("#", &k[..h], " 行動 ", &k[h + 1..], " 做完");
            }
        }
        w.to_vec()
    }
    /// task_wait K : a wait line for action K (its eta), what came before it said; wsay
    fn task_wait(&mut self, k: i64) -> R<()> {
        let now = self.sh.now();
        let dl: B = if self.wkind == b"time" {
            self.wsay = "，到了就叫醒".into();
            self.wkey.clone()
        } else if let Some(e) = self.weta {
            self.wsay = bb!("，預計 ", n(e), " 分鐘內");
            n(now + e * 60)
        } else {
            self.wsay = B::new();
            B::new()
        };
        let mut keys = vec![bb!("task:", self.tn, ":act:", n(k))];
        keys.extend(self.evkeys(&[k], false));
        self.unqueue(&keys);
        // om: the wait it had, met (awk: P from the last line it took, the kinds of every line)
        let d = self.data();
        let (mut pp, mut w, mut m) = (B::new(), B::new(), false);
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok {
                pp = pbar(fd(&f, 5), 1).to_vec();
            }
            let pk = crate::awk::num(&pp) == k as f64;
            if fd(&f, 1) == b"wait" && pk {
                w = fd(&f, 4).to_vec();
                m = false;
            }
            if fd(&f, 1) == b"met" && pk {
                m = true;
            }
        }
        let om = if m && !w.is_empty() { w } else { B::new() };
        let wk = bb!(self.wkind, ":", self.wkey);
        self.add_at(Some(now), b"wait", &wk, &bb!(n(k), "|", dl), None, b"")?;
        if !om.is_empty() {
            self.notice(&bb!("行動 #", n(k), " 等的 ", self.wait_show(&om), " 到了，改等 ", self.wait_show(&wk)), b"")?;
        }
        if self.wkind == b"ask" && om == wk {
            // (#152 action 65: its answer came; the same ask again waits for nothing new)
            self.wsay.extend_from_slice("；它剛回過，要等的是哪件？改用 --wait act:#k 或 time:".as_bytes());
        }
        let tree = |k: &[u8]| -> B {
            let t = cmd_out("git", &["rev-parse", "--verify", "--quiet", &format!("{}^{{tree}}", s(k))]).unwrap_or_default();
            if t.is_empty() {
                B::new()
            } else {
                bb!(" ", t)
            }
        };
        if self.wkind == b"review" {
            let wk2 = self.wkey.clone();
            self.add(b"set", &bb!(wk2, tree(&wk2)), b"sent", None, b"")?;
            if !self.rvf.is_empty() {
                self.notice(&bb!("送審的檔 ", self.rvf, " 的 sha256 是 ", wk2, "：審的格回「", wk2, " 給過」（整串 64 碼）才算過（#275）"), b"")?;
            }
        }
        if self.wkind == b"act" {
            // that action done before this wait: met now (its drop: drop)
            let h = self.wkey.iter().position(|&c| c == b'#').unwrap_or(0);
            let (c, kk) = (self.wkey[..h].to_vec(), crate::awk::num(&self.wkey[h + 1..]));
            let d = std::fs::read(self.td.join(format!("{}.tsv", s(&c)))).unwrap_or_default();
            let r = lines(&d).find_map(|l| {
                let (f, ok) = fields(l);
                (ok && f[1] == b"actdone" && crate::awk::num(fd(&f, 5)) == kk).then(|| (if fd(&f, 6).starts_with("不做：".as_bytes()) { "drop" } else { "done" }, f[0].to_vec()))
            });
            if let Some((r, at)) = r {
                let wk2 = bb!("act:", self.wkey);
                self.add(b"met", &bb!("設等待前就做完了：", self.wait_show(&wk2)), &bb!(n(k), "|", r), None, b"")?;
                self.wsay = bb!("；已經", if r == "drop" { "收掉" } else { "做完" }, "了（", wait_hm(&at), "），不用等，現在就做");
            }
            return Ok(());
        }
        if self.wnext {
            self.wsay = bb!(self.wsay, "，等下一次結果（之前的不算）");
            return Ok(());
        }
        let ev = self.td.join("events.tsv");
        if !matches!(self.wkind.as_slice(), b"ci" | b"scratch" | b"review") || !ev.is_file() {
            return Ok(());
        }
        let e = std::fs::read(&ev).unwrap_or_default();
        let (mut r, mut t) = (B::new(), B::new());
        for l in lines(&e) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if fd(&f, 1) == self.wkind.as_slice() && (crate::awk::index(fd(&f, 2), &self.wkey) == 1 || crate::awk::index(&self.wkey, fd(&f, 2)) == 1) {
                r = fd(&f, 3).to_vec();
                t = fd(&f, 0).to_vec();
            }
        }
        if r != b"ok" && r != b"fail" {
            return Ok(());
        }
        let k7 = self.wkey[..self.wkey.len().min(7)].to_vec();
        self.add(b"met", &bb!("設等待前就到了：", self.wkind, " ", k7, " ", event_word(&r), "（", wait_hm(&t), "）"), &bb!(n(k), "|", r), None, b"")?;
        if self.wkind == b"review" && r == b"ok" {
            let wk2 = self.wkey.clone();
            self.add(b"set", &bb!(wk2, tree(&wk2)), b"reviewed", None, b"")?;
        }
        self.wsay = bb!("；已經", event_word(&r), "了（", wait_hm(&t), "），不用等，現在就做");
        if r == b"fail" && matches!(self.wkind.as_slice(), b"ci" | b"scratch") {
            self.wsay = bb!(self.wsay, "（重跑同一個 sha：--wait ", self.wkind, ":", k7, "@next 等下一次結果）");
        }
        Ok(())
    }
    /// task_askwho K : action K waits ask:<a tab or agent>: that one told who waits for its reply
    fn askwho(&mut self, k: i64) -> R<()> {
        if self.wkind != b"ask" || self.pd.join(p(&self.wkey)).exists() {
            return Ok(());
        }
        let wk = self.wkey.clone();
        let t = match self.sh.agent_tab(&wk) {
            Some(t) => t,
            None => {
                if wk.first() == Some(&b't') && wk.get(1).is_some_and(u8::is_ascii_digit) {
                    if wk.iter().any(|c| !(c.is_ascii_digit() || c.is_ascii_lowercase())) {
                        return Ok(());
                    }
                    wk.clone()
                } else {
                    return Ok(());
                }
            }
        };
        if t == self.htab {
            return Ok(());
        }
        // (the same wait set again within the hour: told then, not again; #152 action 65)
        let (w, lim, d) = (bb!("ask:", wk), self.sh.now() - 3600, self.data());
        let (mut c, mut pt, mut y) = (false, 0i64, false);
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"wait" && crate::awk::num(pbar(fd(&f, 5), 1)) == k as f64 && f[4] == w.as_slice() {
                if c && pt >= lim {
                    y = true;
                }
                c = true;
                pt = crate::awk::num(f[0]) as i64;
            }
        }
        if y {
            return Ok(());
        }
        let x = self.act_text(k);
        let ch = self.chan();
        let who = if !self.hagent.is_empty() { self.hagent.clone() } else if !self.htab.is_empty() { self.htab.clone() } else { "有人".into() };
        let tag = self.tag(&ch);
        self.wake1(b"", &t, &bb!("告訴 ", wk, "：行動 #", n(k), " 在等它回"), &bb!(tag, " ", who, " 在等你回（行動 #", n(k), "）：", x, "（回答時：kit task say ", self.tn, " --kind reply --answers ", n(k), " \"…\"；只回進度不加 --answers）"), &bb!("task:", self.tn, ":ask:", n(k)))
    }
}

/// sha256sum < FILE (else shasum -a 256): its hex, as bash's file_hash reads it
fn sha256_of(f: std::fs::File) -> B {
    let (c, a): (&str, &[&str]) = if in_path("sha256sum").is_some() { ("sha256sum", &[]) } else { ("shasum", &["-a", "256"]) };
    let o = Command::new(c).args(a).stdin(f).stderr(Stdio::inherit()).output().map(|o| o.stdout).unwrap_or_default();
    o.split(|&c| c == b'\n').next().unwrap_or(b"").to_vec()
}

/// str_of KEY JSON : the first "KEY": "value" string's value
fn str_of(k: &[u8], j: &[u8]) -> B {
    let pat = bb!("\"", k, "\"");
    let mut i = 0;
    while let Some(pz) = index_of(&j[i..], &pat) {
        let mut q = i + pz + pat.len();
        while q < j.len() && is_space(j[q]) {
            q += 1;
        }
        if j.get(q) == Some(&b':') {
            q += 1;
            while q < j.len() && is_space(j[q]) {
                q += 1;
            }
            if j.get(q) == Some(&b'"') {
                if let Some(e) = j[q + 1..].iter().position(|&c| c == b'"') {
                    return j[q + 1..q + 1 + e].to_vec();
                }
            }
        }
        i = i + pz + 1;
    }
    B::new()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        assert_eq!(said_names("好了，等 home/t2 審，請 t3 看，給 qa 審".as_bytes()), vec![b"home/t2".to_vec(), b"t3".to_vec(), b"qa".to_vec()]);
        assert_eq!(said_names("等 t2 看".as_bytes()), Vec::<B>::new());
        assert!(why_left("不做了了".as_bytes()).is_empty());
        assert_eq!(why_left("跟 #3 重複，那邊做了".as_bytes()), "跟#3重複那邊做了".as_bytes());
        assert!(mach_path(b"mac:/a/b") && mach_path(b"ab:C:x") && !mach_path(b"m:/a") && !mach_path(b"/a:/b"));
        assert_eq!(hhmm(b"9:05"), Some((9, 5)));
        assert_eq!(hhmm(b"24:00"), None);
        assert_eq!(Run::ymd(b"2026-12-10 15:30"), Some((2026, 12, 10, 15, 30)));
        assert_eq!(Run::ymd(b"12/10 15:30"), Some((-1, 12, 10, 15, 30)));
        assert_eq!(str_of(b"path", br#"{"ok": true, "path" : "/a/b"}"#), b"/a/b".to_vec());
        assert_eq!(shot_base(b"/x/.a b.png"), b"a_b.png".to_vec());
    }
}
