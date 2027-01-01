//! kit task goal, shot, meet (#291): unix/kit's cmd_task goal, shot and meet, and the split-work meeting (task_split's due one
//! opened at the taker's stopcheck, closed by its --agent, by meet --close, or ten minutes with no answer) with the channel's
//! line for it (split_open, split_chan, chan_msg, chan_reply), kit task new --from-msg; the same lines, hc messages, words.

use crate::llm::Llm;
use super::*;

/// base64 of B (as base64 | tr -d '\n')
pub(crate) fn b64(b: &[u8]) -> B {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = B::with_capacity(b.len() / 3 * 4 + 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { A[(v >> (18 - 6 * i) & 63) as usize] } else { b'=' });
        }
    }
    o
}
/// base64 --decode of S (its letters only, as tr -cd 'A-Za-z0-9+/=' left them); none: not base64
pub(crate) fn unb64(s: &[u8]) -> Option<B> {
    let s: B = s.iter().copied().filter(|c| c.is_ascii_alphanumeric() || b"+/=".contains(c)).collect();
    if s.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut o = B::new();
    let n = s.len() / 4;
    for (q, c) in s.chunks(4).enumerate() {
        let pad = c.iter().rev().take_while(|&&x| x == b'=').count();
        if pad > 2 || (pad > 0 && q + 1 != n) || c[..4 - pad].contains(&b'=') {
            return None;
        }
        let mut v = 0u32;
        for &x in &c[..4 - pad] {
            v = v << 6 | val(x)?;
        }
        v <<= 6 * pad as u32;
        let bytes = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
        o.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(o)
}

impl<'a> Run<'a> {
    /// split_members CH ME : who a split meeting asks (the channel's agents but ME and those who can say nothing on a card, each once, up to 6)
    pub(super) fn split_members(&self, ch: &[u8], me: &[u8]) -> Vec<B> {
        let ag = self.chan_conf().into_iter().find(|x| x.0 == ch).map(|x| x.2).unwrap_or_default();
        let mut a: Vec<B> = Vec::new();
        for x in ag.split(|&c| c == b',') {
            if x.iter().any(|&c| !is_space(c)) && x != me && !a.iter().any(|y| y == x) {
                a.push(x.to_vec());
            }
        }
        self.mute(&mut a);
        a.truncate(6);
        a
    }

    // ---------- kit task goal ----------
    pub(super) fn goal_cmd(&mut self, og: &[u8], od: &[u8], ow: &[u8]) -> R<()> {
        if self.np != 1 || og.is_empty() || od.is_empty() || ow.is_empty() {
            return usage();
        }
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        Self::who_or_die(og)?;
        self.reach_or_die(og, false)?;
        let d2 = |c: &[u8], lo: u8, hi: u8| c[0] >= lo && c[0] <= hi && c[1].is_ascii_digit();
        let hm = |x: &[u8]| x.len() == 5 && d2(x, b'0', b'2') && x[2] == b':' && x[3] >= b'0' && x[3] <= b'5' && x[4].is_ascii_digit();
        let mut x: B = if hm(od) {
            self.wkind = b"time".to_vec();
            self.wait_key(od)?;
            self.wkey.clone()
        } else if od.len() == 16 && od[..4].iter().all(u8::is_ascii_digit) && od[4] == b'-' && d2(&od[5..], b'0', b'1') && od[7] == b'-' && d2(&od[8..], b'0', b'3') && od[10] == b' ' && hm(&od[11..]) {
            let v = s(od);
            date(&["-j", "-f", "%Y-%m-%d %H:%M:%S", &format!("{v}:00"), "+%s"]).or_else(|| date(&["-d", &v, "+%s"])).unwrap_or_default().into_bytes()
        } else {
            B::new()
        };
        let t: B = if x.is_empty() { B::new() } else { date_at(n10(&x), "+%Y-%m-%d %H:%M").unwrap_or_default().into_bytes() };
        if od.contains(&b'-') && t != od {
            x = B::new();
        }
        if x.is_empty() || t.is_empty() {
            return die("usage", bb!("--due 要寫 HH:MM 或 \"YYYY-MM-DD HH:MM\"：", od));
        }
        let (tx, _) = self.task_text(ow, PEND_MAX, false)?;
        self.add(b"set", &bb!(og, "|", x, "|", t, "|", tx), b"goalcard", None, b"")?;
        self.say(bb!("任務 #", self.tn, " 的目標卡：負責 ", og, "，期限 ", t, "，完成條件 ", tx));
        Ok(())
    }

    // ---------- kit task shot ----------
    pub(super) fn shot_cmd(&mut self, sm: &[u8]) -> R<()> {
        if self.np != 2 {
            return usage();
        }
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let p2 = self.p2.clone();
        let none = || die::<()>("not_found", bb!("任務 #", self.tn, " 沒有這張截圖：", p2));
        if p2.is_empty() || p2[0] == b'.' || p2.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
            return none();
        }
        let d = self.data();
        if !lines(&d).any(|l| {
            let (f, ok) = fields(l);
            ok && f[1] == b"shot" && f[4] == p2.as_slice()
        }) {
            return none();
        }
        let x = self.td.join(format!("{}.shots", s(&self.tn))).join(p(&p2));
        let Ok(b) = crate::nf::read(&x).map_err(|_| ()).and_then(|b| if x.is_file() { Ok(b) } else { Err(()) }) else {
            return die("not_found", bb!("截圖的檔不見了：", pb(&x)));
        };
        if sm == b"path" {
            put(false, &bb!(pb(&x), "\n"));
        } else {
            put(false, &bb!(b64(&b), "\n"));
        }
        Ok(())
    }

    // ---------- kit task design (#371) ----------
    /// kit task design N [--path|--cat]: the design pinned on the card (its newest page): 設計稿：<title> and where it is; --path:
    /// where only; --cat: the copy kept here (on the cards' machine), its bytes
    pub(super) fn design_cmd(&mut self, sm: &[u8]) -> R<()> {
        if self.np != 1 {
            return usage();
        }
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        if !self.part.is_empty() {
            // (#829) --page NAME: that one of the card's pages, only the copy kept with the card: a page line's path is any file's
            let (n, f) = (self.part.clone(), self.td.join(format!("{}.pages", s(&self.tn))).join(p(&self.part)));
            let on = lines(&self.data()).any(|l| {
                let (x, ok) = fields(l);
                ok && x[1] == b"page" && last_part(fd(&x, 6)) == n.as_slice()
            });
            return match crate::nf::read(&f) {
                Ok(b) if on && f.symlink_metadata().is_ok_and(|m| m.is_file()) => {
                    put(false, if sm == b"cat" { b } else { bb!(pb(&f), "\n") }.as_slice());
                    Ok(())
                }
                _ => die("not_found", bb!("任務 #", self.tn, " 沒有存著叫「", n, "」的附檔（超過 2 MB、不是文件或圖的只記路徑）；只給了路徑、沒附上的，請那格附：kit task say ", self.tn, " \"…\" --page <檔>")),
            };
        }
        let Some(d) = crate::card::Card::from_bytes(&self.tn, &self.data()).design() else {
            return die("not_found", bb!("任務 #", self.tn, " 還沒有設計稿（附一份：kit task say ", self.tn, " \"設計稿\" --page <檔>）"));
        };
        let at = if !d.url.is_empty() { d.url.clone() } else if !d.machine.is_empty() { bb!(d.machine, ":", d.path) } else { d.path.clone() };
        match sm {
            b"cat" => {
                let f = p(&d.path);
                match crate::nf::read(&f) {
                    Ok(b) if d.url.is_empty() && d.machine.is_empty() && f.is_file() => put(false, &b),
                    _ => return die("not_found", bb!("任務 #", self.tn, " 的設計稿沒有存在放卡那台：", at)),
                }
            }
            b"path" => put(false, &bb!(at, "\n")),
            _ => put(false, &bb!("設計稿：", d.title, "\n", at, "\n")),
        }
        Ok(())
    }

    // ---------- kit task meet ----------
    /// the last meeting of the card not closed yet
    pub(super) fn meet_open(&self) -> Option<i64> {
        self.meets_open().pop()
    }
    /// the card's meetings not closed yet, oldest first
    fn meets_open(&self) -> Vec<i64> {
        let d = self.data();
        let (mut n, mut c) = (0i64, std::collections::HashSet::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"meet" {
                n += 1;
            } else if ok && f[1] == b"meetend" {
                c.insert(n10(fd(&f, 5)));
            }
        }
        (1..=n).filter(|i| !c.contains(i)).collect()
    }
    pub(super) fn meet_cmd(&mut self, cl: bool, wi: &[u8], mst: &[u8], mop: &[B], mrc: &[u8], mk: &[u8]) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        if !mk.is_empty() && !cl {
            return usage();
        }
        if !mst.is_empty() || !mop.is_empty() || !mrc.is_empty() {
            if self.np != 1 || cl || !wi.is_empty() {
                return usage();
            }
            if !mst.is_empty() && !(mst.len() == 1 && (b'1'..=b'4').contains(&mst[0])) {
                return die("usage", bb!("--step 只能是 1 到 4（1 先問清楚、2 各自提做法、3 選做法、4 寫成任務卡）：", mst));
            }
            let Some(k) = self.meet_open() else { return die("not_found", bb!("任務 #", self.tn, " 沒有開著的會議")) };
            let d = self.data();
            let x = lines(&d)
                .filter(|l| {
                    let (f, ok) = fields(l);
                    ok && f[1] == b"meetopt" && n10(fd(&f, 5)) == k
                })
                .count();
            let j = x + mop.len();
            if j > 9 {
                return die("usage", "一場會議最多 9 個做法".into());
            }
            if !mrc.is_empty() {
                if !digits(mrc) {
                    return die("usage", bb!("--recommend 是第幾個做法（數字）：", mrc));
                }
                if !(mrc.len() <= 2 && n10(mrc) >= 1 && n10(mrc) as usize <= j) {
                    return die("not_found", bb!("會議 #", n(k), " 沒有做法 ", mrc));
                }
            }
            let ks = n(k);
            if !mst.is_empty() {
                self.add(b"meetstep", mst, &ks, None, b"")?;
            }
            for o in mop {
                self.add(b"meetopt", o, &ks, None, b"")?;
            }
            if !mrc.is_empty() {
                self.add(b"meetrec", &n(n10(mrc)), &ks, None, b"")?;
            }
            if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"meet\": ", ks, "}"));
            } else {
                let a = if mst.is_empty() { B::new() } else { bb!("：第 ", mst, " 步") };
                let b = if mop.is_empty() { B::new() } else { bb!("，做法到 ", n(j), " 個") };
                let c = if mrc.is_empty() { B::new() } else { bb!("，主管建議做法 ", n(n10(mrc))) };
                self.say(bb!("任務 #", self.tn, " 會議 #", ks, " 記下了", a, b, c));
            }
            return Ok(());
        }
        let (tx, _) = self.task_text(&self.w1.clone(), TASK_MAX, false)?;
        if cl {
            if !wi.is_empty() {
                return usage();
            }
            // (#492) --meet K: that one (app-ci concludes the meeting it opened for a step, an older one left open no longer)
            let k = if mk.is_empty() {
                self.meet_open()
            } else if !digits(mk) || mk.len() > 6 {
                return die("usage", bb!("--meet 是第幾場會議（數字）：", mk));
            } else {
                self.meets_open().into_iter().find(|&i| i == n10(mk))
            };
            let Some(k) = k else {
                return die("not_found", if mk.is_empty() { bb!("任務 #", self.tn, " 沒有開著的會議") } else { bb!("任務 #", self.tn, " 沒有開著的會議 #", mk) });
            };
            self.add(b"meetend", &tx, &n(k), None, b"")?;
            self.meet_unqueue(k);
            self.far_named(&tx);
            if self.meet_topic(k).as_deref() == Some("分工".as_bytes()) {
                let ch = self.chan();
                let tn = self.tn.clone();
                self.split_chan(&ch, &tn, &bb!("分工：", tx));
            }
            if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"meet\": ", n(k), "}"));
            } else {
                self.say(bb!("任務 #", self.tn, " 會議 #", n(k), " 的結論：", tx));
            }
            return Ok(());
        }
        if wi.is_empty() {
            return usage();
        }
        if wi == b"all" {
            return self.meet_all(&tx);
        }
        let mut a: Vec<B> = Vec::new();
        for x in wi.split(|&c| c == b',') {
            Self::who_or_die(x)?;
            if !a.iter().any(|y| y == x) {
                a.push(x.to_vec());
            }
        }
        if a.is_empty() || a.len() > 6 {
            return die("usage", bb!("開會要 1 到 6 個 agent：", wi));
        }
        let no = self.mute(&mut a);
        if a.is_empty() {
            return die("usage", bb!(no.join("、".as_bytes()), " 只有後端給它的那幾個工具，看不到卡也不能回，這場會沒有人能回：還沒開"));
        }
        let d = self.data();
        let k = lines(&d)
            .filter(|l| {
                let (f, ok) = fields(l);
                ok && f[1] == b"meet"
            })
            .count()
            + 1;
        let aj = a.join(&b","[..]);
        self.add(b"meet", &tx, &aj, None, b"")?;
        let (ms, ml) = self.meet_send(&tx, &a, "now", true);
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"meet\": ", n(k), ", \"sent\": [", ms, "]", if no.is_empty() { B::new() } else { bb!(", \"mute\": [", no.iter().map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]), "]") }, "}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 開了會議 #", n(k), "：", tx));
            self.say(ml);
            if !no.is_empty() {
                self.say(bb!("  沒問 ", no.join("、".as_bytes()), "：只有後端給它的那幾個工具，不能回"));
            }
        }
        Ok(())
    }
    /// (#1149: three cells with no way to answer, asked again by each patrol, nine times in a day) those of A who can say nothing on a
    /// card, taken out of it; not the old kit's way
    fn mute(&self, a: &mut Vec<B>) -> Vec<B> {
        if as_bash() {
            return Vec::new();
        }
        let l = crate::agents::mute_agents();
        let (no, ok) = std::mem::take(a).into_iter().partition(|x| self.one_of(x, &l).is_some());
        *a = ok;
        no
    }
    /// (#693, 12/25: 「every cell asked」 was 29 names from memory, all 15 teachers left out) --with all: every agent cell hc has
    /// open, on each machine, not this one, six to a meeting; those it cannot ask named, and how many of how many
    fn meet_all(&mut self, tx: &[u8]) -> R<()> {
        let ls = crate::office::hc_ls();
        let (mut ask, mut not): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
        for l in lines(&ls) {
            let f: Vec<&[u8]> = l.split(|&c| c == 0x1f).collect();
            if Llm::of_told(fd(&f, 1)).is_none() {
                continue;
            }
            let a = self.sh.addr_here(f[0]);
            if a == self.htab || ask.contains(&a) {
                continue;
            }
            if fd(&f, 2) == b"live" && self.reach_or_die(&a, false).is_ok() { ask.push(a) } else { not.push(a) }
        }
        let no = self.mute(&mut ask);
        // root's own core: hc here does not see it, a meeting's question can't be sent there
        not.extend(self.sh.root_tabs());
        if ask.is_empty() {
            return die("not_found", if no.is_empty() { "hc ls 沒有別的 agent 格".into() } else { bb!("別的 agent 格只有 ", no.join("、".as_bytes()), "：只有後端給它的那幾個工具，不能回") });
        }
        let mut ms: Vec<B> = Vec::new();
        for g in ask.chunks(6) {
            let mut sub = Run::new(self.sh, true, true);
            sub.task(&[b"meet".to_vec(), self.tn.clone(), b"--with".to_vec(), g.join(&b","[..]), tx.to_vec()])?;
            ms.push(n(self.meets_open().pop().unwrap_or(0)));
        }
        if self.json {
            let q = |v: &[B]| v.iter().map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]);
            self.out_json(bb!("{\"id\": ", self.tn, ", \"meets\": [", ms.join(&b", "[..]), "], \"asked\": [", q(&ask), "], \"not_asked\": [", q(&[&not[..], &no[..]].concat()), "]}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 問了 ", n(ask.len() as i64), " 格（會議 #", ms.join("、#".as_bytes()), "）：", ask.join("、".as_bytes())));
            if !no.is_empty() {
                self.say(bb!("沒問 ", no.join("、".as_bytes()), "：只有後端給它的那幾個工具，不能回"));
            }
            if !not.is_empty() {
                self.say(bb!("沒問到 ", n(not.len() as i64), " 格：", not.join("、".as_bytes()), "；要問就各派一項行動（root 格寫「要 root：…」）"));
            }
        }
        Ok(())
    }
    /// meeting K's topic (its meet line's text)
    fn meet_topic(&self, k: i64) -> Option<B> {
        let d = self.data();
        let mut i = 0;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"meet" {
                i += 1;
                if i == k {
                    return Some(f[4].to_vec());
                }
            }
        }
        None
    }
    /// task_meet_send TOPIC AGENTS : the meeting's question over hc to each agent's tab (the one it took the card in, else its
    /// bound one; not this tab), keyed by the card's last line, in TIER (#305: a meeting called, now; patrol asking again, "": queued): (MS, the JSON items; ML, a line each)
    pub(super) fn meet_send(&self, topic: &[u8], agents: &[B], tier: &str, summon: bool) -> (B, B) {
        let (ch, tabs) = self.tabs();
        let lc = self.data().iter().filter(|&&c| c == b'\n').count();
        let k = bb!("task:", self.tn, ":", n(self.tt), ":", n(lc));
        let xe: &[u8] = if ["。", "！", "？"].iter().any(|e| topic.ends_with(e.as_bytes())) { b"" } else { "。".as_bytes() };
        // (#693: "分工。" alone does not say of what)
        let card = if topic == "分工".as_bytes() { bb!("這張卡：", self.card().title_done().0, "。") } else { B::new() };
        let (mut ms, mut ml) = (B::new(), B::new());
        for g in agents {
            let mut t = tabs.iter().find(|(t, a)| a == g && !t.is_empty()).map(|x| x.0.clone()).or_else(|| self.sh.agent_tab_in(g, &ch)).unwrap_or_default();
            let mut ok = false;
            let chs = if ch.is_empty() { B::new() } else { bb!(ch, " #") };
            let ask = |t: &[u8]| bb!("[#", chs, self.tn, "] 開會：", topic, xe, card, "請用 kit task say ", self.tn, self.task_on(t), " --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。沒有終端機就用 kit-task 的 reply，卡號 ", self.tn, "。");
            if t.is_empty() && summon {
                if let Some(x) = self.summon(g, &ch, &ask(b"")) {
                    (t, ok) = (x, true);
                }
            }
            if !ok && !t.is_empty() && t != self.htab {
                let msg = ask(&t);
                if self.hc_here() && self.sh.tell_tier(tier, &t, &msg, Some(&k), None) {
                    ok = true;
                } else {
                    self.warn(bb!("沒送到 ", t, "（已經記在任務 #", self.tn, " 了）"));
                }
            }
            if !ms.is_empty() {
                ms.extend_from_slice(b", ");
            }
            ms.extend_from_slice(&bb!("{\"agent\": ", json_s(g), ", \"tab\": ", json_or_null(&t), ", \"sent\": ", if ok { "true" } else { "false" }, "}"));
            if !ml.is_empty() {
                ml.push(b'\n');
            }
            ml.extend_from_slice(&bb!("  問 ", g, if ok { bb!("（送給 ", t, "）") } else { "（沒送到）".as_bytes().to_vec() }));
        }
        (ms, ml)
    }
    /// meet_unqueue M : meeting M closed: its question still queued for a member who has not had it yet, dropped
    pub(super) fn meet_unqueue(&self, m: i64) {
        let d = self.data();
        let (mut i, mut nr) = (0, 0);
        let mut hit = None;
        for l in lines(&d) {
            nr += 1;
            let (f, ok) = fields(l);
            if ok && f[1] == b"meet" {
                i += 1;
                if i == m {
                    hit = Some((f[0].to_vec(), nr, fd(&f, 5).to_vec()));
                    break;
                }
            }
        }
        let Some((t0, nr, ex)) = hit else { return };
        self.unsummon(&ex);
        if !self.hc_here() || !self.sh.hc_has("unqueue", "") {
            return;
        }
        let k = bb!("task:", self.tn, ":", t0, ":", n(nr));
        self.unqueue(std::slice::from_ref(&k));
        for a in ex.split(|&c| c == b',').filter(|a| a.iter().any(|&c| !is_space(c))) {
            let t = if a.contains(&b'/') { Some(a.to_vec()) } else { self.atab(a) };
            if let Some(t) = t {
                self.sh.hc_code(&[b"unqueue", &t, b"--key", &k]);
            }
        }
    }
    /// (#570) agent G asked to a meeting with none of its cells open: when this machine has Herdr (herdr-app) and G an agent
    /// file, a tab for it opened in the shown space as the Agents panel's 放到 space does (kit open claude --agent G, its folder
    /// ~/agents/G, its bot's icon), the question its first message; noted in notes/summoned.tsv (tab, cell, agent, card, when)
    /// for unsummon. Three open at most; none for a role on the approvers' list, held or root's (Sh::no_summon). None: not opened
    /// (the caller says 沒送到 as before).
    fn summon(&self, g: &[u8], ch: &[u8], msg: &[u8]) -> Option<B> {
        // (t1h on c66f4b7c) never a reviewer, security or root cell opened here as jay: those go only where the list says
        if self.sh.no_summon(g, ch) {
            return None;
        }
        let app = crate::sh::in_path("herdr-app")?;
        let mut ck = crate::check::Ck::from_env();
        let f = ck.find_item(b"agent", g).ok()??;
        let sf = self.sh.conf.join("notes").join("summoned.tsv");
        let now = self.sh.now();
        // shortcut: a tab closed by hand stays counted for 2 h (no ask to Herdr whether it is still there), enough for a meeting
        let open = lines(&crate::nf::read(&sf).unwrap_or_default()).filter(|l| l.split(|&c| c == b'\t').nth(4).and_then(|x| s(x).parse::<i64>().ok()).is_some_and(|at| now - at < 7200)).count();
        if open >= 3 {
            self.warn(bb!("沒開 ", g, "：kit 開會叫進來的分頁已經有 3 個還開著"));
            return None;
        }
        let bot = crate::agents::fm_val(&crate::agents::fm_of(&f).0, b"bot").into_iter().next().unwrap_or_default();
        let icon = if bot.is_empty() { b"null".to_vec() } else { json_s(&bb!("data/kit/bots/v2/", bot.split(|&c| c == b' ').collect::<Vec<_>>().join(&b'-'), ".icon.svg")) };
        let dir = PathBuf::from(std::env::var_os("HOME")?).join("agents").join(s(g));
        crate::nf::create_dir_all(&dir).ok()?;
        let a = bb!("{\"name\": ", json_s(g), ", \"folder\": ", json_s(dir.to_string_lossy().as_bytes()), ", \"argv\": [\"kit\", \"open\", \"claude\", \"--agent\", ", json_s(g), ", \"--tab-env\", \"HC_TERMINAL_ID\"], \"task\": ", json_s(msg), ", \"focus\": false, \"icon\": ", icon, "}");
        let o = crate::sh::cmd_out(&app.to_string_lossy(), &["do", "tab.new", &s(&a)])?;
        let get = |k: &[u8]| crate::push::json_get(&o, k).flatten().map(|v| v.strip_prefix(b"\"").and_then(|v| v.strip_suffix(b"\"")).unwrap_or(&v).to_vec()).filter(|v| !v.is_empty());
        let (tab, t) = (get(b"tab")?, get(b"terminal")?);
        let _ = crate::nf::create_dir_all(sf.parent()?);
        let _ = crate::nf::OpenOptions::new().create(true).append(true).open(&sf).and_then(|mut w| std::io::Write::write_all(&mut w, &bb!(tab, "\t", t, "\t", g, "\t", self.tn, "\t", n(now), "\n")));
        Some(t)
    }
    /// (#570) meeting closed, its members EX: a tab summon opened for one of them on this card closed (herdr-app do tab.close)
    /// when that agent has no action left open on any card; its line dropped either way (one given work stays open)
    fn unsummon(&self, ex: &[u8]) {
        let sf = self.sh.conf.join("notes").join("summoned.tsv");
        let Ok(d) = crate::nf::read(&sf) else { return };
        let mem: Vec<&[u8]> = ex.split(|&c| c == b',').collect();
        let (mut keep, mut hit) = (B::new(), false);
        let mut acts = None;
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f.len() < 5 || f[3] != self.tn.as_slice() || !mem.contains(&f[2]) {
                keep.extend_from_slice(&bb!(l, "\n"));
                continue;
            }
            hit = true;
            let a = acts.get_or_insert_with(|| crate::Kit::from_env().open_acts());
            if !a.iter().any(|x| x.2 .0 == f[2] || cell_same(&x.2 .1, f[1])) {
                if let Some(app) = crate::sh::in_path("herdr-app") {
                    let _ = crate::sh::cmd_out(&app.to_string_lossy(), &["do", "tab.close", &s(&bb!("{\"id\": ", json_s(f[0]), "}"))]);
                }
            }
        }
        if hit {
            let _ = crate::nf::write(&sf, keep);
        }
    }

    // ---------- the channel's lines ----------
    fn chan_file(&self, ch: &[u8]) -> PathBuf {
        self.sh.conf.join("notes/channels").join(p(&bb!(ch, ".tsv")))
    }
    /// CHAN_AWK's messages (say and reply lines) of channel CH: (kind, agent, tab, text) each
    pub(super) fn chan_msgs(&self, ch: &[u8]) -> Vec<(B, B, B, B)> {
        let d = crate::nf::read(self.chan_file(ch)).unwrap_or_default();
        lines(&d)
            .filter_map(|l| {
                let (f, ok) = fields(l);
                (ok && (f[1] == b"say" || f[1] == b"reply")).then(|| (f[1].to_vec(), f[2].to_vec(), f[3].to_vec(), f[4].to_vec()))
            })
            .collect()
    }
    /// chan_msg NAME ID : that message (kind, agent, tab, text), else usage or not_found
    pub(super) fn chan_msg(&self, ch: &[u8], id: &[u8]) -> R<(B, B, B, B)> {
        if !digits(id) {
            return die("usage", bb!("訊息編號只能是數字：", id));
        }
        let m = self.chan_msgs(ch);
        if id.len() > 9 || n10(id) < 1 || n10(id) as usize > m.len() {
            return die("not_found", bb!("頻道 #", ch, " 沒有訊息 #", id, "（打 kit channel show ", ch, " 看有哪些）"));
        }
        Ok(m[n10(id) as usize - 1].clone())
    }
    /// a line on channel CH's log (task_add there, as this tab)
    pub(super) fn chan_add(&mut self, ch: &[u8], kind: &[u8], text: &[u8], extra: &[u8]) -> R<()> {
        let _ = crate::nf::create_dir_all(self.sh.conf.join("notes/channels"));
        let cf = self.chan_file(ch);
        let tf = std::mem::replace(&mut self.tf, cf);
        let r = self.add(kind, text, extra, None, b"");
        self.tf = tf;
        r
    }
    /// chan_reply NAME ID TEXT : a reply to message ID (MSG: chan_msg's), its asker told over hc (its tab, else its agent's; not this tab)
    pub(super) fn chan_reply(&mut self, ch: &[u8], id: &[u8], text: &[u8], msg: &(B, B, B, B)) -> R<()> {
        self.chan_add(ch, b"reply", text, id)?;
        let cr = self.chan_msgs(ch).len();
        let mut t = msg.2.clone();
        if t.is_empty() {
            t = self.sh.agent_tab_in(&msg.1, ch).unwrap_or_default();
        }
        if t == self.htab || t.is_empty() {
            return Ok(());
        }
        let who = if !self.hagent.is_empty() { self.hagent.clone() } else if !self.htab.is_empty() { self.htab.clone() } else { "使用者".as_bytes().to_vec() };
        if !(self.hc_here() && self.sh.tell_tier("now", &t, &bb!("[#", ch, "] ", who, " 回你的 #", id, "：", text), Some(&bb!("chan:", ch, ":", n(cr))), None)) {
            self.warn(bb!("沒送到 ", t, "（回答已經記在 #", ch, " 了）"));
        }
        Ok(())
    }
    /// split_chan CH N TEXT : the channel's 開工 line for card N answered TEXT (its taker told over hc); none: nothing
    pub(super) fn split_chan(&mut self, ch: &[u8], tn: &[u8], text: &[u8]) {
        if ch.is_empty() {
            return;
        }
        let d = crate::nf::read(self.chan_file(ch)).unwrap_or_default();
        let pfx = bb!("[#", ch, " #", tn, "] 開工：");
        let (mut c, mut k) = (0usize, 0usize);
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let (k2, x) = (fd(&f, 1), fd(&f, 4));
            if k2 == b"say" || k2 == b"reply" {
                c += 1;
                if k2 == b"say" && x.starts_with(&pfx) {
                    k = c;
                }
            }
        }
        if k == 0 {
            return;
        }
        let c = n(k);
        if let Ok(m) = self.chan_msg(ch, &c) {
            let _ = self.chan_reply(ch, &c, text, &m);
        }
    }

    // ---------- the split-work meeting ----------
    /// split_open : the card's due split (task_split), as the tab that took it (this Run's): a meeting 分工 with the channel's
    /// other members and a line in the channel; made already (an action naming who does it): no meeting, the channel hears who
    /// does what; held already, an event's card, no one else: none. Then a splitend line, but for the meeting
    pub(super) fn split_open(&mut self) -> R<()> {
        let ch = self.chan();
        let a = if ch.is_empty() { Vec::new() } else { self.split_members(&ch, &self.hagent.clone()) };
        let d = self.data();
        let mut ti = B::new();
        let (mut held, mut m) = (false, B::new());
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if fd(&f, 1) == b"new" || (fd(&f, 1) == b"set" && fd(&f, 5) == b"title") {
                ti = fd(&f, 4).to_vec();
            }
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if (f[1] == b"meet" && f[4] == "分工".as_bytes()) || (f[1] == b"set" && fd(&f, 5) == b"event") {
                held = true;
            } else if f[1] == b"act" && fd(&f, 5).iter().position(|&c| c == b'|').is_some_and(|i| i + 1 < fd(&f, 5).len()) {
                let e = fd(&f, 5);
                let x = &e[e.iter().position(|&c| c == b'|').unwrap() + 1..];
                if !m.is_empty() {
                    m.extend_from_slice("、".as_bytes());
                }
                m.extend_from_slice(&bb!(f[4], "（", x, "）"));
            }
        }
        if ch.is_empty() || a.is_empty() || held {
            return self.add(b"splitend", b"", b"", None, b"");
        }
        let tn = self.tn.clone();
        if !m.is_empty() {
            self.add(b"splitend", &m, b"", None, b"")?;
            let _ = self.chan_add(&ch, b"say", &bb!("[#", ch, " #", tn, "] 開工：", ti, "。分工：", m), b"");
            return Ok(());
        }
        let aj = a.join(&b","[..]);
        self.add(b"meet", "分工".as_bytes(), &aj, None, b"")?;
        self.meet_send("分工".as_bytes(), &a, "now", false);
        let _ = self.chan_add(&ch, b"say", &bb!("[#", ch, " #", tn, "] 開工：", ti, "。請回自己接哪塊：kit task act ", tn, " \"…\" --agent <你>，或 kit task say ", tn, " --kind reply 回意見"), b"");
        Ok(())
    }
}

/// split_due (this tab's stopcheck): the splits due on cards this tab took (task_split), card not done: opened now, each as the
/// tab that took it (its agent then); true when one was
pub fn split_due(sh: &Sh, htab: &[u8]) -> bool {
    let k = crate::Kit { conf: sh.conf.clone(), now: 0.0 };
    let mut any = false;
    for (id, d) in k.task_files().into_iter().rev() {
        let (mut due, mut ag, mut tb, mut dn) = (false, B::new(), B::new(), false);
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            match f[1] {
                b"splitdue" => (due, ag, tb) = (num_pos(f[0]), f[2].to_vec(), f[3].to_vec()),
                b"splitend" => due = false,
                b"meet" if f[4] == "分工".as_bytes() => due = false,
                b"done" => dn = true,
                b"set" if fd(&f, 5) == b"state" => dn = f[4] == b"done",
                _ => {}
            }
        }
        if !due || dn || tb != htab || htab.is_empty() {
            continue;
        }
        any = true;
        let mut r = Run::new(sh, true, false);
        r.tn = id.clone();
        r.tf = r.td.join(format!("{}.tsv", s(&id)));
        r.htab = tb;
        r.hagent = ag;
        let _ = r.split_open();
    }
    any
}
fn num_pos(t: &[u8]) -> bool {
    crate::awk::num(t) != 0.0
}

/// split_close : each "id US splitx US m US channel" of LEFT (a meeting 分工 no one answered in ten minutes): closed 沒人回，照原計畫,
/// its channel line said so too (as this tab)
pub fn split_close(sh: &Sh, left: &[B]) {
    for l in left {
        let f: Vec<&[u8]> = l.split(|&c| c == 0x1f).collect();
        if fd(&f, 1) != b"splitx" {
            continue;
        }
        let mut r = Run::new(sh, true, false);
        if r.here_tab().is_err() {
            continue;
        }
        let id = fd(&f, 0).to_vec();
        r.tn = id.clone();
        r.tf = r.td.join(format!("{}.tsv", s(&id)));
        let m = n10(fd(&f, 2));
        if r.add(b"meetend", "沒人回，照原計畫".as_bytes(), &n(m), None, b"").is_err() {
            continue;
        }
        r.meet_unqueue(m);
        r.split_chan(fd(&f, 3), &id, "分工：沒人回，照原計畫".as_bytes());
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn base64() {
        for x in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0xff, 0x00, 0x89]] {
            assert_eq!(unb64(&b64(x)).as_deref(), Some(x));
        }
        assert_eq!(b64(b"foob"), b"Zm9vYg==");
        assert_eq!(unb64(b"Zm9v\nYg=="), Some(b"foob".to_vec()));
        assert!(unb64(b"Zm9").is_none() && unb64(b"Zg==Zg==").is_none());
    }
}
