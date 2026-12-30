//! (#927, jay 12/22 「任務結合帳號跟model」「每個人都要能個結合 不是一套」) a card says which Claude model and account each one on it
//! works with: kit task set N claude <who|#K> --model M --account A (its member, or one action), kit task act … --model --account.
//! At a cell's stop the setting of what it does next is compared with what it runs on: another one is kept beside the tab's own
//! (tab.tsv claude.task), the tab restarted into it (relaunch.rs: idle only, the same conversation) and told to go on; nothing
//! set: back to the tab's own. Each change reads the whole conversation again, so what the cell can do as it is now goes first.
//! A reviewer's, security's and root's cell: only jay's own setting counts (who wrote the change must not choose its reviewer's model)
use crate::llm::{does, Llm};
use crate::sh::{cat, Sh, B};

pub(crate) const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
/// how the rows of relaunch.tsv written here start (relaunch.rs's mine, moves)
pub(crate) const ROW: &str = "任務指定用 ";

/// a setting: the model and the account (1-3), each empty: the cell's own
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Want {
    pub model: B,
    pub acc: B,
}
impl Want {
    pub(crate) fn none(&self) -> bool {
        self.model.is_empty() && self.acc.is_empty()
    }
    /// "sonnet 2", "- 2": as a card's line and tab.tsv keep it
    pub(crate) fn line(&self) -> B {
        let d = |x: &B| if x.is_empty() { b"-".to_vec() } else { x.clone() };
        cat(&[&d(&self.model), b" ", &d(&self.acc)])
    }
    /// what line() wrote; a word that is not a model's or a slot's: the cell's own
    pub(crate) fn parse(x: &[u8]) -> Want {
        let mut w = x.split(|&c| c == b' ');
        let m = w.next().filter(|m| MODELS.iter().any(|k| k.as_bytes() == *m)).unwrap_or_default().to_vec();
        let a = w.next().filter(|a| matches!(*a, b"1" | b"2" | b"3")).unwrap_or_default().to_vec();
        Want { model: m, acc: a }
    }
    /// each part of this one, else OTHER's
    pub(crate) fn or(&self, other: &Want) -> Want {
        let f = |a: &B, b: &B| if a.is_empty() { b.clone() } else { a.clone() };
        Want { model: f(&self.model, &other.model), acc: f(&self.acc, &other.acc) }
    }
    /// this one with what --model M and --account A say (each empty: not given; default, auto: the cell's own)
    pub(crate) fn change(&self, m: &[u8], a: &[u8]) -> Result<Want, &'static str> {
        let mut w = self.clone();
        match m {
            b"" => {}
            b"default" => w.model.clear(),
            _ if MODELS.iter().any(|k| k.as_bytes() == m) => w.model = m.to_vec(),
            _ => return Err("--model 只能是 opus、sonnet、haiku、default（那格自己的）"),
        }
        match a {
            b"" => {}
            b"auto" => w.acc.clear(),
            b"1" | b"2" | b"3" => w.acc = a.to_vec(),
            _ => return Err("--account 只能是 1、2、3、auto（那格自己的）"),
        }
        Ok(w)
    }
    /// "model": …, "account": … (null: the cell's own)
    pub(crate) fn json(&self) -> B {
        let q = |x: &B| if x.is_empty() { b"null".to_vec() } else { crate::sh::json_s(x) };
        cat(&[b"\"model\": ", &q(&self.model), b", \"account\": ", &q(&self.acc)])
    }
    /// for people: sonnet、第 2 份帳號; nothing set: 那格自己的
    pub(crate) fn say(&self) -> B {
        match (self.model.is_empty(), self.acc.is_empty()) {
            (true, true) => "那格自己的 model 和帳號".into(),
            (false, true) => self.model.clone(),
            (true, false) => cat(&["第 ".as_bytes(), &self.acc, " 份帳號".as_bytes()]),
            _ => cat(&[&self.model, "、第 ".as_bytes(), &self.acc, " 份帳號".as_bytes()]),
        }
    }
}

/// an open action of this cell on card ID: its number, its card's level (level_rank), its setting
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Job {
    pub id: B,
    pub k: B,
    pub rank: usize,
    pub want: Want,
}
impl Job {
    /// kit task stopcheck's line for it (read back by the cell's machine when the cards are on another one: job_line)
    pub(crate) fn text(&self) -> B {
        cat(&["（#".as_bytes(), &self.id, " 行動 #".as_bytes(), &self.k, "：".as_bytes(), crate::card::LEVELS[self.rank.min(3)].as_bytes(), "，用 ".as_bytes(), &self.want.line(), "）".as_bytes()])
    }
    pub(crate) fn from_text(l: &[u8]) -> Option<Job> {
        let l = std::str::from_utf8(l).ok()?.strip_prefix("（#")?.strip_suffix('）')?;
        let (id, r) = l.split_once(" 行動 #")?;
        let (k, r) = r.split_once('：')?;
        let (lv, w) = r.split_once("，用 ")?;
        let d = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit());
        let rank = crate::card::LEVELS.iter().position(|x| *x == lv)?;
        (d(id) && d(k)).then(|| Job { id: id.into(), k: k.into(), rank, want: Want::parse(w.as_bytes()) })
    }
}

/// WHO (a cell's tab, its agent) is one whose model only the owner sets: it approves (reviewer, security) or is root's; not
/// known who is: everyone (as roles_unread's other uses)
pub(crate) fn owner_only(sh: &Sh, who: &[&[u8]]) -> bool {
    sh.roles_unread() || who.iter().filter(|a| !a.is_empty()).any(|a| {
        let g = if a.contains(&b'/') { B::new() } else { sh.tab_get(a, b"agent") };
        [a, &g[..]].iter().any(|a| !a.is_empty() && (sh.approver_any(a) || sh.is_reviewer(a) || sh.root_cell(a)))
    })
}

/// tab TAB's setting now, a card's (tab.tsv claude.task); none: on its own
pub(crate) fn now(sh: &Sh, tab: &[u8]) -> Want {
    Want::parse(&sh.tab_get(tab, b"claude.task"))
}
/// what the cell should run on next: LEFT, what it can do now (card, action), in order; JOBS, its open actions; CUR, now's.
/// None: as it is (it has something as urgent to do as it is now, or waits with an action that wants what it is on)
fn next(left: &[(B, B)], jobs: &[Job], cur: &Want) -> Option<(Want, Option<Job>)> {
    let l: Vec<&Job> = left.iter().filter_map(|(id, k)| jobs.iter().find(|j| j.id == *id && j.k == *k)).collect();
    let to = match l.iter().map(|j| j.rank).min() {
        Some(top) => {
            if l.iter().any(|j| j.rank == top && j.want == *cur) {
                return None;
            }
            l.iter().find(|j| j.rank == top).map(|j| (j.want.clone(), Some((*j).clone())))?
        }
        None if jobs.iter().any(|j| j.want == *cur) => return None,
        None => (Want::default(), None),
    };
    (to.0 != *cur).then_some(to)
}

/// why this cell cannot be on what J wants (empty: it can): not Claude, never restarted here, no such account on this machine
fn cannot(sh: &Sh, tab: &[u8], j: &Job) -> B {
    let tool = sh.tab_get(tab, b"tool");
    if j.want.none() {
        B::new()
    } else if !does(&tool, Llm::set_by_card) {
        cat(&["這格是 ".as_bytes(), if tool.is_empty() { b"?" } else { &tool }, "，不是 Claude".as_bytes()])
    } else if !crate::relaunch::on(sh) {
        "這台關掉了自動重開（office.conf 的 relaunch.patrol）".into()
    } else if !crate::claude_token::has(sh, &j.want.acc) {
        cat(&["這台沒有第 ".as_bytes(), &j.want.acc, " 份帳號".as_bytes()])
    } else if !j.want.model.is_empty() && !knows_back(sh, tab) {
        "讀不到這格現在用的 model，換過去就換不回來".into()
    } else {
        B::new()
    }
}
/// the family tab TAB runs on as its own: noted before a card's setting took its place, else what its Claude says now
fn own_family(sh: &Sh, tab: &[u8]) -> B {
    let b = sh.tab_get(tab, b"claude.back");
    if !b.is_empty() || !now(sh, tab).none() {
        return b;
    }
    crate::relaunch::live_pid(sh, tab).and_then(|p| crate::claude_model::family(sh, &p)).unwrap_or("").into()
}
/// back from another model it gets its own again: claude --resume alone goes on with the last answer's
fn knows_back(sh: &Sh, tab: &[u8]) -> bool {
    crate::claude_token::model(sh, tab) != b"default" || !own_family(sh, tab).is_empty()
}
/// JOBS as this cell can do them (a part it cannot be on: its own), those said on their cards, each once (tab.tsv claude.cant:
/// the ones said). None left with a setting: empty
pub(crate) fn able(sh: &Sh, tab: &[u8], jobs: Vec<Job>) -> Vec<Job> {
    if crate::agents::tab_bad(tab).is_some() || !sh.tab_dir(tab).join("tab.tsv").is_file() || (jobs.is_empty() && sh.tab_get(tab, b"claude.cant").is_empty()) {
        return jobs;
    }
    say_cannot(sh, tab, &jobs);
    let can = does(&sh.tab_get(tab, b"tool"), Llm::set_by_card) && crate::relaunch::on(sh);
    let l: Vec<Job> = jobs.into_iter().map(|mut j| {
        if !can {
            j.want = Want::default();
        } else if !crate::claude_token::has(sh, &j.want.acc) {
            j.want.acc.clear(); // (the model it can)
        }
        if can && !j.want.model.is_empty() && !knows_back(sh, tab) {
            j.want.model.clear();
        }
        j
    }).collect();
    if l.iter().all(|j| j.want.none()) { Vec::new() } else { l }
}
fn say_cannot(sh: &Sh, tab: &[u8], jobs: &[Job]) {
    let was = sh.tab_get(tab, b"claude.cant");
    let l: Vec<(B, &Job, B)> = jobs.iter().map(|j| (j.text(), j, cannot(sh, tab, j))).filter(|x| !x.2.is_empty()).collect();
    let key = |x: &(B, &Job, B)| cat(&[&x.0, &x.2, b";"]); // (another reason: said again)
    let now = l.iter().map(key).collect::<Vec<_>>().concat();
    if now == was || !sh.tab_set(tab, b"claude.cant", &now) {
        return;
    }
    let was = String::from_utf8_lossy(&was).into_owned();
    let old = |x: &B| was.contains(&*String::from_utf8_lossy(x));
    for (_, j, why) in l.iter().filter(|x| !old(&key(x))) {
        let _ = crate::hooks::kit_cmd(&[b"task", b"set", &j.id, b"claude-cant", &j.k, why]).spawn();
    }
    // (it can now: the reason taken back)
    for j in jobs.iter().filter(|j| old(&j.text()) && !l.iter().any(|x| x.0 == j.text())) {
        let _ = crate::hooks::kit_cmd(&[b"task", b"set", &j.id, b"claude-cant", &j.k]).spawn();
    }
}

/// the cell's stop: LEFT and JOBS as next; true: a restart into another setting is on its way (nothing else is asked of the cell
/// now, it is told to go on there)
pub(crate) fn at_stop(sh: &Sh, tab: &[u8], left: &[(B, B)], jobs: &[Job]) -> bool {
    if (jobs.is_empty() && sh.tab_get(tab, b"claude.task").is_empty() && sh.tab_get(tab, b"claude.back").is_empty()) || !does(&sh.tab_get(tab, b"tool"), Llm::set_by_card) || !crate::relaunch::on(sh) {
        return false;
    }
    let Some(pid) = crate::relaunch::live_pid(sh, tab) else { return false };
    let mut jobs = jobs.to_vec();
    // (no action of its has a setting: none came with JOBS)
    for (id, k) in left {
        if !jobs.iter().any(|j| j.id == *id && j.k == *k) {
            jobs.push(Job { id: id.clone(), k: k.clone(), rank: 2, want: Want::default() });
        }
    }
    let cur = now(sh, tab);
    let Some((to, job)) = next(left, &jobs, &cur) else {
        if crate::relaunch::task_queued(sh, tab, &pid) {
            return !left.is_empty() && crate::relaunch::task_waits(sh, tab);
        }
        if cur.none() {
            sh.tab_set(tab, b"claude.back", b""); // (back on its own, and it answered there: the conversation says its model now)
        }
        return false;
    };
    // the family it had on its own, for the way back: claude --resume alone goes on with the last answer's model
    if cur.none() {
        sh.tab_set(tab, b"claude.back", &own_family(sh, tab));
    }
    sh.tab_set(tab, b"claude.task", &if to.none() { B::new() } else { to.line() });
    let model = crate::claude_token::model_args(sh, tab).pop().unwrap_or_default();
    let same = !model.is_empty() && crate::claude_model::family(sh, &pid).is_some_and(|f| f.as_bytes() == model) && !crate::claude_token::to_other(sh, tab);
    if same {
        crate::relaunch::task_drop(sh, tab);
        return false;
    }
    let why = match &job {
        Some(j) => cat(&["（任務 #".as_bytes(), &j.id, " 行動 #".as_bytes(), &j.k, "）".as_bytes()]),
        None => "（任務上指定的做完了，換回來）".into(),
    };
    crate::relaunch::task_queue(sh, tab, &pid, &cat(&[ROW.as_bytes(), &to.say(), &why]), job.as_ref());
    crate::claude_token::keep_bg(sh);
    job.is_some()
}

/// the patrol: a cell that sits idle on a card's setting looks again at what is left, as at its stop (kit task stopcheck
/// --settle). Its action marked done by another cell left it there: the next words said to it were answered with that model
pub(crate) fn settle(sh: &Sh) {
    for tab in crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten().map(|e| e.file_name().into_encoded_bytes()) {
        if tab.starts_with(b".") || crate::agents::tab_bad(&tab).is_some() || now(sh, &tab).none() || !crate::relaunch::task_idle(sh, &tab) {
            continue;
        }
        use crate::os::OsStrExt;
        let _ = crate::hooks::kit_cmd(&[b"task", b"stopcheck", b"--settle"]).env("HC_TERMINAL_ID", std::ffi::OsStr::from_bytes(&tab)).env_remove("KIT_TAB").status();
    }
}

/// what a line of what is left says after it when its setting is not the one the cell is on: not to be started now
pub(crate) fn aside(sh: &Sh, tab: &[u8], jobs: &[Job], id: &[u8], k: &[u8]) -> B {
    match jobs.iter().find(|j| j.id == id && j.k == k) {
        Some(j) if j.want != now(sh, tab) => cat(&["（指定用 ".as_bytes(), &j.want.say(), "：先不要動手，手上別的做完就結束這一輪，kit 換好會叫你做）".as_bytes()]),
        _ => B::new(),
    }
}

/// the mark a message that gives an action (or says its wait came) carries for its setting
pub(crate) fn mark(w: &Want) -> B {
    cat(&["〔指定用 ".as_bytes(), &w.line(), "〕".as_bytes()])
}
/// PROMPT's messages, as herdr-core puts several in as one prompt (its queue.rs joined): a blank line apart, those of a
/// （整理 N 則通知） block a line apart; each in <hc from=…> or one that begins as a card's message. What each gives (given)
fn givens(prompt: &str) -> Vec<(&str, Vec<Want>)> {
    let mut b = prompt.trim();
    // (Claude's own words around messages of another session's)
    if let Some(r) = b.strip_prefix("Another Claude session sent a message:") {
        b = r.split("\n\nThis came from another Claude session").next().unwrap_or("").trim();
    }
    let hc = |m: &str| m.strip_prefix("<hc ").and_then(|r| r.split_once('>')).is_some_and(|x| x.1.contains("</hc>"));
    let begins = |m: &str| { let m = headed(m).0; hc(m) || tagged(no_time(m)) };
    let (mut l, mut block) = (Vec::new(), false);
    while !b.is_empty() {
        let (m, d) = headed(b);
        block |= d;
        let (x, r) = if hc(m) {
            m.split_once('>').and_then(|x| x.1.split_once("</hc>")).unwrap_or((m, ""))
        } else {
            m.split_at(m.match_indices('\n').map(|x| x.0).find(|&i| (block || m[i..].starts_with("\n\n")) && begins(&m[i..])).unwrap_or(m.len()))
        };
        l.push(x);
        block &= !r.starts_with("\n\n");
        b = r.trim_start();
    }
    l.into_iter().filter_map(given).collect()
}
/// M without what herdr-core heads a message with (（N 分鐘前送的）, （任務上已回）, （這段時間收到 …）, （整理 N 則通知）); whether the
/// last was one of them
fn headed(m: &str) -> (&str, bool) {
    let (mut m, mut block) = (m.trim_start(), false);
    while let Some((h, r)) = m.strip_prefix('（').and_then(|r| r.split_once('）')).filter(|(h, _)| {
        h.ends_with(" 分鐘前送的") || *h == "任務上已回" || h.starts_with("這段時間收到 ") || h.starts_with("整理 ")
    }) {
        block |= h.starts_with("整理 ");
        m = r.trim_start();
    }
    (m, block)
}
/// M without the "HH:MM " before it
fn no_time(m: &str) -> &str {
    m.split_once(' ').filter(|(h, _)| h.len() == 5 && h.bytes().enumerate().all(|(i, c)| if i == 2 { c == b':' } else { c.is_ascii_digit() })).map_or(m, |x| x.1)
}
/// M begins as a card's message: [#channel #N], or [#N] (a card on no channel)
fn tagged(m: &str) -> bool {
    crate::hooks::card_tag(m.as_bytes()).is_some()
        || m.strip_prefix("[#").and_then(|r| r.split_once(']')).is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}
/// a message as kit writes one that gives an action ("[#channel #N] …" or "[#N] …", the time before it or not): its words and the settings
/// marked at its very end. The mark inside a message is only talked about there
fn given(m: &str) -> Option<(&str, Vec<Want>)> {
    let mut b = no_time(m.trim());
    if !tagged(b) {
        return None;
    }
    let mut w = Vec::new();
    while let Some((r, x)) = b.strip_suffix('〕').and_then(|x| x.rsplit_once("〔指定用 ")).filter(|(_, x)| !x.contains('〕')) {
        w.push(Want::parse(x.as_bytes()));
        b = r;
    }
    Some((b, w))
}
/// Claude's UserPromptSubmit: PROMPT gives an action (givens) to be done with another setting than what tab TAB is on: what it is told
pub(crate) fn at_prompt(sh: &Sh, tab: &[u8], prompt: &[u8]) -> B {
    if crate::agents::tab_bad(tab).is_some() {
        return B::new();
    }
    let t = String::from_utf8_lossy(prompt);
    let cur = now(sh, tab);
    let mut w = Vec::new();
    for (b, mut x) in givens(&t) {
        // (one that gives an action with no setting: the cell's own)
        if x.is_empty() && !cur.none() && ["派給你了：", "改給你了：", "輪到你了：", "等的事到了："].iter().any(|x| b.contains(x)) {
            x.push(Want::default());
        }
        w.append(&mut x);
    }
    if w.is_empty() || !does(&sh.tab_get(tab, b"tool"), Llm::set_by_card) || !crate::relaunch::on(sh) {
        return B::new();
    }
    w.iter_mut().filter(|w| !crate::claude_token::has(sh, &w.acc)).for_each(|w| w.acc.clear());
    if w.contains(&cur) {
        return B::new();
    }
    cat(&["kit：這件行動指定用 ".as_bytes(), &w[w.len() - 1].say(), "，這格現在不是。這則訊息裡沒有別的事的話，不要動手，直接結束這一輪：kit 換好（同一個對話）會叫你接著做".as_bytes()])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(x: &str) -> Want {
        Want::parse(x.as_bytes())
    }
    fn j(k: &str, rank: usize, x: &str) -> Job {
        Job { id: b"9".to_vec(), k: k.into(), rank, want: w(x) }
    }
    fn l(k: &[&str]) -> Vec<(B, B)> {
        k.iter().map(|k| (b"9".to_vec(), k.as_bytes().to_vec())).collect()
    }
    #[test]
    fn words() {
        assert_eq!(w("sonnet 2"), Want { model: b"sonnet".to_vec(), acc: b"2".to_vec() });
        assert!(w("- -").none() && w("--resume 9").none());
        assert_eq!(w("- 2").or(&w("opus 1")), w("opus 2"));
        let x = j("3", 1, "haiku -");
        assert_eq!(x.text(), "（#9 行動 #3：優先，用 haiku -）".as_bytes());
        assert_eq!(Job::from_text(&x.text()), Some(x));
        assert_eq!(Job::from_text("任務 #9 還有：行動 #3 （#9 行動 #3：優先，用 haiku -）".as_bytes()), None);
    }
    #[test]
    fn marks() {
        let g = |x: &str| givens(x).into_iter().map(|x| x.1).collect::<Vec<_>>();
        let o = || vec![w("opus -")];
        assert_eq!(g("[#x #1] 行動 #3 派給你了：丙〔指定用 opus -〕"), vec![o()]);
        assert_eq!(g("<hc from=\"t2\" channel=\"x\">09:41 [#x #1] 行動 #3 派給你了：丙〔指定用 opus -〕</hc>\n"), vec![o()]);
        assert_eq!(g("[#x #1] 等的事到了：a → 行動 2、3〔指定用 opus -〕〔指定用 - 2〕"), vec![vec![w("- 2"), w("opus -")]]);
        // Claude's words around it; three at once, only the middle one with a setting (t18), as hc's or as plain ones
        let (a, z) = ("Another Claude session sent a message:\n", "\n\nThis came from another Claude session — not typed by your user");
        assert_eq!(g(&format!("{a}09:41 [#x #1] 輪到你了：丙〔指定用 opus -〕{z}")), vec![o()]);
        let l = ["[#x #1] 看到了", "[#x #2] 輪到你了：丙\n\n第二段〔指定用 opus -〕", "[#x #3] 知道了"];
        let hc = l.map(|m| format!("<hc from=\"t2\">09:41 {m}</hc>")).join("\n\n");
        for m in [format!("{a}{hc}{z}"), format!("{a}{}{z}", l.join("\n\n09:41 "))] {
            assert_eq!(g(&m), vec![vec![], o(), vec![]]);
        }
        // as herdr-core heads and joins them: late ones, a block of notices a line apart, then one of another sender's
        let m = "（這段時間收到 4 則，最舊 12 分鐘前）\n（整理 2 則通知）\n（12 分鐘前送的）<hc from=\"t2\">09:41 [#x #1] 輪到你了：甲〔指定用 opus -〕</hc>\n<hc from=\"t2\">[#x #2] 看到了</hc>\n\n（任務上已回）（3 分鐘前送的）09:50 [#x #3] 輪到你了：乙〔指定用 opus -〕\n\n<hc from=\"t3\">[#x #4] 好</hc>";
        assert_eq!(g(&format!("{a}{m}{z}")), vec![o(), vec![], o(), vec![]]);
        assert_eq!(g("（整理 2 則通知）\n[#x #1] 輪到你了：甲〔指定用 opus -〕\n[#x #2] 看到了\n\n[#x #3] 列表：\n[#x #4] 乙〔指定用 opus -〕"), vec![o(), vec![], o()]);
        // a card on no channel
        assert_eq!(g("09:41 [#1] 輪到你了：丙〔指定用 opus -〕\n\n[#2] 知道了"), vec![o(), vec![]]);
        assert_eq!(g("[#x] 輪到你了：丙〔指定用 opus -〕"), Vec::<Vec<Want>>::new());
        // talked about in a message, or not one of a card's
        assert_eq!(g("[#x #1] 看到〔指定用 opus -〕就會停下來"), vec![vec![]]);
        assert_eq!(g("主機要重開了，現在存檔〔指定用 opus -〕"), Vec::<Vec<Want>>::new());
    }
    #[test]
    fn what_next() {
        let js = [j("1", 2, "sonnet 2"), j("2", 2, "- -"), j("3", 0, "haiku -")];
        // something to do as it is: that first; then the other one's; the more urgent one before both
        assert_eq!(next(&l(&["1", "2"]), &js, &w("- -")), None);
        assert_eq!(next(&l(&["1", "2"]), &js, &w("sonnet 2")), None);
        assert_eq!(next(&l(&["1"]), &js[..2], &w("- -")).unwrap().0, w("sonnet 2"));
        assert_eq!(next(&l(&["1", "2", "3"]), &js, &w("- -")).unwrap().0, w("haiku -"));
        // nothing to do now: kept while an action that wants it waits, else its own
        assert_eq!(next(&l(&[]), &js, &w("sonnet 2")), None);
        assert_eq!(next(&l(&[]), &js[1..2], &w("sonnet 2")).unwrap().0, w("- -"));
        assert_eq!(next(&l(&[]), &[], &w("- -")), None);
    }
}
