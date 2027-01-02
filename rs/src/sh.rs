//! What unix/kit's writes lean on, done the way its bash does: office.conf, the tabs' tab.tsv, hc, date, JSON strings.
//! Other programs (hc, date, git, hostname) are run as bash runs them, so what they see and do is the same.

use std::cell::{Cell, OnceCell, RefCell};
use std::io::Write;
use crate::os::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub type B = Vec<u8>;

/// (#377) the act lines of a card with the words its retext lines (text NEW, extra K) gave them since
fn retexted(d: B) -> B {
    if index_of(&d, b"\tretext\t").is_none() {
        return d;
    }
    let mut ls: Vec<Vec<B>> = d.split(|&c| c == b'\n').map(|l| l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect()).collect();
    let acts: Vec<usize> = (0..ls.len()).filter(|&i| ls[i].len() >= 6 && ls[i][1] == b"act").collect();
    for i in 0..ls.len() {
        if ls[i].len() >= 6 && ls[i][1] == b"retext" {
            if let Some(&a) = s(&ls[i][5]).parse::<usize>().ok().and_then(|k| acts.get(k.checked_sub(1)?)) {
                ls[a][4] = ls[i][4].clone();
            }
        }
    }
    ls.iter().map(|f| f.join(&b'\t')).collect::<Vec<B>>().join(&b'\n')
}
pub fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}
pub fn p(b: &[u8]) -> PathBuf {
    PathBuf::from(std::ffi::OsStr::from_bytes(b))
}
pub fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
/// a character that is not seen or turns the line around: none in words kit gives a cell (kit office all, a role's wake:)
pub(crate) fn unseen(c: char) -> bool {
    c.is_control() || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0e}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}' | '\u{e0100}'..='\u{e01ef}')
}
/// words a cell typed that go into a card's line: a tab or new line there a space (a tab cuts the card's fields), what is not seen a ?
pub(crate) fn one_line(t: &[u8]) -> B {
    let t: B = t.iter().map(|&c| if matches!(c, b'\t' | b'\r' | b'\n') { b' ' } else { c }).collect();
    match std::str::from_utf8(&t) {
        Ok(s) => s.chars().map(|c| if unseen(c) { '?' } else { c }).collect::<String>().into_bytes(),
        Err(_) => t,
    }
}
pub fn cat(parts: &[&[u8]]) -> B {
    parts.concat()
}
pub fn digits(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(u8::is_ascii_digit)
}
/// $((10#N)) of digits (9 at most, checked by the caller).
pub fn n10(s: &[u8]) -> i64 {
    s.iter().fold(0i64, |a, &c| a.saturating_mul(10).saturating_add((c - b'0') as i64))
}

/// (Clone: a subshell's, what was asked before it kept, what it asks not told back)
#[derive(Clone)]
pub struct Sh {
    pub conf: PathBuf,
    office: OnceCell<B>,
    mach: OnceCell<B>,
    hc: OnceCell<Option<PathBuf>>,
    has: RefCell<String>,
    tell_old: Cell<bool>,
    moves: OnceCell<Vec<(B, B)>>,
    host: OnceCell<B>,
    listed: OnceCell<Option<Vec<Role>>>,
}

/// (#385) a line of the approvers' list: 「<machine>/<tab> <role> <what>,<what>」
#[derive(Clone)]
struct Role {
    role: B,
    /// its address, a tab here as only its name (addr_here)
    tab: B,
    /// as the list writes it
    at: B,
    /// what it may approve (a channel's name, as it is now: chan_moves; or setup)
    may: Vec<B>,
}

/// C as the channel's name now (channel.C.to=); setup is not a channel: never moved, and nothing moved to it (t1h on f53a890)
pub fn chan_now(mv: &std::collections::BTreeMap<B, B>, c: &[u8]) -> B {
    match mv.get(c) {
        Some(t) if c != b"setup" && t.as_slice() != b"setup" => t.clone(),
        _ => c.to_vec(),
    }
}
/// the channels office.conf says went into another (channel.OLD.to=NEW, kit channel set OLD --to NEW; #385): OLD -> NEW
pub fn chan_moves(conf: &Path) -> std::collections::BTreeMap<B, B> {
    let d = crate::nf::read(conf.join("office.conf")).unwrap_or_default();
    let mut m = std::collections::BTreeMap::new();
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(r) = l.strip_prefix(b"channel.") else { continue };
        let Some(e) = r.iter().position(|&c| c == b'.') else { continue };
        if let Some(to) = r[e..].strip_prefix(b".to=") {
            if valid_name(&r[..e]) && valid_name(to) {
                m.entry(r[..e].to_vec()).or_insert(to.to_vec());
            }
        }
    }
    m
}

/// "HH:MM TEXT": what kit types in a cell says when it was sent; hooks.rs typed() takes a message that starts so as kit's, not his
pub fn stamped(text: &[u8]) -> B {
    cat(&[date(&["+%H:%M"]).unwrap_or_default().as_bytes(), b" ", text])
}

impl Sh {
    pub fn new(conf: PathBuf) -> Sh {
        Sh {
            conf,
            office: OnceCell::new(),
            mach: OnceCell::new(),
            hc: OnceCell::new(),
            has: RefCell::new(std::env::var("HC_HAS").unwrap_or_default()),
            tell_old: Cell::new(std::env::var("TELL_HC").is_ok_and(|v| v == "old")),
            moves: OnceCell::new(),
            host: OnceCell::new(),
            listed: OnceCell::new(),
        }
    }

    /// what hc_has and tell_send learned this run: (HC_HAS, TELL_HC), as bash keeps them
    pub fn hc_learned(&self) -> (String, &'static str) {
        (self.has.borrow().clone(), if self.tell_old.get() { "old" } else { "" })
    }

    /// what hc_has and tell_send knew before (a part bash runs in a subshell: what it learned is not kept)
    pub fn hc_restore(&self, h: (String, &'static str)) {
        *self.has.borrow_mut() = h.0;
        self.tell_old.set(h.1 == "old");
    }

    /// date +%s: KIT_RS_NOW (the tests' clock, their fake date gives bash the same), else the clock.
    pub fn now(&self) -> i64 {
        std::env::var("KIT_RS_NOW").ok().and_then(|v| v.parse::<f64>().ok()).map(|v| v as i64).unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
        })
    }

    /// (#1262) office.conf brief=must: a card says its goal, bounds and verify, or is not opened by a cell, nor closed
    pub fn brief_must(&self) -> bool {
        self.office_get("brief") == b"must"
    }
    /// office_get KEY : office.conf's KEY= value (the first; a CR at its end taken off).
    pub fn office_get(&self, k: &str) -> B {
        let d = self.office.get_or_init(|| crate::nf::read(self.conf.join("office.conf")).unwrap_or_default());
        let k = format!("{k}=");
        for l in d.split(|&c| c == b'\n') {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            if l.starts_with(k.as_bytes()) {
                return l[k.len()..].to_vec();
            }
        }
        B::new()
    }

    /// this_machine : office.conf's machine=, else the host name.
    pub fn this_machine(&self) -> B {
        self.mach
            .get_or_init(|| {
                let m = self.office_get("machine");
                if !m.is_empty() {
                    return m;
                }
                crate::pending::host()
            })
            .clone()
    }

    /// addr_here A[,B...] : each <this machine>/<tab> as <tab>; its host name is this machine too (#385: hc elsewhere calls it so,
    /// office.conf's machine= another: one tab had two addresses). (#961) Another machine by its core's name: as the cards call it
    /// (office.conf peer.<core's name>=<cards' name>), else what was sent to it waits for a cell nobody is.
    pub fn addr_here(&self, a: &[u8]) -> B {
        let m = self.this_machine();
        let here = |n: &[u8]| !n.is_empty() && (n == m.as_slice() || n.eq_ignore_ascii_case(self.host.get_or_init(crate::pending::host)));
        let v: Vec<B> = a
            .split(|&c| c == b',')
            .map(|x| match x.iter().position(|&c| c == b'/') {
                Some(i) if i + 1 < x.len() && here(&x[..i]) => x[i + 1..].to_vec(),
                Some(i) if i + 1 < x.len() => match self.office_get(&format!("peer.{}", String::from_utf8_lossy(&x[..i]))) {
                    n if n.is_empty() => x.to_vec(),
                    n => cat(&[&n, &x[i..]]),
                },
                _ => x.to_vec(),
            })
            .collect();
        v.join(&b","[..])
    }

    /// (#385) the tab of AGENT when the list of who may approve (office.conf approvers=, as task_w.rs not_approver last read it)
    /// names that role: what the list says, whatever tab calls itself so (kit tab bind takes any name)
    fn listed(&self, a: &[u8]) -> Option<B> {
        self.listed_in(a, b"")
    }
    /// (#275) the one tab the approvers' list names for ROLE (reviewer, security), never a tab that bound the name itself (a tab
    /// can bind any name: the patrol must not hand reviews to it); none listed, two, or no list: None
    pub fn role_tab(&self, role: &[u8]) -> Option<B> {
        self.listed_in(role, b"")
    }
    /// the same for an action on a card of channel CH: a role on the list for more than one tab goes to the one that may
    /// approve CH (only one of them may); one tab for it: that tab, whatever it may approve (as before)
    pub(crate) fn listed_in(&self, a: &[u8], ch: &[u8]) -> Option<B> {
        let m = self.role_tabs(a);
        match m.len() {
            1 => Some(m[0].tab.clone()),
            0 => None,
            _ => {
                let h = self.may_in(&m, ch);
                (h.len() == 1).then(|| h[0].tab.clone())
            }
        }
    }
    /// (#492 part 0) the tabs the approvers' list names for WHAT (a card's channel as it is now, or setup), any role but
    /// server-root (its column is which installs it takes); no list, or none named: none
    pub(crate) fn approvers_of(&self, what: &[u8]) -> Vec<B> {
        if what.is_empty() {
            return Vec::new();
        }
        let c = self.chan_to(what); // setup: never moved (chan_now)
        self.roles().iter().flatten().filter(|r| r.role != b"server-root" && r.may.iter().any(|w| *w == c)).map(|r| r.tab.clone()).collect()
    }
    /// (#492 行動 126) tab A is on the approvers' list as a reviewer that may not approve channel CH, and one other reviewer
    /// tab may: that one (#583: a #qt-app card's review sent to home/t1h by address, it and home/t25 handed it back and forth)
    pub(crate) fn reviewer_for(&self, a: &[u8], ch: &[u8]) -> Option<B> {
        let a = self.addr_here(a);
        let r = self.roles().iter().flatten().find(|r| r.tab == a && r.role == b"reviewer")?;
        if !self.may_in(&[r], ch).is_empty() {
            return None;
        }
        self.listed_in(b"reviewer", ch).filter(|t| *t != a)
    }
    /// (#583 行動 92) A is on the approvers' list for any channel: a tab it names, or a role's name; root's column aside
    pub(crate) fn approver_any(&self, a: &[u8]) -> bool {
        let x = self.addr_here(a);
        !a.is_empty() && self.roles().iter().flatten().any(|r| r.role != b"server-root" && (r.tab == x || r.role == a))
    }
    /// (#641 action 56, t10v) office.conf names an approvers' list that can't be read: who is review or security is unknown
    pub(crate) fn roles_unread(&self) -> bool {
        self.roles().is_none()
    }
    /// (#583) A is a reviewer: the role's name, or a tab the approvers' list names reviewer
    pub(crate) fn is_reviewer(&self, a: &[u8]) -> bool {
        let x = self.addr_here(a);
        a == b"reviewer" || self.roles().iter().flatten().any(|r| r.role == b"reviewer" && r.tab == x)
    }
    /// (#385) A is root's: the role itself, or a tab the approvers' list names server-root
    pub fn root_cell(&self, a: &[u8]) -> bool {
        let a = self.addr_here(a);
        a == b"server-root" || self.roles().iter().flatten().any(|r| r.role == b"server-root" && r.tab == a)
    }
    /// (#1303) A is root's, or may be: the list that would say so can't be read
    pub(crate) fn maybe_root(&self, a: &[u8]) -> bool {
        self.roles_unread() || self.root_cell(a)
    }
    /// (#1009) the cells the approvers' list names server-root, as hc here calls them (root/t13: a core of root's own)
    pub(crate) fn root_tabs(&self) -> Vec<B> {
        self.roles().iter().flatten().filter(|r| r.role == b"server-root").map(|r| r.tab.clone()).collect()
    }
    /// (#570) A is a role kit never opens a cell for by itself (kit task meet's summon): on the approvers' list, held (held_in,
    /// card channel CH), or root's (the role, a tab named for it, or a name with a -root- part)
    pub(crate) fn no_summon(&self, a: &[u8], ch: &[u8]) -> bool {
        let x = self.addr_here(a);
        !self.role_tabs(&x).is_empty() || self.held_in(&x, ch).is_some() || self.root_cell(a) || a.split(|&c| c == b'-').any(|w| w == b"root")
    }
    /// the list's lines for role A
    fn role_tabs(&self, a: &[u8]) -> Vec<&Role> {
        self.roles().iter().flatten().filter(|x| x.role == a).collect()
    }
    /// those of M that may approve channel CH (as it is now); none when no channel
    fn may_in<'a>(&self, m: &[&'a Role], ch: &[u8]) -> Vec<&'a Role> {
        if ch.is_empty() {
            return Vec::new();
        }
        let c = self.chan_to(ch);
        m.iter().copied().filter(|x| x.may.iter().any(|w| *w == c)).collect()
    }
    /// a channel's name as it is now (one that went into another: that one; channel.OLD.to=NEW)
    fn chan_to(&self, c: &[u8]) -> B {
        chan_now(&chan_moves(&self.conf), c)
    }
    /// role A is on the approvers' list for more than one tab: which one depends on the card's channel
    pub fn many_tabs(&self, a: &[u8]) -> bool {
        !a.is_empty() && self.role_tabs(&self.addr_here(a)).len() > 1
    }
    /// the copy of the approvers' list, put in place whole: written over, another kit reading it at that moment found it empty
    /// and gave nothing to a reviewer (t1h, #492 12/22)
    pub(crate) fn keep_approvers(&self, d: &[u8]) {
        let c = self.conf.join("cache/approvers");
        let t = c.with_extension(std::process::id().to_string());
        let _ = crate::nf::create_dir_all(self.conf.join("cache"));
        if crate::nf::write(&t, d).and_then(|_| crate::nf::rename(&t, &c)).is_err() {
            let _ = crate::nf::remove_file(&t);
        }
    }
    /// the approvers' list as lines; None: office.conf names one that can't be read (or is empty)
    fn roles(&self) -> &Option<Vec<Role>> {
        self.listed.get_or_init(|| {
            let at = self.office_get("approvers");
            if at.is_empty() {
                return Some(Vec::new());
            }
            let f = match at.iter().position(|&c| c == b':') {
                Some(i) if at[..i] != self.this_machine()[..] => {
                    // (#385) read from that machine each time, as not_approver does, the copy kept for when it can't be: the copy
                    // alone was only refreshed by a 給過, so a new list (762) went unseen and server-root still went to the old tab
                    let c = self.conf.join("cache/approvers");
                    let (ok, out, _) = self.hc(&[b"file", b"read", b"--on", &at[..i], &at[i + 1..]]);
                    if ok && !out.is_empty() {
                        self.keep_approvers(&out);
                    }
                    c
                }
                Some(i) => p(&at[i + 1..]),
                None => p(&at),
            };
            let d = crate::nf::read(f).ok().filter(|d| !d.is_empty())?;
            let mv = chan_moves(&self.conf);
            Some(
                lines(&d)
                    .map(crate::awk::words)
                    .filter(|w| w.len() >= 3 && !w[0].starts_with(b"#"))
                    .map(|w| Role {
                        role: w[1].to_vec(),
                        tab: self.addr_here(w[0]),
                        at: w[0].to_vec(),
                        may: w[2].split(|&c| c == b',').filter(|x| !x.is_empty()).map(|x| chan_now(&mv, x)).collect(),
                    })
                    .collect(),
            )
        })
    }
    /// (#385, t10v) why AGENT is not given to whatever tab bound its name: with an approvers' list, a role on it named for
    /// more than one tab, or one of the roles that approve or hold root (HELD) not on it or the list unreadable. Only the list
    /// says where those go: a tab can bind any name.
    pub fn held(&self, a: &[u8]) -> Option<B> {
        self.held_in(a, b"")
    }
    /// the same for an action on a card of channel CH (empty: not on a card): a role on the list for more than one tab is
    /// held unless exactly one of them may approve CH
    fn held_in(&self, a: &[u8], ch: &[u8]) -> Option<B> {
        const HELD: [&[u8]; 3] = [b"reviewer", b"security", b"server-root"];
        // no list set: the three still not to whatever tab bound the name (a tab can bind any name; t10v); the rest as before
        if self.office_get("approvers").is_empty() {
            return HELD.contains(&a).then(|| cat(&["沒設核准名單（office.conf 的 approvers=），".as_bytes(), a, " 不照格自己綁的角色派；要給它就寫那格的位址（像 home/t1h）".as_bytes()]));
        }
        if self.roles().is_none() {
            return HELD.contains(&a).then(|| cat(&["讀不到核准名單（office.conf 的 approvers=），".as_bytes(), a, " 只照名單派，不改照格自己綁的角色；請 home/t2 看名單".as_bytes()]));
        }
        let m = self.role_tabs(a);
        let all = |v: &[&Role]| v.iter().map(|x| x.at.clone()).collect::<Vec<B>>().join("、".as_bytes());
        match m.len() {
            0 if HELD.contains(&a) => Some(cat(&[a, " 不在核准名單上，不照格自己綁的角色派；要給它就寫那格的位址（像 home/t1h）".as_bytes()])),
            0 | 1 => None,
            n if ch.is_empty() => Some(cat(&["核准名單上 ".as_bytes(), a, format!(" 有 {n} 格（").as_bytes(), &all(&m), "），這裡沒有卡的頻道，不知道給哪一格；要給它就寫那格的位址".as_bytes()])),
            n => {
                let c = self.chan_to(ch);
                match self.may_in(&m, ch) {
                    h if h.len() == 1 => None,
                    h if h.is_empty() => Some(cat(&["核准名單上 ".as_bytes(), a, format!(" 有 {n} 格（").as_bytes(), &all(&m), "），沒有一格能核准 #".as_bytes(), &c, "，不知道給哪一格；請 t10v 在名單上給 #".as_bytes(), &c, " 留一格".as_bytes()])),
                    h => Some(cat(&["核准名單上 ".as_bytes(), a, format!(" 有 {} 格能核准 #", h.len()).as_bytes(), &c, "（".as_bytes(), &all(&h), "），不知道給哪一格；請 t10v 在名單上給 #".as_bytes(), &c, " 只留一格".as_bytes()])),
                }
            }
        }
    }

    /// (#385) tabs/.far : (address, agent, state) of the tabs on the other machines as kit office patrol last read them
    /// (patrol.rs far_read): run, stop (its tool ended) or gone (no longer there: what is addressed to it goes to its agent's)
    pub fn far(&self) -> Vec<(B, B, B)> {
        let d = crate::nf::read(self.conf.join("tabs/.far")).unwrap_or_default();
        lines(&d)
            .filter_map(|l| {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                (f.len() == 3 && far_tab(f[0]) && valid_name(f[1])).then(|| (f[0].to_vec(), f[1].to_vec(), f[2].to_vec()))
            })
            .collect()
    }
    /// the far tab AGENT (or <machine>/AGENT) runs in, else one of it that is there
    fn far_of(far: &[(B, B, B)], a: &[u8]) -> Option<B> {
        let is = |x: &(B, B, B)| x.1 == a || x.0.iter().position(|&c| c == b'/').is_some_and(|i| a.len() > i && a[..=i] == x.0[..=i] && a[i + 1..] == x.1[..]);
        [&b"run"[..], b"stop"].iter().find_map(|s| far.iter().find(|x| x.2 == *s && is(x))).map(|x| x.0.clone())
    }

    pub fn tab_dir(&self, t: &[u8]) -> PathBuf {
        self.conf.join("tabs").join(p(t))
    }

    /// the card tab T works on while GPT is in it: kit in the sandbox cannot write tab.tsv, so it is kept in notes (swap.rs's done
    /// puts it in tab.tsv after). None: Claude's own, or none taken since
    pub(crate) fn gpt_task(&self, t: &[u8]) -> Option<PathBuf> {
        (!t.is_empty() && crate::swap::mark(&self.tab_dir(t)).is_some()).then(|| self.conf.join("notes/now").join(p(t)))
    }

    /// tab_get TABDIR KEY : the first KEY line's value.
    pub fn tab_get(&self, t: &[u8], k: &[u8]) -> B {
        if let Some(n) = (k == b"task").then(|| self.gpt_task(t)).flatten().and_then(|f| crate::nf::read(f).ok()) {
            let n = n.trim_ascii_end();
            return if n.len() < 10 && n.iter().all(u8::is_ascii_digit) { n.to_vec() } else { B::new() }; // (GPT's to write)
        }
        let d = crate::nf::read(self.tab_dir(t).join("tab.tsv")).unwrap_or_default();
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f[0] == k {
                return f.get(1).map(|x| x.to_vec()).unwrap_or_default();
            }
        }
        B::new()
    }

    /// here_tab : (H_TAB, H_AGENT), the tab this runs in (KIT_TAB, else HC_TERMINAL_ID, else a parent's: tab_of_parents) and
    /// its agent; none found (ssh, cron, CI): both empty
    pub fn here_tab(&self) -> (B, B) {
        let env = |k: &str| std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default();
        let mut t = env("KIT_TAB");
        if t.is_empty() {
            t = env("HC_TERMINAL_ID");
        }
        if t.is_empty() {
            t = tab_of_parents();
        }
        if far_tab(&t) {
            let a = env("KIT_AGENT");
            return (t, if valid_name(&a) { a } else { B::new() });
        }
        if t.is_empty() || t[0] == b'.' || t[0] == b'-' || t.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
            return (B::new(), B::new());
        }
        let a = self.tab_get(&t, b"agent");
        (t, a)
    }

    /// tab_set TABDIR KEY VALUE : its first KEY line made KEY TAB VALUE (others of that key out), else one added; false: not written
    pub fn tab_set(&self, t: &[u8], k: &[u8], v: &[u8]) -> bool {
        if let Some(f) = (k == b"task").then(|| self.gpt_task(t)).flatten() {
            return crate::nf::create_dir_all(self.conf.join("notes/now")).and_then(|_| crate::nf::write(f, cat(&[v, b"\n"]))).is_ok();
        }
        // (#858) on Windows a pid with its start time, in the same write: Windows soon gives a gone program's pid to another,
        // and agents::tab_alive tells them apart by it; kit open wrote it but a relaunch's new pid kept the old one (unix:
        // tab_alive goes by the pid alone)
        let w = cfg!(windows) && k == b"pid";
        let st = if w { proc_start(v) } else { B::new() };
        let kv: &[(&[u8], &[u8])] = if w { &[(k, v), (b"start", &st)] } else { &[(k, v)] };
        let f = self.tab_dir(t).join("tab.tsv");
        let Ok(d) = crate::nf::read(&f) else { return false };
        let (mut o, mut done) = (B::new(), vec![false; kv.len()]);
        for l in lines(&d) {
            if let Some(i) = kv.iter().position(|x| l.split(|&c| c == b'\t').next() == Some(x.0)) {
                if !done[i] {
                    o.extend_from_slice(&cat(&[kv[i].0, b"\t", kv[i].1, b"\n"]));
                }
                done[i] = true;
                continue;
            }
            o.extend_from_slice(l);
            o.push(b'\n');
        }
        for (i, x) in kv.iter().enumerate() {
            if !done[i] {
                o.extend_from_slice(&cat(&[x.0, b"\t", x.1, b"\n"]));
            }
        }
        let tmp = self.tab_dir(t).join(format!("tab.tsv.{}", std::process::id()));
        crate::nf::write(&tmp, &o).is_ok() && crate::nf::rename(&tmp, &f).is_ok()
    }

    /// The tabs' folders here, by name (ls: no dot ones).
    fn tab_names(&self) -> Vec<B> {
        let mut v: Vec<B> = crate::nf::read_dir(self.conf.join("tabs"))
            .map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| !n.starts_with(b".")).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    /// (#386) tab_was TAB TSV : kit tab rm, keep took TAB away: whose it was kept, so what is addressed to it finds its agent's tab now
    pub fn tab_was(&self, t: &[u8], tsv: &[u8]) {
        // shortcut: a line for each tab taken away, never trimmed (some 20 bytes; a few a day), trim when the file is slow to read
        if let Ok(mut h) = crate::nf::OpenOptions::new().append(true).create(true).open(self.conf.join("tabs/.was")) {
            let _ = h.write_all(&cat(&[t, b"\t", &agent_of(tsv).unwrap_or_default(), b"\n"]));
        }
    }
    /// .was's: (tab, its agent) of each tab taken away and not back, its last line
    pub(crate) fn was(&self) -> Vec<(B, B)> {
        let d = crate::nf::read(self.conf.join("tabs/.was")).unwrap_or_default();
        let mut v: Vec<(B, B)> = Vec::new();
        for l in lines(&d) {
            let mut f = l.splitn(2, |&c| c == b'\t');
            let (t, a) = (f.next().unwrap_or(b"").to_vec(), f.next().unwrap_or(b"").to_vec());
            v.retain(|x| x.0 != t);
            if !t.is_empty() && !self.tab_dir(&t).join("tab.tsv").is_file() {
                v.push((t, a));
            }
        }
        v
    }
    /// (#386) moves : (a tab that ended, the tab its agent runs in now) of each: taken away (.was), or its terminal
    /// ended (its tool alone may be starting again there) and another tab of its agent runs
    fn moves(&self) -> &[(B, B)] {
        self.moves.get_or_init(|| {
            // (tab, agent, whether its tool runs: None, no pid known)
            let tabs: Vec<(B, B, Option<bool>)> = self
                .tab_names()
                .into_iter()
                .filter_map(|t| {
                    let d = crate::nf::read(self.tab_dir(&t).join("tab.tsv")).ok()?;
                    let a = agent_of(&d).filter(|a| !a.is_empty())?;
                    let run = lines(&d).any(|l| l.starts_with(b"pid\t") && l.len() > 4).then(|| crate::agents::tab_alive(&d));
                    Some((t, a, run))
                })
                .collect();
            // (#385: a role on the approvers' list: where the list says, or nowhere; one listed for more than one tab, whose
            // one depends on a card's channel: not moved)
            let to = |a: &[u8], run: Option<bool>| match self.listed(a) {
                None if self.held(a).is_none() => tabs.iter().find(|x| x.1 == a && x.2 == run).map(|x| x.0.clone()),
                t => t,
            };
            // (#693) a role on the list: a tab off the list whose tool ended goes to the list's even with its terminal open (root's
            // old tab, a plain shell now): the list, not that terminal, says who holds the role
            let mut v: Vec<(B, B)> = tabs
                .iter()
                .filter(|x| x.2 == Some(false))
                .filter_map(|x| Some((x.0.clone(), to(&x.1, Some(true))?, self.listed(&x.1).is_some())))
                .filter(|x| x.0 != x.1 && (x.2 || self.ended(&x.0)))
                .map(|x| (x.0, x.1))
                .collect();
            // #693: for a retired address prefer the only live cell on the card host.
            // A duplicate started later on the old machine still owns its own address.
            let far = self.far();
            let host = self.office_get("tasks");
            let primary = |a: &[u8]| {
                if self.held(a).is_some() || self.listed(a).is_some() {
                    return None;
                }
                if host.is_empty() {
                    let mut live = tabs.iter().filter(|x| x.1 == a && x.2 == Some(true));
                    let first = live.next()?;
                    return live.next().is_none().then(|| first.0.clone());
                }
                let mut live = far.iter().filter(|x| x.1 == a && x.2 == b"run" && x.0.split(|&c| c == b'/').next() == Some(&host[..]));
                let first = live.next()?;
                live.next().is_none().then(|| first.0.clone())
            };
            v.extend(self.was().into_iter().filter_map(|(t, a)| Some((t, primary(&a).or_else(|| to(&a, Some(true))).or_else(|| to(&a, None))?))).filter(|x| x.0 != x.1));
            v.extend(far.iter().filter(|x| x.2 != b"run").filter_map(|x| {
                let i = x.0.iter().position(|&c| c == b'/')?;
                let l = self.listed(&x.1);
                let n = l.clone().or_else(|| (x.2 == b"gone").then(|| primary(&x.1)).flatten())
                    .or_else(|| self.held(&x.1).is_none().then(|| Self::far_of(&far, &cat(&[&x.0[..=i], &x.1]))).flatten())
                    // (#961) its agent moved here: no tab of it left there, one runs here
                    .or_else(|| (x.2 == b"gone").then(|| to(&x.1, Some(true))).flatten())?;
                // (#693) on the list: there, whether or not its tab shows running (root's, started by sudo, never does)
                (n != x.0 && (x.2 == b"gone" || l.is_some() || (far.iter().any(|y| y.0 == n && y.2 == b"run") && self.ended(&x.0)))).then(|| (x.0.clone(), n))
            }));
            v
        })
    }
    /// (#1362) A registered management address is a routing constraint, not
    /// proof that the new cell received the work. Keep its proposed move for
    /// diagnostics, never as an owner, meeting seat or delivery address.
    fn tab_move(&self, t: &[u8]) -> Option<(&[u8], bool)> {
        if t.is_empty() || self.moves().is_empty() {
            return None;
        }
        let a = self.addr_here(t);
        let (_, dst) = self.moves().iter().find(|(src, _)| *src == a)?;
        let managed = a != self.addr_here(dst) && (self.root_cell(&a) || self.root_cell(dst));
        Some((dst, managed))
    }
    pub(crate) fn management_redirect(&self, t: &[u8]) -> Option<&[u8]> {
        self.tab_move(t).and_then(|(dst, managed)| managed.then_some(dst))
    }
    /// (#386) Only follow ordinary moves. A pending management handoff stays visible at its original address.
    pub fn now_tab(&self, t: &[u8]) -> B {
        match self.tab_move(t) {
            Some((dst, false)) => dst.to_vec(),
            _ => t.to_vec(),
        }
    }
    /// (#386) tab_gone TAB : TAB here ended and no tab took over: hc would still queue what is sent to it, for no one
    pub fn tab_gone(&self, t: &[u8]) -> bool {
        let a = self.addr_here(t);
        if far_tab(&a) || self.now_tab(&a) != a {
            return false;
        }
        let d = crate::nf::read(self.tab_dir(&a).join("tab.tsv")).unwrap_or_default();
        if !self.was().iter().any(|x| x.0 == a) && (!lines(&d).any(|l| l.starts_with(b"pid\t")) || crate::agents::tab_alive(&d)) {
            return false;
        }
        self.ended(&a)
    }
    /// hc says the terminal TAB finished, or has none of that name (not: hc itself did not answer)
    pub(crate) fn ended(&self, t: &[u8]) -> bool {
        let (ok, o, e) = self.hc(&[b"get", t, b"--json"]);
        let k = b"\"finished_ms\":";
        if ok {
            index_of(&o, k).is_some_and(|i| o[i + k.len()..].iter().find(|c| **c != b' ').is_some_and(u8::is_ascii_digit))
        } else {
            [&o, &e].iter().any(|x| index_of(x, b"\"not_found\"").is_some())
        }
    }
    /// a card's lines as they read now: an action whose words were changed has the last ones (retext: NEW, K; the file is only
    /// ever added to), and (#386) each tab that ended (who wrote it, whom an action is for) is its agent's tab now
    pub fn moved(&self, d: B) -> B {
        let d = retexted(d);
        if self.moves().is_empty() {
            return d;
        }
        let o: Vec<B> = d
            .split(|&c| c == b'\n')
            .map(|l| {
                let mut f: Vec<B> = l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect();
                if f.len() >= 4 && !f[3].is_empty() {
                    f[3] = self.now_tab(&f[3]);
                }
                if f.len() >= 6 && (f[1] == b"act" || f[1] == b"give") {
                    if let Some(i) = f[5].iter().position(|&c| c == b'|') {
                        f[5] = cat(&[&f[5][..=i], &self.now_tab(&f[5][i + 1..])]);
                    }
                }
                // (#437) a meeting's seats: the new tab's reply counts for the old one's
                if f.len() >= 6 && f[1] == b"meet" {
                    f[5] = f[5].split(|&c| c == b',').map(|g| self.now_tab(g)).collect::<Vec<_>>().join(&b',');
                }
                f.join(&b'\t')
            })
            .collect();
        o.join(&b'\n')
    }

    /// task_agent_tab AGENT : the first tab (by name) bound to that agent, one whose tool runs before one that ended (#386); none:
    /// AGENT itself when it is a tab (ended: its agent's now).
    pub fn agent_tab(&self, a0: &[u8]) -> Option<B> {
        self.agent_tab_in(a0, b"")
    }
    /// (#385) agent_tab for an action on a card of channel CH: a role on the approvers' list for more than one tab goes to the
    /// one of them that may approve CH (agent_tab: held, as when none or two may)
    pub fn agent_tab_in(&self, a0: &[u8], ch: &[u8]) -> Option<B> {
        if a0.is_empty() {
            return None;
        }
        let a = self.addr_here(a0);
        if let Some(t) = self.listed_in(&a, ch) {
            return Some(t);
        }
        if let Some(why) = self.held_in(&a, ch) {
            use std::io::Write;
            let _ = writeln!(std::io::stderr(), "kit: {}", s(&why));
            return None;
        }
        for d in self.tab_names() {
            let f = self.conf.join("tabs").join(p(&d)).join("tab.tsv");
            let Ok(x) = crate::nf::read(&f) else { continue };
            if !f.is_file() {
                continue;
            }
            if agent_of(&x).is_some_and(|v| v == a) {
                return Some(self.now_tab(&d));
            }
        }
        if a != a0 || self.was().iter().any(|x| x.0 == a) {
            return Some(self.now_tab(&a));
        }
        // (#385) its tab on another machine: an agent's name, or <machine>/<agent>
        if let Some(t) = (!self.tab_dir(&a).join("tab.tsv").is_file()).then(|| self.far()).filter(|f| !f.iter().any(|x| x.0 == a)).and_then(|f| Self::far_of(&f, &a)) {
            return Some(t);
        }
        if far_tab(&a) || (!a.starts_with(b".") && !a.starts_with(b"-") && !a.is_empty() && a.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && self.tab_dir(&a).join("tab.tsv").is_file()) {
            return Some(self.now_tab(&a));
        }
        None
    }

    /// office_boss : OB, the supervisor's agent name (boss); false when office.conf names one that is not a valid name.
    pub fn boss(&self) -> (B, bool) {
        let mut o = self.office_get("boss");
        if o.is_empty() {
            o = b"boss".to_vec();
        }
        let ok = valid_name(&o);
        (o, ok)
    }

    /// ask_agents : the agent names an ask: can wait for (each tab's agent, the supervisor, each channel's lead), sorted, a space after each.
    pub fn ask_agents(&self) -> B {
        let mut v: Vec<B> = Vec::new();
        for d in self.tab_names() {
            let f = self.conf.join("tabs").join(p(&d)).join("tab.tsv");
            if !f.is_file() {
                continue;
            }
            let x = crate::nf::read(&f).unwrap_or_default();
            if let Some(g) = agent_of(&x) {
                v.push(g);
            }
        }
        let (ob, ok) = self.boss();
        if ok {
            v.push(ob);
        }
        let d = self.office.get_or_init(|| crate::nf::read(self.conf.join("office.conf")).unwrap_or_default());
        for l in lines(d) {
            // /^channel\.[a-z0-9-]+\.lead=/ { print $2 } (-F=)
            if let Some(r) = l.strip_prefix(b"channel.") {
                if let Some(e) = r.iter().position(|&c| c == b'.') {
                    let nm = &r[..e];
                    if !nm.is_empty() && nm.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') && r[e..].starts_with(b".lead=") {
                        v.push(l.split(|&c| c == b'=').nth(1).unwrap_or(b"").to_vec());
                    }
                }
            }
        }
        v.sort();
        v.dedup();
        let mut o = B::new();
        for x in v {
            o.extend_from_slice(&x);
            o.push(b' ');
        }
        o
    }

    /// command -v hc
    pub fn hc_path(&self) -> Option<PathBuf> {
        self.hc.get_or_init(|| in_path("hc")).clone()
    }

    /// hc ARGS... </dev/null : (ok, stdout, stderr)
    pub fn hc(&self, args: &[&[u8]]) -> (bool, B, B) {
        self.hc_as(args, false)
    }
    /// hc put [--json] TO FILE: a copy of what kit read itself (fence::give), kept where GPT cannot write. hc follows a link, and
    /// the cell it goes to may be GPT too (#1362)
    pub fn hc_put(&self, to: &[u8], f: &[u8], json: bool) -> (bool, B, B) {
        let send = |f: &[u8]| if json { self.hc(&[b"put", b"--json", to, f]) } else { self.hc(&[b"put", to, f]) };
        if cfg!(windows) || self.hc_path().is_none() {
            return send(f); // (no such sandbox there)
        }
        let no = |w: &[u8]| {
            eprintln!("kit: {}", s(w));
            (false, B::new(), w.to_vec())
        };
        let at = p(f);
        let b = match crate::fence::give(self, &at) {
            Ok(b) => b,
            Err(w) => return no(&w),
        };
        let ctx = self.conf.join("ctx");
        let _ = crate::nf::create_dir_all(&ctx);
        // (#1362) not let write there: this kit runs in GPT's own sandbox, where it and hc read only what GPT may read; its own
        // temporary folder will do. Any other failure: not sent
        let d = crate::os::mktemp_err(&ctx, "put").or_else(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => crate::os::mktemp_err(&crate::os::tmp(), "kit-put"),
            _ => Err(e),
        });
        let (Ok(d), Some(name)) = (d, at.file_name()) else { return no("寫不進 kit 自己的暫存夾，檔沒送".as_bytes()) };
        let c = d.join(name);
        let r = match crate::nf::write(&c, b) {
            Ok(()) => send(&pb(&c)),
            Err(_) => no("寫不進 kit 自己的暫存夾，檔沒送".as_bytes()),
        };
        let _ = crate::nf::remove_dir_all(&d);
        r
    }
    /// hc ARGS..., `anon`: not as this terminal (no HC_TERMINAL_ID), so a send is typed as is, not in hc's `<hc from=…>`
    /// wrapper, as the Kit panel sends it: a /command wrapped is only text to the agent (#377)
    fn hc_as(&self, args: &[&[u8]], anon: bool) -> (bool, B, B) {
        let Some(h) = self.hc_path() else { return (false, B::new(), B::new()) };
        let mut c = Command::new(h);
        for a in args {
            c.arg(std::ffi::OsStr::from_bytes(a));
        }
        if anon {
            c.env_remove("HC_TERMINAL_ID");
        }
        match c.stdin(Stdio::null()).output() {
            Ok(o) => (o.status.success(), o.stdout, o.stderr),
            Err(_) => (false, B::new(), B::new()),
        }
    }
    /// hc send ... --now, at most KIT_NOW_SEC (10) seconds: None: it waits behind what he is typing there (the core: up to a
    /// minute), stopped (the core drops a send whose sender is gone). The phone ends what it runs after 30 s: his answer, and all
    /// that came after it, was lost so (#1149)
    fn hc_now(&self, args: &[&[u8]], anon: bool) -> Option<(bool, B, B)> {
        self.hc_in(args, anon, 10)
    }
    /// hc ARGS... for at most SEC seconds (KIT_NOW_SEC instead, where it is set). None: stopped then
    pub(crate) fn hc_in(&self, args: &[&[u8]], anon: bool, sec: u64) -> Option<(bool, B, B)> {
        let Some(h) = self.hc_path() else { return Some((false, B::new(), B::new())) };
        let mut c = Command::new(h);
        for a in args {
            c.arg(std::ffi::OsStr::from_bytes(a));
        }
        if anon {
            c.env_remove("HC_TERMINAL_ID");
        }
        let Ok(mut ch) = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { return Some((false, B::new(), B::new())) };
        let sec = std::env::var("KIT_NOW_SEC").ok().and_then(|v| v.parse().ok()).unwrap_or(sec);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(sec);
        while matches!(ch.try_wait(), Ok(None)) {
            if std::time::Instant::now() >= end {
                let _ = ch.kill();
                let _ = ch.wait();
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Some(ch.wait_with_output().map_or((false, B::new(), B::new()), |o| (o.status.success(), o.stdout, o.stderr)))
    }
    /// hc ARGS... with its exit code (none: -1).
    pub fn hc_code(&self, args: &[&[u8]]) -> i32 {
        let Some(h) = self.hc_path() else { return -1 };
        let mut c = Command::new(h);
        for a in args {
            c.arg(std::ffi::OsStr::from_bytes(a));
        }
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok().and_then(|s| s.code()).unwrap_or(-1)
    }

    /// hc_has SUB [FLAG] : this hc has that subcommand (FLAG: that flag in its help), asked once.
    pub fn hc_has(&self, sub: &str, flag: &str) -> bool {
        let k = format!("{sub}{flag}");
        let h = format!(" {} ", self.has.borrow());
        if h.contains(&format!(" +{k} ")) {
            return true;
        }
        if h.contains(&format!(" -{k} ")) {
            return false;
        }
        let r = if flag.is_empty() {
            self.hc(&[sub.as_bytes(), b"--help"]).0
        } else {
            let (_, o, _) = self.hc(&[sub.as_bytes(), b"--help"]);
            index_of(&o, flag.as_bytes()).is_some()
        };
        let mut b = self.has.borrow_mut();
        let cur = b.clone();
        *b = format!("{cur} {}{k}", if r { "+" } else { "-" });
        r
    }

    /// hc send --now ADDRESS TEXT (#305: typed now, even while it works): (ok, stdout, stderr); an hc without tiers, a plain hc
    /// send; he is typing there (hc_now): queued under KEY
    pub fn send_now(&self, to: &[u8], m: &[u8], key: &[u8]) -> (bool, B, B) {
        if self.management_redirect(to).is_some() {
            return (false, B::new(), "管理格尚未確認交接".into());
        }
        if self.hc_has("send", "--now") {
            let Some(r) = self.hc_now(&[b"send", b"--now", to, m], false) else { return self.hc(&[b"send", b"--queue", b"--key", key, to, m]) };
            if r.0 || index_of(&r.2, b"unexpected argument").is_none() {
                return r;
            }
        }
        self.hc(&[b"send", to, m])
    }
    /// (#601) TO, a tab here, was seen at Claude's list of background sessions in the last 10 minutes (the patrol's Esc not
    /// yet seen to bring it back): what is typed there starts a new background session, so nothing is sent; the next round sends
    /// shortcut: a tab of another machine is not known here (its own patrol brings it back), when its sends go astray too
    pub fn at_agents_view(&self, to: &[u8]) -> bool {
        crate::relaunch::marked(self, to)
    }
    /// (#648) the patrol found TO at its Claude usage limit (notes/stuck/limit-cards, a tab a line): what is typed there is lost
    pub fn at_limit(&self, to: &[u8]) -> bool {
        // the list's tabs are addr_here's (here bare, another machine's box/tN): box/t2 at it is not this machine's t2 (t1h)
        let x = self.addr_here(to);
        let f = crate::nf::read(self.conf.join("notes/stuck/limit-cards")).unwrap_or_default();
        // (#809) moved onto a slot with room since: it works again, the list is only as new as the last patrol
        !to.is_empty() && !crate::claude_token::has_room(self, &x) && f.split(|&c| c == b'\n').filter_map(|l| l.split(|&c| c == b'\t').next()).any(|t| !t.is_empty() && t == x)
    }
    /// tell_send ADDRESS TEXT [KEY [TTL]] : true when hc took it (queued, or, an old hc, typed when it is idle).
    pub fn tell_send(&self, to: &[u8], text: &[u8], key: Option<&[u8]>, ttl: Option<&str>) -> bool {
        self.tell_tier("", to, text, key, ttl)
    }
    /// tell_send in a tier (#305, an hc with tiers; bash's TELL_TIER): digest, a notice in at its turn's end; now, typed now; "": queued
    pub fn tell_tier(&self, tier: &str, to: &[u8], text: &[u8], key: Option<&[u8]>, ttl: Option<&str>) -> bool {
        let to = &self.now_tab(to)[..];
        // (#648) the patrol's nudges to a tab at its usage limit are lost there (its 「限流」 card says it); its back-notice (stall:) goes
        if self.management_redirect(to).is_some() || self.tab_gone(to) || self.at_agents_view(to) || (self.at_limit(to) && key.is_some_and(|k| k.ends_with(b":patrol"))) {
            return false;
        }
        let raw = text == b"/reload-plugins";
        let k: B = if raw { b"reload".to_vec() } else { key.map(|k| k.to_vec()).filter(|k| !k.is_empty()).unwrap_or_else(|| cat(&[b"reload:", text])) };
        let m: B = match key.filter(|k| !k.is_empty()) {
            Some(_) => stamped(text),
            None => text.to_vec(),
        };
        let mut t: Option<String> = ttl.map(|s| s.to_string()).or_else(|| std::env::var("TELL_TTL").ok());
        if let Some(x) = &t {
            if x.is_empty() || x == "0" || !x.bytes().all(|c| c.is_ascii_digit()) || !self.hc_has("send", "--ttl") {
                t = None;
            }
        }
        if !tier.is_empty() && self.hc_has("send", &format!("--{tier}")) {
            let tf = format!("--{tier}");
            let mut a: Vec<&[u8]> = vec![b"send", b"--json", tf.as_bytes()];
            // a digest under its key (an hc whose help says "With queue or digest"): a newer wake replaces it, kit's unqueue takes it back
            // when the action is done or waits for something else (#377: wakes came late and twice)
            if tier == "digest" && key.is_some_and(|k| !k.is_empty()) && self.hc_has("send", "With queue or digest") {
                a.extend([b"--key".as_slice(), k.as_slice()]);
                if let Some(x) = &t {
                    a.extend([b"--ttl".as_slice(), x.as_bytes()]);
                }
            }
            a.extend([to, &m]);
            let r = if tier == "now" { self.hc_now(&a, raw) } else { Some(self.hc_as(&a, raw)) };
            if let Some((ok, _, e)) = r {
                if ok || index_of(&e, b"unexpected argument").is_none() {
                    return ok;
                } // (its help names the tier, its send does not take it: as an hc without tiers)
            } // (he is typing there: queued, below)
        }
        if !self.tell_old.get() {
            let mut a: Vec<&[u8]> = vec![b"send", b"--json", b"--queue", b"--key", &k];
            if let Some(x) = &t {
                a.push(b"--ttl");
                a.push(x.as_bytes());
            }
            a.push(to);
            a.push(&m);
            let (ok, o, e) = self.hc_as(&a, raw);
            let o = cat(&[&o, &e]);
            if ok && index_of(&o, b"\"queued\":true").is_some() {
                return true;
            }
            if index_of(&o, b"--queue").is_some() {
                self.tell_old.set(true);
            } else {
                return false;
            }
        }
        self.hc_as(&[b"send", b"--json", b"--if", b"idle", to, &m], raw).0
    }
}


/// a tab.tsv's first agent line's value
fn agent_of(x: &[u8]) -> Option<B> {
    for l in lines(x) {
        let mut f = l.split(|&c| c == b'\t');
        if f.next() == Some(b"agent") {
            return Some(f.next().unwrap_or(b"").to_vec());
        }
    }
    None
}

/// Windows (no ps; kit.ps1's Claude-Pid, Agent-Pid): (pid, ppid, its program's file name, the word after it in its command
/// line, its last part after / or \); that word only for node and bun (node cli.js: a Claude), one command line each
#[cfg(windows)]
pub fn ps_table() -> Vec<(i64, i64, B, B)> {
    let base = |x: &str| x.rsplit(['/', '\\']).next().unwrap_or("").as_bytes().to_vec();
    let word2 = |c: &str| -> B {
        let (mut w, mut cur, mut q) = (Vec::new(), String::new(), false);
        for ch in c.chars() {
            match ch {
                '"' => q = !q,
                ' ' | '\t' if !q => {
                    if !cur.is_empty() {
                        w.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(ch),
            }
        }
        w.push(cur);
        w.get(1).map_or(B::new(), |x| base(x))
    };
    crate::os::procs()
        .into_iter()
        .map(|(p, pp, exe)| {
            let w2 = if matches!(exe.as_str(), "node.exe" | "bun.exe") { crate::os::cmdline(p).map_or(B::new(), |c| word2(&c)) } else { B::new() };
            (p as i64, pp as i64, exe.into_bytes(), w2)
        })
        .collect()
}
/// ps -A -o pid= -o ppid= -o args=: (pid, ppid, the first two words of its command, their last part after /)
#[cfg(unix)]
pub fn ps_table() -> Vec<(i64, i64, B, B)> {
    let o = cmd_out("ps", &["-A", "-o", "pid=", "-o", "ppid=", "-o", "args="]).or_else(|| cmd_out("ps", &["-o", "pid,ppid,args"])).unwrap_or_default();
    let base = |x: &[u8]| x[x.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..].to_vec();
    o.split(|&c| c == b'\n')
        .filter_map(|l| {
            let w: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
            let pid = *w.first()?;
            digits(pid).then(|| (n10(pid), crate::awk::num(w.get(1).copied().unwrap_or(b"")) as i64, base(w.get(2).copied().unwrap_or(b"")), base(w.get(3).copied().unwrap_or(b""))))
        })
        .collect()
}

/// agent_pid : the agent (claude, codex, omp) above PID's parent (PID: the unix/kit that ran this), "pid tool"
pub fn agent_pid(me: i64) -> Option<(i64, &'static str)> {
    let t = ps_table();
    let top = std::env::var("KIT_PROC_TOP").ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let up = |p: i64| sh_top(p).or_else(|| t.iter().find(|x| x.0 == p).map(|x| x.1));
    let tool = |x: &[u8]| crate::llm::Llm::of_word(x).map(|l| l.name());
    let mut p = if me == top { 0 } else { up(me).unwrap_or(0) }; // (ME the top itself, Windows' kit_pid in a test: nothing above it looked at)
    for _ in 0..12 {
        if p <= 1 {
            break;
        }
        let Some(r) = t.iter().find(|x| x.0 == p) else { break };
        if let Some(tl) = tool(&r.2).or_else(|| tool(&r.3)) {
            return Some((p, tl));
        }
        p = if p == top { 0 } else { r.1 };
    }
    None
}

/// tab_of_parents : the KIT_TAB or HC_TERMINAL_ID of the nearest parent on a terminal that has one (sudo claude, su, a
/// script the tab ran: the env lost it, the tab's own shell above still has it, #152), 12 at most from whoever ran kit (this
/// one's parent), looked up once (KIT_RS_TOP: given already). None with
/// KIT_TAB_PARENTS=0, KIT_TASKS_HERE (asked from another machine), on Windows (as kit.ps1's Here-Tab), or none found (ssh, cron)
pub fn tab_of_parents() -> B {
    static TOP: std::sync::OnceLock<B> = std::sync::OnceLock::new();
    let env = |k: &str| std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default();
    if cfg!(windows) || env("KIT_TAB_PARENTS") == b"0" || !env("KIT_TASKS_HERE").is_empty() {
        return B::new();
    }
    if let Some(t) = std::env::var_os("KIT_RS_TOP") {
        return t.into_encoded_bytes();
    }
    TOP.get_or_init(|| {
        let mut p = crate::os::parent_id() as i64;
        let mut i = 0;
        while i < 12 && p > 1 {
            let t: B = cmd_out("ps", &["-o", "tty=", "-p", &p.to_string()]).unwrap_or_default().into_iter().filter(|&c| c != b' ').collect();
            if !matches!(t.as_slice(), b"" | b"?" | b"??") {
                // (a tab's own: on a terminal; not a daemon hc started)
                let e = proc_env(p.to_string().as_bytes());
                let get = |k: &[u8]| e.split(|&c| c == b'\n').find_map(|l| l.strip_prefix(k).map(|x| x.to_vec())).unwrap_or_default();
                let mut top = get(b"KIT_TAB=");
                if top.is_empty() {
                    top = get(b"HC_TERMINAL_ID=");
                }
                if !top.is_empty() {
                    return top;
                }
            }
            p = proc_ppid(p);
            i += 1;
        }
        B::new()
    })
    .clone()
}

/// Windows, P the shell that ran this kit (Git Bash's kit): KIT_RS_SH, the first shell it is in, whose Windows parent is who
/// ran Git Bash (P's own parent may be gone: MSYS forks a shell and ends it); None: P's parent as Windows says it
#[cfg(windows)]
fn sh_top(p: i64) -> Option<i64> {
    let t = std::env::var("KIT_RS_SH").ok()?.parse::<i64>().ok()?;
    (t > 1 && t != p && p == crate::os::parent_id() as i64).then_some(t)
}
#[cfg(unix)]
fn sh_top(_: i64) -> Option<i64> {
    None
}

/// proc_ppid PID (KIT_PROC_TOP: 0)
pub fn proc_ppid(p: i64) -> i64 {
    if std::env::var("KIT_PROC_TOP").ok().and_then(|v| v.parse::<i64>().ok()) == Some(p) {
        return 0;
    }
    if cfg!(windows) {
        return ppid_win(p);
    }
    cmd_out("ps", &["-o", "ppid=", "-p", &p.to_string()]).map(|v| crate::awk::num(&v) as i64).unwrap_or(0)
}

#[cfg(windows)]
fn ppid_win(p: i64) -> i64 {
    if let Some(t) = sh_top(p) {
        return t;
    }
    u32::try_from(p).map_or(0, |p| crate::os::ppid_of(p) as i64)
}
#[cfg(unix)]
fn ppid_win(_: i64) -> i64 {
    0
}

/// proc_start PID : its start time as ps says it in English (LC_ALL=C: a terminal in Chinese and the Herdr window, which has no
/// LANG, would not read the same), blanks made one
#[cfg(windows)]
pub fn proc_start(p: &[u8]) -> B {
    s(p).parse::<u32>().ok().and_then(crate::os::proc_start).unwrap_or_default().into_bytes() // (kit.ps1's Proc-Start there)
}
#[cfg(unix)]
pub fn proc_start(p: &[u8]) -> B {
    crate::awk::words(&crate::list_os::out_of("ps", &["-o", "lstart=", "-p", &s(p)])).join(&b' ')
}

/// a start SAVED before is NOW's (proc_start): the same, or, kept in the language of the terminal then (macOS, 「一 12/21 01:26:25
/// 2026」, before kit 0.32.58), the same time of day and year
pub fn same_start(saved: &[u8], now: &[u8]) -> bool {
    let end = |x: &[u8]| crate::awk::words(x).iter().rev().take(2).map(|w| w.to_vec()).collect::<Vec<B>>();
    saved == now || !saved.is_ascii() && end(saved).len() == 2 && end(saved) == end(now)
}
#[cfg(test)]
mod start_t {
    #[test]
    fn same_start() {
        let now = b"Mon Dec 21 01:26:25 2026";
        assert!(super::same_start(now, now) && super::same_start("一 12/21 01:26:25 2026".as_bytes(), now));
        assert!(!super::same_start("一 12/21 01:26:26 2026".as_bytes(), now) && !super::same_start(b"Sun Dec 20 01:26:25 2026", now));
        assert!(!super::same_start(b"", now) && !super::same_start("一".as_bytes(), b""));
    }
    /// (#858) a relaunch's new pid gets its own start time; the old one would make the cell look gone (agents::tab_alive)
    #[cfg(windows)]
    #[test]
    fn a_new_pid_gets_its_start() {
        let d = std::env::temp_dir().join(format!("kit-start-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        crate::nf::create_dir_all(d.join("tabs").join("t1")).unwrap();
        crate::nf::write(d.join("tabs").join("t1").join("tab.tsv"), "agent\tx\npid\t1\nstart\t2001-01-01T00:00:00.000Z\n").unwrap();
        let s = super::Sh::new(d.clone());
        let me = std::process::id().to_string();
        assert!(s.tab_set(b"t1", b"pid", me.as_bytes()));
        let t = crate::nf::read(d.join("tabs").join("t1").join("tab.tsv")).unwrap();
        assert!(crate::agents::tab_alive(&t), "{}", String::from_utf8_lossy(&t));
        assert_eq!(t.windows(6).filter(|w| w == b"start\t").count(), 1);
        let _ = crate::nf::remove_dir_all(&d);
    }
}

/// proc_cwd PID : its folder (/proc, else lsof)
pub fn proc_cwd(p: &[u8]) -> B {
    if cfg!(windows) {
        return B::new(); // (kit.ps1's Proc-Cwd: not read there)
    }
    let d = PathBuf::from(format!("/proc/{}", s(p)));
    if d.is_dir() {
        return std::fs::read_link(d.join("cwd")).map(|x| pb(&x)).unwrap_or_default();
    }
    let o = cmd_out("lsof", &["-a", "-p", &s(p), "-d", "cwd", "-Fn"]).unwrap_or_default();
    o.split(|&c| c == b'\n').find_map(|l| l.strip_prefix(b"n").map(|x| x.to_vec())).unwrap_or_default()
}

/// proc_up PID : it and the ones above it, 12 at most
pub fn proc_up(mut p: i64) -> B {
    let mut v: Vec<String> = Vec::new();
    while v.len() < 12 && p > 1 {
        v.push(p.to_string());
        p = proc_ppid(p);
    }
    v.join(" ").into_bytes()
}

/// proc_env PID : its start environment, VAR=value a line
pub fn proc_env(p: &[u8]) -> B {
    #[cfg(windows)]
    {
        s(p).parse::<u32>().ok().and_then(crate::os::proc_env).unwrap_or_default() // (kit.ps1's Proc-Env there)
    }
    #[cfg(unix)]
    {
        if let Ok(e) = crate::nf::read(format!("/proc/{}/environ", s(p))) {
            return e.iter().map(|&c| if c == 0 { b'\n' } else { c }).collect();
        }
        let a = cmd_out("ps", &["-ww", "-p", &s(p), "-o", "command="]).unwrap_or_default();
        let e = cmd_out("ps", &["-E", "-ww", "-p", &s(p), "-o", "command="]).unwrap_or_default();
        let r = e.strip_prefix(a.as_slice()).unwrap_or(&e);
        r.iter().map(|&c| if c == b' ' { b'\n' } else { c }).collect()
    }
}

/// The lines awk reads (the last one too when it has no new line).
pub fn lines(d: &[u8]) -> impl Iterator<Item = &[u8]> {
    let d = d.strip_suffix(b"\n").unwrap_or(d);
    let e = d.is_empty();
    d.split(|&c| c == b'\n').filter(move |_| !e)
}

/// (#386) page_here PATH : an agent-page page whose tab's folder was moved (its agent runs in another tab now): where the
/// file of that name is now; else PATH as it is
pub fn page_here(x: &[u8]) -> B {
    let f = p(x);
    if let (false, Some(nm), Some(all)) = (f.exists(), f.file_name(), f.parent().and_then(|d| d.parent())) {
        if all.ends_with("agent-page/.pages") || all.ends_with("agent-page/pages") {
            let mut at = crate::nf::read_dir(all).into_iter().flatten().flatten().map(|e| e.path().join(nm)).filter(|q| q.is_file());
            // one only: two tabs' pages of one name are not guessed between
            if let (Some(q), None) = (at.next(), at.next()) {
                return pb(&q);
            }
        }
    }
    x.to_vec()
}

pub fn index_of(s: &[u8], t: &[u8]) -> Option<usize> {
    if t.is_empty() || t.len() > s.len() {
        return None;
    }
    s.windows(t.len()).position(|w| w == t)
}

/// valid_name : lower-case letters, digits, -, not first -.
pub fn valid_name(s: &[u8]) -> bool {
    !s.is_empty() && s[0] != b'-' && s.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// far_tab NAME : <machine>/<tab>, a tab on another machine.
pub fn far_tab(s: &[u8]) -> bool {
    let Some(i) = s.iter().position(|&c| c == b'/') else { return false };
    let (m, t) = (&s[..i], &s[i + 1..]);
    let ok = |x: &[u8]| x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    !m.is_empty() && !t.is_empty() && !b"./-".contains(&m[0]) && !b"./-".contains(&t[0]) && ok(m) && ok(t) && s.len() <= 128
}

/// command -v NAME
pub fn in_path(n: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    if crate::llm::does(n.as_bytes(), crate::llm::Llm::found_in_npm) {
        // Existing Herdr processes can predate the npm user PATH entry.
        return in_path_app(n, false).or_else(|| {
            let base = PathBuf::from(std::env::var_os("APPDATA")?);
            let exe = base.join("npm").join("codex.cmd");
            (base.is_absolute() && exe.is_file()).then_some(exe)
        });
    }
    use crate::os::PermissionsExt;
    let path = std::env::var_os("PATH")?;
    let names = if cfg!(windows) { pathext_names(n, std::env::var("PATHEXT").ok().as_deref()) } else { vec![n.to_string()] };
    // (not fence.rs's own stand-ins: what kit runs is kit's, whichever agent's cell it is in)
    first_in(std::env::split_paths(&path).filter(|d| !d.ends_with("ctx/gpt-bin")), &names, |f| f.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}
/// (Windows) kit.ps1's Prog-Path, Py-Path: NAME (EXACT: that file name only, else with PATHEXT's endings) on PATH, not in a
/// WindowsApps folder (the Store's stubs)
#[cfg(windows)]
pub fn in_path_app(n: &str, exact: bool) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let names = if exact { vec![n.to_string()] } else { pathext_names(n, std::env::var("PATHEXT").ok().as_deref()) };
    first_in(std::env::split_paths(&path).filter(|d| !d.to_string_lossy().to_ascii_lowercase().contains("windowsapps")), &names, |f| f.is_file())
}
/// (Windows) NAME with each PATHEXT ending in its order (none set: .COM;.EXE;.BAT;.CMD), as cmd and kit.ps1 look
fn pathext_names(n: &str, pathext: Option<&str>) -> Vec<String> {
    pathext.filter(|p| !p.is_empty()).unwrap_or(".COM;.EXE;.BAT;.CMD").split(';').filter(|e| !e.is_empty()).map(|e| format!("{n}{}", e.to_ascii_lowercase())).collect()
}
/// The first folder in PATH's order holding one of NAMES (in their order) that OK takes: Windows' own way (a hc.cmd in an
/// earlier folder before a hc.exe in a later one: the tests' fake hc)
fn first_in(dirs: impl Iterator<Item = PathBuf>, names: &[String], ok: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    // (Windows: an empty entry of PATH skipped: joined, it is the folder kit runs in, and a program left there would be taken)
    dirs.into_iter().filter(|d| !(cfg!(windows) && d.as_os_str().is_empty())).find_map(|d| names.iter().map(|x| d.join(x)).find(|f| ok(f)))
}

/// $(CMD ARGS 2>/dev/null): its output, the new lines at its end taken off; none when it failed.
/// (#1362) ps that a sandbox would not start (macOS: it is setuid): the same from the system's own calls; anything else: none
pub(crate) fn ps_shut(c: &str, a: &[&str], e: &std::io::Error) -> Option<B> {
    #[cfg(target_os = "macos")]
    if c == "ps" && e.kind() == std::io::ErrorKind::PermissionDenied {
        return crate::ps_mac::run(a);
    }
    let _ = (c, a, e);
    None
}
pub fn cmd_out(c: &str, a: &[&str]) -> Option<B> {
    let mut v = match Command::new(c).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(o) if o.status.success() => o.stdout,
        Ok(_) => return None,
        Err(e) => ps_shut(c, a, &e)?,
    };
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    Some(v)
}

/// (#693) date in office.conf's tz= (a zone's name, Asia/Taipei): a server kept in UTC, its times read by people and written by
/// agents elsewhere (08:59 was said of 16:59). TZ given, or no such line: the time zone here
#[cfg(unix)]
pub fn date_cmd() -> Command {
    static TZ: std::sync::OnceLock<B> = std::sync::OnceLock::new();
    let z = TZ.get_or_init(|| {
        let z = if std::env::var_os("TZ").is_some() { B::new() } else { Sh::new(crate::Kit::from_env().conf).office_get("tz") };
        if z.iter().all(|&c| c.is_ascii_alphanumeric() || b"_/+-".contains(&c)) { z } else { B::new() }
    });
    let mut c = Command::new("date");
    if !z.is_empty() {
        c.env("TZ", s(z));
    }
    c.stdin(Stdio::null()).stderr(Stdio::null());
    c
}
/// date ARGS (as bash runs it: the date on PATH, the time zone here).
#[cfg(unix)]
pub fn date(a: &[&str]) -> Option<String> {
    let o = date_cmd().args(a).output().ok().filter(|o| o.status.success())?;
    Some(s(&o.stdout).trim_end_matches('\n').to_string())
}
/// (Windows) "YYYY-MM-DD HH:MM" here in seconds; a day no month has comes out as another one, as its callers look for
#[cfg(windows)]
fn local_time(x: &str) -> Option<i64> {
    let v = x.split(['-', ' ', ':']).map(|n| n.parse().ok()).collect::<Option<Vec<i32>>>()?;
    let [y, mo, d, h, mi] = v[..] else { return None };
    crate::os::local_time([y, mo, d, h, mi])
}
#[cfg(all(test, windows))]
mod date_t {
    /// (#1034) kit task act --wait "time:2026-12-28 09:30" was refused there
    #[test]
    fn a_day_and_a_time() {
        let back = |x: &str| super::date(&["-d", x, "+%s"]).and_then(|t| super::date(&["-r", &t, "+%F %H:%M"]));
        assert_eq!(back("2026-12-28 09:30").as_deref(), Some("2026-12-28 09:30"));
        assert_eq!(back("2026-07-01 00:05").as_deref(), Some("2026-07-01 00:05"));
        assert_ne!(back("2026-02-31 09:30").as_deref(), Some("2026-02-31 09:30"));
        assert_eq!(back("tomorrow"), None);
    }
}
/// date [-d @T | -d "YYYY-MM-DD HH:MM" | -r T] +FORMAT, Windows: no date there, the formats kit-rs asks for, local time (os::strftime)
#[cfg(windows)]
pub fn date(a: &[&str]) -> Option<String> {
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (t, f) = match a {
        [f] => (now(), *f),
        ["-d", at, f] => (if let Some(t) = at.strip_prefix('@') { t.parse().ok()? } else { local_time(at)? }, *f),
        ["-r", t, f] => (t.parse().ok()?, *f),
        _ => return None,
    };
    crate::os::strftime(t, f.strip_prefix('+')?)
}
/// date -d @T FMT || date -r T FMT
pub fn date_at(t: i64, fmt: &str) -> Option<String> {
    date(&["-d", &format!("@{t}"), fmt]).or_else(|| date(&["-r", &t.to_string(), fmt]))
}

/// json_s : a JSON string (\ " TAB LF CR escaped, other control bytes dropped).
/// X for words to a person: a new line, a tab or another control character, \ and quotes as \n, \t, \u{..}, \\, \" (bytes
/// not UTF-8: U+FFFD)
pub fn esc(x: &[u8]) -> B {
    String::from_utf8_lossy(x).escape_debug().to_string().into_bytes()
}
pub fn json_s(x: &[u8]) -> B {
    let mut o = vec![b'"'];
    // (bytes that are no UTF-8, a character cut in two: U+FFFD, the JSON stays valid)
    for ch in x.utf8_chunks() {
        for &c in ch.valid().as_bytes() {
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
        if !ch.invalid().is_empty() {
            o.extend_from_slice("\u{fffd}".as_bytes());
        }
    }
    o.push(b'"');
    o
}

/// office_cut TEXT MAX : its first MAX bytes (each line), not cutting a character in two.
pub fn office_cut(x: &[u8], m: usize) -> B {
    let mut o = B::new();
    for l in x.split(|&c| c == b'\n') {
        let mut s = l;
        if s.len() > m {
            let mut p = m + 1;
            while p > 1 && (0x80..0xc0).contains(&s[p - 1]) {
                p -= 1;
            }
            s = &s[..p - 1];
        }
        o.extend_from_slice(s);
    }
    o
}

/// a path from the top: / (Windows: [IO.Path]::IsPathRooted, kit.ps1's: / or \ first, or a drive)
pub fn rooted(p: &[u8]) -> bool {
    p.first() == Some(&b'/') || (cfg!(windows) && (p.first() == Some(&b'\\') || p.get(1) == Some(&b':')))
}
/// DIR/NAME (Windows: kit.ps1's Join-Path: every / a \\, one \\ between)
pub fn join(d: &[u8], n: &[u8]) -> B {
    if !cfg!(windows) {
        return [d, b"/", n].concat();
    }
    let w = |x: &[u8]| -> B { x.iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect() };
    let mut a = w(d);
    while a.len() > 1 && a.last() == Some(&b'\\') && !a.ends_with(b":\\") {
        a.pop();
    }
    let b = w(n);
    let b = b.strip_prefix(b"\\").unwrap_or(&b);
    if a.ends_with(b"\\") { [&a[..], b].concat() } else { [&a[..], b"\\", b].concat() }
}

/// $PWD as bash has it (the logical path, when it is this folder), else the folder.
pub fn pwd() -> B {
    let cur = std::env::current_dir().unwrap_or_default();
    if let Some(v) = std::env::var_os("PWD") {
        let pv = PathBuf::from(&v);
        #[cfg(unix)]
        if pv.is_absolute() {
            use std::os::unix::fs::MetadataExt;
            if let (Ok(a), Ok(b)) = (pv.metadata(), cur.metadata()) {
                if a.dev() == b.dev() && a.ino() == b.ino() {
                    return v.into_encoded_bytes();
                }
            }
        }
        #[cfg(windows)]
        if pv.is_absolute() && pv.canonicalize().is_ok_and(|a| cur.canonicalize().is_ok_and(|b| a == b)) {
            return v.into_encoded_bytes();
        }
    }
    pb(&cur)
}

/// What json.awk -v leaves=1 prints: each value that is not an object or array, its keys (or item numbers from 1) and its raw text.
pub fn leaves(j: &[u8]) -> Vec<(Vec<B>, B)> {
    struct P<'a> {
        s: &'a [u8],
        i: usize,
        o: Vec<(Vec<B>, B)>,
    }
    impl P<'_> {
        fn ws(&mut self) {
            while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
                self.i += 1;
            }
        }
        fn str(&mut self) -> Option<B> {
            let st = self.i;
            self.i += 1;
            while self.i < self.s.len() && self.s[self.i] != b'"' {
                if self.s[self.i] == b'\\' {
                    self.i += 1;
                }
                self.i += 1;
            }
            if self.i >= self.s.len() {
                return None;
            }
            self.i += 1;
            Some(self.s[st..self.i].to_vec())
        }
        fn val(&mut self, path: &mut Vec<B>) -> Option<()> {
            self.ws();
            let c = *self.s.get(self.i)?;
            match c {
                b'{' | b'[' => {
                    self.i += 1;
                    let mut n = 0;
                    loop {
                        self.ws();
                        if self.s.get(self.i) == Some(&if c == b'{' { b'}' } else { b']' }) {
                            self.i += 1;
                            break;
                        }
                        if n > 0 {
                            if self.s.get(self.i) != Some(&b',') {
                                return None;
                            }
                            self.i += 1;
                            self.ws();
                        }
                        n += 1;
                        if c == b'{' {
                            if self.s.get(self.i) != Some(&b'"') {
                                return None;
                            }
                            let k = self.str()?;
                            self.ws();
                            if self.s.get(self.i) != Some(&b':') {
                                return None;
                            }
                            self.i += 1;
                            path.push(k[1..k.len() - 1].to_vec());
                        } else {
                            path.push(n.to_string().into_bytes());
                        }
                        self.val(path)?;
                        path.pop();
                    }
                    if n == 0 {
                        self.o.push((path.clone(), if c == b'{' { b"{}".to_vec() } else { b"[]".to_vec() }));
                    }
                }
                b'"' => {
                    let v = self.str()?;
                    self.o.push((path.clone(), v));
                }
                _ => {
                    let st = self.i;
                    while self.i < self.s.len() && !matches!(self.s[self.i], b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r') {
                        self.i += 1;
                    }
                    if st == self.i {
                        return None;
                    }
                    self.o.push((path.clone(), self.s[st..self.i].to_vec()));
                }
            }
            Some(())
        }
    }
    let mut x = P { s: j, i: 0, o: Vec::new() };
    let mut path = Vec::new();
    if x.val(&mut path).is_none() {
        return Vec::new();
    }
    x.o
}

/// Write all of b to stdout or stderr (errors ignored, as printf's).
pub fn put(err: bool, b: &[u8]) {
    let b = &*crlf(err, b);
    if err {
        let _ = std::io::stderr().lock().write_all(b);
    } else {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(b).and_then(|_| o.flush());
    }
}

static JSON_OUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The command's own parse found --json (its stdout is JSON): crlf leaves stdout as it is.
pub fn json_out(on: bool) {
    if on {
        JSON_OUT.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
/// Windows: kit.ps1 ends each line with CR LF ([Console]::WriteLine) on stderr, and on stdout but for --json (json_out):
/// the same here. Elsewhere B as it is.
pub fn crlf(err: bool, b: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    // (KIT_RS_LF: a kit sync part whose stdout kit-rs reads itself, addrm.rs Parts)
    // (KIT_RS_LF=all: both, the background sync's sync.log)
    let lf = std::env::var_os("KIT_RS_LF");
    if !cfg!(windows) || lf.as_deref() == Some("all".as_ref()) || (!err && (JSON_OUT.load(std::sync::atomic::Ordering::Relaxed) || lf.is_some())) {
        return std::borrow::Cow::Borrowed(b);
    }
    let mut o = Vec::with_capacity(b.len() + 16);
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' && (i == 0 || b[i - 1] != b'\r') {
            o.push(b'\r');
        }
        o.push(c);
    }
    std::borrow::Cow::Owned(o)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn path_order() {
        // a hc.cmd in the first folder, a hc.exe in a later one: the first folder's, as Windows finds it
        let names = pathext_names("hc", Some(".COM;.EXE;.BAT;.CMD"));
        assert_eq!(names, ["hc.com", "hc.exe", "hc.bat", "hc.cmd"]);
        let has = |f: &Path| f == Path::new("/a/hc.cmd") || f == Path::new("/b/hc.exe");
        assert_eq!(first_in(["/a", "/b"].iter().map(PathBuf::from), &names, has), Some(PathBuf::from("/a/hc.cmd")));
        // in one folder: PATHEXT's order (.exe before .cmd)
        let has2 = |f: &Path| f == Path::new("/a/hc.cmd") || f == Path::new("/a/hc.exe");
        assert_eq!(first_in(["/a", "/b"].iter().map(PathBuf::from), &names, has2), Some(PathBuf::from("/a/hc.exe")));
        assert_eq!(pathext_names("hc", None), names);
        // an empty entry of PATH: Windows skips it (a hc.exe in the folder kit runs in is not taken); unix: the folder, as the shell
        let has3 = |f: &Path| f == Path::new("hc.exe") || f == Path::new("/b/hc.exe");
        let want = if cfg!(windows) { "/b/hc.exe" } else { "hc.exe" };
        assert_eq!(first_in(["", "/b"].iter().map(PathBuf::from), &names, has3), Some(PathBuf::from(want)));
    }
    #[test]
    fn small() {
        assert_eq!(office_cut("中文字".as_bytes(), 4), "中".as_bytes());
        assert_eq!(json_s(b"a\"b\\\t\x01"), b"\"a\\\"b\\\\\\t\"".to_vec());
        assert!(far_tab(b"home/t2") && !far_tab(b"t2") && !far_tab(b"/t2") && !far_tab(b"a/b/c"));
        let l = leaves(br#"{"foreground": {"name": "bash"}, "machines": [{"name": "h", "state": "connected"}], "e": []}"#);
        assert_eq!(l[0], (vec![b"foreground".to_vec(), b"name".to_vec()], b"\"bash\"".to_vec()));
        assert_eq!(l[1].0, vec![b"machines".to_vec(), b"1".to_vec(), b"name".to_vec()]);
        assert_eq!(l[3], (vec![b"e".to_vec()], b"[]".to_vec()));
    }
}

/// running as root (Windows: never)
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        extern "C" {
            fn geteuid() -> u32;
        }
        unsafe { geteuid() == 0 }
    }
    #[cfg(not(unix))]
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn retired_address_prefers_card_host() {
        let d = std::env::temp_dir().join(format!("kit-retired-tab-{}", std::process::id()));
        crate::nf::create_dir_all(d.join("tabs/t2")).unwrap();
        crate::nf::write(d.join("office.conf"), "machine=desk\ntasks=office\n").unwrap();
        crate::nf::write(d.join("tabs/t2/tab.tsv"), format!("agent\twriter\npid\t{}\n", std::process::id())).unwrap();
        crate::nf::write(d.join("tabs/.was"), "t1\twriter\n").unwrap();
        crate::nf::write(d.join("tabs/.far"), "office/t3\twriter\trun\n").unwrap();
        let sh = super::Sh::new(d.clone());
        assert_eq!(sh.now_tab(b"t1"), b"office/t3");
        assert_eq!(sh.now_tab(b"t2"), b"t2");
        crate::nf::remove_dir_all(d).unwrap();
    }

    /// (#648, t1h) the limit list's box/t2 is not this machine's t2: each machine has a t2
    #[test]
    fn at_limit_same_name_on_another_machine() {
        let d = std::env::temp_dir().join(format!("kit-at-limit-{}", std::process::id()));
        crate::nf::create_dir_all(d.join("notes/stuck")).unwrap();
        crate::nf::write(d.join("office.conf"), "machine=here\n").unwrap();
        crate::nf::write(d.join("notes/stuck/limit-cards"), "box/t2\t9\nt5\t8\n").unwrap();
        let s = super::Sh::new(d.clone());
        let got = [&b"box/t2"[..], b"t2", b"t5", b"here/t5", b"box/t5"].map(|a| s.at_limit(a));
        let _ = crate::nf::remove_dir_all(&d);
        assert_eq!(got, [true, false, true, true, false]);
    }
}
