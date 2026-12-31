//! (#629) a card's recurring rules (jay 12/18: some cards are upkeep that comes back, not done once): kit task act N "…" --every
//! <spec> records one (every: the action's words, "<spec>|<owner>"); each round opens an action with those words for its owner
//! on the same card and wakes it (everyrun "R|K"; K 0: the round skipped, the last one still open, or --fresh's not cleared); kit task every N R stop ends
//! it (everystop, R). Time specs fire from the patrol of the machine with the cards, on:<name> from kit event on <name>.
//! --fresh ("<spec>|<owner>|fresh", #641): each round sends /clear to the owner's Claude first, so no words read in one round
//! (another's, maybe written to steer it) carry into the next; compacting would keep them.

use super::*;
use crate::card::Line;
use crate::llm::{app_does, Llm};
use super::ev::card_done;

pub(crate) enum Spec {
    /// every so many seconds, from the last round (a round missed while asleep: one, not many)
    Gap(i64),
    /// at H:M on the days in the mask (bit 0 Monday … bit 6 Sunday), local time
    At(i64, i64, u8),
    On(B),
}

const DAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

pub(crate) fn spec(x: &[u8]) -> Option<Spec> {
    if let Some(nm) = x.strip_prefix(b"on:") {
        let ok = !nm.is_empty() && nm.len() <= 40 && nm.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        return ok.then(|| Spec::On(nm.to_vec()));
    }
    if let Some(&u) = x.last().filter(|u| b"mhd".contains(u)) {
        let v = &x[..x.len() - 1];
        if v.is_empty() || v.len() > 6 || !digits(v) {
            return None;
        }
        let s = n10(v) * match u { b'm' => 60, b'h' => 3600, _ => 86400 };
        return (600..=30 * 86400).contains(&s).then_some(Spec::Gap(s));
    }
    let st = s(x);
    let (days, t) = match st.split_once(' ') {
        None => (0x7f, st.as_str()),
        Some(("平日", t)) => (0x1f, t),
        Some((d, t)) => (1u8 << DAYS.iter().position(|w| d.strip_prefix("週") == Some(*w))?, t),
    };
    let (h, m) = hhmm(t.as_bytes())?;
    Some(Spec::At(h, m, days))
}

/// the spec in words: 每 30 分、每小時、每天、每週、每天 06:30、平日 06:30、每週一 09:00、每次 on:x
pub(crate) fn words(x: &[u8]) -> B {
    match spec(x) {
        Some(Spec::Gap(g)) => match g {
            3600 => "每小時".into(),
            86400 => "每天".into(),
            604800 => "每週".into(),
            g if g % 86400 == 0 => format!("每 {} 天", g / 86400).into_bytes(),
            g if g % 3600 == 0 => format!("每 {} 小時", g / 3600).into_bytes(),
            g => format!("每 {} 分", g / 60).into_bytes(),
        },
        Some(Spec::At(h, m, d)) => {
            let w = match d {
                0x7f => "每天".to_string(),
                0x1f => "平日".to_string(),
                d => format!("每週{}", DAYS[d.trailing_zeros() as usize]),
            };
            format!("{w} {h:02}:{m:02}").into_bytes()
        }
        Some(Spec::On(nm)) => bb!("每次 on:", nm),
        None => x.to_vec(),
    }
}

/// the next round after BASE (unix seconds); on: none
pub(crate) fn next(x: &[u8], base: i64) -> Option<i64> {
    match spec(x)? {
        Spec::Gap(g) => Some(base + g),
        Spec::At(h, m, days) => {
            let v = crate::sh::date_at(base, "+%H %M %S %u")?;
            let f: Vec<i64> = v.split_whitespace().map(|w| n10(w.as_bytes())).collect();
            let (hh, mm, ss, u) = (*f.first()?, *f.get(1)?, *f.get(2)?, *f.get(3)?);
            let mid = base - hh * 3600 - mm * 60 - ss;
            // shortcut: a day is 86400 here, so a DST change moves a round by an hour; the offices are in Taiwan and UTC (no DST)
            (0..8).map(|d| (d, mid + d * 86400 + h * 3600 + m * 60)).find(|&(d, t)| t > base && days & (1 << ((u - 1 + d) % 7)) != 0).map(|x| x.1)
        }
        Spec::On(_) => None,
    }
}

pub(crate) struct Rule {
    pub r: i64,
    pub text: B,
    pub spec: B,
    pub owner: B,
    pub fresh: bool,
    /// the last round's time (the rule's own time before any) and its action (0: none)
    pub last: i64,
    pub k: i64,
    pub stop: Option<B>,
}

/// the card's rules, in the order written
pub(crate) fn rules<'x>(ls: impl Iterator<Item = &'x Line>) -> Vec<Rule> {
    let mut o: Vec<Rule> = Vec::new();
    for l in ls {
        let at = n10(&l.t);
        match l.k.as_slice() {
            b"every" => {
                let mut f = l.e.split(|&c| c == b'|');
                let (sp, ow, fr) = (f.next().unwrap_or_default(), f.next().unwrap_or_default(), f.next() == Some(b"fresh"));
                o.push(Rule { r: o.len() as i64 + 1, text: l.x.clone(), spec: sp.to_vec(), owner: ow.to_vec(), fresh: fr, last: at, k: 0, stop: None });
            }
            b"everyrun" | b"everystop" => {
                let (r, k) = (k0(pbar(&l.e, 1)), k0(pbar(&l.e, 2)).unwrap_or(0));
                let Some(x) = r.and_then(|r| o.get_mut(r as usize - 1)) else { continue };
                if l.k == b"everystop" {
                    x.stop = Some(l.x.clone());
                } else {
                    x.last = at;
                    if k > 0 {
                        x.k = k;
                    }
                }
            }
            _ => {}
        }
    }
    o
}
pub(crate) fn rules_of(d: &[u8]) -> Vec<Rule> {
    let ls: Vec<Line> = lines(d).filter_map(Line::parse).collect();
    rules(ls.iter())
}

/// (#956) the card's rules not stopped: a card with one is not done (nothing closes it on its own, kit task done says which to
/// stop first; closed, no round ever opened again and no one was told: 11 cards, 12/18-22)
pub(crate) fn live(d: &[u8]) -> Vec<Rule> {
    if !has(d, b"\tevery\t") {
        return Vec::new();
    }
    rules_of(d).into_iter().filter(|x| x.stop.is_none()).collect()
}
/// 「定期 #1 …、定期 #2 …」
pub(super) fn names(v: &[Rule]) -> B {
    v.iter().map(|x| bb!("定期 #", n(x.r), " ", crate::sh::office_cut(&x.text, 60))).collect::<Vec<B>>().join("、".as_bytes())
}
/// a round not opened this long after its time: its owner told
const LATE: i64 = 1800;

fn when(t: i64) -> B {
    crate::sh::date_at(t, "+%m/%d %H:%M").unwrap_or_default().trim().as_bytes().to_vec()
}
/// 定期 #R：<text>（<spec in words> → owner；下次 …／停了：…）
pub(crate) fn line(x: &Rule) -> B {
    let tail = match (&x.stop, next(&x.spec, x.last)) {
        (Some(w), _) => bb!("停了：", w),
        (None, Some(t)) => bb!("下次 ", when(t)),
        (None, None) => B::new(),
    };
    bb!("定期 #", n(x.r), "：", x.text, "（", words(&x.spec), if x.fresh { "，先清脈絡" } else { "" }, " → ", x.owner, if tail.is_empty() { B::new() } else { bb!("；", tail) }, "）")
}
pub(crate) fn json(x: &Rule) -> B {
    let nx = if x.stop.is_some() { None } else { next(&x.spec, x.last) };
    bb!(
        "{\"r\": ", n(x.r), ", \"text\": ", json_s(&x.text), ", \"spec\": ", json_s(&x.spec), ", \"words\": ", json_s(&words(&x.spec)), ", \"agent\": ", json_s(&x.owner), ", \"fresh\": ", if x.fresh { "true" } else { "false" },
        ", \"next\": ", nx.map_or(b"null".to_vec(), |t| bb!(n(t), "000")), ", \"stopped\": ", x.stop.as_ref().map_or(b"null".to_vec(), |w| json_s(w)), "}"
    )
}

impl Run<'_> {
    /// kit task act N "…" --every SPEC [--agent X]: a rule, not an action
    pub(super) fn every_new(&mut self) -> R<()> {
        if !self.wt.is_empty() || !self.aft.is_empty() || !self.eta.is_empty() || !self.ntx.is_empty() {
            return die("usage", "--every 不能跟 --wait、--after、--eta、--text 一起用：每一輪開的行動照常叫醒給的那格".into());
        }
        let sp = self.evy.clone();
        if spec(&sp).is_none() {
            return die("usage", bb!("--every 寫成 30m、2h、7d（10 分到 30 天）、HH:MM（每天）、平日 HH:MM、週一 HH:MM（每週，週一到週日）或 on:<名字>（每次 kit event on <名字> done）：", sp));
        }
        let (tx, _) = self.task_text(&self.w1, TASK_MAX, false)?;
        let mut to = self.to.clone();
        if to.is_empty() {
            // the cell, not the agent's name (as who_me: a name can be a channel or another cell's too)
            to = if self.htab.is_empty() { self.hagent.clone() } else { self.htab.clone() };
        }
        if to.is_empty() {
            return die("usage", "定期的行動要給誰：加 --agent <格或角色>".into());
        }
        let far;
        if !self.to.is_empty() {
            self.owner_or_die(&to)?;
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
            self.shell_or_die(&to)?;
            self.root_or_die(&to, &tx)?;
            far = self.far_or_die(&to, &tx)?;
        } else {
            far = self.me_far("還沒記")?; // (#1061)
        }
        self.add(b"every", &tx, &bb!(sp, "|", to, if self.fresh { "|fresh" } else { "" }), None, b"")?;
        let rs = rules_of(&self.data());
        let Some(x) = rs.last() else { return Ok(()) };
        self.far_note(&bb!("定期 #", n(x.r)), &to, &far)?;
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"every\": ", json(x), "}"));
        } else {
            let nx = next(&x.spec, x.last).map_or(B::new(), |t| bb!("；下次 ", when(t)));
            self.say(bb!("任務 #", self.tn, " 記下定期 #", n(x.r), "：", tx, "（", words(&sp), if self.fresh { "，每輪先清脈絡" } else { "" }, "，給 ", to, nx, "）。每一輪在這張卡開一項給它；停：kit task every ", self.tn, " ", n(x.r), " stop --why \"…\""));
            // (#492 action 357) another live on: rule here for the same event: each event opens one action per rule
            // (#643: ask-cook had #16 for a cell gone and #31 for the one after it)
            if sp.starts_with(b"on:") {
                for o in rs.iter().filter(|o| o.r != x.r && o.stop.is_none() && o.spec == sp) {
                    self.warn(bb!("提醒：定期 #", n(o.r), " 也是 ", sp, "（給 ", o.owner, "），每次這個事件會開兩項；只要一項就停掉舊的：kit task every ", self.tn, " ", n(o.r), " stop --why \"…\""));
                }
            }
        }
        Ok(())
    }

    /// kit task every N [R stop --why …]
    pub(super) fn every_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let rs = rules_of(&self.data());
        if self.np == 1 {
            if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"every\": [", rs.iter().map(json).collect::<Vec<B>>().join(&b", "[..]), "]}"));
            } else if rs.is_empty() {
                self.say(bb!("任務 #", self.tn, " 沒有定期的行動（記一條：kit task act ", self.tn, " \"…\" --every 7d --agent <格>）"));
            } else {
                for x in &rs {
                    self.say(line(x));
                }
            }
            return Ok(());
        }
        if !(self.np == 3 && self.p3 == b"stop") || self.wy.is_empty() {
            return die("usage", "用法：kit task every N（列出）｜kit task every N R stop --why \"為什麼不再做\"".into());
        }
        let r = self.p2.clone();
        let Some(x) = rs.iter().find(|x| digits(&r) && r.len() <= 9 && x.r == n10(&r)) else {
            return die("not_found", bb!("任務 #", self.tn, " 沒有定期 #", r));
        };
        if x.stop.is_some() {
            return die("exists", bb!("任務 #", self.tn, " 的定期 #", n(x.r), " 已經停了"));
        }
        let (why, _) = self.task_text(&self.wy.clone(), PEND_MAX, true)?;
        let (rr, tx) = (x.r, x.text.clone());
        self.add(b"everystop", &why, &n(rr), None, b"")?;
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"r\": ", n(rr), ", \"stopped\": true}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 的定期 #", n(rr), " 停了：", tx, "（開過、沒做完的行動照舊在卡上）"));
        }
        Ok(())
    }

    // Check before handling the previous round, clearing input or opening an action.
    fn every_unconfirmed(&mut self, x: &Rule) -> bool {
        if !crate::card::unbound_management(&x.owner, b"") && self.sh.management_redirect(&x.owner).is_none() {
            return false;
        }
        let text = bb!("定期 #", n(x.r), " 管理格尚未確認交接，保留原規則，未開新行動");
        if !self.said_round(x.r, &text) {
            let _ = self.notice(&text, b"");
        }
        true
    }

    /// one round of rule R on the card self.tn: its action opened for its owner (woken as any action given), TEXT its words;
    /// the action's number, none when it could not be opened, or FRESH and its conversation not cleared (said)
    fn every_open(&mut self, r: i64, text: &[u8], owner: &[u8], fresh: bool) -> Option<i64> {
        if fresh && !self.every_clear(r, owner) {
            return None;
        }
        let mut sub = Run::new(self.sh, true, true);
        sub.nohold = true; // (#962: a timed round is held before it opens, an event's never)
        let ok = sub.task(&[b"act".to_vec(), self.tn.clone(), text.to_vec(), b"--agent".to_vec(), owner.to_vec()]).is_ok();
        let k = sub.nact;
        let rec = if ok {
            self.add(b"everyrun", b"", &bb!(n(r), "|", n(k)), None, b"")
        } else {
            let t = bb!("定期 #", n(r), " 這輪開不了行動給 ", owner, "（kit task act 被擋）：看 kit task every ", self.tn);
            if self.said_round(r, &t) { Ok(()) } else { self.notice(&t, b"") } // (tried again each patrol: said once a round)
        };
        (ok && rec.is_ok()).then_some(k)
    }

    /// a line starting with T on the card since rule R's last round
    fn said_round(&self, r: i64, t: &[u8]) -> bool {
        let (d, run) = (self.data(), bb!(n(r), "|"));
        let mut said = false;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"everyrun" && fd(&f, 5).starts_with(&run) {
                said = false;
            } else if ok {
                said |= fd(&f, 4).starts_with(t);
            }
        }
        said
    }

    /// (#956) rule X's round due at AT still not opened LATE after: said on the card to its owner, the supervisor when the owner
    /// cannot be told; once a round
    fn every_late(&mut self, x: &Rule, at: i64) {
        let h = bb!("定期 #", n(x.r), " 過了時間還沒開");
        if self.said_round(x.r, &h) {
            return;
        }
        let t = bb!(h, "（原定 ", when(at), "，給 ", x.owner, "）：這輪請自己補做，再看為什麼開不了（kit task every ", self.tn, "）；這格不在了就停掉、重記一條");
        let (b, ok) = self.sh.boss();
        let tn = self.tn.clone();
        let mut to = vec![x.owner.clone()];
        to.extend(ok.then_some(b).filter(|b| *b != x.owner));
        if !to.iter().any(|w| self.kit_sub(&[&b"task"[..], b"say", &tn, b"--to", w, &t], &[("TASK_KEY", &bb!("task:", tn, ":patrol")[..])], false, true) == 0) {
            let _ = self.notice(&t, b"");
        }
    }

    /// (#693: the office's own round and its question to every cell not opened for 3 days, waiting for another card's action, and
    /// nobody told) rule X not opened twice in a row, its last round K still open: said to its owner, once till one opens
    fn every_held(&mut self, x: &Rule) {
        let (d, run) = (self.data(), bb!(n(x.r), "|"));
        let skipped = lines(&d).filter_map(|l| Some(fields(l)).filter(|(f, ok)| *ok && f[1] == b"everyrun").and_then(|(f, _)| fd(&f, 5).strip_prefix(&run[..]).map(|k| k == b"0"))).collect::<Vec<_>>();
        // (the 2nd, once: 41 in a row has been)
        if skipped.iter().rev().take_while(|z| **z).count() != 2 {
            return;
        }
        let t = bb!("定期 #", n(x.r), " 停住了：行動 #", n(x.k), " 沒做完，後面每一輪都不開。還在等就改成有時間的（--wait \"time:MM/DD HH:MM\"）或放掉（drop --why），下一輪才會開");
        let tn = self.tn.clone();
        if self.kit_sub(&[&b"task"[..], b"say", &tn, b"--to", &x.owner, &t], &[("TASK_KEY", &bb!("task:", tn, ":patrol")[..])], false, true) != 0 {
            let _ = self.notice(&t, b"");
        }
    }

    /// OWNER as hc ls has it: its address, agent, status
    fn cell(&self, owner: &[u8]) -> Option<[B; 3]> {
        let (_, o, _) = self.sh.hc(&[b"ls", b"--json"]);
        let mut rows: std::collections::BTreeMap<B, [B; 3]> = std::collections::BTreeMap::new();
        for (p, v) in crate::sh::leaves(&o) {
            if p.len() == 3 && p[0] == b"terminals" {
                if let Some(i) = [&b"address"[..], b"agent", b"status"].iter().position(|k| p[2] == *k) {
                    rows.entry(p[1].clone()).or_default()[i] = crate::office::unq(&v);
                }
            }
        }
        rows.into_values().find(|x| x[0] == owner)
    }

    /// the round of rule X still open (0: none): its own last, or one with its words of the same cell. A rule whose time was
    /// changed is a new one, its old one stopped: that one's last round is the same work (#910: opened again 5 hours after)
    fn every_before(&self, x: &Rule) -> i64 {
        if x.k > 0 && !self.act_done(x.k) {
            return x.k;
        }
        self.task_open().into_iter().filter(|o| o.1 == x.owner && o.3 == x.text).map(|o| o.0).max().unwrap_or(0)
    }

    /// a --fresh rule's rounds still open though its cell stopped (one with only MCP tools cannot mark it done, #854) and
    /// wait for nothing: dropped, said why, or no timed round ever comes after (an event's pile up). 10 minutes on: a round just opened is not yet at work
    fn every_end(&mut self, x: &Rule, now: i64) -> bool {
        if !x.fresh || now - x.last < 600 || !self.cell(&x.owner).is_some_and(|c| matches!(c[2].as_slice(), b"idle" | b"done")) {
            return false;
        }
        // its rounds only (its words, an event's note after them), still that cell's: one given to another cell is not its to end
        let note = bb!(x.text, "：");
        let ks: Vec<i64> = self.task_open().into_iter().filter(|o| o.1 == x.owner && o.2.is_empty() && (o.3 == x.text || o.3.starts_with(&note))).map(|o| o.0).collect();
        let why = "那格停下來了，沒記做完；新的一輪會先清脈絡，不接著做".as_bytes().to_vec();
        for k in ks {
            // (#854: 11 rounds ended at once were 11 messages to the rule's cell: on the card only)
            let mut sub = Run::new(self.sh, true, true);
            sub.told = true;
            let _ = sub.task(&[b"act".to_vec(), self.tn.clone(), n(k), b"drop".to_vec(), b"--why".to_vec(), why.clone()]);
        }
        self.act_done(x.k)
    }

    /// --fresh's: /clear typed to OWNER's Claude before the round wakes it. False: not cleared (at work, at a prompt, not
    /// Claude, gone), so the round is not opened (#854, t10v: what it is to read would join the last round's words); said on the card
    fn every_clear(&mut self, r: i64, owner: &[u8]) -> bool {
        let no;
        let why: &str = match self.cell(owner) {
            // (GPT is there in its place: opened again for it, which takes longer than this may. The next time this rule is looked at,
            // a minute on, the round opens; said only when that did not do)
            Some([_, _, st]) if matches!(st.as_slice(), b"idle" | b"done") && crate::swap::gpt_in(self.sh, owner) => {
                let done = || crate::swap::cleared(self.sh, owner);
                if done() || (crate::swap::fresh_run(self.sh, owner, crate::swap::CLEARED) && done()) {
                    return true;
                }
                let Some(w) = crate::swap::fresh_no(self.sh, owner) else { return false };
                no = format!("GPT 開不成新對話：{w}");
                &no
            }
            Some([_, a, _]) if !app_does(&a, Llm::cleared_by_kit) => "不是 Claude 格",
            Some([_, _, st]) if st == b"working" => "正在做事，不打斷",
            Some([_, _, st]) if !matches!(st.as_slice(), b"idle" | b"done") => "不是停在輸入框",
            // typed as is, not as this cell: in hc's <hc from=…> it is only words to Claude (12/19: nothing cleared)
            Some(_) if crate::relaunch::hc_anon(self.sh, &[b"send", owner, b"/clear"]) => return true,
            Some(_) => "送 /clear 失敗",
            None => "找不到這一格",
        };
        // once for the same reason, till a round opens: an event not taken is sent again every minute or so
        let (t, d) = (bb!("定期 #", n(r), " 這輪沒開：清不掉脈絡（", owner, "：", why, "）"), self.data());
        let (opened, mut said) = (bb!(n(r), "|"), false);
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"everyrun" && fd(&f, 5).strip_prefix(&opened[..]).is_some_and(|k| k != b"0") {
                said = false;
            } else if ok && f[1] == b"notice" && fd(&f, 4).starts_with(&bb!("定期 #", n(r), " 這輪沒開：清不掉")) {
                said = fd(&f, 4) == t;
            }
        }
        if !said {
            let _ = self.notice(&t, b"");
        }
        false
    }

    /// the patrol's: each rule not stopped, with a time whose round is due: one action (the last one still open: none, said once
    /// on the card for the round). A card closed with such a rule (before #956): open again first
    pub(crate) fn every_due(&mut self) {
        let k = crate::Kit::from_env();
        let now = self.sh.now();
        // (#962) a 先停 holds: the round stays due; over: one round of each, five a patrol, those never held besides
        let stop = all::stopped(self.sh);
        let mut room = if all::just_over(self.sh) { 5 } else { usize::MAX };
        for (id, d) in k.task_files() {
            let mut v = live(&d);
            if v.is_empty() {
                continue;
            }
            self.on_card(&id);
            // A held rule alone must not reopen a closed card or appear in the restart notice.
            v.retain(|x| !self.every_unconfirmed(x));
            if v.is_empty() {
                continue;
            }
            if card_done(&d) {
                if self.add(b"set", b"doing", b"state", None, b"").is_err() {
                    continue;
                }
                let _ = self.notice(&bb!("卡收了，但", names(&v), " 還沒停：改回 doing，照常每輪開。真的不再做就停掉那條再收"), b"");
                self.say(bb!("任務 #", id, " 收了但還有定期：改回 doing"));
            }
            for mut x in v {
                let Some(at) = next(&x.spec, x.last).filter(|&t| t <= now) else { continue };
                let free = room == usize::MAX || all::never(self.sh, &id, &d, &x.owner);
                if (room == 0 && !free) || stop.as_ref().is_some_and(|s| s.holds(self.sh, &id, &d, &x.owner)) {
                    continue;
                }
                x.k = self.every_before(&x);
                if x.k > 0 && !self.every_end(&x, now) {
                    let _ = self.add(b"everyrun", b"", &bb!(n(x.r), "|0"), None, b"");
                    let _ = self.notice(&bb!("定期 #", n(x.r), " 這輪沒開：上一項（行動 #", n(x.k), "）還沒做完"), b"");
                    self.every_held(&x);
                    continue;
                }
                if let Some(j) = self.every_open(x.r, &x.text, &x.owner, x.fresh) {
                    room -= usize::from(!free);
                    self.say(bb!("任務 #", id, " 定期 #", n(x.r), " 到了：開了行動 #", n(j), " 給 ", x.owner));
                } else if x.fresh {
                    let _ = self.add(b"everyrun", b"", &bb!(n(x.r), "|0"), None, b""); // (at its next time, not each patrol)
                } else if now - at >= LATE {
                    self.every_late(&x, at);
                }
            }
        }
    }

    /// kit event on NAME: each rule waiting for it on a card not done opens an action, the event's note after its words; how many, and
    /// how many skipped, and whether any --fresh rule needs a retry
    pub(super) fn every_on(&mut self, name: &[u8], note: &[u8], json: bool) -> (usize, usize, bool) {
        let mut retry = false;
        let k = crate::Kit::from_env();
        let (mut c, mut no) = (0, 0);
        for (id, d) in k.task_files() {
            if card_done(&d) {
                continue;
            }
            for x in rules_of(&d).into_iter().filter(|x| x.stop.is_none() && x.spec.strip_prefix(b"on:") == Some(name)) {
                self.tn = id.clone();
                self.tf = self.td.join(format!("{}.tsv", s(&id)));
                if self.every_unconfirmed(&x) {
                    no += 1;
                    if !json {
                        self.say(bb!("  任務 #", id, " 定期 #", n(x.r), "：管理格尚未確認交接，未開新行動"));
                    }
                    continue;
                }
                let _ = self.every_end(&x, self.sh.now());
                let tx = if note.is_empty() { x.text.clone() } else { self.task_text(&bb!(x.text, "：", note), TASK_MAX, true).map(|t| t.0).unwrap_or_else(|_| x.text.clone()) };
                if let Some(j) = self.every_open(x.r, &tx, &x.owner, x.fresh) {
                    c += 1;
                    if !json {
                        self.say(bb!("  任務 #", id, " 定期 #", n(x.r), "：開了行動 #", n(j), " 給 ", x.owner));
                    }
                } else if x.fresh {
                    retry = true;
                    no += 1;
                    if !json {
                        self.say(bb!("  任務 #", id, " 定期 #", n(x.r), "：這輪沒開（", x.owner, "；原因在卡上），過一下再送一次"));
                    }
                }
            }
        }
        (c, no, retry)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn specs() {
        assert!(matches!(spec(b"30m"), Some(Spec::Gap(1800))));
        assert!(matches!(spec(b"7d"), Some(Spec::Gap(604800))));
        assert!(spec(b"5m").is_none() && spec(b"31d").is_none() && spec(b"m").is_none() && spec(b"1w").is_none());
        assert!(matches!(spec("平日 06:30".as_bytes()), Some(Spec::At(6, 30, 0x1f))));
        assert!(matches!(spec("週一 09:00".as_bytes()), Some(Spec::At(9, 0, 1))));
        assert!(matches!(spec("週日 23:59".as_bytes()), Some(Spec::At(23, 59, 0x40))));
        assert!(matches!(spec(b"06:30"), Some(Spec::At(6, 30, 0x7f))));
        assert!(spec("週八 09:00".as_bytes()).is_none() && spec(b"24:00").is_none() && spec(b"on:A").is_none());
        assert!(matches!(spec(b"on:daily-report"), Some(Spec::On(_))));
        assert_eq!(s(&words(b"7d")), "每週");
        assert_eq!(s(&words(b"90m")), "每 90 分");
        assert_eq!(s(&words("週三 08:05".as_bytes())), "每週三 08:05");
        assert_eq!(s(&words(b"on:x")), "每次 on:x");
    }
}
