//! A task card: its TSV lines folded the way unix/kit's TASK_AWK folds them.
//!
//! Two halves, so a resident reader can add lines as they come (kit serve, step 2):
//! `Card::push` folds one line into the state that only depends on the lines before it (TASK_AWK's first loop);
//! `Card::render` works out the rest from that state, now and the questions that still wait, and prints it.

use crate::awk::{self, fmt, index, key, num, q, qn, starts, substr};
use crate::claude_task::{Job, Want};
use std::collections::{BTreeMap, HashMap, HashSet};

pub type B = Vec<u8>;

/// One line: time TAB kind TAB agent TAB tab TAB text TAB extra TAB proof.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub t: B,
    pub k: B,
    pub a: B,
    pub b: B,
    pub x: B,
    pub e: B,
    pub pf: B,
}

impl Line {
    /// TASK_AWK's `$1 ~ /^[0-9]+$/ && NF >= 5`; else none.
    pub fn parse(l: &[u8]) -> Option<Line> {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() < 5 || f[0].is_empty() || !f[0].iter().all(u8::is_ascii_digit) {
            return None;
        }
        let g = |i: usize| f.get(i).map(|s| s.to_vec()).unwrap_or_default();
        Some(Line { t: g(0), k: g(1), a: g(2), b: g(3), x: g(4), e: g(5), pf: g(6) })
    }
    fn tn(&self) -> f64 {
        num(&self.t)
    }
}

const PATROL: &[u8] = "巡邏：".as_bytes();
/// (#150 action 22) how the patrol's 「close it」 to the taker starts: once after the last action done
pub const CLOSEUP: &str = "巡邏：行動都做完 2 小時了";
/// (#743) more tabs than this on a card (took it, given an action, wrote on it): a word naming no one goes to its first
/// tab only (Card::say_to), a reply to the one who opened it, not the one who spoke last
pub const CROWD: usize = 8;
fn patrol(x: &[u8]) -> bool {
    starts(x, PATROL)
}
/// an ask: key X is this tab (its agent, the tab, its own name, or <this machine>/<its name> as other cells address it, #152):
/// task_ask_met's test (kit task say), kit task stopcheck's asked
pub fn ask_me(x: &[u8], hagent: &[u8], htab: &[u8], mach: &[u8]) -> bool {
    let u = &htab[htab.iter().rposition(|&c| c == b'/').map_or(0, |p| p + 1)..];
    !x.is_empty() && (x == hagent || x == htab || x == u || x == cat(&[mach, b"/", u]).as_slice())
}
/// (#1262) goal, bounds, verify as the owner reads them
pub fn brief_names(x: &[&str]) -> String {
    x.iter().map(|k| match *k { "goal" => "目標", "bounds" => "邊界條件", _ => "驗收方式" }).collect::<Vec<_>>().join("、")
}
/// (#1262) why V does not do as a card's goal, bounds or verify: a word put there to get by, or what its title TI or
/// another of the three (REST) says already
pub fn brief_bad(ti: &[u8], rest: &[&[u8]], v: &[u8]) -> Option<&'static str> {
    let v = v.trim_ascii();
    let t = String::from_utf8_lossy(v);
    let len = t.chars().count();
    if len < 6 {
        return Some("太短，看不出要做到什麼（沒有邊界也寫一句為什麼，例如「沒有：只改說明文字」）");
    }
    // (the owner, 12/27「還有要定義清楚」) only in a short one: a long one may well speak of a 待補 page
    if len < 20 && ["待補", "再補", "再寫", "再說", "待定", "未定", "還沒想", "同標題", "如標題", "照標題", "同上", "如題", "TBD", "TODO", "tbd", "todo"].iter().any(|x| t.contains(x)) {
        return Some("沒有寫出內容：還不確定的，寫現在知道的和還要問誰");
    }
    if v == ti.trim_ascii() {
        return Some("跟標題一樣，等於沒寫");
    }
    rest.contains(&v).then_some("跟另一欄一樣，三欄各寫各的")
}

/// 「WHO：WORDS」 as seen() gives it, 400 characters
fn redact_line(who: &str, x: &[u8]) -> String {
    crate::redact::redact_cut(&format!("{who}：{}", String::from_utf8_lossy(x)), 400)
}

/// `B ~ /(^|\/)t[0-9][0-9a-z]*$/`: a tab's own name (t2, home/t1d).
pub fn is_tab(b: &[u8]) -> bool {
    let s = match b.iter().rposition(|&c| c == b'/') {
        Some(p) => &b[p + 1..],
        None => b,
    };
    s.len() >= 2 && s[0] == b't' && s[1].is_ascii_digit() && s[2..].iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
}

/// What the live machines installed (set live:<machine>).
#[derive(Clone, Debug, Default)]
struct Live {
    s: B,
    t: B,
    f: B,
    ft: B,
    h: B,
}

#[derive(Clone, Debug, Default)]
struct Wait {
    key: B,       // wk: kind:key
    since: f64,   // ws
    eta: B,       // we (raw)
    met: Option<(f64, B, B)>,  // wm, wr, wn
    prog: Option<(f64, B, B)>, // wp, wpr, wpn
}

/// (#300) a message marked a decision (kit task say --decision, or jay's answer to a question on the card): its line, the
/// decision it replaces, the one that replaced it, taken back (kit pending undo), the question an answer answers
#[derive(Clone, Debug, Default)]
pub struct Dec {
    pub i: usize,
    pub rep: usize,
    pub by: usize,
    pub undone: bool,
    pub q: B,
    pub auto: bool,
}
impl Dec {
    /// still holds: not replaced, not taken back
    pub fn live(&self) -> bool {
        self.by == 0 && !self.undone
    }
}

/// (#300) the kinds a mark (the line's 7th field) is read on: what kit task say writes, and an answer
fn markable(k: &[u8]) -> bool {
    matches!(k, b"reply" | b"fyi" | b"notice" | b"note" | b"hc" | b"answer")
}
/// (#300) a progress update's health: (its name, its color, its words)
pub fn health(h: &[u8]) -> Option<(&'static str, &'static str, &'static str)> {
    match h {
        b"on-track" => Some(("on-track", "green", "正常")),
        b"at-risk" => Some(("at-risk", "yellow", "有風險")),
        b"off-track" => Some(("off-track", "red", "偏離")),
        _ => None,
    }
}

/// An open action that waits for on:KEY: card ID's J, its words, since when, whom its wake goes to (wto: agent, tab)
pub struct OnWait {
    pub id: B,
    pub j: usize,
    pub key: B,
    pub text: B,
    pub since: f64,
    pub who: (B, B),
}

/// The state of a card after its lines so far (TASK_AWK's first loop, but the asks: they depend on the questions now).
#[derive(Clone, Debug)]
pub struct Card {
    pub id: B,
    pub lines: Vec<Line>,
    uq: HashSet<usize>,
    la: usize,
    fo: bool,
    fe: bool,
    hs: [B; 3],
    hr: [B; 3],
    hrs: Vec<[B; 3]>, // (hr: the last of them)
    lo: Vec<B>,
    lv: HashMap<B, Live>,
    gc: B,
    lp: B,
    pgs: B,
    pgu: HashSet<B>,
    dsg: usize, // (#371) its newest page line: the design pinned on top
    ev: bool,   // (#150 action 86) opened for an event (CI red, a PR): no design asked
    dp: HashMap<i64, B>,
    st: B,
    ti: B,
    ch: B,
    go: B,
    ve: B,
    wy: B,
    bd: B,
    lvl: B, // its level (#300, #355): 緊急 優先 一般 不急; none: 一般
    cl: BTreeMap<B, (Want, Want, B)>, // (#927) each member's (":who") and action's ("#k") Claude model and account: the last set, the owner's last, who set the last (empty: the owner)
    cant: BTreeMap<B, B>, // (#927) an action's (k) setting its cell cannot be on: "MODEL ACC why" (cant)
    pv: bool,
    ls: B,
    last: usize,
    sd: usize,
    since: B,
    on: HashMap<B, usize>,
    ord: Vec<B>,
    ci: Vec<usize>,
    gt: HashMap<i64, f64>,
    dn: HashMap<i64, f64>, // done: its time
    dr: HashSet<i64>,      // dropped: an action after it still waits (#152 action 59)
    shj: B,
    mi: Vec<usize>,
    me: HashMap<i64, usize>,
    mst: HashMap<i64, f64>,
    mo: HashMap<i64, Vec<B>>,
    mrc: HashMap<i64, f64>,
    wk: HashMap<i64, Wait>,
    asks: Vec<usize>,
    /// (#300) the decisions, numbered from 1 in order; the last progress update's line (0: none)
    dc: Vec<Dec>,
    up: usize,
}

/// What kit office patrol gives TASK_AWK's patrol besides the time: TASK_IDLE, TASK_ACTIDLE, TASK_EVS (",kinds,"), the
/// window the patrol did not run (down_win: from, to), the times the office stalled at Claude's usage limit (#348, stall_wins:
/// not counted either), TASK_MINE (kit office mine).
pub struct Patrol {
    pub idle: f64,
    pub actidle: f64,
    pub evs: B,
    pub down: Option<(f64, f64)>,
    pub stall: Vec<(f64, f64)>,
    pub mine: bool,
}

/// TASK_AWK's nz (repeat): the words with no shas (7 hex or more), digits, spaces, punctuation (ASCII and CJK).
fn nz(s: &[u8]) -> B {
    let mut a = B::new();
    let mut i = 0;
    while i < s.len() {
        let j = s[i..].iter().position(|c| !c.is_ascii_hexdigit()).map_or(s.len(), |p| i + p);
        if j == i {
            a.push(s[i]);
            i += 1;
        } else {
            if j - i < 7 {
                a.extend_from_slice(&s[i..j]);
            }
            i = j;
        }
    }
    a.retain(|&c| !(c.is_ascii_digit() || c.is_ascii_punctuation() || matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')));
    const P: [&str; 25] = ["，", "。", "、", "：", "；", "！", "？", "「", "」", "『", "』", "（", "）", "【", "】", "《", "》", "〈", "〉", "…", "—", "～", "·", "　", ""];
    let mut o = B::new();
    let mut i = 0;
    'next: while i < a.len() {
        for p in P.iter().filter(|p| !p.is_empty()) {
            if a[i..].starts_with(p.as_bytes()) {
                i += p.len();
                continue 'next;
            }
        }
        o.push(a[i]);
        i += 1;
    }
    o
}

/// (#1046, #1041) a review asked or given of one commit or PR (「送審 PR 313：…」, 「內容看過 c3319fd…」): the next one's words are
/// the same without its number, but it is another piece of work, not the same thing done again
fn one_review(s: &[u8]) -> bool {
    let h = &s[..s.len().min(60)];
    let has = |w: &str| h.windows(w.len()).any(|x| x == w.as_bytes());
    let sha = s.split(|c| !c.is_ascii_alphanumeric()).any(|w| (7..=40).contains(&w.len()) && w.iter().all(u8::is_ascii_hexdigit) && w.iter().any(u8::is_ascii_digit));
    ["審", "看過", "給過"].iter().any(|w| has(w)) && (sha || has("PR ") || has("PR#"))
}
/// TASK_AWK's ct (as office_cut): its first 80 bytes, a character not cut in two.
fn ct(s: &[u8]) -> &[u8] {
    if s.len() <= 80 {
        return s;
    }
    let mut p = 81;
    while p > 1 && (0x80..0xc0).contains(&s[p - 1]) {
        p -= 1;
    }
    &s[..p - 1]
}
/// ct, cut where a sentence or a phrase ends (before its 。，；：、！？ or , ; : ! ? .+blank), not in the middle of one (#152
/// action 74); none in the first 80 bytes past the 20th: ct's
fn ct_at(s: &[u8]) -> &[u8] {
    let c = ct(s);
    if c.len() == s.len() {
        return c;
    }
    let cut = (20..c.len()).rev().find(|&i| ["。", "，", "；", "：", "、", "！", "？"].iter().any(|p| c[i..].starts_with(p.as_bytes())) || (b",;:!?".contains(&c[i]) || (c[i] == b'.' && s.get(i + 1).is_some_and(|&x| x == b' '))));
    cut.map_or(c, |i| c[..i].trim_ascii_end())
}

/// A card now (Card::state): the questions still waiting on it, for_you, and each action's state, who, since, what it waits for.
struct St {
    ak: B,
    nk: usize,
    a1: Option<f64>,
    x1: B,
    qa: usize,
    fy: &'static [u8],
    fw: B,
    nown: Vec<B>,
    nl2: Vec<usize>,
    nst: Vec<&'static [u8]>,
    nsi: Vec<f64>,
    nwk: Vec<B>,
    nxd: Vec<B>,
    nnx: Vec<Option<f64>>,
    nap: Vec<usize>,
}

/// What a render needs besides the card: the time, the questions still waiting (id: since, kind q|v|f), the mode.
pub struct Ctx {
    pub now: f64,
    pub live: HashMap<B, (f64, B)>,
    pub tzo: std::cell::OnceCell<f64>,
    pub all: bool,
    pub lite: bool,
    pub find: B,
    pub lst: B,
    pub lsn: B,
    /// kit task list --every (#656): only the cards with a recurring rule
    pub every: bool,
    /// office.conf brief=must (#1262): a card says its goal, bounds and verify
    pub brief: bool,
    pub max: i64,
    pub cnt: std::cell::Cell<i64>,
    /// this machine's name (kit task show: members' "<it>/tN" said as "tN", as this machine's own tabs are)
    pub mach: B,
    /// this machine's tabs' agents (tab.tsv): a member known only by its tab told its agent
    pub tab_agent: HashMap<B, B>,
    /// agents' definitions: name -> (its own channel, that channel's parent (#575; "": none), its title), for members'
    /// "channel", "parent", "title" and "label"
    pub agent_def: HashMap<B, (B, B, B)>,
}

impl Ctx {
    pub fn new(now: f64) -> Ctx {
        Ctx {
            now,
            live: HashMap::new(),
            tzo: std::cell::OnceCell::new(),
            all: false,
            lite: false,
            find: B::new(),
            lst: B::new(),
            lsn: B::new(),
            every: false,
            brief: false,
            mach: B::new(),
            tab_agent: HashMap::new(),
            agent_def: HashMap::new(),
            max: 0,
            cnt: std::cell::Cell::new(0),
        }
    }
    /// The UTC offset here in seconds (`date +%z`, as kit gives awk; asked only when a card needs it).
    fn tzo(&self) -> f64 {
        #[cfg(windows)]
        return *self.tzo.get_or_init(|| crate::os::utc_offset() as f64); // (no date there: Windows' own)
        #[cfg(unix)]
        *self.tzo.get_or_init(|| {
            let o = crate::sh::date_cmd().arg("+%z").output().map(|o| o.stdout).unwrap_or_default();
            let tz = o.split(|&c| c == b'\n').next().unwrap_or(&[]);
            let sg = if tz.first() == Some(&b'-') { -1.0 } else { 1.0 };
            sg * (num(substr(tz, 2, Some(2))) * 3600.0 + num(substr(tz, 4, Some(2))) * 60.0)
        })
    }
}

/// Who asks (kit task stopcheck, mine): the tab, its agent, the card its tab.tsv names, the agent names an ask: can wait for
/// (ask_agents), office.conf's machine=.
#[derive(Default)]
pub struct Here {
    pub htab: B,
    pub hagent: B,
    pub hhave: B,
    pub agents: B,
    pub mach: B,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Json,
    Status,
    Show,
    Line,
}

fn af(e: &[u8]) -> &[u8] {
    let p = index(e, b"|");
    if p == 0 {
        return &[];
    }
    let s = &e[..p - 1];
    // ^[0-9]+(,[0-9]+)*$
    if !s.is_empty() && s.split(|&c| c == b',').all(|w| !w.is_empty() && w.iter().all(u8::is_ascii_digit)) {
        s
    } else {
        &[]
    }
}
/// a page's title as the cards show it: its file's name without .html (a web one's: its last part, no ?query)
fn page_title(x: &[u8]) -> B {
    let web = starts(x, b"http://") || starts(x, b"https://");
    let mut t = x.to_vec();
    if web {
        if let Some(p) = t.iter().position(|&c| c == b'?' || c == b'#') {
            t.truncate(p);
        }
        while t.last() == Some(&b'/') {
            t.pop();
        }
    }
    if let Some(p) = t.iter().rposition(|&c| c == b'/') {
        t.drain(..=p);
    }
    if !web {
        if t.ends_with(b".html") {
            t.truncate(t.len() - 5);
        } else if t.ends_with(b".htm") {
            t.truncate(t.len() - 4);
        }
    }
    t
}
/// (#371) an html page's <title> (its first 64 KB read; spaces and new lines one space; at most 200 bytes); none: no title
pub fn html_title(f: &std::path::Path) -> Option<B> {
    use std::io::Read;
    let mut b = Vec::new();
    crate::nf::File::open(f).ok()?.take(65536).read_to_end(&mut b).ok()?;
    let lo = b.to_ascii_lowercase();
    let i = crate::sh::index_of(&lo, b"<title")?;
    let s = i + lo[i..].iter().position(|&c| c == b'>')? + 1;
    let e = s + crate::sh::index_of(&lo[s..], b"</title")?;
    let mut t = B::new();
    for w in b[s..e].split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty()) {
        if !t.is_empty() {
            t.push(b' ');
        }
        t.extend_from_slice(w);
    }
    if t.len() > 200 {
        let mut k = 200;
        while k > 0 && (t[k] & 0xc0) == 0x80 {
            k -= 1;
        }
        t.truncate(k);
    }
    (!t.is_empty()).then_some(t)
}

/// (#371) the design pinned on a card: its newest page (title: the kept copy's <title>, else as pages has it; path: the copy kept
/// on the cards' machine, else as pages has it; url: a web one's; machine: another machine's file not kept here)
pub struct Design {
    pub title: B,
    pub path: B,
    pub url: B,
    pub machine: B,
    pub at: B,
}

/// #1362: an action or rule that only recorded the management role has no
/// confirmed recipient. A later registry or participant cannot supply one.
pub(crate) fn unbound_management(agent: &[u8], tab: &[u8]) -> bool {
    agent == b"server-root" && tab.is_empty()
}

pub(crate) fn assigned_to(owner: &[u8], agent: &[u8], tab: &[u8]) -> bool {
    !owner.is_empty() && !unbound_management(owner, b"") && (owner == tab || owner == agent)
}

fn ax(e: &[u8]) -> &[u8] {
    let p = index(e, b"|");
    if p == 0 {
        &[]
    } else {
        &e[p..]
    }
}
fn tk(s: &[u8], n: usize) -> B {
    let w = awk::words(s);
    match w.get(n - 1) {
        Some(&x) if x != b"-" => x.to_vec(),
        _ => B::new(),
    }
}
fn kd(s: &[u8]) -> &'static [u8] {
    if starts(s, b"file:") {
        b"file"
    } else {
        b"git"
    }
}
fn bare(s: &[u8]) -> &[u8] {
    if starts(s, b"file:") {
        &s[5..]
    } else {
        s
    }
}
fn hw(s: &[u8]) -> &'static [u8] {
    if s == b"read" {
        b"read"
    } else {
        b"reported"
    }
}
fn sm(a: &[u8], b: &[u8]) -> bool {
    !a.is_empty() && !b.is_empty() && (starts(a, b) || starts(b, a))
}
fn eqt(a: &[u8], ta: &[u8], b: &[u8], tb: &[u8]) -> bool {
    if !ta.is_empty() && !tb.is_empty() {
        ta == tb
    } else {
        sm(a, b)
    }
}
/// "true", "false", or "null" (kinds differ).
fn eqk(a: &[u8], ta: &[u8], b: &[u8], tb: &[u8]) -> &'static str {
    if a.is_empty() || b.is_empty() {
        return "false";
    }
    if kd(a) != kd(b) {
        return "null";
    }
    if kd(a) == b"file" {
        return if a == b { "true" } else { "false" };
    }
    if eqt(a, ta, b, tb) {
        "true"
    } else {
        "false"
    }
}
fn sc(a: &[u8], b: &[u8]) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let ends = |x: &[u8], y: &[u8]| x.len() > y.len() && x[x.len() - y.len() - 1] == b'/' && x.ends_with(y);
    ends(a, b) || ends(b, a)
}
fn wkd(w: &[u8]) -> &[u8] {
    substr(w, 1, Some(index(w, b":") as i64 - 1))
}
fn wky(w: &[u8]) -> &[u8] {
    substr(w, index(w, b":") as i64 + 1, None)
}
/// cc(): the first M characters (\037 a space), … when cut.
pub(crate) fn cc(s: &[u8], m: i64) -> B {
    let s: B = s.iter().map(|&c| if c == 0x1f { b' ' } else { c }).collect();
    let mut c = 0;
    for (i, &b) in s.iter().enumerate() {
        if b < 0x80 || b >= 0xc0 {
            c += 1;
            if c > m {
                let mut o = s[..i].to_vec();
                o.extend_from_slice("…".as_bytes());
                return o;
            }
        }
    }
    s
}
fn cat(parts: &[&[u8]]) -> B {
    parts.concat()
}
fn ekey(s: &[u8]) -> B {
    let p = "事件：".as_bytes();
    if !starts(s, p) {
        return B::new();
    }
    let w = awk::words(&s[p.len()..]);
    cat(&[w.first().copied().unwrap_or(b""), b" ", w.get(1).copied().unwrap_or(b"")])
}

/// cell_lines' one: (whom, kind, since, eta, words)
pub type CellLine = ((B, B), &'static str, f64, f64, B);

/// kit status --json's acts of one card, at most (more when more are not done)
const ACTS_LISTED: usize = 50;

impl Card {
    pub fn new(id: &[u8]) -> Card {
        Card {
            id: id.to_vec(),
            lines: Vec::new(),
            uq: HashSet::new(),
            la: 0,
            fo: false,
            fe: false,
            hs: Default::default(),
            hr: Default::default(),
            hrs: Vec::new(),
            lo: Vec::new(),
            lv: HashMap::new(),
            gc: B::new(),
            lp: B::new(),
            pgs: B::new(),
            pgu: HashSet::new(),
            dsg: 0,
            ev: false,
            dp: HashMap::new(),
            st: b"new".to_vec(),
            ti: B::new(),
            ch: B::new(),
            go: B::new(),
            ve: B::new(),
            wy: B::new(),
            bd: B::new(),
            lvl: B::new(),
            cl: BTreeMap::new(),
            cant: BTreeMap::new(),
            pv: false,
            ls: B::new(),
            last: 0,
            sd: 0,
            since: B::new(),
            on: HashMap::new(),
            ord: Vec::new(),
            ci: Vec::new(),
            gt: HashMap::new(),
            dn: HashMap::new(),
            dr: HashSet::new(),
            shj: B::new(),
            mi: Vec::new(),
            me: HashMap::new(),
            mst: HashMap::new(),
            mo: HashMap::new(),
            mrc: HashMap::new(),
            wk: HashMap::new(),
            asks: Vec::new(),
            dc: Vec::new(),
            up: 0,
        }
    }

    /// A card from its file's bytes (every line awk reads, the last one too when it has no new line).
    pub fn from_bytes(id: &[u8], data: &[u8]) -> Card {
        let mut c = Card::new(id);
        c.push_bytes(data);
        c
    }

    pub fn push_bytes(&mut self, data: &[u8]) {
        let mut d = data;
        if d.last() == Some(&b'\n') {
            d = &d[..d.len() - 1];
        }
        if data.is_empty() {
            return;
        }
        for l in d.split(|&c| c == b'\n') {
            if let Some(l) = Line::parse(l) {
                self.push(l);
            }
        }
    }

    /// One more line, folded (TASK_AWK's first loop for line i).
    pub fn push(&mut self, ln: Line) {
        self.lines.push(ln);
        let i = self.lines.len(); // 1-based, as awk's
        let l = &self.lines[i - 1];
        let (k, x, e) = (l.k.as_slice(), l.x.as_slice(), l.e.as_slice());
        let pat = patrol(x);
        if (k == b"reply" || k == b"fyi") && !pat {
            if !l.a.is_empty() || !l.b.is_empty() {
                self.la = i;
            } else if !e.is_empty() {
                self.uq.insert(i);
            }
        }
        let bar = index(e, b"|");
        let before = if bar > 0 { &e[..bar - 1] } else { &e[..0] };
        let after = if bar > 0 { &e[bar..] } else { &e[..0] };
        match k {
            b"new" => {
                self.since = l.t.clone();
                self.ti = x.to_vec();
                self.ch = e.to_vec();
                self.fe = l.a.is_empty() && l.b.is_empty() && !starts(x, "根因：".as_bytes());
            }
            b"set" => match e {
                b"byowner" => self.fo = true,
                b"event" => {
                    self.fe = false;
                    self.ev = true;
                }
                b"state" => self.st = x.to_vec(),
                b"title" => self.ti = x.to_vec(),
                b"channel" => self.ch = x.to_vec(),
                b"goal" => self.go = x.to_vec(),
                b"verify" => self.ve = x.to_vec(),
                b"why" => self.wy = x.to_vec(),
                b"bounds" => self.bd = x.to_vec(),
                b"level" => self.lvl = x.to_vec(),
                b"private" => self.pv = x == b"1",
                b"goalcard" => self.gc = x.to_vec(),
                b"sent" => self.hs = [tk(x, 1), tk(x, 2), tk(x, 5)],
                b"reviewed" => {
                    self.hr = [tk(x, 1), tk(x, 2), tk(x, 5)];
                    self.hrs.push(self.hr.clone());
                }
                // (#1203) taken back: the one passed before it, if any
                b"unreviewed" => {
                    let k = tk(x, 1);
                    self.hrs.retain(|h| h[0] != k);
                    self.hr = self.hrs.last().cloned().unwrap_or_default();
                }
                _ if starts(e, b"claude:") || starts(e, b"claude#") => {
                    let w = Want::parse(x);
                    let c = self.cl.entry(e[6..].to_vec()).or_default();
                    if l.a.is_empty() && l.b.is_empty() {
                        c.1 = w.clone();
                    }
                    (c.0, c.2) = (w, if l.a.is_empty() { l.b.clone() } else { l.a.clone() });
                }
                _ if starts(e, b"claude-cant#") => {
                    self.cant.insert(e[12..].to_vec(), x.to_vec());
                }
                _ if e == b"live" || starts(e, b"live:") => {
                    let lm = substr(e, 6, None).to_vec();
                    if !self.lv.contains_key(&lm) {
                        self.lo.push(lm.clone());
                    }
                    self.lv.insert(lm, Live { s: tk(x, 1), t: tk(x, 2), f: tk(x, 3), ft: tk(x, 4), h: tk(x, 5) });
                }
                _ => {}
            },
            b"take" | b"off" | b"from" => {
                let kk = if !l.b.is_empty() { l.b.clone() } else { cat(&[b"@", &l.a]) };
                if k == b"off" {
                    self.on.remove(&kk);
                } else {
                    if !self.ord.contains(&kk) {
                        self.ord.push(kk.clone());
                    }
                    self.on.insert(kk, i);
                    if self.st == b"new" && k == b"take" {
                        self.st = b"doing".to_vec();
                    }
                }
            }
            b"page" => {
                self.dsg = i;
                if !self.pgu.contains(x) {
                    self.pgu.insert(x.to_vec());
                    let web = starts(x, b"http://") || starts(x, b"https://");
                    let t = page_title(x);
                    let o = &mut self.pgs;
                    if !o.is_empty() {
                        o.extend_from_slice(b", ");
                    }
                    o.extend_from_slice(b"{\"path\": ");
                    if web {
                        o.extend_from_slice(b"null, \"url\": ");
                        q(o, x);
                    } else {
                        // (another machine's: as it was said)
                        let here = if e.is_empty() { crate::sh::page_here(x) } else { x.to_vec() };
                        q(o, &here);
                        o.extend_from_slice(b", \"url\": null");
                    }
                    o.extend_from_slice(b", \"title\": ");
                    q(o, &t);
                    o.extend_from_slice(b", \"machine\": ");
                    qn(o, e);
                    o.extend_from_slice(b", \"tab\": ");
                    qn(o, &l.b);
                    o.extend_from_slice(b", \"at\": ");
                    o.extend_from_slice(&l.t);
                    o.extend_from_slice(b"000}");
                }
            }
            b"reply" | b"fyi" | b"notice" => {
                self.last = i;
                if k == b"reply" && is_tab(&l.b) && !pat {
                    self.sd = i;
                }
            }
            b"done" => {
                self.st = b"done".to_vec();
                self.ls = x.to_vec();
                self.lp = l.pf.clone();
            }
            b"act" => self.ci.push(i),
            b"give" if bar > 0 => {
                let kv = num(before);
                let nc = self.ci.len() as f64;
                if kv >= 1.0 && kv <= nc && kv == kv.trunc() {
                    let ki = kv as usize;
                    let ai = self.ci[ki - 1];
                    let t = l.tn();
                    let newe = {
                        let old = &self.lines[ai - 1].e;
                        let p = index(old, b"|");
                        cat(&[if p > 0 { &old[..p - 1] } else { old }, b"|", after])
                    };
                    self.lines[ai - 1].e = newe;
                    self.gt.insert(ki as i64, t);
                }
            }
            b"actdone" => {
                if let Some(kk) = key(e) {
                    self.dn.insert(kk, l.tn());
                    self.dp.insert(kk, l.pf.clone());
                    if starts(&l.pf, "不做：".as_bytes()) {
                        self.dr.insert(kk);
                    } else {
                        self.dr.remove(&kk);
                    }
                }
            }
            b"after" if bar > 0 => {
                // act N K --after J: what action K waits for, J now
                let kv = num(before);
                if kv >= 1.0 && kv <= self.ci.len() as f64 {
                    let ai = self.ci[kv as usize - 1];
                    let newe = {
                        let old = &self.lines[ai - 1].e;
                        let p = index(old, b"|");
                        cat(&[after, b"|", if p > 0 { &old[p..] } else { b"" }])
                    };
                    self.lines[ai - 1].e = newe;
                }
            }
            b"shot" if bar > 0 => {
                let o = &mut self.shj;
                if !o.is_empty() {
                    o.extend_from_slice(b", ");
                }
                o.extend_from_slice(b"{\"name\": ");
                q(o, x);
                o.extend_from_slice(b", \"at\": ");
                o.extend_from_slice(&l.t);
                o.extend_from_slice(b"000, \"act\": ");
                if before.is_empty() {
                    o.extend_from_slice(b"null");
                } else {
                    o.extend_from_slice(fmt(num(before)).as_bytes());
                }
                o.extend_from_slice(b", \"by\": ");
                qn(o, if !l.a.is_empty() { &l.a } else { &l.b });
                o.extend_from_slice(b", \"bytes\": ");
                o.extend_from_slice(fmt(num(after)).as_bytes());
                o.push(b'}');
            }
            b"meet" => self.mi.push(i),
            b"wait" if bar > 0 => {
                if let Some(kk) = key(before) {
                    self.wk.insert(kk, Wait { key: x.to_vec(), since: l.tn(), eta: after.to_vec(), met: None, prog: None });
                }
            }
            b"met" | b"prog" if bar > 0 => {
                if let Some(kk) = key(before) {
                    let t = l.tn();
                    if let Some(w) = self.wk.get_mut(&kk) {
                        if w.met.is_none() {
                            let v = Some((t, after.to_vec(), x.to_vec()));
                            if k == b"met" {
                                w.met = v;
                            } else {
                                w.prog = v;
                            }
                        }
                    }
                }
            }
            b"meetend" => {
                if let Some(kk) = key(e) {
                    self.me.entry(kk).or_insert(i);
                }
            }
            b"meetstep" => {
                if let Some(kk) = key(e) {
                    self.mst.insert(kk, num(x));
                }
            }
            b"meetopt" => {
                if let Some(kk) = key(e) {
                    self.mo.entry(kk).or_default().push(x.to_vec());
                }
            }
            b"meetrec" => {
                if let Some(kk) = key(e) {
                    self.mrc.insert(kk, num(x));
                }
            }
            b"ask" => self.asks.push(i),
            _ => {}
        }
        self.mark(i);
    }

    /// (#300) line i's mark: "decision [auto] [K]" (K: the decision it replaces), "update <health>"; an answer taken back
    /// (收回：) takes back the decision its answer made
    fn mark(&mut self, i: usize) {
        let l = &self.lines[i - 1];
        if !markable(&l.k) {
            return;
        }
        if l.k == b"answer" && starts(&l.x, "收回：".as_bytes()) {
            let id = l.e.clone();
            let lines = &self.lines;
            if let Some(d) = self.dc.iter_mut().rev().find(|d| !d.undone && lines[d.i - 1].k == b"answer" && lines[d.i - 1].e == id) {
                d.undone = true;
            }
            return;
        }
        let w = awk::words(&l.pf);
        match w.first().copied() {
            Some(b"decision") => {
                let mut d = Dec { i, ..Default::default() };
                for x in &w[1..] {
                    if *x == b"auto" {
                        d.auto = true;
                    } else if !x.is_empty() && x.iter().all(u8::is_ascii_digit) {
                        d.rep = awk::num(x) as usize;
                    }
                }
                if l.k == b"answer" {
                    d.q = self.asks.iter().rev().map(|&j| &self.lines[j - 1]).find(|a| a.e == l.e).map(|a| a.x.clone()).unwrap_or_default();
                }
                let k = self.dc.len() + 1;
                if d.rep >= 1 && d.rep < k && self.dc[d.rep - 1].by == 0 {
                    self.dc[d.rep - 1].by = k;
                } else {
                    d.rep = 0;
                }
                self.dc.push(d);
            }
            Some(b"update") if w.get(1).is_some_and(|h| health(h).is_some()) => self.up = i,
            _ => {}
        }
    }

    /// (#300) the decisions (decision K: [K - 1])
    pub fn decisions(&self) -> &[Dec] {
        &self.dc
    }
    /// (#300-7) decision D is jay's: an answer to a question on the card, or said in jay's own terminal (no agent, no tab)
    pub fn dec_owner(&self, d: &Dec) -> bool {
        let l = self.l(d.i);
        l.k == b"answer" || (l.a.is_empty() && l.b.is_empty() && (l.k == b"reply" || l.k == b"fyi"))
    }
    /// (#492) the last N decisions still holding, in words, each cut to 80 characters (a question asked on the card checked against them)
    pub fn last_decisions(&self, n: usize) -> Vec<String> {
        let live: Vec<&Dec> = self.dc.iter().filter(|d| d.live()).collect();
        live[live.len().saturating_sub(n)..].iter().map(|d| { let t = String::from_utf8_lossy(&self.dec_text(d)).into_owned(); if t.chars().count() > 80 { t.chars().take(80).collect::<String>() + "…" } else { t } }).collect()
    }
    /// (#300) decision K in words for people: the answer's question with it
    fn dec_text(&self, d: &Dec) -> B {
        let l = self.l(d.i);
        if l.k != b"answer" {
            return l.x.clone();
        }
        let q: &[u8] = if d.q.is_empty() { &l.e } else { &d.q };
        cat(&[if d.auto { "沒人按，時間到照預設答「" } else { "站長答「" }.as_bytes(), q, "」：".as_bytes(), &l.x])
    }

    /// wdue(): when action J's wait is overdue: its eta; running (kit event progress): the eta window again from then, if later.
    fn wdue(&self, j: i64) -> Option<f64> {
        let w = self.wk.get(&j)?;
        if w.eta.is_empty() {
            return None;
        }
        let mut d = num(&w.eta);
        if let Some((pt, pr, _)) = &w.prog {
            if (pr == b"running" || pr == b"queued") && pt + d - w.since > d {
                d = pt + d - w.since;
            }
        }
        Some(d)
    }
    /// wst(): action J's wait: "", met, over, wait.
    fn wst(&self, j: i64, now: f64) -> &'static [u8] {
        match self.wk.get(&j) {
            None => b"",
            Some(w) if w.met.is_some() => b"met",
            Some(w) if !w.eta.is_empty() && self.wdue(j).is_some_and(|d| now >= d) => b"over",
            Some(_) => b"wait",
        }
    }

    fn l(&self, i: usize) -> &Line {
        &self.lines[i - 1]
    }

    /// TASK_AWK's tabs: the channel, then (tab, agent) of each that has it, in the order they first took it; none: no new line.
    /// (#743) more tabs than this on a card: a word naming no one goes to its first tab only (say_to)
    /// (each action's one and each who wrote on it, tab or else agent, counted once)
    pub fn crowded(&self) -> bool {
        let mut who = std::collections::HashSet::new();
        for &i in &self.ci {
            let (a, t) = self.wto(i);
            who.insert(if t.is_empty() { a } else { t });
        }
        for l in &self.lines {
            if l.k == b"reply" || l.k == b"fyi" {
                who.insert(if l.b.is_empty() { l.a.clone() } else { l.b.clone() });
            }
        }
        who.remove(&B::new());
        who.len() > CROWD
    }

    pub fn tabs(&self) -> Option<(B, Vec<(B, B)>)> {
        if self.since.is_empty() {
            return None;
        }
        let v = self.ord.iter().filter_map(|k| self.on.get(k)).map(|&j| (self.l(j).b.clone(), self.l(j).a.clone())).collect();
        Some((self.ch.clone(), v))
    }

    /// (#897) TAB (as written on the card) said `kit task take N --off` and since then neither took it nor spoke on it, and no
    /// open action is for it: a word that names no one is not sent to it, `members` leaves it out. Also for one that only
    /// opened the card or spoke on it, which has nothing taken to let go
    pub fn let_go(&self, tab: &[u8]) -> bool {
        let on = |k: &[u8]| matches!(k, b"off" | b"take" | b"from" | b"reply" | b"fyi" | b"page");
        let Some(l) = self.lines.iter().rfind(|l| !tab.is_empty() && l.b == tab && on(&l.k)) else { return false };
        // an action for it: by its tab, or (nobody has the card: wto knows no tab) by the tab or the agent it was given to
        let its = |(a, t): (B, B)| t == tab || (t.is_empty() && assigned_to(&a, &l.a, tab));
        l.k == b"off" && !(1..=self.ci.len()).any(|j| !self.dn.contains_key(&(j as i64)) && its(self.wto(self.ci[j - 1])))
    }

    /// (#492) whom a word on the card goes to when it names no one: of the tabs that took it, the first (the one it is
    /// with), each an open action is for, and each that said or took something on it since NOW-1 day (kit's notices not
    /// counted). One that took it once, did its part and left the card is not told again; (#693, a cell on #1133: every report
    /// for a day after its action was dropped, and no way to answer) nor one whose last action was dropped, till it speaks again.
    pub fn say_to(&self, now: i64) -> Vec<(B, B)> {
        let Some((_, took)) = self.tabs() else { return Vec::new() };
        // (#743 12/20: one action to each of 50 cells; each one's report went to the other 49, which each spent a turn
        // saying it wasn't theirs) a crowded card: its first tab only, the others hear what is named to them
        if took.len() > CROWD || self.crowded() {
            return took.into_iter().take(1).collect();
        }
        self.at_it(now)
    }
    /// say_to's, however crowded the card
    pub fn at_it(&self, now: i64) -> Vec<(B, B)> {
        let Some((_, took)) = self.tabs() else { return Vec::new() };
        let open: Vec<(B, B)> = (1..=self.ci.len()).filter(|j| !self.dn.contains_key(&(*j as i64))).map(|j| self.wto(self.ci[j - 1])).collect();
        let since = (now - 86400) as f64;
        took.into_iter()
            .enumerate()
            .filter(|(i, (t, a))| {
                // a line or an action is this tab's: its tab, or (one side without a tab) its agent
                let me = |b: &[u8], x: &[u8]| (!t.is_empty() && b == t.as_slice()) || (!a.is_empty() && (t.is_empty() || b.is_empty()) && x == a.as_slice());
                // (an action given to its address, --agent t9: the address is where wto keeps an agent)
                let mine = |(oa, ot): &(B, B)| !unbound_management(oa, ot) && (me(ot, oa) || (!t.is_empty() && oa == t));
                let its = |j: &usize| mine(&self.wto(self.ci[j - 1]));
                let shut = (1..=self.ci.len()).filter(its).filter_map(|j| self.dn.get(&(j as i64)).map(|d| (*d, self.dr.contains(&(j as i64))))).max_by(|x, y| x.0.total_cmp(&y.0));
                let from = shut.filter(|x| x.1).map_or(since, |x| since.max(x.0 + 1.0));
                *i == 0 || open.iter().any(mine) || self.lines.iter().any(|l| l.k != b"notice" && l.tn() >= from && me(&l.b, &l.a))
            })
            .map(|(_, x)| x)
            .collect()
    }

    /// TASK_AWK's wto: whom action line i wakes, (agent, tab): its own tab when no --agent, else the one its agent took it in.
    fn wto(&self, i: usize) -> (B, B) {
        let l = self.l(i);
        let mut ag = ax(&l.e).to_vec();
        let mut t = if ag.is_empty() { l.b.clone() } else { B::new() };
        if ag.is_empty() {
            ag = l.a.clone();
        }
        // A later participant cannot establish who owned a role-only management action.
        if t.is_empty() && !ag.is_empty() && !unbound_management(&ag, &t) {
            if let Some(o) = self.ord.iter().filter_map(|k| self.on.get(k)).map(|&j| self.l(j)).find(|o| o.a == ag && !o.b.is_empty()) {
                t = o.b.clone();
            }
        }
        (ag, t)
    }

    /// TASK_AWK's wake (TASK_WAKE=K): the channel, then (j, agent, tab, text) of each action not done that waits for K and
    /// only for done ones; none: no new line.
    /// ... and, when its --wait came before, what it came with (「；先到的 ci abc1234 沒過」; else empty)
    pub fn wake(&self, k: &[u8]) -> Option<(B, Vec<(usize, B, B, B, B)>)> {
        if self.since.is_empty() {
            return None;
        }
        let mut v = Vec::new();
        for (jj, &i) in self.ci.iter().enumerate() {
            let j = jj + 1;
            let a2 = af(&self.l(i).e);
            if self.dn.contains_key(&(j as i64)) || index(&cat(&[b",", a2, b","]), &cat(&[b",", k, b","])) == 0 {
                continue;
            }
            // (#585, t10v) with a --wait too: woken when both are there; the event that came first is kept (met), not woken
            if self.afters_done(j) && self.wk.get(&(j as i64)).is_none_or(|w| w.met.is_some()) {
                let (ag, t) = self.wto(i);
                // (#585, t10v) its --wait came first: what it came with, so a red is not read as a pass
                let got = self.wk.get(&(j as i64)).and_then(|w| w.met.as_ref().map(|m| (w, m))).map_or_else(B::new, |(w, m)| {
                    let r: &[u8] = match &m.1[..] { b"ok" => "過了".as_bytes(), b"fail" => "沒過".as_bytes(), b"time" => "時間到了".as_bytes(), x => x };
                    cat(&["；先到的 ".as_bytes(), wkd(&w.key), b" ", wky(&w.key), b" ", r])
                });
                v.push((j, ag, t, self.l(i).x.clone(), got));
            }
        }
        Some((self.ch.clone(), v))
    }

    /// (#693) action J not done waits for a time that came by NOW, not met yet
    pub fn time_due(&self, j: i64, now: i64) -> bool {
        !self.dn.contains_key(&j) && self.wk.get(&j).is_some_and(|w| w.met.is_none() && wkd(&w.key) == b"time" && now as f64 >= num(&w.eta))
    }
    /// action J's --after ones all done (none: true; an after on a dropped one: not done)
    fn afters_done(&self, j: usize) -> bool {
        let a = af(&self.l(self.ci[j - 1]).e);
        a.is_empty() || awk::split1(a, b',').iter().all(|w| key(w).is_some_and(|x| self.dn.contains_key(&x) && !self.dr.contains(&x)))
    }

    /// (#371) the design pinned on top: its newest page line (a kept copy: the 7th field); none: no page on it
    pub fn design(&self) -> Option<Design> {
        if self.dsg == 0 {
            return None;
        }
        let l = self.l(self.dsg);
        let web = starts(&l.x, b"http://") || starts(&l.x, b"https://");
        let kept = crate::sh::p(&l.pf);
        if !l.pf.is_empty() && kept.is_file() {
            let title = html_title(&kept).unwrap_or_else(|| page_title(&l.pf));
            return Some(Design { title, path: l.pf.clone(), url: B::new(), machine: B::new(), at: l.t.clone() });
        }
        let path = if web { B::new() } else if l.e.is_empty() { crate::sh::page_here(&l.x) } else { l.x.clone() };
        Some(Design { title: page_title(&l.x), path, url: if web { l.x.clone() } else { B::new() }, machine: l.e.clone(), at: l.t.clone() })
    }

    /// (#371) a card not done with more than 3 cells given its actions or 8 actions or more, and no page: whom to ask for one
    /// (its first taker: agent, tab); none: not such a card, or no one on it. (#150 action 86) takers with no action don't count,
    /// a cell counts once (its tab, not its agent and tab apart), and a card an event opened (CI red) is asked nothing
    pub fn no_design(&self) -> Option<(B, B)> {
        if self.since.is_empty() || self.st == b"done" || self.dsg > 0 || self.ev {
            return None;
        }
        let mut who: HashSet<B> = HashSet::new();
        for &i in &self.ci {
            let (a, t) = self.wto(i);
            if !a.is_empty() || !t.is_empty() {
                who.insert(if t.is_empty() { a } else { t });
            }
        }
        if who.len() <= 3 && self.ci.len() < 8 {
            return None;
        }
        let l = self.ord.iter().find_map(|k| self.on.get(k)).map(|&j| self.l(j))?;
        Some((l.a.clone(), l.b.clone()))
    }

    /// #377 B: each open action that waits for on:<key>, and the texts of the open actions that don't
    pub fn on_waits(&self) -> (Vec<OnWait>, Vec<B>) {
        let (mut w, mut t) = (Vec::new(), Vec::new());
        if self.since.is_empty() || self.st == b"done" {
            return (w, t);
        }
        for j in 1..=self.ci.len() {
            if self.dn.contains_key(&(j as i64)) {
                continue;
            }
            let x = self.l(self.ci[j - 1]).x.clone();
            match self.wk.get(&(j as i64)).filter(|k| k.met.is_none() && wkd(&k.key) == b"on") {
                Some(k) => w.push(OnWait { id: self.id.clone(), j, key: wky(&k.key).to_vec(), text: x, since: k.since, who: self.wto(self.ci[j - 1]) }),
                None => t.push(x),
            }
        }
        (w, t)
    }

    /// (#365 action 10) the asks its actions waited for: (done ones: J, the question, whom its wake went to; the open ones' questions)
    pub fn ask_waits(&self) -> (Vec<(usize, B, (B, B))>, Vec<B>) {
        let (mut d, mut o) = (Vec::new(), Vec::new());
        if self.since.is_empty() || self.st == b"done" {
            return (d, o);
        }
        for j in 1..=self.ci.len() {
            let Some(k) = self.wk.get(&(j as i64)).filter(|k| wkd(&k.key) == b"ask") else { continue };
            if self.dn.contains_key(&(j as i64)) {
                d.push((j, wky(&k.key).to_vec(), self.wto(self.ci[j - 1])));
            } else {
                o.push(wky(&k.key).to_vec());
            }
        }
        (d, o)
    }

    /// (#492 action 17) its open actions waiting for a cell's answer (ask:K, not met): (J, K, since when, whose action it is)
    pub fn ask_open(&self) -> Vec<(usize, B, f64, (B, B))> {
        if self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        (1..=self.ci.len())
            .filter(|&j| !self.dn.contains_key(&(j as i64)))
            .filter_map(|j| self.wk.get(&(j as i64)).filter(|k| k.met.is_none() && wkd(&k.key) == b"ask").map(|k| (j, wky(&k.key).to_vec(), k.since, self.wto(self.ci[j - 1]))))
            .collect()
    }

    /// (#365 action 6) its open actions that wait for jay's yes with no question on his list: on:jay-*, or 「等站長」 in its words and
    /// not waiting for an ask: (J, since when, whom its wake goes to)
    pub fn jay_waits(&self) -> Vec<(usize, f64, (B, B))> {
        if self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        (1..=self.ci.len())
            .filter(|&j| !self.dn.contains_key(&(j as i64)))
            .filter(|&j| {
                let w = self.wk.get(&(j as i64)).filter(|k| k.met.is_none());
                let (kd, ky) = w.map_or((&b""[..], &b""[..]), |k| (wkd(&k.key), wky(&k.key)));
                (kd == b"on" && ky.starts_with(b"jay")) || (kd != b"ask" && index(&self.l(self.ci[j - 1]).x, "等站長".as_bytes()) > 0)
            })
            .map(|j| (j, self.wk.get(&(j as i64)).map_or(self.l(self.ci[j - 1]).tn(), |k| k.since), self.wto(self.ci[j - 1])))
            .collect()
    }

    /// (#300 action 4) its open actions, a card not done: (J, whom its wake goes to, waiting for something still to come, when
    /// it last moved: given, a word from whom it is for, its wait met, set or changed, its words changed)
    pub fn open_acts(&self, c: &Ctx) -> Vec<(usize, (B, B), bool, f64)> {
        if self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        let st = self.state(c);
        (1..=self.ci.len())
            .filter(|&j| st.nst[j] != b"done")
            .map(|j| {
                let k = |l: &Line| key(l.e.split(|&c| c == b'|').next().unwrap_or(b""));
                let mv = self.lines.iter().filter(|l| matches!(l.k.as_slice(), b"retext" | b"wait" | b"after") && k(l) == Some(j as i64)).map(Line::tn).fold(st.nsi[j], f64::max);
                (j, self.wto(self.ci[j - 1]), st.nst[j] == b"waiting", mv)
            })
            .collect()
    }

    /// (#839) what each of its open actions leaves its cell at: (whom: (agent, tab), kind you|todo|wait, since, eta, in words). you:
    /// a question waits for jay (the words: that question's id); wait: something still to come; todo: nothing to wait for. A
    /// private card: no words of it
    pub fn cell_lines(&self, c: &Ctx) -> Vec<CellLine> {
        let own = self.private();
        self.open_acts(c)
            .into_iter()
            .map(|(j, to, waits, mv)| {
                let what = if own { "（私人）".as_bytes().to_vec() } else { cc(&self.l(self.ci[j - 1]).x, 40) };
                let tail = cat(&[&what, "（#".as_bytes(), &self.id, "）".as_bytes()]);
                let w = self.wk.get(&(j as i64)).filter(|w| w.met.is_none());
                let (kd, ky) = w.map_or((&b""[..], &b""[..]), |w| (wkd(&w.key), wky(&w.key)));
                if !waits {
                    return (to, "todo", mv, 0.0, cat(&["還沒做：".as_bytes(), &tail]));
                }
                if kd == b"ask" && c.live.contains_key(ky) {
                    return (to, "you", w.map_or(mv, |w| w.since), 0.0, ky.to_vec());
                }
                let eta = if matches!(kd, b"ask" | b"pr" | b"time" | b"act") { 0.0 } else { w.map_or(0.0, |w| num(&w.eta)) };
                (to, "wait", w.map_or(mv, |w| w.since), eta, cat(&[&self.wtx(c, w.map_or(b"", |w| &w.key)), "：".as_bytes(), &tail]))
            })
            .collect()
    }

    /// (#274) the keys of this card's waits KD:<key> not met, of actions not done, whose key begins with PRE; a done card: none
    pub fn open_waits(&self, kd: &[u8], pre: &[u8]) -> Vec<B> {
        if self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        (1..=self.ci.len() as i64).filter(|j| !self.dn.contains_key(j)).filter_map(|j| self.wk.get(&j)).filter(|w| w.met.is_none() && wkd(&w.key) == kd && wky(&w.key).starts_with(pre)).map(|w| wky(&w.key).to_vec()).collect()
    }

    /// (#150, t1h on 273ad38e) action J waits on one of these kinds (review, ask…) not met yet
    pub fn act_waits(&self, j: i64, kinds: &[&[u8]]) -> bool {
        self.wk.get(&j).is_some_and(|w| kinds.contains(&wkd(&w.key)))
    }

    /// (#1467) the action (card#k) action J, not done, waits for, not done either; none: it waits for no action
    pub fn act_wait(&self, j: i64) -> Option<B> {
        self.wk.get(&j).filter(|w| !self.dn.contains_key(&j) && w.met.is_none() && wkd(&w.key) == b"act").map(|w| wky(&w.key).to_vec())
    }

    /// (#150, t10v on 273ad38e) who action J is for and who wrote it: (agent, tab) each, once
    pub fn act_people(&self, j: i64) -> Vec<(B, B)> {
        let Some(&i) = usize::try_from(j).ok().filter(|&j| j >= 1).and_then(|j| self.ci.get(j - 1)) else { return Vec::new() };
        let (l, to) = (self.l(i), self.wto(i));
        let mut v = vec![to];
        if !v.iter().any(|x| x.0 == l.a && x.1 == l.b) && !(l.a.is_empty() && l.b.is_empty()) {
            v.push((l.a.clone(), l.b.clone()));
        }
        v
    }

    /// (#365 action 11) an action not done whose text names PR #PN, or a sha (7 digits or more) KEY begins with; a done card: none
    pub fn names(&self, pn: &[u8], key: &[u8]) -> bool {
        if self.since.is_empty() || self.st == b"done" {
            return false;
        }
        (1..=self.ci.len()).filter(|&j| !self.dn.contains_key(&(j as i64))).any(|j| {
            let x = &self.l(self.ci[j - 1]).x;
            x.split(|c| !c.is_ascii_alphanumeric() && *c != b'#').any(|w| (!pn.is_empty() && w.strip_prefix(b"#") == Some(pn)) || (w.len() >= 7 && key.starts_with(w)))
        })
    }

    /// TASK_AWK's event (TASK_EVK, TASK_EVKEY), a card of many: some action not done waits for it, not met (a key not a sha: the
    /// whole key); a done card or one with no new line: none
    pub fn waits_on(&self, kd: &[u8], key: &[u8]) -> bool {
        if self.since.is_empty() || self.st == b"done" {
            return false;
        }
        (1..=self.ci.len() as i64).any(|j| {
            !self.dn.contains_key(&j)
                && self.wk.get(&j).is_some_and(|w| {
                    let c = w.key.iter().position(|&c| c == b':').unwrap_or(w.key.len());
                    let y = w.key.get(c + 1..).unwrap_or(b"");
                    w.met.is_none() && &w.key[..c] == kd && if matches!(kd, b"ci" | b"scratch" | b"review") && !y.starts_with(b"next@") { awk::sha_hit(kd, y, key) } else { y == key }
                })
        })
    }

    /// TASK_AWK's left (kit task stopcheck: what is left for this tab, "id US kind US ..." lines, a meeting 分工 to close as splitx
    /// first) and mine (the cards this tab is on: "id US channel US title"); a done card or one with no new line: none.
    /// kit task stopcheck --json's asked (#341): the actions not done that wait --wait ask:<this tab> (ask_me), not met yet: "id US
    /// k US who waits (its --agent, else the tab that wrote it) US text" each; a done card: none
    pub fn asked(&self, h: &Here, mach: &[u8]) -> Vec<B> {
        if self.lines.is_empty() || self.since.is_empty() || self.st == b"done" || h.htab.is_empty() {
            return Vec::new();
        }
        (1..=self.ci.len())
            .filter(|&j| !self.dn.contains_key(&(j as i64)))
            .filter(|&j| self.wk.get(&(j as i64)).is_some_and(|w| w.met.is_none() && wkd(&w.key) == b"ask" && ask_me(wky(&w.key), &h.hagent, &h.htab, mach)))
            .map(|j| {
                let li = self.l(self.ci[j - 1]);
                let ag = ax(&li.e);
                let who: &[u8] = if !ag.is_empty() { ag } else if !li.b.is_empty() { &li.b } else { &li.a };
                [&self.id[..], j.to_string().as_bytes(), who, &li.x].join(&0x1f_u8)
            })
            .collect()
    }

    /// (#932) this tab's open actions that wait for a time after NOW, the wait set at SINCE or later: "#card/k text（等到 …）"
    /// (#693: when, for the cell to see at once which wait for another quota: two were told of ones put off to 00:20)
    pub(crate) fn put_off(&self, h: &Here, since: i64, now: i64) -> Vec<B> {
        if self.lines.is_empty() || self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        let ok = self.took(h);
        (1..=self.ci.len())
            .filter(|&j| !self.dn.contains_key(&(j as i64)) && self.for_here(j, h, ok))
            .filter(|&j| self.wk.get(&(j as i64)).is_some_and(|w| w.met.is_none() && wkd(&w.key) == b"time" && w.since as i64 >= since && awk::num(wky(&w.key)) as i64 > now))
            .map(|j| cat(&[b"#", &self.id, b"/", j.to_string().as_bytes(), b" ", String::from_utf8_lossy(&self.l(self.ci[j - 1]).x).chars().map(|c| if c.is_control() { ' ' } else { c }).take(24).collect::<String>().as_bytes(), "（等到 ".as_bytes(), crate::sh::date_at(awk::num(wky(&self.wk[&(j as i64)].key)) as i64, "+%m/%d %H:%M").unwrap_or_default().as_bytes(), "）".as_bytes()]))
            .collect()
    }

    /// this tab took the card
    fn took(&self, h: &Here) -> bool {
        !h.htab.is_empty() && (self.id == h.hhave || self.ord.iter().filter_map(|k| self.on.get(k)).any(|&j| self.l(j).b == h.htab))
    }
    /// action J is this tab's: given to it or its agent; to no one: the one that wrote it, OK (it took the card)
    fn for_here(&self, j: usize, h: &Here, ok: bool) -> bool {
        let li = self.l(self.ci[j - 1]);
        let ag = ax(&li.e);
        if ag.is_empty() { ok && li.b == h.htab } else { assigned_to(ag, &h.hagent, &h.htab) }
    }
    /// (#927) the Claude model and account KEY (":who", "#k") has on this card; OWN: only what the owner set counts
    pub(crate) fn claude(&self, key: &[u8], own: bool) -> Want {
        self.cl.get(key).map(|c| if own { c.1.clone() } else { c.0.clone() }).unwrap_or_default()
    }
    /// action J's, for the one WHO names (its tab, its agent): the action's own, else theirs on this card
    pub(crate) fn claude_act(&self, j: i64, who: &[&[u8]], own: bool) -> Want {
        who.iter().filter(|w| !w.is_empty()).fold(self.claude(format!("#{j}").as_bytes(), own), |a, w| a.or(&self.claude(&cat(&[b":", w]), own)))
    }
    /// KEY's setting for --json, and who set it (null: the owner)
    fn claude_json(&self, key: &[u8]) -> B {
        let by = self.cl.get(key).map_or(&b""[..], |c| &c.2);
        cat(&[&self.claude(key, false).json(), b", \"by\": ", &if by.is_empty() { b"null".to_vec() } else { crate::sh::json_s(by) }])
    }
    /// (#927) action J's setting as the one it is given to has it (its line, kept with why it could not be used)
    pub(crate) fn claude_line(&self, j: i64) -> B {
        let ag = self.ci.get(j as usize - 1).map(|&i| ax(&self.l(i).e).to_vec()).unwrap_or_default();
        self.claude_act(j, &[&ag], false).line()
    }
    /// why the cell of action J cannot be on its setting (claude_task.rs says it once); empty: it can, or the setting changed since
    fn claude_cant(&self, j: i64) -> &[u8] {
        let Some(x) = self.cant.get(j.to_string().as_bytes()) else { return b"" };
        x.strip_prefix(&self.claude_line(j)[..]).and_then(|r| r.strip_prefix(b" ")).unwrap_or(b"")
    }
    /// (#927) this tab's open actions (the ones that wait too), each with its setting
    pub(crate) fn jobs(&self, h: &Here, own: bool) -> Vec<Job> {
        if self.lines.is_empty() || self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        let ok = self.took(h);
        (1..=self.ci.len())
            .filter(|&j| !self.dn.contains_key(&(j as i64)) && self.for_here(j, h, ok))
            .map(|j| Job { id: self.id.clone(), k: j.to_string().into_bytes(), rank: level_rank(self.level()), want: self.claude_act(j as i64, &[&h.htab, &h.hagent], own) })
            .collect()
    }

    pub fn left(&self, c: &Ctx, h: &Here, mine: bool) -> Vec<B> {
        let mut o: Vec<B> = Vec::new();
        let n = self.lines.len();
        if n == 0 || self.since.is_empty() || self.st == b"done" {
            return o;
        }
        let now = c.now;
        let id = &self.id;
        let us = |p: &[&[u8]]| p.join(&0x1f_u8);
        let has = |list: &[u8], x: &[u8]| index(&cat(&[b",", list, b","]), &cat(&[b",", x, b","])) > 0;
        let gm = |x: &[u8]| !x.is_empty() && (x == h.hagent.as_slice() || x == h.htab.as_slice());
        let dn = |j: i64| self.dn.contains_key(&j);
        let ad = |w: &[u8]| key(w).is_some_and(|x| self.dn.contains_key(&x) && !self.dr.contains(&x));
        // meetings: who replied (rp), who not (mw)
        let nm = self.mi.len();
        let (mut rp, mut mw) = (vec![0usize; nm + 1], vec![B::new(); nm + 1]);
        for j in 1..=nm {
            let i = self.mi[j - 1];
            let mm = self.l(i);
            let ee = self.me.get(&(j as i64)).copied().unwrap_or(n + 1);
            for gx in awk::split1(&mm.e, b',') {
                let ok = (i + 1..ee).any(|t| {
                    let lt = self.l(t);
                    (lt.k == b"reply" || (lt.k == b"act" && mm.x == "分工".as_bytes())) && (lt.a == gx || lt.b == gx) && !patrol(&lt.x)
                });
                if ok {
                    rp[j] += 1;
                } else {
                    if !mw[j].is_empty() {
                        mw[j].push(b',');
                    }
                    mw[j].extend_from_slice(gx);
                }
            }
            if !mine && mm.x == "分工".as_bytes() && !self.me.contains_key(&(j as i64)) && rp[j] == 0 && now - mm.tn() >= 600.0 {
                o.push(us(&[id, b"splitx", j.to_string().as_bytes(), &self.ch]));
            }
        }
        let mut ok = self.took(h);
        let nc = self.ci.len();
        if mine {
            ok = ok || (1..=nc).any(|j| {
                !dn(j as i64) && self.for_here(j, h, false)
            });
            if ok {
                o.push(us(&[id, &self.ch, &self.ti]));
            }
            return o;
        }
        for j in 1..=nc {
            let li = self.l(self.ci[j - 1]);
            let jk = j as i64;
            if dn(jk) || !self.for_here(j, h, ok) {
                continue;
            }
            if !awk::split1(af(&li.e), b',').into_iter().all(ad) {
                continue;
            }
            let js = j.to_string();
            let y = self.wst(jk, now);
            let w = self.wk.get(&jk);
            let sfx: B = if y == b"wait" {
                let w = w.map(|w| w.key.as_slice()).unwrap_or(b"");
                let (kd, ky) = (wkd(w), wky(w));
                let gone = |x: &[u8]| {
                    !(c.live.contains_key(x) || is_tab(x) || index(&cat(&[b" ", &h.agents, b" "]), &cat(&[b" ", x, b" "])) > 0)
                        && !self.asks.iter().any(|&i| self.l(i).e == x)
                };
                let wpr = self.wk.get(&jk).and_then(|w| w.prog.as_ref()).map(|p| p.1.as_slice());
                if kd == b"ask" && (gone(ky) || (!c.live.contains_key(ky) && matches!(wpr, Some(b"withdrawn" | b"replaced")))) {
                    o.push(us(&[id, b"act", js.as_bytes(), &li.x, &cat(&["（等的 ask:".as_bytes(), ky, " 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）".as_bytes()])]));
                }
                continue;
            } else if y == b"met" {
                let w = w.unwrap();
                let (_, wr, wn) = w.met.as_ref().unwrap();
                let wn: B = if wn.is_empty() { B::new() } else { cat(&["，".as_bytes(), wn]) };
                cat(&["（等的 ".as_bytes(), &self.wsh(c, h, &w.key), " 到了：".as_bytes(), wr, &wn, "）".as_bytes()])
            } else if y == b"over" {
                let w = &w.unwrap().key;
                if wkd(w) == b"time" { "（等的時間到了）".into() } else { cat(&["（等的 ".as_bytes(), w, " 過了預計時間還沒到）".as_bytes()]) }
            } else if index(&li.x, "等".as_bytes()) > 0 || index(&li.x.to_ascii_lowercase(), b"wait") > 0 {
                format!("（要等什麼就用 kit task act {} {} --wait 種類:鍵 記下來，到了會叫醒你）", String::from_utf8_lossy(id), j).into_bytes()
            } else {
                B::new()
            };
            o.push(us(&[id, b"act", js.as_bytes(), &li.x, &sfx]));
        }
        if ok && !h.hagent.is_empty() {
            for j in 1..=nm {
                let x = &self.l(self.mi[j - 1]).x;
                if !self.me.contains_key(&(j as i64)) && x != "分工".as_bytes() && has(&mw[j], &h.hagent) {
                    o.push(us(&[id, b"meet", j.to_string().as_bytes(), x]));
                }
            }
        }
        for j in 1..=nm {
            let mm = self.l(self.mi[j - 1]);
            if self.me.contains_key(&(j as i64)) || mm.x != "分工".as_bytes() || (rp[j] == 0 && now - mm.tn() >= 600.0) {
                continue;
            }
            if mm.b == h.htab && !h.htab.is_empty() {
                o.push(us(&[id, b"split", j.to_string().as_bytes(), &self.ch]));
            } else if !h.hagent.is_empty() && has(&mw[j], &h.hagent) {
                o.push(us(&[id, b"splitq", j.to_string().as_bytes(), &self.ch]));
            }
        }
        for i in self.la + 1..=n {
            let e = &self.l(i).e;
            if self.uq.contains(&i) && ((has(e, &h.hagent) && !h.hagent.is_empty()) || (has(e, &h.htab) && !h.htab.is_empty())) {
                o.push(us(&[id, b"user", b"0", &self.l(i).x]));
                break;
            }
        }
        if gm(&gv(&self.gc, 1)) {
            let t = (1..=nc).any(|j| {
                let li = self.l(self.ci[j - 1]);
                let ag = ax(&li.e);
                !dn(j as i64) && self.wst(j as i64, now) == b"wait" && if !ag.is_empty() { assigned_to(ag, &h.hagent, &h.htab) } else { gm(&li.a) || gm(&li.b) }
            });
            if !t {
                o.push(us(&[id, b"goal", b"0", &gv(&self.gc, 4), &gv(&self.gc, 3)]));
            }
        }
        o
    }

    /// TASK_AWK's text (kit task show N): the card for people; ALL (--all, TASK_SHOWALL): the split meeting's replies too
    /// kit task show: a big card (over FOLD_DONE done actions, over FOLD_TALK thread lines) folds what is done and old unless
    /// `all` (#377: 165–460 KB cards); `act` prints that one action only
    pub fn text(&self, c: &Ctx, h: &Here, all: bool, act: Option<usize>) -> Option<B> {
        const FOLD_DONE: usize = 10;
        const FOLD_TALK: usize = 40;
        const KEEP_TALK: usize = 30;
        let n = self.lines.len();
        if n == 0 || self.since.is_empty() {
            return None;
        }
        let now = c.now;
        let st = self.state(c);
        let mut o = B::new();
        let mut pl = |p: &[&[u8]]| {
            for x in p {
                o.extend_from_slice(x);
            }
            o.push(b'\n');
        };
        let u = |s: &'static str| s.as_bytes();
        fn or<'x>(a: &'x [u8], b: &'x [u8]) -> &'x [u8] {
            if a.is_empty() { b } else { a }
        }
        // who took it (for people: the agent, else the tab)
        let (mut agt, mut sn) = (B::new(), HashSet::<&[u8]>::new());
        for kk in &self.ord {
            let Some(&j) = self.on.get(kk) else { continue };
            let lj = self.l(j);
            let k2 = or(&lj.a, &lj.b);
            if sn.insert(k2) {
                if !agt.is_empty() {
                    agt.extend_from_slice(u("、"));
                }
                agt.extend_from_slice(k2);
            }
        }
        pl(&[b"#", &self.id, b" ", &self.ti]);
        let chs = if self.ch.is_empty() { B::new() } else { cat(&[u("　頻道：#"), &self.ch]) };
        pl(&[u("狀態："), &self.st, &chs, u("　接的："), or(&agt, u("還沒有人"))]);
        if self.up > 0 {
            // (#300) the last progress update: its health in words, who and when, its line
            let l = self.l(self.up);
            let h = health(awk::words(&l.pf).get(1).copied().unwrap_or(b"")).map_or("", |h| h.2);
            pl(&[u("進度："), u(h), u("（"), or(or(&l.a, &l.b), u("你")), u("，"), ago(now - l.tn()).as_bytes(), u("）："), &l.x]);
        }
        if !self.go.is_empty() {
            pl(&[u("目標："), &self.go]);
        }
        if !self.gc.is_empty() {
            pl(&[u("目標卡：負責 "), &gv(&self.gc, 1), u("，期限 "), &gv(&self.gc, 3), u("，完成條件 "), &gv(&self.gc, 4)]);
        }
        for (v, w) in [(&self.wy, "為什麼："), (&self.bd, "邊界："), (&self.ve, "驗證："), (&self.ls, "下次怎麼改："), (&self.lp, "驗證過：")] {
            if !v.is_empty() {
                pl(&[u(w), v]);
            }
        }
        if !self.dc.is_empty() {
            // (#300) what was decided: the ones that still hold (--all: the replaced and taken back too, so marked)
            pl(&[u("定了的事：")]);
            let mut gone = 0;
            for (j, d) in self.dc.iter().enumerate() {
                if !d.live() && !all {
                    gone += 1;
                    continue;
                }
                let l = self.l(d.i);
                let who: &[u8] = if l.k == b"answer" { b"" } else { or(or(&l.a, &l.b), u("你")) };
                let mut x = cat(&[u("  決定 #"), (j + 1).to_string().as_bytes(), u("："), &self.dec_text(d), u("（"), who, if who.is_empty() { b"" } else { u("，") }, ago(now - l.tn()).as_bytes()]);
                if d.rep > 0 {
                    x.extend_from_slice(&cat(&[u("；取代 #"), d.rep.to_string().as_bytes()]));
                }
                if d.by > 0 {
                    x.extend_from_slice(&cat(&[u("；已被 #"), d.by.to_string().as_bytes(), u(" 取代")]));
                } else if d.undone {
                    x.extend_from_slice(u("；已收回"));
                }
                x.extend_from_slice(u("）"));
                pl(&[&x]);
            }
            if gone > 0 {
                pl(&[b"  ", gone.to_string().as_bytes(), u(" 則已取代或收回沒列（kit task show "), &self.id, u(" --all 看全部）")]);
            }
        }
        // (#693) the questions on it still asked, in their own words: another machine reads the card, not the question's file
        let mut asked = HashSet::new();
        for l in self.asks.iter().rev().map(|&i| self.l(i)).filter(|l| c.live.get(&l.e).is_some_and(|q| q.0 <= l.tn())) {
            if asked.insert(&l.e) {
                pl(&[u("還沒答的題 "), &l.e, u("："), &l.x]);
            }
        }
        // (#693) the files kept with it, the newest of a name: the path in the talk is the machine's that has it, no other reads it
        let mut kept: Vec<(String, &Line)> = Vec::new();
        for l in self.lines.iter().rev().filter(|l| l.k == b"page" && !l.pf.is_empty()) {
            let f = crate::sh::s(l.pf.rsplit(|&b| b == b'/').next().unwrap_or(b"")).chars().map(|c| if crate::sh::unseen(c) { '?' } else { c }).collect::<String>();
            if !f.is_empty() && !kept.iter().any(|k| k.0 == f) {
                kept.push((f, l));
            }
        }
        if !kept.is_empty() {
            let v: Vec<String> = kept.iter().take(5).map(|(f, l)| format!("{f}（{}，{}）", crate::sh::s(or(&l.b, u("你"))), ago(now - l.tn()))).collect();
            let more = if kept.len() > 5 { format!("；還有 {} 個（kit task show {} --json 的 pages）", kept.len() - 5, crate::sh::s(&self.id)) } else { String::new() };
            pl(&[u("附檔（哪一台都讀得到：kit task design "), &self.id, u(" --cat --page <檔名>）："), v.join("、").as_bytes(), more.as_bytes()]);
        }
        let [hs, hts, _] = &self.hs;
        let [hr, htr, _] = &self.hr;
        if !hs.is_empty() || !hr.is_empty() || !self.lo.is_empty() {
            let lse = |m: &Live| if !m.f.is_empty() { eqk(&m.f, &m.ft, hr, htr) } else { eqk(&m.s, &m.t, hr, htr) };
            let (mut ltx, mut lbx) = (B::new(), B::new());
            let (mut lsame, mut r) = (true, 0);
            for (j, lm) in self.lo.iter().enumerate() {
                let v = &self.lv[lm];
                if j > 0 {
                    ltx.extend_from_slice(u("、"));
                }
                let lm_ = if lm.is_empty() { B::new() } else { cat(&[lm, b" "]) };
                ltx.extend_from_slice(&lm_);
                ltx.extend_from_slice(substr(bare(&v.s), 1, Some(7)));
                if v.h != b"read" {
                    ltx.extend_from_slice(u("（回報）"));
                }
                if !hr.is_empty() && lse(v) != "true" {
                    if !lbx.is_empty() {
                        lbx.extend_from_slice(u("、"));
                    }
                    lbx.extend_from_slice(&lm_);
                }
                if v.h == b"read" && lsame {
                    if lse(v) != "true" {
                        lsame = false;
                    } else {
                        r += 1;
                    }
                }
            }
            let lsame = lsame && r > 0;
            let okk = eqk(hs, hts, hr, htr) == "true";
            let tail: B = if okk && lsame && lbx.is_empty() {
                u("（三個一樣）").to_vec()
            } else if okk {
                cat(&[u("（送審和審查一樣"), &if lbx.is_empty() { B::new() } else { cat(&[u("；"), &lbx, u("裝的不一樣")]) }, u("）")])
            } else {
                B::new()
            };
            let sh7 = |x: &[u8]| if x.is_empty() { u("—").to_vec() } else { substr(bare(x), 1, Some(7)).to_vec() };
            pl(&[u("送審："), &sh7(hs), u("　審查 OK："), &sh7(hr), u("　實際裝的："), or(&ltx, u("—")), &tail]);
        }
        let l: Vec<B> = self.cl.iter().filter(|(k, c)| k[0] == b':' && !c.0.none()).map(|(k, c)| cat(&[&k[1..], u(" 用 "), &c.0.say(), &if c.2.is_empty() { B::new() } else { cat(&[u("（"), &c.2, u(" 設的）")]) }])).collect();
        if !l.is_empty() {
            pl(&[u("Claude："), &l.join(u("；"))]);
        }
        let fold = !all && act.is_none() && (1..=self.ci.len()).filter(|&j| self.dn.contains_key(&(j as i64))).count() > FOLD_DONE;
        let mut folded = 0;
        for j in 1..=self.ci.len() {
            let jk = j as i64;
            if act.is_some_and(|a| a != j) {
                continue;
            }
            if fold && self.dn.contains_key(&jk) {
                folded += 1;
                continue;
            }
            let li = self.l(self.ci[j - 1]);
            let a2: B = af(&li.e).iter().flat_map(|&ch| if ch == b',' { u("、#").to_vec() } else { vec![ch] }).collect();
            let ag = or(or(or(ax(&li.e), &li.a), &li.b), u("你"));
            let mut x = cat(&[u("行動 #"), j.to_string().as_bytes(), u("："), &li.x, u("（"), ag]);
            if unbound_management(ax(&li.e), b"") && !self.dn.contains_key(&jk) {
                x.extend_from_slice(u("，原址待確認交接"));
            }
            if !a2.is_empty() {
                x.extend_from_slice(&cat(&[u("，等 #"), &a2]));
            }
            if !st.nxd[j].is_empty() {
                x.extend_from_slice(&cat(&[u("，在等："), &st.nxd[j], u(" 已取消，要改接")]));
            }
            if let Some(w) = self.wk.get(&jk) {
                x.extend_from_slice(&cat(&[u("，等 "), &self.wsh(c, h, &w.key)]));
                if let Some((_, wr, wn)) = &w.met {
                    // (#693) 「審 K」 done with 要改 is not a pass: said here too, not only in the words that woke it
                    x.extend_from_slice(&cat(&[u("（到了："), wr, u(if wn.starts_with(u(crate::task_w::SAID_NO)) { "，但審查是要改" } else { "" }), u("）")]));
                } else if let Some((t, wpr, wpn)) = &w.prog {
                    x.extend_from_slice(&cat(&[u("（"), or(wpn, wpr), u("；"), ago(now - t).as_bytes(), u("）")]));
                }
            }
            let w = self.claude(format!("#{j}").as_bytes(), false);
            if !w.none() {
                x.extend_from_slice(&cat(&[u("，用 "), &w.say()]));
            }
            let w = self.claude_cant(jk);
            if !w.is_empty() && !self.dn.contains_key(&jk) {
                x.extend_from_slice(&cat(&[u("，換不了 model 或帳號："), w]));
            }
            if self.dn.contains_key(&jk) {
                x.extend_from_slice(u("，做完了"));
                if let Some(d) = self.dp.get(&jk).filter(|d| !d.is_empty()) {
                    x.extend_from_slice(&cat(&[u("，驗證過："), d]));
                }
            }
            x.extend_from_slice(u("）"));
            for l in &self.lines {
                let p = index(&l.e, b"|");
                if l.k == b"shot" && p > 1 && num(&l.e[..p - 1]) == j as f64 {
                    x.extend_from_slice(&cat(&[u("\n  截圖："), &l.x]));
                }
            }
            pl(&[&x]);
        }
        if folded > 0 {
            pl(&[b"  ", folded.to_string().as_bytes(), u(" 個做完的行動沒列（kit task show "), &self.id, u(" --all 看全部，--act K 看一項）")]);
        }
        if act.is_none() {
            // (#693: 24 of one card's 32 were stopped ones)
            let mut off = 0;
            for x in crate::task_w::every::rules(self.lines.iter()) {
                if x.stop.is_some() && !all {
                    off += 1;
                } else {
                    pl(&[&crate::task_w::every::line(&x)]);
                }
            }
            if off > 0 {
                pl(&[b"  ", off.to_string().as_bytes(), u(" 條停了的定期沒列（kit task every "), &self.id, u(" 看全部）")]);
            }
        }
        if let Some(a) = act {
            if a == 0 || a > self.ci.len() {
                pl(&[u("沒有行動 #"), a.to_string().as_bytes(), u("：這張卡有 "), self.ci.len().to_string().as_bytes(), u(" 項")]);
            }
            return Some(o);
        }
        // meetings: who replied (a reply of theirs before its end, not a patrol); a 分工 meeting's replies folded (MRL)
        let mut mrl: HashSet<usize> = HashSet::new();
        for j in 1..=self.mi.len() {
            let jk = j as i64;
            let i = self.mi[j - 1];
            let mm = self.l(i);
            let ee = self.me.get(&jk).copied().unwrap_or(n + 1);
            let g = awk::split1(&mm.e, b',');
            let mut rp = 0;
            for gx in &g {
                let mut ok = false;
                for t in i + 1..ee {
                    let lt = self.l(t);
                    if (lt.k == b"reply" || (lt.k == b"act" && mm.x == u("分工"))) && (lt.a == *gx || lt.b == *gx) && !patrol(&lt.x) {
                        ok = true;
                        if lt.k == b"reply" && mm.x == u("分工") {
                            mrl.insert(t);
                        }
                    }
                }
                rp += ok as usize;
            }
            let a2: B = mm.e.iter().flat_map(|&ch| if ch == b',' { u("、").to_vec() } else { vec![ch] }).collect();
            let stp = self.mst.get(&jk).map_or(B::new(), |v| cat(&[u("；第 "), fmt(*v).as_bytes(), u(" 步")]));
            let end: &[u8] = if self.me.contains_key(&jk) { u("；已結論") } else { b"" };
            pl(&[u("會議 #"), j.to_string().as_bytes(), u("："), &mm.x, u("（"), &a2, u("；回了 "), rp.to_string().as_bytes(), b"/", g.len().to_string().as_bytes(), &stp, end, u("）")]);
            let rec = self.mrc.get(&jk).copied();
            for (t, ot) in self.mo.get(&jk).map_or(&[][..], |v| v).iter().enumerate() {
                pl(&[u("  做法 "), (t + 1).to_string().as_bytes(), u("："), ot, if rec == Some((t + 1) as f64) { u("（主管建議）") } else { b"" }]);
            }
            if let Some(&k) = self.me.get(&jk) {
                pl(&[u("  結論："), &self.l(k).x]);
            }
        }
        if !all && !mrl.is_empty() {
            pl(&[b"  ", mrl.len().to_string().as_bytes(), u(" 則分工會議回覆（kit task show "), &self.id, u(" --all 看全部）")]);
        }
        let mut talk: Vec<B> = Vec::new();
        for i in 1..=n {
            if mrl.contains(&i) && !all {
                continue;
            }
            let l = self.l(i);
            let ag = ago(now - l.tn());
            if l.k == b"reply" || l.k == b"fyi" || (l.k == b"notice" && !self.later(i)) {
                let kd = if l.k == b"reply" { B::new() } else { cat(&[u("（"), &l.k, u("）")]) };
                // (#385 行動 73) the patrol writes with no author: not 「你」 (what the person types), which read as the viewer's own
                let who = or(or(&l.a, &l.b), if patrol(&l.x) { u("kit") } else { u("你") });
                talk.push(cat(&[b"  ", ag.as_bytes(), b" ", who, &kd, u("："), &l.x]));
            } else if l.k == b"hc" {
                talk.push(cat(&[b"  ", ag.as_bytes(), b" ", &l.e, u(" → "), or(&l.b, &l.a), u("（hc）："), &l.x]));
            } else if l.k == b"shot" && index(&l.e, b"|") == 1 {
                talk.push(cat(&[u("    截圖："), &l.x]));
            }
        }
        let skip = if !all && talk.len() > FOLD_TALK { talk.len() - KEEP_TALK } else { 0 };
        if skip > 0 {
            pl(&[b"  ", skip.to_string().as_bytes(), u(" 則較早的討論沒列（kit task show "), &self.id, u(" --all 看全部）")]);
        }
        for t in &talk[skip..] {
            pl(&[t]);
        }
        Some(o)
    }

    /// TASK_AWK's page (kit task page, kit note --page): this tab's actions, done ones too, "id US k US done|todo|wait|doing US
    /// text US channel US done at US waits for" each
    pub fn page(&self, c: &Ctx, h: &Here) -> Vec<B> {
        let mut o: Vec<B> = Vec::new();
        if self.lines.is_empty() || self.since.is_empty() || self.st == b"done" {
            return o;
        }
        let mut ok = !h.htab.is_empty() && self.id == h.hhave;
        for k in &self.ord {
            if let Some(&j) = self.on.get(k) {
                ok |= !h.htab.is_empty() && self.l(j).b == h.htab;
            }
        }
        let ad = |w: &[u8]| key(w).is_some_and(|x| self.dn.contains_key(&x) && !self.dr.contains(&x));
        for j in 1..=self.ci.len() {
            let li = self.l(self.ci[j - 1]);
            let jk = j as i64;
            if !self.for_here(j, h, ok) {
                continue;
            }
            let t = awk::split1(af(&li.e), b',').into_iter().all(ad);
            let dt = self.dn.get(&jk);
            let st: &[u8] = if dt.is_some() { b"done" } else if !t { b"todo" } else if self.wst(jk, c.now) == b"wait" { b"wait" } else { b"doing" };
            let wk = self.wk.get(&jk).filter(|w| w.met.is_none()).map(|w| w.key.as_slice()).unwrap_or(b"");
            let dt = awk::fmt(dt.copied().unwrap_or(0.0));
            o.push([self.id.as_slice(), j.to_string().as_bytes(), st, &li.x, &self.ch, dt.as_bytes(), wk].join(&0x1f_u8));
        }
        o
    }

    /// (#1262) which of goal, bounds, verify the card does not say yet (the owner, 12/27「為什麼都沒寫」「這個不是必須的嗎」: 152 of 164
    /// open cards said none); none for a card a program opened (CI red, an event, a limit) and a goal card
    pub fn no_brief(&self) -> Vec<&'static str> {
        // (a program's: no cell and no agent opened it, <machine>/<user> at most)
        let auto = self.ev || self.lines.iter().find(|l| l.k == b"new").is_some_and(|l| l.a.is_empty() && !is_tab(&l.b));
        if self.lines.is_empty() || self.since.is_empty() || !self.gc.is_empty() || (auto && !self.fo) {
            return Vec::new();
        }
        self.brief().iter().filter(|x| x.1.is_empty()).map(|x| x.0).collect()
    }
    /// (#1262) its goal, bounds and verify, as they are now
    pub fn brief(&self) -> [(&'static str, &[u8]); 3] {
        [("goal", &self.go), ("bounds", &self.bd), ("verify", &self.ve)]
    }
    /// (#1278) kit task show N --seen: this card for the assistant that helps its owner think it over (kit talk see), one line of
    /// JSON: what it is, how far, the last 5 things said, who by NAME(agent, tab). Nothing of a private card; what looks like a
    /// secret out (redact.rs), each cut to what the assistant's side takes, all of it 2700 characters at most, the oldest words
    /// left out first
    pub fn seen(&self, name: impl Fn(&[u8], &[u8]) -> String) -> B {
        if self.pv || self.lines.is_empty() || self.since.is_empty() {
            return b"{}\n".to_vec();
        }
        let t = |x: &[u8], n: usize| crate::redact::redact_cut(&String::from_utf8_lossy(x), n);
        let st = match self.st.as_slice() {
            b"new" => "還沒人接",
            b"doing" => "進行中",
            b"review" => "審查中",
            b"verify" => "等驗收",
            _ => "做完了",
        };
        let f = [("title", t(&self.ti, 300)), ("goal", t(&self.go, 500)), ("bounds", t(&self.bd, 500)), ("check", t(&self.ve, 500)), ("state", st.into())];
        // (hc: from whom in the sixth field)
        let said: Vec<&Line> = self.lines.iter().rev().filter(|l| matches!(l.k.as_slice(), b"reply" | b"fyi" | b"hc" | b"answer") && !patrol(&l.x)).take(5).collect();
        let mut left = 2700 - f.iter().map(|x| x.1.chars().count()).sum::<usize>();
        let mut re: Vec<B> = Vec::new();
        for l in said {
            let who = match l.k.as_slice() {
                b"answer" => name(b"", b""),
                b"hc" => name(b"", &l.e),
                _ => name(&l.a, &l.b),
            };
            let x = redact_line(&who, &l.x);
            let n = x.chars().count();
            if n > left {
                break;
            }
            left -= n;
            re.push(crate::sh::json_s(x.as_bytes()));
        }
        re.reverse();
        let mut o = cat(&[b"{\"no\": ", &self.id]);
        for (k, v) in f {
            o.extend(cat(&[b", \"", k.as_bytes(), b"\": ", &crate::sh::json_s(v.as_bytes())]));
        }
        cat(&[&o, b", \"recent\": [", &re.join(&b", "[..]), b"]}\n"])
    }
    /// (#1262) whom kit task stopcheck asks for them: the first on the card that can write them (MUTE: agents with no shell to
    /// run kit in), else the cell that opened it; none: nobody can
    pub fn brief_who(&self, mute: &[B]) -> Option<(B, B)> {
        let on = self.ord.iter().filter_map(|k| self.on.get(k)).map(|&j| self.l(j));
        on.chain(self.lines.first()).filter(|l| !(l.a.is_empty() && l.b.is_empty()) && !mute.contains(&l.a)).map(|l| (l.a.clone(), l.b.clone())).next()
    }
    /// kit task stopcheck's line of it for this tab, while the card is open: "id US brief US 0 US 目標、…"
    pub fn brief_left(&self, h: &Here, mute: impl Fn() -> Vec<B>) -> Option<B> {
        let x = if self.st == b"done" { Vec::new() } else { self.no_brief() };
        if x.is_empty() || !(self.took(h) || self.lines.first().is_some_and(|l| l.b == h.htab)) {
            return None;
        }
        let (a, t) = self.brief_who(&mute())?;
        (if t.is_empty() { a == h.hagent } else { t == h.htab }).then(|| cat(&[&self.id, b"\x1fbrief\x1f0\x1f", brief_names(&x).as_bytes()]))
    }

    /// TASK_AWK's autodone (#259): a card not for you, doing, no question, no 驗證, every action done 2 hours: "id US proof".
    pub fn autodone(&self, c: &Ctx) -> Option<B> {
        if self.lines.is_empty() || self.since.is_empty() || (!c.all && self.st == b"done") {
            return None;
        }
        let s = self.state(c);
        let nc = self.ci.len();
        if s.fy != b"none" || self.st != b"doing" || s.nk > 0 || !self.ve.is_empty() || nc == 0 || self.recurs() || (c.brief && !self.no_brief().is_empty()) {
            return None;
        }
        let (mut b, mut x) = (0f64, B::new());
        for j in 1..=nc as i64 {
            let t = *self.dn.get(&j)?;
            if t > b {
                b = t;
            }
            if j > 1 {
                x.extend_from_slice("；".as_bytes());
            }
            x.extend_from_slice(format!("#{} ", j).as_bytes());
            x.extend_from_slice(&cc(self.dp.get(&j).map_or(&[][..], |v| v), 60));
        }
        (c.now - b >= 7200.0).then(|| cat(&[&self.id, b"\x1f", &cc(&cat(&["自動收：行動都做完 2 小時，".as_bytes(), &x]), 95)]))
    }

    /// (#956) a rule of its (kit task act --every) not stopped: a card that is never done by its actions being done
    fn recurs(&self) -> bool {
        crate::task_w::every::rules(self.lines.iter()).iter().any(|r| r.stop.is_none())
    }

    /// (#150 action 22) a doing card autodone leaves (its 驗證, jay opened it): every action done 2 hours, no question
    /// waiting, not told since the last one: "id US whom" (its taker on it now; none: empty).
    pub fn closeup(&self, c: &Ctx) -> Option<B> {
        if self.lines.is_empty() || self.since.is_empty() || self.st != b"doing" || self.ci.is_empty() || self.recurs() || self.autodone(c).is_some() {
            return None;
        }
        if self.state(c).nk > 0 {
            return None;
        }
        let b = (1..=self.ci.len() as i64).map(|j| self.dn.get(&j).copied()).try_fold(0f64, |m, t| t.map(|t| m.max(t)))?;
        let told = self.lines.iter().any(|l| l.tn() > b && starts(&l.x, CLOSEUP.as_bytes()));
        if c.now - b < 7200.0 || told {
            return None;
        }
        let who = self.ord.iter().find(|k| self.on.contains_key(*k)).map_or(&[][..], |k| k.strip_prefix(b"@").unwrap_or(k));
        Some(cat(&[&self.id, b"\x1f", who]))
    }

    /// kit task new --private / set private 1: its words not shown to others
    pub fn private(&self) -> bool {
        self.pv
    }
    /// its level (kit task set N level, kit task new --level; #300, #355): 緊急, 優先, 一般 (none set) or 不急
    pub fn level(&self) -> &[u8] {
        if self.lvl.is_empty() { "一般".as_bytes() } else { &self.lvl }
    }
    /// (its title, done)
    pub fn title_done(&self) -> (&[u8], bool) {
        (&self.ti, self.st == b"done")
    }
    /// kit task done N "下次怎麼改": what it said, on a done card
    pub fn lesson(&self) -> &[u8] {
        if self.st == b"done" { &self.ls } else { b"" }
    }

    /// TASK_AWK's chan (kit channel list): its channel and state, done cards too; a card with no new line: none.
    pub fn chan(&self) -> Option<(&[u8], &[u8])> {
        (!self.lines.is_empty() && !self.since.is_empty()).then(|| (&self.ch[..], &self.st[..]))
    }

    /// TASK_AWK's patrol (kit office patrol, kit office mine with P.mine): "id US why US ..." lines (see TASK_AWK's comment);
    /// a done card or one with no new line: none.
    pub fn patrol(&self, c: &Ctx, p: &Patrol) -> Vec<B> {
        let mut o: Vec<B> = Vec::new();
        let n = self.lines.len();
        if n == 0 || self.since.is_empty() || (!c.all && self.st == b"done") {
            return o;
        }
        let (now, id, idle) = (c.now, &self.id, p.idle);
        let us = |p: &[&[u8]]| p.join(&0x1f_u8);
        // the time from T to now in the windows not counted (down, stall), each second once
        let lost = |t: f64| {
            let mut w: Vec<(f64, f64)> = p.down.into_iter().chain(p.stall.iter().copied()).map(|(a, b)| (a.max(t), b.min(now))).filter(|(a, b)| b > a).collect();
            w.sort_by(|x, y| x.0.total_cmp(&y.0));
            let (mut s, mut e) = (0.0, f64::MIN);
            for (a, b) in w {
                let a = a.max(e);
                if b > a {
                    s += b - a;
                    e = b;
                }
            }
            s
        };
        // the patrol's own lines (pt: the last of each words, pc: how many in a row) and the last other line (lt)
        let (mut pt, mut pc, mut lt): (HashMap<B, f64>, HashMap<B, i64>, f64) = (HashMap::new(), HashMap::new(), 0.0);
        // (#492) the words already handed to the supervisor since the last other line: again only after a day, not every round
        let mut ek: std::collections::HashSet<B> = std::collections::HashSet::new();
        // (#492 12/25: #1147's #9 asked 25 times in a day, never handed on: others' lines on the card kept starting the count over)
        // every time each was asked (true: handed to the supervisor), for an action: counted since it last moved
        let mut pa: HashMap<B, Vec<(f64, bool)>> = HashMap::new();
        let nm_ = "次都沒動（".as_bytes();
        for l in &self.lines {
            if (l.k == b"reply" || l.k == b"notice") && patrol(&l.x) {
                // (#748) the question's words, without what it named after them (the actions waiting on nothing)
                let ask = "，現在卡在哪？".as_bytes();
                let x = match index(&l.x, ask) { k if k > 0 => l.x[..k - 1 + ask.len()].to_vec(), _ => l.x.clone() };
                pt.insert(x.clone(), l.tn());
                pa.entry(x.clone()).or_default().push((l.tn(), false));
                *pc.entry(x).or_insert(0) += 1;
                let k = index(&l.x, nm_);
                if k > 0 && l.x.ends_with("，請改派或決定".as_bytes()) {
                    let r = &l.x[k - 1 + nm_.len()..];
                    let q = index(r, "：".as_bytes());
                    let w = cat(&[PATROL, if q > 0 { &r[..q - 1] } else { b"" }, "，現在卡在哪？".as_bytes()]);
                    pt.insert(w.clone(), l.tn());
                    pa.entry(w.clone()).or_default().push((l.tn(), true));
                    ek.insert(w);
                }
            } else {
                lt = l.tn();
                pc.clear();
                ek.clear();
            }
        }
        let st = self.state(c);
        let nc = self.ci.len();
        let dn = |j: i64| self.dn.contains_key(&j);
        let ad = |w: &[u8]| key(w).is_some_and(|x| self.dn.contains_key(&x) && !self.dr.contains(&x));
        // (#335) an action waiting for a question jay has to answer (--wait ask:<a question still asked>): not stuck, jaywait
        // (KIT_RS_AS_BASH: as bash's TASK_AWK, for the tests that compare the two)
        let nb = std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty());
        let jw = |j: i64| nb && self.wk.get(&j).is_some_and(|w| w.met.is_none() && wkd(&w.key) == b"ask" && c.live.contains_key(wky(&w.key)));
        let pz = |o: &mut Vec<B>, w: &[u8], s: &[u8], sv: f64, x: &[u8], z: &[u8], y: &[u8], iw: f64| {
            let k = cat(&[PATROL, z, "，現在卡在哪？".as_bytes()]);
            // (an action given and not moved: since sv, when it last did, whatever else was said on the card)
            let since: Option<Vec<bool>> = (nb && starts(z, "行動 #".as_bytes())).then(|| pa.get(&k).into_iter().flatten().filter(|x| x.0 >= sv).map(|x| x.1).collect());
            let up = since.as_ref().map_or_else(|| ek.contains(&k), |v| v.contains(&true));
            let win = if nb && up { 86400.0_f64.max(idle) } else if iw != 0.0 { iw } else { idle };
            let within = pt.get(&k).is_some_and(|&t| now - t < win);
            let nd = since.map_or_else(|| pc.get(&k).copied().unwrap_or(0), |v| v.iter().filter(|x| !**x).count() as i64).to_string();
            o.push(us(&[id, w, s, x, z, if within { b"1" } else { b"0" }, nd.as_bytes(), ago(now - sv).as_bytes(), y]));
        };
        for j in 1..=nc {
            if (st.nst[j] == b"doing" || st.nst[j] == b"idle") && !st.nown[j].is_empty() {
                o.push(us(&[id, b"held", j.to_string().as_bytes(), &st.nown[j], &self.l(self.ci[j - 1]).x]));
            }
        }
        // meetings: who replied (rp), who not (mw); a 分工 no one answered in ten minutes: splitx
        let nm = self.mi.len();
        let (mut rp, mut mw) = (vec![0usize; nm + 1], vec![B::new(); nm + 1]);
        for j in 1..=nm {
            let i = self.mi[j - 1];
            let mm = self.l(i);
            let ee = self.me.get(&(j as i64)).copied().unwrap_or(n + 1);
            for gx in awk::split1(&mm.e, b',') {
                let ok = (i + 1..ee).any(|t| {
                    let lt = self.l(t);
                    (lt.k == b"reply" || (lt.k == b"act" && mm.x == "分工".as_bytes())) && (lt.a == gx || lt.b == gx) && !patrol(&lt.x)
                });
                if ok {
                    rp[j] += 1;
                } else {
                    if !mw[j].is_empty() {
                        mw[j].push(b',');
                    }
                    mw[j].extend_from_slice(gx);
                }
            }
            if mm.x == "分工".as_bytes() && !self.me.contains_key(&(j as i64)) && rp[j] == 0 && now - mm.tn() >= 600.0 {
                o.push(us(&[id, b"splitx", j.to_string().as_bytes(), &self.ch]));
            }
        }
        if p.mine && st.fy == b"none" {
            return o;
        }
        // repeat: the same words (nz) 3 times, no action 做成機制：<the first, cut>… yet
        let ow: B = self.ord.iter().find_map(|k| self.on.get(k)).map(|&j| self.l(j)).map(|l| if !l.a.is_empty() { l.a.clone() } else { l.b.clone() }).unwrap_or_default();
        let (mut rc, mut rf, mut ro, mut hv): (HashMap<B, i64>, HashMap<B, usize>, Vec<B>, HashSet<B>) = Default::default();
        // (#152 action 74, not KIT_RS_AS_BASH: the same words again within 30 minutes are a resend, counted once; who wrote them
        // most is who gets the action)
        let (mut rt, mut rw): (HashMap<B, f64>, HashMap<B, Vec<B>>) = Default::default();
        // (#644) the actions a recurring rule opened (everyrun "R|K"): the same words each round because it is a mechanism already;
        // what its owner writes on the card while the round is open is its report, the same words each time too
        let er: HashMap<usize, (&[u8], f64, f64)> = self
            .lines
            .iter()
            .filter(|l| l.k == b"everyrun")
            .filter_map(|l| {
                let k = std::str::from_utf8(&l.e).ok()?.split_once('|')?.1.parse::<usize>().ok()?;
                let i = *self.ci.get(k.checked_sub(1)?)?;
                let a = self.l(i);
                Some((i, (&a.e[index(&a.e, b"|")..], a.tn(), self.dn.get(&(k as i64)).copied().unwrap_or(f64::INFINITY))))
            })
            .collect();
        let report = |l: &Line| l.k != b"act" && er.values().any(|&(w, t0, t1)| !w.is_empty() && (l.a == w || l.b == w) && l.tn() >= t0 && l.tn() <= t1);
        for (ii, l) in self.lines.iter().enumerate() {
            if er.contains_key(&(ii + 1)) || report(l) {
                continue;
            }
            if l.k == b"act" && starts(&l.x, "做成機制：".as_bytes()) {
                hv.insert(l.x.clone());
                continue;
            }
            if (l.k != b"act" && l.k != b"reply" && l.k != b"fyi") || patrol(&l.x) || (l.a.is_empty() && !is_tab(&l.b)) {
                continue;
            }
            let x = nz(&l.x);
            if x.len() < 7 || (nb && one_review(&l.x)) {
                continue;
            }
            if nb {
                if rt.get(&x).is_some_and(|&t| l.tn() - t < 1800.0) {
                    continue;
                }
                rt.insert(x.clone(), l.tn());
                rw.entry(x.clone()).or_default().push(if !l.a.is_empty() { l.a.clone() } else { l.b.clone() });
            }
            if !rc.contains_key(&x) {
                rf.insert(x.clone(), ii + 1);
                ro.push(x.clone());
            }
            *rc.entry(x).or_insert(0) += 1;
        }
        for x in &ro {
            let t = if nb { ct_at(&self.l(rf[x]).x) } else { ct(&self.l(rf[x]).x) };
            if rc[x] >= 3 && !hv.iter().any(|h| h["做成機制：".len()..].starts_with(t)) {
                let who = rw.get(x).and_then(|v| v.iter().max_by_key(|w| (v.iter().filter(|y| y == w).count(), std::cmp::Reverse(v.iter().position(|y| y == *w))))).cloned();
                o.push(us(&[id, b"repeat", rc[x].to_string().as_bytes(), t, who.as_ref().unwrap_or(&ow)]));
            }
        }
        // idle: nothing for IDLE (not when every action not done waits for its event); ask: an hour; user: ten minutes
        // (#748, t1d6 12/20: asked three times a day and answered each time, a 沒驗 action waiting on nothing kept it idle) nw:
        // the actions not done that wait on nothing, handed to the patrol to name in its question
        let (mut any, mut nw) = (false, Vec::<B>::new());
        for j in 1..=nc {
            if !dn(j as i64) {
                any = true;
                let az = awk::split1(af(&self.l(self.ci[j - 1]).e), b',').into_iter().any(|w| !ad(w));
                if self.wst(j as i64, now) != b"wait" && !az && !jw(j as i64) {
                    nw.push(format!("#{j}").into_bytes());
                }
            }
        }
        let x = any && nw.is_empty();
        // (#527) nothing left to do on it but a question to jay asked on it (a Natasha question's card): waiting on jay, not idle
        let ja = nb && (1..=nc).all(|j| dn(j as i64)) && self.asks.iter().any(|&i| c.live.contains_key(&self.l(i).e));
        // (#492 12/20: #760, #700 asked between runs) a recurring card with every action done waits for its rule, not idle
        let ev = !any && self.recurs();
        if self.st != b"new" && now - lt - lost(lt) >= idle && !x && !ja && !ev {
            pz(&mut o, b"idle", fmt(lt).as_bytes(), lt, &self.ti, "很久沒有動靜".as_bytes(), &if nb { nw.join("、".as_bytes()) } else { B::new() }, 0.0);
        }
        // (#335) the questions to jay it waits for, asked on it (still asked) or an action's --wait ask:<it>: "id US jaywait US
        // question US since", not stuck (kit office report, mine count them)
        if let Some(a1) = st.a1.filter(|_| !nb) {
            if now - a1 - lost(a1) >= 3600.0 {
                pz(&mut o, b"ask", fmt(a1).as_bytes(), a1, &st.x1, "問的事還沒有回".as_bytes(), b"", 0.0);
            }
        }
        let mut jq: Vec<&[u8]> = Vec::new();
        for &i in self.asks.iter().filter(|_| nb) {
            jq.push(&self.l(i).e);
        }
        for j in 1..=nc {
            if !dn(j as i64) && jw(j as i64) {
                jq.push(wky(&self.wk[&(j as i64)].key));
            }
        }
        let mut seen: HashSet<&[u8]> = HashSet::new();
        for q in jq {
            if let Some((since, _)) = c.live.get(q).filter(|_| seen.insert(q)) {
                o.push(us(&[id, b"jaywait", q, fmt(*since).as_bytes()]));
            }
        }
        if st.qa > 0 {
            let l = self.l(st.qa);
            if now - l.tn() - lost(l.tn()) >= 600.0 {
                pz(&mut o, b"user", &l.t, l.tn(), &l.x, "站長問的話還沒回".as_bytes(), &l.e, 600.0);
            }
        }
        // act: the oldest whose after are all done, IDLE since the last of them; the oldest given and not moved for ACTIDLE
        let mut b: Option<(f64, &[u8], B)> = None;
        for j in 1..=nc {
            let li = self.l(self.ci[j - 1]);
            let a2 = af(&li.e);
            if dn(j as i64) || a2.is_empty() || self.wst(j as i64, now) == b"wait" {
                continue;
            }
            let mut t = 0f64;
            for w in awk::split1(a2, b',') {
                if !ad(w) {
                    t = -1.0;
                    break;
                }
                let d = key(w).and_then(|k| self.dn.get(&k)).copied().unwrap_or(0.0);
                if d > t {
                    t = d;
                }
            }
            if t > 0.0 && now - t - lost(t) >= idle && b.as_ref().map_or(true, |b| t < b.0) {
                let ag = ax(&li.e);
                b = Some((t, &li.x, if !ag.is_empty() { ag.to_vec() } else { li.b.clone() }));
            }
        }
        if let Some((t, bx, bo)) = b {
            pz(&mut o, b"act", fmt(t).as_bytes(), t, bx, "等的行動都做完了還沒開始".as_bytes(), &bo, 0.0);
        }
        let mut b: Option<(f64, usize)> = None;
        for j in 1..=nc {
            if st.nst[j] == b"idle" && !jw(j as i64) && af(&self.l(self.ci[j - 1]).e).is_empty() && now - st.nsi[j] - lost(st.nsi[j]) >= p.actidle && b.map_or(true, |b| st.nsi[j] < b.0) {
                b = Some((st.nsi[j], j));
            }
        }
        if let Some((t, j)) = b {
            let z = format!("行動 #{} 派了還沒動", j);
            pz(&mut o, b"act", fmt(t).as_bytes(), t, &self.l(self.ci[j - 1]).x, z.as_bytes(), &st.nown[j], p.actidle);
        }
        // meet: the oldest open one still waiting for a reply, IDLE since it began
        let mut b: Option<(f64, usize)> = None;
        for j in 1..=nm {
            let mm = self.l(self.mi[j - 1]);
            if !self.me.contains_key(&(j as i64)) && mm.x != "分工".as_bytes() && !mw[j].is_empty() && now - mm.tn() - lost(mm.tn()) >= idle && b.map_or(true, |b| mm.tn() < b.0) {
                b = Some((mm.tn(), j));
            }
        }
        if let Some((t, j)) = b {
            pz(&mut o, b"meet", fmt(t).as_bytes(), t, &self.l(self.mi[j - 1]).x, "會議等回覆".as_bytes(), &cat(&[j.to_string().as_bytes(), b"|", &mw[j]]), 0.0);
        }
        // assigned: an action given to someone (kept: the patrol checks whether it can be woken). (#341, not KIT_RS_AS_BASH) one
        // waiting for a time still to come or an event (on:): a last field w, only a tab gone (hc knows no such tab or machine)
        // counts; an action waiting ask:<a tab> gone: the same, to the supervisor to give it to another
        let ww = |j: i64| nb && self.wk.get(&j).is_some_and(|w| w.met.is_none() && matches!(wkd(&w.key), b"time" | b"on")) && self.wst(j, now) == b"wait";
        for j in 1..=nc {
            let li = self.l(self.ci[j - 1]);
            let ag = ax(&li.e);
            let w = self.wk.get(&(j as i64));
            if !dn(j as i64) && !ag.is_empty() && !w.is_some_and(|w| w.met.is_none() && starts(&w.key, b"ask:")) {
                let z = cat(&[format!("行動 #{} 派給的 ", j).as_bytes(), ag, " 叫不醒（叫不到，或那格沒有 agent 在跑），請重開那格或改派".as_bytes()]);
                pz(&mut o, b"assigned", fmt(li.tn()).as_bytes(), li.tn(), &li.x, &z, ag, 0.0);
                if ww(j as i64) {
                    o.last_mut().unwrap().extend_from_slice(b"\x1fw");
                }
            }
            if let Some(w) = w.filter(|w| nb && !dn(j as i64) && w.met.is_none() && wkd(&w.key) == b"ask" && is_tab(wky(&w.key)) && !jw(j as i64)) {
                let z = cat(&[format!("行動 #{} 等的 ", j).as_bytes(), wky(&w.key), " 已經不在（叫不到那格），請改派或改等別格".as_bytes()]);
                pz(&mut o, b"assigned", fmt(w.since).as_bytes(), w.since, &li.x, &z, wky(&w.key), 0.0);
                // (#492 12/20: #641 four actions asked home/t2 for a day and a half, its Claude gone, a bash left) a: a tab
                // with only a shell answers no question either
                o.last_mut().unwrap().extend_from_slice(b"\x1fa");
            }
        }
        // waits: a time come, past the eta, a kind never sent
        for j in 1..=nc {
            let i = self.ci[j - 1];
            let li = self.l(i);
            let Some(w) = self.wk.get(&(j as i64)).filter(|w| !dn(j as i64) && w.met.is_none()) else { continue };
            let js = j.to_string();
            let x = wkd(&w.key);
            if x == b"time" {
                if now >= num(&w.eta) {
                    let (ag, t) = self.wto(i);
                    let ready: &[u8] = if self.afters_done(j) { b"1" } else { b"0" }; // (#585) 0: kept, woken by the last after
                    o.push(us(&[id, b"timeup", js.as_bytes(), &ag, &t, &li.x, &self.ch, wky(&w.key), ready]));
                }
                continue;
            }
            if x != b"act" && index(&p.evs, &cat(&[b",", x, b","])) == 0 {
                o.push(us(&[id, b"unwired", x]));
            }
            if let Some(t) = self.wdue(j as i64).filter(|&t| now >= t + lost(w.since) && !jw(j as i64)) {
                let z = cat(&["等 ".as_bytes(), &w.key, format!(" 過了預計時間（行動 #{}）", j).as_bytes()]);
                let k = cat(&[PATROL, &z, "，現在卡在哪？".as_bytes()]);
                let ag = ax(&li.e);
                let nd = pc.get(&k).copied().unwrap_or(0).to_string();
                let over = fmt(awk::int((now - t) / 60.0));
                let within: &[u8] = if pt.get(&k).is_some_and(|&p| p >= w.since) { b"1" } else { b"0" };
                o.push(us(&[id, b"overdue", fmt(t).as_bytes(), &li.x, &z, within, nd.as_bytes(), ago(now - t).as_bytes(), if !ag.is_empty() { ag } else { &li.b }, js.as_bytes(), &w.key, over.as_bytes()]));
            }
        }
        if !self.gc.is_empty() {
            let due = num(&gv(&self.gc, 2));
            // (#492 action 566: #896, asked eight times in a day) every open action waits for a time to come: nothing to ask till then
            let mut open = (1..=nc).filter(|&j| !dn(j as i64)).peekable();
            let timed = open.peek().is_some() && open.all(|j| self.wk.get(&(j as i64)).is_some_and(|w| w.met.is_none() && wkd(&w.key) == b"time" && now < num(&w.eta)));
            if now >= due && !timed {
                let g1 = gv(&self.gc, 1);
                let z = cat(&["目標卡過了期限還沒達成（負責 ".as_bytes(), &g1, "）".as_bytes()]);
                pz(&mut o, b"goal_overdue", fmt(due).as_bytes(), due, &gv(&self.gc, 4), &z, &g1, 0.0);
            }
        }
        o
    }

    /// wsh(): a wait for people (wait_show): time:M/D HH:MM here, ask:<machine>/<tab>, #N 行動 K 做完.
    fn wsh(&self, c: &Ctx, h: &Here, w: &[u8]) -> B {
        let dig = |x: &[u8]| !x.is_empty() && x.iter().all(u8::is_ascii_digit);
        if let Some(t) = w.strip_prefix(b"time:").filter(|t| dig(t)) {
            return cat(&[b"time:", mdhm(num(t), c.tzo()).as_bytes()]);
        }
        if let Some(t) = w.strip_prefix(b"ask:") {
            if !h.mach.is_empty() && t.first() == Some(&b't') && t.get(1).is_some_and(u8::is_ascii_digit) && t[1..].iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) {
                return cat(&[b"ask:", &h.mach, b"/", t]);
            }
        }
        if let Some(t) = w.strip_prefix(b"act:") {
            if let Some(p) = t.iter().position(|&c| c == b'#') {
                if dig(&t[..p]) && dig(&t[p + 1..]) {
                    return cat(&[b"#", &t[..p], " 行動 ".as_bytes(), &t[p + 1..], " 做完".as_bytes()]);
                }
            }
        }
        w.to_vec()
    }

    /// TASK_AWK's event for KIND:KEY (a whole key): the actions not done that wait for it, not met; a done card: none
    pub fn waiting(&self, kd: &[u8], key: &[u8]) -> Vec<usize> {
        if self.since.is_empty() || self.st == b"done" {
            return Vec::new();
        }
        (1..=self.ci.len())
            .filter(|&j| !self.dn.contains_key(&(j as i64)) && self.wk.get(&(j as i64)).is_some_and(|w| w.met.is_none() && wkd(&w.key) == kd && wky(&w.key) == key))
            .collect()
    }

    /// TASK_AWK's event (TASK_EVK, TASK_EVKEY): (j, agent, tab, text) of each action not done that waits for KIND:KEY, not met (ci,
    /// scratch, review: either key a prefix of the other); a done card is in (task_cards leaves it out when there are more); no new line: none
    /// ... and whether its --after ones are done too (false: the event is kept, the one waking it is the last after done)
    pub fn event_acts(&self, kd: &[u8], key: &[u8]) -> Vec<(usize, B, B, B, bool)> {
        if self.since.is_empty() {
            return Vec::new();
        }
        let sha = matches!(kd, b"ci" | b"scratch" | b"review");
        (1..=self.ci.len())
            .filter(|&j| {
                !self.dn.contains_key(&(j as i64))
                    && self.wk.get(&(j as i64)).is_some_and(|w| {
                        let x = wky(&w.key);
                        w.met.is_none() && wkd(&w.key) == kd && if sha && !x.starts_with(b"next@") { awk::sha_hit(kd, x, key) } else { x == key }
                    })
            })
            .map(|j| {
                let i = self.ci[j - 1];
                let (ag, t) = self.wto(i);
                (j, ag, t, self.l(i).x.clone(), self.afters_done(j))
            })
            .collect()
    }

    /// 緊急 and being done (new or doing): what the other cards make way for (#365 action 4 ③)
    pub fn urgent(&self) -> bool {
        self.lvl == LEVELS[0].as_bytes() && matches!(&self.st[..], b"new" | b"doing")
    }

    /// The questions that still wait (asks) and each action now: what render, patrol and autodone all start from.
    fn state(&self, c: &Ctx) -> St {
        let n = self.lines.len();
        // asks: the ones whose question still waits
        let (mut ak, mut nk, mut a1, mut fq, mut fv) = (B::new(), 0, None::<usize>, 0, 0);
        let mut sk: HashSet<&[u8]> = HashSet::new();
        for &i in &self.asks {
            let l = self.l(i);
            if let Some((since, kind)) = c.live.get(&l.e) {
                if *since <= l.tn() && !sk.contains(l.e.as_slice()) {
                    sk.insert(&l.e);
                    if nk > 0 {
                        ak.extend_from_slice(b", ");
                    }
                    nk += 1;
                    q(&mut ak, &l.e);
                    if nk == 1 {
                        a1 = Some(i);
                    }
                    if kind == b"v" {
                        fv += 1;
                    } else if kind != b"f" {
                        fq += 1;
                    }
                }
            }
        }
        let qa = (self.la + 1..=n).find(|i| self.uq.contains(i)).unwrap_or(0);
        let fe = self.fe && self.gc.is_empty();
        let fy: &[u8] = if fq > 0 {
            b"ask"
        } else if fv > 0 {
            b"accept"
        } else if self.fo || fe {
            b"opened"
        } else {
            b"none"
        };
        let fw: B = if fq > 0 {
            format!("有 {} 題要你答", fq).into_bytes()
        } else if fv > 0 {
            "要你驗收".into()
        } else if self.fo || fe {
            "你開的".into()
        } else {
            "不用你做事".into()
        };
        // each action now
        let nc = self.ci.len();
        let dn = |j: i64| self.dn.contains_key(&j);
        let ad = |j: i64| self.dn.contains_key(&j) && !self.dr.contains(&j); // (an after on a dropped one: not met)
        let mut nown: Vec<B> = vec![B::new(); nc + 1];
        let mut nl2 = vec![0usize; nc + 1];
        let mut nst: Vec<&[u8]> = vec![b""; nc + 1];
        let mut nsi = vec![0f64; nc + 1];
        let mut nwk: Vec<B> = vec![B::new(); nc + 1];
        let mut nxd: Vec<B> = vec![B::new(); nc + 1];
        let mut nnx: Vec<Option<f64>> = vec![None; nc + 1];
        let mut nap: Vec<usize> = vec![0; nc + 1];
        // what a cell said (its line, its time), read once: a card can have hundreds of actions, each looks for its owner's last word
        // (#733) not kit's notices: they bear the cell's name (its wait came, an action given to another channel) and it said none
        let said: Vec<(usize, f64, &Line)> = (1..=n)
            .map(|t| (t, self.l(t)))
            .filter(|(_, l)| matches!(l.k.as_slice(), b"reply" | b"fyi" | b"wait") && !patrol(&l.x))
            .map(|(t, l)| (t, l.tn(), l))
            .collect();
        for j in 1..=nc {
            let i = self.ci[j - 1];
            let li = self.l(i);
            let x = ax(&li.e);
            nown[j] = if !x.is_empty() { x.to_vec() } else if !li.a.is_empty() { li.a.clone() } else { li.b.clone() };
            let jbt: &[u8] = if !x.is_empty() { b"" } else { &li.b };
            let jt0 = self.gt.get(&(j as i64)).copied().unwrap_or_else(|| li.tn());
            nl2[j] = said
                .iter()
                .rev()
                .take_while(|x| x.0 > i)
                .find(|x| x.1 >= jt0 && ((!x.2.a.is_empty() && x.2.a == nown[j]) || (!x.2.b.is_empty() && (x.2.b == nown[j] || x.2.b == jbt))))
                .map_or(0, |x| x.0);
            let (mut xs, mut xd) = (B::new(), B::new());
            for a in awk::split1(af(&li.e), b',') {
                if !awk::key(a).map_or(false, ad) {
                    if !xs.is_empty() {
                        xs.push(b',');
                    }
                    xs.push(b'#');
                    xs.extend_from_slice(a);
                    if awk::key(a).is_some_and(|x| self.dr.contains(&x)) {
                        if !xd.is_empty() {
                            xd.extend_from_slice("、".as_bytes());
                        }
                        xd.push(b'#');
                        xd.extend_from_slice(a);
                    }
                }
            }
            let w = self.wk.get(&(j as i64));
            if dn(j as i64) {
                nst[j] = b"done";
                nsi[j] = self.dn[&(j as i64)];
            } else if let Some(w) = w.filter(|w| w.met.is_none()) {
                nst[j] = b"waiting";
                nsi[j] = w.since;
                nwk[j] = w.key.clone();
                nnx[j] = if wkd(&w.key) == b"time" { Some(num(wky(&w.key))) } else { self.wdue(j as i64) };
                let y = wky(&w.key);
                if wkd(&w.key) == b"ask" && !c.live.contains_key(y) {
                    for t in i + 1..=n {
                        let lt = self.l(t);
                        if matches!(lt.k.as_slice(), b"reply" | b"fyi" | b"note")
                            && lt.tn() >= w.since
                            && !patrol(&lt.x)
                            && (sc(&lt.a, y) || sc(&lt.b, y))
                        {
                            nap[j] = t;
                            nsi[j] = lt.tn();
                        }
                    }
                }
            } else if !xs.is_empty() {
                nst[j] = b"waiting";
                nsi[j] = jt0;
                nwk[j] = cat(&[b"after:", &xs]);
                nxd[j] = xd;
            } else if nl2[j] > 0 || w.map_or(false, |w| w.met.is_some()) {
                let wm = w.and_then(|w| w.met.as_ref()).map_or(0.0, |m| m.0);
                let lt = if nl2[j] > 0 { self.l(nl2[j]).tn() } else { 0.0 };
                // #300: its wait came and its owner said nothing since: not moved, from then (the patrol's 派了還沒動)
                nst[j] = if wm > 0.0 && lt < wm { b"idle" } else { b"doing" };
                nsi[j] = lt.max(wm);
            } else {
                nst[j] = b"idle";
                nsi[j] = jt0;
            }
        }
        let x1 = a1.map(|i| self.l(i).x.clone()).unwrap_or_default();
        let a1 = a1.map(|i| self.l(i).tn());
        St { ak, nk, a1, x1, qa, fy, fw, nown, nl2, nst, nsi, nwk, nxd, nnx, nap }
    }

    /// The card as TASK_AWK prints it in MODE (one line, its new line included), or none (left out).
    pub fn render(&self, c: &Ctx, mode: Mode) -> Option<B> {
        let n = self.lines.len();
        if n == 0 {
            return None;
        }
        let now = c.now;
        let hit = c.find.is_empty() || self.lines.iter().any(|l| index(&l.x, &c.find) > 0);
        let St { ak, qa, fy, fw, nown, nl2, nst, nsi, nwk, nxd, nnx, nap, .. } = self.state(c);
        let nc = self.ci.len();
        let dn = |j: i64| self.dn.contains_key(&j);
        // where the card is stuck
        let (mut sw, mut sy) = (B::new(), false);
        if self.st != b"done" {
            for j in 1..=nc {
                if nst[j] == b"idle" || nst[j] == b"waiting" {
                    sy = nown[j].is_empty() || (starts(&nwk[j], b"ask:") && c.live.contains_key(substr(&nwk[j], 5, None)));
                    sw = format!("行動 #{}", j).into_bytes();
                    if nst[j] == b"idle" {
                        sw.extend_from_slice(" 還沒動".as_bytes());
                    } else if !nxd[j].is_empty() {
                        sw.extend_from_slice(" 在等：".as_bytes());
                        sw.extend_from_slice(&nxd[j]);
                        sw.extend_from_slice(" 已取消，要改接".as_bytes());
                    } else {
                        sw.push(b' ');
                        sw.extend_from_slice(&self.wtx(c, &nwk[j]));
                    }
                    sw.extend_from_slice("（".as_bytes());
                    sw.extend_from_slice(if !nown[j].is_empty() { &nown[j] } else { "你".as_bytes() });
                    sw.extend_from_slice("，".as_bytes());
                    if nap[j] > 0 {
                        let w = &self.wk[&(j as i64)];
                        let lt = self.l(nap[j]);
                        sw.extend_from_slice(wky(&w.key));
                        sw.push(b' ');
                        sw.extend_from_slice(hm(lt.tn(), c.tzo()).as_bytes());
                        sw.extend_from_slice(" 回了：".as_bytes());
                        sw.extend_from_slice(&cc(&lt.x, 40));
                    } else {
                        sw.extend_from_slice(du(now - nsi[j]).as_bytes());
                    }
                    sw.extend_from_slice("）".as_bytes());
                    break;
                }
            }
        }
        // left out
        let json_like = matches!(mode, Mode::Json | Mode::Line);
        let evs = if mode == Mode::Status { Vec::new() } else { crate::task_w::every::rules(self.lines.iter()) };
        if self.since.is_empty()
            || !hit
            || (c.every && evs.is_empty())
            || (mode != Mode::Show && !c.all && self.st == b"done")
            || (json_like
                && ((!c.lst.is_empty() && self.st != c.lst) || (!c.lsn.is_empty() && self.l(n).tn() < num(&c.lsn))))
        {
            return None;
        }
        if c.max != 0 {
            c.cnt.set(c.cnt.get() + 1);
            // (#693) one that is the user's is always there: the older ones past the newest 30 were missing from what waits for them
            if c.cnt.get() > c.max && fy == b"none" {
                return None;
            }
        }
        // meetings: who replied
        let nm = self.mi.len();
        let mut rp = vec![0i64; nm + 1];
        let mut mr: HashMap<(usize, usize), usize> = HashMap::new();
        for j in 1..=nm {
            let i = self.mi[j - 1];
            let mm = self.l(i);
            let ee = self.me.get(&(j as i64)).copied().unwrap_or(n + 1);
            let g = awk::split1(&mm.e, b',');
            for (xi, gx) in g.iter().enumerate() {
                let mut ok = false;
                for t in i + 1..ee {
                    let lt = self.l(t);
                    if (lt.k == b"reply" || (lt.k == b"act" && mm.x == "分工".as_bytes()))
                        && (lt.a == *gx || lt.b == *gx)
                        && !patrol(&lt.x)
                    {
                        ok = true;
                        mr.insert((j, xi + 1), t);
                    }
                }
                if ok {
                    rp[j] += 1;
                }
            }
        }
        // who took it
        let (mut ags, mut tbs, mut agt) = (B::new(), B::new(), B::new());
        let (mut sa, mut sb, mut sn): (HashSet<&[u8]>, HashSet<&[u8]>, HashSet<&[u8]>) = Default::default();
        for kk in &self.ord {
            let Some(&j) = self.on.get(kk) else { continue };
            let lj = self.l(j);
            let k2: &[u8] = if !lj.a.is_empty() { &lj.a } else { &lj.b };
            if sn.insert(k2) {
                if !agt.is_empty() {
                    agt.extend_from_slice("、".as_bytes());
                }
                agt.extend_from_slice(k2);
            }
            if !lj.a.is_empty() && sa.insert(&lj.a) {
                if sa.len() > 1 {
                    ags.extend_from_slice(b", ");
                }
                q(&mut ags, &lj.a);
            }
            if !lj.b.is_empty() && sb.insert(&lj.b) {
                if sb.len() > 1 {
                    tbs.extend_from_slice(b", ");
                }
                q(&mut tbs, &lj.b);
            }
        }
        let mut o = B::new();
        if mode == Mode::Line {
            if fy != b"none" {
                o.extend_from_slice("【".as_bytes());
                o.extend_from_slice(&fw);
                o.extend_from_slice("】".as_bytes());
            }
            o.push(b'#');
            o.extend_from_slice(&self.id);
            o.extend_from_slice(b" [");
            o.extend_from_slice(&self.st);
            o.extend_from_slice(b"] ");
            o.extend_from_slice(&self.ti);
            o.extend_from_slice("（".as_bytes());
            if !self.ch.is_empty() {
                o.push(b'#');
                o.extend_from_slice(&self.ch);
                o.extend_from_slice("，".as_bytes());
            }
            if !agt.is_empty() {
                o.extend_from_slice(&agt);
                o.extend_from_slice("，".as_bytes());
            }
            o.extend_from_slice(ago(now - self.l(n).tn()).as_bytes());
            o.extend_from_slice("）\n".as_bytes());
            return Some(o);
        }
        let hide = mode == Mode::Status && self.pv;
        let s = |o: &mut B, t: &str| o.extend_from_slice(t.as_bytes());
        s(&mut o, "{\"id\": ");
        o.extend_from_slice(&self.id);
        s(&mut o, ", \"title\": ");
        q(&mut o, if hide { "（私人）".as_bytes() } else { &self.ti });
        s(&mut o, ", \"channel\": ");
        qn(&mut o, &self.ch);
        s(&mut o, ", \"state\": ");
        q(&mut o, &self.st);
        if mode != Mode::Status {
            s(&mut o, ", \"level\": "); // (kit task list --json, show --json; kit status --json's tasks: as kit.ps1's, none)
            q(&mut o, self.level());
            // (#927) the members' Claude model and account on this card (none set: no key)
            let l: Vec<B> = self.cl.iter().filter(|(k, c)| k[0] == b':' && !c.0.none()).map(|(k, _)| cat(&[b"{\"who\": ", &crate::sh::json_s(&k[1..]), b", ", &self.claude_json(k), b"}"])).collect();
            if !l.is_empty() {
                o.extend_from_slice(&cat(&[b", \"claude\": [", &l.join(&b", "[..]), b"]"]));
            }
        }
        s(&mut o, ", \"agents\": [");
        o.extend_from_slice(&ags);
        s(&mut o, "], \"tabs\": [");
        o.extend_from_slice(&tbs);
        s(&mut o, "], \"since\": ");
        o.extend_from_slice(&self.since);
        s(&mut o, "000, \"at\": ");
        o.extend_from_slice(&self.l(n).t);
        s(&mut o, "000, \"last\": ");
        if self.last > 0 && !hide {
            self.ev(&mut o, self.last);
        } else {
            s(&mut o, "null");
        }
        s(&mut o, ", \"said\": ");
        if self.sd > 0 && !hide {
            self.ev(&mut o, self.sd);
        } else {
            s(&mut o, "null");
        }
        s(&mut o, ", \"pages\": [");
        // (#1451) status --lite: none (no list draws them, the card itself has them): 42% of what a phone read every 30 seconds
        if !hide && !(c.lite && c.max != 0) {
            o.extend_from_slice(&self.pgs);
        }
        s(&mut o, "], \"design\": ");
        match self.design().filter(|_| !hide) {
            None => s(&mut o, "null"),
            Some(d) => {
                s(&mut o, "{\"title\": ");
                q(&mut o, &d.title);
                s(&mut o, ", \"path\": ");
                qn(&mut o, &d.path);
                s(&mut o, ", \"url\": ");
                qn(&mut o, &d.url);
                s(&mut o, ", \"machine\": ");
                qn(&mut o, &d.machine);
                s(&mut o, ", \"at\": ");
                o.extend_from_slice(&d.at);
                s(&mut o, "000}");
            }
        }
        s(&mut o, ", \"private\": ");
        s(&mut o, if self.pv { "true" } else { "false" });
        s(&mut o, ", \"asks\": [");
        o.extend_from_slice(&ak);
        s(&mut o, "], \"acts\": [");
        // (#693) kit status's list: a card's acts not done, then its latest done ones up to ACTS_LISTED in all (the screens
        // read the first 50: a card of 280 showed its oldest, all done, none of what is left)
        let mut more = 0;
        if !hide {
            let mut first = true;
            let done = (1..=nc).filter(|&j| dn(j as i64)).count();
            if c.max != 0 {
                more = done.saturating_sub(ACTS_LISTED.saturating_sub(nc - done));
            }
            let mut left_out = more;
            for j in 1..=nc {
                if c.every && dn(j as i64) {
                    continue;
                }
                if left_out > 0 && dn(j as i64) {
                    left_out -= 1;
                    continue;
                }
                let li = self.l(self.ci[j - 1]);
                let a2: B = af(&li.e).iter().flat_map(|&c| if c == b',' { b", ".to_vec() } else { vec![c] }).collect();
                let ag = ax(&li.e);
                if !std::mem::take(&mut first) {
                    s(&mut o, ", ");
                }
                s(&mut o, &format!("{{\"k\": {}, \"text\": ", j));
                let lite = c.lite && dn(j as i64);
                if lite {
                    q(&mut o, &cc(&li.x, 80));
                } else {
                    q(&mut o, &li.x);
                }
                s(&mut o, ", \"agent\": ");
                qn(&mut o, if !ag.is_empty() { ag } else { &li.a });
                s(&mut o, ", \"after\": [");
                o.extend_from_slice(&a2);
                if lite {
                    s(&mut o, "], \"done\": true}");
                    continue;
                }
                s(&mut o, "], \"done\": ");
                s(&mut o, if dn(j as i64) { "true" } else { "false" });
                s(&mut o, ", \"proof\": ");
                qn(&mut o, self.dp.get(&(j as i64)).map_or(&[][..], |v| v));
                s(&mut o, ", \"at\": ");
                o.extend_from_slice(&li.t);
                s(&mut o, "000, \"wait\": ");
                match self.wk.get(&(j as i64)) {
                    None => s(&mut o, "null"),
                    Some(w) => {
                        s(&mut o, "{\"kind\": ");
                        q(&mut o, wkd(&w.key));
                        s(&mut o, ", \"key\": ");
                        q(&mut o, wky(&w.key));
                        s(&mut o, &format!(", \"since\": {}000, \"eta\": ", fmt(w.since)));
                        if w.eta.is_empty() {
                            s(&mut o, "null");
                        } else {
                            o.extend_from_slice(&w.eta);
                            s(&mut o, "000");
                        }
                        for (name, v) in [(", \"met\": ", &w.met), (", \"progress\": ", &w.prog)] {
                            s(&mut o, name);
                            match v {
                                None => s(&mut o, "null"),
                                Some((t, r, nt)) => {
                                    s(&mut o, &format!("{{\"at\": {}000, \"result\": ", fmt(*t)));
                                    q(&mut o, r);
                                    s(&mut o, ", \"note\": ");
                                    qn(&mut o, nt);
                                    s(&mut o, "}");
                                }
                            }
                        }
                        s(&mut o, "}");
                    }
                }
                let w = self.claude(format!("#{j}").as_bytes(), false);
                if !w.none() {
                    o.extend_from_slice(&cat(&[b", \"claude\": {", &self.claude_json(format!("#{j}").as_bytes()), b"}"]));
                }
                let w = self.claude_cant(j as i64);
                if !w.is_empty() {
                    s(&mut o, ", \"claude_cant\": ");
                    q(&mut o, w);
                }
                s(&mut o, ", \"now\": {\"state\": ");
                q(&mut o, nst[j]);
                s(&mut o, ", \"who\": ");
                qn(&mut o, &nown[j]);
                s(&mut o, &format!(", \"since\": {}000, \"wait\": ", fmt(nsi[j])));
                qn(&mut o, &nwk[j]);
                s(&mut o, ", \"next\": ");
                match nnx[j] {
                    Some(v) => s(&mut o, &format!("{}000", fmt(v))),
                    None => s(&mut o, "null"),
                }
                s(&mut o, ", \"last\": ");
                if nl2[j] > 0 {
                    let l = self.l(nl2[j]);
                    s(&mut o, "{\"at\": ");
                    o.extend_from_slice(&l.t);
                    s(&mut o, "000, \"who\": ");
                    q(&mut o, if !l.a.is_empty() { &l.a } else { &l.b });
                    s(&mut o, ", \"text\": ");
                    q(&mut o, &l.x);
                    s(&mut o, "}");
                } else {
                    s(&mut o, "null");
                }
                s(&mut o, "}}");
            }
        }
        s(&mut o, "]");
        if more > 0 {
            s(&mut o, &format!(", \"acts_more\": {more}"));
        }
        s(&mut o, ", \"meets\": [");
        if !hide {
            for j in 1..=nm {
                let mm = self.l(self.mi[j - 1]);
                let g = awk::split1(&mm.e, b',');
                if j > 1 {
                    s(&mut o, ", ");
                }
                s(&mut o, &format!("{{\"m\": {}, \"topic\": ", j));
                q(&mut o, &mm.x);
                s(&mut o, ", \"with\": [");
                for (t, gx) in g.iter().enumerate() {
                    if t > 0 {
                        s(&mut o, ", ");
                    }
                    q(&mut o, gx);
                }
                let me = self.me.get(&(j as i64));
                s(&mut o, "], \"open\": ");
                s(&mut o, if me.is_some() { "false" } else { "true" });
                s(&mut o, ", \"at\": ");
                o.extend_from_slice(&mm.t);
                s(&mut o, &format!("000, \"replies\": {}, \"step\": ", rp[j]));
                match self.mst.get(&(j as i64)) {
                    Some(v) => s(&mut o, &fmt(*v)),
                    None => s(&mut o, "null"),
                }
                s(&mut o, ", \"members\": [");
                for (t, gx) in g.iter().enumerate() {
                    if t > 0 {
                        s(&mut o, ", ");
                    }
                    s(&mut o, "{\"agent\": ");
                    q(&mut o, gx);
                    s(&mut o, ", \"replied\": ");
                    match mr.get(&(j, t + 1)) {
                        Some(&k) => {
                            s(&mut o, "true, \"at\": ");
                            o.extend_from_slice(&self.l(k).t);
                            s(&mut o, "000, \"text\": ");
                            q(&mut o, &self.l(k).x);
                        }
                        None => s(&mut o, "false, \"at\": null, \"text\": null"),
                    }
                    s(&mut o, "}");
                }
                s(&mut o, "], \"options\": [");
                let rec = self.mrc.get(&(j as i64)).copied();
                for (t, ot) in self.mo.get(&(j as i64)).map_or(&[][..], |v| v).iter().enumerate() {
                    if t > 0 {
                        s(&mut o, ", ");
                    }
                    s(&mut o, &format!("{{\"n\": {}, \"text\": ", t + 1));
                    q(&mut o, ot);
                    s(&mut o, ", \"recommended\": ");
                    s(&mut o, if rec == Some((t + 1) as f64) { "true" } else { "false" });
                    s(&mut o, "}");
                }
                s(&mut o, "], \"conclusion\": ");
                match me {
                    Some(&k) => q(&mut o, &self.l(k).x),
                    None => s(&mut o, "null"),
                }
                s(&mut o, "}");
            }
        }
        s(&mut o, "], \"asking\": ");
        if qa > 0 {
            s(&mut o, "{\"at\": ");
            o.extend_from_slice(&self.l(qa).t);
            s(&mut o, "000, \"to\": ");
            q(&mut o, &self.l(qa).e);
            s(&mut o, "}");
        } else {
            s(&mut o, "null");
        }
        let [hs, hts, hhs] = &self.hs;
        let [hr, htr, hhr] = &self.hr;
        s(&mut o, ", \"shas\": {\"sent\": ");
        qn(&mut o, bare(hs));
        s(&mut o, ", \"sent_tree\": ");
        qn(&mut o, hts);
        s(&mut o, ", \"sent_kind\": ");
        if hs.is_empty() { s(&mut o, "null") } else { q(&mut o, kd(hs)) }
        s(&mut o, ", \"sent_how\": ");
        if hs.is_empty() { s(&mut o, "null") } else { q(&mut o, hw(hhs)) }
        s(&mut o, ", \"reviewed\": ");
        qn(&mut o, bare(hr));
        s(&mut o, ", \"reviewed_tree\": ");
        qn(&mut o, htr);
        s(&mut o, ", \"reviewed_kind\": ");
        if hr.is_empty() { s(&mut o, "null") } else { q(&mut o, kd(hr)) }
        s(&mut o, ", \"reviewed_how\": ");
        if hr.is_empty() { s(&mut o, "null") } else { q(&mut o, hw(hhr)) }
        let lse = |m: &Live| if !m.f.is_empty() { eqk(&m.f, &m.ft, hr, htr) } else { eqk(&m.s, &m.t, hr, htr) };
        s(&mut o, ", \"live\": [");
        for (j, m) in self.lo.iter().enumerate() {
            let v = &self.lv[m];
            if j > 0 {
                s(&mut o, ", ");
            }
            s(&mut o, "{\"machine\": ");
            qn(&mut o, m);
            s(&mut o, ", \"kind\": ");
            q(&mut o, kd(&v.s));
            s(&mut o, ", \"sha\": ");
            q(&mut o, bare(&v.s));
            s(&mut o, ", \"tree\": ");
            qn(&mut o, &v.t);
            s(&mut o, ", \"from\": ");
            qn(&mut o, &v.f);
            s(&mut o, ", \"how\": ");
            q(&mut o, hw(&v.h));
            s(&mut o, ", \"same\": ");
            s(&mut o, lse(v));
            s(&mut o, "}");
        }
        let lsame = {
            let mut r = 0;
            let mut ok = true;
            for m in &self.lo {
                let v = &self.lv[m];
                if v.h == b"read" {
                    if lse(v) != "true" {
                        ok = false;
                        break;
                    }
                    r += 1;
                }
            }
            ok && r > 0
        };
        let okk = eqk(hs, hts, hr, htr) == "true";
        s(&mut o, "], \"ok\": ");
        s(&mut o, if okk { "true" } else { "false" });
        s(&mut o, ", \"same\": ");
        s(&mut o, if okk && lsame { "true" } else { "false" });
        s(&mut o, "}, \"stuck\": ");
        if hide { s(&mut o, "null") } else { qn(&mut o, &sw) }
        s(&mut o, ", \"stuck_you\": ");
        s(&mut o, if !hide && !sw.is_empty() && sy { "true" } else { "false" });
        s(&mut o, ", \"for_you\": ");
        q(&mut o, fy);
        s(&mut o, ", \"for_you_why\": ");
        q(&mut o, &fw);
        if mode == Mode::Show {
            // (#731, jay 12/20 03:2x: who is on it, what each does) one per tab or agent on the card: who took it, then who
            // wrote on it, then the actions' and meetings' people; an action named by its agent (herdr-design) is that agent's
            // tab when one wrote here. This machine's "<it>/tN" said as "tN"
            struct Mb {
                tab: B,
                agent: B,
                took: bool,
                open: Vec<usize>,
                done: Vec<usize>,
                meets: Vec<usize>,
            }
            let mut ms: Vec<Mb> = Vec::new();
            let pre = cat(&[&c.mach, b"/"]);
            let norm = |t: &[u8]| -> B { if c.mach.is_empty() { t.to_vec() } else { t.strip_prefix(&pre[..]).unwrap_or(t).to_vec() } };
            let addr = |t: &[u8]| t.contains(&b'/') || (t.first() == Some(&b't') && t.get(1).is_some_and(u8::is_ascii_digit) && t[1..].iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()));
            fn put(ms: &mut Vec<Mb>, tab: B, agent: &[u8]) -> usize {
                if let Some(i) = ms.iter().position(|m| !tab.is_empty() && m.tab == tab) {
                    if ms[i].agent.is_empty() {
                        ms[i].agent = agent.to_vec();
                    }
                    return i;
                }
                ms.push(Mb { tab, agent: agent.to_vec(), took: false, open: Vec::new(), done: Vec::new(), meets: Vec::new() });
                ms.len() - 1
            }
            let named = |ms: &mut Vec<Mb>, x: &[u8]| -> usize {
                let x = norm(x);
                if let Some(i) = ms.iter().position(|m| m.tab == x).or_else(|| ms.iter().position(|m| !addr(&x) && m.agent == x && (m.tab.is_empty() || !unbound_management(&x, b"")))) {
                    return i;
                }
                if addr(&x) { put(ms, x, b"") } else { put(ms, B::new(), &x) }
            };
            for kk in &self.ord {
                let Some(&j) = self.on.get(kk) else { continue };
                let lj = self.l(j);
                let i = if lj.b.is_empty() { named(&mut ms, &lj.a) } else { put(&mut ms, norm(&lj.b), &lj.a) };
                ms[i].took = true;
            }
            for i in 1..=n {
                let l = self.l(i);
                if !l.b.is_empty() {
                    put(&mut ms, norm(&l.b), &l.a);
                }
            }
            for j in 1..=nc {
                let li = self.l(self.ci[j - 1]);
                let ag = ax(&li.e);
                let i = named(&mut ms, if !ag.is_empty() { ag } else if li.a == b"server-root" && !li.b.is_empty() { &li.b } else { &li.a });
                if dn(j as i64) { ms[i].done.push(j) } else { ms[i].open.push(j) }
            }
            for j in 1..=nm {
                for gx in awk::split1(&self.l(self.mi[j - 1]).e, b',') {
                    if !gx.is_empty() {
                        let i = named(&mut ms, gx);
                        if !ms[i].meets.contains(&j) {
                            ms[i].meets.push(j);
                        }
                    }
                }
            }
            // (jay 12/20 03:00: 「用 agents panel agent 的名字」) one known by its tab only: this machine's tab.tsv says its agent
            for m in ms.iter_mut().filter(|m| m.agent.is_empty()) {
                if let Some(a) = c.tab_agent.get(&m.tab) {
                    m.agent = a.clone();
                }
            }
            // (#897) one that let the card go and has nothing open on it
            let off: Vec<B> = self.lines.iter().filter(|l| l.k == b"off" && self.let_go(&l.b)).map(|l| norm(&l.b)).collect();
            ms.retain(|m| !m.open.is_empty() || !off.contains(&m.tab));
            let nums = |o: &mut B, v: &[usize]| o.extend_from_slice(v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ").as_bytes());
            s(&mut o, ", \"members\": [");
            for (i, m) in ms.iter().enumerate() {
                if i > 0 {
                    s(&mut o, ", ");
                }
                s(&mut o, "{\"tab\": ");
                qn(&mut o, &m.tab);
                s(&mut o, ", \"agent\": ");
                qn(&mut o, &m.agent);
                // (jay 12/20 03:3x: 「哪個 channel／子 channel／…／agents panel 的名字，比較容易懂」) its own channel, the
                // parent that channel sits under, the name the Agents panel shows; label: what a screen prints,
                // "#nook › #classroom › 數學老師" (no agent: the tab)
                let (ch, pa, ti) = c.agent_def.get(&m.agent).cloned().unwrap_or_default();
                s(&mut o, ", \"channel\": ");
                qn(&mut o, &ch);
                s(&mut o, ", \"parent\": ");
                qn(&mut o, &pa);
                s(&mut o, ", \"title\": ");
                qn(&mut o, &ti);
                let mut lb = B::new();
                for x in [&pa, &ch].into_iter().filter(|x| !x.is_empty()) {
                    lb.extend_from_slice(&cat(&[b"#", x, " › ".as_bytes()]));
                }
                // (#731) not a cell: jay's App and home's CI by the names jay knows them by
                let who = |w: &[u8]| m.tab == w || m.tab.ends_with(&cat(&[b"/", w]));
                lb.extend_from_slice(if !ti.is_empty() {
                    &ti
                } else if !m.agent.is_empty() {
                    &m.agent
                } else if who(b"jay") {
                    "站長".as_bytes()
                } else if who(b"app-ci") {
                    b"CI"
                } else {
                    &m.tab
                });
                s(&mut o, ", \"label\": ");
                q(&mut o, &lb);
                s(&mut o, if m.took { ", \"took\": true, \"open\": [" } else { ", \"took\": false, \"open\": [" });
                nums(&mut o, &m.open);
                s(&mut o, "], \"done\": [");
                nums(&mut o, &m.done);
                s(&mut o, "], \"meets\": [");
                nums(&mut o, &m.meets);
                s(&mut o, "]}");
            }
            s(&mut o, "]");
            // (#731) how it was checked, put together here and not by each screen: the card closed (its done line: who, its
            // proof), else its latest 驗收 question answered (jay, or its default in time: auto; the question's --how), still
            // asked, or none
            s(&mut o, ", \"verified\": ");
            let vq = self.asks.iter().rev().map(|&j| (j, self.l(j))).find(|(_, a)| starts(&a.x, "驗收".as_bytes()));
            let va = vq.and_then(|(qi, q)| self.dc.iter().rev().find(|d| !d.undone && d.i > qi && self.l(d.i).k == b"answer" && self.l(d.i).e == q.e));
            let vrow = |o: &mut B, st: &str, by: &[u8], how: &[u8], res: &[u8], at: &[u8]| {
                s(o, "{\"state\": ");
                q(o, st.as_bytes());
                s(o, ", \"by\": ");
                qn(o, by);
                s(o, ", \"how\": ");
                qn(o, how);
                s(o, ", \"result\": ");
                qn(o, res);
                s(o, ", \"at\": ");
                o.extend_from_slice(at);
                s(o, "000}");
            };
            if let Some(dl) = (self.st == b"done").then(|| (1..=n).rev().map(|i| self.l(i)).find(|l| l.k == b"done")).flatten() {
                vrow(&mut o, "done", if !dl.a.is_empty() { &dl.a } else { &dl.b }, &dl.pf, &dl.x, &dl.t);
            } else if let (Some((_, vq)), Some(d)) = (vq, va) {
                let al = self.l(d.i);
                vrow(&mut o, "answered", if d.auto { b"auto" } else { b"jay" }, &vq.pf, &al.x, &al.t);
            } else if let Some((_, vq)) = vq.filter(|(_, a)| c.live.contains_key(&a.e)) {
                vrow(&mut o, "asking", b"", &vq.pf, b"", &vq.t);
            } else {
                s(&mut o, "{\"state\": \"none\", \"by\": null, \"how\": null, \"result\": null, \"at\": null}");
            }
            s(&mut o, ", \"goal\": ");
            qn(&mut o, &self.go);
            s(&mut o, ", \"goal_card\": ");
            if self.gc.is_empty() {
                s(&mut o, "null");
            } else {
                s(&mut o, "{\"owner\": ");
                q(&mut o, &gv(&self.gc, 1));
                s(&mut o, &format!(", \"due\": {}000, \"when\": ", fmt(num(&gv(&self.gc, 2)))));
                q(&mut o, &gv(&self.gc, 4));
                s(&mut o, "}");
            }
            s(&mut o, ", \"proof\": ");
            qn(&mut o, &self.lp);
            s(&mut o, ", \"verify\": ");
            qn(&mut o, &self.ve);
            s(&mut o, ", \"why\": ");
            qn(&mut o, &self.wy);
            s(&mut o, ", \"bounds\": ");
            qn(&mut o, &self.bd);
            s(&mut o, ", \"thread\": [");
            let mut x = 0;
            for i in 1..=n {
                let l = self.l(i);
                if l.k != b"prog" && !(l.k == b"notice" && self.later(i)) {
                    if x > 0 {
                        s(&mut o, ", ");
                    }
                    x += 1;
                    self.ev(&mut o, i);
                }
            }
            s(&mut o, "], \"shots\": [");
            o.extend_from_slice(&self.shj);
            s(&mut o, "], \"decisions\": [");
            // (#300) every decision, the replaced and taken back too (replaced_by, withdrawn)
            for (j, d) in self.dc.iter().enumerate() {
                let l = self.l(d.i);
                if j > 0 {
                    s(&mut o, ", ");
                }
                s(&mut o, &format!("{{\"k\": {}, \"text\": ", j + 1));
                q(&mut o, &l.x);
                s(&mut o, ", \"kind\": ");
                q(&mut o, &l.k);
                s(&mut o, ", \"agent\": ");
                qn(&mut o, &l.a);
                s(&mut o, ", \"tab\": ");
                qn(&mut o, &l.b);
                s(&mut o, ", \"at\": ");
                o.extend_from_slice(&l.t);
                s(&mut o, "000, \"ask\": ");
                qn(&mut o, if l.k == b"answer" { &l.e } else { b"" });
                s(&mut o, ", \"question\": ");
                qn(&mut o, &d.q);
                s(&mut o, ", \"auto\": ");
                s(&mut o, if d.auto { "true" } else { "false" });
                s(&mut o, ", \"replaces\": ");
                s(&mut o, &if d.rep > 0 { d.rep.to_string() } else { "null".into() });
                s(&mut o, ", \"replaced_by\": ");
                s(&mut o, &if d.by > 0 { d.by.to_string() } else { "null".into() });
                s(&mut o, ", \"withdrawn\": ");
                s(&mut o, if d.undone { "true" } else { "false" });
                s(&mut o, ", \"live\": ");
                s(&mut o, if d.live() { "true" } else { "false" });
                s(&mut o, "}");
            }
            s(&mut o, "], \"health\": ");
            // (#300) the last progress update: its health, color, words, line, who, when
            match (self.up > 0).then(|| self.l(self.up)) {
                Some(l) => {
                    let (h, c, w) = health(awk::words(&l.pf).get(1).copied().unwrap_or(b"")).unwrap_or(("", "", ""));
                    s(&mut o, &format!("{{\"state\": \"{h}\", \"color\": \"{c}\", \"label\": \"{w}\", \"text\": "));
                    q(&mut o, &l.x);
                    s(&mut o, ", \"agent\": ");
                    qn(&mut o, &l.a);
                    s(&mut o, ", \"tab\": ");
                    qn(&mut o, &l.b);
                    s(&mut o, ", \"at\": ");
                    o.extend_from_slice(&l.t);
                    s(&mut o, "000}");
                }
                None => s(&mut o, "null"),
            }
        }
        // (#629) the recurring rules (show, and list's since #656: its --every page); a card without any prints as before
        if mode != Mode::Status && !evs.is_empty() {
            s(&mut o, ", \"every\": [");
            o.extend_from_slice(&evs.iter().map(crate::task_w::every::json).collect::<Vec<B>>().join(&b", "[..]));
            s(&mut o, "]");
        }
        s(&mut o, "}\n");
        Some(o)
    }

    fn ev(&self, o: &mut B, i: usize) {
        let l = self.l(i);
        o.extend_from_slice(b"{\"at\": ");
        o.extend_from_slice(&l.t);
        o.extend_from_slice(b"000, \"kind\": ");
        q(o, &l.k);
        o.extend_from_slice(b", \"agent\": ");
        qn(o, &l.a);
        o.extend_from_slice(b", \"tab\": ");
        qn(o, &l.b);
        o.extend_from_slice(b", \"text\": ");
        q(o, &l.x);
        o.extend_from_slice(b", \"extra\": ");
        qn(o, &l.e);
        if self.uq.contains(&i) {
            o.extend_from_slice(if i < self.la { b", \"answered\": true" } else { b", \"answered\": false" });
        }
        // (#300) a decision's number, an update's health: only on the lines so marked
        if let Some(k) = self.dc.iter().position(|d| d.i == i) {
            o.extend_from_slice(format!(", \"decision\": {}", k + 1).as_bytes());
        }
        if markable(&l.k) && awk::words(&l.pf).first() == Some(&&b"update"[..]) {
            if let Some((h, _, _)) = health(awk::words(&l.pf).get(1).copied().unwrap_or(b"")) {
                o.extend_from_slice(format!(", \"health\": \"{h}\"").as_bytes());
            }
        }
        o.push(b'}');
    }

    /// later(): a CI run queued or running whose result came after it.
    fn later(&self, i: usize) -> bool {
        let x = &self.l(i).x;
        let k = ekey(x);
        if k.is_empty() {
            return false;
        }
        let p = "事件：".as_bytes();
        let mut w: &[u8] = x;
        let r = &x[p.len()..];
        if let Some(a) = r.iter().position(|&c| c == b' ') {
            if let Some(b) = r[a + 1..].iter().position(|&c| c == b' ') {
                w = &r[a + 1 + b + 1..];
            }
        }
        if !(starts(w, b"queued") || starts(w, b"running")) {
            return false;
        }
        (i + 1..=self.lines.len()).any(|j| self.l(j).k == b"notice" && ekey(&self.l(j).x) == k)
    }

    /// A wait (KIND:KEY, or after:#1,#2) in words for people: never its key (#253: 「等 act 945#20」 was read by jay)
    fn wtx(&self, c: &Ctx, x: &[u8]) -> B {
        let u = |t: &str| t.as_bytes().to_vec();
        let (kd, ky) = (wkd(x), wky(x));
        match kd {
            b"after" => {
                let y: B = ky.iter().filter(|&&ch| ch != b'#').flat_map(|&ch| if ch == b',' { u("、") } else { vec![ch] }).collect();
                cat(&[&u("等行動 "), &y, &u(" 做完")])
            }
            b"ask" if c.live.contains_key(ky) => u("等你回答"),
            // a tab, or an agent this card knows; else it is a question's id
            b"ask" if is_tab(ky) || self.lines.iter().any(|l| l.a == ky || ax(&l.e) == ky) => cat(&[&u("等 "), ky, &u(" 回話")]),
            b"ask" => u("等回答"),
            b"ci" => u("等 CI 跑完"),
            b"scratch" => u("等試跑跑完"),
            b"review" => u("等審查"),
            b"deploy" => u("等上線"),
            b"pr" => cat(&[&u("等 PR #"), ky.rsplit(|&b| b == b'/' || b == b'#').next().unwrap_or(ky), &u(" 合併")]),
            b"time" => cat(&[&u("等到 "), mdhm(num(ky), c.tzo()).as_bytes()]),
            b"act" => cat(&[&u("等 "), &self.wsh(c, &Here::default(), x)]),
            b"on" if starts(ky, b"subagent-") => u("等背景助手做完"),
            b"" => u("等前一項做完"),
            _ => u("等事件"),
        }
    }
}

fn gv(gc: &[u8], n: usize) -> B {
    let mut s: &[u8] = gc;
    for _ in 1..n {
        let p = index(s, b"|");
        if p == 0 {
            return B::new();
        }
        s = &s[p..];
    }
    if n < 4 {
        let p = index(s, b"|");
        if p > 0 {
            s = &s[..p - 1];
        }
    }
    s.to_vec()
}

pub fn ago(d: f64) -> String {
    if d < 60.0 {
        "剛剛".into()
    } else if d < 3600.0 {
        format!("{} 分鐘前", fmt(awk::int(d / 60.0)))
    } else if d < 86400.0 {
        format!("{} 小時前", fmt(awk::int(d / 3600.0)))
    } else {
        format!("{} 天前", fmt(awk::int(d / 86400.0)))
    }
}

fn du(d: f64) -> String {
    if d < 60.0 {
        "不到 1 分鐘".into()
    } else if d < 3600.0 {
        format!("{} 分鐘", fmt(awk::int(d / 60.0)))
    } else if d < 86400.0 {
        format!("{} 小時", fmt(awk::int(d / 3600.0)))
    } else {
        format!("{} 天", fmt(awk::int(d / 86400.0)))
    }
}

/// HH:MM here (TASK_AWK's hm).
fn hm(t: f64, tzo: f64) -> String {
    let s = (t + tzo) % 86400.0;
    format!("{:02}:{:02}", awk::int(s / 3600.0) as i64, awk::int((s % 3600.0) / 60.0) as i64)
}

/// M/D HH:MM here (TASK_AWK's mdhm: days to a date, civil_from_days).
fn mdhm(t: f64, tzo: f64) -> String {
    let i = awk::int;
    let z = i((t + tzo) / 86400.0) + 719468.0;
    let e = z - i(z / 146097.0) * 146097.0;
    let y = i((e - i(e / 1460.0) + i(e / 36524.0) - i(e / 146096.0)) / 365.0);
    let d = e - (365.0 * y + i(y / 4.0) - i(y / 100.0));
    let m = i((5.0 * d + 2.0) / 153.0);
    format!("{}/{} {}", fmt(if m < 10.0 { m + 3.0 } else { m - 9.0 }), fmt(d - i((153.0 * m + 2.0) / 5.0) + 1.0), hm(t, tzo))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn tabs() {
        assert!(is_tab(b"t2"));
        assert!(is_tab(b"home/t1d"));
        assert!(!is_tab(b"t"));
        assert!(!is_tab(b"tx2"));
        assert!(!is_tab(b"home/jay"));
        assert!(sc(b"home/t2", b"t2"));
        assert!(!sc(b"hometo2", b"t2"));
    }
    #[test]
    fn ask_open_lists_a_cells_answer_not_come() {
        let c = "100\tnew\tdev\tt2\t卡\tweb\n110\tact\tdev\tt2\t問 t9\t|t2\n120\twait\tdev\tt2\task:home/t9\t1|0\n130\tact\tdev\tt2\t問站長\t|t2\n140\twait\tdev\tt2\tci:abc\t2|0\n";
        assert_eq!(Card::from_bytes(b"1", c.as_bytes()).ask_open(), vec![(1, b"home/t9".to_vec(), 120.0, (b"t2".to_vec(), B::new()))]);
        let c = format!("{c}150\tmet\t\thome/t9\t好\t1|ok\n");
        assert_eq!(Card::from_bytes(b"1", c.as_bytes()).ask_open(), vec![]);
    }
    #[test]
    fn design() {
        let d = std::env::temp_dir().join(format!("kit-design-{}", std::process::id()));
        crate::nf::create_dir_all(&d).unwrap();
        let f = d.join("a.html");
        crate::nf::write(&f, "<HTML><Title id=x>\n 架構\n  v2 </title>").unwrap();
        assert_eq!(html_title(&f).as_deref(), Some("架構 v2".as_bytes()));
        crate::nf::write(&f, "<p>no title</p>").unwrap();
        assert_eq!(html_title(&f), None);
        crate::nf::write(&f, "<title>稿</title>").unwrap();
        let kept = f.to_string_lossy();
        let c = Card::from_bytes(b"1", format!("1\tnew\tdev\tt2\t卡\tweb\n2\tpage\tdev\tt2\t/x/old.html\t\t{kept}\n3\tpage\tdev\tt2\t/y/b.html\tfar1\n").as_bytes());
        let g = c.design().unwrap();
        assert_eq!((g.title, g.path, g.machine, g.at), (b"b".to_vec(), b"/y/b.html".to_vec(), b"far1".to_vec(), b"3".to_vec()));
        let c = Card::from_bytes(b"1", format!("1\tnew\tdev\tt2\t卡\tweb\n2\tpage\tdev\tt2\t/x/old.html\t\t{kept}\n").as_bytes());
        let g = c.design().unwrap();
        assert_eq!((g.title, g.path, g.machine), ("稿".as_bytes().to_vec(), kept.as_bytes().to_vec(), B::new()));
        assert!(Card::from_bytes(b"1", b"1\tnew\tdev\tt2\tc\tweb\n").design().is_none());
        let _ = crate::nf::remove_dir_all(&d);
        // no page: asked when more than 3 cells are given its actions (its taker alone doesn't count) or 8 actions; its first taker
        let mut l = "1\tnew\tdev\tt2\t卡\tweb\n1\ttake\tdev\tt2\t\t\n".to_string();
        for a in ["a", "b", "c"] {
            l += &format!("2\tact\tdev\tt2\t做\t|{a}\n");
        }
        assert_eq!(Card::from_bytes(b"1", l.as_bytes()).no_design(), None);
        l += "2\tact\tdev\tt2\t做\t|d\n";
        assert_eq!(Card::from_bytes(b"1", l.as_bytes()).no_design(), Some((b"dev".to_vec(), b"t2".to_vec())));
        assert_eq!(Card::from_bytes(b"1", format!("{l}3\tpage\tdev\tt2\thttps://x/d\t\n").as_bytes()).no_design(), None);
        let mut m = "1\tnew\tdev\tt2\t卡\tweb\n1\ttake\tdev\tt2\t\t\n".to_string();
        for _ in 0..8 {
            m += "2\tact\tdev\tt2\t做\t|\n";
        }
        assert!(Card::from_bytes(b"1", m.as_bytes()).no_design().is_some());
        assert_eq!(Card::from_bytes(b"1", format!("{m}3\tdone\tdev\tt2\t好\t\n").as_bytes()).no_design(), None);
    }

    // (#1278) what the assistant's side takes of a card at most: over it, the whole question would be refused
    #[test]
    fn seen_fits() {
        let w = |n: usize| "字".repeat(n);
        let mut m = format!("1\tnew\tdev\tt2\t{}\tweb\n", w(400));
        for k in ["goal", "bounds", "verify"] {
            m += &format!("1\tset\tdev\tt2\t{}\t{k}\n", w(900));
        }
        for i in 0..7 {
            m += &format!("2\treply\tdev\tt2\t第{i}句{}\t\n", w(900));
        }
        let o = String::from_utf8(Card::from_bytes(b"1", m.as_bytes()).seen(|_, _| "甲".into())).unwrap();
        assert!(o.chars().filter(|&c| c == '字').count() < 2700 && o.contains("第6句") && !o.contains("第1句"), "{o}");
    }
}

/// the levels (#300, #355), first to last: the order kit task list, stopcheck, the Stop hook and the patrol take cards in
pub const LEVELS: [&str; 4] = ["緊急", "優先", "一般", "不急"];
/// a level's place in LEVELS (none or another word: 一般's)
pub fn level_rank(l: &[u8]) -> usize {
    LEVELS.iter().position(|x| x.as_bytes() == l).unwrap_or(2)
}
/// a card file's level, read from its lines (the last kit task set N level): its place in LEVELS
pub fn level_of(data: &[u8]) -> usize {
    let mut r = 2;
    for l in data.split(|&c| c == b'\n') {
        // only a line with "level" in it can be one: a card is up to MBs, parse only those (task_files sorts every card by it)
        if !l.windows(5).any(|w| w == b"level") {
            continue;
        }
        if let Some(x) = Line::parse(l).filter(|x| x.k == b"set" && x.e == b"level") {
            r = level_rank(&x.x);
        }
    }
    r
}
