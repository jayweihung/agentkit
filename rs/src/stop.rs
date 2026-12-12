//! kit task stopcheck in Rust (#291 step 4): what is left for this tab, the same bytes as unix/kit's; --hook (Claude's Stop
//! hook): the same tab.tsv (stopat, stopcheck) and the same block.
//! unix/kit runs it after its own side actions (pend_expire, pend_autocheck, push_auto_bg, herdr_state idle, herdr_said) and
//! does what comes after: kit_behind (the text list), herdr_state working (a block). Exit 4 (--hook, a transcript to read):
//! said_nudge and the rest are bash's, stdout "K LF the block line" (K: what is left, tab.tsv's stopcheck). Exit 3 (nothing
//! written): a tab only a parent process knows. The cards on another machine: its stopcheck there (task_far). A split meeting due on a card this tab took is opened first, one no one answered in
//! ten minutes closed (task_w::meet).

use crate::card::{Card, Here, B};
use crate::sh::*;
use crate::task_w::fallback;
use crate::Kit;
use std::io::Read;

const US: u8 = 0x1f;

/// kit task stopcheck [--hook] [--json] (ARGS: the words after stopcheck): its exit code; 3: not done here, 4: said_nudge is bash's.
pub fn main(args: &[B]) -> i32 {
    let (mut hook, mut json) = (false, false);
    for a in args {
        match a.as_slice() {
            b"--hook" => hook = true,
            b"--json" => {
                json = true;
                crate::sh::json_out(true);
            }
            _ => {
                // a word stopcheck does not take: kit task's usage (--json: on stdout too)
                let m = include_str!("task_use.txt").as_bytes();
                put(true, &cat(&[b"kit: ", m, b"\n"]));
                if args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json") {
                    crate::sh::json_out(true);
                    put(false, &cat(&[b"{\"error\": {\"code\": \"usage\", \"message\": ", &json_s(m), b"}}\n"]));
                }
                return 1;
            }
        }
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
        let _ = std::io::stdin().read_to_end(&mut hin);
    }
    if win {
        // (kit.ps1's Pend-Expire, Pend-AutoCheck, quiet: a --default whose time came, a --check that passes: answered; the
        // patrol's parts, as unix/kit's office patrol has them)
        if pend_due(&kit, &sh) {
            let q = std::env::var_os("QUIET");
            std::env::set_var("QUIET", "1");
            for part in [&b"pend-expire"[..], b"pend-autocheck"] {
                let _ = crate::task_w::patrol::part_main(&[part.to_vec()]);
            }
            match q {
                Some(v) => std::env::set_var("QUIET", v),
                None => std::env::remove_var("QUIET"),
            }
        }
        push_auto_bg(&kit); // (what agents left in the sources: sent in the background, #252)
        crate::hooks::herdr_state_win("idle"); // (blocked below: working again)
        herdr_said(&sh, &hin); // (its last words on its terminal: the office's tab page, #171)
    }
    let Some((htab, hagent)) = sh.here_tab() else { return fallback("no-tab") };
    let hhave = if far_tab(&htab) { env("KIT_TAB_TASK") } else { sh.tab_get(&htab, b"task") };
    let mut h = Here { htab, hagent, hhave, agents: B::new(), mach: sh.office_get("machine") };
    let mut out: Vec<B> = Vec::new();
    // (#341, --json, not KIT_RS_AS_BASH) asked: the actions on cards that wait --wait ask:<this tab>, not answered yet; not left
    // (the Stop hook does not block on them), for a program that wakes this tab (setup 538); none: no "asked" at all
    let ask = json && !hook && std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty());
    let mut asked = B::new();
    let mut rank: Vec<(B, usize)> = Vec::new(); // each card's level (#300, #355): what is left, 緊急 first
    if far {
        // the cards on another machine: its stopcheck lines for this tab, read back (task_far)
        match crate::task_w::far::far_stopcheck(&sh, json) {
            Ok(o) => out = o,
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
        for (n, d) in kit.task_files() {
            let cd = Card::from_bytes(&n, &d);
            rank.push((n.clone(), crate::card::level_rank(cd.level())));
            out.extend(cd.left(&c, &h, false));
            for l in if ask { cd.asked(&h, &m) } else { Vec::new() } {
                let f: Vec<&[u8]> = l.splitn(4, |&c| c == US).collect();
                let g = |i: usize| f.get(i).copied().unwrap_or(b"");
                if !asked.is_empty() {
                    asked.extend_from_slice(b", ");
                }
                asked.extend_from_slice(&cat(&[b"{\"id\": ", g(0), b", \"k\": ", g(1), b", \"agent\": ", &json_s(g(2)), b", \"text\": ", &json_s(g(3)), b"}"]));
            }
        }
        out.extend(chan_left(&kit, &h));
        crate::task_w::meet::split_close(&sh, &out); // (split work no one answered in ten minutes: closed, not left)
    }
    // what is left, for people (x: the ones whose wait came first) and as JSON (a); k: tab.tsv's stopcheck
    let (mut a, mut k, mut xm) = (B::new(), B::new(), Vec::<(usize, u8, B)>::new());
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
        if came {
            xm.push((r, 0, cat(&["先做（等的到了）：".as_bytes(), &w2])));
        } else {
            xm.push((r, 1, w2));
        }
    }
    xm.sort_by_key(|e| (e.0, e.1)); // (緊急 → 優先 → 一般 → 不急; in each, what came first; then as the cards are)
    let x: Vec<B> = xm.into_iter().map(|e| e.2).collect();
    if !hook {
        if json {
            let ak = if asked.is_empty() { B::new() } else { cat(&[b", \"asked\": [", &asked, b"]"]) };
            put(false, &cat(&[b"{\"left\": [", &a, b"]", &ak, b"}\n"]));
        } else if !x.is_empty() {
            put(false, &cat(&[&x.join(&b'\n'), b"\n"]));
        }
        return 0;
    }
    // --hook: block once for each set of what is left (tab.tsv's stopcheck)
    if h.htab.is_empty() {
        return 0;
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
                if win {
                    crate::hooks::herdr_state_win("working");
                }
                put(false, &block(format!("這一輪 commit 了 {n} 個，可是這格沒有接著還沒做完的任務卡：先 kit task new \"…\" --channel <頻道> 或 kit task take N，讓做的事對到卡（commit 訊息最後加 Task: N）").as_bytes()));
                return 0;
            }
        }
    }
    let bl = if k.is_empty() { B::new() } else { left_block(&x, &k) };
    if win {
        // (Windows: kit.ps1's Said-Nudge here, said_nudge's #256)
        if let Some(sn) = said_nudge(&sh, &kit, &hin, &h) {
            crate::hooks::herdr_state_win("working");
            put(false, &sn);
            return 0;
        }
    } else if !active && tsv.is_file() && transcript(&hin).is_some_and(|t| p(&t).is_file()) {
        put(false, &cat(&[&k, b"\n", &bl]));
        return 4;
    }
    if sh.tab_get(&h.htab, b"stopcheck") == k || !(tsv.is_file() && sh.tab_set(&h.htab, b"stopcheck", &k) && sh.tab_get(&h.htab, b"stopcheck") == k) || k.is_empty() {
        return 0;
    }
    if win {
        crate::hooks::herdr_state_win("working");
    }
    put(false, &bl);
    0
}

/// (Windows) kit.ps1's Pend-Expire and Pend-AutoCheck have one to look at: a --default whose time came, a --check (not --sign)
/// last checked KIT_PEND_CHECK_SEC (300) ago or more (none: the patrol's parts not started)
fn pend_due(kit: &Kit, sh: &Sh) -> bool {
    let now = sh.now();
    let sec = std::env::var("KIT_PEND_CHECK_SEC").ok().filter(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit())).and_then(|v| v.parse::<i64>().ok()).unwrap_or(300);
    crate::pending::read_all(&kit.pend_dir()).iter().any(|p| {
        let n = |x: &[u8]| s(x).parse::<i64>().ok();
        let exp = !p.def.is_empty() && digits(&p.auto) && n(&p.auto).is_some_and(|a| a <= now);
        let l = p.chkres.split(|&c| c == b'\t').nth(1).unwrap_or(b"");
        let la = l.strip_suffix(b"000").filter(|x| digits(x)).and_then(n).unwrap_or(0);
        exp || (!p.check.is_empty() && !p.sign && now - la >= sec)
    })
}

/// (Windows) kit.ps1's Push-AutoBg: kit push --auto --bg started in the background (no window, not waited for), at most every
/// 10 minutes (push/auto.stamp); KIT_PUSH_AUTO=0 or no machine.yaml: not
fn push_auto_bg(kit: &Kit) {
    if std::env::var_os("KIT_PUSH_AUTO").is_some_and(|v| v == "0") || !kit.conf.join("machine.yaml").exists() {
        return;
    }
    let d = kit.conf.join("push");
    let fresh = std::fs::metadata(d.join("auto.stamp")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() < 600);
    if fresh || std::fs::create_dir_all(&d).is_err() {
        return;
    }
    let Ok(me) = std::env::current_exe() else { return };
    #[cfg(windows)]
    crate::os::spawn_detached(&me, "push --auto --bg");
    #[cfg(unix)]
    let _ = std::process::Command::new(me).args(["push", "--auto", "--bg"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

/// the hook's transcript_path as kit.ps1's ConvertFrom-Json has it (its JSON escapes undone), the file there
fn transcript_file(hin: &[u8]) -> Option<B> {
    transcript(hin).map(|t| crate::hooks::ctx_unjs(&t)).filter(|t| p(t).is_file())
}

/// (Windows) kit.ps1's Herdr-Said: what Claude said last (Open-Said) kept on its terminal: hc report idle --said
fn herdr_said(sh: &Sh, hin: &[u8]) {
    let env = |k: &str| std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default();
    if env("HC_TERMINAL_ID").is_empty() || env("CLAUDECODE") != b"1" || in_path("hc").is_none() {
        return;
    }
    let Some(tp) = transcript_file(hin) else { return };
    let said = crate::open::said(&[tp], false);
    if !said.is_empty() {
        let _ = sh.hc(&[b"report", b"idle", b"--app", b"claude-code", b"--said", &said]);
    }
}

/// (Windows) kit.ps1's Said-Nudge (#256): the block when its last words name question ids, or ask jay with no question of
/// its own open; once a message (tab.tsv's saidnudge: SHA-1's first 16), not after a block (stop_hook_active)
fn said_nudge(sh: &Sh, kit: &Kit, hin: &[u8], h: &Here) -> Option<B> {
    let t = sh.tab_dir(&h.htab);
    if hook_active(hin) || !t.join("tab.tsv").is_file() {
        return None;
    }
    let tp = transcript_file(hin)?;
    let m = crate::open::said(&[tp], true);
    if m.is_empty() {
        return None;
    }
    let pd = kit.pend_dir();
    let ids = crate::pending::ids(&pd);
    let (mut seen, mut short, mut ask): (Vec<&B>, bool, bool) = (Vec::new(), false, false);
    let w = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    for l in m.split(|&c| c == b'\n') {
        if ["等你", "要你", "請你", "你要", "你按", "你決定", "你簽"].iter().any(|x| index_of(l, x.as_bytes()).is_some()) {
            ask = true;
        }
        for id in &ids {
            let mut i = 0;
            while let Some(j) = index_of(&l[i..], id).filter(|_| !id.is_empty()) {
                let a = i + j;
                if !w(a.checked_sub(1).map(|k| &l[k])) && !w(l.get(a + id.len())) {
                    if !seen.contains(&id) {
                        seen.push(id);
                    }
                    // ([\u4000-\u9fff] in it: their UTF-8 lead bytes E4..E9)
                    if String::from_utf8_lossy(l).chars().filter(|c| ('\u{4000}'..='\u{9fff}').contains(c)).count() < 15 {
                        short = true;
                    }
                    break;
                }
                i = a + 1;
            }
        }
    }
    let r = if seen.len() >= 2 || (seen.len() == 1 && short) {
        "站長看不懂只列題名：一次帶他做一件——這是什麼（白話）、在哪裡按什麼、按了之後會怎樣；其他的在『找我的』排好就好。"
    } else if ask {
        for id in &ids {
            let Ok(q) = std::fs::read(pd.join(s(id))) else { continue };
            let q: Vec<&[u8]> = q.split(|&c| c == b'\n').collect();
            if (!h.htab.is_empty() && q.len() > 6 && q[6] == h.htab.as_slice()) || (!h.hagent.is_empty() && q.len() > 7 && q[7] == h.hagent.as_slice()) {
                return None;
            }
        }
        if !sh.office_get("tasks").is_empty() && std::env::var_os("KIT_TASKS_HERE").is_none_or(|v| v.is_empty()) {
            let x = crate::task_w::far::far_pending(sh, true).ok().filter(|x| !x.is_empty())?;
            let tab = json_s(&cat(&[&sh.office_get("machine"), b"/", &h.htab]));
            if index_of(&x, &cat(&[b"\"tab\": ", &tab])).is_some() || (!h.hagent.is_empty() && index_of(&x, &cat(&[b"\"agent\": ", &json_s(&h.hagent)])).is_some()) {
                return None;
            }
        }
        "要站長做的事掛成題目，App 才能帶他一題一題做：kit pending add \"<白話一句是什麼>\" --task <卡號> --then \"<按了之後會怎樣>\" --choice …（只能他手做的加 --by-hand）；回覆裡不要列題名，說『在找我的』就好。"
    } else {
        return None;
    };
    let hh = crate::sha::dashed(&crate::sha::sha1(&m)).replace('-', "")[..16].to_string().into_bytes();
    if sh.tab_get(&h.htab, b"saidnudge") == hh || !sh.tab_set(&h.htab, b"saidnudge", &hh) || sh.tab_get(&h.htab, b"saidnudge") != hh {
        return None;
    }
    Some(block(r.as_bytes()))
}

/// {"decision": "block", "reason": TEXT} and a new line
fn block(r: &[u8]) -> B {
    cat(&[b"{\"decision\": \"block\", \"reason\": ", &json_s(r), b"}\n"])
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
    let mut names: Vec<B> = std::fs::read_dir(&d)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter_map(|n| n.strip_suffix(b".tsv").map(|x| x.to_vec())).collect())
        .unwrap_or_default();
    names.sort_by(|a, b| cat(&[a, b".tsv"]).cmp(&cat(&[b, b".tsv"])));
    let mut o = Vec::new();
    for ch in names {
        let f = d.join(p(&cat(&[&ch, b".tsv"])));
        if !valid_name(&ch) || !f.is_file() {
            continue;
        }
        let data = std::fs::read(&f).unwrap_or_default();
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
    fn small() {
        assert!(hook_active(b"{\"x\": 1,\n\"stop_hook_active\":   true}") && !hook_active(b"{\"stop_hook_active\": false}"));
        assert_eq!(transcript(b"{\"transcript_path\" : \"/a/b.jsonl\"}"), Some(b"/a/b.jsonl".to_vec()));
        assert_eq!(transcript(b"{\"transcript_path\": \"\"}"), None);
        assert!(split_made("[#split #3] 開工：卡。分工：做後端（dev62）".as_bytes()) && !split_made("[#split #3] 開工：卡。請回".as_bytes()));
        assert!(!split_made("[# #3] 開工：x。分工：".as_bytes()));
    }
}
