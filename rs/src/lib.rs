//! kit in Rust: the same bytes unix/kit prints and writes, for the same files and the same time.
//! card: a task card folded (TASK_AWK); pending: the questions; this file: the commands put together.
//! task_w: kit task say, act, new, take, set, done (writes); stop: kit task stopcheck; hook: kit task sendcheck, check-commit; sh: what they lean on (office.conf, tabs, hc, date).

pub mod addrm;
#[cfg(unix)]
pub mod approve;
pub mod awk;
pub mod card;
pub mod deps;
pub mod diff_up;
pub mod hook;
pub mod office;
pub mod items;
pub mod json;
pub mod mcp;
pub mod mcp_gate;
pub mod mcp_out;
pub mod mcp_task;
pub mod check;
pub mod claude;
pub mod claude_model;
pub mod claude_pipe;
pub mod claude_task;
pub mod claude_token;
pub mod rootd;
pub mod link;
pub mod collect;
pub mod list;
pub mod llm;
pub mod list_json;
pub mod list_os;
pub mod hold;
pub mod gen;
pub mod files;
pub mod os;
mod hook_trust;
pub mod hooks;
pub mod ctx_detail;
pub mod nf;
pub mod note;
pub mod pending;
pub mod recommend;
pub mod pend_ans;
pub mod relaunch;
pub mod peer;
pub mod pics;
pub mod redact;
pub mod rest;
pub mod fence;
mod gpt_tools;
#[cfg(unix)]
mod left;
pub mod gpt_review;
mod provider;
#[cfg(target_os = "macos")]
mod ps_mac;
mod provider_usage;
pub mod swap;
pub mod export_self;
pub mod run;
pub mod self_up;
pub mod pr;
pub mod push;
pub mod push_send;
pub mod sync_src;
pub mod sync_plan;
pub mod sh;
pub(crate) mod shut;
pub mod sha;
pub mod show;
pub mod status;
pub mod stop;
pub mod tabs;
pub mod agents;
pub mod open;
pub mod sync;
pub mod sync_run;
pub mod sync_dirs;
pub mod sync_ver;
pub mod sync_blocks;
pub mod sync_cmcp;
pub mod sync_codex;
pub mod sync_files;
pub mod sync_hooks;
pub mod sync_mcp;
pub mod sync_plugins;
pub mod sync_skills;
pub mod sync_tail;
pub mod task_w;
pub mod uninstall;
pub mod miss;
pub mod seen;
pub mod later;
pub mod wake;
pub mod webfetch;
pub mod winlint;
pub mod tool;

use card::{Card, Ctx, Mode, B};
use std::path::PathBuf;

pub struct Kit {
    pub conf: PathBuf,
    pub now: f64,
}

impl Kit {
    /// $AGENTKIT_CONFIG (else ~/.config/agentkit); now: KIT_RS_NOW (the tests' clock, as their fake date gives bash), else the clock.
    pub fn from_env() -> Kit {
        let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
            Some(v) => PathBuf::from(v),
            None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
        };
        // (Windows: kit.ps1's Join-Path, every / a \; kit.cmd gives %USERPROFILE%/.config/agentkit)
        #[cfg(windows)]
        let conf = PathBuf::from(conf.to_string_lossy().replace('/', "\\"));
        let now = std::env::var("KIT_RS_NOW").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or_else(|| {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as f64).unwrap_or(0.0)
        });
        Kit { conf, now }
    }
    pub fn task_dir(&self) -> PathBuf {
        self.conf.join("notes/tasks")
    }
    pub fn pend_dir(&self) -> PathBuf {
        self.conf.join("notes/pending")
    }

    /// task_ids: <N>.tsv (N from 1, no leading 0), by level (緊急 first), the same level newest first; with their bytes.
    pub fn task_files(&self) -> Vec<(B, B)> {
        let d = self.task_dir();
        let mut ids: Vec<B> = match crate::nf::read_dir(&d) {
            Ok(r) => r
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().into_encoded_bytes())
                .filter_map(|n| {
                    let s = n.strip_suffix(b".tsv")?;
                    (!s.is_empty() && s[0] != b'0' && s.iter().all(u8::is_ascii_digit)).then(|| s.to_vec())
                })
                .collect(),
            Err(_) => Vec::new(),
        };
        ids.sort_by(|a, b| (b.len(), b).cmp(&(a.len(), a)));
        let sh = sh::Sh::new(self.conf.clone());
        // one status --with patrol calls this ~10 times over 200MB of cards: keep each card's bytes while its mtime and size stay the same
        static SEEN: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, u64, B)>>> = std::sync::Mutex::new(None);
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        let seen = seen.get_or_insert_with(Default::default);
        let mut v: Vec<(B, B)> = ids
            .into_iter()
            .filter_map(|n| {
                let p = d.join(format!("{}.tsv", String::from_utf8_lossy(&n)));
                let m = std::fs::metadata(&p).ok()?;
                let key = (m.modified().ok()?, m.len());
                if let Some((t, l, data)) = seen.get(&p) {
                    if (*t, *l) == key {
                        return Some((n, data.clone()));
                    }
                }
                let data = sh.moved(crate::nf::read(&p).ok()?);
                seen.insert(p, (key.0, key.1, data.clone()));
                Some((n, data))
            })
            .collect();
        v.sort_by_cached_key(|(_, d)| card::level_of(d)); // once a card, not once a comparison (status --with patrol 21s on the Mac: the phone read nothing); (#300, #355: 緊急 first, 不急 last; the same level newest first, as before)
        v
    }

    pub fn ctx(&self) -> Ctx {
        let mut c = Ctx::new(self.now);
        c.live = pending::live(&pending::read_all(&self.pend_dir()));
        c.brief = sh::Sh::new(self.conf.clone()).brief_must();
        c
    }

    /// kit task list [--json] [--all] [--find X] [--state S] [--since D] [--every]: lsn already worked out (unix seconds). --json: a done action short,
    /// as status --lite's; with --every none (its rounds are actions too, more each day).
    pub fn task_list(&self, json: bool, all: bool, find: &[u8], lst: &[u8], lsn: &[u8], every: bool) -> B {
        let mut c = self.ctx();
        c.every = every;
        // (#693) the done actions were 92% of it (16 MB), what a screen reads through hc exec cut at 8
        c.lite = json;
        c.all = all || !lst.is_empty() || !lsn.is_empty();
        c.find = find.to_vec();
        c.lst = lst.to_vec();
        c.lsn = lsn.to_vec();
        let mode = if json { Mode::Json } else { Mode::Line };
        let outs: Vec<B> = self.task_files().iter().filter_map(|(n, d)| Card::from_bytes(n, d).render(&c, mode)).collect();
        let mut o = B::new();
        if json {
            o.extend_from_slice(b"{\"tasks\": [");
            for (i, x) in outs.iter().enumerate() {
                if i > 0 {
                    o.extend_from_slice(b", ");
                }
                o.extend_from_slice(&x[..x.len() - 1]);
            }
            o.extend_from_slice(b"]}\n");
        } else if outs.is_empty() {
            o.extend_from_slice("（沒有任務）\n".as_bytes());
        } else {
            for x in outs {
                o.extend_from_slice(&x);
            }
        }
        o
    }

    /// kit status --json's tasks: the newest 30 not done and every one for the user, a private one's words hidden (--lite: a done action short); a line each.
    pub fn task_status(&self, lite: bool) -> B {
        self.task_status_each(lite, |_, _| ())
    }
    /// task_status, EACH given every card it read (status --json's cells: no card read twice)
    pub fn task_status_each(&self, lite: bool, mut each: impl FnMut(&Card, &card::Ctx)) -> B {
        let mut c = self.ctx();
        c.lite = lite;
        c.max = 30;
        self.task_files()
            .iter()
            .filter_map(|(n, d)| {
                let k = Card::from_bytes(n, d);
                each(&k, &c);
                k.render(&c, Mode::Status)
            })
            .collect::<Vec<B>>()
            .concat()
    }

    /// TASK_AWK's patrol over every card (kit office patrol, kit office mine): its lines, newest card first.
    pub fn task_patrol(&self, p: &card::Patrol) -> B {
        let c = self.ctx();
        let mut o = B::new();
        for (n, d) in self.task_files() {
            for l in Card::from_bytes(&n, &d).patrol(&c, p) {
                o.extend_from_slice(&l);
                o.push(b'\n');
            }
        }
        o
    }

    /// #377 B: "#N 行動 #j 等 on:KEY：text" for each open action waiting for an on: event no other open action names
    /// (whoever will send it writes kit event on KEY there); key: only that one, a line when nobody names it
    pub fn on_nobody(&self, key: Option<&[u8]>) -> Vec<B> {
        self.on_alone(key).into_iter().map(|w| [b"#", &w.id[..], format!(" 行動 #{} 等 on:", w.j).as_bytes(), &w.key, "：".as_bytes(), &w.text].concat()).collect()
    }
    /// on_nobody's actions
    pub fn on_alone(&self, key: Option<&[u8]>) -> Vec<card::OnWait> {
        let (mut w, mut t, mut r) = (Vec::new(), Vec::new(), Vec::new());
        for (n, d) in self.task_files() {
            let (a, b) = Card::from_bytes(&n, &d).on_waits();
            w.extend(a);
            t.extend(b);
            // (#492 action 355) a live every on:<key> rule: something outside the cards (a wake script) sends that event
            r.extend(crate::task_w::every::rules_of(&d).into_iter().filter(|x| x.stop.is_none()).filter_map(|x| x.spec.strip_prefix(b"on:").map(<[u8]>::to_vec)));
        }
        w.into_iter()
            .filter(|w| key.is_none_or(|y| y == w.key.as_slice()) && !r.contains(&w.key) && !t.iter().any(|x| x.windows(w.key.len()).any(|s| s == w.key.as_slice())))
            .collect()
    }

    /// (#365 action 10) the open cards' done actions whose question (ask:K) no open action waits for any more: (card, J, K, whom)
    pub fn ask_left(&self) -> Vec<(B, usize, B, (B, B))> {
        let (mut d, mut o) = (Vec::new(), Vec::new());
        for (n, x) in self.task_files() {
            let (a, b) = Card::from_bytes(&n, &x).ask_waits();
            d.extend(a.into_iter().map(|(j, k, w)| (n.clone(), j, k, w)));
            o.extend(b);
        }
        d.into_iter().filter(|x| !o.contains(&x.2)).collect()
    }

    /// (#492 action 17) Card::ask_open of every card: (card, J, K, since, whose)
    pub fn ask_open(&self) -> Vec<(B, usize, B, f64, (B, B))> {
        self.task_files().into_iter().flat_map(|(n, d)| Card::from_bytes(&n, &d).ask_open().into_iter().map(move |(j, k, t, w)| (n.clone(), j, k, t, w))).collect()
    }

    /// (#365 action 6) Card::jay_waits of every card: (card, J, whom)
    pub fn jay_waits(&self) -> Vec<(B, usize, f64, (B, B))> {
        self.task_files().into_iter().flat_map(|(n, d)| Card::from_bytes(&n, &d).jay_waits().into_iter().map(move |(j, t, w)| (n.clone(), j, t, w))).collect()
    }

    /// (#274) the keys of every card's open waits KD:<key> beginning with PRE, each once
    pub fn open_waits(&self, kd: &[u8], pre: &[u8]) -> Vec<B> {
        let mut v: Vec<B> = self.task_files().into_iter().flat_map(|(n, d)| Card::from_bytes(&n, &d).open_waits(kd, pre)).collect();
        v.sort();
        v.dedup();
        v
    }

    /// (#371) Card::no_design of every card: (card, whom)
    pub fn no_design(&self) -> Vec<(B, (B, B))> {
        self.task_files().into_iter().filter_map(|(n, d)| Card::from_bytes(&n, &d).no_design().map(|w| (n, w))).collect()
    }

    /// (#300 action 4) Card::open_acts of every card: (card, J, whom, waiting, when it last moved)
    pub fn open_acts(&self) -> Vec<(B, usize, (B, B), bool, f64)> {
        let c = self.ctx();
        self.task_files().into_iter().flat_map(|(n, d)| Card::from_bytes(&n, &d).open_acts(&c).into_iter().map(move |(j, w, wt, t)| (n.clone(), j, w, wt, t))).collect()
    }

    /// TASK_AWK's autodone over every card (kit office patrol, #259): "id US proof" lines.
    pub fn task_autodone(&self) -> B {
        let c = self.ctx();
        let mut o = B::new();
        for (n, d) in self.task_files() {
            if let Some(l) = Card::from_bytes(&n, &d).autodone(&c) {
                o.extend_from_slice(&l);
                o.push(b'\n');
            }
        }
        o
    }

    /// Card::closeup over every card (kit office patrol, #150 action 22): "id US whom" lines.
    pub fn task_closeup(&self) -> B {
        let c = self.ctx();
        let mut o = B::new();
        for (n, d) in self.task_files() {
            if let Some(l) = Card::from_bytes(&n, &d).closeup(&c) {
                o.extend_from_slice(&l);
                o.push(b'\n');
            }
        }
        o
    }

    /// kit task show N --json (N: the card's number, as task_n made it); none: no such card.
    pub fn task_show(&self, n: &[u8]) -> Option<B> {
        let p = self.task_dir().join(format!("{}.tsv", String::from_utf8_lossy(n)));
        let d = crate::nf::read(p).ok().filter(|d| !d.is_empty())?;
        let shh = sh::Sh::new(self.conf.clone());
        let d = shh.moved(d);
        let mut c = self.ctx();
        c.mach = shh.this_machine();
        for e in crate::nf::read_dir(self.conf.join("tabs")).into_iter().flatten().flatten() {
            let t = e.file_name().into_encoded_bytes();
            let a = shh.tab_get(&t, b"agent");
            if !t.starts_with(b".") && !a.is_empty() {
                c.tab_agent.insert(t, a);
            }
        }
        // (#731) another machine's tab (win-build/t18): the agent the patrol last saw there (tabs/.far)
        for (t, a, _) in shh.far() {
            c.tab_agent.entry(t).or_insert(a);
        }
        // (#731) the agents named on it: their own channel (merged-away: where it went), its parent, their title
        let (mv, pa) = (sh::chan_moves(&self.conf), crate::office::chan_parents(self));
        let mut ck = crate::check::Ck::from_env();
        let mut names: Vec<B> = c.tab_agent.values().cloned().collect();
        for l in d.split(|&b| b == b'\n') {
            let f: Vec<&[u8]> = l.split(|&b| b == b'\t').collect();
            for x in [f.get(2), f.get(5)].into_iter().flatten() {
                names.extend(x.split(|&b| b == b',' || b == b' ').filter(|w| !w.is_empty() && !w.contains(&b'/')).map(|w| w.to_vec()));
            }
        }
        names.sort();
        names.dedup();
        for a in names {
            let Ok(Some(f)) = ck.find_item(b"agent", &a) else { continue };
            let fm = crate::agents::fm_of(&f).0;
            let one = |k: &[u8]| crate::agents::fm_val(&fm, k).into_iter().find(|v| !v.is_empty()).unwrap_or_default();
            let ch = one(b"channels");
            let ch = mv.get(&ch).cloned().unwrap_or(ch);
            let p = pa.get(&ch).cloned().unwrap_or_default();
            c.agent_def.insert(a, (ch, p, one(b"title")));
        }
        Some(Card::from_bytes(n, &d).render(&c, Mode::Show).unwrap_or_default())
    }

    /// pend_prune: the questions whose agent is gone (or with no question) taken out, as unix/kit does before its list.
    pub fn pend_prune(self) -> Kit {
        let d = self.pend_dir();
        let items = pending::read_all(&d);
        for x in pending::ids(&d) {
            if !items.iter().any(|p| p.id == x) {
                let _ = crate::nf::remove_file(d.join(sh::p(&x)));
            }
        }
        self
    }

    /// pend_json: a line a question that waits (kit status --json's pending has them too).
    pub fn pending_lines(&self) -> B {
        let items = pending::read_all(&self.pend_dir());
        pending::json(&items, &pending::cards_index(&self.task_files()))
    }

    /// kit pending: the list for people (unix/kit took out the ones whose agent is gone first, pend_prune).
    pub fn pending_text(&self) -> B {
        let items = pending::read_all(&self.pend_dir());
        let any = !pending::ids(&self.pend_dir()).is_empty();
        pending::text(&items, &pending::cards_index(&self.task_files()), self.now, any)
    }

    /// kit pending --json [--id ID] (what waits now; the answers of the last day, ID: to that question only).
    pub fn pending_json(&self, id: Option<&[u8]>) -> B {
        let lines = self.pending_lines();
        let log = crate::nf::read(self.conf.join("decisions.log")).unwrap_or_default();
        let mut o = B::new();
        o.extend_from_slice(b"{\"pending\": [");
        for (i, l) in lines.split(|&c| c == b'\n').filter(|l| !l.is_empty()).enumerate() {
            if i > 0 {
                o.extend_from_slice(b", ");
            }
            o.extend_from_slice(l);
        }
        o.extend_from_slice(b"], \"answered\": [");
        o.extend_from_slice(&pending::answered(&log, self.now, id));
        o.extend_from_slice(b"]}\n");
        o
    }
}

/// --since 2h: now less that many seconds (minutes m, hours h, days d), as kit task list works it out.
pub fn since_arg(now: f64, s: &str) -> Option<String> {
    let (n, u) = s.split_at(s.len().checked_sub(1)?);
    if n.is_empty() || !n.starts_with(|c: char| ('1'..='9').contains(&c)) || !n.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let x: i64 = n.parse().ok()?;
    let k = match u {
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        _ => return None,
    };
    Some(((now as i64) - x * k).to_string())
}
