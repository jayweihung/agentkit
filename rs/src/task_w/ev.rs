//! kit event (#291 step 4): unix/kit's cmd_event and what it leans on (event_card, event_close, event_wake, on_waits), the
//! same lines in events.tsv and on the cards, the same hc messages (task_wake1 in their tier, #305), the same words.
//! What it runs as unix/kit does, a kit of its own: kit task act N K done (a commit's Action: K, CI green), kit office say.

use super::*;

const USE: &str = "用法：kit event ci|scratch|pr|deploy|review|ask|on|act <鍵> <結果> [--note \"說明\"] [--task 編號] [--channel 頻道] [--pr 號碼] [--covers sha,sha] [--action 行動,行動] [--tell 格子,格子] [--into sha] [--repo 名字] [--by 帳號] [--json]";
/// the action kit gives the supervisor on a card it opened for a red
const EVENT_AUTO_ACT: &str = "看誰該修、派下去（CI 紅沒人在等）";

/// what cmd_event reads from its caller (bash: the variables of the subshell it runs in, else the environment)
#[derive(Default, Clone)]
pub(super) struct Opt {
    prog: bool,
    pub(super) card_only: bool,
    card: B,
    acts: B,
    from: B,
    sub: bool,
    /// typed (kit event …), not called by another part of kit
    typed: bool,
    /// a review: the cell that said it, (tab, agent); a word sent by hc is written on the card by the one it was sent to (#1150)
    who: Option<(B, B)>,
    /// (#1149) a review said on CARD to these cells (tabs), whole: the wake for the same verdict is told as they work, not a second turn
    told: Vec<B>,
}
/// Opt of ENVS, else of the environment
pub(super) fn opt(envs: &[(&str, &[u8])]) -> Opt {
    let g = |k: &str| envs.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_vec()).unwrap_or_else(|| env(k));
    Opt { card_only: false, prog: !g("KIT_EVENT_PROG").is_empty(), card: g("KIT_EVENT_CARD"), acts: g("KIT_EVENT_ACTS"), from: g("KIT_EVENT_FROM"), sub: !g("KIT_EVENT_SUB").is_empty(), typed: false, who: None, told: Vec::new() }
}

impl Opt {
    pub(super) fn said_by(self, who: (B, B)) -> Opt {
        Opt { who: Some(who), ..self }
    }
    pub(super) fn told(self, told: Vec<B>) -> Opt {
        Opt { told, ..self }
    }
}

/// kit event ARGS : unix/kit's cmd_event; 3: not done here (unix/kit does it)
pub fn event_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = args.iter().any(|a| a == b"--json");
    crate::sh::json_out(r.json);
    match r.event_cmd(args, &Opt { typed: true, ..opt(&[]) }) {
        Ok(()) => 0,
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(c, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            if r.json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            1
        }
    }
}

/// one action an event meets: card, action, agent, tab, its text, the card's channel
struct Hit {
    id: B,
    j: i64,
    ag: B,
    t: B,
    x: B,
    ch: B,
    ready: bool, // its --after ones done: woken now (else the event is only kept)
}

/// act_list TEXT : its action numbers (1 to 4 digits; , # blanks between), each once, comma-joined, the first 10; false: a word
/// that is not one, or more than 10
fn act_list(t: &[u8]) -> (B, bool) {
    let (mut o, mut bad, mut seen, mut c) = (B::new(), false, Vec::<i64>::new(), 0);
    for w in t.split(|&c| matches!(c, b',' | b'#' | b'\r' | b'\t' | b' ' | b'\n')).filter(|w| !w.is_empty()) {
        if !digits(w) || w.len() > 4 || n10(w) < 1 {
            bad = true;
            continue;
        }
        let k = n10(w);
        if seen.contains(&k) {
            continue;
        }
        seen.push(k);
        c += 1;
        if c > 10 {
            bad = true;
        } else {
            if !o.is_empty() {
                o.push(b',');
            }
            o.extend_from_slice(&n(k));
        }
    }
    (o, !bad)
}

/// commit_trail SHA : (CT, CA) its Task: trailer (a number), its Action: numbers (the good ones); git here (not known: empty)
fn commit_trail(sha: &[u8]) -> (B, B) {
    let tr = |k: &str| cmd_out("git", &["log", "-1", &format!("--format=%(trailers:key={k},valueonly)"), &s(sha), "--"]).unwrap_or_default();
    let t = tr("Task");
    let ct = lines(&t).map(|l| l.iter().filter(|&&c| c != b' ' && c != b'\r').copied().collect::<B>()).find(|l| digits(l) && l.len() <= 9).unwrap_or_default();
    (ct, act_list(&tr("Action")).0)
}

/// (#308) a cell's address as kit takes it from git or another machine: <machine>/<tab>, or a tab's name
fn cell_ok(x: &[u8]) -> bool {
    far_tab(x) || (!x.is_empty() && x.len() <= 64 && x[0].is_ascii_alphanumeric() && x.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
}

/// (#308) commit_cells SHA : the cells that pushed it, git here: its Herdr: <machine>/<tab> lines, the CI git's refs/by/<sha>/<tab>
/// (a Mac's push hook: a tab there), refs/by-s/<sha>/<tab> (another Mac's) and refs/by-h/<sha>/<tab> (home's: home/<tab>, app-ci 351).
/// (#961) Which Mac: this machine's office.conf refs-by=<machine>, refs-by-s=<machine>; none: by's as it is (the cards were on that
/// Mac), by-s's left out
fn commit_cells(sh: &crate::sh::Sh, sha: &[u8]) -> Vec<B> {
    let mut o: Vec<B> = Vec::new();
    let tr = cmd_out("git", &["log", "-1", "--format=%(trailers:key=Herdr,valueonly)", &s(sha), "--"]).unwrap_or_default();
    o.extend(lines(&tr).map(|l| l.iter().filter(|&&c| c != b' ' && c != b'\r').copied().collect::<B>()).filter(|l| far_tab(l)));
    let full = cmd_out("git", &["rev-parse", "--verify", "-q", &format!("{}^{{commit}}", s(sha))]).unwrap_or_default();
    let full: B = full.iter().filter(|c| !c.is_ascii_whitespace()).copied().collect();
    if full.len() == 40 && full.iter().all(u8::is_ascii_hexdigit) {
        let f = s(&full);
        let rs = cmd_out("git", &["for-each-ref", "--format=%(refname)", &format!("refs/by/{f}/"), &format!("refs/by-s/{f}/"), &format!("refs/by-h/{f}/")]).unwrap_or_default();
        let by = [("by", sh.office_get("refs-by")), ("by-s", sh.office_get("refs-by-s")), ("by-h", b"home".to_vec())];
        for l in lines(&rs) {
            for (k, m) in &by {
                let Some(t) = l.strip_prefix(format!("refs/{k}/{f}/").as_bytes()).filter(|t| cell_ok(t) && !t.contains(&b'/')) else { continue };
                if !m.is_empty() {
                    o.push(bb!(m, "/", t));
                } else if *k == "by" {
                    o.push(t.to_vec());
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    o.retain(|x| seen.insert(x.clone()));
    o
}

/// sed 's/.*[Tt]ask: *\([0-9][0-9]*\).*/\1/p' | head -n 1 : the last "Task: N" of the first line that has one
fn task_in(note: &[u8]) -> B {
    for l in note.split(|&c| c == b'\n') {
        for p in (0..l.len()).rev() {
            if !matches!(l[p], b'T' | b't') || !l[p + 1..].starts_with(b"ask:") {
                continue;
            }
            let mut q = p + 5;
            while l.get(q) == Some(&b' ') {
                q += 1;
            }
            let e = q + l[q..].iter().take_while(|c| c.is_ascii_digit()).count();
            if e > q {
                return l[q..e].to_vec();
            }
        }
    }
    B::new()
}

/// grep -oE '(^|[^A-Za-z0-9_/-])([a-z0-9][a-z0-9_-]*/)?t[0-9][0-9a-z]*' | sed -E 's/^[^a-z0-9]//' : the cells a note names (t2, home/t2)
fn cells_in(x: &[u8]) -> Vec<B> {
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'/' || c == b'-';
    let lw = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    let mut o = Vec::new();
    for l in x.split(|&c| c == b'\n') {
        // the body at Q: its end, the longer of with and without the <machine>/ in front
        let tt = |q: usize| (l.get(q) == Some(&b't') && l.get(q + 1).is_some_and(u8::is_ascii_digit)).then(|| q + 2 + l[q + 2..].iter().take_while(|&&c| lw(c)).count());
        let body = |q: usize| {
            let pre = l.get(q).is_some_and(|&c| lw(c)).then(|| q + 1 + l[q + 1..].iter().take_while(|&&c| lw(c) || c == b'_' || c == b'-').count()).filter(|&e| l.get(e) == Some(&b'/')).and_then(|e| tt(e + 1));
            pre.or_else(|| tt(q))
        };
        let mut i = 0;
        while i < l.len() {
            // at the line's start (^), else after a character not of a name (taken by the match, cut off by sed)
            let m = if i == 0 { body(0).map(|e| (0, e)) } else { None }.or_else(|| (!word(l[i])).then(|| body(i + 1).map(|e| (i + 1, e))).flatten());
            match m {
                Some((s0, e)) => {
                    o.push(l[s0..e].to_vec());
                    i = e;
                }
                None => i += 1,
            }
        }
    }
    o
}

/// the card files have a done line or state done, as task_cards reads them (more than one: those left out)
pub(super) fn card_done(d: &[u8]) -> bool {
    let mut dn = false;
    for l in lines(d) {
        let (f, ok) = fields(l);
        if ok && (f[1] == b"done" || (f[1] == b"set" && fd(&f, 5) == b"state")) {
            dn = f[1] == b"done" || f[4] == b"done";
        }
    }
    dn
}

/// a key X KIND waits for, met by Y (ci, scratch: either one a prefix of the other; review: awk::sha_hit)
fn key_is(kd: &[u8], x: &[u8], y: &[u8]) -> bool {
    if matches!(kd, b"ci" | b"scratch" | b"review") {
        crate::awk::sha_hit(kd, x, y)
    } else {
        x == y
    }
}

fn first7(x: &[u8]) -> &[u8] {
    &x[..x.len().min(7)]
}
/// (#274) a ci:pr/ key for people: its sha's first 7
pub(super) fn pr_short(k: &[u8]) -> B {
    k.iter().rposition(|&c| c == b'@').map_or_else(|| k.to_vec(), |a| bb!(&k[..=a], first7(&k[a + 1..])))
}

impl<'a> Run<'a> {
    /// task_ids with their bytes, newest first
    fn cards(&self) -> Vec<(B, B)> {
        crate::Kit { conf: self.sh.conf.clone(), now: 0.0 }.task_files()
    }
    /// kit event ARGS run here as in a subshell (quiet, its words not kept)
    pub(super) fn event_run(&self, args: &[&[u8]], o: &Opt) -> bool {
        let a: Vec<B> = args.iter().map(|x| x.to_vec()).collect();
        let sh = self.sh.clone(); // (bash's subshell: hc_has asked again after it)
        let mut r = Run::new(&sh, true, true);
        r.event_cmd(&a, o).is_ok()
    }

    /// the actions not done that wait for KIND:KEY, every card (task_list event), newest card first
    fn ev_list(&self, kd: &[u8], key: &[u8]) -> Vec<Hit> {
        let fs = self.cards();
        let many = fs.len() > 1;
        let mut o = Vec::new();
        for (id, d) in &fs {
            if many && card_done(d) {
                continue;
            }
            let c = Card::from_bytes(id, d);
            let ch = c.tabs().map(|t| t.0).unwrap_or_default();
            for (j, ag, t, x, ready) in c.event_acts(kd, key) {
                o.push(Hit { id: id.clone(), j: j as i64, ag, t, x, ch: ch.clone(), ready });
            }
        }
        o
    }

    /// (#1150) the actions on other cards that wait for the review of K: 「t3（#4 行動 1）」 each
    pub(super) fn review_elsewhere(&self, k: &[u8]) -> Vec<B> {
        let who = |h: &Hit| if !h.ag.is_empty() { h.ag.clone() } else if !h.t.is_empty() { h.t.clone() } else { "你".into() };
        self.ev_list(b"review", k).iter().filter(|h| h.id != self.tn).map(|h| bb!(who(h), "（#", h.id, " 行動 ", n(h.j), "）")).collect()
    }

    /// on_waits : the on:<name> waits not met on cards not done, "name（#N 行動 k）" 、 between, newest cards first, 10 at most
    fn on_waits(&self, name: &[u8]) -> B {
        let mut o = B::new();
        let mut c = 0;
        for (id, d) in self.cards() {
            let (mut dn, mut k) = (false, 0i64);
            let mut w: std::collections::BTreeMap<i64, B> = Default::default();
            let mut dd: std::collections::HashSet<i64> = Default::default();
            for l in lines(&d) {
                let (f, ok) = fields(l);
                if !ok {
                    continue;
                }
                let p1 = crate::awk::num(pbar(fd(&f, 5), 1)) as i64;
                match f[1] {
                    b"act" => k += 1,
                    b"done" => dn = true,
                    b"set" if fd(&f, 5) == b"state" => dn = f[4] == b"done",
                    b"wait" => {
                        if let Some(x) = f[4].strip_prefix(b"on:") {
                            w.insert(p1, x.to_vec());
                        } else {
                            w.remove(&p1);
                        }
                    }
                    b"met" => {
                        w.remove(&p1);
                    }
                    b"actdone" => {
                        dd.insert(crate::awk::num(fd(&f, 5)) as i64);
                    }
                    _ => {}
                }
            }
            if dn {
                continue;
            }
            for j in 1..=k {
                if let Some(x) = w.get(&j).filter(|x| !dd.contains(&j) && alike(x, name)) {
                    c += 1;
                    // (#377-14) a few is a hint; a long list of near names helped no one
                    if c <= 3 {
                        o.extend_from_slice(&bb!(if c > 1 { "、" } else { "" }, x, "（#", id, " 行動 ", n(j), "）"));
                    }
                }
            }
        }
        if c > 3 {
            o.extend_from_slice(&bb!("…共 ", n(c as i64), " 個"));
        }
        o
    }

    /// event_card KIND KEY TASK NOTE : the card an event no action waited for is about: TASK, else the "Task: N" in NOTE, else the
    /// newest card that ever waited for KIND:KEY or was opened for it, else the newest whose action not done names the commit or PR PN
    fn event_card(&self, kd: &[u8], key: &[u8], tk: &[u8], note: &[u8], pn: &[u8]) -> Option<B> {
        for c in [tk.to_vec(), task_in(note)] {
            if !digits(&c) || c.len() > 9 {
                continue;
            }
            let c = n(n10(&c));
            if std::fs::metadata(self.td.join(format!("{}.tsv", s(&c)))).is_ok_and(|m| m.len() > 0) {
                return Some(c);
            }
        }
        let p = bb!(kd, ":");
        for (id, d) in self.cards() {
            let hit = lines(&d).any(|l| {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                (fd(&f, 1) == b"wait" || (fd(&f, 1) == b"set" && fd(&f, 5) == b"event")) && fd(&f, 4).starts_with(&p) && key_is(kd, &fd(&f, 4)[p.len()..], key)
            });
            if hit {
                return Some(id);
            }
        }
        if !matches!(kd, b"ci" | b"scratch" | b"pr" | b"deploy") || !env("KIT_RS_AS_BASH").is_empty() {
            return None;
        }
        // (#365 action 11) #N in an action is the PR only where no card here has that number
        let w = if matches!(kd, b"pr" | b"deploy") { key } else if !pn.is_empty() { pn } else { note.strip_prefix(b"#").map_or(&b""[..], |r| &r[..r.iter().take_while(|c| c.is_ascii_digit()).count()]) };
        let w = if digits(w) && !self.td.join(format!("{}.tsv", s(w))).is_file() { w } else { b"" };
        let sha = if matches!(kd, b"ci" | b"scratch") { key } else { b"" };
        crate::Kit::from_env().task_files().iter().find(|(id, d)| Card::from_bytes(id, d).names(w, sha)).map(|x| x.0.clone())
    }

    /// event_close : this card, opened for an event (its set "kind:key" event lines), not done: its PR merged or deployed, or its
    /// CI green after it opened (events.tsv), and no open action but EVENT_AUTO_ACT: done, the proof「PR #N merged 21:12（自動收）」
    pub(super) fn event_close(&mut self) -> R<Option<B>> {
        let ev = self.td.join("events.tsv");
        if !ev.is_file() {
            return Ok(None);
        }
        let d = self.data();
        let (mut t0, mut dn, mut ks) = (0.0f64, false, Vec::<B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"new" {
                t0 = crate::awk::num(f[0]);
            } else if f[1] == b"done" {
                dn = true;
            } else if f[1] == b"set" && fd(&f, 5) == b"state" {
                dn = f[4] == b"done";
            } else if f[1] == b"set" && fd(&f, 5) == b"event" && !ks.contains(&f[4].to_vec()) {
                ks.push(f[4].to_vec());
            }
        }
        // shortcut: awk's for (k in K) order is its own; here the order they were set (a card has one or two keys)
        let (mut pm, mut cm): (Vec<(B, B)>, Vec<(B, B)>) = (Vec::new(), Vec::new());
        let e = crate::nf::read(&ev).unwrap_or_default();
        for l in lines(&e) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            for k in &ks {
                let p = k.iter().position(|&c| c == b':');
                let (kd, y) = match p {
                    Some(p) => (&k[..p], &k[p + 1..]),
                    None => (&k[..0], &k[..]),
                };
                if matches!(kd, b"pr" | b"deploy") && fd(&f, 1) == kd && fd(&f, 2) == y && matches!(fd(&f, 3), b"merged" | b"deployed") {
                    if !pm.iter().any(|(a, _)| a == y) {
                        pm.push((y.to_vec(), bb!(fd(&f, 3), " ", fd(&f, 0))));
                    }
                } else if matches!(kd, b"ci" | b"scratch") && fd(&f, 1) == kd && crate::awk::num(fd(&f, 0)) >= t0 && key_is(kd, fd(&f, 2), y) && matches!(fd(&f, 3), b"ok" | b"fail") {
                    let v = bb!(fd(&f, 3), " ", fd(&f, 0));
                    match cm.iter_mut().find(|(a, _)| a == y) {
                        Some(x) => x.1 = v,
                        None => cm.push((y.to_vec(), v)),
                    }
                }
            }
        }
        if dn || !super::every::live(&d).is_empty() {
            return Ok(None);
        }
        let x = if let Some((y, v)) = pm.first() {
            bb!("PR #", y, " ", v)
        } else if let Some((y, v)) = cm.iter().find(|(_, v)| v.starts_with(b"ok ")) {
            bb!("CI ", first7(y), " 綠 ", &v[3..])
        } else {
            return Ok(None);
        };
        let open = self.task_open();
        if open.iter().any(|(_, _, _, t)| t != EVENT_AUTO_ACT.as_bytes()) {
            return Ok(None);
        }
        let sp = x.iter().rposition(|&c| c == b' ').unwrap_or(0);
        let ecp = bb!(&x[..sp], " ", wait_hm(&x[sp + 1..]), "（自動收）");
        for (k, ..) in open {
            self.add(b"actdone", EVENT_AUTO_ACT.as_bytes(), &n(k), None, &ecp)?;
        }
        self.add(b"done", "自動收".as_bytes(), b"", None, &ecp)?;
        Ok(Some(ecp))
    }

    /// event_wake : an event no action waited for, its notice on this card: who took the card, and a pr event's cells its note
    /// names, told what came and what to do; once a key and cell in 2 hours; not a green CI
    #[allow(clippy::too_many_arguments)]
    fn event_wake(&mut self, note: &[u8], kd: &[u8], rs: &[u8], wkey: &[u8], dk: &[u8], w: &[u8], et: &'static str) -> R<()> {
        if matches!(kd, b"ci" | b"scratch") && rs == b"ok" {
            return Ok(());
        }
        let d = self.data();
        let p = bb!(kd, ":");
        let (mut wt, mut dd) = (std::collections::HashSet::<i64>::new(), std::collections::HashSet::<i64>::new());
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f.len() < 6 || !digits(f[0]) {
                continue;
            }
            let p1 = crate::awk::num(pbar(f[5], 1)) as i64;
            if f[1] == b"actdone" {
                dd.insert(p1);
            }
            if f[1] == b"wait" && f[4].starts_with(&p) && key_is(kd, &f[4][p.len()..], wkey) {
                wt.insert(p1);
            }
        }
        // an action that waited for it is done already: late, kept only (a red after it: news, still told)
        if let Some(x) = (1..=9999).find(|j| wt.contains(j) && dd.contains(j)) {
            if rs != b"fail" {
                if !self.json {
                    self.say(bb!("  行動 #", n(x), " 等的就是它，已經做完了：只記下來，不叫醒"));
                }
                return Ok(());
            }
        }
        // (#693: of those with nothing on the card for a day 3 of 42 had any use of it, of the others 58%) the ones still at it
        let ch = self.tabs().0;
        let mut ts = self.card().at_it(self.sh.now());
        if kd == b"pr" {
            ts.extend(cells_in(note).into_iter().map(|c| (B::new(), c)));
        }
        // (#1149) a review asked for here: news to the cell that asked, not to those on the card (12/18-25: 31 of 56 such wakes were
        // another cell's), and none when the reviewer just told it this verdict (the other 25)
        if let Some(x) = if kd == b"review" { self.review_askers(wkey, rs, note) } else { None } {
            ts = x;
        }
        // (the one that wrote it down, when another said it: it has read it)
        let mut seen = bb!(" ", self.htab, " ", self.sh.here_tab().0, " ");
        for (t, ag) in ts {
            if t.is_empty() && ag.is_empty() {
                continue;
            }
            let t = if t.is_empty() {
                match self.sh.agent_tab_in(&ag, &ch) {
                    Some(t) => t,
                    None => continue,
                }
            } else {
                t
            };
            if has(&seen, &bb!(" ", t, " ")) {
                continue;
            }
            seen.extend_from_slice(&bb!(t, " "));
            let who = if ag.is_empty() { &t } else { &ag };
            let nt = bb!("叫醒 ", who, "：", kd, " ", dk, " ", w, " 沒有行動在等");
            let now = self.sh.now() as f64;
            let dt = self.data();
            if lines(&dt).any(|l| {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                fd(&f, 1) == b"notice" && fd(&f, 4) == nt.as_slice() && now - crate::awk::num(fd(&f, 0)) < 7200.0
            }) {
                continue;
            }
            let tag = self.tag(&ch);
            let msg = bb!(tag, " 事件：", kd, " ", dk, " ", w, if note.is_empty() { B::new() } else { bb!("（", note, "）") }, "，卡上沒有行動在等它。看要做什麼：輪到你的就做，要等就 kit task act ", self.tn, " \"…\" --wait ", kd, ":", wkey, "，要別格做就 kit task act ", self.tn, " \"…\" --agent <格>，不用做了就收卡");
            let key = bb!("task:", self.tn, ":event:", kd, ":", wkey, ":none");
            // (#1149) merged, or a thing done, that no action waits for: of 304 such wakes in 5 days 253 did nothing; told as it works (a note that asks for something: sent)
            self.tier = if (kd == b"pr" && rs == b"merged") || (kd == b"on" && rs == b"done" && !wants(note)) { LATER } else { et };
            let r = self.wake1(&ag, &t, &nt, &msg, &key);
            self.tier = "";
            r?;
            if !self.json {
                let x = if self.wlater { bb!("（", self.wtab, " 工作時順便看到）") } else if self.wok { bb!("（送給 ", self.wtab, "）") } else { "（沒送到）".into() };
                self.say(bb!("  叫醒 ", who, x));
            }
        }
        Ok(())
    }

    /// (#1149) who asked for the review of K on this card, (tab, agent) each: the writers of the actions that name K, given to another
    /// cell, that ask for a review or are the reviewer's (here_tab: who gave the verdict RS, in the words NOTE). None: no one did.
    /// (#1556) A program asked (the CI, as home/<user>): on 要改, the cell waiting for the CI of K, which will not run now.
    /// Left out: those the reviewer itself told this verdict in the last 5 minutes (another cell's words, or its 「K 開始看」, are not it)
    fn review_askers(&self, k: &[u8], rs: &[u8], note: &[u8]) -> Option<Vec<(B, B)>> {
        let k = k.to_ascii_lowercase();
        let names = |x: &[u8]| x.split(|c| !c.is_ascii_alphanumeric()).any(|w| w.len() >= 7 && w.iter().all(u8::is_ascii_hexdigit) && k.starts_with(&w.to_ascii_lowercase()));
        let me = self.sh.addr_here(&self.htab);
        let d = self.data();
        let v: Vec<Vec<&[u8]>> = lines(&d).map(|l| l.split(|&c| c == b'\t').collect()).collect();
        let mut o: Vec<(B, B)> = Vec::new();
        for f in v.iter().filter(|f| fd(f, 1) == b"act" && names(fd(f, 4))) {
            let (x, to) = ((fd(f, 3).to_vec(), fd(f, 2).to_vec()), pbar(fd(f, 5), 2));
            if x.0.is_empty() || to.is_empty() || self.owns(to, &self.sh.addr_here(&x.0)) || o.contains(&x) {
                continue;
            }
            if super::review_ask(fd(f, 4)) || self.owns(to, &me) || to == self.hagent.as_slice() {
                o.push(x);
            }
        }
        if o.is_empty() {
            return None;
        }
        if rs == b"fail" {
            if let Some(w) = self.ci_waiter(&k, &self.task_open()) {
                let w = if crate::card::is_tab(&w) { (w, B::new()) } else { (B::new(), w) };
                let n = o.len();
                o.retain(|x| !x.1.is_empty() || crate::card::is_tab(&x.0));
                if o.len() < n && !o.contains(&w) {
                    o.push(w);
                }
            }
        }
        let since = (self.sh.now() - 300) as f64;
        let same = |x: &[u8]| match rs {
            b"ok" => super::explicit_ok(x, &k) || super::head_is(x, &k, "給過"),
            _ => super::explicit_fail(x, &k) || super::head_is(x, &k, "要改"),
        };
        o.retain(|(t, _)| {
            !v.iter().any(|f| {
                matches!(fd(f, 1), b"reply" | b"fyi") && fd(f, 5) == t.as_slice() && !me.is_empty() && self.sh.addr_here(fd(f, 3)) == me
                    && crate::awk::num(fd(f, 0)) >= since && ((!note.is_empty() && super::office_cut(fd(f, 4), 200) == note.strip_prefix(super::TAKEN_BACK.as_bytes()).unwrap_or(note)) || same(fd(f, 4)))
            })
        });
        Some(o)
    }

    /// (#308) does OWNER (an action's: its agent, else who wrote it) name CELL (an address here, addr_here'd): the same address,
    /// the tab OWNER moved to, or CELL's tab here bound to that agent
    pub(super) fn owns(&self, owner: &[u8], cell: &[u8]) -> bool {
        let o = self.sh.addr_here(owner);
        !o.is_empty() && (o == cell || self.sh.now_tab(&o) == cell || (!far_tab(cell) && self.sh.tab_get(cell, b"agent") == o))
    }

    /// (#308 action 3) merge_hint KIND RESULT KEY CARD CELLS WOKE : a commit or PR merged or live; each cell that pushed it with
    /// actions on CARD (not done) it owns, not waiting for anything, not woken by this event (WOKE) nor ever waiting for it: told to mark
    /// them (kit task act N K done), each action once a day a cell (the notice on the card says which); nothing marked here
    fn merge_hint(&mut self, kd: &[u8], rs: &[u8], wkey: &[u8], card: &[u8], cells: &[B], woke: &[(B, i64)]) -> R<()> {
        self.tn = card.to_vec();
        self.tf = self.td.join(format!("{}.tsv", s(card)));
        if card_done(&self.data()) {
            return Ok(());
        }
        let (word, what) = match kd {
            b"ci" => ("已上線", first7(wkey).to_vec()),
            _ if rs == b"merged" => ("已合併", bb!("PR #", wkey)),
            _ => ("已上線", bb!("PR #", wkey)),
        };
        let open = self.task_open();
        let ch = self.chan();
        // the actions that ever waited for this event (pr N and deploy N: one PR): told when it came, not again
        let mut waited: Vec<i64> = Vec::new();
        for l in lines(&self.data()) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if fd(&f, 1) != b"wait" {
                continue;
            }
            let w = fd(&f, 4);
            let p = w.iter().position(|&c| c == b':').unwrap_or(0);
            let (wk, wy) = (&w[..p], &w[(p + 1).min(w.len())..]);
            if (wk == kd || (matches!(kd, b"pr" | b"deploy") && matches!(wk, b"pr" | b"deploy"))) && key_is(kd, wy, wkey) {
                waited.extend(k0(pbar(fd(&f, 5), 1)));
            }
        }
        let mut seen: Vec<B> = Vec::new();
        for c0 in cells {
            let c = self.sh.addr_here(c0);
            if c.is_empty() || seen.contains(&c) {
                continue;
            }
            seen.push(c.clone());
            // told of it in the last day: a notice 「提示 <cell> 標行動：#K、#J（…）」
            let pre = bb!("提示 ", c, " 標行動：");
            let now = self.sh.now() as f64;
            let mut told: Vec<i64> = Vec::new();
            for l in lines(&self.data()) {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                if fd(&f, 1) != b"notice" || now - crate::awk::num(fd(&f, 0)) >= 86400.0 {
                    continue;
                }
                let Some(r) = fd(&f, 4).strip_prefix(pre.as_slice()) else { continue };
                let r = &r[..r.windows(3).position(|w| w == "（".as_bytes()).unwrap_or(r.len())];
                told.extend(r.split(|c| !c.is_ascii_digit()).filter(|w| !w.is_empty() && w.len() <= 4).map(n10));
            }
            let ks: Vec<&(i64, B, B, B)> = open.iter().filter(|(k, ow, w, _)| w.is_empty() && !told.contains(k) && !waited.contains(k) && !woke.iter().any(|(i, j)| *i == card && j == k) && self.owns(ow, &c)).collect();
            if ks.is_empty() {
                continue;
            }
            let kl: Vec<B> = ks.iter().map(|x| bb!("#", n(x.0))).collect();
            let xs: Vec<B> = ks.iter().map(|x| bb!("#", n(x.0), "：", self.brief(&x.3, &n(x.0)))).collect();
            let nt = bb!(pre, kl.join("、".as_bytes()), "（", what, " ", word, "）");
            let how = if ks.len() > 1 { bb!("做完的就 kit task act ", card, " <行動> done --proof '…'") } else { bb!("做完就 kit task act ", card, " ", n(ks[0].0), " done --proof '…'") };
            let msg = bb!(self.tag(&ch), " #", card, " ", word, "（", what, "），你的行動還沒標：", xs.join("；".as_bytes()), "。", how, "（只是提示，沒有幫你標；還要做就照常做）");
            let key = bb!("task:", card, ":hint:", c);
            self.tier = "digest";
            let r = self.wake1(b"", &c, &nt, &msg, &key);
            self.tier = "";
            r?;
            if !self.json {
                let sent = if self.wok { bb!("（送給 ", self.wtab, "）") } else { "（沒送到）".into() };
                self.say(bb!("  提示 ", c, "：任務 #", card, " 行動 ", kl.join("、".as_bytes()), " 還沒標", sent));
            }
        }
        Ok(())
    }

    /// kit event KIND KEY RESULT [--note …] [--task N] [--channel C] [--pr N] [--covers SHA,…] [--action K,…] [--tell CELL,…] [--into SHA] [--repo R] [--by WHO] [--json]:
    /// a line in events.tsv, then each open action waiting for it met (or progress) and woken; none: said where it belongs
    pub(super) fn event_cmd(&mut self, a: &[B], o: &Opt) -> R<()> {
        let u = || die::<()>("usage", USE.into());
        let json = self.json;
        let (mut kd, mut ky, mut rs, mut note, mut tk, mut ec, mut pn, mut cv, mut ac, mut iv) = (B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new());
        let (mut nx, mut np, mut rp, mut by, mut tl) = ("", 0, B::new(), B::new(), B::new());
        for x in a {
            if !nx.is_empty() {
                let v = x.clone();
                match nx {
                    "note" => note = v,
                    "task" => tk = v,
                    "channel" => ec = v,
                    "pr" => pn = v,
                    "covers" => cv = v,
                    "action" => ac = v,
                    "repo" => rp = v,
                    "by" => by = v,
                    "tell" => tl = v,
                    _ => iv = v,
                }
                nx = "";
                continue;
            }
            match x.as_slice() {
                b"--json" => {}
                b"--note" => nx = "note",
                b"--task" => nx = "task",
                b"--channel" => nx = "channel",
                b"--pr" => nx = "pr",
                b"--covers" => nx = "covers",
                b"--action" => nx = "action",
                b"--into" => nx = "into",
                b"--repo" => nx = "repo",
                b"--by" => nx = "by",
                b"--tell" => nx = "tell",
                _ if x.first() == Some(&b'-') => return u(),
                _ => {
                    match np {
                        0 => kd = x.clone(),
                        1 => ky = x.clone(),
                        2 => rs = x.clone(),
                        _ => return u(),
                    }
                    np += 1;
                }
            }
        }
        if !nx.is_empty() || np != 3 {
            return u();
        }
        if !matches!(kd.as_slice(), b"ci" | b"scratch" | b"pr" | b"deploy" | b"review" | b"ask" | b"on" | b"act") {
            return die("usage", bb!("事件的種類只能是 ci、scratch、pr、deploy、review、ask、on、act：", kd));
        }
        // (#1150 action 41) a review typed: nothing of review_rec's own words to it (KIT_EVENT_CARD: "checked on that card") from outside
        let o = &if o.typed && kd == b"review" { Opt { typed: true, ..Opt::default() } } else { o.clone() };
        self.wkind = kd.clone();
        self.wait_key(&ky)?;
        let wkey = self.wkey.clone();
        if kd == b"act" && wkey.starts_with(b"#") {
            return die("usage", "act 事件要寫卡號：<卡>#<行動>".into());
        }
        if !(rs.first().is_some_and(u8::is_ascii_lowercase) && rs.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')) {
            rs.clear();
        }
        if rs.is_empty() || rs.len() > 20 {
            return die("usage", "結果只能有小寫英文字母、數字、_、-，最多 20 個字（例如 ok、fail、merged、answered）".into());
        }
        // (#1150 action 41) a word of neither met the waits all the same, the list not asked
        if kd == b"review" && !matches!(rs.as_slice(), b"ok" | b"fail") {
            return die("usage", bb!("審查的結果只能是 ok（給過）或 fail（要改）：", rs));
        }
        if !note.is_empty() {
            if norm(&note).is_empty() {
                return u();
            }
            // (#693) too long: cut and sent, never the event lost for its words
            note = self.task_text(&note, usize::MAX, false)?.0;
            if note.len() > PEND_MAX {
                note = bb!(office_cut(&note, PEND_MAX - 3), "…");
                self.warn(bb!("--note 最多 ", n(PEND_MAX as i64), " bytes：後面截掉了，事件照送；長的用 kit task say 寫在卡上"));
            }
        }
        if !pn.is_empty() {
            if kd != b"ci" {
                return die("usage", "--pr 只給 ci 事件用".into());
            }
            if pn[0] == b'0' || !digits(&pn) {
                return die("usage", bb!("--pr 只能是 PR 號碼：", pn));
            }
            if pn.len() > 9 {
                return die("usage", bb!("--pr 太長：", pn));
            }
        }
        if !tk.is_empty() {
            if !digits(&tk) {
                return die("usage", bb!("任務編號只能是數字：", tk));
            }
            if tk.len() > 9 {
                return die("usage", bb!("任務編號太長：", tk));
            }
        }
        if !ec.is_empty() && !valid_name(&ec) {
            return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", ec));
        }
        // --repo R: the commit's repo, who waits for ci:next@R woken too (#152 action 54)
        let mut nk = B::new();
        if !rp.is_empty() {
            if kd != b"ci" || wkey.starts_with(b"next@") {
                return die("usage", "--repo 只給 ci <sha> 事件用".into());
            }
            self.wait_key(&bb!("next@", rp))?;
            nk = std::mem::replace(&mut self.wkey, wkey.clone());
        }
        if !tl.is_empty() && !(matches!(kd.as_slice(), b"ci" | b"scratch") && rs == b"ok") {
            return die("usage", "--tell 只給 ci、scratch 的 ok 用（紅的由叫的那邊自己送）".into());
        }
        // --covers: older commits CI did not test alone, in this run (who waits for them: woken by it)
        let (mut cs, mut cw) = (Vec::<B>::new(), B::new());
        if !cv.is_empty() {
            if kd != b"ci" {
                return die("usage", "--covers 只給 ci 事件用".into());
            }
            let bad = || die::<()>("usage", bb!("--covers 要 1 到 50 個 sha（用 , 隔開）：", cv));
            if cv.iter().any(|&c| !(c.is_ascii_hexdigit() || c == b',')) {
                return bad();
            }
            for x in cv.split(|&c| c == b',').filter(|x| !x.is_empty()) {
                self.wait_key(x)?;
                if !cw.is_empty() {
                    cw.extend_from_slice("、".as_bytes());
                }
                cw.extend_from_slice(first7(&self.wkey));
                cs.push(self.wkey.clone());
            }
            if cs.is_empty() || cs.len() > 50 {
                return bad();
            }
            self.wkey = wkey.clone();
        }
        // --into NEW: the branch's commit OLD became NEW (rebased, force-pushed): who waits for OLD waits for NEW (#188)
        let mut ik = B::new();
        if !iv.is_empty() {
            if !(matches!(kd.as_slice(), b"ci" | b"scratch") && rs == b"merged") {
                return die("usage", "--into 只給 ci、scratch 的 merged 用（舊 sha 換成新 sha）".into());
            }
            self.wait_key(&iv)?;
            ik = std::mem::replace(&mut self.wkey, wkey.clone());
            if ik == wkey {
                return die("usage", bb!("--into 跟原本的 sha 一樣：", iv));
            }
        }
        // --action K,K: the commit's Action: (green: done), from the machine that read it
        if !ac.is_empty() {
            if kd != b"ci" {
                return die("usage", "--action 只給 ci 事件用".into());
            }
            let bad = || die::<()>("usage", bb!("--action 只能是行動編號（用 , 隔開，最多 10 個）：", ac));
            if ac.iter().any(|&c| !(c.is_ascii_digit() || c == b',')) {
                return bad();
            }
            match act_list(&ac) {
                (x, true) if !x.is_empty() => ac = x,
                _ => return bad(),
            }
        }
        // the commit's Task: N (and Action: K), when this folder's repo has it
        let (mut tt, mut ta) = (B::new(), B::new());
        if matches!(kd.as_slice(), b"ci" | b"scratch" | b"review") && (tk.is_empty() || (kd == b"ci" && ac.is_empty())) {
            let (ct, ca) = commit_trail(&wkey);
            if tk.is_empty() {
                tt = ct.clone();
            }
            if !(ct.is_empty() || kd != b"ci" || !ac.is_empty() || (!tk.is_empty() && n10(&tk) != n10(&ct))) {
                ta = ca;
            }
        }
        // (#308 action 3) merged or live: the cells that pushed it (the commit's Herdr:, refs/by; a PR's: its note's), told of their
        // actions left open on its card (only told, nothing marked)
        let live = !o.sub
            && env("KIT_RS_AS_BASH").is_empty()
            && ((kd == b"ci" && rs == b"ok" && !wkey.starts_with(b"pr/") && !wkey.starts_with(b"next@")) || (kd == b"pr" && matches!(rs.as_slice(), b"merged" | b"deployed")) || (kd == b"deploy" && rs == b"deployed"));
        let mut cells: Vec<B> = Vec::new();
        if live && kd == b"ci" {
            // (another machine's with no machine's name would be taken for the tab of that name here: left out)
            let fw = if env("KIT_TASKS_HERE").is_empty() { B::new() } else { env("KIT_EVENT_CELLS") };
            cells = if fw.is_empty() { commit_cells(&self.sh, &wkey) } else { fw.split(|&c| c == b',').filter(|x| far_tab(x)).map(|x| x.to_vec()).collect() };
        }
        if env("KIT_TASKS_HERE").is_empty() && !self.sh.office_get("tasks").is_empty() {
            // the cards are on another machine: kit event there (task_far), the commit's Task:, Action: read here with it
            let mut fa = vec![b"event".to_vec()];
            fa.extend(a.iter().cloned());
            if !tt.is_empty() {
                fa.extend([b"--task".to_vec(), tt]);
            }
            if !ta.is_empty() {
                fa.extend([b"--action".to_vec(), ta]);
            }
            self.fcells = cells.join(&b","[..]);
            let o = self.task_far(&fa, None)?;
            if !o.is_empty() {
                put(false, &bb!(o, "\n"));
            }
            return Ok(());
        }
        if tk.is_empty() {
            tk = tt;
        }
        if ac.is_empty() {
            ac = ta;
        }
        // (the tab before anything is written: a parent's tab not looked up is unix/kit's)
        self.here_tab()?;
        if let Some(w) = &o.who {
            (self.htab, self.hagent) = w.clone();
        }
        // who waits for deploy:N (the release only, not CI or the merge) is woken too
        let mut dw = false;
        if kd == b"pr" && rs == b"deployed" && !o.sub {
            dw = !self.ev_list(b"deploy", &wkey).is_empty();
            let mut a2: Vec<&[u8]> = vec![b"deploy", &wkey, b"deployed"];
            if !note.is_empty() {
                a2.extend_from_slice(&[b"--note", &note]);
            }
            if !tk.is_empty() {
                a2.extend_from_slice(&[b"--task", &tk]);
            }
            self.event_run(&a2, &Opt { sub: true, ..o.clone() });
        }
        // CI's progress (queued, running, merged into another run): not the end; a verdict, an answer, red: woken now (#305)
        let pg = o.prog || (matches!(kd.as_slice(), b"ci" | b"scratch") && matches!(rs.as_slice(), b"queued" | b"running" | b"merged"));
        let et = if kd == b"review" || (kd == b"ask" && rs == b"answered") || (matches!(kd.as_slice(), b"ci" | b"scratch") && rs == b"fail") { "now" } else { "digest" };
        // a PR stuck (and a ci:pr/ wait whose PR's head moved, #274): wake who waits, keep waiting
        let nd = (kd == b"pr" && matches!(rs.as_slice(), b"blocked" | b"stale")) || (kd == b"ci" && wkey.starts_with(b"pr/") && rs == b"stale");
        // (#1150 action 37) a review: each card it would count on asks its channel's list who may. Said on a card (KIT_EVENT_CARD:
        // checked there): the others waiting for it too (asked for on one card, waited for on another: 8 of 8 looked at were not
        // met). Typed: none takes it, nothing written, no one woken
        let mut bad: Vec<B> = Vec::new();
        if kd == b"review" && !super::as_bash() {
            let mut ids: Vec<B> = self.ev_list(&kd, &wkey).into_iter().map(|h| h.id).collect();
            ids.dedup();
            ids.retain(|id| *id != o.card);
            if ids.is_empty() && o.card.is_empty() {
                ids.extend(self.event_card(&kd, &wkey, &tk, &note, &pn));
            }
            let was = (self.tn.clone(), self.tf.clone());
            let mut whys: Vec<B> = Vec::new();
            for id in &ids {
                self.tn = id.clone();
                self.tf = self.td.join(format!("{}.tsv", s(id)));
                let mut why = self.review_no(&rs, &wkey);
                if why.is_empty() && rs == b"ok" {
                    // (the file sent there, changed since: as on the card it was said on, #275)
                    let wo: Vec<(i64, B, B, B)> = self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect();
                    why = self.file_moved(&wkey, &wo).map(|m| m.strip_prefix("沒記成審查：".as_bytes()).unwrap_or(&m).to_vec()).unwrap_or_default();
                }
                if !why.is_empty() {
                    whys.push(bb!("任務 #", id, "：", why));
                    bad.push(id.clone());
                }
            }
            (self.tn, self.tf) = was;
            let why = whys.join("；".as_bytes());
            if o.card.is_empty() && !ids.is_empty() && bad.len() == ids.len() {
                return die("not-approver", bb!("沒記成審查，沒叫醒誰。", why, "。審過的格自己在卡上說：kit task say <卡> \"…\" --pass <完整 sha>"));
            }
            if !why.is_empty() {
                self.warn(bb!("這幾張不算：", why));
            }
        }
        let ev = self.td.join("events.tsv");
        if crate::nf::create_dir_all(&self.td).is_err() || !self.td.is_dir() {
            return die("no-write", bb!("寫不進 ", pb(&self.td)));
        }
        let mut l = bb!(n(self.sh.now()), "\t", kd, "\t", wkey, "\t", rs, "\t", note, "\t", self.hagent, "\t", self.htab);
        if !o.from.is_empty() {
            let h = crate::pending::host();
            l.extend_from_slice(&bb!("\t", o.from, "\t", h));
        }
        l.push(b'\n');
        {
            use std::io::Write as _;
            if !crate::nf::OpenOptions::new().append(true).create(true).open(&ev).and_then(|mut f| f.write_all(&l)).is_ok() {
                return die("no-write", bb!("寫不進 ", pb(&ev)));
            }
        }
        // kept: the newest 4000
        let e = crate::nf::read(&ev).unwrap_or_default();
        if e.iter().filter(|&&c| c == b'\n').count() > 5000 {
            let nl: Vec<usize> = e.iter().enumerate().filter(|(_, &c)| c == b'\n').map(|(i, _)| i).collect();
            let from = if e.last() == Some(&b'\n') { nl[nl.len() - 4001] + 1 } else { nl[nl.len() - 4000] + 1 };
            let tmp = self.td.join("events.tmp");
            if crate::nf::write(&tmp, &e[from..]).is_ok() {
                let _ = crate::nf::rename(&tmp, &ev);
            }
        }
        // (#1203) a review that fails what was passed: the pass stands no more, on every card that keeps it (whose list lets this cell
        // say so); on the others than the one it was said on, told as there
        if kd == b"review" && rs == b"fail" && !super::as_bash() {
            let was = (self.tn.clone(), self.tf.clone());
            let waits: Vec<B> = self.ev_list(&kd, &wkey).into_iter().map(|h| h.id).collect();
            for (id, d) in self.cards() {
                if !super::passed(&d).iter().any(|x| x.0 == wkey) {
                    continue;
                }
                self.tn = id.clone();
                self.tf = self.td.join(format!("{}.tsv", s(&id)));
                if id != o.card && !self.review_no(&rs, &wkey).is_empty() {
                    continue;
                }
                self.add(b"set", &wkey, b"unreviewed", None, b"")?;
                if !o.card.is_empty() && id != o.card && !waits.contains(&id) {
                    self.notice(&bb!("事件：review ", first7(&wkey), " 收回給過（在 #", o.card, " 說的）"), b"")?;
                    self.event_wake(&note, &kd, &rs, &wkey, first7(&wkey), &event_word(&rs), "now")?;
                }
            }
            (self.tn, self.tf) = was;
        }
        // (#629) the rules waiting for it open their round, whether or not an action waits
        let (ne, no, retry) = if kd == b"on" && !o.sub && env("KIT_RS_AS_BASH").is_empty() { self.every_on(&wkey, &note, json) } else { (0, 0, false) };
        let mut out = self.ev_list(&kd, &wkey);
        for x in &cs {
            out.extend(self.ev_list(b"ci", x));
        }
        if !nk.is_empty() {
            out.extend(self.ev_list(b"ci", &nk));
        }
        if !cs.is_empty() || !nk.is_empty() {
            let mut seen = std::collections::HashSet::new();
            out.retain(|h| seen.insert((h.id.clone(), h.j)));
        }
        if !o.card.is_empty() && kd != b"review" {
            out.retain(|h| h.id == o.card);
        }
        out.retain(|h| !bad.contains(&h.id));
        // said on a card where no action waits for it, met on another: its card keeps that K is reviewed all the same
        if kd == b"review" && rs == b"ok" && !o.card.is_empty() && !out.is_empty() && !out.iter().any(|h| h.id == o.card) {
            self.tn = o.card.clone();
            self.tf = self.td.join(format!("{}.tsv", s(&o.card)));
            self.add(b"set", &bb!(wkey, tree_sp(&wkey)), b"reviewed", None, b"")?;
        }
        if !o.acts.is_empty() {
            let a = bb!(",", o.acts, ",");
            out.retain(|h| has(&a, &bb!(",", n(h.j), ",")));
        }
        // --pr N: the PR's CI ended: who waits for pr:N is woken too (the wait stays: merged ends it); green: only an action that
        // speaks of it (「CI 全綠後放 ok」), the others wait for the merge (#693)
        let mut pw: Vec<(B, i64)> = Vec::new();
        if !pn.is_empty() && !pg {
            let mut p = self.ev_list(b"pr", &pn);
            p.retain(|h| rs != b"ok" || ["綠", "CI", "檢查", "測試", "checks", "過了", "後合"].iter().any(|w| has(&h.x, w.as_bytes())));
            pw = p.iter().map(|h| (h.id.clone(), h.j)).collect();
            out.extend(p);
        }
        let dk: B = match kd.as_slice() {
            b"ci" if wkey.starts_with(b"pr/") => pr_short(&wkey),
            b"ci" | b"scratch" | b"review" => first7(&wkey).to_vec(),
            b"act" => {
                let h = wkey.iter().position(|&c| c == b'#').unwrap_or(0);
                bb!("#", &wkey[..h], " 行動 ", &wkey[h + 1..])
            }
            _ => wkey.clone(),
        };
        let w = event_word(&rs);
        if !json {
            self.say(bb!("記下事件：", kd, " ", dk, " ", w));
        }
        let jn = |id: &[u8], k: i64, ag: &[u8], t: &[u8], sent: bool| bb!("{\"id\": ", id, ", \"k\": ", n(k), ", \"agent\": ", json_or_null(ag), ", \"tab\": ", json_or_null(t), ", \"sent\": ", if sent { "true" } else { "false" });
        let mut js: Vec<B> = Vec::new();
        let mut gw: Vec<Hit> = Vec::new();
        // (#335) a question taken back (pending done), a PR closed: whoever wrote the action woken too, to see whether to close it
        let gone = env("KIT_RS_AS_BASH").is_empty() && ((kd == b"ask" && matches!(rs.as_slice(), b"withdrawn" | b"replaced")) || (kd == b"pr" && rs == b"closed"));
        let mut gn: Vec<(B, i64, B, B)> = Vec::new();
        let mut woke: Vec<B> = Vec::new(); // the cells an action's words went to
        for h in out {
            self.tn = h.id.clone();
            self.tf = self.td.join(format!("{}.tsv", s(&h.id)));
            let who = if !h.ag.is_empty() { h.ag.clone() } else if !h.t.is_empty() { h.t.clone() } else { "你".into() };
            if !ik.is_empty() {
                // --into: the wait moves to the new sha (a notice on the card; its result already in: met now)
                self.wkind = kd.clone();
                self.wkey = ik.clone();
                self.weta = Some(60);
                self.wnext = false;
                self.task_wait(h.j)?;
                self.wkey = wkey.clone();
                self.notice(&bb!("行動 #", n(h.j), " 等的 ", kd, ":", first7(&wkey), " 換成 ", first7(&ik), "（rebase 或 force push），改等 ", kd, ":", first7(&ik)), b"")?;
                js.push(bb!(jn(&h.id, h.j, &h.ag, &h.t, false), ", \"into\": \"", ik, "\"}"));
                if !json {
                    self.say(bb!("  任務 #", self.tn, " 行動 #", n(h.j), "（", who, "）：", h.x, "→ 改等 ", kd, " ", first7(&ik)));
                }
                continue;
            } else if pg {
                // progress: kept on the wait (a prog line), no thread line, no one woken
                self.add(b"prog", &note, &bb!(n(h.j), "|", rs), None, b"")?;
                if gone {
                    gn.push((h.id.clone(), h.j, h.x.clone(), h.ch.clone()));
                }
                js.push(bb!(jn(&h.id, h.j, &h.ag, &h.t, false), "}"));
                if !json {
                    self.say(bb!("  任務 #", self.tn, " 行動 #", n(h.j), "（", who, "）：", h.x, "（記下進度）"));
                }
                continue;
            }
            let k = if nd || pw.iter().any(|(i, j)| *i == h.id && *j == h.j) { b"prog".as_slice() } else { b"met".as_slice() };
            self.add(k, &note, &bb!(n(h.j), "|", rs), None, b"")?;
            if kd == b"review" && rs == b"ok" {
                self.add(b"set", &bb!(wkey, tree_sp(&wkey)), b"reviewed", None, b"")?;
            }
            if gone {
                gn.push((h.id.clone(), h.j, h.x.clone(), h.ch.clone()));
            }
            // A single reply may answer several waits. Record every result, but do not
            // deliver a second copy through an event when the reply was held on the card.
            if o.card_only {
                js.push(bb!(jn(&h.id, h.j, &h.ag, &h.t, false), ", \"held\": true}"));
                continue;
            }
            if !h.ready {
                // (#585) met is kept; the last of its --after done wakes it (Card::wake)
                js.push(bb!(jn(&h.id, h.j, &h.ag, &h.t, false), ", \"held\": true}"));
                if !json {
                    self.say(bb!("  任務 #", h.id, " 行動 #", n(h.j), "（", who, "）：", h.x, "（等的到了，還要等 --after 的行動做完才叫醒）"));
                }
                continue;
            }
            gw.push(h);
        }
        // the actions of one card woken in one tab: one message (one key: the event's, a newer one of it replaces it). Grouped by
        // the tab it goes to, however each was given (--agent, the tab that wrote it): two messages to one tab under one key, hc
        // keeps the last (t1h on 930f151); sent as the last of them
        let dst = |h: &Hit| if h.t.is_empty() && !crate::card::unbound_management(&h.ag, &h.t) { self.sh.agent_tab_in(&h.ag, &h.ch).unwrap_or_default() } else { h.t.clone() };
        let ds: Vec<B> = gw.iter().map(dst).collect();
        let mut gs: Vec<(usize, Vec<i64>, B, B)> = Vec::new(); // (the last of it in gw, the actions, channel, "#j：text；…")
        for (i, h) in gw.iter().enumerate() {
            self.tn = h.id.clone(); // brief names the card (#952: it was the last card looked at, for every card woken)
            let x = bb!("#", n(h.j), "：", self.brief(&h.x, &n(h.j)));
            match gs.iter_mut().find(|g| gw[g.0].id == h.id && if ds[i].is_empty() { ds[g.0].is_empty() && gw[g.0].ag == h.ag && gw[g.0].t == h.t } else { ds[g.0] == ds[i] }) {
                Some(g) => {
                    g.0 = i;
                    g.1.push(h.j);
                    g.2 = h.ch.clone();
                    g.3 = bb!(g.3, "；", x);
                }
                None => gs.push((i, vec![h.j], h.ch.clone(), x)),
            }
        }
        for (i, jj, ch, x) in gs {
            let (id, ag, t) = (gw[i].id.clone(), gw[i].ag.clone(), gw[i].t.clone());
            self.tn = id.clone();
            self.tf = self.td.join(format!("{}.tsv", s(&id)));
            let jl: Vec<B> = jj.iter().map(|&j| n(j)).collect();
            let hn: B = if kd == b"ci" && rs == b"ok" {
                if jj.len() > 1 {
                    bb!("。做完的照樣標：kit task act ", self.tn, " <行動> done --proof 'ci ", dk, " 綠：<看到什麼>'")
                } else {
                    bb!("。做完了就標：kit task act ", self.tn, " ", jl[0], " done --proof 'ci ", dk, " 綠：<看到什麼>'")
                }
            } else {
                B::new()
            };
            let who = if !ag.is_empty() { ag.clone() } else if !t.is_empty() { t.clone() } else { "你".into() };
            let nt = bb!("事件：", kd, " ", dk, " ", w, " → 叫醒 ", who, "（行動 ", jl.join("、".as_bytes()), "）");
            let tag = self.tag(&ch);
            let msg = bb!(tag, " 等的事到了：", kd, " ", dk, " ", w, if cw.is_empty() { B::new() } else { bb!("（一起測了 ", cw, "）") }, if note.is_empty() { B::new() } else { bb!("（", note, "）") }, " → 行動 ", x, hn);
            let msg = bb!(msg, self.claude_marks(&ag, &ds[i], &jj)); // (#927)
            let key = bb!("task:", self.tn, ":event:", kd, ":", wkey);
            let told = id == o.card && !ds[i].is_empty() && o.told.iter().any(|x| self.sh.addr_here(&self.sh.now_tab(x)) == self.sh.addr_here(&self.sh.now_tab(&ds[i])));
            self.tier = if told { LATER } else { et };
            let r = self.wake1(&ag, &t, &nt, &msg, &key);
            self.tier = "";
            r?;
            if self.wok {
                woke.push(self.sh.addr_here(&self.wtab));
            }
            for &k in &jj {
                js.push(bb!(jn(&id, k, &ag, &self.wtab, self.wok), "}"));
                if !json {
                    let who = if !ag.is_empty() { ag.clone() } else if !self.wtab.is_empty() { self.wtab.clone() } else { "你".into() };
                    let tx = gw.iter().find(|h| h.id == id && h.j == k).map(|h| h.x.clone()).unwrap_or_default();
                    let sent = if self.wok { bb!("（送給 ", self.wtab, "）") } else { "（沒送到）".into() };
                    self.say(bb!("  任務 #", self.tn, " 行動 #", n(k), "（", who, "）：", tx, sent));
                }
            }
        }
        for (id, j, x, ch) in gn {
            self.tn = id.clone();
            self.tf = self.td.join(format!("{}.tsv", s(&id)));
            let Some((_, t)) = self.drop_told(j).into_iter().next().filter(|(_, t)| !t.is_empty()) else { continue };
            if gw.iter().any(|h| h.id == id && h.j == j && h.t == t) {
                continue; // (woken above already)
            }
            let what = if kd == b"ask" { "收掉了，沒有回答" } else { "關了，沒有合併" };
            let ag = self.sh.tab_get(&t, b"agent");
            let nt = bb!("事件：", kd, " ", dk, " ", what, " → 叫醒派它的 ", t, "（行動 ", n(j), "）");
            let msg = bb!(self.tag(&ch), " 行動 #", n(j), " 等的 ", kd, ":", wkey, " ", what, "：", x, "。重看要不要收掉：不做了 kit task act ", id, " ", n(j), " drop --why '…'；還要做就改等別的（kit task act ", id, " ", n(j), " --wait …）");
            self.tier = "now";
            let r = self.wake1(&ag, &t, &nt, &msg, &bb!("task:", id, ":act:", n(j), ":gone"));
            self.tier = "";
            r?;
            if !json {
                self.say(bb!("  任務 #", id, " 行動 #", n(j), "：", kd, ":", dk, " ", what, "，叫醒派它的 ", t, if self.wok { "".as_bytes() } else { "（沒送到）".as_bytes() }));
            }
        }
        // green: the commit's Action: K (and each --covers one's own Task:, Action:) done, as kit task act N K done
        let mut md = false;
        if kd == b"ci" && rs == b"ok" {
            for x in std::iter::once(&wkey).chain(cs.iter()) {
                let (t, a, pf) = if *x == wkey { (tk.clone(), ac.clone(), B::from("commit")) } else {
                    let (ct, ca) = commit_trail(x);
                    (ct, ca, bb!("一起測的 ", first7(x)))
                };
                if !digits(&t) {
                    continue;
                }
                // not an action whose review has not come (#1150); (#150, t1h on 273ad38e) another machine's CI (HC_PEER_CI: any tab of
                // a ci_from machine can say green): nor one waiting on an answer
                let far = std::env::var_os("HC_PEER_CI").is_some();
                let cd = crate::nf::read(self.td.join(format!("{}.tsv", s(&t)))).unwrap_or_default();
                let hold: &[&[u8]] = if far { &[b"review", b"ask", b"act"] } else { &[b"review"] };
                for k in a.split(|&c| c == b',').filter(|k| !k.is_empty()) {
                    if crate::card::Card::from_bytes(&t, &cd).act_waits(n10(k) as i64, hold) {
                        continue;
                    }
                    let pr = bb!("CI ", dk, " 全綠（", pf, " 寫 Action: ", k, "）");
                    if !self.kit(&[b"task", b"act", &t, k, b"done", b"--proof", &pr], &[("KIT_TAB", b""), ("HC_TERMINAL_ID", b""), ("KIT_TAB_PARENTS", b"0"), ("QUIET", b"1"), ("JSON_OUT", b""), ("KIT_AUTODONE", b"1")]) {
                        continue;
                    }
                    md = true;
                    if !json {
                        self.say(bb!("  任務 #", n(n10(&t)), " 行動 #", k, " 做完了（commit 寫 Action: ", k, "，CI 綠）"));
                    }
                    // (t10v on 273ad38e) which action is the caller's word (--task, --action): the tab it is for and the one who
                    // wrote it are told, so a wrong one is seen
                    if far {
                        self.tn = t.clone();
                        self.tf = self.td.join(format!("{}.tsv", s(&t)));
                        let ch = self.chan();
                        let peer = env("HC_PEER");
                        let msg = bb!(self.tag(&ch), " 行動 #", k, " 被 ", peer, " 的 CI 結果標成做完（event ci ", first7(&wkey), " ok，哪一項是叫的那邊指定的）。不對的話在卡上說，再開一項接著做");
                        let ppl = crate::card::Card::from_bytes(&t, &cd).act_people(n10(k) as i64);
                        let mut told: Vec<B> = Vec::new();
                        for (i, (ag, tb)) in ppl.iter().enumerate() {
                            // the tab wake1 would send to: one told once, even when the card names it by agent once and by tab once
                            let w = self.sh.now_tab(tb);
                            let w = if w.is_empty() && !ag.is_empty() { self.atab(ag).unwrap_or_default() } else { w };
                            if !w.is_empty() && told.contains(&w) {
                                continue;
                            }
                            told.push(w);
                            let nt = if i == 0 { bb!("行動 #", k, " 由 ", peer, " 的 CI（event ci ", first7(&wkey), "）標成做完，通知派給的格和寫的格") } else { B::new() };
                            // (t10v ③) the action is done already: a notice not sent is not an error of the event
                            let _ = self.wake1(ag, tb, &nt, &msg, &bb!("task:", t, ":act:", k, ":cidone:", n(i as i64)));
                        }
                    }
                }
            }
        }
        if live {
            if kd != b"ci" {
                cells.extend(cells_in(&note));
            }
            let card = [tk.clone(), task_in(&note)].into_iter().find(|c| digits(c) && c.len() <= 9 && std::fs::metadata(self.td.join(format!("{}.tsv", n10(c)))).is_ok_and(|m| m.len() > 0));
            if let Some(c) = card.filter(|_| !cells.is_empty()) {
                let woke: Vec<(B, i64)> = gw.iter().map(|h| (h.id.clone(), h.j)).collect();
                self.merge_hint(&kd, &rs, &wkey, &n(n10(&c)), &cells, &woke)?;
            }
        }
        let (mut po, mut op): (B, bool) = (b"null".to_vec(), false);
        // (#684) a sub-agent's end is its own cell's: hooks on other machines send every one, they can't see who waits here
        if js.is_empty() && (o.card_only || pg || kd == b"on" && wkey.starts_with(b"subagent-")) {
            if !json {
                self.say("  沒有行動在等：只記下來".into());
            }
        } else if js.is_empty() && (o.sub || dw || md || ne + no > 0) {
            // (deploy from pr deployed: the pr event says it; it woke deploy:N; an Action: marked done: not "none")
        } else if js.is_empty() {
            // none waited: said where it belongs, not only kept
            if kd == b"on" && !json {
                let x = self.on_waits(&wkey);
                if !x.is_empty() {
                    self.say(bb!("  名字很像、正在等的 on: ", x, "（拼錯的話，照卡上的再送一次）"));
                }
            }
            let mut x = bb!("事件：", kd, " ", dk, " ", w, if note.is_empty() { b" ".to_vec() } else { bb!("（", note, "）") }, "— 沒有行動在等");
            if !tk.is_empty() && !std::fs::metadata(self.td.join(format!("{}.tsv", n10(&tk)))).is_ok_and(|m| m.len() > 0) {
                self.warn(bb!("沒有任務 #", n(n10(&tk)), "，改找別的"));
            }
            // (#1150 action 35) a review said on a card: that card's (its channel's list let it), never one its words name (#N)
            let tk = if kd == b"review" && !o.card.is_empty() { o.card.clone() } else { tk };
            if let Some(id) = self.event_card(&kd, &wkey, &tk, &note, &pn) {
                self.tn = id.clone();
                self.tf = self.td.join(format!("{}.tsv", s(&id)));
                self.notice(&x, b"")?;
                po = bb!("\"card:", id, "\"");
                if kd == b"review" && rs == b"ok" {
                    self.add(b"set", &bb!(wkey, tree_sp(&wkey)), b"reviewed", None, b"")?;
                }
                if !json {
                    self.say(bb!("  沒有行動在等：記在任務 #", id));
                }
                // (#150 action 79: a dev/ PR's stale event, matched to #531 the supervisor had closed, woke it again) a done card
                // matched by its marks, not named (--task, #N in the note): kept only; a red is news, told as before (t1h)
                let named = [tk.clone(), task_in(&note)].iter().any(|c| digits(c) && c.len() <= 9 && n(n10(c)) == id);
                match self.event_close()? {
                    Some(ecp) => {
                        if !json {
                            self.say(bb!("  任務 #", id, " 收了：", ecp));
                        }
                    }
                    None if !named && rs != b"fail" && card_done(&self.data()) => {
                        if !json {
                            self.say(bb!("  任務 #", id, " 已經做完了：只記下來，不叫醒"));
                        }
                    }
                    None => self.event_wake(&note, &kd, &rs, &wkey, &dk, &w, et)?,
                }
            } else if rs == b"fail" && !ec.is_empty() {
                // a red no one waits for: a card the supervisor owns (a channel line is no one's)
                let t0: &[u8] = if kd == b"ci" { b"CI" } else { &kd };
                let nm = office_cut(&bb!(t0, " 紅：", first7(&wkey), if note.is_empty() { B::new() } else { bb!(" ", note) }), 80);
                self.task_make(&nm, &ec)?;
                self.add(b"set", &bb!(kd, ":", wkey), b"event", None, b"")?;
                if kd == b"ci" || kd == b"deploy" {
                    self.add(b"set", "緊急".as_bytes(), b"level", None, b"")?; // (#305 ③: a red that holds up going live)
                }
                if !pn.is_empty() {
                    self.add(b"set", &bb!("pr:", pn), b"event", None, b"")?;
                }
                self.add(b"reply", if note.is_empty() { &x } else { &note }, b"", None, b"")?;
                po = bb!("\"card:", self.tn, "\"");
                op = true;
                if let Some(ecp) = self.event_close()? {
                    if !json {
                        self.say(bb!("  沒有行動在等：開了任務 #", self.tn, "，PR 已經合併了，收了：", ecp));
                    }
                } else {
                    // (#365-12) a bot's PR red no one waits for: the channel's pipeline cell (channel.<ch>.pipeline=), else the supervisor
                    let pl = if by.ends_with(b"[bot]") { self.sh.office_get(&format!("channel.{}.pipeline", s(&ec))) } else { B::new() };
                    let (ob, ok) = if valid_name(&pl) { (pl.clone(), true) } else { self.sh.boss() };
                    let (ob, t) = if ok {
                        let t = self.sh.agent_tab(&ob).unwrap_or_default();
                        self.add(b"take", b"", b"", Some((&ob, &t)), b"")?;
                        if !t.is_empty() {
                            self.take_tab(&t, &self.tn.clone());
                        }
                        (ob, t)
                    } else {
                        (B::new(), B::new())
                    };
                    self.add(b"act", EVENT_AUTO_ACT.as_bytes(), &bb!("|", ob), None, b"")?;
                    if !ob.is_empty() && !t.is_empty() {
                        let nl = self.data().iter().filter(|&&c| c == b'\n').count();
                        let tag = self.tag(&ec);
                        let m = bb!(tag, " 沒人在等的紅：", nm, "。看誰該修、派下去（kit task act ", self.tn, " … --agent …；kit task say ", self.tn, " --to …）。");
                        let key = bb!("task:", self.tn, ":", n(self.tt), ":", n(nl));
                        if !(self.hc_here() && self.sh.tell_tier("now", &t, &m, Some(&key), None)) {
                            self.warn(bb!("沒送到 ", t, "（已經記在任務 #", self.tn, " 了）"));
                        }
                    }
                    if !json {
                        self.say(bb!("  沒有行動在等：開了任務 #", self.tn, if ob.is_empty() { B::new() } else { bb!(if pl == ob { "，交給管線格 " } else { "，交給主管 " }, ob) }));
                    }
                }
            } else if rs != b"fail" && matches!(kd.as_slice(), b"ci" | b"scratch" | b"pr" | b"deploy") {
                // (#150 action 76) not red, no one waits, no card it is about: nothing to do (a channel line opened a card for the supervisor)
                if !json {
                    self.say("  沒有行動在等，不是紅的：只記下來".into());
                }
            } else if !ec.is_empty() {
                if x.len() > PEND_MAX {
                    x = bb!("事件：", kd, " ", dk, " ", w, " — 沒有行動在等");
                }
                // shortcut: kit office say is unix/kit's (a kit of its own); when it stops, its words only (bash's --json error line not)
                if !self.kit_io(&[b"office", b"say", b"--channel", &ec, b"--", &x], &[("QUIET", b"1")], true) {
                    if self.silent {
                        return die("office", B::new());
                    }
                    std::process::exit(1);
                }
                po = bb!("\"channel:", ec, "\"");
                if !json {
                    self.say(bb!("  沒有行動在等：在頻道 #", ec, " 跟主管說了"));
                }
            } else if !json {
                self.say("  沒有行動在等，也找不到相關的任務：只記下來".into());
            }
        }
        // (#1149) --tell: a green nothing of theirs waits for is nothing to do (most of those turns did nothing): the cells that pushed
        // it see it as they work. told: the ones it need not be sent to any more; another machine's cell by its id alone: not known here
        let mut told: Vec<B> = Vec::new();
        for c in tl.split(|&c| c == b',').filter(|c| c.contains(&b'/') || !c.is_empty() && env("HC_PEER").is_empty()) {
            let a = self.sh.addr_here(&self.sh.now_tab(c));
            if woke.contains(&a) || self.hc_here() && crate::later::add(self.sh, &a, &bb!(kd, " ", dk, " ", w, if note.is_empty() { B::new() } else { bb!("（", note, "）") }), &bb!("event:", kd, ":", wkey)) {
                told.push(json_s(c));
                if !json && !woke.contains(&a) {
                    self.say(bb!("  ", c, " 工作時順便看到"));
                }
            }
        }
        if json {
            let td = if tl.is_empty() { B::new() } else { bb!(", \"told\": [", told.join(&b", "[..]), "]") };
            self.out_json(bb!("{\"kind\": ", json_s(&kd), ", \"key\": ", json_s(&wkey), ", \"result\": ", json_s(&rs), ", \"matched\": [", js.join(&b", "[..]), "], \"posted\": ", po, ", \"opened\": ", if op { "true" } else { "false" }, if ne + no > 0 { bb!(", \"rounds\": ", n(ne), ", \"skipped\": ", n(no)) } else { B::new() }, td, "}"));
        }
        // (#854) no round opened, one of a --fresh rule not cleared: the sender sends it again later (one that opened: not, it
        // would open that one twice)
        if retry && ne == 0 {
            return Err(Stop::Exit(5));
        }
        Ok(())
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        assert_eq!(cells_in("PR #3 by t2，home/t16q 看過；x/t3 tt4 at5 t6的".as_bytes()), vec![b"t2".to_vec(), b"home/t16q".to_vec(), b"x/t3".to_vec(), b"t6".to_vec()]);
        assert_eq!(cells_in(b"t2/t3 a-t4 (t5)"), vec![b"t2/t3".to_vec(), b"t5".to_vec()]);
        assert_eq!(task_in(b"see Task: 12 and task:7x"), b"7".to_vec());
        assert_eq!(act_list(b"1,#2 2 3"), (b"1,2,3".to_vec(), true));
        assert_eq!(act_list(b"1,x,0"), (b"1".to_vec(), false));
    }
}
