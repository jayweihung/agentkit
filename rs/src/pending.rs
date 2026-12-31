//! The questions that wait for the owner ($KIT_CONF/notes/pending/<id>), read as unix/kit's pend_read reads them,
//! and kit pending --json's lines (pend_json, pend_answered).

use crate::awk::{self, num};
use crate::card::B;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub id: B,
    pub s1: B,
    pub pid: B,
    pub dir: B,
    pub at: B,
    pub what: B,
    pub up: B,
    pub tab: B,
    pub agent: B,
    pub choices: Vec<B>,
    pub sign: bool,
    pub fyi: bool,
    pub block: bool,
    pub say: B,
    pub tin: B,
    pub def: B,
    pub auto: B,
    pub pages: Vec<B>,
    pub steps: Vec<B>,
    pub check: B,
    pub chkwhat: B,
    pub chkres: B,
    pub then: B,
    pub how: B,
    pub notask: B,
    /// (#1097) --shot's, their names in the card's <N>.shots; --no-shot's why
    pub shots: Vec<B>,
    pub noshot: B,
}

/// (#297 H3) the questions only jay's signature answers: their names start with one of these, plus what root lists in
/// SIGN_LIST (one prefix a line, like `real-`), read only when root owns it and its folder and neither is writable here.
/// A question that matches needs the signature however it was written (its `\tsign` line or not).
pub const SIGN_BUILTIN: [&str; 7] = ["real-", "key-", "secret-", "dbw-", "del-", "money-", "sec-"];
pub const SIGN_LIST: &str = "/etc/herdr/sign-prefixes";
/// the prefixes a list's bytes give: a line of letters, digits and `_` ending in `-` (spaces around it dropped); the rest not
pub fn sign_list_parse(d: &[u8]) -> Vec<B> {
    d.split(|&c| c == b'\n')
        .map(|l| l.trim_ascii())
        .filter(|l| l.len() >= 2 && l.ends_with(b"-") && l[..l.len() - 1].iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
        .map(<[u8]>::to_vec)
        .collect()
}
/// the prefixes here: SIGN_BUILTIN and root's SIGN_LIST (once a run)
pub fn sign_prefixes() -> &'static [B] {
    static P: std::sync::OnceLock<Vec<B>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let mut v: Vec<B> = SIGN_BUILTIN.iter().map(|x| x.as_bytes().to_vec()).collect();
        #[cfg(unix)]
        {
            use crate::os::MetadataExt;
            let f = Path::new(SIGN_LIST);
            let dir = f.parent().unwrap_or(Path::new("/"));
            let root = |x: &Path| std::fs::symlink_metadata(x).is_ok_and(|m| m.uid() == 0);
            if f.is_file() && root(f) && !writable(f) && root(dir) && !writable(dir) {
                for x in sign_list_parse(&crate::nf::read(f).unwrap_or_default()) {
                    if !v.contains(&x) {
                        v.push(x);
                    }
                }
            }
        }
        v
    })
}
/// question ID needs jay's signature by its name
pub fn needs_sign(id: &[u8]) -> bool {
    sign_prefixes().iter().any(|x| id.starts_with(x))
}

/// pend_read's fields of one file's bytes (its process not looked at: `alive` does that); a name root's list (or kit's own)
/// says needs a signature: sign
pub fn parse(id: &[u8], data: &[u8]) -> Item {
    let mut p = parse_file(id, data);
    p.sign |= needs_sign(id);
    p
}
fn parse_file(id: &[u8], data: &[u8]) -> Item {
    let mut p = Item { id: id.to_vec(), ..Default::default() };
    let data: B = data.iter().copied().filter(|&c| c != 0).collect(); // (bash's read drops NUL bytes)
    let mut d: &[u8] = &data;
    if d.last() == Some(&b'\n') {
        d = &d[..d.len() - 1];
    }
    if data.is_empty() {
        return p;
    }
    for (n, l) in d.split(|&c| c == b'\n').enumerate() {
        let l = l.to_vec();
        match n + 1 {
            1 => p.s1 = l,
            2 => p.pid = l,
            3 => p.dir = l,
            4 => p.at = l,
            5 => p.what = l,
            6 => p.up = l.into_iter().filter(|c| c.is_ascii_digit() || *c == b' ').collect(),
            7 => p.tab = l,
            8 => p.agent = l,
            _ => {
                let rest = |k: &[u8]| -> Option<B> {
                    let pre = [b"\t", k, b"\t"].concat();
                    l.starts_with(&pre).then(|| l[pre.len()..].to_vec())
                };
                if l == b"\tsign" {
                    p.sign = true;
                } else if l == b"\tfyi" {
                    p.fyi = true;
                } else if l == b"\tblocking" {
                    p.block = true;
                } else if let Some(v) = rest(b"say") {
                    p.say = v;
                } else if let Some(v) = rest(b"in") {
                    p.tin = v;
                } else if let Some(v) = rest(b"default") {
                    p.def = v;
                } else if let Some(v) = rest(b"auto") {
                    p.auto = v;
                } else if let Some(v) = rest(b"page") {
                    p.pages.push(v);
                } else if let Some(v) = rest(b"step") {
                    p.steps.push(v);
                } else if let Some(v) = rest(b"check") {
                    p.check = v;
                } else if let Some(v) = rest(b"checkwhat") {
                    p.chkwhat = v;
                } else if let Some(v) = rest(b"checkres") {
                    p.chkres = v;
                } else if let Some(v) = rest(b"then") {
                    p.then = v;
                } else if let Some(v) = rest(b"how") {
                    p.how = v;
                } else if let Some(v) = rest(b"notask") {
                    p.notask = v;
                } else if let Some(v) = rest(b"shot") {
                    p.shots.push(v);
                } else if let Some(v) = rest(b"noshot") {
                    p.noshot = v;
                } else if l.is_empty() || l[0] == b'\t' {
                } else {
                    p.choices.push(l);
                }
            }
        }
    }
    p
}

/// pend_ids: the files in the folder (not .tmp, not hidden), in byte order.
pub fn ids(dir: &Path) -> Vec<B> {
    let mut v: Vec<B> = match crate::nf::read_dir(dir) {
        Ok(r) => r
            .filter_map(|e| e.ok())
            .filter(|e| std::fs::metadata(e.path()).map_or(false, |m| m.is_file()))
            .map(|e| e.file_name().into_encoded_bytes())
            .filter(|n| !n.starts_with(b".") && !n.ends_with(b".tmp"))
            .collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v
}

/// kill -0 PID
pub fn alive(pid: &[u8]) -> bool {
    kill0(pid) || (blind() && !pid.is_empty() && pid.iter().all(u8::is_ascii_digit))
}
/// GPT's sandbox on Linux shows none of the programs outside it: whether one is there cannot be told, and one taken for gone would
/// have its cell taken for closed. (Set by kit open; one that takes it away fools itself alone)
pub(crate) fn blind() -> bool {
    cfg!(target_os = "linux") && std::env::var_os(BLIND).is_some()
}
pub(crate) const BLIND: &str = "KIT_NO_PIDS";

/// [ -w DIR ] (Windows: not read-only)
#[cfg(windows)]
pub fn writable(d: &Path) -> bool {
    std::fs::metadata(d).is_ok_and(|m| !m.permissions().readonly())
}
/// [ -w DIR ]
#[cfg(unix)]
pub fn writable(d: &Path) -> bool {
    extern "C" {
        fn access(p: *const std::os::raw::c_char, m: i32) -> i32;
    }
    use crate::os::OsStrExt;
    let Ok(c) = std::ffi::CString::new(d.as_os_str().as_bytes()) else { return false };
    unsafe { access(c.as_ptr(), 2) == 0 }
}

#[cfg(unix)]
fn kill0(pid: &[u8]) -> bool {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    match std::str::from_utf8(pid).ok().and_then(|s| s.parse::<i32>().ok()) {
        Some(p) if p > 0 => unsafe { kill(p, 0) == 0 },
        _ => false,
    }
}
#[cfg(windows)]
fn kill0(pid: &[u8]) -> bool {
    std::str::from_utf8(pid).ok().and_then(|s| s.parse::<u32>().ok()).is_some_and(|p| p > 0 && crate::os::proc_alive(p))
}

/// The items pend_read takes (a question, its process alive when it has one and no agent), in pend_ids' order.
pub fn read_all(dir: &Path) -> Vec<Item> {
    let mut v: Vec<Item> = ids(dir)
        .into_iter()
        .filter_map(|id| {
            let f = dir.join(std::ffi::OsStr::from_bytes_compat(&id));
            crate::nf::read(&f).ok().map(|d| parse(&id, &d))
        })
        .collect();
    // proc_start of each pid kept with no agent: one ps for them all (pid, then its start, blanks made one)
    let pids: Vec<&B> = v.iter().filter(|p| !p.pid.is_empty() && p.agent.is_empty()).map(|p| &p.pid).collect();
    let mut start: HashMap<B, B> = HashMap::new();
    let num_pids: Vec<String> = pids
        .iter()
        .filter(|p| p.iter().all(u8::is_ascii_digit))
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect();
    #[cfg(windows)]
    for p in &num_pids {
        // (kit.ps1's Proc-Start there: its UTC start, as pending add wrote it)
        if let Some(st) = p.parse::<u32>().ok().and_then(crate::os::proc_start) {
            start.insert(p.trim_start_matches('0').to_string().into_bytes(), st.into_bytes());
        }
    }
    #[cfg(unix)]
    if !num_pids.is_empty() {
        let a = ["-o", "pid=,lstart=", "-p", &num_pids.join(",")];
        let o = match std::process::Command::new("ps").args(a).env("LC_ALL", "C").stderr(std::process::Stdio::null()).output() {
            Ok(o) => Some(o.stdout), // (some of them gone: ps says 1, the rest printed all the same)
            Err(e) => crate::sh::ps_shut("ps", &a, &e),
        };
        if let Some(o) = o {
            for l in o.split(|&c| c == b'\n') {
                let w = awk::words(l);
                if w.len() >= 2 {
                    start.insert(w[0].to_vec(), w[1..].join(&b' '));
                }
            }
        }
    }
    v.retain(|p| {
        if !p.pid.is_empty() && p.agent.is_empty() {
            // ps -p 0012 names pid 12: the key as ps prints it
            let k: B = if p.pid.iter().all(u8::is_ascii_digit) {
                let t: &[u8] = &p.pid[p.pid.iter().position(|&c| c != b'0').unwrap_or(p.pid.len())..];
                if t.is_empty() { b"0".to_vec() } else { t.to_vec() }
            } else {
                B::new()
            };
            let st = start.get(&k).cloned().unwrap_or_default();
            if st.is_empty() && !kill0(&p.pid) {
                return false;
            }
            if !st.is_empty() && !crate::sh::same_start(&p.s1, &st) {
                return false;
            }
        }
        !p.what.is_empty()
    });
    v
}

trait FromBytes {
    fn from_bytes_compat(b: &[u8]) -> &std::ffi::OsStr;
}
impl FromBytes for std::ffi::OsStr {
    #[cfg(unix)]
    fn from_bytes_compat(b: &[u8]) -> &std::ffi::OsStr {
        use crate::os::OsStrExt;
        std::ffi::OsStr::from_bytes(b)
    }
    #[cfg(not(unix))]
    fn from_bytes_compat(b: &[u8]) -> &std::ffi::OsStr {
        std::ffi::OsStr::new(std::str::from_utf8(b).unwrap_or(""))
    }
}

/// TASK_PEND: id -> (since, q|v|f), as task_cards hands it to TASK_AWK.
pub fn live(items: &[Item]) -> HashMap<B, (f64, B)> {
    let mut m = HashMap::new();
    for p in items {
        let k: &[u8] = if p.fyi {
            b"f"
        } else if p.what.starts_with("驗收".as_bytes()) {
            b"v"
        } else {
            b"q"
        };
        let at: &[u8] = if p.at.is_empty() { b"0" } else { &p.at };
        let line = [&p.id[..], b"\t", at, b"\t", k].concat();
        let f: Vec<&[u8]> = line.split(|&c| c == b'\t').collect();
        m.insert(f[0].to_vec(), (num(f[1]), f.get(2).map(|s| s.to_vec()).unwrap_or_default()));
    }
    m
}

/// json_sv: \ " TAB LF CR escaped, other control bytes dropped.
pub fn jsv(o: &mut B, s: &[u8]) {
    o.push(b'"');
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\r' => o.extend_from_slice(b"\\r"),
            0..=0x1f => {}
            _ => o.push(c),
        }
    }
    o.push(b'"');
}
fn jsvn(o: &mut B, s: &[u8]) {
    if s.is_empty() {
        o.extend_from_slice(b"null");
    } else {
        jsv(o, s);
    }
}

/// $((10#DIGITS)): bash's 64-bit number (it wraps).
fn bnum(d: &[u8]) -> i64 {
    d.iter().fold(0i64, |v, &c| v.wrapping_mul(10).wrapping_add((c - b'0') as i64))
}
fn digits(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(u8::is_ascii_digit)
}

/// page_json's q(): \ and " only.
fn qp(o: &mut B, s: &[u8]) {
    o.push(b'"');
    for &c in s {
        if c == b'\\' || c == b'"' {
            o.push(b'\\');
        }
        o.push(c);
    }
    o.push(b'"');
}

/// page_json: the items of these page lines (no brackets).
pub fn page_json(o: &mut B, lines: &[&[u8]]) {
    let mut n = 0;
    for &l in lines {
        if awk::words(l).is_empty() {
            continue;
        }
        if n > 0 {
            o.extend_from_slice(b", ");
        }
        n += 1;
        if l.starts_with(b"http://") || l.starts_with(b"https://") {
            let mut t = l.to_vec();
            if let Some(p) = t.iter().position(|&c| c == b'?' || c == b'#') {
                t.truncate(p);
            }
            while t.last() == Some(&b'/') {
                t.pop();
            }
            if let Some(p) = t.iter().rposition(|&c| c == b'/') {
                t.drain(..=p);
            }
            o.extend_from_slice(b"{\"path\": null, \"url\": ");
            qp(o, l);
            o.extend_from_slice(b", \"title\": ");
            qp(o, &t);
            o.extend_from_slice(b", \"machine\": null}");
            continue;
        }
        let mut p: &[u8] = l;
        let mut m: Option<&[u8]> = None;
        // ^[a-z0-9][a-z0-9-]+: then / or a drive's :
        let lc = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
        if p.len() >= 3 && lc(p[0]) {
            let mut i = 1;
            while i < p.len() && (lc(p[i]) || p[i] == b'-') {
                i += 1;
            }
            if i >= 2 && i < p.len() && p[i] == b':' {
                let rl = i + 1; // RLENGTH
                if p.get(rl) == Some(&b'/') || p.get(rl + 1) == Some(&b':') {
                    m = Some(&l[..rl - 1]);
                    p = &l[rl..];
                }
            }
        }
        let mut t: &[u8] = p;
        if let Some(q) = t.iter().rposition(|&c| c == b'/') {
            t = &t[q + 1..];
        }
        if t.ends_with(b".html") {
            t = &t[..t.len() - 5];
        } else if t.ends_with(b".htm") {
            t = &t[..t.len() - 4];
        }
        o.extend_from_slice(b"{\"path\": ");
        // (#386: its tab's folder moved; another machine's: as it was said)
        qp(o, &if m.is_none() { crate::sh::page_here(p) } else { p.to_vec() });
        o.extend_from_slice(b", \"url\": null, \"title\": ");
        qp(o, t);
        o.extend_from_slice(b", \"machine\": ");
        match m {
            Some(m) => qp(o, m),
            None => o.extend_from_slice(b"null"),
        }
        o.push(b'}');
    }
}

/// ${s%%TAB*} and ${s#*TAB}: before the first tab, after it (no tab: the whole, both).
fn cut(s: &[u8]) -> (&[u8], &[u8]) {
    match s.iter().position(|&c| c == b'\t') {
        Some(p) => (&s[..p], &s[p + 1..]),
        None => (s, s),
    }
}

/// What pend_task and task_goalcard need: each ask id's newest ask (time, card), the goal cards not done.
pub struct Cards {
    pub asks: HashMap<B, (B, B)>,
    pub goal: std::collections::HashSet<B>,
    /// pend_index's PEND_CARDS: each card's title (its new line, a set title after it) and channel (new, set channel); a card with
    /// neither a new nor a set title line: none (#283)
    pub meta: HashMap<B, (B, B)>,
    /// (#492 action 55) the cards done, and since when
    pub done: HashMap<B, B>,
    /// (#1097) each card's pictures, as they were attached
    pub shots: HashMap<B, Vec<Shot>>,
}

/// a picture on a card (its shot line): when, the tab and agent that attached it, its name in <N>.shots
pub struct Shot {
    pub at: B,
    pub tab: B,
    pub agent: B,
    pub name: B,
}

impl Cards {
    /// The card of question <id>, when it was done after asking it. One asked once the card was done is jay's to answer still:
    /// the 驗收 a cell hangs after kit task done was gone within seconds (accept-1063, 12/24).
    pub fn ask_over(&self, id: &[u8]) -> Option<&B> {
        let (at, n) = self.asks.get(id)?;
        self.done.get(n).filter(|t| num(at) < num(t)).map(|_| n)
    }
}

/// From the task files (newest card first, as task_ids lists them): their bytes.
pub fn cards_index(files: &[(B, B)]) -> Cards {
    let mut asks: HashMap<B, (B, B)> = HashMap::new();
    let mut goal = std::collections::HashSet::new();
    let mut meta: HashMap<B, (B, B)> = HashMap::new();
    let mut done = HashMap::new();
    let mut shots: HashMap<B, Vec<Shot>> = HashMap::new();
    for (n, data) in files {
        let (mut g, mut d, mut fin) = (false, false, None);
        let (mut ti, mut ch, mut has): (B, B, bool) = (B::new(), B::new(), false);
        let mut dd: &[u8] = data;
        if dd.last() == Some(&b'\n') {
            dd = &dd[..dd.len() - 1];
        }
        if data.is_empty() {
            continue;
        }
        for l in dd.split(|&c| c == b'\n') {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let fi = |i: usize| f.get(i).copied().unwrap_or(b"");
            if fi(1) == b"ask" && digits(fi(0)) {
                let id = fi(5).to_vec();
                let better = asks.get(&id).map_or(true, |(t, _)| num(fi(0)) >= num(t));
                if better {
                    asks.insert(id, (fi(0).to_vec(), n.clone()));
                }
            }
            if fi(1) == b"shot" && digits(fi(0)) && !fi(4).is_empty() {
                shots.entry(n.clone()).or_default().push(Shot { at: fi(0).to_vec(), agent: fi(2).to_vec(), tab: fi(3).to_vec(), name: fi(4).to_vec() });
            }
            if fi(1) == b"set" && fi(5) == b"goalcard" {
                g = true;
            }
            if fi(1) == b"new" {
                ti = fi(4).to_vec();
                ch = fi(5).to_vec();
                has = true;
            } else if fi(1) == b"set" && fi(5) == b"title" {
                ti = fi(4).to_vec();
                has = true;
            } else if fi(1) == b"set" && fi(5) == b"channel" {
                ch = fi(4).to_vec();
            }
            if fi(1) == b"done" || (fi(1) == b"set" && fi(5) == b"state" && fi(4) == b"done") {
                d = true;
            }
            // (t1h on a335a190) its last state: a card opened again (a new action sets doing) is not done
            if fi(1) == b"done" || (fi(1) == b"set" && fi(5) == b"state") {
                fin = if fi(1) == b"done" || fi(4) == b"done" { fin.or(Some(fi(0).to_vec())) } else { None };
            }
        }
        if g && !d {
            goal.insert(n.clone());
        }
        if let Some(t) = fin {
            done.insert(n.clone(), t);
        }
        if has {
            meta.insert(n.clone(), (ti, ch));
        }
    }
    Cards { asks, goal, meta, done, shots }
}

/// (#1097) a question that shows him something done: 驗收 before its first ：, or 看一下…：
pub fn shows_result(what: &[u8]) -> bool {
    let find = |x: &str| what.windows(x.len()).position(|w| w == x.as_bytes());
    let to = find("：");
    find("驗收").is_some_and(|i| i == 0 || to.is_some_and(|j| i < j)) || (to.is_some() && what.starts_with("看一下".as_bytes()))
}

/// (#1097) the pictures of question P (on card TK), oldest first, at most 6: its --shot's; none: the last ones the tab that asked
/// attached to the card (within 15 minutes of the newest: one lot), or, on one that shows something done, anyone's. On another
/// question only a lot attached with it (from 15 minutes before it on): an old picture says nothing about it
pub fn shots_of<'a>(p: &Item, tk: &[u8], cards: &'a Cards) -> Vec<&'a Shot> {
    const LOT: f64 = 900.0;
    let Some(all) = cards.shots.get(tk) else { return Vec::new() };
    let mut v: Vec<&Shot> = if !p.shots.is_empty() {
        all.iter().filter(|s| p.shots.contains(&s.name)).collect()
    } else {
        let done = shows_result(&p.what);
        let mut v: Vec<&Shot> = all.iter().filter(|s| !p.tab.is_empty() && s.tab == p.tab).collect();
        if v.is_empty() && done {
            v = all.iter().collect();
        }
        let last = v.iter().map(|s| num(&s.at)).fold(0.0, f64::max);
        if !done && last + LOT < num(&p.at) {
            return Vec::new();
        }
        v.retain(|s| num(&s.at) + LOT >= last);
        v
    };
    v.split_off(v.len().saturating_sub(6))
}

#[cfg(windows)]
pub(crate) fn host() -> B {
    std::env::var("COMPUTERNAME").unwrap_or_default().into_bytes() // (kit.ps1's Host-Short)
}
#[cfg(unix)]
pub(crate) fn host() -> B {
    let run = |c: &str, a: &[&str]| {
        std::process::Command::new(c).args(a).stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout)
    };
    let mut h = run("hostname", &["-s"]).or_else(|| run("uname", &["-n"])).unwrap_or_default();
    while h.last() == Some(&b'\n') {
        h.pop();
    }
    h
}

/// pend_task: the card the question was asked on (its newest ask at or after the question)
pub fn task_of(p: &Item, cards: &Cards) -> Option<B> {
    cards.asks.get(&p.id).and_then(|(t, n)| {
        let at: &[u8] = if p.at.is_empty() { b"0" } else { &p.at };
        let ge = match (std::str::from_utf8(t).ok()?.parse::<i64>(), std::str::from_utf8(at).ok()?.trim().parse::<i64>()) {
            (Ok(a), Ok(b)) => a >= b,
            _ => false,
        };
        ge.then(|| n.clone())
    })
}

/// pend_prefix N : "#N 卡名：" (none without a card)
pub fn prefix(n: &[u8], cards: &Cards) -> B {
    if !digits(n) {
        return B::new();
    }
    let t = cards.meta.get(n).map(|m| m.0.as_slice()).unwrap_or(b"");
    [b"#", n, b" ", t, "：".as_bytes()].concat()
}

/// kit pending's list (pend_prune done before): 卡住上線 then 不急, the newest first in each; each question's card, how long, who,
/// where, and what goes with it
pub fn text(items: &[Item], cards: &Cards, now: f64, any: bool) -> B {
    let mut v: Vec<(bool, &Item, Option<B>)> = items
        .iter()
        .map(|p| {
            let tk = task_of(p, cards);
            (p.block || tk.as_ref().is_some_and(|k| cards.goal.contains(k)), p, tk)
        })
        .collect();
    let at = |p: &Item| -> f64 { if p.at.is_empty() { 0.0 } else { num(&p.at) } };
    v.sort_by(|a, b| b.0.cmp(&a.0).then(at(b.1).partial_cmp(&at(a.1)).unwrap_or(std::cmp::Ordering::Equal)).then(a.1.id.cmp(&b.1.id)));
    let mut o = B::new();
    let mut last: Option<bool> = None;
    for (bl, p, tk) in v {
        let s = |o: &mut B, t: &[&[u8]]| {
            for x in t {
                o.extend_from_slice(x);
            }
        };
        if last != Some(bl) {
            last = Some(bl);
            s(&mut o, &[if bl { "【卡住上線】\n" } else { "【不急】\n" }.as_bytes()]);
        }
        let tk = tk.unwrap_or_default();
        let d = now as i64 - if p.at.is_empty() { 0 } else { bnum(&p.at) };
        let ago = crate::card::ago(d as f64);
        s(&mut o, &[&p.id, "：".as_bytes(), &prefix(&tk, cards), &p.what, "（".as_bytes(), ago.as_bytes()]);
        if !p.agent.is_empty() {
            s(&mut o, &["，".as_bytes(), &p.agent]);
        }
        if !p.dir.is_empty() {
            s(&mut o, &["，".as_bytes(), &p.dir]);
        }
        s(&mut o, &["）\n".as_bytes()]);
        if cards.goal.contains(&tk) {
            let t = cards.meta.get(&tk).map(|m| m.0.as_slice()).unwrap_or(b"");
            s(&mut o, &["  擋住目標：#".as_bytes(), &tk, b" ", t, b"\n"]);
        }
        if !p.say.is_empty() {
            let tin: B = if p.tin.is_empty() { B::new() } else { ["到 ".as_bytes(), &p.tin[..], b" "].concat() };
            s(&mut o, &[b"  ", &tin, "打：".as_bytes(), &p.say, b"\n"]);
        }
        if !p.choices.is_empty() {
            s(&mut o, &["  選項：".as_bytes(), &p.choices.join("｜".as_bytes()), b"\n"]);
        }
        if p.sign {
            s(&mut o, &["  要按指紋簽（手機或 Mac）\n".as_bytes()]);
        }
        if p.fyi {
            s(&mut o, &["  看就好\n".as_bytes()]);
        }
        if !p.then.is_empty() {
            s(&mut o, &["  按了之後：".as_bytes(), &p.then, b"\n"]);
        }
        if !p.how.is_empty() {
            s(&mut o, &["  怎麼驗的：".as_bytes(), &p.how, b"\n"]);
        }
        for x in shots_of(p, &tk, cards) {
            s(&mut o, &["  圖：kit task shot ".as_bytes(), &tk, b" ", &x.name, b"\n"]);
        }
        if !p.noshot.is_empty() {
            s(&mut o, &["  沒附圖：".as_bytes(), &p.noshot, b"\n"]);
        }
        if !p.def.is_empty() {
            let a = String::from_utf8_lossy(&p.auto).into_owned();
            let run = |x: &[&str]| crate::sh::date(x);
            let w = run(&["-r", &a, "+%m/%d %H:%M"]).or_else(|| run(&["-d", &format!("@{a}"), "+%m/%d %H:%M"])).unwrap_or_default();
            s(&mut o, &[b"  ", w.as_bytes(), " 沒人按就照「".as_bytes(), &p.def, "」\n".as_bytes()]);
        }
        if !p.notask.is_empty() {
            s(&mut o, &["  沒有卡：".as_bytes(), &p.notask, b"\n"]);
        }
    }
    if !any {
        o.extend_from_slice("（沒有在等你的事）\n".as_bytes());
    }
    o
}

/// T, kit pending's text, less every question but ID: its line and the indented ones under it; None: not there
pub fn only(t: &[u8], id: &str) -> Option<B> {
    let mut on = false;
    let o: Vec<&[u8]> = t
        .split_inclusive(|&c| c == b'\n')
        .filter(|l| {
            if !l.starts_with(b"  ") {
                on = l.strip_prefix(id.as_bytes()).is_some_and(|r| r.starts_with("：".as_bytes()));
            }
            on
        })
        .collect();
    (!o.is_empty()).then(|| o.concat())
}

/// pend_json: one {"kind": "owner", ...} a question, each ending in a new line.
pub fn json(items: &[Item], cards: &Cards) -> B {
    let m = host();
    let mut out = B::new();
    for p in items {
        let o = &mut out;
        let s = |o: &mut B, t: &str| o.extend_from_slice(t.as_bytes());
        s(o, "{\"kind\": \"owner\", \"id\": ");
        jsv(o, &p.id);
        s(o, ", \"what\": ");
        jsv(o, &p.what);
        s(o, ", \"since\": ");
        o.extend_from_slice(if p.at.is_empty() { b"0" } else { &p.at });
        s(o, "000, \"machine\": ");
        jsv(o, &m);
        s(o, ", \"dir\": ");
        jsvn(o, &p.dir);
        s(o, ", \"pid\": ");
        if digits(&p.pid) { s(o, &bnum(&p.pid).to_string()) } else { s(o, "null") }
        s(o, ", \"up\": [");
        for (i, x) in awk::words(&p.up).iter().enumerate() {
            if i > 0 {
                s(o, ", ");
            }
            s(o, &bnum(x).to_string());
        }
        s(o, "], \"tab\": ");
        jsvn(o, &p.tab);
        s(o, ", \"agent\": ");
        jsvn(o, &p.agent);
        s(o, ", \"choices\": [");
        for (i, c) in p.choices.iter().enumerate() {
            if i > 0 {
                s(o, ", ");
            }
            jsv(o, c);
        }
        let k = task_of(p, cards).filter(|k| digits(k)).map(|k| bnum(&k));
        s(o, "], \"task\": ");
        match k {
            Some(k) => s(o, &k.to_string()),
            None => s(o, "null"),
        }
        let block = p.block || k.map_or(false, |k| cards.goal.contains(k.to_string().as_bytes()));
        let tf = |b: bool| if b { "true" } else { "false" };
        s(o, &format!(", \"sign\": {}, \"fyi\": {}, \"say\": ", tf(p.sign), tf(p.fyi)));
        jsvn(o, &p.say);
        s(o, ", \"in\": ");
        jsvn(o, &p.tin);
        s(o, &format!(", \"blocking\": {}, \"default\": ", tf(block)));
        jsvn(o, &p.def);
        s(o, ", \"auto_at\": ");
        if !p.def.is_empty() && digits(&p.auto) {
            s(o, &format!("{}000", bnum(&p.auto)));
        } else {
            s(o, "null");
        }
        s(o, ", \"pages\": [");
        let pl: Vec<&[u8]> = p.pages.iter().map(|v| v.as_slice()).collect();
        page_json(o, &pl);
        s(o, "], \"steps\": [");
        let mut n = 0;
        for st in &p.steps {
            if st.is_empty() {
                continue;
            }
            if n > 0 {
                s(o, ", ");
            }
            n += 1;
            let (x, l) = cut(st);
            let (y, l) = cut(l);
            let (z, _) = cut(l);
            let op = cut(l).1;
            s(o, "{\"text\": ");
            jsv(o, x);
            s(o, ", \"copy\": ");
            jsvn(o, y);
            s(o, ", \"note\": ");
            jsvn(o, z);
            s(o, ", \"open\": ");
            if op.is_empty() {
                s(o, "null");
            } else {
                page_json(o, &[op]);
            }
            s(o, "}");
        }
        s(o, "], \"check\": ");
        if p.check.is_empty() {
            s(o, "null");
        } else {
            jsv(o, if p.chkwhat.is_empty() { "kit 會自己檢查做好了沒".as_bytes() } else { &p.chkwhat });
        }
        s(o, ", \"check_result\": ");
        if p.chkres.is_empty() {
            s(o, "null");
        } else {
            let (a, c) = cut(&p.chkres);
            let (b, c) = (cut(c).0, cut(c).1);
            s(o, "{\"state\": ");
            jsv(o, a);
            s(o, ", \"at\": ");
            o.extend_from_slice(if digits(b) { b } else { b"0" });
            s(o, ", \"why\": ");
            jsvn(o, c);
            s(o, "}");
        }
        s(o, ", \"then\": ");
        jsvn(o, &p.then);
        // (#703) only on one that says how it was checked: the others' bytes as before
        if !p.how.is_empty() {
            s(o, ", \"how\": ");
            jsvn(o, &p.how);
        }
        // (#1097) only on one with pictures, as how
        let sh = k.map(|k| shots_of(p, k.to_string().as_bytes(), cards)).unwrap_or_default();
        for (i, x) in sh.iter().enumerate() {
            s(o, if i == 0 { ", \"shots\": [{\"name\": " } else { ", {\"name\": " });
            jsv(o, &x.name);
            s(o, ", \"at\": ");
            o.extend_from_slice(&x.at);
            s(o, "000, \"by\": ");
            jsvn(o, if x.agent.is_empty() { &x.tab } else { &x.agent });
            s(o, "}");
        }
        if !sh.is_empty() {
            s(o, "]");
        }
        if !p.noshot.is_empty() {
            s(o, ", \"no_shot\": ");
            jsvn(o, &p.noshot);
        }
        // (#283) its card's title and channel; --no-task's why
        let mt = k.and_then(|k| cards.meta.get(k.to_string().as_bytes()));
        s(o, ", \"task_title\": ");
        match mt {
            Some((t, _)) => jsv(o, t),
            None => s(o, "null"),
        }
        s(o, ", \"task_channel\": ");
        match mt {
            Some((_, c)) => jsvn(o, c),
            None => s(o, "null"),
        }
        s(o, ", \"no_task\": ");
        jsvn(o, &p.notask);
        s(o, "}\n");
    }
    out
}

/// pend_answered: the newest 20 answers of the last day in decisions.log (its last 200 lines), newest first; ID: of all its
/// lines, those to that question only (kit pending --json --id; on a busy day 20 others push one out within the hour, #1120).
pub fn answered(data: &[u8], now: f64, id: Option<&[u8]>) -> B {
    let mut d = data;
    if d.last() == Some(&b'\n') {
        d = &d[..d.len() - 1];
    }
    let lines: Vec<&[u8]> = if data.is_empty() { Vec::new() } else { d.split(|&c| c == b'\n').collect() };
    let lines = &lines[if id.is_some() { 0 } else { lines.len().saturating_sub(200) }..];
    let q = |o: &mut B, s: &[u8]| {
        o.push(b'"');
        for &c in s {
            match c {
                b'\\' => o.extend_from_slice(b"\\\\"),
                b'"' => o.extend_from_slice(b"\\\""),
                1..=0x1f => {}
                _ => o.push(c),
            }
        }
        o.push(b'"');
    };
    let more = std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty());
    let mut l: Vec<B> = Vec::new();
    for ln in lines {
        let f: Vec<&[u8]> = ln.split(|&c| c == b'\t').collect();
        let fi = |i: usize| f.get(i - 1).copied().unwrap_or(b"");
        if !digits(fi(1)) || now - num(fi(1)) >= 86400.0 || id.is_some_and(|x| x != fi(2)) {
            continue;
        }
        let mut o = B::new();
        let qn = |o: &mut B, s: &[u8]| if s.is_empty() { o.extend_from_slice(b"null") } else { q(o, s) };
        o.extend_from_slice(b"{\"id\": ");
        q(&mut o, fi(2));
        o.extend_from_slice(b", \"question\": ");
        q(&mut o, fi(3));
        o.extend_from_slice(b", \"answer\": ");
        q(&mut o, fi(4));
        o.extend_from_slice(b", \"at\": ");
        o.extend_from_slice(fi(1));
        o.extend_from_slice(b"000, \"host\": ");
        q(&mut o, fi(5));
        o.extend_from_slice(b", \"tab\": ");
        qn(&mut o, fi(6));
        o.extend_from_slice(b", \"agent\": ");
        qn(&mut o, fi(7));
        o.extend_from_slice(if fi(9).is_empty() { b", \"signed\": false" } else { b", \"signed\": true" });
        if more {
            // (#282: the task and the signature, so a backend can check a --sign answer itself: dec_msg is id, task (null: -),
            // question, answer, at / 1000, host; not KIT_RS_AS_BASH, bash has none)
            o.extend_from_slice(b", \"task\": ");
            o.extend_from_slice(if digits(fi(8)) { fi(8) } else { b"null" });
            o.extend_from_slice(b", \"sig\": ");
            qn(&mut o, fi(9));
        }
        o.extend_from_slice(b", \"from\": ");
        qn(&mut o, fi(10));
        o.extend_from_slice(b", \"by\": ");
        qn(&mut o, fi(11));
        o.push(b'}');
        l.push(o);
    }
    let mut o = B::new();
    for (i, x) in l.iter().rev().take(20).enumerate() {
        if i > 0 {
            o.extend_from_slice(b", ");
        }
        o.extend_from_slice(x);
    }
    o
}

#[cfg(test)]
mod tests {
    #[test]
    fn cards_done_and_asks() {
        // (#492 action 55) a done card's question is what the patrol takes off: which card asked it, and that card done
        let f = [(b"7".to_vec(), b"100\tnew\tt1\tdev\tfix it\therdr\n110\task\tt1\tdev\tq?\tq7\n120\tdone\tt1\tdev\n".to_vec()), (b"8".to_vec(), b"100\tnew\tt1\tdev\tother\therdr\n".to_vec())];
        let c = super::cards_index(&f);
        assert_eq!(c.asks.get(&b"q7".to_vec()).map(|x| x.1.clone()), Some(b"7".to_vec()));
        assert!(c.done.contains_key(&b"7".to_vec()) && !c.done.contains_key(&b"8".to_vec()));
        assert_eq!(c.ask_over(b"q7"), Some(&b"7".to_vec()));
        // (t1h on a335a190) opened again after done: not done
        let f = [(b"7".to_vec(), b"100\tnew\tt1\tdev\tfix it\therdr\n120\tdone\tt1\tdev\n130\tset\tt1\tdev\tdoing\tstate\n".to_vec())];
        assert!(!super::cards_index(&f).done.contains_key(&b"7".to_vec()));
        // asked after done (its 驗收, #1063), a second word that it is done later on: jay's still
        let f = [(b"7".to_vec(), b"100\tnew\tt1\tdev\tfix it\therdr\n120\tdone\tt1\tdev\n127\task\tt1\tdev\tok?\taccept-7\n130\tset\tt1\tdev\tdone\tstate\n".to_vec())];
        assert_eq!(super::cards_index(&f).ask_over(b"accept-7"), None);
    }
    #[test]
    fn sign_list_lines() {
        let v = super::sign_list_parse(b"# root's list\nprod-\n  ops_x- \nBad-\nno\n-\nrm -rf\nkey-\n");
        assert_eq!(v, [b"prod-".to_vec(), b"ops_x-".to_vec(), b"key-".to_vec()]);
        assert!(super::needs_sign(b"real-buy") && super::needs_sign(b"sec-fw") && !super::needs_sign(b"accept-1"));
    }
    #[test]
    fn answered_task_sig() {
        let d = b"1000\tdbw-1\t\xe5\x95\x8f\t\xe6\x98\xaf\th\tt2\tdev\t282\tSIG=\tphone\tjay\n1001\tq2\tQ\tA\th\t\t\t\t\tdesktop\t\n";
        let o = String::from_utf8(super::answered(d, 2000.0, None)).unwrap();
        if std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty()) {
            assert!(o.contains("\"signed\": false, \"task\": null, \"sig\": null, \"from\": \"desktop\""), "{o}");
            assert!(o.contains("\"signed\": true, \"task\": 282, \"sig\": \"SIG=\", \"from\": \"phone\""), "{o}");
        }
    }
    // (#1120) one question asked for: found under 250 later answers, a day at most, its whole name only
    #[test]
    fn answered_one() {
        let mut d = b"1000\trm-x\tQ\tyes\th\tt2\n1001\trm-xy\tQ\tno\th\tt2\n".to_vec();
        for i in 0..250 {
            d.extend_from_slice(format!("{}\tq{i}\tQ\tA\th\n", 1100 + i).as_bytes());
        }
        let o = |now: f64, id: Option<&str>| String::from_utf8(super::answered(&d, now, id.map(str::as_bytes))).unwrap();
        assert!(!o(2000.0, None).contains("rm-x"));
        let one = o(2000.0, Some("rm-x"));
        assert!(one.contains("\"answer\": \"yes\"") && one.matches("\"id\"").count() == 1, "{one}");
        assert_eq!(o(87400.0, Some("rm-x")), "");
    }
}
