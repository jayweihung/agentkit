//! kit task stopcheck in Rust (#291 step 4), all of unix/kit's cmd_task stopcheck: what is left for this tab, the same bytes;
//! --hook (Claude's Stop hook): its side actions first (pend_expire, pend_autocheck, push_auto_bg, herdr_state idle,
//! herdr_said), the same tab.tsv (stopat, stopcheck, saidnudge) and the same blocks (said_nudge, herdr_state working); after
//! the list: the commits kit task check-commit let through with no kit-rs (unchecked_redo) and, for people, kit_behind. A tab
//! only a parent process knows: found here (tab_of_parents). The cards on another machine: its stopcheck there (task_far). A
//! split meeting due on a card this tab took is opened first, one no one answered in ten minutes closed (task_w::meet).

use crate::card::{Card, Here, B};
use crate::sh::*;
use crate::Kit;
use std::path::PathBuf;

const US: u8 = 0x1f;

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}

/// (#962) a line of what is left that a 先停 may hold: work, not what the owner or a meeting waits an answer to
fn can_pause(l: &[u8]) -> bool {
    matches!(l.split(|&c| c == US).nth(1), Some(b"act" | b"split" | b"splitq" | b"goal" | b"brief"))
}

/// A setup action left to a GPT reviewer/security cell must take the existing swap-back route to Claude.
fn setup_action(line: &[u8]) -> bool {
    let f: Vec<&[u8]> = line.split(|&c| c == US).collect();
    f.get(1) == Some(&&b"act"[..]) && f.get(3).is_some_and(|text| crate::gpt_review::of_setup(text))
}

/// Stopcheck's provider handoff seam: queue the existing swap-back path only for a protected action in a GPT reviewer cell.
fn handoff_setup<F>(gpt_reviewer: bool, gpt_in: bool, claude_room: bool, left: &[B], queue: F) -> Result<Option<String>, String>
where
    F: FnOnce() -> Result<String, String>,
{
    if gpt_reviewer && gpt_in && claude_room && left.iter().any(|line| setup_action(line)) { queue().map(Some) } else { Ok(None) }
}

/// Stopcheck's real setup-return path: a GPT reviewer/security action returns through the provider swap route.
fn setup_return(sh: &Sh, tab: &[u8], gpt_reviewer: bool, claude_room: bool, left: &[B]) -> Result<Option<String>, String> {
    handoff_setup(gpt_reviewer, crate::swap::gpt_in(sh, tab), claude_room, left, || crate::swap::setup_return_request(sh, tab).map(|v| v.unwrap_or_else(|| "換回要求已交給巡邏".into())))
}

/// kit task stopcheck [--hook|--mid] [--json] (ARGS: the words after stopcheck): its exit code
pub fn main(args: &[B]) -> i32 {
    if let [f, at] = args {
        if f == b"--put-off" && digits(at) {
            return put_off_main(crate::awk::num(at) as i64);
        }
    }
    let (mut hook, mut json, mut mid, mut settle) = (false, false, false, false); // (settle: the patrol's own, claude_task.rs)
    // (#1149) a cell's --mid asking from its machine: what is left, then the words kept for it (later.rs)
    let later = args == [b"--later".to_vec()];
    for a in args {
        match a.as_slice() {
            b"--hook" => hook = true,
            b"--mid" => mid = true,
            b"--settle" => settle = true,
            b"--later" if later => {}
            b"--json" => {
                json = true;
                crate::sh::json_out(true);
            }
            _ => {
                // a word stopcheck does not take: its usage (--json: on stdout too)
                let m = crate::task_w::short_use(b"stopcheck");
                put(true, &cat(&[b"kit: ", &m, b"\n"]));
                if args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json") {
                    crate::sh::json_out(true);
                    put(false, &cat(&[b"{\"error\": {\"code\": \"usage\", \"message\": ", &json_s(&m), b"}}\n"]));
                }
                return 1;
            }
        }
    }
    // (kit's own look at what a program offers, no cell: gpt_tools.rs)
    if (hook || mid) && env("KIT_TAB") == b"." {
        return 0;
    }
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    let env = |k: &str| std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default();
    let far = env("KIT_TASKS_HERE").is_empty() && !(env("TASK_ON").is_empty() && sh.office_get("tasks").is_empty());
    let win = hook && cfg!(windows);
    if win {
        crate::sh::json_out(true); // (its JSON ends in LF, as kit.ps1's)
    }
    let mut hin = B::new();
    if hook {
        hin = crate::hooks::stdin_all();
    } else if mid && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        hin = crate::hooks::stdin_all();
    }
    let (htab, hagent) = sh.here_tab();
    // (a Codex started by hand in another program's cell has its name: not the one the cards speak to)
    if (hook || mid) && codex_record(&hin) && !htab.is_empty() && !far_tab(&htab) && !crate::llm::does(&sh.tab_get(&htab, b"tool"), crate::llm::Llm::stands_in) {
        return 0;
    }
    if hook {
        side(&kit, &sh, &htab, &hin);
    }
    let hhave = if far_tab(&htab) { env("KIT_TAB_TASK") } else { sh.tab_get(&htab, b"task") };
    let mut h = Here { htab, hagent, hhave, agents: B::new(), mach: sh.office_get("machine") };
    // --mid (Claude's and Codex's PostToolUse, #454): a long turn sees what came for it since (a root cell no message reaches); at most once
    // in KIT_MID_EVERY seconds (300), a tab with a tab.tsv only
    let mut web = B::new(); // (#831) each time, whatever the tab: a page a site kept from this very tool call
    if mid {
        web = crate::webfetch::blocked(&hin).map(|u| crate::webfetch::hint(&u)).unwrap_or_default();
        if web.is_empty() {
            web = crate::miss::after(&sh, &h.htab, &h.hagent, &hin); // (#1150) a source this call could not reach
        }
        // (#829) a subagent is not told its cell's work (it took it, and did it beside the main conversation); midat as it was: the
        // main conversation is told at its own next tool call
        if crate::hook::in_subagent(&hin) {
            return mid_out(&hin, web);
        }
        let every: i64 = String::from_utf8_lossy(&env("KIT_MID_EVERY")).parse().unwrap_or(300);
        // (#854) nor in the middle of a round to a cell that cannot mark: 「領一件」 told again after a tool call reads as one more to do
        if h.htab.is_empty() || !can_mark(&env("KIT_ONLY")) || !sh.tab_dir(&h.htab).join("tab.tsv").is_file() {
            return mid_out(&hin, web);
        }
        let at: i64 = String::from_utf8_lossy(&sh.tab_get(&h.htab, b"midat")).parse().unwrap_or(0);
        if sh.now() - at < every {
            return mid_out(&hin, web);
        }
        sh.tab_set(&h.htab, b"midat", sh.now().to_string().as_bytes());
    }
    let mut out: Vec<B> = Vec::new();
    let mut kept: Vec<B> = Vec::new(); // (#1149) the words kept for this cell
    // (#341, --json, not KIT_RS_AS_BASH) asked: the actions on cards that wait --wait ask:<this tab>, not answered yet; not left
    // (the Stop hook does not block on them), for a program that wakes this tab (setup 538); none: no "asked" at all
    let ask = json && !hook && std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty());
    let mut asked = B::new();
    let mut jobs: Vec<crate::claude_task::Job> = Vec::new(); // (#927) this tab's open actions, when one has a Claude setting
    let mut paused: Vec<B> = Vec::new(); // (#962) the cards a 先停 holds for this cell
    let mut rank: Vec<(B, usize)> = Vec::new(); // each card's level (#300, #355): what is left, 緊急 first
    if far {
        // the cards on another machine: its stopcheck lines for this tab, read back (task_far)
        match crate::task_w::far::far_stopcheck(&sh, json, mid) {
            Ok((o, j, l, s)) => (out, jobs, kept, paused) = (o, j, l, s),
            Err(3) if win => put(true, "kit: 問不到任務卡那台（office.conf 的 tasks=），這次沒檢查這格還有什麼要做\n".as_bytes()), // (no kit.ps1 to give it to)
            Err(c) => return c,
        }
        if ask {
            asked = crate::task_w::far::far_asked(&sh);
        }
    } else if !h.htab.is_empty() {
        crate::task_w::meet::split_due(&sh, &h.htab); // (a split meeting due on a card this tab took: opened now, or not needed)
        h.agents = sh.ask_agents();
        let c = kit.ctx();
        let m = if ask { sh.this_machine() } else { B::new() };
        let own = crate::claude_task::owner_only(&sh, &[&h.htab, &h.hagent]);
        let stop = crate::task_w::all::stopped(&sh).filter(|_| !json);
        let mute = std::cell::OnceCell::new(); // (#1262: read only when a card of this tab does not say what it is for)
        for (n, d) in kit.task_files() {
            let cd = Card::from_bytes(&n, &d);
            rank.push((n.clone(), crate::card::level_rank(cd.level())));
            let mut l = cd.left(&c, &h, false);
            if c.brief {
                l.extend(cd.brief_left(&h, || mute.get_or_init(crate::agents::shell_less).clone()));
            }
            if l.iter().any(|x| can_pause(x)) && stop.as_ref().is_some_and(|x| x.holds(&sh, &n, &d, &h.htab)) {
                paused.push(n.clone());
            }
            out.extend(l);
            jobs.extend(cd.jobs(&h, own));
            for l in if ask { cd.asked(&h, &m) } else { Vec::new() } {
                let f: Vec<&[u8]> = l.splitn(4, |&c| c == US).collect();
                let g = |i: usize| f.get(i).copied().unwrap_or(b"");
                if !asked.is_empty() {
                    asked.extend_from_slice(b", ");
                }
                asked.extend_from_slice(&cat(&[b"{\"id\": ", g(0), b", \"k\": ", g(1), b", \"agent\": ", &json_s(g(2)), b", \"text\": ", &json_s(g(3)), b"}"]));
            }
        }
        if let Some(x) = stop.filter(|_| !paused.is_empty() && (hook || mid || !env("KIT_TASKS_HERE").is_empty())) {
            x.hold(&sh, &h.htab);
        }
        if hook && !hook_active(&hin) && !h.htab.is_empty() {
            let reviewer_setup = crate::gpt_review::judging(&sh)
                && crate::swap::gpt_in(&sh, &h.htab)
                && out.iter().any(|line| setup_action(line));
            let room = reviewer_setup && crate::claude_token::any_room(&sh);
            match setup_return(&sh, &h.htab, crate::gpt_review::judging(&sh), room, &out) {
                Ok(Some(_)) => return 0,
                Err(_) => put(true, "kit: setup 行動仍未完成；回 Claude 的受管換家未排成，沒有自動完成行動\n".as_bytes()),
                Ok(None) => {}
            }
        }
        if jobs.iter().all(|j| j.want.none()) {
            jobs.clear();
        }
        out.extend(chan_left(&kit, &h));
        crate::task_w::meet::split_close(&sh, &out); // (split work no one answered in ten minutes: closed, not left)
        if mid || later {
            kept = crate::task_w::all::news(&sh, &h.htab);
            kept.extend(crate::later::take(&sh, &h.htab));
        }
    }
    // (#962) nothing asked of it on a card held; woken when the 先停 is over
    if (hook || mid) && !paused.is_empty() {
        out.retain(|l| !(can_pause(l) && paused.iter().any(|n| l.split(|&c| c == US).next() == Some(n))));
        jobs.retain(|j| !paused.contains(&j.id));
    }
    if hook || mid || settle {
        jobs = crate::claude_task::able(&sh, &h.htab, jobs);
    }
    let acts: Vec<(B, B)> = out.iter().map(|l| l.splitn(4, |&c| c == US).collect::<Vec<_>>()).filter(|f| f.get(1) == Some(&&b"act"[..]) && f.len() > 2).map(|f| (f[0].to_vec(), f[2].to_vec())).collect();
    if settle {
        crate::claude_task::at_stop(&sh, &h.htab, &acts, &jobs);
        return 0;
    }
    // what is left, for people (x: the ones whose wait came first) and as JSON (a); k: tab.tsv's stopcheck
    let (mut a, mut k, mut xm) = (B::new(), B::new(), Vec::<(usize, u8, B)>::new());
    let mut kl: Vec<(B, B, bool)> = Vec::new(); // (--mid: each one's key in k, its line, an action its message says all of)
    for l in &out {
        let f: Vec<&[u8]> = l.splitn(5, |&c| c == US).collect();
        let g = |i: usize| f.get(i).copied().unwrap_or(b"");
        let (j, t, ag, w, sfx) = (g(0), g(1), g(2), g(3), g(4));
        if j.is_empty() {
            continue;
        }
        let (w2, js): (B, B) = match t {
            b"act" => (cat(&["任務 #".as_bytes(), j, " 還有：行動 #".as_bytes(), ag, b" ", w, sfx]), cat(&[b"{\"id\": ", j, b", \"kind\": \"act\", \"k\": ", ag, b", \"text\": ", &json_s(w), b"}"])),
            b"meet" => (cat(&["任務 #".as_bytes(), j, " 會議 #".as_bytes(), ag, " 等你回覆：".as_bytes(), w]), cat(&[b"{\"id\": ", j, b", \"kind\": \"meet\", \"m\": ", ag, b", \"text\": ", &json_s(w), b"}"])),
            b"split" => (
                cat(&["任務 #".as_bytes(), j, " 先在 #".as_bytes(), w, " 講好分工：kit task meet ".as_bytes(), j, " --close \"誰做什麼\"".as_bytes()]),
                cat(&[b"{\"id\": ", j, b", \"kind\": \"split\", \"m\": ", ag, b", \"channel\": ", &json_s(w), b"}"]),
            ),
            b"splitq" => (
                cat(&[b"#", w, b" #", j, " 在問分工，回一句：kit task act ".as_bytes(), j, " \"…\" --agent <你> 接一塊，或 kit task say ".as_bytes(), j, " --kind reply '…'".as_bytes()]),
                cat(&[b"{\"id\": ", j, b", \"kind\": \"splitq\", \"m\": ", ag, b", \"channel\": ", &json_s(w), b"}"]),
            ),
            b"user" => (
                cat(&["任務 #".as_bytes(), j, " 站長問的話還沒回：".as_bytes(), w, "（回：kit task say ".as_bytes(), j, " --kind reply '…'）".as_bytes()]),
                cat(&[b"{\"id\": ", j, b", \"kind\": \"user\", \"text\": ", &json_s(w), b"}"]),
            ),
            b"brief" => (
                cat(&["任務 #".as_bytes(), j, " 還沒寫：".as_bytes(), w, "（寫：kit task set ".as_bytes(), j, " goal|bounds|verify \"…\"；要做到什麼、哪些不能動、怎麼算做好，照這張實際的內容寫）".as_bytes()]),
                cat(&[b"{\"id\": ", j, b", \"kind\": \"brief\", \"text\": ", &json_s(w), b"}"]),
            ),
            b"goal" => (cat(&["目標卡 #".as_bytes(), j, " 還沒達成：".as_bytes(), w, "（期限 ".as_bytes(), sfx, "）".as_bytes()]), cat(&[b"{\"id\": ", j, b", \"kind\": \"goal\", \"text\": ", &json_s(w), b"}"])),
            b"chan" => (
                cat(&["頻道 #".as_bytes(), j, " 站長問的還沒回（訊息 #".as_bytes(), ag, "）：".as_bytes(), w, "（回：kit channel reply ".as_bytes(), j, b" ", ag, " '…'）".as_bytes()]),
                cat(&[b"{\"id\": null, \"kind\": \"chan\", \"channel\": ", &json_s(j), b", \"msg\": ", ag, b", \"text\": ", &json_s(w), b"}"]),
            ),
            _ => continue,
        };
        if !a.is_empty() {
            a.extend_from_slice(b", ");
        }
        a.extend_from_slice(&js);
        if !k.is_empty() {
            k.push(b',');
        }
        k.extend_from_slice(&cat(&[j, b":", t, b":", ag]));
        let came = t == b"act" && ((sfx.starts_with("（等的 ".as_bytes()) && index_of(&sfx["（等的 ".len()..], " 到了".as_bytes()).is_some()) || sfx == "（等的時間到了）".as_bytes());
        let r = rank.iter().find(|x| x.0 == j).map_or(2, |x| x.1);
        let aside = if t == b"act" && crate::gpt_review::judging(&sh) && crate::gpt_review::of_setup(w) {
            "（setup 行動保留未完成；GPT 不能標完，需由原格 Claude 接手）".into()
        } else if (hook || mid) && t == b"act" {
            crate::claude_task::aside(&sh, &h.htab, &jobs, j, ag)
        } else {
            B::new()
        };
        let w2 = cat(&[&w2, &aside]);
        let line = if came { cat(&["先做（等的到了）：".as_bytes(), &w2]) } else { w2 };
        if mid {
            kl.push((cat(&[j, b":", t, b":", ag]), line.clone(), t == b"act" && aside.is_empty()));
        }
        xm.push((r, if came { 0 } else { 1 }, line));
    }
    xm.sort_by_key(|e| (e.0, e.1)); // (緊急 → 優先 → 一般 → 不急; in each, what came first; then as the cards are)
    let x: Vec<B> = xm.into_iter().map(|e| e.2).collect();
    if mid {
        // the ones not in what the last stop showed (stopcheck) nor the last --mid (midseen): told, as context, not a block
        let seen = cat(&[b",", &sh.tab_get(&h.htab, b"stopcheck"), b",", &sh.tab_get(&h.htab, b"midseen"), b","]);
        let mut new = kl;
        new.retain(|(key, ..)| index_of(&seen, &cat(&[b",", key, b","])).is_none());
        // (#492: 984 of 1,668 in a day had come as a message, in full, seconds before)
        if new.iter().any(|e| e.2) {
            let said = transcript_file(&hin).map(|f| came_in(&f)).unwrap_or_default();
            new.retain(|(key, _, act)| !act || !gave(&said, key));
        }
        let new: Vec<B> = new.into_iter().map(|e| e.1).collect();
        sh.tab_set(&h.htab, b"midseen", &k);
        if !new.is_empty() {
            let m = cat(&["新輪到你的事（kit task stopcheck；手上這段做到一個段落就去做，急的先做）：".as_bytes(), &new.join("；".as_bytes())]);
            web = if web.is_empty() { m } else { cat(&[&web, b"\n", &m]) };
        }
        if !kept.is_empty() {
            let (all, rest): (Vec<B>, Vec<B>) = kept.into_iter().partition(|x| x.starts_with(crate::task_w::all::MARK)); // (later.rs's begin with their time)
            for m in all.into_iter().chain((!rest.is_empty()).then(|| cat(&[crate::later::HEAD.as_bytes(), b"\n", &rest.join(&b'\n')]))) {
                web = if web.is_empty() { m } else { cat(&[&web, b"\n", &m]) };
            }
        }
        return mid_out(&hin, web);
    }
    if !hook {
        if json {
            let ak = if asked.is_empty() { B::new() } else { cat(&[b", \"asked\": [", &asked, b"]"]) };
            put(false, &cat(&[b"{\"left\": [", &a, b"]", &ak, b"}\n"]));
            return 0;
        }
        if !x.is_empty() {
            put(false, &cat(&[&x.join(&b'\n'), b"\n"]));
        }
        // (#927) asked by the cell's machine (task_far): each one's setting too, a line it reads (Job::from_text; an older kit there leaves it out)
        if !jobs.is_empty() && !env("KIT_TASKS_HERE").is_empty() {
            put(false, &jobs.iter().flat_map(|j| [j.text(), b"\n".to_vec()]).collect::<Vec<_>>().concat());
        }
        if !env("KIT_TASKS_HERE").is_empty() {
            put(false, &paused.iter().map(|x| cat(&[crate::task_w::far::HELD, x, b"\n"])).collect::<Vec<_>>().concat());
        }
        if later {
            put(false, &kept.iter().map(|x| cat(&[crate::task_w::far::LATER, x, b"\n"])).collect::<Vec<_>>().concat());
            return 0;
        }
        let say = |m: &[u8]| {
            if env("QUIET").is_empty() {
                put(false, &cat(&[m, b"\n"]));
            }
        };
        let ub = unchecked_redo(&kit, &sh);
        if !ub.is_empty() {
            say(&cat(&["kit-rs 不在時放行的 commit，補查任務沒過：\n".as_bytes(), &ub]));
        }
        let kb = kit_behind(&kit);
        if !kb.is_empty() {
            say(&kb);
        }
        return 0;
    }
    // (#854) a cell with no way to mark an action (its tools.only has neither Bash nor kit-task's done): told so, it only answers
    // once more that it cannot, each round. Its round is ended when the next one comes (every_end)
    if !can_mark(&env("KIT_ONLY")) {
        k.clear();
    }
    // --hook: block once for each set of what is left (tab.tsv's stopcheck)
    if h.htab.is_empty() {
        return hook_out(json, &kit, &sh, B::new());
    }
    let tsv = sh.tab_dir(&h.htab).join("tab.tsv");
    let active = hook_active(&hin);
    if tsv.is_file() {
        let s0 = sh.tab_get(&h.htab, b"stopat");
        sh.tab_set(&h.htab, b"stopat", sh.now().to_string().as_bytes());
        if k.is_empty() && !s0.is_empty() && !active {
            let n = stop_commits(&s0, &h.htab);
            let none = || if far { crate::task_w::far::far_mine(&sh).is_some_and(|o| o.is_empty()) } else { mine(&kit, &h).is_empty() };
            if n > 0 && none() {
                return hook_out(json, &kit, &sh, block(format!("這一輪 commit 了 {n} 個，可是這格沒有接著還沒做完的任務卡：先 kit task new \"…\" --channel <頻道> 或 kit task take N，讓做的事對到卡（commit 訊息最後加 Task: N）").as_bytes()));
            }
        }
    }
    // (#927) what is next is to be done with another model or account: the restart into it is on its way, nothing asked now
    if tsv.is_file() && crate::claude_task::at_stop(&sh, &h.htab, &acts, &jobs) {
        return 0;
    }
    let bl = if k.is_empty() { B::new() } else { left_block(&x, &k) };
    // a transcript to read: its last words first (said_nudge); no unchecked_redo then
    // (#921) not to a cell that cannot mark: it has no way to put a question to jay either
    let said = !active && can_mark(&env("KIT_ONLY")) && tsv.is_file() && transcript_file(&hin).is_some();
    if said && said_nudge(json, &kit, &sh, &h, &hin) {
        return 0;
    }
    if sh.tab_get(&h.htab, b"stopcheck") == k || !(tsv.is_file() && sh.tab_set(&h.htab, b"stopcheck", &k) && sh.tab_get(&h.htab, b"stopcheck") == k) || k.is_empty() {
        return if said { 0 } else { hook_out(json, &kit, &sh, B::new()) };
    }
    if said {
        herdr("working");
        put(json, &bl);
        return 0;
    }
    hook_out(json, &kit, &sh, bl)
}

/// (#932) kit task stopcheck --put-off SINCE (the patrol's, for a cell whose Claude account has room again): this tab's open
/// actions that wait for a time still ahead, the wait set at SINCE or later, "#card/k text" a line
fn put_off_main(since: i64) -> i32 {
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    let env = |k: &str| std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default();
    if env("KIT_TASKS_HERE").is_empty() && !(env("TASK_ON").is_empty() && sh.office_get("tasks").is_empty()) {
        return crate::task_w::far::far_put_off(&sh, since);
    }
    let (htab, hagent) = sh.here_tab();
    if htab.is_empty() {
        return 0;
    }
    let hhave = if far_tab(&htab) { env("KIT_TAB_TASK") } else { sh.tab_get(&htab, b"task") };
    let h = Here { htab, hagent, hhave, agents: B::new(), mach: sh.office_get("machine") };
    for (n, d) in kit.task_files() {
        for l in Card::from_bytes(&n, &d).put_off(&h, since, sh.now()) {
            put(false, &cat(&[&l, b"\n"]));
        }
    }
    0
}

/// herdr_state STATE (OSC 7501 on Claude's terminal; Windows: kit.ps1's Herdr-State)
fn herdr(st: &str) {
    crate::hooks::herdr_now(st);
}

/// --hook's end: O (a block, or nothing) printed (--json: on stderr, as bash's json_mode has it), herdr_state working before it; nothing: the commits let through with no
/// kit-rs checked now (unchecked_redo), the ones refused a block
fn hook_out(json: bool, kit: &Kit, sh: &Sh, o: B) -> i32 {
    let ub = if o.is_empty() { unchecked_redo(kit, sh) } else { B::new() };
    if !ub.is_empty() {
        herdr("working");
        let u: B = ub.split(|&c| c == b'\n').collect::<Vec<_>>().join("；".as_bytes());
        put(json, &block(&cat(&["kit-rs 不在時放行的 commit，補查任務沒過：".as_bytes(), &u, "。改好 commit 訊息（Task: N）或補開卡".as_bytes()])));
    } else if !o.is_empty() {
        herdr("working");
        put(json, &o);
    }
    0
}

/// --hook's side actions, before the list (every machine with an agent): a question's --default whose time came, a --check
/// that passes (answered, their words nowhere); what agents left in the sources sent in the background (#252); Herdr told
/// Claude is idle (a block makes it working again); its last words kept on its terminal (#171). The first two only for a program
/// known to be in no sandbox (open_cell): this hook runs outside it, and both act on files such a cell may have written; the
/// patrol does them
fn side(kit: &Kit, sh: &Sh, tab: &[u8], hin: &[u8]) {
    if open_cell(sh, tab, hin) {
        crate::task_w::patrol::pend_quiet(sh);
        push_auto_bg(kit);
    }
    herdr("idle");
    let hc = if cfg!(windows) { in_path("hc").is_some() } else { sh.hc_path().is_some() };
    if env("CLAUDECODE") == b"1" && !env("HC_TERMINAL_ID").is_empty() && hc {
        if let Some(tp) = transcript_file(hin) {
            let s = crate::open::said(&[tp], false);
            if !s.is_empty() {
                let _ = sh.hc(&[b"report", b"idle", b"--app", b"claude-code", b"--said", &s]);
            }
        }
    }
}

/// the program whose hook this is is in no sandbox of kit's: kit open said so as it started it (BOXED), or said nothing and it is not
/// one kit puts in a sandbox; and the cell has no mark of another in its place, one nobody can read taken as there
fn open_cell(sh: &Sh, tab: &[u8], hin: &[u8]) -> bool {
    let here = !tab.is_empty() && !far_tab(tab);
    let said = match env(crate::fence::BOXED).as_slice() {
        b"0" => true,
        b"" => !codex_record(hin) && !(here && crate::llm::does(&sh.tab_get(tab, b"tool"), crate::llm::Llm::stands_in)),
        _ => false,
    };
    said && (!here || crate::swap::unmarked(sh, tab))
}

/// push_auto_bg : unix/kit's kit push --auto in the background (its words in push/auto.log, kept under 100 kB, after a
/// "== time" line), at most every 10 minutes (push/auto.stamp); never waited for. shortcut: no unix/kit that ran this
/// (no kit to run): not started
#[cfg(unix)]
fn push_auto_bg(kit: &Kit) {
    let k = crate::hooks::kit_exe().into_encoded_bytes();
    if env("KIT_PUSH_AUTO") == b"0" || k.is_empty() || !kit.conf.join("machine.yaml").is_file() {
        return;
    }
    let pst = kit.conf.join("push");
    if crate::push::in_10min(&pst.join("auto.stamp"), kit.now) || crate::nf::create_dir_all(&pst).is_err() {
        return;
    }
    let log = pst.join("auto.log");
    if log.is_file() && std::fs::metadata(&log).is_ok_and(|m| m.len() > 100000) {
        let _ = crate::nf::rename(&log, pst.join("auto.log.old"));
    }
    use std::io::Write as _;
    let Ok(mut f) = crate::nf::OpenOptions::new().create(true).append(true).open(&log) else { return };
    let _ = f.write_all(&cat(&[b"== ", date(&["+%Y-%m-%d %H:%M:%S"]).unwrap_or_default().as_bytes(), b"\n"]));
    let (Ok(o), Ok(e)) = (f.try_clone(), f.try_clone()) else { return };
    let _ = std::process::Command::new(p(&k))
        .args(["push", "--auto"])
        .env_remove("KIT_RS_TOP")
        .env_remove("KIT_RS_PID")
        .stdin(std::process::Stdio::null())
        .stdout(o)
        .stderr(e)
        .spawn();
}

/// (Windows) kit.ps1's Push-AutoBg: kit push --auto --bg started in the background (no window, not waited for), at most every
/// 10 minutes (push/auto.stamp); KIT_PUSH_AUTO=0 or no machine.yaml: not
#[cfg(windows)]
fn push_auto_bg(kit: &Kit) {
    if std::env::var_os("KIT_PUSH_AUTO").is_some_and(|v| v == "0") || !kit.conf.join("machine.yaml").exists() {
        return;
    }
    let d = kit.conf.join("push");
    let fresh = std::fs::metadata(d.join("auto.stamp")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < 600);
    if fresh || crate::nf::create_dir_all(&d).is_err() {
        return;
    }
    let Ok(me) = std::env::current_exe() else { return };
    crate::os::spawn_detached(&me, "push --auto --bg");
}

/// the hook is Codex's: its record is a rollout-….jsonl
fn codex_record(hin: &[u8]) -> bool {
    transcript(hin).is_some_and(|t| t.rsplit(|&c| c == b'/' || c == b'\\').next().unwrap_or(b"").starts_with(b"rollout-"))
}

/// the hook's transcript_path, the file there (Windows: as kit.ps1's ConvertFrom-Json has it, its JSON escapes undone)
fn transcript_file(hin: &[u8]) -> Option<B> {
    transcript(hin).map(|t| if cfg!(windows) { crate::hooks::ctx_unjs(&t) } else { t }).filter(|t| p(t).is_file())
}

/// unchecked_redo : (#291) this tab's commits kit task check-commit let through with no kit-rs (unchecked-commits.tsv, the
/// machine's), checked now by kit-rs (found by their first line, made then or after); the ones refused, "repo sha「line」：why"
/// a line. The file moved aside first (one added meanwhile: in a new one); what is not this tab's, or not found yet (a day at
/// most: amended, never made), written back. shortcut: its fields read as bash's IFS=$TAB read (empty ones run together); the
/// line matched with ==, not awk -v's escapes
fn unchecked_redo(kit: &Kit, sh: &Sh) -> B {
    use std::io::Write as _;
    let mut ub = B::new();
    let f = kit.conf.join("unchecked-commits.tsv");
    if !std::fs::metadata(&f).is_ok_and(|m| m.len() > 0) {
        return ub;
    }
    let u = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
    if crate::nf::rename(&f, &u).is_err() {
        return ub;
    }
    let td = crate::os::mktemp_d("kit-uc"); // (bash's mktemp: none, each line written back)
    let ok = td.is_some();
    let tmp = td.clone().unwrap_or_default().join("m");
    let mut me = env("KIT_TAB");
    if me.is_empty() {
        me = env("HC_TERMINAL_ID");
    }
    if me.is_empty() {
        me = cmd_out("id", &["-un"]).unwrap_or_default();
    }
    let now = sh.now();
    let back = |l: &[u8]| {
        if let Ok(mut o) = crate::nf::OpenOptions::new().create(true).append(true).open(&f) {
            let _ = o.write_all(&cat(&[l, b"\n"]));
        }
    };
    let rs = std::env::var_os("KIT_RS").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok()).unwrap_or_default();
    let d = crate::nf::read(&u).unwrap_or_default();
    let mut n = 0usize;
    for line in d.split_inclusive(|&c| c == b'\n').filter(|l| l.ends_with(b"\n")) {
        n += 1;
        let v = ifs_read(&line[..line.len() - 1], 5);
        let (t, r, l, w, o) = (&v[0], &v[1], &v[2], &v[3], &v[4]);
        let again = cat(&[t, b"\t", r, b"\t", l, b"\t", w, b"\t", o]);
        if *o != me || !ok {
            back(&again);
            continue;
        }
        let tn = crate::awk::num(t);
        let lg = git_out(r, &["log", "-n", "200", "--format=%H%x09%ct%x09%s"]).unwrap_or_default();
        let c = lines(&lg).find_map(|x| {
            let q: Vec<&[u8]> = x.split(|&c| c == b'\t').collect();
            (crate::awk::num(q.get(1).copied().unwrap_or(b"")) + 60.0 >= tn && q.get(2).copied().unwrap_or(b"") == l.as_slice()).then(|| q[0].to_vec())
        });
        let body = c.as_ref().and_then(|c| git_out(r, &["log", "-1", "--format=%B", &s(c)]));
        let Some((c, b)) = c.zip(body).filter(|(_, b)| crate::nf::write(&tmp, b).is_ok()) else {
            let t0 = if digits(t) { crate::awk::num(t) as i64 } else { 0 };
            if now - t0 <= 86400 {
                back(&again);
            }
            continue;
        };
        let _ = b;
        let o = std::process::Command::new(&rs)
            .args([std::ffi::OsStr::new("task"), std::ffi::OsStr::new("check-commit"), tmp.as_os_str()])
            .current_dir(p(r))
            .env_remove("KIT_RS_TOP")
            .env_remove("KIT_RS_PID")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .output();
        let (good, mut why) = match o {
            Ok(o) => (o.status.success(), o.stderr),
            Err(e) => (false, e.to_string().into_bytes()),
        };
        if good {
            continue;
        }
        while why.last() == Some(&b'\n') {
            why.pop();
        }
        let why = why.strip_prefix(b"kit: ").map(|x| x.to_vec()).unwrap_or(why);
        let base = &r[r.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..];
        if !ub.is_empty() {
            ub.push(b'\n');
        }
        ub.extend_from_slice(&cat(&[base, b" ", &c[..c.len().min(7)], "「".as_bytes(), l, "」：".as_bytes(), &why]));
    }
    // (a line added to it while it was read)
    let d2 = crate::nf::read(&u).unwrap_or_default();
    let rest: B = d2.split_inclusive(|&c| c == b'\n').skip(n).flatten().copied().collect();
    if !rest.is_empty() {
        if let Ok(mut o) = crate::nf::OpenOptions::new().create(true).append(true).open(&f) {
            let _ = o.write_all(&rest);
        }
    }
    if let Some(d) = td {
        let _ = crate::nf::remove_dir_all(d);
    }
    let _ = crate::nf::remove_file(&u);
    if !std::fs::metadata(&f).is_ok_and(|m| m.len() > 0) {
        let _ = crate::nf::remove_file(&f);
    }
    ub
}

/// bash's IFS=$TAB read -r of N names (a tab is IFS white space: tabs at the ends dropped, runs of them one): the first N-1
/// fields, the rest in the last
fn ifs_read(l: &[u8], nv: usize) -> Vec<B> {
    let mut r = l;
    let trim = |x: &[u8]| -> usize { x.iter().take_while(|&&c| c == b'\t').count() };
    let mut v = Vec::new();
    while v.len() + 1 < nv {
        r = &r[trim(r)..];
        let e = r.iter().position(|&c| c == b'\t').unwrap_or(r.len());
        v.push(r[..e].to_vec());
        r = &r[e..];
    }
    r = &r[trim(r)..];
    let e = r.len() - r.iter().rev().take_while(|&&c| c == b'\t').count();
    v.push(r[..e].to_vec());
    v
}

/// git -C DIR ARGS : its stdout, trailing new lines kept; None: it failed
fn git_out(dir: &[u8], a: &[&str]) -> Option<B> {
    let o = std::process::Command::new("git").arg("-C").arg(p(dir)).args(a).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    o.status.success().then_some(o.stdout)
}

/// kit_behind : 「這台 kit A，最新 B：kit self-update」 when the newest signed kit (approvals' approved.txt, no pull) is newer
/// than this one, else empty. Offline: that commit's VERSION in kit's own clone (unix/kit's .repo); not there yet: fetched in
/// the background, once in 6 hours (t1d6 #152: a Mac on 0.32.33 for a day)
pub(crate) fn kit_behind(kit: &Kit) -> B {
    let lib = crate::status::kit_lib();
    let ver = crate::items::kit_version(&Some(lib.clone()));
    let mut ck = crate::check::Ck::from_env();
    let mut ap = ck.yget(&pb(&kit.conf.join("machine.yaml")), b"approvals").join(&b'\n');
    while ap.last() == Some(&b'\n') {
        ap.pop();
    }
    if ap.is_empty() || ver == b"dev" {
        return B::new();
    }
    let Ok(mut repo) = crate::nf::read(lib.join(".repo")) else { return B::new() };
    while repo.last() == Some(&b'\n') {
        repo.pop();
    }
    if !p(&cat(&[&repo, b"/.git"])).is_dir() {
        return B::new();
    }
    let d: PathBuf = if crate::check::is_url(&ap) {
        std::env::var_os("AGENTKIT_SOURCES").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("agentkit")).join(".approvals")
    } else {
        p(&ap)
    };
    let mut o = git_out(&repo, &["remote", "get-url", "origin"]).unwrap_or_default();
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    let nm = crate::check::src_name(&o).to_vec();
    let at = crate::nf::read(d.join("approved.txt")).unwrap_or_default();
    let sha = lines(&at).find_map(|l| {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let f: Vec<&[u8]> = l.split(|c| *c == b' ' || *c == b'\t').filter(|x| !x.is_empty()).collect();
        (f.len() == 2 && f[0] == nm.as_slice()).then(|| f[1].to_vec())
    });
    let Some(sha) = sha else { return B::new() };
    let Some(mut v) = git_out(&repo, &["show", &format!("{}:VERSION", s(&sha))]) else {
        let st = kit.conf.join(".kit-latest-fetch");
        let fresh = std::fs::metadata(&st).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < 360 * 60);
        if !fresh && crate::nf::write(&st, b"").is_ok() {
            let mut c = std::process::Command::new("git");
            c.arg("-C").arg(p(&repo)).args(["fetch", "-q", "--no-recurse-submodules", "origin"]);
            if env("GIT_SSH_COMMAND").is_empty() && git_out(&repo, &["config", "core.sshCommand"]).is_none_or(|x| x.is_empty()) {
                c.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
            }
            let _ = c.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_LFS_SKIP_SMUDGE", "1").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
        }
        return B::new();
    };
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    // awk -F. '{ sub(/\+.*/, ""); sprintf("%09d%09d%09d", $1, $2, $3) }', the two compared as strings
    let key = |x: &[u8]| -> String {
        let x = &x[..x.iter().position(|&c| c == b'+').unwrap_or(x.len())];
        let f: Vec<&[u8]> = x.split(|&c| c == b'.').collect();
        (0..3).map(|i| format!("{:09}", crate::awk::num(f.get(i).copied().unwrap_or(b"")) as i64)).collect()
    };
    if key(v.split(|&c| c == b'\n').next().unwrap_or(b"")) <= key(&ver) {
        return B::new();
    }
    let vv: B = v.iter().copied().filter(|&c| c != b'\r' && c != b'\n').collect();
    cat(&["這台 kit ".as_bytes(), &ver, "，最新 ".as_bytes(), &vv, "：kit self-update".as_bytes()])
}

/// the messages that came into the cell, in the last 128 KB of its transcript F (Claude's: a prompt, or one put in during a turn; Codex's: a user's)
fn came_in(f: &[u8]) -> Vec<B> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let Ok(mut r) = crate::nf::File::open(p(f)) else { return Vec::new() };
    let n = r.metadata().map_or(0, |m| m.len());
    let mut d = B::new();
    if r.seek(SeekFrom::Start(n.saturating_sub(131072))).is_err() || r.read_to_end(&mut d).is_err() {
        return Vec::new();
    }
    let has = |l: &[u8], w: &str| index_of(l, w.as_bytes()).is_some();
    lines(&d).filter(|l| has(l, "\"queued_command\"") || has(l, "\"type\":\"user\"") && !has(l, "\"tool_result\"") || has(l, "\"type\":\"response_item\"") && has(l, "\"role\":\"user\"")).map(<[u8]>::to_vec).collect()
}
/// one of the messages SAID gives the action KEY (card:act:K) to the cell, or says what it waited for came
fn gave(said: &[B], key: &[u8]) -> bool {
    let k = s(key);
    let Some((n, k)) = k.split_once(":act:") else { return false };
    let (card, gives, act) = (format!("#{n}] "), format!("#{n}] 行動 #{k} 派給你了："), [format!("行動 #{k}："), format!("；#{k}：")]);
    said.iter().map(|l| s(l)).any(|l| l.contains(&gives) || l.split(&card).skip(1).any(|m| m.starts_with("等的事到了：") && act.iter().any(|a| m.contains(a))))
}

const NAMED: &str = "站長看不懂只列題名：一次帶他做一件——這是什麼（白話）、在哪裡按什麼、按了之後會怎樣；其他的在 Kit『等你』那頁排好就好。";
/// said_nudge : (#256, jay 12/9: tabs ended on a bare 「還在等你：1. … 2. …」 and sat idle) its last words (the transcript) name 2+
/// of this machine's kit pending ids, or one on a line of under 15 Chinese characters: told to take him through one; else they
/// ask jay to do or decide something (等你、要你、請你 …) and this tab has no question open about that (#839): told to put it in kit pending. Blocks
/// once a message (tab.tsv's saidnudge); true: blocked (the caller checked: not after a block, a tab.tsv, a transcript)
fn said_nudge(json: bool, kit: &Kit, sh: &Sh, h: &Here, hin: &[u8]) -> bool {
    let Some(tp) = transcript_file(hin) else { return false };
    let m = page_name(&crate::open::said(&[tp], true));
    if m.is_empty() {
        return false;
    }
    let pd = kit.conf.join("notes/pending");
    let ids = crate::pending::ids(&pd);
    let r: &str = match said_kind(&m, &ids) {
        Some(true) => NAMED,
        Some(false) => {
            // a question of its own open about this: the App has it (#839: one about something else lets nothing through: jay
            // could not tell what the tab waited for)
            // (#492: he is sent to 「找我的」: a question of any tab's there about this will do, he finds it; #693: one of this
            // tab's by the same words in another order too, 「規則註記要不要拿掉」 was held over 「規則裡像…的註記要拿掉嗎」)
            let x = said_about(&m);
            let named = x.contains("找我的");
            let own = |p: &crate::pending::Item| (!h.htab.is_empty() && p.tab == h.htab) || (!h.hagent.is_empty() && p.agent == h.hagent);
            if crate::pending::read_all(&pd).iter().any(|p| (named || own(p)) && same_matter(&x, &p.what) || named && own(p) && near_matter(&x, &p.what)) {
                return false;
            }
            // the questions on the cards' machine: asked there; not reached: no block
            let mut hung_ids = ids.clone();
            if env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty() {
                let j = crate::task_w::far::far_pend_json(sh);
                let tab = if h.htab.is_empty() { B::new() } else { cat(&[&sh.office_get("machine"), b"/", &h.htab]) };
                if asked_by(&j, b"what", Some((&tab, &h.hagent))).is_none_or(|q| q.iter().any(|q| same_matter(&x, q) || named && near_matter(&x, q))) || named && asked_by(&j, b"what", None).is_some_and(|q| q.iter().any(|q| same_matter(&x, q))) {
                    return false;
                }
                hung_ids.extend(asked_by(&j, b"id", None).unwrap_or_default());
            }
            // (the sentence names one that is hung, by the name only a cell knows: say what it is, not hang it again)
            if asks_in(&m).is_some_and(|w| hung_ids.iter().any(|i| !i.is_empty() && w.contains(&*s(i)))) { NAMED } else {
            "要站長做的事掛成題目，App 才能帶他一題一題做：kit pending add \"<白話一句是什麼>\" --task <卡號> --then \"<按了之後會怎樣>\" --choice …（只能他手做的加 --by-hand）；回覆裡不要列題名，說『在等你那頁』就好。這一格別的題不算；同一件事已經掛了就把話說成跟那題一樣。"
            }
        }
        None => return false,
    };
    // (Windows: kit.ps1's, SHA-1's first 16)
    let hs = if cfg!(windows) { crate::sha::dashed(&crate::sha::sha1(&m)).replace('-', "")[..16].to_string().into_bytes() } else { crate::list::cksum(&m).0.to_string().into_bytes() };
    if sh.tab_get(&h.htab, b"saidnudge") == hs || !sh.tab_set(&h.htab, b"saidnudge", &hs) || sh.tab_get(&h.htab, b"saidnudge") != hs {
        return false; // (not kept: no block, or it would block every time)
    }
    herdr("working");
    let mut r = r.as_bytes().to_vec();
    if said_kind(&m, &ids) == Some(false) {
        // (#693: held twice in a night over a word, one of the two over a question he had answered a moment before)
        if let Some(w) = asks_in(&m).or_else(|| last_asks(&m)) {
            r = cat(&["是這句：「".as_bytes(), &crate::sh::office_cut(w.trim().as_bytes(), 150), "」。".as_bytes(), &r]);
        }
        if let Some((q, a)) = just_answered(&crate::nf::read(kit.conf.join("decisions.log")).unwrap_or_default(), sh.now() as f64, &h.htab, &said_about(&m)) {
            r = cat(&["你掛的「".as_bytes(), &q, "」他剛答了：「".as_bytes(), &a, "」，不用再掛，照答案接著做、改寫那句。不是同一件才照下面做。".as_bytes(), &r]);
        }
    }
    put(json, &block(&r));
    true
}

/// M with the page of what waits for him, 等你 since Kit mod 1.119, under its name before that, 找我的: one name to look for
/// below, and no 等你 in it that reads as a question (#1272: every cell sent him to 找我的, a page he could not find)
fn page_name(m: &[u8]) -> B {
    let m = ["「等你」", "『等你』", "“等你”"].iter().fold(s(m).to_string(), |m, q| ["那頁", "那一頁", "頁", "那題", " 那頁", " 頁"].iter().fold(m, |m, w| m.replace(&format!("{q}{w}"), &format!("「找我的」{w}"))));
    // (with no quotes: the page only when what comes next says so, 「在等你那頁按」; 「我在等你那頁設計稿的回覆」 waits for him)
    let page = |r: &str| r.chars().next().is_none_or(|c| !c.is_alphanumeric()) || ["按", "上", "裡", "最", "看"].iter().any(|w| r.starts_with(w));
    let one = |m: String, w: &&str| {
        let mut p = m.split(*w);
        let first = p.next().unwrap_or("").to_string();
        p.fold(first, |o, r| o + if page(r) { "找我的" } else { *w } + r)
    };
    ["等你那頁", "等你那一頁", "等你頁"].iter().fold(m, one).into_bytes()
}

/// what TAB asked about X that he answered in the hour before NOW, in decisions.log's lines D: (question, answer), the newest
fn just_answered(d: &[u8], now: f64, tab: &[u8], x: &str) -> Option<(B, B)> {
    let f = d.split(|&c| c == b'\n').rev().take(50).map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>());
    f.filter(|f| f.len() > 5 && !tab.is_empty() && f[5] == tab).find(|f| now - s(f[0]).parse::<f64>().unwrap_or(0.0) < 3600.0 && same_matter(x, f[2])).map(|f| (f[2].to_vec(), f[3].to_vec()))
}

/// KEY (what, id) of the questions BY (tab, agent) asked, no BY everyone's, of a kit pending --json (all on one line; its
/// "answered" are not waiting); None: not reached
fn asked_by(j: &[u8], key: &[u8], by: Option<(&[u8], &[u8])>) -> Option<Vec<B>> {
    if j.is_empty() {
        return None; // (Doc takes nothing as {})
    }
    let d = crate::json::Doc::parse(j).ok()?.leaves();
    // (pending TAB i TAB key TAB value, the value as JSON has it)
    let f: Vec<Vec<&[u8]>> = d.split(|&c| c == b'\n').map(|l| l.splitn(4, |&c| c == b'\t').collect()).filter(|f: &Vec<&[u8]>| f.len() == 4 && f[0] == b"pending").collect();
    let is = |v: &[u8], x: &[u8]| !x.is_empty() && crate::hook::json_unq(v) == x;
    let mine: Vec<&[u8]> = f.iter().filter(|f| by.is_some_and(|(tab, agent)| (f[2] == b"tab" && is(f[3], tab)) || (f[2] == b"agent" && is(f[3], agent)))).map(|f| f[1]).collect();
    Some(f.iter().filter(|f| f[2] == key && (by.is_none() || mine.contains(&f[1]))).map(|f| crate::hook::json_unq(f[3])).collect())
}

/// L without what is between 「 and its 」: words it tells of, not says (#839: 「標題列寫「等你：…」」 was held as a question). A
/// quote naming 在找我的 stays (said_kind reads it), one not closed on the line too
fn no_quotes(l: &str) -> String {
    let (mut out, mut open): (String, Vec<usize>) = (String::new(), Vec::new());
    for c in l.chars() {
        out.push(c);
        if c == '「' {
            open.push(out.len());
        } else if let (Some(i), '」') = (open.last().copied(), c) {
            open.pop();
            if !out[i..].contains("在找我的") {
                out.truncate(i);
                out.push(c);
            }
        }
    }
    out
}

/// Words that say nothing is asked of him, and words with a cue in them that ask nothing (the page is named 等你)
const NOT_ASKED: &[&str] = &["沒有在等你", "沒在等你", "沒有等你", "不用等你", "沒有任何事要你", "沒有事要你", "沒有要你", "不需要你", "不要你", "不用你", "沒有行動在等你", "沒有新的事要你"];
const TOLD: &[&str] = &["你要知道", "你要注意", "等你頁", "等你下一個", "等你交代", "是你要的", "接近你要的", "要你做的都在", "在等你這台", "在等你的題", "在等你的還是"];
/// a sentence of these tells of a question hung, or to be (#492 12/31: 6 of 22 held in a day, each under a last line that said
/// nothing waits on him: 「審過後我會掛一題，請你按一次指紋」「t10 掛了一題要你簽」)
const HUNG: &[&str] = &["掛一題", "掛了一題", "掛題", "掛出來", "掛著", "掛在"];
fn hung(x: &str) -> bool {
    HUNG.iter().any(|t| x.contains(t)) && !x.contains("在等你")
}

/// L without each 請你 that does not start a phrase, to that phrase's end: 「審過後會請你按」 tells of it, 「先看圖，請你按通過」 asks
fn no_told(l: &str) -> String {
    phrases(l, |p| p.find("請你").filter(|&i| !p[..i].chars().all(|c| c.is_ascii_digit() || " -.#*（）()麻煩".contains(c))))
}

/// L, each phrase of it up to where CUT says
fn phrases(l: &str, cut: impl Fn(&str) -> Option<usize>) -> String {
    l.split_inclusive(['，', '。', '；', '：', '、', ',', ';', ':']).map(|p| cut(p).map_or(p, |i| &p[..i])).collect()
}

/// no_told, under a last line saying nothing waits on him: 請你 only for what he alone does (#693: 「請你圈出句中的動作」 is a
/// teacher's word to a pupil, told again), 在等你 only where a phrase starts or for that too (「已經有 5 本在等你處理」 tells of
/// others', 「有一題在等你按指紋」 asks)
fn no_told_done(l: &str) -> String {
    const HIS: &[&str] = &["按", "簽", "同意", "決定", "輸入", "登入", "點", "打開", "自己", "選", "回", "確認"];
    let his = |p: &str| HIS.iter().any(|w| p.contains(w));
    let ask = |p: &str| p.find("請你").filter(|&i| !his(&p[i..]));
    let wait = |p: &str| {
        p.find("在等你").filter(|&i| {
            let b = ["另外", "目前", "現在", "還有", "還", "也", "都", "我"].iter().fold(p[..i].to_string(), |b, w| b.replace(w, ""));
            b.chars().any(char::is_alphabetic) && !his(&p[i..])
        })
    };
    // (「有一題在等你，按指紋就好」: what he does comes after the comma)
    let l = ["按指紋", "按一下", "按可以", "按通過", "簽", "點一下", "打開", "登入", "輸入", "選"].iter().fold(l.to_string(), |l, w| l.replace(&format!("在等你，{w}"), &format!("在等你{w}")));
    phrases(&no_told(&l), |p| ask(p).into_iter().chain(wait(p)).min())
}

/// M's last line with something on it says nothing waits on him, and asks nothing next to it (「沒有在等你做 A，B 在等你按」 does)
fn closes(m: &[u8]) -> bool {
    let m = s(m);
    let l = no_quotes(m.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or(""));
    let rest: String = NOT_ASKED.iter().chain(TOLD).fold(l.clone(), |x, t| x.replace(t, "")).split_inclusive(['。', '！', '？', '；']).filter(|x| !hung(x)).collect();
    let rest = no_told(&rest);
    // (「裝 B 不用你動手」 tells of B only)
    NOT_ASKED.iter().any(|t| *t != "不用你" && l.contains(t)) && !["等你", "要你", "請你", "你按", "你決定", "你簽"].iter().any(|t| rest.contains(t))
}

/// The first sentence of M that asks jay (等你、要你 …), None none
fn asks_in(m: &[u8]) -> Option<String> {
    // (#377: 「不用你處理」 said somewhere: only a line that asks him outright is one; a thing for later 「到時…給你決定」 is not)
    let has = |x: &[u8], t: &str| index_of(x, t.as_bytes());
    let cues: &[&str] = &["等你", "要你", "請你", "你要", "你按", "你決定", "你簽"];
    let cues = if ["不用你處理", "不用你做", "不需要你"].iter().any(|t| has(m, t).is_some()) { &cues[..3] } else { cues };
    // (#839 action 37: his own last line says nothing waits on him: 「你按了通過」「要你簽的題目沒動」「回到等你」 above it tell of
    // something, only the words that ask outright still do)
    // (#492 12/25: 200 of 394 held in four days had that last line; 9 asked him something, all 「在等你」 or 「你決定」. The others
    // tell of later or of another tab: 「審過再請你按」「不用請你簽」)
    let done = closes(m);
    let cues = if done { &["請你", "在等你", "你決定"][..] } else { cues };
    let later = |x: &[u8]| ["到時", "之後", "以後", "排在最後"].iter().any(|t| has(x, t).is_some());
    m.split(|&c| c == b'\n').find_map(|ln| {
        no_quotes(&s(ln)).split(['。', '！', '？', '；']).find(|st| {
            // (the word before the cue: 「按了之後會上線」 still asks now)
            // (#492 12/19: 「副作用你要知道」 tells him, asks nothing)
            // (#839: the rule's own last line 「沒有在等你，在等 CI 跑完」 says he is not asked)
            let st = NOT_ASKED.iter().chain(TOLD).fold(st.to_string(), |x, t| x.replace(t, ""));
            let st = if done && hung(&st) { String::new() } else if done { no_told_done(&st) } else { st };
            let st = st.as_bytes();
            // (#492 12/19) a sentence saying 「在找我的」: that thing is a question already (maybe another tab's), as this hook asks
            has(st, "在找我的").is_none() && cues.iter().filter_map(|c| has(st, c)).min().is_some_and(|i| !later(&st[..i]))
        }).map(String::from)
    })
}

/// said_nudge's awk on the last words M: Some(true) ids (2+ of IDS named, or one on a line of under 15 Chinese characters), Some(false)
/// a line that asks jay (等你、要你 …), None neither. An id named: not with a letter, digit or _ right before or after it
/// (#839) its last line asking him to say yes (「…，可以嗎？」「要我先改 A 嗎？」) asks too, unless it says 「在找我的」
fn said_kind(m: &[u8], ids: &[B]) -> Option<bool> {
    let w = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let (ask, mut short) = (last_asks(m).or_else(|| asks_in(m)).is_some(), false);
    let mut seen: Vec<&[u8]> = Vec::new();
    for ln in m.split(|&c| c == b'\n') {
        let mut c: i64 = -1;
        for id in ids.iter().filter(|x| !x.is_empty()) {
            let mut l: &[u8] = ln;
            while let Some(p) = index_of(l, id) {
                // (awk's substr(l, p - 1, 1) of the string as it is cut so far)
                if !w(p.checked_sub(1).and_then(|i| l.get(i))) && !w(l.get(p + id.len())) {
                    if !seen.contains(&&id[..]) {
                        seen.push(id);
                    }
                    if c < 0 {
                        c = ln.iter().filter(|&&b| (0xe4..=0xe9).contains(&b)).count() as i64;
                    }
                    if c < 15 {
                        short = true;
                    }
                    break;
                }
                l = &l[p + 1..];
            }
        }
    }
    if seen.len() >= 2 || seen.len() == 1 && short {
        Some(true)
    } else if ask {
        Some(false)
    } else {
        None
    }
}

/// M's last line with something on it, when it is a question that waits for his yes: ends in ？ or ?, with 可以嗎、要不要、要我 … in it
fn last_asks(m: &[u8]) -> Option<String> {
    let m = s(m);
    let l = m.lines().map(|l| l.trim_matches(|c: char| c.is_whitespace() || "*_`」』）)".contains(c))).filter(|l| !l.is_empty()).last().unwrap_or("");
    let l = l.trim_end_matches(['？', '?']).len().lt(&l.len()).then_some(l).unwrap_or("");
    let asks = !l.contains("在找我的") && ["可以嗎", "好嗎", "行嗎", "同意嗎", "要不要", "要我", "我先", "我可以", "讓我"].iter().any(|t| l.contains(t));
    asks.then(|| l.to_string())
}

/// The paragraphs of M that ask him (a line with a cue, the last line), the words said_nudge compares with a question
fn said_about(m: &[u8]) -> String {
    let m = s(m);
    let v: Vec<&str> = m.split("\n\n").filter(|p| !p.trim().is_empty()).collect();
    let n = v.len();
    v.iter().enumerate().filter(|(i, p)| i + 1 == n || said_kind(p.as_bytes(), &[]) == Some(false)).map(|(_, p)| *p).collect::<Vec<_>>().join("\n")
}

/// X and the question Q are about one thing: 4 characters in a row in both, 2+ of them Chinese, or 8 letters and digits; the
/// words every question has (要你同意、可以嗎 …) count for nothing
fn same_matter(x: &str, q: &[u8]) -> bool {
    let x = own_words(x);
    own_words(&s(q)).split('\n').any(|w| {
        let c: Vec<char> = w.chars().collect();
        c.windows(4).any(|g| g.iter().filter(|c| !c.is_ascii()).count() >= 2 && x.contains(&g.iter().collect::<String>())) || c.windows(8).any(|g| x.contains(&g.iter().collect::<String>()))
    })
}

/// X and the question Q share 2 words of two characters, wherever they stand in them (的, 一, 哪 … make none)
fn near_matter(x: &str, q: &[u8]) -> bool {
    let pairs = |t: &str| -> std::collections::BTreeSet<Vec<char>> {
        let t: Vec<char> = own_words(t).chars().map(|c| if c.is_ascii() || "的了是在有和跟一不這那哪個要你我他題按頁".contains(c) { '\n' } else { c }).collect();
        t.windows(2).filter(|w| !w.contains(&'\n')).map(<[char]>::to_vec).collect()
    };
    pairs(x).intersection(&pairs(&s(q))).count() >= 2
}

/// T in lower case without the words every question has; what is no letter or digit, and those, a new line
fn own_words(t: &str) -> String {
    const ALL: &[&str] = &["要你同意", "要你決定", "要你按", "等你", "要你", "請你", "你要", "你按", "你決定", "你簽", "可以嗎", "好嗎", "行嗎", "同意嗎", "要不要", "站長", "驗收", "現在", "之後"];
    ALL.iter().fold(t.to_lowercase(), |t, w| t.replace(w, "\n")).chars().filter(|c| !matches!(c, ' ' | '-' | '_' | '.')).map(|c| if c.is_alphanumeric() { c } else { '\n' }).collect()
}

/// {"decision": "block", "reason": TEXT} and a new line
fn block(r: &[u8]) -> B {
    cat(&[b"{\"decision\": \"block\", \"reason\": ", &json_s(r), b"}\n"])
}

/// ONLY (KIT_ONLY, tools.only by commas; empty: every tool) can mark an action done or say what it waits for
pub(crate) fn can_mark(only: &[u8]) -> bool {
    let has = |t: &[u8]| matches!(t, b"Bash" | b"PowerShell" | b"mcp__kit-task__done" | b"mcp__kit-task__wait" | b"mcp__kit-task" | b"mcp__kit-task__*");
    only.trim_ascii().is_empty() || only.split(|&c| c == b',').any(|t| has(t.trim_ascii()))
}

/// The block for what is left (X its lines for people, K tab.tsv's key).
fn left_block(x: &[B], k: &[u8]) -> B {
    let x = x.join("；".as_bytes());
    let w: &[u8] = if x.ends_with("。".as_bytes()) || x.ends_with("！".as_bytes()) || x.ends_with("？".as_bytes()) { b"" } else { "。".as_bytes() };
    let ck = cat(&[b",", k]);
    let uw: &[u8] = if index_of(&ck, b":user:").is_some() || index_of(&ck, b":chan:").is_some() { "站長問的先回（kit task say N --kind reply、kit channel reply 頻道 編號）；".as_bytes() } else { b"" };
    block(&cat(&[
        "這格還有任務上的事沒做完：".as_bytes(),
        &x,
        w,
        "做完用 kit task act N k done --proof \"跑了什麼、看到什麼\" 標掉（目標卡：做到完成條件，kit task done N … --proof …）；".as_bytes(),
        uw,
        "真的要等，用 kit task act N k --wait 種類:鍵 記下等什麼（ci:<sha>、pr:<號碼>、review:<sha>、ask:<題名或格>、time:<HH:MM>、on:subagent-<Agent 工具給的 agentId>（背景助手做完自動到）、on:<名字>（背景 shell 指令後面加 ; kit event on <名字> done）；到了 kit 叫醒你），等別人就用 kit task say N 說等誰，再停。不用等的事直接做，不要拿 time: 當佔位。".as_bytes(),
    ]))
}

/// --mid's M as the context of the hook HIN came from (none: nothing)
fn mid_out(hin: &[u8], m: B) -> i32 {
    if !m.is_empty() {
        let ev: &[u8] = if crate::hooks::str_of(b"hook_event_name", hin) == b"PostToolUseFailure" { b"PostToolUseFailure" } else { b"PostToolUse" };
        put(false, &cat(&[b"{\"hookSpecificOutput\": {\"hookEventName\": \"", ev, b"\", \"additionalContext\": ", &json_s(&m), b"}}\n"]));
    }
    0
}
/// grep -q '"stop_hook_active": *true' (a line of it)
fn hook_active(hin: &[u8]) -> bool {
    let k = b"\"stop_hook_active\":";
    let mut s = hin;
    while let Some(i) = index_of(s, k) {
        let r = &s[i + k.len()..];
        let r = &r[r.iter().position(|&c| c != b' ').unwrap_or(r.len())..];
        if r.starts_with(b"true") {
            return true;
        }
        s = &s[i + 1..];
    }
    false
}

/// str_of transcript_path : the first "transcript_path" : "<value>" on a line (its raw value), none when not there or empty
fn transcript(hin: &[u8]) -> Option<B> {
    let sp = |c: u8| matches!(c, b' ' | b'\t' | b'\r' | 0x0b | 0x0c);
    for l in hin.split(|&c| c == b'\n') {
        let mut s = l;
        while let Some(i) = index_of(s, b"\"transcript_path\"") {
            let mut r = &s[i + 17..];
            r = &r[r.iter().position(|&c| !sp(c)).unwrap_or(r.len())..];
            if let Some(r) = r.strip_prefix(b":") {
                let r = &r[r.iter().position(|&c| !sp(c)).unwrap_or(r.len())..];
                if let Some(r) = r.strip_prefix(b"\"") {
                    if let Some(e) = r.iter().position(|&c| c == b'"') {
                        return Some(r[..e].to_vec()).filter(|v| !v.is_empty());
                    }
                }
            }
            s = &s[i + 1..];
        }
    }
    None
}


/// CHAN_AWK's left over each channel here (by name): your words in it sent to this tab or its agent, not answered yet.
/// shortcut: the channels in byte order, as bash's glob has them in the C locale and on a Mac; another locale may sort - differently
fn chan_left(kit: &Kit, h: &Here) -> Vec<B> {
    let d = kit.conf.join("notes/channels");
    let mut names: Vec<B> = crate::nf::read_dir(&d)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter_map(|n| n.strip_suffix(b".tsv").map(|x| x.to_vec())).collect())
        .unwrap_or_default();
    names.sort_by(|a, b| cat(&[a, b".tsv"]).cmp(&cat(&[b, b".tsv"])));
    let mut o = Vec::new();
    for ch in names {
        let f = d.join(p(&cat(&[&ch, b".tsv"])));
        if !valid_name(&ch) || !f.is_file() {
            continue;
        }
        let data = crate::nf::read(&f).unwrap_or_default();
        let key = |x: &[u8]| crate::awk::key(x);
        let mut said: Vec<(&[u8], &[u8], &[u8], &[u8])> = Vec::new(); // say|reply: kind, agent, tab, text
        let mut an = std::collections::HashSet::new();
        let mut dl: std::collections::HashMap<i64, (&[u8], &[u8])> = std::collections::HashMap::new();
        for l in lines(&data) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f.len() < 5 || !digits(f[0]) {
                continue;
            }
            let e = f.get(5).copied().unwrap_or(b"");
            match f[1] {
                b"nudge" => {}
                b"deliver" => {
                    if let Some(i) = key(e) {
                        dl.insert(i, (f[2], f[3]));
                    }
                }
                b"say" | b"reply" => {
                    said.push((f[1], f[2], f[3], f[4]));
                    if f[1] == b"reply" {
                        if let Some(i) = key(e) {
                            an.insert(i);
                        }
                    } else if split_made(f[4]) {
                        an.insert(said.len() as i64);
                    }
                }
                _ => {}
            }
        }
        for (i, &(k, a, b, x)) in said.iter().enumerate() {
            let i = i as i64 + 1;
            let to = dl.get(&i);
            if k == b"say" && a.is_empty() && b.is_empty() && !an.contains(&i) && to.is_some_and(|(t, tb)| (!t.is_empty() && *t == h.hagent.as_slice()) || (!tb.is_empty() && *tb == h.htab.as_slice())) {
                o.push(cat(&[&ch, b"\x1fchan\x1f", i.to_string().as_bytes(), b"\x1f", x]));
            }
        }
    }
    o
}

/// $5 ~ /^\[#[^] ]+ #[0-9]+\] 開工：/ && index($5, "。分工："): split_open said the split made already (no one is to answer it)
fn split_made(x: &[u8]) -> bool {
    let Some(r) = x.strip_prefix(b"[#") else { return false };
    let Some(sp) = r.iter().position(|&c| c == b']' || c == b' ') else { return false };
    if sp == 0 || r[sp] != b' ' {
        return false;
    }
    let Some(r) = r[sp..].strip_prefix(b" #") else { return false };
    let nd = r.iter().take_while(|c| c.is_ascii_digit()).count();
    nd > 0 && r[nd..].starts_with("] 開工：".as_bytes()) && index_of(x, "。分工：".as_bytes()).is_some()
}

/// stop_commits SINCE : how many commits HEAD here has after then with no card (Task: N), not naming another tab (Herdr:)
fn stop_commits(s0: &[u8], htab: &[u8]) -> i64 {
    let o = std::process::Command::new("git")
        .args(["log", "HEAD", &format!("--since=@{}", s(s0)), "--format=%x01%ct%n%B"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map(|o| o.stdout)
        .unwrap_or_default();
    let t0 = crate::awk::num(s0);
    let mut c = 0;
    for r in o.split(|&c| c == 1) {
        if !r.iter().any(|c| !matches!(c, b' ' | b'\t' | b'\n')) {
            continue;
        }
        let l: Vec<&[u8]> = r.split(|&c| c == b'\n').collect();
        if crate::awk::num(l[0]) <= t0 {
            continue;
        }
        let mut on = true;
        for x in &l {
            if let Some(t) = x.strip_prefix(b"Herdr:") {
                let t = &t[t.iter().position(|&c| c != b' ' && c != b'\t').unwrap_or(t.len())..];
                if t.is_empty() {
                    continue;
                }
                let e = t.iter().rposition(|&c| !matches!(c, b' ' | b'\t' | b'\r')).map_or(0, |e| e + 1);
                let t = &t[..e];
                let t = &t[t.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..];
                on = t == htab;
            }
        }
        if l.iter().any(|x| x.strip_prefix(b"Task:").is_some_and(|t| t.iter().find(|&&c| c != b' ' && c != b'\t').is_some_and(u8::is_ascii_digit))) {
            on = false;
        }
        c += on as i64;
    }
    c
}

/// kit task mine's lines (the cards this tab is on, not done)
pub fn mine(kit: &Kit, h: &Here) -> Vec<B> {
    let c = crate::card::Ctx::new(kit.now);
    kit.task_files().iter().flat_map(|(n, d)| Card::from_bytes(n, d).left(&c, h, true)).collect()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn protected_setup_handoff_only_queues_for_swapped_gpt_reviewers() {
        let setup = cat(&[b"1547", &[US], b"act", &[US], b"1", &[US], b"read setup receipts"]);
        let ordinary = cat(&[b"1547", &[US], b"act", &[US], b"2", &[US], b"read source status"]);
        let mut calls = 0;
        assert_eq!(handoff_setup(true, true, true, &[setup.clone()], || { calls += 1; Ok("queued".into()) }), Ok(Some("queued".into())));
        assert_eq!(calls, 1);
        assert_eq!(handoff_setup(false, true, true, &[setup.clone()], || { calls += 1; Ok("queued".into()) }), Ok(None));
        assert_eq!(handoff_setup(true, false, true, &[setup.clone()], || { calls += 1; Ok("queued".into()) }), Ok(None));
        assert_eq!(handoff_setup(true, true, false, &[setup.clone()], || { calls += 1; Ok("queued".into()) }), Ok(None));
        assert!(setup_action(&setup), "no Claude room leaves the setup action in the ordinary pending list");
        assert_eq!(handoff_setup(true, true, true, &[ordinary], || { calls += 1; Ok("queued".into()) }), Ok(None));
        assert_eq!(calls, 1);
    }
    #[test]
    fn stopcheck_requests_once_then_patrol_returns_to_mark_from_provider() {
        let dir = crate::os::mktemp_d("kit-stop-setup-return").unwrap();
        let sh = Sh::new(dir.clone());
        let tab = b"t9";
        let swap_dir = dir.join("ctx/gpt-swap");
        crate::nf::create_dir_all(&swap_dir).unwrap();
        crate::nf::create_dir_all(sh.tab_dir(tab)).unwrap();
        crate::nf::write(
            swap_dir.join("t9"),
            format!("in\tclaude\tcodex\t01a00000-0000-7000-8000-000000000001\t{}\tab12\tsecurity\t{}\tGPT\n", sh.now(), dir.display()),
        ).unwrap();
        let line = cat(&[b"1547", &[US], b"act", &[US], b"1", &[US], b"read setup receipts"]);
        let mut calls = 0;
        let returned = handoff_setup(true, crate::swap::gpt_in(&sh, tab), true, &[line.clone()], || {
            calls += 1;
            Ok(crate::swap::setup_return_request(&sh, tab).unwrap().unwrap())
        });
        assert!(returned.as_ref().is_ok_and(|v| v.as_ref().is_some_and(|s| s.contains("等巡邏"))));
        assert_eq!(crate::swap::mark(&sh.tab_dir(tab)).unwrap().step, "in");
        assert_eq!(crate::nf::read_to_string(swap_dir.join(".setup-back/t9")).unwrap(), format!("pending\t{}\n", crate::swap::mark(&sh.tab_dir(tab)).unwrap().token));
        let mut starts = 0;
        let mut quiet_checks = 0;
        let request = crate::swap::mark(&sh.tab_dir(tab)).unwrap();
        assert!(!crate::swap::setup_patrol_if_ready(&sh, tab, &request, false, true, || { quiet_checks += 1; true }, || { starts += 1; true }), "no Claude room must not inspect or consume the request");
        assert_eq!(quiet_checks, 0);
        assert!(!crate::swap::setup_patrol_if_ready(&sh, tab, &request, true, false, || panic!("cooldown must skip quiet checks"), || panic!("cooldown must not queue")));
        assert!(!crate::swap::setup_patrol_if_ready(&sh, tab, &request, true, true, || { quiet_checks += 1; false }, || { starts += 1; true }), "a working cell must not consume the request");
        assert_eq!(quiet_checks, 1);
        assert_eq!(starts, 0);
        assert!(crate::nf::read_to_string(swap_dir.join(".setup-back/t9")).unwrap().starts_with("pending\t"));
        assert!(crate::swap::setup_patrol_if_ready(&sh, tab, &request, true, true, || true, || {
            starts += 1;
            crate::swap::setup_back_started(&sh, tab, &request, crate::swap::SETUP_RETURN)
        }));
        assert_eq!(crate::swap::mark(&sh.tab_dir(tab)).unwrap().step, "back");
        assert_eq!(crate::swap::after(&sh, tab, crate::llm::Llm::Codex), Some("claude"));
        assert!(!crate::swap::setup_quiet_state(b"working", false, false, false, false, false));
        assert!(!crate::swap::setup_quiet_state(b"idle", false, false, false, true, false));
        assert!(!crate::swap::setup_quiet_state(b"idle", false, false, false, false, true));
        assert!(crate::swap::setup_quiet_state(b"idle", false, false, false, false, false));
        assert!(!crate::swap::setup_patrol_if_ready(&sh, tab, &request, true, true, || true, || panic!("completed request must not queue again")));
        assert_eq!(crate::nf::read_to_string(swap_dir.join(".setup-back/t9")).unwrap(), format!("done\t{}\n", request.token));
        assert_eq!(calls, 1, "the same setup handoff must not be queued twice");
        assert_eq!(starts, 1);
        let fail_dir = crate::os::mktemp_d("kit-stop-setup-return-fail").unwrap();
        let fail_sh = Sh::new(fail_dir.clone());
        let fail_tab = b"t9";
        crate::nf::create_dir_all(fail_sh.tab_dir(fail_tab)).unwrap();
        crate::nf::create_dir_all(fail_dir.join("ctx/gpt-swap")).unwrap();
        crate::nf::write(
            fail_dir.join("ctx/gpt-swap/t9"),
            format!("in\tclaude\tcodex\t01a00000-0000-7000-8000-000000000001\t{}\tab13\tsecurity\t{}\tGPT\n", fail_sh.now(), fail_dir.display()),
        ).unwrap();
        assert!(crate::swap::setup_return_request(&fail_sh, fail_tab).unwrap().is_some());
        assert!(crate::swap::setup_return_request(&fail_sh, fail_tab).unwrap().is_some());
        assert_eq!(crate::swap::mark(&fail_sh.tab_dir(fail_tab)).unwrap().step, "in");
        crate::nf::remove_dir_all(fail_dir).unwrap();
        crate::nf::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn small() {
        assert!(hook_active(b"{\"x\": 1,\n\"stop_hook_active\":   true}") && !hook_active(b"{\"stop_hook_active\": false}"));
        assert_eq!(transcript(b"{\"transcript_path\" : \"/a/b.jsonl\"}"), Some(b"/a/b.jsonl".to_vec()));
        assert_eq!(transcript(b"{\"transcript_path\": \"\"}"), None);
        assert!(split_made("[#split #3] 開工：卡。分工：做後端（dev62）".as_bytes()) && !split_made("[#split #3] 開工：卡。請回".as_bytes()));
        assert!(!split_made("[# #3] 開工：x。分工：".as_bytes()));
        let ids = vec![b"q1".to_vec(), b"q2".to_vec(), b"q10".to_vec()];
        assert_eq!(said_kind("做完了。\n還在等你：\n1. q1\n2. q2".as_bytes(), &ids), Some(true));
        assert_eq!(said_kind("還差一步：q1".as_bytes(), &ids), Some(true));
        assert_eq!(said_kind("版本 q10x、xq1 都測過了。".as_bytes(), &ids), None);
        assert_eq!(said_kind("要你決定要不要上線 A 版".as_bytes(), &ids), Some(false));
        // (#377 action 26: two that were blocked though nothing was asked of him now)
        assert_eq!(said_kind("清單只能用審過的安裝腳本改，並由你按指紋同意。\n這件不用你處理。".as_bytes(), &ids), None);
        assert_eq!(said_kind("root 要不要開第二格，主管定為排在最後，到時把利弊寫給你決定。".as_bytes(), &ids), None);
        assert_eq!(said_kind("做完了，沒有要你做的事，也不需要你按什麼。".as_bytes(), &ids), None);
        // (#839: keep-going's last line, both ways)
        assert_eq!(said_kind("做完了。\n\n沒有在等你，在等 CI 跑完。".as_bytes(), &ids), None);
        assert_eq!(said_kind("在等 CI。沒在等你。".as_bytes(), &ids), None);
        assert_eq!(said_kind("在等你：新版要不要上線，在「找我的」那題按。".as_bytes(), &ids), Some(false));
        // (#839 action 37: held in the night of 12/21 though the last line said it)
        for x in [
            "你按了 #8 的「通過」，這張卡收掉了。\n\n沒有在等你，在等別格。",
            "核准名單、要你簽章的題目都沒動。\n沒有在等你，在等審查。",
            "打開 #41、一路返回到等你，都正常。\n\n沒有在等你，在等 CI 跑完。",
            "改好了。\n沒有任何事要你做。我在等另一格截等你頁的真畫面。",
            "做完了。沒有在等你，接著等你下一個指示。",
        ] {
            assert_eq!(said_kind(x.as_bytes(), &ids), None, "{x}");
        }
        assert_eq!(said_kind("要結束這格，請你自己輸入。\n沒有在等你。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("沒有在等你做 A；B 好了，請你按通過。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("- **請你按一下**。\n沒有在等你。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("另外在等你：直接說「可以」我才能核。\n沒有在等你，在等審查。".as_bytes(), &ids), Some(false));
        // (#492 12/25: of the 200 held with that last line)
        for x in [
            "審過後，我會掛一題請你按指紋。\n\n沒有在等你，在等審查。",
            "- **下一步**：換好後走一遍，再附圖請你驗收。\n沒有在等你，在等 CI 跑完。",
            "它的原話已經記在卡上，不用再請你簽一次。\n沒有在等你。",
            "這是技術審查，不用你決定。\n沒有在等你。",
            "沒人接時，畫面會請你再說一次。\n沒有在等你，在等審查。",
            "沒有在等你，在等 CI 跑完；三個地方都拖過後，我再請你按一次。",
        ] {
            assert_eq!(said_kind(x.as_bytes(), &ids), None, "{x}");
        }
        for x in ["B 好了，麻煩請你按通過。\n沒有在等你。", "（1）請你按通過。\n沒有在等你。", "A 要你按通過。\n裝 B 不用你動手。"] {
            assert_eq!(said_kind(x.as_bytes(), &ids), Some(false), "{x}");
        }
        // (#693: 12/27, held with that last line; the first three are teachers')
        for x in [
            "已回第 231 題：這句有兩個動作，請你圈出句中時間做的動作。\n沒有在等你按任何題。",
            "今天先不開新書，因為已經有 5 本在等你處理。\n沒有在等你。",
            "已回：請你先算左邊，再比右邊。\n沒有在等你。",
            "沒有新的事要你做，備課照舊。",
        ] {
            assert_eq!(said_kind(x.as_bytes(), &ids), None, "{x}");
        }
        for x in [
            "目前還在等你：說可以。\n沒有在等你做別的。",
            "請你打開那頁看一次。\n沒有在等你。",
            "有一題在等你按指紋。\n沒有在等你做別的。",
            "有一題在等你，按指紋就好。\n沒有在等你做別的。",
            "兩件事在等你按，在「等你」那頁。\n其他沒有在等你。",
            "請你選 A 或 B。\n沒有在等你。",
        ] {
            assert_eq!(said_kind(x.as_bytes(), &ids), Some(false), "{x}");
        }
        // (not without it: he is asked, now or not said when)
        assert_eq!(said_kind("審過後，我會掛一題請你按指紋。\n在等審查。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("A 版要不要上線由你決定。\n沒有在等你。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("新版要你按通過才上線。\n沒有在等你做 A，B 要你按。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("你按了「通過」就上線。\n在等 CI。".as_bytes(), &ids), Some(false));
        // told of, not said
        assert_eq!(said_kind("標題列直接寫「等你：…」「等 CI 跑完：…」，說「在等你」卻沒掛題會被擋。".as_bytes(), &ids), None);
        assert_eq!(said_kind("他寫「以後有「在等你」。我怎麼知道」，改好了。".as_bytes(), &ids), None);
        assert_eq!(said_kind("請你按「通過」。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("「A 版」要你決定要不要上線。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("他說「先等等，要你決定".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("沒有在等你做 A，B 在等你按。".as_bytes(), &ids), Some(false));
        // (#492 12/31: a question hung or to be hung, told of; and the same with one that does wait)
        for x in [
            "正在等 t9 審；審過後我會掛一題，請你按一次指紋。\n\n沒有在等你，在等 t9 審完。",
            "- t10 掛了一題要你簽，簽了就能停掉卡住的測試\n我這邊沒有在等你，在等 18:45。",
            "接下來由 root/t13 掛題，請你按指紋。\n沒有在等你，手上沒有待審的；指紋那一題掛出來後才輪到你按。",
            "- 這支動金鑰，要你本人用指紋簽\n沒有在等你，手上沒有待審的。指紋題由 t12 掛出來後才需要你按。",
            "資安先看要不要補，真的需要你決定時會另外掛題。\n沒有在等你，在等補跑結束。",
            "沒有在等你，在等你這台的 App 自己換成新版。",
            "還有另一條路：在等你的題目可以附一段檢查指令。\n沒有在等你，在等新版。",
            "這件沒有在等你。其他要你做的都在「找我的」那頁，目前都不急。",
            "沒有在等你，在等別的角色核稿；`role-core-table` 那題還掛著等你回答。",
            "另外，#829 卡上有一題要你決定「缺頁先補哪一批」，是之前就掛著的，不急。\n沒有在等你，在等審查。",
            "我手上的事沒有在等你，在等第一次自動換。主機更新 1102 要你按指紋才會裝，t12 已經掛在「找我的」那頁。",
        ] {
            assert_eq!(said_kind(x.as_bytes(), &ids), None, "{x}");
        }
        for x in ["掛了一題，在等你按指紋。\n沒有在等你做 A。", "掛了一題，請你按指紋。\n在等 CI。", "掛題的事好了。請你按通過。\n沒有在等你。", "沒有在等你做 A。掛題好了；B 要你按。", "那題還掛著，在等你按指紋。\n沒有在等你做 A。", "那題還掛著，請你按通過。\n在等 CI。"] {
            assert_eq!(said_kind(x.as_bytes(), &ids), Some(false), "{x}");
        }
        assert_eq!(said_kind("A 不用你處理。\nB 要你決定。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("請你按通過，按了之後會上線。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("有一個副作用你要知道：分類 #644 做完才恢復。".as_bytes(), &ids), None);
        // (#693) telling him the card is his asks nothing; asking next to it still does
        assert_eq!(said_kind("這張卡是你要的，已經做完。".as_bytes(), &ids), None);
        assert_eq!(said_kind("老師邊講邊寫，最接近你要的。".as_bytes(), &ids), None);
        assert_eq!(said_kind("這張卡是你要的，要你按通過。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("它在等你登入，那題已經在「在找我的」裡。".as_bytes(), &ids), None);
    assert_eq!(said_kind("它在等你登入，那題已經在「在找我的」裡。另外請你按通過。".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("之後會再修。你按一下通過。".as_bytes(), &ids), Some(false));
        // (#839)
        assert_eq!(said_kind("原因找到了。\n\n我先改 nvim-jay，再請 Windows 那格試，可以嗎？".as_bytes(), &ids), Some(false));
        assert_eq!(said_kind("這個字是什麼意思？".as_bytes(), &ids), None);
        assert_eq!(said_kind("我先改 A，可以嗎？\n\n後來查到不用改，已經好了。".as_bytes(), &ids), None);
    }
    #[test]
    fn the_page_by_either_name() {
        let kind = |x: &str| said_kind(&page_name(x.as_bytes()), &[]);
        for (new, old, want) in [
            ("要你決定要不要上線 B 版，在等你那頁。", "要你決定要不要上線 B 版，在找我的。", None),
            ("新版要不要上線，在等你頁，可以嗎？", "新版要不要上線，在找我的，可以嗎？", None),
            ("A 版的題在「等你」那頁最上面。", "A 版的題在「找我的」最上面。", None),
            ("在等你：新版要不要上線，在「等你」那頁按。", "在等你：新版要不要上線，在「找我的」那題按。", Some(false)),
            ("在等你：新版要不要上線，在『等你』那題按。", "在等你：新版要不要上線，在「找我的」那題按。", Some(false)),
        ] {
            assert_eq!(kind(new), want, "{new}");
            assert_eq!(kind(old), want, "{old}");
        }
        assert_eq!(kind("我在等你那頁設計稿的回覆。"), Some(false));
        // (the page named: another tab's question there will do)
        assert!(s(&page_name("在等你：B 版，在「等你」那頁按。".as_bytes())).contains("找我的"));
        assert!(!s(&page_name("在等你：B 版要不要上線。".as_bytes())).contains("找我的"));
    }
    #[test]
    fn what_was_asked_and_answered() {
        assert_eq!(asks_in("改好了。\n新版要你按通過才上線。其他沒事。".as_bytes()).as_deref(), Some("新版要你按通過才上線"));
        assert_eq!(asks_in("改好了。沒有在等你，在等 CI。".as_bytes()), None);
        let d = "1000\tq0\t要你同意：改 nvim-jay，支援新的 nvim\t不要\tm\tm/t3\tdev\t1\n5000\tq1\t要你同意：改 nvim-jay，支援新的 nvim\t可以\tm\tm/t3\tdev\t1\n5001\tq2\t要你同意：改 nvim-jay，支援新的 nvim\t先不要\tm\tm/t4\tdev\t1\n".as_bytes();
        let x = said_about("我先改 nvim-jay 支援 nvim 0.13，可以嗎？".as_bytes());
        assert_eq!(just_answered(d, 5100.0, b"m/t3", &x), Some(("要你同意：改 nvim-jay，支援新的 nvim".as_bytes().to_vec(), "可以".as_bytes().to_vec())));
        assert_eq!(just_answered(d, 9000.0, b"m/t3", &x), None);
        assert_eq!(just_answered(d, 5100.0, b"m/t3", &said_about("要你按指紋裝 root 服務。".as_bytes())), None);
    }
    #[test]
    fn asked_by_each_question() {
        let j = "{\"pending\": [{\"id\": \"a\", \"what\": \"要你選：卡片排法\", \"tab\": \"mac/t1\", \"agent\": \"ops\"}, {\"id\": \"b\", \"what\": \"要你同意：把 \\\"舊\\\" 檔搬走\", \"tab\": \"mac/t3\", \"agent\": null}], \"answered\": [{\"id\": \"c\", \"what\": \"z\", \"tab\": \"mac/t3\"}]}\n".as_bytes();
        assert_eq!(asked_by(j, b"what", Some((b"mac/t3", b""))), Some(vec!["要你同意：把 \"舊\" 檔搬走".as_bytes().to_vec()]));
        assert_eq!(asked_by(j, b"what", Some((b"mac/t9", b"ops"))), Some(vec!["要你選：卡片排法".as_bytes().to_vec()]));
        assert_eq!(asked_by(j, b"what", Some((b"mac/t9", b""))), Some(vec![]));
        assert_eq!(asked_by(j, b"what", None), Some(vec!["要你選：卡片排法".as_bytes().to_vec(), "要你同意：把 \"舊\" 檔搬走".as_bytes().to_vec()]));
        assert_eq!(asked_by(b"", b"what", Some((b"mac/t3", b"ops"))), None);
    }
    #[test]
    fn same_matter_not_any_question() {
        let x = said_about("CI 綠了，換版也好了。\n\n我先改 nvim-jay 支援 nvim 0.13，可以嗎？".as_bytes());
        assert!(same_matter(&x, "要你同意：改 nvim-jay，支援新的 nvim".as_bytes()) && !same_matter(&x, "要你按指紋：裝 root 服務".as_bytes()));
        assert!(!same_matter(&x, "驗收：CI 綠了就換版，可以嗎".as_bytes()));
        // (#693: the words of 12/26 and 12/27)
        let q = "規則裡像「站長某天要求的」這類註記要拿掉嗎（我今天寫的四處）".as_bytes();
        assert!(!same_matter("規則註記要不要拿掉", q) && near_matter("規則註記要不要拿掉", q));
        for (x, q) in [("鍵盤換成哪一種", "要你決定：備份檔案放哪一台"), ("同意讓審過的推送少被自動檢查擋下", "要你同意：把一個念稿修正放進共用的程式庫主線"), ("備份", "要你決定：備份檔案放哪一台")] {
            assert!(!near_matter(x, q.as_bytes()), "{x}");
        }
        assert_eq!(ifs_read(b"1\t/r\t\tw\tt3", 5), vec![b"1".to_vec(), b"/r".to_vec(), b"w".to_vec(), b"t3".to_vec(), B::new()]);
        assert_eq!(ifs_read(b"1\t/r\tl\tw\tt3\tx", 5)[4], b"t3\tx".to_vec());
    }
}
