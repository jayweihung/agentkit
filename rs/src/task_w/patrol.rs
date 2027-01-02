//! kit office patrol (#291), all of it (patrol_main; unix/kit hands it over at its top, its bash went): the same lines, files,
//! hc messages and words as its bash had: the times waited for (timeup), split_close, split_due late, the repeats, rca_check, boss_take, held_nudge, the
//! channel questions no one answered (chan_cards patrol) and the nudges. (Windows: kit.ps1 does its own patrol, none of it used)
#![cfg_attr(windows, allow(dead_code))]

use super::*;
use crate::awk;
use crate::llm::{app_does, Llm};

#[cfg(unix)]
mod pacct;

const US: u8 = 0x1f;

/// bash's IFS=$US read -r of N names: the first N-1 fields, the rest in the last (one delimiter at its end dropped when it is
/// the only one left)
fn rd(l: &[u8], nv: usize) -> Vec<B> {
    let mut v = Vec::new();
    let mut r = l;
    while v.len() + 1 < nv {
        match r.iter().position(|&c| c == US) {
            Some(i) => {
                v.push(r[..i].to_vec());
                r = &r[i + 1..];
            }
            None => {
                v.push(r.to_vec());
                r = &r[r.len()..];
            }
        }
    }
    let mut last = r.to_vec();
    if last.last() == Some(&US) && !last[..last.len() - 1].contains(&US) {
        last.pop();
    }
    v.push(last);
    v
}
fn stdin_all() -> B {
    use std::io::Read;
    let mut b = B::new();
    let _ = std::io::stdin().read_to_end(&mut b);
    b
}
/// note_ago EPOCH (bash's integer arithmetic)
pub(crate) fn note_ago(now: i64, t: &[u8]) -> B {
    let d = now - n10(t);
    if d < 60 {
        "剛剛".as_bytes().to_vec()
    } else if d < 3600 {
        bb!(n(d / 60), " 分鐘前")
    } else if d < 86400 {
        bb!(n(d / 3600), " 小時前")
    } else {
        bb!(n(d / 86400), " 天前")
    }
}
fn num_env(k: &str, d: i64) -> i64 {
    let v = env(k);
    if v.is_empty() {
        d
    } else {
        n10(&v)
    }
}

/// pend_expire >/dev/null 2>&1 (kit office mine's): the questions with a --default whose time came answered with it, nothing
/// said; kit-rs pending answer itself (direct: no unix/kit asked, rs_try gives none)
pub fn pend_expire_quiet(sh: &Sh) {
    pend_expire(sh, &Run::new(sh, true, false), true);
}
/// pend_expire : the questions with a --default whose time came: answered with it, from auto
fn pend_expire(sh: &Sh, r: &Run, direct: bool) -> i32 {
    let pd = r.pd.clone();
    let now = sh.now();
    for id in put_back(&pd) {
        r.say(bb!(id, " 上次答到一半就停了：題目放回去"));
    }
    crate::pend_ans::tell_left(r);
    for p in crate::pending::read_all(&pd) {
        let raw = crate::nf::read(pd.join(s(&p.id))).unwrap_or_default();
        if !lines(&raw).any(|l| l.starts_with(b"\tauto\t")) || p.def.is_empty() {
            continue;
        }
        let at = if p.auto.is_empty() { Some(0) } else { std::str::from_utf8(&p.auto).ok().and_then(|x| x.trim().parse::<i64>().ok()) };
        if !at.is_some_and(|a| a <= now) {
            continue;
        }
        // (#1012) --from too: read from another machine (HC_PEER, kit office mine there), peer.rs drops KIT_ANSWER_FROM and it was
        // kept as jay's in the terminal (the env: what kit pending done says of the card's other questions, gone with it)
        if r.kit_sub(&[b"pending", b"answer", &p.id, b"--from", b"auto", b"--", &p.def], &[("KIT_ANSWER_FROM", b"auto"), ("-KIT_TASKS_HERE", b"")], false, direct) == 0 {
            r.say(bb!(p.id, " 沒人按，時間到照預設答「", p.def, "」"));
        }
    }
    0
}

/// (t1h on d37e76c3) questions taken to answer (.taking-ID) by a kit that died half way: back after 10 minutes (from
/// when [crate::pend_ans::take] took it), unless the question is there again already
fn put_back(pd: &std::path::Path) -> Vec<B> {
    let mut o = Vec::new();
    for e in crate::nf::read_dir(pd).into_iter().flatten().flatten() {
        let n = e.file_name().into_encoded_bytes();
        let Some(id) = n.strip_prefix(b".taking-".as_slice()) else { continue };
        let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600);
        if old && !id.is_empty() && !pd.join(s(id)).exists() && crate::nf::rename(e.path(), pd.join(s(id))).is_ok() {
            o.push(id.to_vec());
        }
    }
    o
}

/// a part of kit office patrol (bash's rs_did NAME, when it had its patrol): what it works on is INP (none: read stdin)
fn part<'a>(sh: &'a Sh, r: &mut Run<'a>, name: &[u8], a1: &[u8], inp: Option<&[u8]>) -> i32 {
    let stdin_all = || inp.map(|x| x.to_vec()).unwrap_or_else(stdin_all);
    match Some(name) {
        Some(b"timeup") => timeup(r, &stdin_all()),
        Some(b"split-close") => {
            for l in lines(&stdin_all()) {
                let f = rd(l, 5);
                if f[1] != b"splitx" {
                    continue;
                }
                meet::split_close(sh, &[l.to_vec()]);
                r.say(bb!("任務 #", f[0], " 的分工會議十分鐘沒人回：照原計畫收了"));
            }
            0
        }
        Some(b"split-late") => {
            for l in lines(&crate::office::split_due_scan()) {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                if fd(&f, 0).is_empty() {
                    continue;
                }
                let mut q = Run::new(sh, true, false);
                q.tn = fd(&f, 0).to_vec();
                q.tf = q.td.join(format!("{}.tsv", s(fd(&f, 0))));
                q.hagent = fd(&f, 1).to_vec();
                q.htab = fd(&f, 2).to_vec();
                let _ = q.split_open();
            }
            0
        }
        Some(b"pr-checks") => pr_checks(r),
        Some(b"event-close") => {
            // an event card (not done) whose PR merged: closed first, not handed to the supervisor (#258)
            for id in lines(&crate::office::scan("event").unwrap_or_default()) {
                if !digits(id) {
                    continue;
                }
                r.on_card(id);
                if let Ok(Some(ecp)) = r.event_close() {
                    r.say(bb!("任務 #", r.tn, " 自動收了：", ecp));
                }
            }
            0
        }
        Some(b"autodone") => {
            // (#259) a card not for jay, every action done 2 hours, no 驗證: closed, jay not woken
            for l in lines(&crate::Kit::from_env().task_autodone()) {
                let f = rd(l, 2);
                if !digits(&f[0]) {
                    continue;
                }
                if r.kit_sub(&[b"task", b"done", &f[0], "內部卡做完自動收".as_bytes(), b"--proof", &f[1]], &[("QUIET", b"1"), ("KIT_AUTODONE", b"1")], false, false) == 0 {
                    r.say(bb!("任務 #", f[0], " 自動收了：", f[1]));
                }
            }
            // (#150 action 22) one autodone leaves (its 驗證, jay opened it): its taker told once to close it
            let (ob, bok) = r.sh.boss();
            for l in lines(&crate::Kit::from_env().task_closeup()) {
                let f = rd(l, 2);
                if !digits(&f[0]) {
                    continue;
                }
                let to = if !f[1].is_empty() { f[1].clone() } else if bok { ob.clone() } else { B::new() };
                let w = bb!(crate::card::CLOSEUP, "，卡還在做：做完了就收卡（kit task done ", f[0], " \"下次怎麼改\" --proof …），還差什麼就在卡上說（kit task say ", f[0], " …）");
                let mut a: Vec<&[u8]> = vec![&f[0][..], &w[..]];
                if !to.is_empty() {
                    a.splice(1..1, [&b"--to"[..], &to[..]]);
                }
                if r.say_sub(&bb!("task:", f[0], ":patrol"), &a, false) == 0 {
                    r.say(bb!("任務 #", f[0], " 行動都做完 2 小時：叫 ", if to.is_empty() { "接卡的".as_bytes() } else { &to }, " 收卡"));
                }
            }
            0
        }
        Some(b"pend-expire") => pend_expire(sh, r, false),
        Some(b"pend-howto") => pend_howto(r),
        Some(b"start-stuck") => start_stuck(r, &stdin_all()),
        Some(b"start-limit") => start_limit(r, &stdin_all()),
        Some(b"held-stuck") => held_stuck(r, &stdin_all()),
        Some(b"review-fallback") => review_fallback(r),
        Some(b"pend-autocheck") => {
            // the questions with a --check (not --sign) last checked PEND_CHECK_SEC ago: run; passed: answered 做好了 from check
            let sec = num_env("KIT_PEND_CHECK_SEC", 300);
            for p in crate::pending::read_all(&r.pd.clone()) {
                let raw = crate::nf::read(r.pd.join(s(&p.id))).unwrap_or_default();
                if !lines(&raw).any(|l| l.starts_with(b"\tcheck\t")) || p.sign || p.check.is_empty() {
                    continue;
                }
                let l = p.chkres.split(|&c| c == b'\t').nth(1).unwrap_or(b"");
                let l = l.strip_suffix(b"000").unwrap_or(l);
                let l = if digits(l) { n10(l) } else { 0 };
                if sh.now() - l < sec {
                    continue;
                }
                if let Ok(w) = check_answer(r, &p) {
                    r.say(bb!(p.id, " 檢查過了（", w, "）：當成你答「做好了」"));
                }
            }
            0
        }
        Some(b"assigned") => {
            put(false, &assigned(r, &stdin_all()));
            0
        }
        Some(b"repeat") => repeat(r, &stdin_all()),
        Some(b"rca") => rca(r, &stdin_all()),
        Some(b"boss-take") => boss_take(r),
        Some(b"held") => held(r, &stdin_all()),
        Some(b"chan-scan") => {
            put(false, &chan_scan(r, n10(a1)));
            0
        }
        Some(b"nudge") => nudge(r, n10(a1), &stdin_all()),
        _ => stop(false, "usage", &bb!("kit office patrol 沒有 ", name, " 這一步（kit 自己用的）")),
    }
}

/// (#274) what gh pr view --json headRefOid,statusCheckRollup (J) says to a ci:pr/ wait for SHA
#[derive(Debug, PartialEq)]
enum PrChecks {
    /// no checks yet, or some not done
    Wait,
    /// all of them SUCCESS, NEUTRAL or SKIPPED, on SHA
    Green,
    /// the red ones: "name（CONCLUSION）"、…
    Red(B),
    /// the PR's head is not SHA now: the new head
    Moved(B),
}
fn pr_state(j: &[u8], sha: &[u8]) -> Option<PrChecks> {
    let lv = crate::json::Doc::parse(j).ok()?.leaves();
    let uq = |v: &[u8]| -> B {
        let v = v.strip_prefix(b"\"").and_then(|v| v.strip_suffix(b"\"")).unwrap_or(v);
        if v == b"null" { B::new() } else { v.to_vec() }
    };
    let mut head = B::new();
    // each check: (name, status: a CheckRun's, conclusion or a StatusContext's state)
    let mut cs: std::collections::BTreeMap<i64, (B, B, B)> = Default::default();
    for l in lines(&lv) {
        match l.split(|&c| c == b'\t').collect::<Vec<_>>()[..] {
            [b"headRefOid", v] => head = uq(v).to_ascii_lowercase(),
            [b"statusCheckRollup", i, k, v] => {
                let e = cs.entry(n10(i)).or_default();
                match k {
                    b"name" | b"context" => e.0 = uq(v),
                    b"status" => e.1 = uq(v),
                    b"conclusion" | b"state" => e.2 = uq(v),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if head.len() < 7 {
        return None;
    }
    if !head.starts_with(&sha.to_ascii_lowercase()) {
        return Some(PrChecks::Moved(head));
    }
    let done = |c: &(B, B, B)| c.1.is_empty() || c.1 == b"COMPLETED";
    let green = |c: &(B, B, B)| matches!(c.2.as_slice(), b"SUCCESS" | b"NEUTRAL" | b"SKIPPED");
    let red: Vec<B> = cs.values().filter(|c| done(c) && !green(c) && !matches!(c.2.as_slice(), b"" | b"PENDING" | b"EXPECTED")).map(|c| bb!(c.0, "（", c.2, "）")).collect();
    Some(if !red.is_empty() {
        PrChecks::Red(red.join("、".as_bytes()))
    } else if cs.is_empty() || !cs.values().all(|c| done(c) && green(c)) {
        PrChecks::Wait
    } else {
        PrChecks::Green
    })
}
/// (#274) each ci:pr/<owner>/<repo>/<n>@<sha> wait on the cards: its PR's checks asked of gh (a PR once a round; no gh, it
/// failed or took 20 seconds: next round), then kit event ci KEY ok|fail as anyone sends it; the head moved: stale (who waits
/// woken, the wait kept), once a head
fn pr_checks(r: &Run) -> i32 {
    let ev = crate::nf::read(r.td.join("events.tsv")).unwrap_or_default();
    let mut got: std::collections::HashMap<B, Option<B>> = Default::default();
    for k in crate::Kit::from_env().open_waits(b"ci", b"pr/") {
        let Some((repo, pn, sha)) = pr_key(&k) else { continue };
        let j = got.entry(bb!(repo, "#", pn)).or_insert_with(|| gh_out(&["pr", "view", &s(pn), "--repo", &s(repo), "--json", "headRefOid,statusCheckRollup"]));
        let Some(st) = j.as_deref().and_then(|j| pr_state(j, sha)) else { continue };
        let (rs, note): (&[u8], B) = match st {
            PrChecks::Wait => continue,
            PrChecks::Green => (b"ok", "GitHub 上的 checks 全綠".into()),
            PrChecks::Red(x) => (b"fail", bb!("紅的 check：", x)),
            PrChecks::Moved(h) => {
                let h7 = &h[..7];
                if lines(&ev).any(|l| matches!(l.split(|&c| c == b'\t').collect::<Vec<_>>()[..], [_, b"ci", x, b"stale", nt, ..] if x == k.as_slice() && has(nt, h7))) {
                    continue; // (told of this head already)
                }
                (b"stale", bb!("PR 的 head 換成 ", h7, "，不是等的 ", &sha[..7], "：要等新的就改 --wait ci:", &k[..k.len() - sha.len()], h))
            }
        };
        let note = office_cut(&note, 280); // (kit event's --note: 300 bytes at most)
        if r.kit_sub(&[b"event", b"ci", &k, rs, b"--note", &note], &[], false, false) == 0 {
            r.say(bb!("ci:", super::ev::pr_short(&k), " ", event_word(rs), "：", note));
        }
    }
    0
}

/// (kit task stopcheck --hook, every machine with an agent) pend_expire, pend_autocheck >/dev/null 2>&1
pub(crate) fn pend_quiet(sh: &Sh) {
    for x in [&b"pend-expire"[..], b"pend-autocheck"] {
        let mut r = Run::new(sh, true, true);
        let _ = r.here_tab();
        part(sh, &mut r, x, b"", None);
    }
}

/// lines of OUT (fields US) whose second field is (or with NOT: is not) one of KINDS, as $(printf '%s\n' "$out" | awk ...)
/// #377 D: the cards that close only once jay answers (the patrol's jaywait lines "id US jaywait US question US since"), each
/// question with how long it has waited and when its default answers itself: (json, "#N 題名「…」（…）") per question
fn jay_close(k: &crate::Kit, jw: &[u8], now: f64) -> Vec<(B, B)> {
    let ps = crate::pending::read_all(&k.pend_dir());
    let mut o = Vec::new();
    for l in jw.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
        let f = rd(l, 4);
        let (id, q, since) = (&f[0], &f[2], awk::num(&f[3]));
        let p = ps.iter().find(|p| p.id == *q);
        let what: String = p.map(|p| String::from_utf8_lossy(&p.what).chars().take(30).collect()).unwrap_or_default();
        let au = p.filter(|p| !p.def.is_empty() && digits(&p.auto)).map(|p| awk::num(&p.auto));
        let dl = match au {
            Some(a) => format!("，{} 小時後自動照預設「{}」", ((a - now) / 3600.0).ceil().max(0.0), s(&p.unwrap().def)),
            None => "，沒有期限：要站長本人答".to_string(),
        };
        let js = bb!("{\"id\": ", id, ", \"question\": ", json_s(q), ", \"since\": ", awk::fmt(since), "000, \"auto_at\": ", au.map(|a| format!("{}000", awk::fmt(a))).unwrap_or("null".into()), "}");
        o.push((js, bb!("#", id, " ", q, "「", what, "」（", crate::card::ago(now - since), "起", dl, "）")));
    }
    o
}

/// (#365 action 4 ③) while a 緊急 card is being worked on (open, not itself quiet too long), the other cards that are only quiet
/// (idle) make way for it: not stuck, not nudged, no root-cause card. What to say, "": none. A 緊急 card itself quiet counts for
/// none, or a forgotten one would hide every other.
fn make_way(k: &crate::Kit, out: &mut B) -> B {
    let idle: Vec<B> = out.split(|&c| c == b'\n').map(|l| rd(l, 3)).filter(|f| f[1] == b"idle").map(|f| f[0].clone()).collect();
    if idle.is_empty() {
        return B::new();
    }
    let up: Vec<B> = k.task_files().iter().take_while(|(_, d)| crate::card::level_of(d) == 0).filter(|(n, d)| crate::card::Card::from_bytes(n, d).urgent()).map(|x| x.0.clone()).collect();
    let on: Vec<&B> = up.iter().filter(|n| !idle.contains(n)).collect();
    let way: Vec<&B> = idle.iter().filter(|n| !up.contains(n)).collect();
    if on.is_empty() || way.is_empty() {
        return B::new();
    }
    *out = out.split(|&c| c == b'\n').filter(|l| { let f = rd(l, 3); f[1] != b"idle" || up.contains(&f[0]) }).collect::<Vec<_>>().join(&b'\n');
    let ids = |v: &[&B]| v.iter().map(|x| bb!("#", x)).collect::<Vec<_>>().join(&b' ');
    bb!("讓路給緊急的 ", ids(&on), "：", ids(&way), "（很久沒有動靜，不算卡住、不催）")
}

fn pick(out: &[u8], kinds: &[&[u8]], not: bool) -> B {
    let mut o = B::new();
    for l in out.split(|&c| c == b'\n') {
        let k = l.split(|&c| c == US).nth(1).unwrap_or(b"");
        if kinds.contains(&k) != not {
            o.extend_from_slice(&bb!(l, "\n"));
        }
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    o
}
fn chomp(mut b: B) -> B {
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}

fn reminder_tab(sh: &Sh, (agent, tab): &(B, B)) -> B {
    if agent == b"server-root" {
        // An explicit management address wins even if the registry changed.
        return tab.clone();
    }
    sh.agent_tab(agent).unwrap_or_else(|| tab.clone())
}

/// (#365 action 4) an on:<name> waited for a day (KIT_ON_STALE) that no open action says it sends: the cell that waits is told,
/// once for each wait, all of its in one notice (it slept on for good: the patrol's list was read by nobody)
fn on_stale(r: &Run, w: Vec<crate::card::OnWait>) {
    if !r.hc_here() {
        return;
    }
    let f = r.td.join("on-stale.tsv");
    let old = crate::nf::read(&f).unwrap_or_default();
    let old: Vec<&[u8]> = lines(&old).collect();
    let (now, age) = (r.sh.now() as f64, num_env("KIT_ON_STALE", 86400) as f64);
    let id = |x: &crate::card::OnWait| bb!(x.id, ":", x.j.to_string(), ":", x.key);
    let mut keep: Vec<B> = w.iter().map(id).filter(|k| old.contains(&&k[..])).collect();
    let mut by: std::collections::BTreeMap<B, Vec<&crate::card::OnWait>> = Default::default();
    for x in w.iter().filter(|x| now - x.since >= age && !old.contains(&&id(x)[..])) {
        let t = reminder_tab(r.sh, &x.who);
        if !t.is_empty() {
            by.entry(t).or_default().push(x);
        }
    }
    for (t, v) in by {
        let l: Vec<B> = v.iter().take(8).map(|x| bb!("#", x.id, " 行動 ", x.j.to_string(), "（on:", x.key, "）")).collect();
        let more = if v.len() > 8 { bb!("…共 ", n(v.len()), " 項") } else { B::new() };
        let m = bb!("巡邏：這些行動等了一天以上，卡上沒有哪一項寫著會發那個事件，可能一直睡下去：", l.join("、".as_bytes()), more, "。事情已經好了就 kit event on <名字> done；別格要做的就派一項給它，寫「做完跑 kit event on <名字> done」；本來就要等很久的不用理，只提醒這一次");
        if r.sh.tell_tier("digest", &t, &m, Some(b"on-stale"), None) {
            keep.extend(v.into_iter().map(id));
        }
    }
    let o: B = keep.iter().flat_map(|k| bb!(k, "\n")).collect();
    if o.is_empty() {
        let _ = crate::nf::remove_file(&f); // (nothing told: no file left among the cards)
        return;
    }
    let _ = crate::nf::create_dir_all(&r.td);
    let _ = crate::nf::write(&f, o);
}

/// (#365 action 10) a done action whose question to jay is still on his list, no open action waiting for it: the cell told once
/// (all of its in one notice) to take it back if it is not needed (sec-root-gate-633v4, #297 action 181 stayed for days)
fn ask_left(r: &Run, v: Vec<(B, usize, B, (B, B))>) {
    let v = v.into_iter().filter(|x| x.2.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && r.pd.join(s(&x.2)).is_file());
    let v: Vec<(B, B, (B, B))> = v.map(|x| (bb!(x.0, ":", x.1.to_string(), ":", x.2), bb!("#", x.0, " 行動 ", x.1.to_string(), "（", x.2, "）"), x.3)).collect();
    tell_once(r, "ask-left", v, "巡邏：這些行動做完了，它們等的題還掛在站長的清單上，也沒有別的行動在等：", "。不用他答了就 kit pending done <題>；還要他答就留著，只提醒這一次");
}

/// (#365 action 6) an open action waiting for jay's yes with no question for it (on:jay-*, 「等站長」): he never sees it; the cell
/// told once to ask him (kit pending add … --task N) and wait for that (--wait ask:<題>)
fn jay_wait(r: &Run, v: Vec<(B, usize, f64, (B, B))>) {
    // half an hour first (KIT_JAY_WAIT, seconds): a cell often asks right after it writes the action
    let (now, age) = (r.sh.now() as f64, num_env("KIT_JAY_WAIT", 1800) as f64);
    let v: Vec<(B, B, (B, B))> = v.into_iter().filter(|x| now - x.2 >= age).map(|x| (bb!(x.0, ":", x.1.to_string()), bb!("#", x.0, " 行動 ", x.1.to_string()), x.3)).collect();
    tell_once(r, "jay-wait", v, "巡邏：這些行動在等站長，可是沒有掛題，他的清單上看不到：", "。要他答就 kit pending add \"要你同意：…\" --task <卡>，行動改 --wait ask:<題>；不用等他就改等別的，只提醒這一次");
}

/// (#492 action 17) an action waiting 6 hours (KIT_ASK_CELL, seconds) for a cell's answer (ask:<格>, not a question on jay's list):
/// that cell told once, with the line to type; a word without --answers does not meet the wait (9 stuck on 12/14 that way)
/// Still none 3 days on (KIT_ASK_LATE, seconds): whose action it is told once a week. (#1423) #684 waited ten days for t3d, which
/// had been opened again as t3v: that one was told once, the one waiting never
fn ask_cell(r: &Run, v: Vec<(B, usize, B, f64, (B, B))>) {
    let (now, age) = (r.sh.now() as f64, num_env("KIT_ASK_CELL", 21600) as f64);
    let (late, wk) = (num_env("KIT_ASK_LATE", 3 * 86400) as f64, n(r.sh.now() / (7 * 86400)));
    let l: Vec<(B, B, (B, B))> = v
        .iter()
        .filter(|x| now - x.3 >= late && !x.2.is_empty() && !r.pd.join(s(&x.2)).is_file())
        .map(|x| (bb!(x.0, ":", x.1.to_string(), ":", x.2, ":", wk), bb!("#", x.0, " 行動 ", x.1.to_string(), "（等 ", x.2, " ", n(((now - x.3) / 86400.0) as i64), " 天）"), x.4.clone()))
        .collect();
    tell_once(r, "ask-late", l, "巡邏：你這些行動在等別格回話，3 天以上沒回：", "。能自己做就做，不然改問開著的格、改等別的（kit task act N K --wait …），不做了就 drop；一週提醒一次");
    let v: Vec<(B, B, (B, B))> = v
        .into_iter()
        .filter(|x| now - x.3 >= age && !x.2.is_empty() && !r.pd.join(s(&x.2)).is_file())
        .map(|x| (bb!(x.0, ":", x.1.to_string(), ":", x.2), bb!("#", x.0, " 行動 ", x.1.to_string(), "（kit task say ", x.0, " --kind reply --answers ", x.1.to_string(), " \"…\"）"), (x.2.clone(), x.2)))
        .collect();
    tell_once(r, "ask-cell", v, "巡邏：這些行動在等你回，等了 6 小時以上：", "。照括號裡那行回才算回到（只回進度、沒加 --answers 的不算）；回不了就在卡上說為什麼，只提醒這一次");
}

/// (#492 action 55) a question on jay's list whose card is done waits for nothing now: taken off, its card told (12/15
/// kill-hc-orphan stayed on after its processes were gone, sec-800v3 after a newer one replaced it); one only a signature answers
/// stays (root takes those off), and one asked after its card was done or an open action on any card still waits for (ask:<it>)
fn ask_card_done(r: &Run, k: &crate::Kit) {
    let c = crate::pending::cards_index(&k.task_files());
    // (a question filed under the wrong card, the asker's last one: still waited for by an open action somewhere, so kept)
    let w = k.open_waits(b"ask", b"");
    for p in crate::pending::read_all(&r.pd) {
        let (Some((at, _)), Some(n)) = (c.asks.get(&p.id), c.ask_over(&p.id)) else { continue };
        // (t1h on a335a190) the same name asked again after the card's ask line (a new question): kept
        if awk::num(&p.at) > awk::num(at) {
            continue;
        }
        if p.sign || crate::pending::needs_sign(&p.id) || w.contains(&p.id) || crate::nf::remove_file(r.pd.join(s(&p.id))).is_err() {
            continue;
        }
        let m = bb!("巡邏：卡已做完，題 ", p.id, " 收掉（不用再答）");
        if let Ok(x) = std::env::current_exe() {
            let _ = std::process::Command::new(x).args(["task", "say"]).arg(s(n)).arg(s(&m)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        }
    }
}

/// (#693 action 41) a question on jay's list unanswered for 7 days (KIT_ASK_OLD, seconds), with no --default to answer it: its
/// cell told once a week (key: the question and the week), all of its in one notice, to keep, cut to one step or take it off
/// (12/19 23:48: 30 on his list, most 6 to 9 days old, some asking him to paste a command)
fn ask_old(r: &Run) {
    let (now, age, wk) = (r.sh.now() as f64, num_env("KIT_ASK_OLD", 7 * 86400) as f64, n(r.sh.now() / (7 * 86400)));
    let v: Vec<(B, B, (B, B))> = crate::pending::read_all(&r.pd)
        .into_iter()
        .filter(|p| p.def.is_empty() && !p.fyi && now - awk::num(&p.at) >= age && (!p.agent.is_empty() || !p.tab.is_empty()))
        .map(|p| (bb!(p.id, ":", wk), p.id.clone(), (p.agent, p.tab)))
        .collect();
    tell_once(r, "ask-old", v, "巡邏：你掛給站長的這幾題 7 天以上沒人按：", "。還要的話看能不能改成一個連結或一個按鈕（kit pending add --replaces），不用了 kit pending done <題>；一週提醒一次");
}

/// (#371) a card many work on (more than 3 on it, or 8 actions) with no page: its taker told once a day to pin a design on it
fn no_design(r: &Run, v: Vec<(B, (B, B))>) {
    let day = n(r.sh.now() / 86400);
    let v: Vec<(B, B, (B, B))> = v.into_iter().map(|x| (bb!(x.0, ":", day), bb!("#", x.0), x.1)).collect();
    tell_once(r, "no-design", v, "巡邏：這些卡很多格在做（4 格以上或 8 項以上行動），卻沒有附設計稿或說明頁，別格只看得到零散的話：", "。把設計、架構或方案寫成一頁附上：kit task say <卡> \"設計稿\" --page <檔>（會釘在卡最上面，別台的格用 kit task design <卡> 拿）；一天提醒一次");
}

/// (#300 action 4) open actions not waiting for anything still to come, not moved for 3 days (KIT_ACT_STALE, seconds): each cell
/// told once a day (its key: whom and the day), all of its in one notice, to go on or drop them; no one saw the old ones
fn act_stale(r: &Run, k: &crate::Kit) {
    let (now, age, day) = (r.sh.now() as f64, num_env("KIT_ACT_STALE", 3 * 86400) as f64, n(r.sh.now() / 86400));
    let v: Vec<(B, B, (B, B))> = k.open_acts().into_iter().filter(|x| !x.3 && now - x.4 >= age).map(|(c, j, w, _, _)| (bb!(w.0, "/", w.1, ":", day), bb!("#", c, " 行動 ", n(j)), w)).collect();
    tell_once(r, "act-stale", v, "巡邏：這幾件超過 3 天沒動：", "。還要做就照常做或改等別的，不做了 kit task act N K drop --why \"…\"；一天提醒一次");
}

/// each (key, words, whom) not told yet: its cell told once, all of its in one notice; notes/stuck/NAME keeps the keys told
pub(crate) fn tell_once(r: &Run, name: &str, v: Vec<(B, B, (B, B))>, head: &str, tail: &str) {
    if !r.hc_here() {
        return;
    }
    let f = r.sh.conf.join("notes/stuck").join(name);
    let old = crate::nf::read(&f).unwrap_or_default();
    let old: Vec<&[u8]> = lines(&old).collect();
    let mut keep: Vec<B> = v.iter().map(|x| x.0.clone()).filter(|k| old.contains(&&k[..])).collect();
    let mut by: std::collections::BTreeMap<B, Vec<&(B, B, (B, B))>> = Default::default();
    for x in v.iter().filter(|x| !old.contains(&&x.0[..])) {
        let t = reminder_tab(r.sh, &x.2);
        if !t.is_empty() {
            by.entry(t).or_default().push(x);
        }
    }
    for (t, v) in by {
        let l: Vec<B> = v.iter().take(8).map(|x| x.1.clone()).collect();
        let more = if v.len() > 8 { bb!("…共 ", n(v.len()), " 項") } else { B::new() };
        if r.sh.tell_tier("digest", &t, &bb!(head, l.join("、".as_bytes()), more, tail), Some(name.as_bytes()), None) {
            keep.extend(v.into_iter().map(|x| x.0.clone()));
        }
    }
    if keep.is_empty() {
        let _ = crate::nf::remove_file(&f);
        return;
    }
    let _ = crate::nf::create_dir_all(r.sh.conf.join("notes/stuck"));
    let _ = crate::nf::write(&f, keep.iter().flat_map(|k| bb!(k, "\n")).collect::<B>());
}

/// kit ARGS on machine M, SECS at most; Windows' kit is kit.cmd, which hc does not start as kit (spawn_failed) and a machine that
/// lets this one run listed commands only refuses before starting (denied): kit.cmd then. Not cmd /c kit: a listed cmd would let it
/// run anything after a & (#961)
pub(crate) fn far_kit(sh: &Sh, m: &[u8], secs: &[u8], k: &[&[u8]]) -> (bool, B, B) {
    let ask = |kit: &[u8]| {
        let mut a: Vec<&[u8]> = vec![b"exec", b"--on", m, b"--timeout", secs, b"--", kit];
        a.extend_from_slice(k);
        sh.hc(&a)
    };
    let o = ask(b"kit");
    let again = !o.0 && [&o.1, &o.2].iter().any(|x| [&b"spawn_failed"[..], b"denied"].iter().any(|w| crate::sh::index_of(x, w).is_some()));
    if again { ask(b"kit.cmd") } else { o }
}

/// (#385) tabs/.far (Sh::far): which agent runs in which tab on each other machine, where the cards are, every 10 minutes; a
/// machine that did not answer keeps its lines
fn far_read(r: &Run) {
    let sh = r.sh;
    let f = sh.conf.join("tabs/.far");
    let fresh = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() < 600));
    if fresh || !sh.office_get("tasks").is_empty() || sh.hc_path().is_none() {
        return;
    }
    let mut v = sh.far();
    for (m, st) in r.machines() {
        if st != b"\"connected\"" {
            continue;
        }
        let o = far_kit(sh, &m, b"20", &[b"tab", b"list", b"--json"]);
        if !o.0 || crate::sh::index_of(&o.1, b"\"tabs\"").is_none() {
            continue;
        }
        let c = far_kit(sh, &m, b"20", &[b"status", b"--json"]);
        if c.0 {
            far_cards(sh, &m, &c.1);
        }
        let mut t: std::collections::BTreeMap<i64, [B; 3]> = Default::default();
        for (p, x) in super::leaves(&o.1) {
            if p.len() == 3 && p[0] == b"tabs" {
                if let Some(i) = [&b"tab"[..], b"agent", b"live"].iter().position(|k| p[2] == *k) {
                    t.entry(n10(&p[1])).or_default()[i] = x.iter().copied().filter(|&c| c != b'"').collect();
                }
            }
        }
        let pre = bb!(m, "/");
        let now: Vec<(B, B, B)> = t.into_values().map(|[t, a, l]| (bb!(pre, t), a, if l == b"true" { b"run".to_vec() } else { b"stop".to_vec() })).collect();
        v.retain(|x| !now.iter().any(|y| y.0 == x.0));
        for x in v.iter_mut().filter(|x| x.0.starts_with(&pre)) {
            x.2 = b"gone".to_vec();
        }
        v.extend(now.into_iter().filter(|x| !x.1.is_empty() && x.1 != b"null"));
    }
    let o: B = v.iter().flat_map(|x| bb!(x.0, "\t", x.1, "\t", x.2, "\n")).collect();
    let n = sh.conf.join(format!("tabs/.far.{}", std::process::id()));
    if crate::nf::write(&n, o).is_ok() {
        let _ = crate::nf::rename(&n, &f);
    }
}

/// (#809 action 48) the open cards machine M keeps itself (its kit status --json; a machine whose cards are here has none): kit
/// opens them there by itself (a restart that did not come back, a layout's missing mod) and nobody looks at them, a card here for
/// the kit agent, once each. tabs/.far-cards: MACHINE, ID said and still open there; one that failed to open is tried again
fn far_cards(sh: &Sh, m: &[u8], j: &[u8]) {
    let mut t: std::collections::BTreeMap<i64, [B; 3]> = Default::default();
    for (p, x) in super::leaves(j) {
        if p.len() == 3 && p[0] == b"tasks" {
            if let Some(i) = [&b"id"[..], b"state", b"title"].iter().position(|k| p[2] == *k) {
                t.entry(n10(&p[1])).or_default()[i] = crate::hook::json_unq(&x);
            }
        }
    }
    let f = sh.conf.join("tabs/.far-cards");
    let old = crate::nf::read(&f).unwrap_or_default();
    let mine = bb!(m, "\t");
    let mut keep: Vec<B> = lines(&old).filter(|l| !l.starts_with(&mine)).map(|l| l.to_vec()).collect();
    for [id, st, ti] in t.into_values() {
        if id.is_empty() || !digits(&id) || st == b"done" {
            continue;
        }
        let l = bb!(mine, id);
        if !lines(&old).any(|x| x == l.as_slice()) {
            // a title is 300 bytes at most there too: cut, or with these words around it task new refuses it every round
            let w = bb!("kit 在 ", m, " 那台自己開的卡 #", id, "（那邊沒有人看）：", office_cut(&ti, 120), "。處理好後在那台收掉：kit task done ", id, " --proof …");
            let ok = std::env::current_exe().is_ok_and(|k| {
                let mut c = std::process::Command::new(k);
                c.env("KIT_AUTODONE", "1").args(["task", "new"]).arg(p(&w)).args(["--channel", "herdr", "--to", "herdr-kit-architecture"]);
                c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                c.status().is_ok_and(|x| x.success())
            });
            if !ok {
                continue;
            }
        }
        keep.push(l);
    }
    let _ = crate::nf::write(&f, keep.iter().flat_map(|l| bb!(l, "\n")).collect::<B>());
}

/// (#633) kit office due [--at EPOCH]: what the patrol does when a time comes, alone: a --wait time: come (met, the cell
/// woken) and a question's --default time come (answered with it). --at: slept till then first (due_at's run). Only what is
/// due is done, so early or twice does nothing more; the patrol still does it every round (a run lost to a restart)
pub fn due_main(args: &[B]) -> i32 {
    let at = match args {
        [] => None,
        [f, v] if f == b"--at" && !v.is_empty() && digits(v) && v.len() <= 12 => Some(n10(v)),
        _ => {
            put(true, "kit: 用法：kit office due [--at 時間（Unix 秒）]（巡邏自己排的）\n".as_bytes());
            return 1;
        }
    };
    let sh = Sh::new(crate::Kit::from_env().conf);
    if let Some(d) = at.map(|a| a - sh.now()).filter(|&d| d > 0) {
        std::thread::sleep(std::time::Duration::from_secs(d as u64 + 1));
    }
    pend_expire_quiet(&sh);
    let k = crate::Kit::from_env();
    let pt = crate::card::Patrol { idle: 7200.0, actidle: 1800.0, evs: bb!(",", crate::office::event_kinds(&k)), down: None, stall: Vec::new(), mine: false };
    let mut r = Run::new(&sh, true, false);
    let _ = r.here_tab();
    timeup(&mut r, &k.task_patrol(&pt))
}
/// (#633) a one-off timer for a time written now (a --wait time:, a question's --default time): kit office due --at AT,
/// detached. Not over 25 hours (the patrol has those) nor in the tests (KIT_DUE_TIMER=0: no sleeper left behind; they run
/// kit office due themselves)
pub(crate) fn due_at(sh: &Sh, at: i64) {
    if env("KIT_DUE_TIMER") == b"0" || at - sh.now() > 25 * 3600 {
        return;
    }
    let mut c = crate::hooks::kit_self();
    c.args(["office", "due", "--at"]).arg(at.to_string());
    detached(&mut c);
}
/// C started on its own: it outlives this kit, its output nowhere
pub(crate) fn detached(c: &mut std::process::Command) {
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.env_remove("HC_SCOPE"); // (#589) herdr-core ends what an hc exec started when it ends
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW (not DETACHED_PROCESS: with no console at all, each git and hc it runs opens a window), CREATE_NEW_PROCESS_GROUP
    let _ = c.spawn();
}

/// (#895) the last kit office patrol --json, for the windows and phones that ask every few seconds: a round reads every card and
/// asks every cell (8 s of a core on a busy Mac, 18 to 31 s with the phone's status: it gave up at 20 s and showed an hour ago).
/// Under KIT_PATROL_KEEP s old (60; 0: always a round, none kept: the tests): that. Under an hour: that too, one round started by
/// itself for the next asker. Older or none: None, the caller runs its round
fn kept(conf: &std::path::Path) -> Option<B> {
    let keep = num_env("KIT_PATROL_KEEP", 60);
    let old = |f: &std::path::Path| std::fs::metadata(f).and_then(|m| m.modified()).ok()?.elapsed().ok().map(|d| d.as_secs() as i64);
    let f = conf.join("patrol.json");
    let own = !env("KIT_PATROL_ROUND").is_empty(); // the round started below: it asks, it does not look
    let age = old(&f).filter(|&a| !own && keep > 0 && a < 3600)?;
    let b = crate::nf::read(&f).ok().filter(|b| b.ends_with(b"}\n"))?;
    let run = conf.join("patrol.run"); // a round started here and not over: not one more (120 s: one that died)
    if age >= keep && old(&run).is_none_or(|a| a >= 120) && crate::nf::write(&run, b"").is_ok() {
        let mut c = crate::hooks::kit_self();
        c.args(["office", "patrol", "--json"]).env("KIT_PATROL_ROUND", "1");
        detached(&mut c);
    }
    Some(b)
}
/// a round's answer kept for kept()
fn keep(conf: &std::path::Path, j: &[u8]) {
    if num_env("KIT_PATROL_KEEP", 60) == 0 {
        return;
    }
    let n = conf.join(format!("patrol.json.{}", std::process::id()));
    if crate::nf::write(&n, j).is_ok() {
        let _ = crate::nf::rename(&n, conf.join("patrol.json"));
    }
    let _ = crate::nf::remove_file(conf.join("patrol.run"));
}

pub fn patrol_main(args: &[B]) -> i32 {
    let (mut json, mut nudge, mut idle, mut here, mut moved) = (false, false, 120i64, false, B::new());
    let mut stuck: Option<Option<B>> = None; // (#633) --stuck-hook (Claude's Notification hook), --stuck-at TAB (its look later)
    json |= args.iter().take_while(|a| *a != b"--").any(|a| a == b"--json");
    let pusage = |m: &[u8]| {
        put(true, &bb!("kit: ", m, "\n"));
        if json {
            put(false, &bb!("{\"error\": {\"code\": \"usage\", \"message\": ", json_s(m), "}}\n"));
        }
        1
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_slice() {
            b"--json" => {}
            b"--nudge" => nudge = true,
            b"--here" => here = true,
            // (#633) a tab's Claude started: the cards' actions for the cell its agent was in moved to it now (sync.rs)
            b"--moved" if i + 1 < args.len() && valid_name(&args[i + 1]) => {
                i += 1;
                moved = args[i].clone();
            }
            b"--stuck-hook" => stuck = Some(None),
            b"--stuck-at" if i + 1 < args.len() => {
                i += 1;
                stuck = Some(Some(args[i].clone()));
            }
            b"--idle" if i + 1 < args.len() => {
                i += 1;
                let v = &args[i];
                if v.is_empty() || !digits(v) {
                    return pusage(&bb!("--idle 只能是數字（分鐘）：", v));
                }
                if v.len() > 6 {
                    return pusage(&bb!("--idle 太大：", v));
                }
                idle = n10(v);
            }
            _ => return pusage(crate::office::OUSE.as_bytes()),
        }
        i += 1;
    }
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    if !moved.is_empty() {
        return cell_moved(&mut Run::new(&sh, true, false), &moved);
    }
    if let Some(t) = &stuck {
        return stuck_main(&sh, t.as_deref());
    }
    let look = json && !nudge && !here && idle == 120; // a window's or a phone's look
    if let Some(j) = look.then(|| kept(&sh.conf)).flatten() {
        put(false, &j);
        return 0;
    }
    if env("KIT_RS_PID").is_empty() {
        std::env::set_var("KIT_RS_PID", crate::os::parent_id().to_string()); // (Windows: kit.cmd; unix: main.rs set it)
    }
    let mut quiet = !env("QUIET").is_empty();
    let f3 = json.then(crate::os::out_to_err);
    if std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty()) {
        crate::agents::resume_fail_clear(&sh); // (#348 action 2: a resume that worked is not one more in a row)
        crate::later::overdue(&sh);
        super::all::patrol(&sh);
        crate::relaunch::patrol(&sh); // (#492 §5: this machine's agents a kit change needs restarted, relaunch.rs)
        // (#492 action 41) this machine's cells, so also under --here (home's timer); said to the boss as a card from that cell,
        // like relaunch's failed try: a warning in a timer's output nobody reads
        // (#858: win-build/t30 gone hours before, its pid another program's by then: Windows reuses pids soon) alive as
        // kit tab list sees it, the pid and, on Windows, its start time
        for (id, d) in dir_gone(&sh.conf.join("tabs"), crate::agents::tab_alive) {
            let m = bb!("格 ", id, " 開在 ", d, "，那個資料夾被刪了：巡邏已建回（空的）；那格要重開才會在裡面起來（程式本身還掛在已刪的那個）");
            eprintln!("{}", String::from_utf8_lossy(&m));
            if let Ok(k) = std::env::current_exe() {
                let _ = std::process::Command::new(k).args(["office", "say"]).arg(p(&m)).arg("--tab").arg(p(&id)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
            }
        }
        // (#492 action 115) a Herdr layout here naming a mod that isn't installed (#534: 熱門 removed from herdr-jay, the
        // window's own layout, from another repo, still had it for hours): a card for the kit/Herdr agent, once a pair
        let miss = layout_mods_missing(&super::mods::herdr_home());
        let said = sh.conf.join("notes/layout-mods");
        let old = crate::nf::read(&said).unwrap_or_default();
        let now: Vec<B> = miss.iter().map(|(f, m)| bb!(f, "\t", m)).collect();
        let mut keep: Vec<B> = Vec::new(); // said before or said now: a card that failed to open is tried on the next patrol (t1h)
        for ((f, m), l) in miss.iter().zip(&now) {
            if lines(&old).any(|x| x == l.as_slice()) {
                keep.push(l.clone());
                continue;
            }
            let t = bb!("Herdr 版面 ", f, " 用到 mod「", m, "」，這台的 mods 裡沒有它（拿掉了或沒裝）：從版面拿掉那塊，或把 mod 裝回來");
            eprintln!("{}", String::from_utf8_lossy(&t));
            if let Ok(k) = std::env::current_exe() {
                if std::process::Command::new(k).env("KIT_AUTODONE", "1").args(["task", "new"]).arg(p(&t)).args(["--channel", "herdr", "--to", "herdr-kit-architecture"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|x| x.success()) {
                    keep.push(l.clone());
                }
            }
        }
        // what's missing now: fixed and broken again says it again
        let _ = if keep.is_empty() { crate::nf::remove_file(&said) } else { crate::nf::write(&said, keep.iter().map(|l| bb!(l, "\n")).collect::<Vec<B>>().concat()) };
        // (#570 action 63, t10v) a tools.only cell Claude gave more tools than its agent allows: a card for security, once a set
        for (id, ag, x) in crate::run::tools_beyond_here(&sh, crate::list_os::alive) {
            let m = bb!("格 ", id, "（", ag, "）的角色檔有 tools.only，Claude 卻多拿到這些工具：", x, "。看是哪來的（Claude Code 自己加的、帳號或資料夾層的 MCP），在 kit 開格的參數擋掉");
            eprintln!("{}", String::from_utf8_lossy(&m));
            if let Ok(k) = std::env::current_exe() {
                let _ = std::process::Command::new(k).env("KIT_AUTODONE", "1").args(["task", "new"]).arg(p(&m)).args(["--channel", "security", "--to", "security"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
            }
        }
        disk_upkeep(&sh);
        tab_names(&sh);
    }
    // (#492 action 20) --here: only this machine's own upkeep (above), for a timer on a machine whose cards are elsewhere: the
    // cards' patrol stays the card machine's, not run again from each machine. (#492 12/21) The same without --here there: one
    // run by hand on home asked jay a question (held-home-t1r) into home's own list, which its timer (--here) never closed
    let on = if env("KIT_TASKS_HERE").is_empty() { sh.office_get("tasks") } else { B::new() };
    let mk = |q: bool| {
        let mut r = Run::new(&sh, q, false);
        let _ = r.here_tab();
        r
    };
    if here || !on.is_empty() {
        // (#927, 12/22) its own Claude slots too: home's use was not asked for a day and a half, so it stayed on a slot at 99%
        // while another, taken as full, had been reset to 0%
        if env("KIT_RS_AS_BASH").is_empty() {
            tokens(&mut mk(quiet), &[]);
        }
        if let Some(f3) = f3 {
            let j = b"{\"stuck\": [], \"unwired\": [], \"repeats\": []}\n";
            if look {
                keep(&sh.conf, j);
            }
            f3.put(j);
        } else if !here && !quiet {
            put(false, &bb!("（卡在 ", on, "，巡邏由那台跑；這裡只做了這台的維護）\n"));
        }
        return 0;
    }
    let run = |name: &[u8], a1: &[u8], inp: Option<&[u8]>, q: bool| {
        let mut r = mk(q);
        part(&sh, &mut r, name, a1, inp)
    };
    // a part bash runs in a pipe's subshell: what hc_has and tell_send learned there is not kept
    let sub = |name: &[u8], inp: Option<&[u8]>, q: bool| {
        let h = sh.hc_learned();
        let c = run(name, b"", inp, q);
        sh.hc_restore(h);
        c
    };
    super::metrics::metrics_take(&mut mk(quiet));
    let pend = || {
        for x in [&b"pend-expire"[..], b"pend-autocheck", b"pend-howto"] {
            run(x, b"", None, quiet);
        }
    };
    if json {
        crate::os::hushed(pend); // (their words and warnings: nowhere, >/dev/null 2>&1)
        quiet = true;
        std::env::set_var("QUIET", "1");
    } else {
        pend();
    }
    super::metrics::goals_check(&mut mk(quiet));
    if env("KIT_RS_AS_BASH").is_empty() {
        far_read(&mk(true));
        cell_moved(&mut mk(quiet), b"");
    }
    let (lim, acct) = {
        let ls = if sh.hc_path().is_some() { chomp(crate::office::hc_ls()) } else { B::new() };
        let ls = bb!(ls, "\n");
        run(b"start-stuck", b"", Some(&ls), quiet);
        run(b"start-limit", b"", Some(&ls), quiet);
        run(b"held-stuck", b"", Some(&ls), quiet);
        // (#348, not KIT_RS_AS_BASH) the agents stopped at Claude's usage limit, the office's stall (before the cards: its time not counted)
        let nb = env("KIT_RS_AS_BASH").is_empty();
        let la = if nb { usage(&mut mk(quiet), &ls) } else { Default::default() };
        if nb {
            tokens(&mut mk(quiet), &la.0);
        }
        run(b"review-fallback", b"", None, quiet);
        la
    };
    // (and those at Claude's which-account prompt: 等站長：換帳號)
    let stop: Vec<B> = lim.iter().map(|x| x.0.clone()).chain(acct.iter().cloned()).collect();
    if env("KIT_RS_AS_BASH").is_empty() {
        run(b"pr-checks", b"", None, quiet);
    }
    run(b"event-close", b"", None, quiet);
    if env("KIT_RS_AS_BASH").is_empty() {
        mk(quiet).every_due(); // (#629) the cards' recurring rules whose round is due
    }
    sub(b"autodone", None, quiet);
    let k = crate::Kit::from_env();
    let dw = String::from_utf8_lossy(&crate::office::down_win(&k)).into_owned();
    let sec = |x: &str, d: f64| s(&env(x)).parse::<f64>().unwrap_or(d);
    let pt = crate::card::Patrol { idle: (idle * 60) as f64, actidle: sec("TASK_ACTIDLE", 1800.0), evs: bb!(",", crate::office::event_kinds(&k)), down: dw.split_once('\t').map(|(a, b)| (awk::num(a.as_bytes()), awk::num(b.as_bytes()))), stall: crate::office::stall_wins(&k), mine: !env("TASK_MINE").is_empty() };
    let mut out = chomp(k.task_patrol(&pt));
    let mut uw: Vec<B> = Vec::new();
    for l in out.split(|&c| c == b'\n') {
        let f: Vec<&[u8]> = l.split(|&c| c == US).collect();
        if fd(&f, 1) == b"unwired" && !uw.iter().any(|x| x == fd(&f, 2)) {
            uw.push(fd(&f, 2).to_vec());
        }
    }
    uw.sort();
    let uw = chomp(uw.join(&b'\n'));
    let o1 = bb!(out, "\n");
    sub(b"timeup", Some(&o1), quiet);
    sub(b"split-close", Some(&o1), quiet);
    run(b"split-late", b"", None, quiet);
    let rp = pick(&out, &[b"repeat"], false);
    run(b"repeat", b"", Some(&bb!(rp, "\n")), quiet);
    let mut rj = B::new();
    for l in rp.split(|&c| c == b'\n') {
        let f = rd(l, 5);
        if f[0].is_empty() {
            continue;
        }
        rj.extend_from_slice(&bb!(if rj.is_empty() { "" } else { ", " }, "{\"id\": ", f[0], ", \"text\": ", json_s(&f[3]), ", \"count\": ", f[2], "}"));
    }
    let as_ = pick(&out, &[b"assigned"], false);
    let mut hd = pick(&out, &[b"held"], false);
    let mut held: Vec<(B, Vec<B>)> = Vec::new(); // (#648) each tab at its usage limit: the cards it holds up
    if !stop.is_empty() {
        // (#348) 停擺：用量, 等站長：換帳號: a card whose owners all stopped there, an action given to one, not stuck, not nudged
        let r = mk(quiet);
        let at = |o: &[u8]| -> Option<B> { if o.is_empty() { return None } let t = sh.addr_here(&sh.agent_tab(o).unwrap_or_else(|| o.to_vec())); stop.iter().any(|a| *a == t).then_some(t) };
        // the stopped tab a line is held by, None: kept
        let by = |l: &[u8]| -> Option<B> {
            let f: Vec<&[u8]> = l.split(|&c| c == US).collect();
            match fd(&f, 1) {
                b"held" => at(fd(&f, 3)),
                b"idle" => { let ow = card_on(&r, fd(&f, 0)); let t: Vec<Option<B>> = ow.iter().map(|o| at(o)).collect(); if !t.is_empty() && t.iter().all(|x| x.is_some()) { t[0].clone() } else { None } }
                b"meet" | b"assigned" => None,
                _ => at(fd(&f, 8)),
            }
        };
        for l in out.split(|&c| c == b'\n').chain(hd.split(|&c| c == b'\n')) {
            let id = l.split(|&c| c == US).next().unwrap_or(b"");
            if let Some(t) = by(l).filter(|t| !id.is_empty() && lim.iter().any(|x| x.0 == *t)) {
                match held.iter_mut().find(|x| x.0 == t) {
                    Some(x) => { if !x.1.iter().any(|c| c == id) { x.1.push(id.to_vec()) } }
                    None => held.push((t, vec![id.to_vec()])),
                }
            }
        }
        out = out.split(|&c| c == b'\n').filter(|l| by(l).is_none()).collect::<Vec<_>>().join(&b'\n');
        hd = hd.split(|&c| c == b'\n').filter(|l| by(l).is_none()).collect::<Vec<_>>().join(&b'\n');
    }
    if env("KIT_RS_AS_BASH").is_empty() {
        limit_cards(&mut mk(quiet), &held);
    }
    let yd = if env("KIT_RS_AS_BASH").is_empty() { make_way(&k, &mut out) } else { B::new() };
    let jy = jay_close(&k, &pick(&out, &[b"jaywait"], false), sh.now() as f64); // (#377 D)
    out = pick(&out, &[b"timeup", b"unwired", b"splitx", b"assigned", b"repeat", b"held", b"jaywait"], true);
    if !as_.is_empty() {
        let h = sh.hc_learned();
        let x = chomp(assigned(&mut mk(quiet), &bb!(as_, "\n")));
        sh.hc_restore(h);
        if !x.is_empty() {
            out = if out.is_empty() { x } else { bb!(out, "\n", x) };
        }
    }
    run(b"rca", b"", Some(&bb!(out, "\n")), quiet);
    run(b"boss-take", b"", None, quiet);
    if !hd.is_empty() {
        run(b"held", b"", Some(&bb!(hd, "\n")), quiet);
    }
    let co = chomp(chan_scan(&mk(quiet), idle * 60));
    let r = mk(quiet);
    let onn = k.on_nobody(None); // (#377 B)
    if env("KIT_RS_AS_BASH").is_empty() {
        on_stale(&r, k.on_alone(None));
        ask_left(&r, k.ask_left());
        jay_wait(&r, k.jay_waits());
        ask_cell(&r, k.ask_open());
        ask_card_done(&r, &k);
        no_design(&r, k.no_design());
        act_stale(&r, &k);
        ask_old(&r);
        super::mods::late(&mut mk(quiet)); // (#1094)
    }
    if json {
        let mut js = B::new();
        for l in out.split(|&c| c == b'\n') {
            let f = rd(l, 12);
            if f[0].is_empty() {
                continue;
            }
            let (id, why, sn, x, nd, wk, wkey, wo) = (&f[0], &f[1], &f[2], &f[3], &f[6], &f[9], &f[10], &f[11]);
            js.extend_from_slice(&bb!(if js.is_empty() { "" } else { ", " }, "{\"id\": ", id, ", \"why\": \"", why, "\", \"since\": ", sn, "000, \"text\": ", json_s(x)));
            if why == b"overdue" {
                js.extend_from_slice(&bb!(", \"k\": ", wk, ", \"wait\": ", json_s(wkey), ", \"over\": ", wo));
            }
            let esc = !matches!(why.as_slice(), b"ask" | b"meet") && digits(nd) && n10(nd) >= 2;
            js.extend_from_slice(&bb!(", \"nudged\": ", nd, ", \"escalated\": ", if esc { "true" } else { "false" }, "}"));
        }
        for l in co.split(|&c| c == b'\n') {
            let f = rd(l, 8);
            if f[0].is_empty() {
                continue;
            }
            let (ch, id, sn, x, nd) = (&f[0], &f[1], &f[2], &f[3], &f[5]);
            let esc = digits(nd) && n10(nd) >= 2;
            js.extend_from_slice(&bb!(if js.is_empty() { "" } else { ", " }, "{\"id\": null, \"why\": \"channel\", \"since\": ", sn, "000, \"text\": ", json_s(x), ", \"channel\": ", json_s(ch), ", \"msg\": ", id, ", \"lead\": ", json_s(&chan_lead(&r, ch)), ", \"nudged\": ", nd, ", \"escalated\": ", if esc { "true" } else { "false" }, "}"));
        }
        let mut ua = b"[".to_vec();
        for (i, u) in uw.split(|&c| c == b'\n').filter(|u| !u.is_empty()).enumerate() {
            ua.extend_from_slice(&bb!(if i > 0 { ", " } else { "" }, json_s(u)));
        }
        ua.push(b']');
        use std::io::Write;
        let _ = std::io::stdout().lock().flush();
        let Some(f3) = f3 else { return 1 };
        let us = if !lim.is_empty() { bb!(", \"usage\": [", lim.iter().map(|(a, t)| bb!("{\"cell\": ", json_s(a), ", \"resets\": ", json_s(t), "}")).collect::<Vec<_>>().join(&b", "[..]), "]") } else { B::new() };
        let ac = if acct.is_empty() { B::new() } else { bb!(", \"account\": [", acct.iter().map(|a| json_s(a)).collect::<Vec<_>>().join(&b", "[..]), "]") };
        let on = if onn.is_empty() { B::new() } else { bb!(", \"on_nobody\": [", onn.iter().map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]), "]") };
        let jw = if jy.is_empty() { B::new() } else { bb!(", \"jay_close\": [", jy.iter().map(|(j, _)| j.clone()).collect::<Vec<_>>().join(&b", "[..]), "]") };
        let j = bb!("{\"stuck\": [", js, "], \"unwired\": ", ua, ", \"repeats\": [", rj, "]", us, ac, on, jw, "}\n");
        if look {
            keep(&sh.conf, &j);
        }
        f3.put(&j);
    } else {
        if out.is_empty() && co.is_empty() {
            r.say("（沒有卡住的任務）".as_bytes().to_vec());
        } else {
            if !out.is_empty() {
                for l in out.split(|&c| c == b'\n') {
                    let f = rd(l, 12);
                    r.say(bb!("#", f[0], " ", f[4], "（", f[7], "起）：", f[3]));
                }
            }
            if !co.is_empty() {
                for l in co.split(|&c| c == b'\n') {
                    let f = rd(l, 8);
                    r.say(bb!("#", f[0], " 的問題 #", f[1], " 還沒回（", f[6], "起，負責 ", chan_lead(&r, &f[0]), "）：", f[3]));
                }
            }
        }
        if !lim.is_empty() {
            let rt = lim.iter().map(|x| &x.1).find(|t| !t.is_empty()).map(|t| bb!("，重設 ", t)).unwrap_or_default();
            r.say(bb!("停擺：用量 ", lim.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join("、".as_bytes()), "（Claude 用量用完", rt, "；不算卡住、不催）"));
        }
        if !acct.is_empty() {
            r.say(bb!("等站長：換帳號 ", acct.join("、".as_bytes()), "（Claude 停在選帳號的提示，掛了題給站長；不算卡住、不催）"));
        }
        if !yd.is_empty() {
            r.say(yd);
        }
        if !jy.is_empty() {
            r.say("等站長答才能收的卡：".as_bytes().to_vec());
            for (_, l) in &jy {
                r.say(bb!("  ", l));
            }
        }
        if !uw.is_empty() {
            r.say(bb!("還沒接上的事件：", uw.split(|&c| c == b'\n').collect::<Vec<_>>().join("、".as_bytes()), "（有行動在等，kit event 卻從沒收過這種）"));
        }
        if !onn.is_empty() {
            r.say(bb!("等 on: 卻沒人會發（沒有別的行動提到它；給會做完那件事的格加一項「做完跑 kit event on 名字 done」）：", onn.join("；".as_bytes())));
        }
    }
    if !nudge {
        // (#150) patrol_nudge=M in office.conf, the cards here: the patrol without --nudge (the Kit mod's) nudges too, once in M minutes
        let m = sh.office_get("patrol_nudge");
        let stamp = sh.conf.join("notes/tasks/.patrol-nudge");
        let due = digits(&m) && n10(&m) > 0 && sh.office_get("tasks").is_empty() && !stamp.metadata().and_then(|x| x.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() < (n10(&m) as u64).saturating_mul(60)));
        if !due || crate::nf::write(&stamp, b"").is_err() {
            return 0;
        }
    }
    run(b"nudge", &n(idle), Some(&bb!(out, "\n")), quiet)
}

impl Run<'_> {
    pub(crate) fn on_card(&mut self, id: &[u8]) {
        self.tn = id.to_vec();
        self.tf = self.td.join(format!("{}.tsv", s(id)));
    }
    /// ( TASK_KEY=KEY [TELL_TTL=..] cmd_task say ARGS ) : kit_sub's
    fn say_sub(&self, key: &[u8], args: &[&[u8]], keep: bool) -> i32 {
        let a: Vec<&[u8]> = [&b"task"[..], b"say"].into_iter().chain(args.iter().copied()).collect();
        self.kit_sub(&a, &[("TASK_KEY", key), ("TELL_TIER", b"digest")], keep, true) // (#305: patrol's question, a notice)
    }
    /// ( ENVS cmd_X ARGS ) in a subshell: kit-rs ARGS (DIRECT: it does all bash would; else not tried), else unix/kit's (it said
    /// 3); its words straight out (QUIET as this one's) or not kept; its exit code
    pub(super) fn kit_sub(&self, args: &[&[u8]], envs: &[(&str, &[u8])], keep: bool, direct: bool) -> i32 {
        self.kit_sub_io(args, envs, keep, keep, direct)
    }
    /// kit_sub, its stdout (OUT) and stderr (ERR) each kept or not
    pub(crate) fn kit_sub_io(&self, args: &[&[u8]], envs: &[(&str, &[u8])], out: bool, err: bool, direct: bool) -> i32 {
        use crate::os::OsStrExt;
        let run = |mut c: Command| {
            for a in args {
                c.arg(std::ffi::OsStr::from_bytes(a));
            }
            for (k, v) in envs {
                match k.strip_prefix('-') {
                    Some(k) => c.env_remove(k), // -NAME: unset
                    None => c.env(k, std::ffi::OsStr::from_bytes(v)),
                };
            }
            let (h, t) = self.sh.hc_learned();
            c.env("HC_HAS", h).env("TELL_HC", t).env_remove("KIT_RS_HC").stdin(Stdio::null()); // (a subshell's: what this run learned)
            if !out {
                c.stdout(Stdio::null());
            }
            if !err {
                c.stderr(Stdio::null());
            }
            c.status().ok().and_then(|s| s.code()).unwrap_or(1)
        };
        // (Windows: as kit.cmd runs kit: this kit-rs.exe)
        if direct {
            return run(Command::new(std::env::current_exe().map(|p| p.into_os_string()).unwrap_or_default()));
        }
        run(crate::hooks::kit_self())
    }
}

/// the longest of TEXTS that fits a question (PEND_MAX bytes)
fn fits(ts: Vec<B>) -> Option<B> {
    ts.into_iter().find(|t| t.len() <= PEND_MAX)
}
/// grep -qi '"msg": *"[^"]*trust'
fn msg_trust(o: &[u8]) -> bool {
    let l = o.to_ascii_lowercase();
    let hit = lines(&l).any(|x| {
        let mut i = 0;
        while let Some(p) = index_of(&x[i..], b"\"msg\":") {
            let mut j = i + p + 6;
            while x.get(j) == Some(&b' ') {
                j += 1;
            }
            if x.get(j) == Some(&b'"') {
                let v = &x[j + 1..];
                let e = v.iter().position(|&c| c == b'"').unwrap_or(v.len());
                if index_of(&v[..e], b"trust").is_some() {
                    return true;
                }
            }
            i += p + 1;
        }
        false
    });
    hit
}
/// sed -n 's/.*"msg": *"\([^"]*\)".*/\1/p' | head -n 1
fn msg_of(o: &[u8]) -> B {
    for x in lines(o) {
        let mut best = None;
        let mut i = 0;
        while let Some(p) = index_of(&x[i..], b"\"msg\":") {
            let mut j = i + p + 6;
            while x.get(j) == Some(&b' ') {
                j += 1;
            }
            if x.get(j) == Some(&b'"') {
                let v = &x[j + 1..];
                if let Some(e) = v.iter().position(|&c| c == b'"') {
                    best = Some(v[..e].to_vec());
                }
            }
            i += p + 1;
        }
        if let Some(b) = best {
            return b;
        }
    }
    B::new()
}

/// (#492) a cell kit opened whose folder was deleted while it runs (home/t2g, 12/15): a restart there would not start; made again, empty
/// (ALIVE: given the tab's tab.tsv, is its program still the one kit started)
fn dir_gone(tabs: &std::path::Path, alive: impl Fn(&[u8]) -> bool) -> Vec<(B, B)> {
    let mut v = Vec::new();
    for e in crate::nf::read_dir(tabs).into_iter().flatten().flatten() {
        let Ok(t) = crate::nf::read(e.path().join("tab.tsv")) else { continue };
        let get = |k: &[u8]| lines(&t).find_map(|l| l.strip_prefix(k)?.strip_prefix(b"\t").map(|x| x.to_vec())).unwrap_or_default();
        let (d, pid) = (get(b"dir"), get(b"pid"));
        if d.is_empty() || pid.is_empty() || pid == b"0" || p(&d).exists() || !alive(&t) {
            continue;
        }
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        if b.recursive(true).create(p(&d)).is_ok() {
            v.push((e.file_name().into_encoded_bytes(), d));
        }
    }
    v
}

/// (#785) the disk HOME is on, from `df -Pk`: (available KiB, size KiB)
fn df_parse(o: &[u8]) -> Option<(u64, u64)> {
    let l = lines(o).nth(1)?;
    let f: Vec<&[u8]> = l.split(|c| c.is_ascii_whitespace()).filter(|x| !x.is_empty()).collect();
    let n = |i: usize| std::str::from_utf8(f.get(i)?).ok()?.parse::<u64>().ok();
    Some((n(3)?, n(1)?))
}

/// (#785) cargo's target folders (a CACHEDIR.TAG of cargo's) under DIR, DEPTH levels down, not inside one found nor in a
/// hidden folder (.ci: CI's own builds) or node_modules, with nothing built in them since BEFORE (the newest of the folder,
/// its folders and their deps)
fn stale_targets(dir: &std::path::Path, depth: usize, before: std::time::SystemTime, out: &mut Vec<PathBuf>) {
    let Ok(rd) = crate::nf::read_dir(dir) else { return };
    for e in rd.flatten() {
        let n = e.file_name();
        let nb = n.as_encoded_bytes();
        if nb.starts_with(b".") || nb == b"node_modules" || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let d = e.path();
        if crate::nf::read(d.join("CACHEDIR.TAG")).is_ok_and(|t| t.windows(5).any(|w| w == b"cargo")) {
            let mt = |x: &std::path::Path| std::fs::metadata(x).and_then(|m| m.modified()).ok();
            let mut newest = mt(&d);
            for c in crate::nf::read_dir(&d).into_iter().flatten().flatten().map(|c| c.path()).filter(|c| c.is_dir()) {
                let deeper: Vec<PathBuf> = crate::nf::read_dir(&c).into_iter().flatten().flatten().map(|x| x.path()).filter(|x| x.is_dir()).collect();
                for x in [c.clone(), c.join("deps")].into_iter().chain(deeper.iter().flat_map(|x| [x.clone(), x.join("deps")])) {
                    newest = newest.max(mt(&x));
                }
            }
            if newest.is_some_and(|t| t < before) {
                out.push(d);
            }
        } else if depth > 1 {
            stale_targets(&d, depth - 1, before, out);
        }
    }
}

/// (#785, the Mac's disk at 100% 12/20: a root install failed on it) this machine's disk under KIT_DISK_LOW_PCT (10) free:
/// the cargo target folders under ~/src, ~/agents, ~/.cache, ~/.claude/jobs (a background Claude's own files stay after it
/// ends: 33 GB of one, #922) and ~/*-dev not built in KIT_DISK_STALE_DAYS (3) go (they are
/// built again when needed); a card for the kit agent once a day saying what went and what is left. 0: off. Unix (Windows: kit.ps1)
fn disk_upkeep(sh: &Sh) {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let df = || crate::sh::cmd_out("df", &["-Pk", &home.to_string_lossy()]).and_then(|o| df_parse(&o));
    let pct = num_env("KIT_DISK_LOW_PCT", 10).min(90);
    if pct <= 0 {
        return; // (the tests: their machine's disk is not theirs to judge)
    }
    #[cfg(unix)]
    if cfg!(target_os = "linux") {
        if let Err(e) = pacct::check(sh) {
            eprintln!("kit: pacct: {e}");
        }
    }
    let pct = pct as u64;
    let Some((a0, size)) = df() else { return };
    if size == 0 || a0 * 100 >= size * pct {
        return;
    }
    let days = num_env("KIT_DISK_STALE_DAYS", 3).max(1) as u64;
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86400);
    let mut roots = vec![home.join("src"), home.join("agents"), home.join(".cache"), home.join(".claude/jobs")];
    roots.extend(crate::nf::read_dir(&home).into_iter().flatten().flatten().map(|e| e.path()).filter(|x| x.file_name().is_some_and(|n| n.as_encoded_bytes().ends_with(b"-dev"))));
    let mut ts = Vec::new();
    for r in &roots {
        stale_targets(r, 3, before, &mut ts);
    }
    let gone: Vec<B> = ts.iter().filter(|t| crate::nf::remove_dir_all(t).is_ok()).map(|t| t.strip_prefix(&home).unwrap_or(t).to_string_lossy().as_bytes().to_vec()).collect();
    let (a1, _) = df().unwrap_or((a0, size));
    let gb = |k: u64| format!("{:.0} GB", k as f64 / 1048576.0);
    let left = format!("{}%（{}）", a1 * 100 / size, gb(a1));
    let mut m = bb!("這台磁碟剩不到 ", pct.to_string(), "%（", gb(a0), "）：");
    if gone.is_empty() {
        m.extend_from_slice(format!("沒有 {days} 天沒編的 cargo target 可清").as_bytes());
    } else {
        m.extend_from_slice(format!("清了 {} 個 {days} 天沒編的 cargo target（要用時會再編）：", gone.len()).as_bytes());
        m.extend_from_slice(&gone.iter().take(10).cloned().collect::<Vec<B>>().join("、".as_bytes()));
        if gone.len() > 10 {
            m.extend_from_slice(" 等".as_bytes());
        }
    }
    m.extend_from_slice(format!("；現在剩 {left}").as_bytes());
    if a1 * 100 < size * pct {
        m.extend_from_slice("。還是不夠：看別的大東西（舊 worktree、快取、下載），能重建的清掉".as_bytes());
    }
    eprintln!("{}", String::from_utf8_lossy(&m));
    let said = sh.conf.join("notes/disk-low");
    let day = (sh.now() / 86400).to_string();
    if crate::nf::read(&said).is_ok_and(|d| d == day.as_bytes()) {
        return;
    }
    if let Ok(k) = std::env::current_exe() {
        if std::process::Command::new(k).env("KIT_AUTODONE", "1").args(["task", "new"]).arg(p(&m)).args(["--channel", "herdr", "--to", "herdr-kit-architecture"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|x| x.success()) {
            let _ = crate::nf::write(&said, day);
        }
    }
}

/// (#601, jay 12/20: the phone's and the tab bar's name followed Claude's live title) a Herdr tab here holding one cell opened
/// from a kit agent (kit tab list's agent, alive), with no name or only its program's ("Claude Code"): named after that
/// agent, as a tab the Agents panel opens is, so Herdr and the phone show the Agents panel's name. A name a person gave
/// stays. Only where herdr-app is; KIT_TAB_NAMES=0: off (the tests: the window is not theirs)
fn tab_names(sh: &Sh) {
    if std::env::var("KIT_TAB_NAMES").is_ok_and(|v| v == "0") {
        return;
    }
    let Some(app) = crate::sh::in_path("herdr-app") else { return };
    let app = app.to_string_lossy();
    let Some(d) = crate::sh::cmd_out(&app, &["ls"]).and_then(|o| crate::json::Doc::parse(&o).ok()) else { return };
    let role = |t: &[u8]| {
        let f = crate::nf::read(sh.conf.join("tabs").join(p(t)).join("tab.tsv")).ok()?;
        let a = lines(&f).find_map(|l| l.strip_prefix(b"agent\t")).and_then(|a| a.split(|&c| c == b'\t').next()).filter(|a| !a.is_empty())?.to_vec();
        crate::agents::tab_alive(&f).then_some(a)
    };
    for (id, name) in tab_renames(&d.leaves(), role) {
        if crate::sh::cmd_out(&app, &["do", "tab.rename", &s(&bb!("{\"id\": ", json_s(&id), ", \"name\": ", json_s(&name), "}"))]).is_some() {
            eprintln!("{}", String::from_utf8_lossy(&bb!("Herdr 分頁 ", id, " 取名為它的角色 ", name)));
        }
    }
}

/// herdr-app ls's leaves (Doc::leaves) -> (tab id, agent) for each tab of one terminal whose agent ROLE gives, named by
/// its place (digits) or its program ("Claude Code" for claude-code)
fn tab_renames(lv: &[u8], role: impl Fn(&[u8]) -> Option<B>) -> Vec<(B, B)> {
    let uq = |v: &[u8]| v.strip_prefix(b"\"").and_then(|v| v.strip_suffix(b"\"")).unwrap_or(v).to_vec();
    let mut tabs: Vec<(B, B, B, Vec<(B, B)>)> = Vec::new(); // (key, id, name, [(terminal, app)])
    for l in lines(lv) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() < 6 || f[0] != b"spaces" || f[2] != b"tabs" {
            continue;
        }
        let key = bb!(f[1], "/", f[3]);
        if tabs.last().is_none_or(|t| t.0 != key) {
            tabs.push((key, B::new(), B::new(), Vec::new()));
        }
        let t = tabs.last_mut().unwrap();
        let v = uq(f[f.len() - 1]);
        match &f[4..f.len() - 1] {
            [b"id"] => t.1 = v,
            [b"name"] => t.2 = v,
            [b"terminals", k, w @ (b"terminal" | b"app")] => {
                let k = s(k).parse::<usize>().unwrap_or(0);
                while t.3.len() < k {
                    t.3.push((B::new(), B::new()));
                }
                if k > 0 {
                    if *w == b"terminal" { t.3[k - 1].0 = v } else { t.3[k - 1].1 = v }
                }
            }
            _ => {}
        }
    }
    tabs.into_iter().filter_map(|(_, id, name, ts)| {
        let [(term, prog)] = &ts[..] else { return None };
        let n = s(&name).to_lowercase();
        let (p1, p2) = (s(prog).to_lowercase(), s(prog).to_lowercase().replace('-', " "));
        // its program's name, or a name with the program after it in brackets (boss（Claude Code）: jay 12/20 asked why
        // a tab says Claude Code)
        let tagged = |p: &str| n == p || [format!("（{p}）"), format!("({p})")].iter().any(|x| n.ends_with(x.as_str()));
        let auto = !name.is_empty() && name.iter().all(u8::is_ascii_digit) || (!prog.is_empty() && (tagged(&p1) || tagged(&p2)));
        if id.is_empty() || term.is_empty() || !auto {
            return None;
        }
        role(term).filter(|r| *r != name).map(|r| (id, r))
    }).collect()
}

/// (#492 action 115) [(layout file, mod)]: each mod a layout in <Herdr home>/layouts names (a block's content.mod, its name
/// before any inline props) with no mods/<mod>/main.js there. Once a mod a file
fn layout_mods_missing(home: &std::path::Path) -> Vec<(B, B)> {
    let mut v = Vec::new();
    let mut fs: Vec<_> = crate::nf::read_dir(home.join("layouts")).into_iter().flatten().flatten().collect();
    fs.sort_by_key(|e| e.file_name());
    for e in fs {
        let f = e.file_name().into_encoded_bytes();
        if !f.ends_with(b".json") {
            continue;
        }
        let Ok(j) = crate::nf::read(e.path()) else { continue };
        let mut seen: Vec<B> = Vec::new();
        for (k, val) in crate::sh::leaves(&j) {
            if k.len() < 2 || k[k.len() - 2] != b"content" || k[k.len() - 1] != b"mod" {
                continue;
            }
            let m: B = val.iter().copied().filter(|&c| c != b'"').take_while(|&c| c != b'{' && c != b'\\').collect();
            if m.is_empty() || !m.iter().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(c)) || m.starts_with(b".") || seen.contains(&m) {
                continue;
            }
            seen.push(m.clone());
            if !home.join("mods").join(p(&m)).join("main.js").exists() {
                v.push((f.clone(), m));
            }
        }
    }
    v
}

/// a notes/stuck marker whose question was put (its second line): the question may live on another machine
fn asked(raw: &[u8]) -> bool {
    raw.split(|&c| c == b'\n').nth(1) == Some(b"asked")
}

/// the question for jay that cell A (agent G, folder C) stops at a prompt (MID: a permission mid-talk, else its first prompt)
/// MN minutes: id ID; where it went is said. true: put
fn ask_stuck(r: &mut Run, id: &[u8], a: &[u8], g: &[u8], c: &[u8], mid: bool, mn: i64) -> bool {
    let cq: &[u8] = if c.is_empty() { b"?" } else { c };
    let mn = bb!(n(mn));
    let Some(t) = (if mid {
        fits(vec![bb!("要你按：", a, " 的 ", g, " 停在權限提示 ", mn, " 分鐘，做到一半在等你允許（", cq, "）"), bb!("要你按：", a, " 的 ", g, " 停在權限提示 ", mn, " 分鐘"), bb!("要你按：", a, " 停在權限提示")])
    } else {
        fits(vec![bb!("要你按：", a, " 的 ", g, " 開起來就停在第一個提示，多半是「信任這個資料夾嗎」（", cq, "）"), bb!("要你按：", a, " 的 ", g, " 停在第一個提示（多半是信任資料夾）"), bb!("要你按：", a, " 停在第一個提示")])
    }) else { return false };
    let at = bb!("hc attach ", a);
    let (why, pick): (&str, &str) = if mid {
        ("只有站長能決定允不允許", "看畫面決定允許或拒絕（拒絕了那格會改做別的）")
    } else {
        ("只有站長能按信任提示", "看畫面選 Yes（不該信任就選 No 或關掉那格）")
    };
    let args: Vec<&[u8]> = vec![b"pending", b"add", b"--keep", b"--id", id, &t, b"--no-task", "一格停在提示，不屬於哪張卡".as_bytes(), b"--by-hand", why.as_bytes(), b"--step", "在任一個終端機貼上這行，接到那一格".as_bytes(), b"--copy", &at, b"--step", pick.as_bytes(), b"--step", "按 Ctrl+\\ 離開，回到原本的終端機；那格動了這題會自己收掉".as_bytes(), b"--then", "那格會接著做，這題自己收掉".as_bytes()];
    if r.kit_sub(&args, &[("QUIET", b"1")], false, true) != 0 {
        r.warn(bb!("沒掛成 ", id, " 的題（", a, " 停在提示）"));
        return false;
    }
    true
}

/// the question's id for cell A stopped at a prompt (MID: a permission mid-talk)
fn stuck_id(a: &[u8], mid: bool) -> B {
    bb!(if mid { "prompt-" } else { "stuck-" }, a.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._\n-".contains(&c) { c } else { b'-' }).collect::<B>())
}

/// (#633) kit office patrol --stuck-hook: Claude's Notification hook (permission_prompt): KIT_PROMPT_MIN minutes on (in the
/// background), the question if the cell still waits there, not at the cards' patrol 10-20 minutes on. --stuck-at TAB: that
/// look. The patrol's start_stuck stays: a hook that did not come, the first prompt (no hook there), another tool's cells
pub(crate) fn stuck_main(sh: &Sh, at: Option<&[u8]>) -> i32 {
    let tab = match at {
        Some(t) => t.to_vec(),
        None => {
            let _ = stdin_all(); // (the hook's input: what it says is not needed, the tab is this one)
            let t = [env("HC_TERMINAL_ID"), env("KIT_TAB")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
            if t.contains(&b'/') || crate::agents::tab_bad(&t).is_some() || crate::sh::is_root() {
                put(false, b"{}\n");
                return 0;
            }
            let min = num_env("KIT_PROMPT_MIN", 10);
            if min > 0 {
                if let Ok(me) = std::env::current_exe() {
                    #[cfg(unix)]
                    {
                        let mut c = std::process::Command::new(&me);
                        c.args(["office", "patrol", "--stuck-at"]).arg(p(&t)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                        std::os::unix::process::CommandExt::process_group(&mut c, 0); // (Claude neither waits for it nor ends it)
                        let _ = c.spawn();
                    }
                    #[cfg(windows)]
                    crate::os::spawn_detached(&me, &format!("office patrol --stuck-at {}", s(&t)));
                }
                put(false, b"{}\n");
                return 0;
            }
            t
        }
    };
    if crate::agents::tab_bad(&tab).is_some() {
        return 1;
    }
    let min = num_env("KIT_PROMPT_MIN", 10);
    let after = std::time::Duration::from_secs(min as u64 * 60);
    let said = at.is_some() && said_blocked(sh, &tab);
    if said {
        if !still_asks(sh, &tab, Some(after)) {
            return 0;
        }
    } else if at.is_some() {
        std::thread::sleep(after);
    }
    ask_at(sh, &tab, min);
    if said {
        still_asks(sh, &tab, None);
    }
    if at.is_none() {
        put(false, b"{}\n");
    }
    0
}

/// (#955) Windows' own ConPTY keeps Claude's question to the terminal (OSC 7501) from Herdr, so Claude never says it waits:
/// the terminal stays at working and nobody is told. A question on its screen while Herdr has it working: blocked said for it
fn said_blocked(sh: &Sh, tab: &[u8]) -> bool {
    crate::relaunch::state_of(sh, tab).is_some_and(|s| s == b"working") && crate::relaunch::asks_now(sh, tab) && sh.hc(&[b"report", b"blocked", b"--app", b"claude-code"]).0
}

/// after said_blocked: true, the question still stands there after FOR (None: never); gone, working said again, as before it.
/// Allowed or refused with Esc: no hook of Claude's runs then, and a cell left at blocked gets no message at all (t1h)
fn still_asks(sh: &Sh, tab: &[u8], for_: Option<std::time::Duration>) -> bool {
    let (t0, mut gone, mut lost) = (std::time::Instant::now(), 0, 0);
    while for_.is_none_or(|d| t0.elapsed() < d) {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let Some(st) = crate::relaunch::state_of(sh, tab) else {
            // (the terminal ended; or hc gave nothing while Herdr's core restarts: given up at once, the cell stays at blocked)
            lost += 1;
            if lost == 5 {
                return false;
            }
            continue;
        };
        lost = 0;
        if st != b"blocked" {
            return false; // (said since: the next prompt, the turn's end)
        }
        gone = if crate::relaunch::asks_now(sh, tab) { 0 } else { gone + 1 };
        if gone == 2 {
            sh.hc(&[b"report", b"working", b"--app", b"claude-code"]);
            return false;
        }
    }
    true
}

/// stuck_main's look: tab TAB still at its prompt MIN minutes on, the question about it
fn ask_at(sh: &Sh, tab: &[u8], min: i64) {
    let mut r = Run::new(sh, true, false);
    let _ = r.here_tab();
    if !r.hc_here() {
        return;
    }
    let ls = crate::office::hc_ls();
    let Some(f) = lines(&ls).map(|l| l.split(|&c| c == US).collect::<Vec<&[u8]>>()).find(|f| fd(f, 0) == tab) else { return };
    if fd(&f, 2) != b"live" || fd(&f, 3) != b"blocked" || crate::relaunch::menu_up(r.sh, tab) {
        return;
    }
    // named as start_stuck names it, <this machine>/<tab> on every machine, the cards' one too (#492 action 142, t1h): one
    // question whichever asks first, closed once it moves on
    let m = sh.this_machine();
    let a = if m.is_empty() { tab.to_vec() } else { bb!(m, "/", tab) };
    let id = stuck_id(&a, true);
    // (t1h) already asked (the patrol's or an earlier hook's): not again, no second notice
    if !r.pd.join(s(&id)).is_file() && ask_stuck(&mut r, &id, &a, fd(&f, 1), fd(&f, 6), true, min) {
        // (the patrol's marker: asked, so it is closed from here once the cell moves on, wherever the question lives)
        let d = r.sh.conf.join("notes/stuck");
        if crate::nf::create_dir_all(&d).is_ok() {
            let _ = crate::nf::write(d.join(s(&id)), bb!(n(r.sh.now() - min * 60), "\nasked\n"));
        }
    }
}

/// start_stuck: an agent stopped at its first prompt STUCK_MIN minutes: a question for jay saying where; gone when it moves on
fn start_stuck(r: &mut Run, ls: &[u8]) -> i32 {
    if !r.hc_here() {
        return 0;
    }
    let d = r.sh.conf.join("notes/stuck");
    let now = r.sh.now();
    if crate::nf::create_dir_all(&d).is_err() {
        return 0;
    }
    let mut all = B::new();
    for l in lines(ls) {
        let f: Vec<&[u8]> = l.split(|&c| c == US).collect();
        if fd(&f, 2) == b"live" && fd(&f, 3) == b"blocked" && Llm::of_app(fd(&f, 1)).is_some() {
            all.extend_from_slice(&bb!(fd(&f, 0), "\t", fd(&f, 1), "\t", fd(&f, 5), "\t", fd(&f, 6), "\t", awk::fmt(awk::num(fd(&f, 4))), "\n"));
        }
    }
    if crate::nf::write(d.join(".all"), &all).is_err() {
        return 0;
    }
    let mut nw = B::new();
    let m = r.sh.this_machine();
    for l in lines(&all) {
        let f: Vec<&[u8]> = l.splitn(5, |&c| c == b'\t').collect();
        // (#589 12/18) a prompt mid-talk (a permission to allow) too, after KIT_PROMPT_MIN: t6q5 waited 5 hours on one nobody saw
        // (#939) Claude's menu at its usage limit is no permission to allow: nobody has to press there (usage, the account switch)
        if app_does(fd(&f, 1), Llm::screen_known) && crate::relaunch::menu_up(r.sh, fd(&f, 0)) {
            continue;
        }
        let k = if fd(&f, 4) == b"0" || msg_trust(&r.sh.hc(&[b"get", fd(&f, 0), b"--json"]).1) { "t" } else { "p" };
        // (#492 action 142) a cell here by its machine too (home/t2, not t2): the machine's own patrol and another's that lists it
        // ask one question (prompt-home-t2), and hc attach there reaches it from any machine
        let a = if fd(&f, 0).contains(&b'/') || fd(&f, 0).is_empty() { fd(&f, 0).to_vec() } else { bb!(m, "/", fd(&f, 0)) };
        nw.extend_from_slice(&bb!(a, "\t", fd(&f, 1), "\t", fd(&f, 2), "\t", fd(&f, 3), "\t", k, "\n"));
    }
    let _ = crate::nf::write(d.join(".now"), &nw);
    let (smin, pmin) = (num_env("KIT_STUCK_MIN", 3), num_env("KIT_PROMPT_MIN", 10));
    let idof = |l: &[u8]| -> B {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        stuck_id(fd(&f, 0), fd(&f, 4) == b"p")
    };
    for l in lines(&nw) {
        let f: Vec<&[u8]> = l.splitn(5, |&c| c == b'\t').collect();
        let (a, g, c, mid) = (fd(&f, 0), fd(&f, 1), fd(&f, 3), fd(&f, 4) == b"p");
        if a.is_empty() {
            continue;
        }
        let id = idof(l);
        let fp = d.join(s(&id));
        if !fp.is_file() {
            let _ = crate::nf::write(&fp, bb!(n(now), "\n"));
            continue;
        }
        let raw = crate::nf::read(&fp).unwrap_or_default();
        let t = raw.split(|&c| c == b'\n').next().unwrap_or_default();
        let t = if digits(t) { n10(t) } else { now };
        if now - t < if mid { pmin } else { smin } * 60 || asked(&raw) || r.pd.join(s(&id)).is_file() {
            continue;
        }
        if ask_stuck(r, &id, a, g, c, mid, (now - t) / 60) {
            let _ = crate::nf::write(&fp, bb!(n(t), "\nasked\n"));
        }
    }
    let keep: Vec<B> = lines(&nw).map(idof).collect();
    // (#633) and the questions with no file here: a hook asked them before this patrol saw the cell
    let ours = |x: &B| x.starts_with(b"stuck-") || x.starts_with(b"prompt-");
    let mut names: Vec<B> = crate::nf::read_dir(&d).map(|it| it.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(ours).collect()).unwrap_or_default();
    names.extend(crate::nf::read_dir(&r.pd).map(|it| it.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().into_encoded_bytes()).filter(ours).collect::<Vec<B>>()).unwrap_or_default());
    names.sort();
    names.dedup();
    for id in names {
        let fp = d.join(s(&id));
        if keep.contains(&id) {
            continue;
        }
        let was = asked(&crate::nf::read(&fp).unwrap_or_default());
        let _ = crate::nf::remove_file(&fp);
        // (#492 12/18) asked from another machine, the question is kept on the cards' one (pending done goes there), not in
        // r.pd: home's prompt-t2 stayed 2 hours after t2 moved on
        if was || r.pd.join(s(&id)).is_file() {
            r.kit_sub(&[b"pending", b"done", &id], &[("QUIET", b"1")], false, true);
        }
    }
    0
}

/// (#492 12/19) a cell at its prompt whose Claude still says working (a shell of its own still running: home/t2 waited on a
/// deploy in a background shell 4 hours) gets no message: hc holds them while it works (39 there, the cards' and the CI's). Held
/// over KIT_HELD_MIN minutes (a cell saying no shell: working twice that without a break): a question for jay to type one line
/// there (no agent can: a root cell refuses them); gone once they went in
fn held_stuck(r: &mut Run, ls: &[u8]) -> i32 {
    if !r.hc_here() {
        return 0;
    }
    let d = r.sh.conf.join("notes/stuck");
    if crate::nf::create_dir_all(&d).is_err() {
        return 0;
    }
    let min = num_env("KIT_HELD_MIN", 60);
    let m = r.sh.this_machine();
    let mut keep: Vec<B> = Vec::new();
    for l in lines(ls) {
        let f: Vec<&[u8]> = l.split(|&c| c == US).collect();
        let t = fd(&f, 0);
        // (every machine's: this patrol is the cards' machine's, --here skips it)
        // (done or idle with messages held: hc should have let them in; held anyway: it cannot type there, home/t2 under
        // root-claude attach 12/19, 35 held 9 hours)
        let working = fd(&f, 3) == b"working";
        if !t.is_empty() && fd(&f, 2) == b"live" && fd(&f, 1).is_empty() && fd(&f, 3).is_empty() {
            shell_held(r, t, min);
            continue;
        }
        if !t.is_empty() && fd(&f, 2) == b"live" && fd(&f, 3) == b"blocked" && app_does(fd(&f, 1), Llm::screen_known) {
            keep.extend(menu_held(r, t, min));
            continue;
        }
        if t.is_empty() || fd(&f, 2) != b"live" || !working && !matches!(fd(&f, 3), b"done" | b"idle") {
            continue;
        }
        let (ok, g, _) = r.sh.hc(&[b"get", t, b"--json"]);
        if !ok {
            continue;
        }
        let lv = crate::sh::leaves(&g);
        let get = |k: &[u8]| lv.iter().find(|(p, _)| p.join(&b'\t') == k).map(|(_, v)| crate::office::unq(v)).unwrap_or_default();
        let (old, msg, sms) = (get(b"held\toldest_s"), get(b"status\tmsg"), get(b"status_ms"));
        // (a shell of its own running; or, none said, working this long without a break: home/t2 12/19, under root-claude
        // attach, said working 6 hours with no msg, its messages held 8; a turn that long is stuck too)
        let shell = index_of(&msg, b"still running").is_some();
        let busy = if digits(&sms) { r.sh.now() - n10(&sms) / 1000 } else { 0 };
        // (#492 12/20: root's cell under sudo root-claude, at work all evening off its cards) root's, and a turn of it
        // began or ended since the oldest was held (at its prompt with a shell of its own running too): hc keeps other cells' words out of a root program by design, nothing for jay to
        // type. Root's only: any other cell stuck so got its messages while at work, and is just what is looked for here
        if digits(&sms) && digits(&old) && busy < n10(&old) && r.sh.root_cell(t) {
            continue;
        }
        if !digits(&old) || n10(&old) < min * 60 || working && !shell && busy < 2 * min * 60 {
            continue;
        }
        let a = if m.is_empty() || t.contains(&b'/') { t.to_vec() } else { bb!(m, "/", t) };
        let name: B = a.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'-' }).collect();
        // (#492 12/20) a long turn whose screen moves (its digits aside: the timer runs in a hung one too) is working, not
        // stuck: a Mac cell worked 2 hours on #778, its 64 card notices waiting for the turn's end, and jay was asked to type
        // there (a line typed into a working Claude only waits too). Asked once the screen stood KIT_HELD_STILL_MIN minutes
        if working && !shell {
            let sc: B = r.sh.hc(&[b"read", t]).1.into_iter().filter(|c| !c.is_ascii_digit()).collect();
            let h = crate::sha::hash16(&sc);
            let sf = d.join(s(&bb!("still-", name)));
            let prev = crate::nf::read(&sf).unwrap_or_default();
            let mut pl = lines(&prev);
            let since = match (pl.next(), pl.next()) {
                (Some(x), Some(t0)) if x == h.as_bytes() && digits(t0) => n10(t0),
                _ => {
                    let _ = crate::nf::write(&sf, bb!(h, "\n", n(r.sh.now()), "\n"));
                    continue;
                }
            };
            if r.sh.now() - since < num_env("KIT_HELD_STILL_MIN", 30) * 60 {
                continue;
            }
        }
        let id = bb!("held-", name);
        keep.push(id.clone());
        let fp = d.join(s(&id));
        if fp.is_file() || r.pd.join(s(&id)).is_file() {
            continue;
        }
        // (a start time, not how many or how long: the question is asked once and those would go stale)
        let since = crate::sh::date_at(r.sh.now() - n10(&old), "+%H:%M").map(|v| v.into_bytes()).unwrap_or_default();
        let why: &[u8] = if shell {
            " 停在輸入框，但它還有 shell 在跑，Herdr 當它在忙".as_bytes()
        } else if working {
            " 一直報在忙".as_bytes()
        } else {
            " 停在輸入框，Herdr 卻打不進去".as_bytes()
        };
        let Some(q) = fits(vec![bb!("要你打一句：", a, why, "，別格的訊息從 ", since, " 起送不進去"), bb!("要你打一句：", a, " 的訊息從 ", since, " 起送不進去"), bb!("要你打一句：", a, " 收不到訊息")]) else { continue };
        let w = fd(&f, 5);
        let open = if w.is_empty() { bb!("在任一個終端機貼上 hc attach ", a, "，接到那一格") } else { bb!("在 Herdr 點開「", w, "」那一格（", a, "）") };
        let args: Vec<&[u8]> = vec![b"pending", b"add", b"--keep", b"--id", &id, &q, b"--no-task", "一格收不到訊息，不屬於哪張卡".as_bytes(), b"--by-hand", "別格的訊息正是被扣住的那些（root 的格也不讓別格打字）".as_bytes(), b"--step", &open, b"--step", "打「看卡上給你的最新行動」按 Enter".as_bytes(), b"--then", "扣住的訊息跟著送進去，它接著做；這題自己收掉".as_bytes()];
        if r.kit_sub(&args, &[("QUIET", b"1")], false, true) != 0 {
            r.warn(bb!("沒掛成 ", id, " 的題（", a, " 的訊息扣住了）"));
            continue;
        }
        let _ = crate::nf::write(&fp, bb!(n(r.sh.now()), "\nasked\n"));
    }
    // (gone: the messages went in, or the cell moved on)
    let names: Vec<B> = crate::nf::read_dir(&d).map(|it| it.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| x.starts_with(b"held-") || x.starts_with(b"menu-")).collect()).unwrap_or_default();
    for id in names {
        if !keep.contains(&id) {
            let _ = crate::nf::remove_file(d.join(s(&id)));
            if id.starts_with(b"menu-") {
                continue; // (said on the channel, no question of jay's)
            }
            r.kit_sub(&[b"pending", b"done", &id], &[("QUIET", b"1")], false, true);
        }
    }
    0
}

/// (#693 12/26: 40 messages held over 2 hours by Claude's plugin menu, unseen under words in the box; jay asked to allow what was
/// no permission) tab T blocked, its messages held over MIN minutes, no permission or trust question on its screen (jay's, asked
/// already): said once to the channel, an agent can look. -> its mark while it is so
fn menu_held(r: &mut Run, t: &[u8], min: i64) -> Option<B> {
    let lv = crate::sh::leaves(&r.sh.hc(&[b"get", t, b"--json"]).1);
    let old = lv.iter().find(|(p, _)| p.join(&b'\t') == b"held\toldest_s").map(|(_, v)| crate::office::unq(v)).unwrap_or_default();
    if !digits(&old) || n10(&old) < min * 60 || crate::relaunch::menu_up(r.sh, t) || crate::relaunch::asks_leave(r.sh, t) {
        return None;
    }
    let m = r.sh.this_machine();
    let a = if m.is_empty() || t.contains(&b'/') { t.to_vec() } else { bb!(m, "/", t) };
    let id = bb!("menu-", a.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'-' }).collect::<B>());
    let mk = r.sh.conf.join("notes/stuck").join(s(&id));
    if !mk.is_file() {
        let since = crate::sh::date_at(r.sh.now() - n10(&old), "+%H:%M").map(|v| v.into_bytes()).unwrap_or_default();
        let w = bb!(a, " 停在畫面上的選單（不是權限詢問），別格的訊息從 ", since, " 起送不進去。用 hc read ", a, " 看停在哪；輸入框有字的話，選單可能被那些字蓋住");
        if r.kit_sub(&[b"office", b"say", &w, b"--tab", &a], &[("QUIET", b"1")], false, true) != 0 {
            return None;
        }
        let _ = crate::nf::write(&mk, bb!(n(r.sh.now()), "\n"));
    }
    Some(id)
}

/// (#492 12/20: home/t2's agent went on in another tab, 11 messages for it sat a day in front of a bash, nobody knew) tab T is a
/// shell now: the cards' messages held for it over MIN minutes taken out of its queue, said on each card, the cell that took the
/// card told. Seen so by two patrols in a row (half an hour at most between): an agent being restarted is a shell a few seconds
fn shell_held(r: &mut Run, t: &[u8], min: i64) {
    let (ok, g, _) = r.sh.hc(&[b"get", t, b"--json"]);
    if !ok || !r.sh.hc_has("unqueue", "") {
        return;
    }
    let lv = crate::sh::leaves(&g);
    let get = |k: &[u8]| lv.iter().find(|(p, _)| p.join(&b'\t') == k).map(|(_, v)| crate::office::unq(v)).unwrap_or_default();
    let old = get(b"held\toldest_s");
    if !digits(&old) || n10(&old) < min * 60 || !crate::relaunch::shell(&crate::relaunch::front(&lv)) {
        return;
    }
    let name: B = t.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'-' }).collect();
    let mk = r.sh.conf.join("notes/stuck").join(s(&bb!("shell-", name)));
    let was = crate::nf::read(&mk).map(|d| n10(d.trim_ascii())).unwrap_or(0);
    if !(0..1800).contains(&(r.sh.now() - was)) {
        let _ = crate::nf::write(&mk, bb!(n(r.sh.now()), "\n"));
        return;
    }
    let _ = crate::nf::remove_file(&mk);
    let mut by: std::collections::BTreeMap<i64, Vec<(B, B)>> = Default::default();
    for i in 1..1000 {
        let k = get(&bb!("queued\t", n(i), "\tkey"));
        if k.is_empty() {
            break;
        }
        let Some(c) = k.strip_prefix(b"task:").and_then(|x| x.split(|&c| c == b':').next()).filter(|c| digits(c)) else { continue };
        by.entry(n10(c)).or_default().push((k.clone(), get(&bb!("queued\t", n(i), "\ttext"))));
    }
    let m = r.sh.this_machine();
    let a = if m.is_empty() || t.contains(&b'/') { t.to_vec() } else { bb!(m, "/", t) };
    for (c, v) in by {
        let c = n(c);
        if !r.td.join(format!("{}.tsv", s(&c))).is_file() {
            continue;
        }
        for (k, _) in &v {
            r.sh.hc_code(&[b"unqueue", t, b"--key", k]);
        }
        let l: Vec<B> = v.iter().take(5).map(|x| String::from_utf8_lossy(&x.1).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect::<String>().into_bytes()).collect();
        let w = bb!("巡邏：", a, " 現在是一般 shell，這 ", n(v.len()), " 則沒送到，已從它的佇列拿掉：", l.join("｜".as_bytes()), if v.len() > 5 { "…" } else { "" }, "。還要做的請改派給現在管的格");
        r.on_card(&c);
        let _ = r.add(b"notice", &w, b"", Some((b"", b"")), b"");
        if let Some(to) = card_on(r, &c).first().and_then(|x| r.sh.agent_tab(x)).filter(|x| x != t) {
            r.sh.tell_tier("digest", &to, &bb!("[#", c, "] ", w), Some(&bb!("task:", c, ":unsent")), None);
        }
        r.say(bb!("任務 #", c, "：", a, " 是一般 shell，", n(v.len()), " 則沒送到"));
    }
}

/// start_limit: agents whose Claude says its usage limit is hit: one question listing them, asked again when the list changes
fn start_limit(r: &mut Run, ls: &[u8]) -> i32 {
    if !r.hc_here() {
        return 0;
    }
    let d = r.sh.conf.join("notes/stuck");
    if crate::nf::create_dir_all(&d).is_err() {
        return 0;
    }
    let (mut l, mut rs) = (B::new(), B::new());
    for x in lines(ls) {
        let f: Vec<&[u8]> = x.split(|&c| c == US).collect();
        let a = fd(&f, 0);
        if a.is_empty() || !a.iter().all(|&c| c.is_ascii_alphanumeric() || b"._/-".contains(&c)) || fd(&f, 2) != b"live" || fd(&f, 3) != b"error" {
            continue;
        }
        let g = r.sh.hc(&[b"get", a, b"--json"]).1;
        // (#633) kit moves these to an account with room by itself: no question. Another machine's cells: its own patrol asks,
        // but a Windows one's (its kit has no rotation yet) still here
        let far = a.contains(&b'/');
        if (!far && crate::claude_token::switches(r.sh, a)) || (far && index_of(&g, br#":\\"#).is_none()) {
            continue;
        }
        let m = msg_of(&g);
        // (#492: 「Autocompact is thrashing: the context refilled to the limit」 is no usage limit; those all say when it resets)
        if (index_of(&m, b"limit").is_some() || index_of(&m, b"Limit").is_some()) && (index_of(&m, b"reset").is_some() || index_of(&m, b"Reset").is_some()) {
            if !l.is_empty() {
                l.extend_from_slice("、".as_bytes());
            }
            l.extend_from_slice(a);
            if rs.is_empty() {
                if let Some(p) = (0..m.len()).rev().find(|&i| m[i..].starts_with(b"resets")) {
                    let v = &m[p + 6..];
                    rs = v[v.iter().position(|&c| c != b' ').unwrap_or(v.len())..].to_vec();
                }
            }
        }
    }
    let lf = d.join("limit");
    let old = crate::nf::read(&lf).unwrap_or_default();
    let mut o: &[u8] = &old;
    while o.last() == Some(&b'\n') {
        o = &o[..o.len() - 1];
    }
    if l == o {
        return 0;
    }
    let _ = crate::nf::write(&lf, &l);
    if r.pd.join("limit").is_file() {
        r.kit_sub(&[b"pending", b"done", b"limit"], &[("QUIET", b"1")], false, true);
    }
    if l.is_empty() {
        return 0;
    }
    let first = index_of(&l, "、".as_bytes()).map(|i| l[..i].to_vec()).unwrap_or_else(|| l.clone());
    let rq: B = if rs.is_empty() { "恢復時間看那格".as_bytes().to_vec() } else { rs.clone() };
    let Some(t) = fits(vec![bb!("要你知道：", l, " 的 Claude 用完額度停了（", rq, "）"), bb!("要你知道：", l, " 的 Claude 用完額度停了"), bb!("要你知道：有格的 Claude 用完額度停了（", first, " 等）")]) else { return 0 };
    let args: Vec<&[u8]> = vec![b"pending", b"add", b"--keep", b"--id", b"limit", &t, b"--no-task", "Claude 額度用完，不屬於哪張卡".as_bytes(), b"--by-hand", "換帳號登入只能站長做".as_bytes(), b"--step", "這些格 kit 換不了帳號（root 的、不是 kit 開的、Windows 的，或三份都滿了）。要它們馬上接著做：在那台任一格的 Claude 打 /login 換帳號（同一台的格共用登入）".as_bytes(), b"--step", "回到停住的格打「繼續」；有跳出選項框的，選不花錢的那個".as_bytes(), b"--step", "不換也行：時間到它們自己能再動，這題會自己收掉".as_bytes(), b"--then", "停住的格接著做；不換的話額度恢復後它們自己動".as_bytes()];
    if r.kit_sub(&args, &[("QUIET", b"1")], false, true) != 0 {
        r.warn(bb!("沒掛成 limit 的題（", l, " 用完額度）"));
    }
    0
}

/// (#348) the screen (hc read) of an agent stopped at Claude's usage limit ("You've hit your weekly limit · resets 2am (UTC)",
/// "Usage limit reached · limit resets 10am", "⚠ Usage limit reached", the menu "Stop and wait for limit to reset"): the words of
/// its reset ("2am (UTC)"; none: empty); None: no such words, or Claude said something (⏺, on Windows ●; not its "● high ·
/// /effort") after them
fn limit_screen(t: &[u8]) -> Option<B> {
    let ls: Vec<&[u8]> = lines(t).collect();
    let hit = |l: &[u8]| {
        let l = l.to_ascii_lowercase();
        index_of(&l, b"limit reached").is_some() || (index_of(&l, b"hit your").is_some() && index_of(&l, b"limit").is_some()) || index_of(&l, b"wait for limit to reset").is_some()
    };
    let i = ls.iter().rposition(|l| hit(l))?;
    let lead = |l: &[u8]| l[l.iter().position(|&c| c != b' ').unwrap_or(l.len())..].to_vec();
    if ls[i + 1..].iter().any(|l| { let l = lead(l); l.starts_with("⏺".as_bytes()) || l.starts_with("● ".as_bytes()) && index_of(&l, b"/effort").is_none() }) {
        return None;
    }
    // its reset: the last "resets ..." from a few lines above it (the menu's words come after the limit's)
    for l in ls[i.saturating_sub(6)..].iter().rev() {
        if let Some(p) = (0..l.len()).rev().find(|&k| l[k..].starts_with(b"resets ")) {
            let v = &l[p + 7..];
            let e = [&"·".as_bytes()[..], "│".as_bytes()].iter().filter_map(|x| index_of(v, x)).min().unwrap_or(v.len());
            return Some(v[..e].trim_ascii().to_vec());
        }
    }
    Some(B::new())
}

/// (#648) Claude's background list (agents view, its input "describe a task for a new session")

/// (#648) one card per tab at its usage limit, naming the cards it holds up (their actions not nudged one by one, no cause hunt),
/// done once the tab is no longer at it. notes/stuck/limit-cards "tab TAB card": the list `kit task act --agent` warns of
/// (暫停派工), written only here
fn limit_cards(r: &mut Run, held: &[(B, Vec<B>)]) {
    let f = r.sh.conf.join("notes/stuck/limit-cards");
    let old = crate::nf::read(&f).unwrap_or_default();
    let mut nw = B::new();
    for l in lines(&old) {
        let (t, c) = match l.iter().position(|&c| c == b'\t') { Some(i) => (&l[..i], &l[i + 1..]), None => continue };
        if held.iter().any(|x| x.0 == t) {
            nw.extend_from_slice(&bb!(t, "\t", c, "\n"));
        } else if r.kit_sub(&[b"task", b"done", c, "額度回來就自己收，不用改".as_bytes(), b"--proof", &bb!("巡邏：", t, " 不在 Claude 用量上限了，派工照常")], &[("QUIET", b"1"), ("KIT_AUTODONE", b"1")], false, true) != 0 {
            nw.extend_from_slice(&bb!(t, "\t", c, "\n")); // (not closed: tried again next round)
        }
    }
    for (t, ids) in held {
        if lines(&nw).any(|l| l.split(|&c| c == b'\t').next() == Some(&t[..])) {
            continue;
        }
        let cs = ids.iter().map(|c| bb!("#", c)).collect::<Vec<_>>().join(&b' ');
        if r.task_make(&bb!(t, " 限流：停在 Claude 用量上限，", cs, " 的行動等它（暫停派工）"), b"").is_err() {
            continue;
        }
        let _ = r.notice(&bb!("巡邏：", t, " 停在 Claude 用量上限，", cs, " 的行動不再一張張催、不開根因卡；換到有額度的帳號或額度回來後，巡邏自己收這張"), b"");
        nw.extend_from_slice(&bb!(t, "\t", r.tn, "\n"));
        r.say(bb!("開了任務 #", r.tn, "：", t, " 限流（", cs, "）"));
    }
    if nw != old && crate::nf::create_dir_all(f.parent().unwrap()).is_ok() {
        let _ = crate::nf::write(&f, &nw);
    }
}

/// (#348) "2am (UTC)", "10:30pm (Asia/Taipei)", "10am" (no zone: here's): the first such time at or after SINCE; None: no time in it
/// a day in it (Dec 13, 2pm): that day (#516); shortcut: a summer-time change between is not read
fn reset_at(rt: &[u8], since: i64) -> Option<i64> {
    let lo = rt.to_ascii_lowercase();
    let mut hm = None;
    let mut i = 0;
    while i < lo.len() && hm.is_none() {
        if !lo[i].is_ascii_digit() || (i > 0 && lo[i - 1].is_ascii_digit()) {
            i += 1;
            continue;
        }
        let j = i + lo[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        let (h, mut k, mut m) = (n10(&lo[i..j]), j, 0);
        if lo.get(k) == Some(&b':') && lo.len() >= k + 3 && lo[k + 1..k + 3].iter().all(u8::is_ascii_digit) {
            m = n10(&lo[k + 1..k + 3]);
            k += 3;
        }
        while lo.get(k) == Some(&b' ') {
            k += 1;
        }
        let ap = &lo[k.min(lo.len())..];
        if (ap.starts_with(b"am") || ap.starts_with(b"pm")) && (1..=12).contains(&h) && m < 60 {
            hm = Some((h % 12 + if ap[0] == b'p' { 12 } else { 0 }, m));
        }
        i = j;
    }
    let (h, m) = hm?;
    let z = rt.iter().position(|&c| c == b'(').and_then(|a| rt[a + 1..].iter().position(|&c| c == b')').map(|e| rt[a + 1..a + 1 + e].to_vec()));
    let off = tz_off(z.as_deref());
    // (#516) a day first ("Dec 16, 2pm": a weekly limit): that day, else the stall looked over at the next 2pm
    if let Some((mo, d)) = month_day(&lo) {
        let y = civil_year((since + off).div_euclid(86400));
        let at = |y: i64| days_from_civil(y, mo, d) * 86400 + h * 3600 + m * 60 - off;
        let t = at(y);
        return Some(if t < since - 180 * 86400 { at(y + 1) } else { t });
    }
    let mut t = (since + off).div_euclid(86400) * 86400 + h * 3600 + m * 60 - off;
    if t < since {
        t += 86400;
    }
    Some(t)
}

/// "dec 16, 2pm ..." (lower case): (12, 16); no month first: None
fn month_day(lo: &[u8]) -> Option<(i64, i64)> {
    const MON: [&[u8]; 12] = [b"jan ", b"feb ", b"mar ", b"apr ", b"may ", b"jun ", b"jul ", b"aug ", b"sep ", b"oct ", b"nov ", b"dec "];
    let mo = MON.iter().position(|x| lo.starts_with(x))?;
    let r = &lo[4..];
    let n = r.iter().take_while(|c| c.is_ascii_digit()).count();
    let d = n10(&r[..n]);
    ((1..=2).contains(&n) && (1..=31).contains(&d)).then_some((mo as i64 + 1, d))
}

/// days since 1970-01-01 of Y-M-D (proleptic Gregorian)
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146097 + (yoe * 365 + yoe / 4 - yoe / 100 + doy) - 719468
}

/// the year of a day since 1970-01-01
fn civil_year(z: i64) -> i64 {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    yoe + era * 400 + if mp >= 10 { 1 } else { 0 }
}

/// a zone's offset from UTC now, in seconds (date +%z with TZ=ZONE; none, or a zone date does not read: here's)
fn tz_off(z: Option<&[u8]>) -> i64 {
    let z = z.filter(|z| !z.is_empty() && z.iter().all(|&c| c.is_ascii_alphanumeric() || b"_/+-".contains(&c)));
    if matches!(z, Some(b"UTC" | b"GMT")) {
        return 0;
    }
    // shortcut: Windows has no date or TZ database: a named zone is read as this machine's (Claude names its own machine's); read the name if another is ever seen
    #[cfg(windows)]
    return crate::os::utc_offset();
    #[cfg(unix)]
    {
        use crate::os::OsStrExt;
        let mut c = crate::sh::date_cmd();
        c.arg("+%z");
        if let Some(z) = z {
            c.env("TZ", std::ffi::OsStr::from_bytes(z));
        }
        let o = c.output().map(|o| o.stdout).unwrap_or_default();
        let o = o.trim_ascii();
        match o {
            [g @ (b'+' | b'-'), d @ ..] if d.len() == 4 && digits(d) => (n10(&d[..2]) * 3600 + n10(&d[2..]) * 60) * if *g == b'-' { -1 } else { 1 },
            _ if z.is_some() => tz_off(None),
            _ => 0,
        }
    }
}

/// the tabs and agents on card ID (take, from; off: no longer)
fn card_on(r: &Run, id: &[u8]) -> Vec<B> {
    let d = crate::nf::read(r.td.join(format!("{}.tsv", s(id)))).unwrap_or_default();
    let mut on: Vec<B> = Vec::new();
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let k = if fd(&f, 3).is_empty() { fd(&f, 2) } else { fd(&f, 3) };
        match fd(&f, 1) {
            b"take" | b"from" if !k.is_empty() && !on.iter().any(|x| x == k) => on.push(k.to_vec()),
            b"off" => on.retain(|x| x != k),
            _ => {}
        }
    }
    on
}

/// (#348) the agents stopped at Claude's usage limit (停擺：用量, not stuck): each one hc ls lists live and not working whose screen
/// (hc read) shows the limit (limit_screen), till the reset it names (none: 5 hours). notes/stuck/usage: "address TAB first seen TAB
/// turn TAB reset" of each screen still showing it (a new turn: a new limit, seen again). More than half the agents: the office
/// stalled: stall.now "from TAB until TAB agents", a notice (the phone, as kit pending's); over: stall.tsv's "from TAB to" (the
/// patrol does not count it, stall_wins), a notice, each agent told once to look at its cards. Its (address, reset) of each one;
/// and the agents whose screen shows Claude's which-account prompt (acct_screen): a question for jay each (acct_ask), taken back
/// when a screen read no longer shows it
fn usage(r: &mut Run, ls: &[u8]) -> (Vec<(B, B)>, Vec<B>) {
    if !r.hc_here() {
        return Default::default();
    }
    let now = r.sh.now();
    let mut ags: Vec<(B, B, B, B)> = Vec::new(); // (address, agent, status, turn)
    for x in lines(ls) {
        let f: Vec<&[u8]> = x.split(|&c| c == US).collect();
        let a = fd(&f, 0);
        if a.is_empty() || !a.iter().all(|&c| c.is_ascii_alphanumeric() || b"._/-".contains(&c)) || fd(&f, 2) != b"live" || Llm::of_app(fd(&f, 1)).is_none() {
            continue;
        }
        ags.push((a.to_vec(), fd(&f, 1).to_vec(), fd(&f, 3).to_vec(), fd(&f, 4).to_vec()));
    }
    let rd: Vec<&(B, B, B, B)> = ags.iter().filter(|x| app_does(&x.1, Llm::screen_known) && x.2 != b"working").collect();
    let scr = crate::office::hc_reads(r.sh, &rd.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
    let d = r.sh.conf.join("notes/stuck");
    let uf = d.join("usage");
    let old = crate::nf::read(&uf).unwrap_or_default();
    let (mut st, mut lim, mut until, mut acct) = (B::new(), Vec::new(), 0i64, Vec::new());
    for (i, x) in rd.iter().enumerate() {
        if let Some(sc) = scr.get(i).cloned().flatten() {
            let id = acct_id(r.sh, &x.0);
            let lg = login_screen(&sc);
            if lg || acct_screen(&sc) {
                if !r.pd.join(s(&id)).is_file() && !acct_ask(r, &x.0, lg) {
                    r.warn(bb!("沒掛成 ", id, " 的題（", x.0, " 停在換帳號的提示）"));
                }
                acct.push(x.0.clone());
                continue;
            }
            if r.pd.join(s(&id)).is_file() {
                r.kit_sub(&[b"pending", b"done", &id], &[("QUIET", b"1")], false, true);
            }
        }
        let was = lines(&old).map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).find(|f| fd(f, 0) == &x.0[..] && digits(fd(f, 1)));
        let (rt, first, turn) = match scr.get(i).cloned().flatten() {
            Some(sc) => {
                // (#648) Claude's background list (agents view) hides the limit line: in error there, taken as at its limit
                let Some(rt) = limit_screen(&sc).or_else(|| (x.2 == b"error" && crate::relaunch::agents_view(&String::from_utf8_lossy(&sc))).then(B::new)) else { continue };
                (rt, was.as_ref().filter(|f| fd(f, 2) == &x.3[..]).map_or(now, |f| n10(fd(f, 1))), x.3.clone())
            }
            // not read (its machine not reached): as the last patrol saw it
            None => {
                let Some(f) = was else { continue };
                (fd(&f, 3).to_vec(), n10(fd(&f, 1)), fd(&f, 2).to_vec())
            }
        };
        st.extend_from_slice(&bb!(x.0, "\t", n(first), "\t", turn, "\t", rt, "\n"));
        let u = reset_at(&rt, first).unwrap_or(first + 5 * 3600);
        if now < u {
            until = until.max(u);
            lim.push((x.0.clone(), rt));
        }
    }
    if st != old && (!st.is_empty() || uf.exists()) && crate::nf::create_dir_all(&d).is_ok() {
        let _ = crate::nf::write(&uf, &st);
    }
    // the office: stalled, or back (hc listing no agent: not known, as it was)
    if ags.is_empty() {
        return (lim, acct);
    }
    let (cf, hf) = (r.sh.conf.join("stall.now"), r.sh.conf.join("stall.tsv"));
    let cur = crate::nf::read(&cf).ok();
    let on = lim.len() * 2 > ags.len();
    let hm = |t: i64| crate::sh::date_at(t, "+%m/%d %H:%M").map(|v| v.into_bytes()).unwrap_or_else(|| n(t));
    let mach = r.sh.this_machine();
    if on && cur.is_none() {
        let cells = lim.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join("、".as_bytes());
        if crate::nf::write(&cf, bb!(n(now), "\t", n(until), "\t", cells, "\n")).is_err() {
            return (lim, acct);
        }
        let body = bb!(hm(now), " 起 ", n(lim.len()), "/", n(ags.len()), " 格停在 Claude 用量上限，預計 ", hm(until), " 恢復（", mach, " 看到）：", cells);
        r.notice_set("notice.kit-stall", &bb!("{\"id\": ", json_s(&bb!("stall@", n(now))), ", \"title\": ", json_s("辦公室停擺：Claude 用量用完".as_bytes()), ", \"body\": ", json_s(&ucut(&body, 160)), "}"), None);
        r.say(bb!("辦公室停擺：", body));
    } else if !on {
        let Some(c) = cur else { return (lim, acct) };
        let f: Vec<&[u8]> = lines(&c).next().unwrap_or(b"").split(|&c| c == b'\t').collect();
        let from = if digits(fd(&f, 0)) { fd(&f, 0).to_vec() } else { n(now) };
        // once a stall: its stall.tsv line first, then told
        let hist = crate::nf::read(&hf).unwrap_or_default();
        let told = lines(&hist).any(|l| l.starts_with(&bb!(from, "\t")));
        if !told {
            use std::io::Write as _;
            let ok = crate::nf::OpenOptions::new().append(true).create(true).open(&hf).and_then(|mut h| h.write_all(&bb!(from, "\t", n(now), "\n"))).is_ok();
            if !ok {
                return (lim, acct);
            }
        }
        let _ = crate::nf::remove_file(&cf);
        if told {
            return (lim, acct);
        }
        let mut sent = Vec::new();
        for x in &ags {
            if r.sh.tell_send(&x.0, "辦公室停擺（Claude 用量用完）恢復了：看任務板：kit task stopcheck，接著做手上的事".as_bytes(), Some(&bb!("stall:", from)), None) {
                sent.push(x.0.clone());
            }
        }
        let body = bb!(hm(n10(&from)), "～", hm(now), " 停擺，恢復了；叫 ", n(sent.len()), " 格看任務板（", mach, " 看到；停的是 ", fd(&f, 2), "）");
        r.notice_set("notice.kit-stall", &bb!("{\"id\": ", json_s(&bb!("back@", from)), ", \"title\": ", json_s("辦公室恢復：Claude 用量".as_bytes()), ", \"body\": ", json_s(&ucut(&body, 160)), "}"), None);
        r.say(bb!("辦公室恢復：", body));
    }
    (lim, acct)
}

/// (#601) kit claude-token: the cells on the current token at Claude's usage limit: the next token and those cells restarted
/// (claude_token::turn), or before that, the one in use near its limit by each slot's use asked every 5 minutes (watch); a token stored over 80 days: a question for jay (claude-token-N, once a token), taken back once it is
/// renewed or gone
fn tokens(r: &mut Run, lim: &[(B, B)]) {
    if let Some(m) = crate::claude_token::watch(r.sh) {
        r.say(m.into_bytes());
    }
    if let Some(m) = crate::claude_token::turn(r.sh, lim) {
        r.say(m.into_bytes());
    }
    #[cfg(unix)]
    root_down(r);
    if let Some(m) = crate::claude_token::pins(r.sh) {
        r.say(m.into_bytes());
    }
    crate::claude_token::keep_bg(r.sh);
    let (ask, gone) = crate::claude_token::old(r.sh);
    for (n, days) in ask {
        let id = format!("claude-token-{n}");
        let t = format!("要你換：Claude 第 {n} 份 token 存了 {days} 天，建議換新（token 一年到期，90 天換一次）");
        let st = format!("在任一格跑 kit claude-token setup --slot {n}，瀏覽器按同意");
        let args: Vec<&[u8]> = vec![b"pending", b"add", b"--keep", b"--id", id.as_bytes(), t.as_bytes(), b"--no-task", "kit 這台自己的事".as_bytes(), b"--by-hand", "瀏覽器按同意只能站長做".as_bytes(), b"--step", st.as_bytes(), b"--step", "到 claude.ai 的設定撤銷舊的那份".as_bytes(), b"--then", "換好後這題自己收掉".as_bytes()];
        if r.pd.join(&id).is_file() || r.kit_sub(&args, &[("QUIET", b"1")], false, true) == 0 {
            crate::claude_token::asked(r.sh, n);
        }
    }
    for n in gone {
        let id = format!("claude-token-{n}");
        if r.pd.join(&id).is_file() {
            r.kit_sub(&[b"pending", b"done", id.as_bytes()], &[("QUIET", b"1")], false, true);
        }
    }
}

/// (#1009, jay 12/24: "他額度過期了我都不知道") root's cell stopped KIT_STUCK_MIN minutes, on the machine that runs root-claude: at a
/// limit or a login refused (what root-claude wrote in state.json), a menu, an error, or its Claude gone: a question for jay
/// saying which, taken back once it moves on. Only read here: root-claude takes the next slot by itself, nothing of jay's may
/// press a key there. What stands on its screen is never put in the question. office.conf's root.back=<the setup's file> (another
/// program of his asks for his fingerprint and runs it, which opens the cell again in its place): the cell gone is asked here
/// only after 20 minutes, and names that question. A cell left with a shell is not gone: nothing else asks for it, so it stays here
#[cfg(unix)]
fn root_down(r: &mut Run) {
    let at = |k: &str, d: &str| if env(k).is_empty() { d.to_string() } else { s(&env(k)).to_string() };
    if !std::path::Path::new(&at("KIT_ROOT_CLAUDE", "/usr/local/sbin/root-claude")).is_file() || !r.hc_here() {
        return;
    }
    let d = r.sh.conf.join("notes/stuck");
    if crate::nf::create_dir_all(&d).is_err() {
        return;
    }
    let js = crate::nf::read(at("KIT_ROOT_STATE", "/run/root-claude/state.json")).unwrap_or_default();
    let j = |k: &[u8]| {
        let v = crate::hook::json_at(&js, &[k]);
        if v.starts_with(b"\"") { crate::hook::json_unq(&v) } else { v }
    };
    let now = r.sh.now();
    let mut keep: Vec<B> = Vec::new();
    for a in r.sh.root_tabs() {
        let (ok, g, e) = r.sh.hc(&[b"get", &a, b"--json"]);
        // (no such terminal, after a restart that didn't open it again: gone as well. Not reached, too slow: not known)
        let none = !ok && [&g, &e].iter().any(|x| crate::hook::json_unq(&crate::hook::json_at(x, &[b"error", b"kind"])) == b"not_found");
        let name: B = a.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'-' }).collect();
        let pre = bb!("rootcell-", name, "-");
        if !ok && !none {
            keep.push(pre); // (not read: what was asked stays)
            continue;
        }
        let lv = crate::sh::leaves(&g);
        let get = |k: &[u8]| lv.iter().find(|(p, _)| p.join(&b'\t') == k).map(|(_, v)| crate::office::unq(v)).unwrap_or_default();
        let ms = get(b"status_ms");
        let since = if digits(&ms) { n10(&ms) / 1000 } else { now };
        let (kind, why) = (j(b"error"), j(b"why"));
        let slot = j(b"slot");
        let nth = if digits(&slot) && n10(&slot) > 0 { bb!("第 ", slot, " 份") } else { "這一份".into() };
        let ours = j(b"tab") == a;
        const SU: &str = "打 sudo root-claude 按 Enter（會問密碼），它接回原本的對話";
        const EXIT: &str = "它會自己換到有額度的那份；過 10 分鐘還沒動，在那一格打 /exit 按 Enter（跳出 Background work is running 就選 Stay，等它做完）";
        const WAIT: &str = "不用按：等它做完，它會自己換到有額度的那份";
        // (#1362: sudo root-claude in some terminal is not that cell: its address, and the wake for it, stay gone)
        const HERE: &str = "打 exec root-claude 按 Enter，它在這一格接回原本的對話";
        // (which one it is, by name: every question to run something as root starts with the same words)
        let back = r.sh.office_get("root.back");
        let back = if back.iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)) { back } else { B::new() };
        let ask = format!("找寫著 {} 的那一題（別題不要按），按一次指紋，它就在原本的位置開回來。沒有那一題：跟做 Herdr 的那格說「root 格不見了」", s(&back));
        let gone: &str = if back.is_empty() { SU } else { &ask };
        // (what runs under it may be an install: /exit there would stop it halfway. A question of its own, so its words change with it)
        let busy = index_of(&why, "等它做完".as_bytes()).is_some();
        let (k, what, step, since): (&str, B, &str, i64) = if get(b"state") != b"live" {
            ("gone", "關掉了".into(), gone, 0)
        } else if crate::relaunch::shell(&crate::relaunch::front(&lv)) {
            ("shell", "裡的 Claude 結束了".into(), HERE, 0)
        } else if ours && kind == b"rate_limit" {
            (if busy { "limit-busy" } else { "limit" }, bb!("停了：Claude ", nth, "額度滿了"), if busy { WAIT } else { EXIT }, n10(&j(b"since")))
        } else if ours && !matches!(&kind[..], b"" | b"slot" | b"unknown") {
            (if busy { "login-busy" } else { "login" }, bb!("停了：Claude ", nth, "登入失效或帳號不能用"), if busy { WAIT } else { EXIT }, n10(&j(b"since")))
        } else if get(b"status\tstate") == b"blocked" {
            let sc = r.sh.hc(&[b"read", &a]).1;
            if acct_screen(&sc) {
                ("acct", "停在換帳號的選單".into(), "按 Esc：這個 Claude 會關掉，幾秒後自己用有額度的那份接回原本的對話", since)
            } else {
                ("menu", "停在一個要人選的畫面".into(), "看畫面選一個；看不懂就選 No 或按 Esc", since)
            }
        } else if get(b"status\tstate") == b"error" {
            if crate::relaunch::limited(b"error", &s(&r.sh.hc(&[b"read", &a, b"--lines", b"60"]).1)) {
                ("limit", "停了：Claude 額度滿了".into(), "在那一格打 /exit 按 Enter，它會用有額度的那份接回（跳出 Background work is running 就選 Stay，等它做完）", since)
            } else {
                ("error", "停在錯誤，沒在做事".into(), "在那一格打「繼續」按 Enter", since)
            }
        } else {
            continue;
        };
        let acct = ours && (k.starts_with("limit") || k.starts_with("login"));
        if acct && digits(&slot) {
            crate::claude_token::root_held(r.sh, n10(&slot) as u32);
        }
        let id = bb!(pre, k);
        keep.push(id.clone());
        let fp = d.join(s(&id));
        let raw = crate::nf::read(&fp).unwrap_or_default();
        let seen = raw.split(|&c| c == b'\n').next().filter(|t| digits(t)).map(n10);
        if seen.is_none() {
            let _ = crate::nf::write(&fp, bb!(n(now), "\n"));
        }
        let t = if since > 0 { since } else { seen.unwrap_or(now) };
        let min = if step == ask { num_env("KIT_ROOT_BACK_MIN", 20) } else { num_env("KIT_STUCK_MIN", 3) };
        if now - t < min * 60 || asked(&raw) || r.pd.join(s(&id)).is_file() {
            continue;
        }
        let q = bb!(if step == WAIT { "先跟你說：" } else { "要你按：" }, "root 那格（server-root）", what);
        let why = if acct && !why.is_empty() { bb!("，還沒換：", why) } else { B::new() };
        let Some(q) = fits(vec![bb!(q, why), q.clone()]) else { continue };
        let mut args: Vec<&[u8]> = vec![b"pending", b"add", b"--keep", b"--id", &id, &q, b"--no-task", "root 那格停住了，不屬於哪張卡".as_bytes(), b"--by-hand", "root 的格只有站長能按鍵".as_bytes(), b"--then", "那格動了這題自己收掉".as_bytes(), b"--step", step.as_bytes()];
        if step != WAIT && step != ask {
            let open = if since > 0 || step == HERE { "在手機打開 root 那格（每按一個鍵要按一次指紋）" } else { "在那台主機開一個終端機" };
            args.splice(args.len() - 2..args.len() - 2, [&b"--step"[..], open.as_bytes()]);
        }
        if r.kit_sub(&args, &[("QUIET", b"1")], false, true) != 0 {
            r.warn(bb!("沒掛成 ", id, " 的題（", a, " 停住了）"));
            continue;
        }
        let _ = crate::nf::write(&fp, bb!(n(t), "\nasked\n"));
    }
    let names: Vec<B> = crate::nf::read_dir(&d).map(|it| it.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| x.starts_with(b"rootcell-")).collect()).unwrap_or_default();
    for id in names.into_iter().filter(|x| !keep.iter().any(|k| k == x || k.ends_with(b"-") && x.starts_with(k))) {
        let fp = d.join(s(&id));
        let was = asked(&crate::nf::read(&fp).unwrap_or_default());
        // (not taken back, as where the questions are kept is not reached: the note stays, the next patrol tries again)
        if was && r.kit_sub(&[b"pending", b"done", &id], &[("QUIET", b"1")], false, true) != 0 {
            r.warn(bb!("沒收成 ", id, " 的題，下一輪再收"));
            continue;
        }
        let _ = crate::nf::remove_file(&fp);
    }
}

/// (#348 action 2) Claude's which-account prompt on a screen: "Started as …", "Logged in as …", its first choice Exit Claude Code
/// (Enter there drops to the shell)
pub(crate) fn acct_screen(t: &[u8]) -> bool {
    // each at the start of a line (spaces and the ❯ before it): a screen showing this code or a log is not the prompt
    let starts = |w: &[u8]| lines(t).any(|l| l.trim_ascii_start().strip_prefix("❯".as_bytes()).unwrap_or(l.trim_ascii_start()).trim_ascii_start().starts_with(w));
    [&b"Started as"[..], b"Logged in as", b"Exit Claude Code"].iter().all(|w| starts(w))
}

/// Claude's sign-in screen (after an account switch: the session's login is gone), only jay can sign in
pub(crate) fn login_screen(t: &[u8]) -> bool {
    index_of(t, b"Paste code here").is_some() && index_of(t, b"/oauth/authorize").is_some()
}

/// acct_ask from outside the patrol (kit tab resume): asked once (a question already there: true)
pub(crate) fn acct_ask_once(sh: &Sh, a: &[u8]) -> bool {
    let r = Run::new(sh, true, false);
    r.pd.join(s(&acct_id(sh, a))).is_file() || acct_ask(&r, a, false)
}

/// the address with its machine (this one's: machine=), as jay reads it
fn cell_full(sh: &Sh, a: &[u8]) -> B {
    if a.contains(&b'/') {
        a.to_vec()
    } else {
        bb!(sh.this_machine(), "/", a)
    }
}

/// the question's name for that agent: acct-<machine>-<tab>
pub(crate) fn acct_id(sh: &Sh, a: &[u8]) -> B {
    bb!("acct-", cell_full(sh, a).iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'-' }).collect::<B>())
}

/// (#348 action 2) 等站長：換帳號: a question for jay (not a key- or sec- one), how: attach to that agent and choose there; true: asked
pub(crate) fn acct_ask(r: &Run, a: &[u8], login: bool) -> bool {
    let (id, full, at) = (acct_id(r.sh, a), cell_full(r.sh, a), bb!("hc attach ", a));
    let (t, how): (B, &str) = if login {
        (bb!("要你登入：", full, " 的 Claude 停在登入畫面（換帳號後要重新登入）"), "照畫面登入（瀏覽器同意後把整段代碼貼回）")
    } else {
        (bb!("要你按：", full, " 的 Claude 停在換帳號的提示（開的帳號跟現在登入的不同），要你選帳號"), "看畫面選要用的帳號（不要選 Exit：會掉回 shell）")
    };
    let args: Vec<&[u8]> = vec![b"pending", b"add", b"--keep", b"--id", &id, &t, b"--no-task", "一格停在換帳號的提示，不屬於哪張卡".as_bytes(), b"--by-hand", "選哪個帳號只能站長決定".as_bytes(), b"--step", "在任一個終端機貼上這行，接到那一格".as_bytes(), b"--copy", &at, b"--step", how.as_bytes(), b"--step", "按 Ctrl+\\ 離開，回到原本的終端機；那格動了這題會自己收掉".as_bytes(), b"--then", "那格接著做，這題自己收掉".as_bytes()];
    r.kit_sub(&args, &[("QUIET", b"1")], false, true) == 0
}

/// (#275) the reviewer and its backup: office.conf reviewer= and reviewer.backup= when set, else the one tab the approvers' list
/// names for the role reviewer, and for security (never a tab that bound the name itself: kit tab bind takes any name). Either
/// not found: none (the patrol does nothing; no cell is written in here)
fn review_pair(sh: &Sh) -> Option<(B, B)> {
    let pick = |k: &str, role: &[u8]| -> B {
        let v = sh.office_get(k);
        if v.is_empty() {
            sh.role_tab(role).unwrap_or_default()
        } else {
            v
        }
    };
    let (rv, bk) = (pick("reviewer", b"reviewer"), pick("reviewer.backup", b"security"));
    (!rv.is_empty() && !bk.is_empty() && !cell_same(&rv, &bk)).then_some((rv, bk))
}
/// (#275) the minutes the reviewer may sit at a prompt: KIT_REVIEW_STUCK, else office.conf reviewer.stuck=, else 10
fn review_min(sh: &Sh) -> i64 {
    let e = env("KIT_REVIEW_STUCK");
    if !e.is_empty() {
        return n10(&e);
    }
    let c = sh.office_get("reviewer.stuck");
    if !c.is_empty() && digits(&c) {
        n10(&c)
    } else {
        10
    }
}
/// (#275) notes/stuck/review-moved's lines: (card, action, whose it was, whom kit gave it). A line of before (card TAB action):
/// the reviewer's and the backup's of now (only the reviewer's were ever moved)
fn moved_rows(md: &[u8], rv: &[u8], bk: &[u8]) -> Vec<(B, B, B, B)> {
    let or = |x: &[u8], d: &[u8]| if x.is_empty() { d.to_vec() } else { x.to_vec() };
    lines(md)
        .filter_map(|l| {
            let p: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let (c, k) = (fd(&p, 0), fd(&p, 1));
            (!c.is_empty() && digits(c) && !k.is_empty() && digits(k)).then(|| (c.to_vec(), k.to_vec(), or(fd(&p, 2), rv), or(fd(&p, 3), bk)))
        })
        .collect()
}
/// (#275) a card's open actions with an owner named on them: (action, whose); None: the card is done
fn open_owners(data: &[u8]) -> Option<std::collections::BTreeMap<i64, B>> {
    let mut dn = false;
    let mut o: std::collections::BTreeMap<i64, B> = Default::default();
    let mut gone: Vec<i64> = Vec::new(); // done: given on after, it stays done
    let mut a = 0;
    for l in lines(data) {
        let (f, ok) = fields(l);
        if !ok {
            continue;
        }
        let e = fd(&f, 5);
        let j = awk::num(e.split(|&c| c == b'|').next().unwrap_or(b"")) as i64;
        match f[1] {
            b"done" => dn = true,
            b"set" if e == b"state" => dn = f[4] == b"done",
            b"act" => {
                a += 1;
                if let Some(i) = e.iter().position(|&c| c == b'|') {
                    if i + 1 < e.len() {
                        o.insert(a, e[i + 1..].to_vec());
                    }
                }
            }
            b"give" if !gone.contains(&j) => {
                o.insert(j, e.split(|&c| c == b'|').nth(1).unwrap_or(b"").to_vec());
            }
            b"actdone" => {
                o.remove(&j);
                gone.push(j);
            }
            _ => {}
        }
    }
    (!dn).then_some(o)
}

/// review_fallback: the reviewer (review_pair) stopped at a prompt (hc: blocked, what start_stuck reads too) or not live
/// review_min minutes: its open actions here given to the backup, said on each card, each one's owner kept in
/// notes/stuck/review-moved; live again: the ones still open and still the backup's given back (one given on by hand, or done,
/// left as it is), said on each card, both cells told (#275)
fn review_fallback(r: &mut Run) -> i32 {
    let Some((rv, bk)) = review_pair(r.sh) else { return 0 };
    if !r.hc_here() {
        return 0;
    }
    let d = r.sh.conf.join("notes/stuck");
    if crate::nf::create_dir_all(&d).is_err() {
        return 0;
    }
    let (f, m, now) = (d.join("review-stuck"), d.join("review-moved"), r.sh.now());
    let t = r.sh.agent_tab(&rv).unwrap_or_else(|| r.sh.addr_here(&rv));
    if far_tab(&t) {
        // another machine's tab: its screen is not seen from here (hc get would fail: read as stuck, all moved for nothing)
        return 0;
    }
    // an action the reviewer has: given to it by its address, its tab, or the role name the list gives it
    let sh = r.sh;
    let is_rv = |w: &[u8]| cell_same(w, &rv) || cell_same(w, &t) || (!w.contains(&b'/') && sh.role_tab(w).is_some_and(|x| cell_same(&x, &t)));
    let mut st = B::new();
    for (k, v) in leaves(&r.sh.hc(&[b"get", &t, b"--json"]).1) {
        if (k.len() == 2 && k[0] == b"status" && k[1] == b"state") || (k.len() == 1 && k[0] == b"status") {
            st = v.into_iter().filter(|&c| c != b'"').collect();
        }
    }
    let env: [(&str, &[u8]); 4] = [("QUIET", b"1"), ("KIT_TAB", b""), ("HC_TERMINAL_ID", b""), ("KIT_TAB_PARENTS", b"0")];
    if st != b"blocked" && crate::office::tab_states(&[&s(&t)]).ends_with(b"\tlive\n") {
        let _ = crate::nf::remove_file(&f);
        let md = crate::nf::read(&m).unwrap_or_default();
        if md.is_empty() {
            return 0;
        }
        let rows = moved_rows(&md, &rv, &bk);
        let _ = crate::nf::remove_file(&m);
        let (mut went, mut back, mut left) = (Vec::<B>::new(), Vec::<B>::new(), Vec::<B>::new());
        let mut told: Vec<(B, B)> = Vec::new(); // (backup, what went back from it)
        for (c, k, from, to) in rows {
            let lb = bb!("#", c, " 行動 ", k);
            went.push(lb.clone());
            r.on_card(&c);
            let own = if r.tf.is_file() { open_owners(&r.data()).and_then(|o| o.get(&n10(&k)).cloned()) } else { None };
            // only what kit moved and nobody moved on since: still the backup's, not done
            if !own.is_some_and(|w| cell_same(&w, &to)) {
                left.push(lb);
                continue;
            }
            if r.kit_sub(&[b"task", b"act", &c, &k, b"--agent", &from], &env, false, true) != 0 {
                r.warn(bb!("任務 #", c, " 行動 #", k, " 沒改回給 ", from));
                left.push(lb);
                continue;
            }
            r.on_card(&c);
            let _ = r.add(b"notice", &bb!("巡邏：審查格 ", from, " 回來了，行動 #", k, " 改回給它（它停住時 kit 改給 ", to, " 的，還沒做完）（#275）"), b"", Some((b"", b"")), b"");
            r.say(bb!("任務 #", c, " 行動 #", k, "：", from, " 回來了，改回給它審"));
            back.push(lb.clone());
            match told.iter_mut().find(|x| x.0 == to) {
                Some(x) => x.1 = bb!(x.1, "、", lb),
                None => told.push((to.clone(), lb)),
            }
        }
        let j = |v: &[B]| v.join("、".as_bytes());
        let mut w = bb!("你停住的時候，kit 把要你審的改給 ", bk, "：", j(&went), "。");
        if !back.is_empty() {
            w = bb!(w, "還沒做完的改回給你了：", j(&back), "。");
        }
        if !left.is_empty() {
            w = bb!(w, j(&left), " 已經做完或改給別格，不動。");
        }
        w = bb!(w, "回來了就看卡上，還要補的直接在卡上說");
        if !r.sh.tell_tier("digest", &t, &w, Some(format!("review-back:{now}").as_bytes()), None) {
            r.warn(bb!("沒送到 ", rv, "（審查改給 ", bk, " 的事）"));
        }
        for (to, x) in told {
            let tt = r.sh.agent_tab(&to).unwrap_or_else(|| r.sh.addr_here(&to));
            if !r.sh.tell_tier("digest", &tt, &bb!("審查格 ", rv, " 回來了，kit 把 ", x, " 改回給它，你不用審了（審到一半、有要說的，直接在卡上說）"), Some(format!("review-back:{now}").as_bytes()), None) {
                r.warn(bb!("沒送到 ", to, "（審查改回給 ", rv, " 的事）"));
            }
        }
        return 0;
    }
    if !f.is_file() {
        let _ = crate::nf::write(&f, bb!(n(now), "\n"));
        return 0;
    }
    let x = crate::nf::read(&f).unwrap_or_default();
    let x = x.strip_suffix(b"\n").unwrap_or(&x);
    let x = if digits(x) { n10(x) } else { now };
    let rmin = review_min(r.sh);
    if now - x < rmin * 60 {
        return 0;
    }
    let mut ids: Vec<i64> = crate::nf::read_dir(&r.td).map(|it| it.flatten().filter_map(|e| {
        let nm = e.file_name().into_encoded_bytes();
        let id = nm.strip_suffix(b".tsv")?.to_vec();
        (digits(&id) && id[0] != b'0').then(|| n10(&id))
    }).collect()).unwrap_or_default();
    ids.sort_by(|a, b| b.cmp(a));
    for id in ids {
        let nb = n(id);
        r.on_card(&nb);
        let Some(o) = open_owners(&r.data()) else { continue };
        // shortcut: awk's for (i in o) order is its own; here by number (one action a card, as a rule)
        let ks: Vec<(i64, B)> = o.into_iter().filter(|(_, w)| is_rv(w)).collect();
        for (k, w) in ks {
            let kb = n(k);
            if r.kit_sub(&[b"task", b"act", &nb, &kb, b"--agent", &bk], &env, false, true) != 0 {
                r.warn(bb!("任務 #", nb, " 行動 #", kb, " 沒改給 ", bk));
                continue;
            }
            r.on_card(&nb);
            let _ = r.add(b"notice", &bb!("巡邏：審查格 ", rv, " 停在提示或沒在跑超過 ", n(rmin), " 分鐘，行動 #", kb, " 改給備援 ", bk, "（原本給 ", w, "，它回來後還沒做完就改回去）（#275）"), b"", Some((b"", b"")), b"");
            {
                use std::io::Write as _;
                // whose it was kept, so only what kit moved goes back, and to that very name
                if let Ok(mut h) = crate::nf::OpenOptions::new().append(true).create(true).open(&m) {
                    let _ = h.write_all(&bb!(nb, "\t", kb, "\t", w, "\t", bk, "\n"));
                }
            }
            r.say(bb!("任務 #", nb, " 行動 #", kb, "：", rv, " 停住了，改給 ", bk, " 審"));
        }
    }
    0
}

/// (#437) cell_moved: where the cards are, a cell (an address, a tab of kit's here) named by a card's open action, a meeting not
/// closed or a channel's agents= that is gone: its agent in another tab now (Sh::now_tab): the actions given there (kit task act N
/// K --agent NEW, which tells it), each card told, the channel's agents= changed (a meeting's seats read as the new tab: Sh::moved);
/// none took over: the supervisor told at once which wait on it, once a cell (notes/stuck/cell-moved). ONLY (a tab here, #633: its
/// Claude's SessionStart, kit office patrol --moved): only the cells whose agent is in ONLY now, none called gone, no hc get
fn cell_moved(r: &mut Run, only: &[u8]) -> i32 {
    let sh = r.sh;
    if !sh.office_get("tasks").is_empty() || !r.hc_here() {
        return 0;
    }
    let mut ids: Vec<i64> = crate::nf::read_dir(&r.td).map(|it| it.flatten().filter_map(|e| {
        let nm = e.file_name().into_encoded_bytes();
        let id = nm.strip_suffix(b".tsv")?.to_vec();
        (digits(&id) && id[0] != b'0').then(|| n10(&id))
    }).collect()).unwrap_or_default();
    ids.sort();
    // (a tab here: one kit has, or had (kit tab keep took it away: .was); not an agent's name)
    let was: Vec<B> = sh.was().into_iter().map(|x| x.0).collect();
    let cell = |w: &[u8]| -> Option<B> {
        let a = sh.addr_here(w);
        (!a.is_empty() && !a.contains(&b',') && (far_tab(&a) || (valid_name(&a) && (sh.tab_dir(&a).join("tab.tsv").is_file() || was.contains(&a))))).then_some(a)
    };
    // (card, cell, what: 行動 #k or 會議 #m, k of an action)
    let mut uses: Vec<(B, B, B, Option<B>)> = Vec::new();
    for id in ids {
        let c = n(id);
        let raw = crate::nf::read(r.td.join(format!("{id}.tsv"))).unwrap_or_default();
        let Some(o) = open_owners(&raw) else { continue };
        for (k, w) in o {
            if let Some(a) = cell(&w) {
                uses.push((c.clone(), a, bb!("行動 #", n(k)), Some(n(k))));
            }
        }
        let (mut m, mut seats, mut shut): (i64, Vec<(i64, B)>, Vec<i64>) = (0, Vec::new(), Vec::new());
        for l in lines(&raw) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"meet" {
                m += 1;
                seats.push((m, fd(&f, 5).to_vec()));
            } else if ok && f[1] == b"meetend" {
                shut.push(n10(fd(&f, 5)));
            }
        }
        for (m, g) in seats.into_iter().filter(|x| !shut.contains(&x.0)) {
            for a in g.split(|&c| c == b',').filter_map(|w| cell(w)) {
                uses.push((c.clone(), a, bb!("會議 #", n(m)), None));
            }
        }
    }
    let cf = sh.conf.join("office.conf");
    let conf = crate::nf::read(&cf).unwrap_or_default();
    let chan_of = |l: &[u8]| -> Option<(B, Vec<B>)> {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let x = l.strip_prefix(b"channel.")?;
        let i = crate::sh::index_of(x, b".agents=")?;
        Some((x[..i].to_vec(), x[i + 8..].split(|&c| c == b',').map(|w| w.to_vec()).collect()))
    };
    let chans: Vec<(B, Vec<B>)> = lines(&conf).filter_map(chan_of).collect();
    let mut cells: Vec<B> = uses.iter().map(|x| x.1.clone()).chain(chans.iter().flat_map(|x| x.1.iter().filter_map(|w| cell(w)))).collect();
    cells.sort();
    cells.dedup();
    let far = sh.far();
    // (cell, its agent's tab now; empty: none)
    let gone: Vec<(B, B)> = cells.into_iter().filter_map(|a| {
        // (#385 行動 83, 116) a root cell on root's own core (a root- name on another machine): jay's hc never sees it, not
        // gone; by its name, not the approvers' list (read from that machine: a patrol that missed it said gone each round);
        // home/t2 (a root shell in jay's core, seen) still is when it goes
        if far_tab(&a) && a.rsplit(|&c| c == b'/').next().is_some_and(|n| n.starts_with(b"root-")) {
            return None;
        }
        let nt = sh.now_tab(&a);
        // Both SessionStart and the regular patrol reach here. Keep the raw
        // assignments and channel seats until a managed handoff is confirmed.
        if sh.management_redirect(&a).is_some() {
            return None;
        }
        if !only.is_empty() {
            return (nt != a && nt == only).then_some((a, nt));
        }
        if nt != a {
            return Some((a, nt));
        }
        let known = far.iter().find(|x| x.0 == a).map(|x| x.2.clone());
        (known.as_deref() == Some(b"gone") || (known.is_none() && sh.ended(&a))).then(|| (a, B::new()))
    }).collect();
    let sf = sh.conf.join("notes/stuck/cell-moved");
    if gone.is_empty() {
        if only.is_empty() {
            let _ = crate::nf::remove_file(&sf); // (one back: told again if it goes again)
        }
        return 0;
    }
    let seen = crate::nf::read(&sf).unwrap_or_default();
    let by: &str = if only.is_empty() { "巡邏：" } else { "開格時：" };
    let env: [(&str, &[u8]); 4] = [("QUIET", b"1"), ("KIT_TAB", b""), ("HC_TERMINAL_ID", b""), ("KIT_TAB_PARENTS", b"0")];
    let (ob, bok) = sh.boss();
    let mut kept = B::new();
    for (a, nt) in &gone {
        let line = bb!(a, "\t", if nt.is_empty() { &b"-"[..] } else { nt }, "\n");
        let new = !lines(&seen).any(|l| bb!(l, "\n") == line);
        kept.extend_from_slice(&line);
        let mine: Vec<&(B, B, B, Option<B>)> = uses.iter().filter(|x| x.1 == *a).collect();
        let mut cards: Vec<&B> = mine.iter().map(|x| &x.0).collect();
        cards.dedup();
        if nt.is_empty() {
            if !new {
                continue;
            }
            let ch: Vec<&[u8]> = chans.iter().filter(|x| x.1.iter().any(|w| cell(w).as_ref() == Some(a))).map(|x| &x.0[..]).collect();
            let what: Vec<B> = mine.iter().map(|x| bb!("#", x.0, " ", x.2)).chain(ch.iter().map(|c| bb!("頻道 ", c, " 的成員"))).collect();
            let w = bb!("巡邏：", a, " 不在了，沒有同一個 agent 的新格接手；還等它的：", what.join("、".as_bytes()), "。請改派（在 Herdr 的格裡用 kit open … --agent <名字> 開新格，kit 會自己搬過去）（#437）");
            for c in cards {
                r.on_card(c);
                let _ = r.add(b"notice", &w, b"", Some((b"", b"")), b"");
            }
            let t = if bok { sh.agent_tab(&ob) } else { None };
            match t {
                Some(t) if t != *a && sh.tell_tier("digest", &t, &w, Some(&bb!("cell-gone:", a)), None) => r.say(bb!(a, " 不在了，沒有新格接手：報給 ", ob)),
                _ => r.warn(bb!(a, " 不在了，沒有新格接手：沒報到主管 ", ob)),
            }
            continue;
        }
        for c in cards {
            let mut done: Vec<B> = Vec::new();
            for x in mine.iter().filter(|x| x.0 == *c) {
                match &x.3 {
                    Some(k) if r.kit_sub(&[b"task", b"act", c, k, b"--agent", nt], &env, false, true) == 0 => done.push(x.2.clone()),
                    Some(k) => r.warn(bb!("任務 #", c, " 行動 #", k, " 沒改給 ", nt)),
                    None if new => done.push(bb!(x.2, " 的席位")),
                    None => {}
                }
            }
            if done.is_empty() {
                continue;
            }
            r.on_card(c);
            let _ = r.add(b"notice", &bb!(by, a, " 不在了，同一個 agent 現在在 ", nt, "：", done.join("、".as_bytes()), " 改由 ", nt, " 接（#437）"), b"", Some((b"", b"")), b"");
            r.say(bb!("任務 #", c, "：", a, " 的 ", done.join("、".as_bytes()), " 改給 ", nt));
        }
    }
    // the channels' members: the old cell's place taken by the new one (office.conf read again: what another kit wrote since kept;
    // a link not replaced by a file)
    let link = std::fs::symlink_metadata(&cf).is_ok_and(|m| m.file_type().is_symlink());
    let conf = if link { B::new() } else { crate::nf::read(&cf).unwrap_or_default() };
    let mut o = B::new();
    let mut ch = false;
    for l in lines(&conf) {
        let mut l = l.to_vec();
        if let Some((nm, ag)) = chan_of(&l) {
            let mut v: Vec<B> = Vec::new();
            for w in &ag {
                let w = cell(w).and_then(|a| gone.iter().find(|x| x.0 == a && !x.1.is_empty())).map_or(w.clone(), |x| x.1.clone());
                if !v.contains(&w) {
                    v.push(w);
                }
            }
            if v != ag {
                l = bb!("channel.", nm, ".agents=", v.join(&b','), if l.ends_with(b"\r") { "\r" } else { "" });
                r.say(bb!("頻道 ", nm, " 的成員：", ag.join(&b','), " → ", v.join(&b',')));
                ch = true;
            }
        } else if let Some((nm, w)) = l.strip_prefix(b"channel.").and_then(|x| crate::sh::index_of(x, b".lead=").map(|i| (&x[..i], &x[i + 6..]))) {
            // (#466 行動 107) who leads it: the same
            let w = w.strip_suffix(b"\r").unwrap_or(w);
            if let Some(x) = cell(w).and_then(|a| gone.iter().find(|x| x.0 == a && !x.1.is_empty())) {
                r.say(bb!("頻道 ", nm, " 的負責：", w, " → ", x.1));
                l = bb!("channel.", nm, ".lead=", x.1, if l.ends_with(b"\r") { "\r" } else { "" });
                ch = true;
            }
        }
        o.extend_from_slice(&bb!(l, "\n"));
    }
    if ch {
        let tmp = sh.conf.join(format!("office.conf.{}", std::process::id()));
        if crate::nf::write(&tmp, &o).and_then(|_| crate::nf::rename(&tmp, &cf)).is_err() {
            let _ = crate::nf::remove_file(&tmp);
            r.warn("頻道成員沒改到：寫不進 office.conf".into());
        }
    }
    if !only.is_empty() {
        // (only some cells looked at: the others the patrol noted kept)
        kept = bb!(seen, lines(&kept).filter(|l| !lines(&seen).any(|x| x == *l)).map(|l| bb!(l, "\n")).collect::<Vec<B>>().concat());
    }
    if crate::nf::create_dir_all(sh.conf.join("notes/stuck")).is_ok() {
        let _ = crate::nf::write(&sf, kept);
    }
    0
}

/// the actions given to a name no agent answers (patrol's assigned lines): the ones whose tab is not live 10 minutes or more (seen
/// by an earlier patrol too: since when, in .notlive), why made unreachable (hc knows no such tab) or no_agent
fn assigned(r: &mut Run, as_: &[u8]) -> B {
    let rows: Vec<Vec<&[u8]>> = lines(as_).filter(|l| !l.is_empty()).map(|l| l.split(|&c| c == US).collect()).collect();
    let mut names: Vec<String> = Vec::new();
    for x in &rows {
        let a = String::from_utf8_lossy(fd(x, 8)).into_owned();
        if !a.is_empty() && !names.contains(&a) {
            names.push(a);
        }
    }
    let nr: Vec<&str> = names.iter().map(|x| x.as_str()).collect();
    let st = crate::office::tab_states(&nr);
    let sm: Vec<(B, B)> = lines(&st).filter_map(|l| {
        let p: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        (!fd(&p, 0).is_empty()).then(|| (fd(&p, 0).to_vec(), fd(&p, 1).to_vec()))
    }).collect();
    let nl = r.td.join(".notlive");
    if !nl.is_file() {
        let _ = crate::nf::write(&nl, b"");
    }
    let old = crate::nf::read(&nl).unwrap_or_default();
    let now = r.sh.now();
    let mut ls: Vec<(B, B, B)> = Vec::new();
    let mut seen: Vec<&B> = Vec::new();
    for (a, s0) in sm.iter().rev() {
        // (S[a] the last line's, as awk's array)
        if seen.contains(&a) {
            continue;
        }
        seen.push(a);
        let t = if s0 == b"live" {
            B::new()
        } else {
            lines(&old).filter_map(|l| { let p: Vec<&[u8]> = l.split(|&c| c == b'\t').collect(); (fd(&p, 0) == &a[..]).then(|| fd(&p, 1).to_vec()) }).last().unwrap_or_else(|| n(now))
        };
        ls.push((a.clone(), s0.clone(), t));
    }
    let mut lt: Vec<B> = ls.iter().map(|(a, s0, t)| bb!(a, "\t", s0, "\t", t)).collect();
    lt.sort();
    let mut body = B::new();
    for l in &lt {
        let p: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if !fd(&p, 2).is_empty() {
            body.extend_from_slice(&bb!(fd(&p, 0), "\t", fd(&p, 2), "\n"));
        }
    }
    let tmp = r.td.join(".notlive.tmp");
    if crate::nf::write(&tmp, &body).is_ok() {
        let _ = crate::nf::rename(&tmp, &nl);
    }
    let mut o = B::new();
    for x in &rows {
        let a = fd(x, 8);
        let Some((_, s0, t)) = ls.iter().find(|(b, ..)| b == a) else { continue };
        // (#341) w: an action waiting for a time still to come or an event (a wake reopens a shell's agent): only a tab gone
        // counts; a: waiting for an answer from that tab: gone, or only a shell there (no agent to answer)
        if s0.is_empty() || s0 == b"live" || t.is_empty() || now - n10(t) < 600 || (fd(x, 9) == b"w" && s0 != b"gone") {
            continue;
        }
        let mut y: Vec<B> = x.iter().take(9).map(|f| f.to_vec()).collect();
        if y.len() < 2 {
            continue;
        }
        y[1] = if s0 == b"gone" { b"unreachable".to_vec() } else { b"no_agent".to_vec() };
        o.extend_from_slice(&y.join(&[US][..]));
        o.push(b'\n');
    }
    o
}

/// OPEN_AWK's uhead: the first N characters (by their first byte)
fn uhead(x: &[u8], nc: usize) -> &[u8] {
    let (mut i, mut k) = (0usize, 0usize);
    while i < x.len() && k < nc {
        let b = x[i];
        i += if b < 0x80 { 1 } else if b < 0xe0 { 2 } else if b < 0xf0 { 3 } else { 4 };
        k += 1;
    }
    &x[..i.min(x.len())]
}

/// pend_howto: a 要你做 question a day old with no way to do it: the tab that asked told to add one or close it, once a day
fn pend_howto(r: &mut Run) -> i32 {
    if !r.hc_here() {
        return 0;
    }
    let d = r.sh.conf.join("notes/stuck");
    let now = r.sh.now();
    if crate::nf::create_dir_all(&d).is_err() {
        return 0;
    }
    for p in crate::pending::read_all(&r.pd) {
        if !p.what.starts_with("要你做".as_bytes()) || index_of(&p.what, b"http://").is_some() || index_of(&p.what, b"https://").is_some() {
            continue;
        }
        let at = if p.at.is_empty() { now } else { n10(&p.at) };
        if !(p.steps.is_empty() && p.pages.is_empty() && p.say.is_empty()) || now - at < 86400 {
            continue;
        }
        let f = d.join(format!("howto-{}", s(&p.id)));
        let t0 = crate::nf::read(&f).unwrap_or_default();
        let t0 = t0.strip_suffix(b"\n").unwrap_or(&t0);
        let t0 = if digits(t0) { n10(t0) } else { 0 };
        if now - t0 < 86400 {
            continue;
        }
        let mut t = p.tab.clone();
        if t.is_empty() && !p.agent.is_empty() {
            t = r.sh.agent_tab(&p.agent).unwrap_or_default();
        }
        if t.is_empty() {
            continue;
        }
        let w = uhead(&p.what, 40);
        let id = &p.id;
        if !r.sh.tell_tier("digest", &t, &bb!("題目 ", id, "『", w, "』站長不知道怎麼做：補一個按了就打開的連結或步驟（kit pending add --id ", id, " … --step/--open），不用他做了就 kit pending done ", id), Some(&bb!("pend:howto:", id)), Some("86400")) {
            continue;
        }
        let _ = crate::nf::write(&f, bb!(n(now), "\n"));
        r.say(bb!("題目 ", id, " 沒寫怎麼做：提醒了 ", t));
    }
    if let Ok(it) = crate::nf::read_dir(&d) {
        for e in it.flatten() {
            let nm = e.file_name().into_encoded_bytes();
            if let Some(id) = nm.strip_prefix(b"howto-") {
                if e.path().is_file() && !r.pd.join(s(id)).is_file() {
                    let _ = crate::nf::remove_file(e.path());
                }
            }
        }
    }
    0
}

/// the times waited for that came: met, woken (task_wake1)
fn timeup(r: &mut Run, out: &[u8]) -> i32 {
    for l in lines(out) {
        let f = rd(l, 9);
        if f[1] != b"timeup" {
            continue;
        }
        let (id, j, ag, t, x, ch, k) = (&f[0], &f[2], &f[3], &f[4], &f[5], &f[6], &f[7]);
        r.on_card(id);
        // (#693) a timer per wait set and the patrol, all at that second with the same list: the first to write it wakes, the
        // others see it met (465 wakes too many in 7 days, 4 at once of one action)
        let one = r.td.join(format!(".timeup-{}-{}", s(id), s(j)));
        if !super::metrics::lock(&one) {
            continue; // (another has it now; left by a kit that died: 10 minutes, then the patrol)
        }
        let due = r.card().time_due(n10(j), r.sh.now());
        let bad = due && r.add(b"met", b"", &bb!(j, "|time"), None, b"").is_err();
        super::metrics::unlock(&one);
        if bad {
            return 1;
        }
        if !due {
            continue;
        }
        if f[8] == b"0" {
            continue; // (#585) its --after ones not done: the last of them wakes it
        }
        let who: &[u8] = if !ag.is_empty() { ag } else if !t.is_empty() { t } else { "你".as_bytes() };
        let chs = if ch.is_empty() { B::new() } else { bb!(ch, " #") };
        let hm = wait_hm(k);
        let msg = bb!("[#", chs, r.tn, "] 等的時間到了（", hm, "）→ 行動 #", j, "：", r.brief(x, j));
        let key = bb!("task:", r.tn, ":act:", j);
        if r.wake1(ag, t, &bb!("事件：time ", hm, " 到了 → 叫醒 ", who, "（行動 ", j, "）"), &msg, &key).is_err() {
            return 1;
        }
        let w2: &[u8] = if !ag.is_empty() { ag } else if !r.wtab.is_empty() { &r.wtab } else { "你".as_bytes() };
        if !r.wok && (crate::card::unbound_management(ag, t) || [ag, t, &r.wtab].iter().any(|a| r.sh.management_redirect(a).is_some())) {
            r.say(bb!("任務 #", r.tn, " 行動 #", j, " 等的時間到了：未送達 ", w2));
        } else {
            let tail: &[u8] = if r.wok { b"" } else { "（沒送到）".as_bytes() };
            r.say(bb!("任務 #", r.tn, " 行動 #", j, " 等的時間到了：叫醒 ", w2, tail));
        }
    }
    0
}

/// the same thing done 3 times: an action 做成機制 for who took the card; written by kit, not by the tab whose patrol it was (#492:
/// that one was asked what it meant, and told when it was done)
fn repeat(r: &mut Run, rp: &[u8]) -> i32 {
    for l in lines(rp) {
        let f = rd(l, 5);
        if f[0].is_empty() {
            continue;
        }
        let (k, x, ow) = (&f[2], &f[3], &f[4]);
        r.on_card(&f[0]);
        let me = Some((&b"kit"[..], &b""[..]));
        let tx = bb!("做成機制：", x, "（巡邏加的：這張卡上同樣的話出現 ", k, " 次，前面是第一次的原話，可能截短。要做的：改成程式或排程做，下次不用人記得；已經有程式在做、或只是固定用字，就 drop、寫一句為什麼）");
        if r.add(b"act", &tx, &bb!("|", ow), me, b"").is_err() || r.add(b"notice", &bb!("巡邏：同一件事做了 ", k, " 次：", x, " → 加了行動『做成機制』"), b"", me, b"").is_err() {
            return 1;
        }
        r.say(bb!("任務 #", f[0], " 同一件事做了 ", k, " 次：", x, "→ 加了行動『做成機制』"));
    }
    0
}

/// rca_check: cards stuck in one channel RCA_MIN or more, each RCA_AGE or longer: a card for the supervisor to find the cause
/// the patrol lines rca does not count as stuck: a question for jay (ask; jaywait: an action waiting on one, #335), a time
/// come, an event not wired, split work, an action handed out, a repeat, a tab held (#365: the patrol filters these before rca,
/// rca skips them itself too)
fn rca_skip(why: &[u8]) -> bool {
    matches!(why, b"ask" | b"jaywait" | b"held" | b"timeup" | b"unwired" | b"splitx" | b"assigned" | b"repeat")
}
fn rca(r: &mut Run, out: &[u8]) -> i32 {
    let (ob, ok) = r.sh.boss();
    if !ok {
        return 0;
    }
    let now = r.sh.now();
    let (age, min) = (num_env("KIT_RCA_AGE", 14400), num_env("KIT_RCA_MIN", 3));
    let rf = r.td.join("rca.tsv");
    let rd0 = crate::nf::read(&rf).unwrap_or_default();
    let rcards: Vec<&[u8]> = lines(&rd0).map(|l| l.split(|&c| c == b'\t').nth(1).unwrap_or(b"")).collect();
    let wname = |w: &[u8]| -> B {
        match w {
            b"idle" => "很久沒有動靜".into(),
            b"act" => "派了的行動沒人動".into(),
            b"overdue" => "等的事過了預計時間".into(),
            b"meet" => "會議等回覆".into(),
            b"user" => "站長問的還沒回".into(),
            b"no_agent" | b"unreachable" => "派給叫不到的格".into(),
            b"goal_overdue" => "目標過了期限".into(),
            _ => w.to_vec(),
        }
    };
    // by channel: cards (ids, in order), reasons (in order, cards each), the oldest since
    struct G {
        cards: Vec<B>,
        ws: Vec<(B, Vec<B>)>,
        old: B,
    }
    let mut ch_of: std::collections::HashMap<B, B> = Default::default();
    let mut gs: Vec<(B, G)> = Vec::new();
    for l in lines(out) {
        let f: Vec<&[u8]> = l.split(|&c| c == US).collect();
        let (id, why, s3) = (fd(&f, 0), fd(&f, 1), fd(&f, 2));
        if id.is_empty() || rcards.contains(&id) || rca_skip(why) || (now as f64) - awk::num(s3) < age as f64 {
            continue;
        }
        let k = ch_of
            .entry(id.to_vec())
            .or_insert_with(|| {
                let d = crate::nf::read(r.td.join(format!("{}.tsv", s(id)))).unwrap_or_default();
let c = lines(&d).next().unwrap_or(b"").split(|&c| c == b'\t').nth(5).unwrap_or(b"").to_vec();
                c
            })
            .clone();
        let w = wname(why);
        let gi = match gs.iter().position(|(c, _)| *c == k) {
            Some(i) => i,
            None => {
                gs.push((k.clone(), G { cards: Vec::new(), ws: Vec::new(), old: s3.to_vec() }));
                gs.len() - 1
            }
        };
        let g = &mut gs[gi].1;
        if !g.cards.iter().any(|c| c == id) {
            g.cards.push(id.to_vec());
        }
        match g.ws.iter_mut().find(|(x, _)| *x == w) {
            Some((_, c)) => {
                if !c.iter().any(|c| c == id) {
                    c.push(id.to_vec());
                }
            }
            None => g.ws.push((w, vec![id.to_vec()])),
        }
        if awk::num(s3) < awk::num(&g.old) {
            g.old = s3.to_vec();
        }
    }
    let mut rows: Vec<(B, usize, B, B, B)> = Vec::new();
    for (k, g) in &gs {
        if k.is_empty() || (g.cards.len() as i64) < min {
            continue;
        }
        let ids = g.cards.iter().map(|c| bb!("#", c)).collect::<Vec<_>>().join(&b' ');
        let z = g.ws.iter().map(|(w, c)| bb!(w, " ", n(c.len()), " 張")).collect::<Vec<_>>().join("、".as_bytes());
        rows.push((k.clone(), g.cards.len(), ids, z, g.old.clone()));
    }
    rows.sort_by(|a, b| bb!(a.0, [US], n(a.1), [US], a.2, [US], a.3, [US], a.4).cmp(&bb!(b.0, [US], n(b.1), [US], b.2, [US], b.3, [US], b.4)));
    for (k, cnt, ids, z, old) in rows {
        let rl = crate::nf::read(&rf).unwrap_or_default();
        let last = lines(&rl).filter(|l| l.split(|&c| c == b'\t').next() == Some(&k[..])).last().map(|l| l.split(|&c| c == b'\t').nth(1).unwrap_or(b"").to_vec());
        if let Some(c) = last.filter(|c| !c.is_empty()) {
            let d = crate::nf::read(r.td.join(format!("{}.tsv", s(&c)))).unwrap_or_default();
            let mut x = B::new();
            for l in lines(&d) {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                if fd(&f, 1) == b"done" || (fd(&f, 1) == b"set" && fd(&f, 5) == b"state" && fd(&f, 4) == b"done") {
                    x = fd(&f, 0).to_vec();
                }
            }
            if x.is_empty() || now - n10(&x) < 43200 {
                continue;
            }
        }
        let tc = k.clone();
        let chp = if k.is_empty() { B::new() } else { bb!("#", k, " 的 ") };
        let hrs = n(age / 3600);
        if r.task_make(&bb!("根因：", chp, n(cnt), " 張卡卡住超過 ", hrs, " 小時（", z, "）"), &tc).is_err() {
            continue;
        }
        if r.add(b"act", &bb!("找共同的根因、改成機制：", ids, "（", z, "），最久 ", note_ago(now, &old), "。寫出為什麼一直卡（缺什麼程式、規則、派工、人），改掉讓下次不會再卡，做完 --proof 附改了什麼；只是一張張催不算"), &bb!("|", ob), None, b"").is_err() {
            continue;
        }
        {
            use std::io::Write as _;
            if let Ok(mut f) = crate::nf::OpenOptions::new().append(true).create(true).open(&rf) {
                let _ = f.write_all(&bb!(k, "\t", r.tn, "\t", n(now), "\n"));
            }
        }
        let tn = r.tn.clone();
        r.say_sub(&bb!("task:", tn, ":rca"), &[&tn, b"--to", &ob, &bb!("巡邏：", chp, n(cnt), " 張卡卡住超過 ", hrs, " 小時（", z, "），開了這張找共同的根因（不是一張張催）")], false);
        let chs = if k.is_empty() { B::new() } else { bb!("#", k, " ") };
        r.say(bb!("開了任務 #", tn, " 找根因：", chs, n(cnt), " 張卡（", z, "）"));
    }
    0
}

/// boss_take: each card no tab has on it TAKE_AGE after it was opened: the supervisor takes it and is told
fn boss_take(r: &mut Run) -> i32 {
    let (ob, ok) = r.sh.boss();
    if !ok {
        return 0;
    }
    let now = r.sh.now();
    for l in lines(&crate::office::scan("take").unwrap_or_default()) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let (id, x) = (fd(&f, 0), fd(&f, 1));
        r.on_card(id);
        let t = r.sh.agent_tab(&ob).unwrap_or_default();
        if r.add(b"take", b"", b"", Some((&ob, &t)), b"").is_err() {
            continue;
        }
        if !t.is_empty() {
            r.take_tab(&t, id);
        }
        let ago = note_ago(now, x);
        r.say_sub(&bb!("task:", id, ":boss"), &[id, b"--to", &ob, &bb!("巡邏：這張卡 ", ago, "開的，到現在都沒有人接，交給主管接：派給該做的格，或不做了收掉")], false);
        r.say(bb!("任務 #", id, " ", ago, "開的，沒人接：交給 ", ob));
    }
    0
}

/// held_nudge: each owner whose tab stopped HELD_IDLE or longer with actions not waiting for anything: told (twice: the supervisor)
fn held(r: &mut Run, hd: &[u8]) -> i32 {
    if hd.iter().all(|&c| c == b'\n') || !r.hc_here() {
        return 0;
    }
    let (ob, ok) = r.sh.boss();
    let ob = if ok { ob } else { B::new() };
    let now = r.sh.now();
    let f = r.td.join("held.tsv");
    let rows: Vec<Vec<&[u8]>> = lines(hd).filter(|l| !l.is_empty()).map(|l| l.split(|&c| c == US).collect()).collect();
    if f.exists() {
        let d = crate::nf::read(&f).unwrap_or_default();
        let mut o = B::new();
        for l in lines(&d) {
            let k = l.split(|&c| c == b'\t').next().unwrap_or(b"");
            if rows.iter().any(|x| fd(x, 3) == k) {
                o.extend_from_slice(&bb!(l, "\n"));
            }
        }
        let tmp = r.td.join("held.tsv.tmp");
        if crate::nf::write(&tmp, &o).is_ok() {
            let _ = crate::nf::rename(&tmp, &f);
        }
    }
    let mut ow: Vec<B> = rows.iter().map(|x| fd(x, 3).to_vec()).collect();
    ow.sort();
    ow.dedup();
    let names: Vec<String> = ow.iter().map(|o| String::from_utf8_lossy(o).into_owned()).collect();
    let nr: Vec<&str> = names.iter().map(|x| x.as_str()).collect();
    let hold = std::env::var("KIT_HELD_IDLE").ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(1800);
    for l in lines(&crate::office::hc_status(&nr)) {
        let g = rd(l, 4);
        let (o, t, st, sm) = (&g[0], &g[1], &g[2], &g[3]);
        if o.is_empty() || !matches!(st.as_slice(), b"done" | b"idle") || !digits(sm) {
            continue;
        }
        let sm = n10(sm) / 1000;
        if now - sm < hold {
            continue;
        }
        let d = crate::nf::read(&f).unwrap_or_default();
        let (mut lt, mut c) = (0i64, 0i64);
        for x in lines(&d) {
            let p: Vec<&[u8]> = x.split(|&c| c == b'\t').collect();
            if fd(&p, 0) == &o[..] {
                lt = awk::num(fd(&p, 1)) as i64;
                c = awk::num(fd(&p, 2)) as i64;
            }
        }
        if now - lt < 3600 {
            continue;
        }
        let mine: Vec<&Vec<&[u8]>> = rows.iter().filter(|x| fd(x, 3) == &o[..]).collect();
        let cnt = mine.len();
        let mut x = B::new();
        for (i, y) in mine.iter().take(5).enumerate() {
            if i > 0 {
                x.extend_from_slice("；".as_bytes());
            }
            x.extend_from_slice(&bb!("#", fd(y, 0), " 行動 ", fd(y, 2), "：", fd(y, 4)));
        }
        if cnt > 5 {
            x.extend_from_slice(&bb!("；還有 ", n(cnt - 5), " 項"));
        }
        let _ = crate::nf::create_dir_all(&r.td);
        {
            use std::io::Write as _;
            if let Ok(mut h) = crate::nf::OpenOptions::new().append(true).create(true).open(&f) {
                let _ = h.write_all(&bb!(o, "\t", n(now), "\t", n(c + 1), "\n"));
            }
        }
        let m = n((now - sm) / 60);
        if c >= 2 && !ob.is_empty() && *o != ob {
            let w = bb!("巡邏：", o, " 停了 ", m, " 分，手上 ", n(cnt), " 項沒在等東西的行動，叫了兩次沒動：請改派或收卡（", x, "）");
            let to = r.sh.agent_tab(&ob).unwrap_or_else(|| ob.clone());
            r.sh.tell_tier("digest", &to, &w, Some(&bb!("held:boss:", o)), None);
            r.say(bb!(o, " 停著叫不動：交給 ", ob, "（", n(cnt), " 項）"));
        } else {
            let w = bb!("巡邏：你停了 ", m, " 分，卡上還有 ", n(cnt), " 項派給你、沒在等東西的行動：", x, "。做完 kit task act N K done --proof 標掉，不做的 kit task act N K drop --why \"為什麼不做\" 收掉（會通知派的格），要等的掛 --wait");
            r.sh.tell_tier("digest", t, &w, Some(&bb!("held:", o)), None);
            r.say(bb!("叫醒 ", o, "：停了 ", m, " 分，", n(cnt), " 項沒在等東西"));
        }
    }
    0
}

/// CHAN_AWK patrol over each channel's log: "channel US id US since US text US nudged within the window US nudges US ago US who
/// asked" of each question no one answered IDLE (you asked: ten minutes) or longer, not a post of a card done
fn chan_scan(r: &Run, idle: i64) -> B {
    let dc = crate::office::scan("done").unwrap_or_default();
    let dc = dc.strip_suffix(b"\n").unwrap_or(&dc).to_vec();
    let cd = r.sh.conf.join("notes/channels");
    let mut names: Vec<B> = crate::nf::read_dir(&cd)
        .map(|it| it.filter_map(|e| e.ok()).filter_map(|e| e.file_name().into_encoded_bytes().strip_suffix(b".tsv").map(|x| x.to_vec())).collect())
        .unwrap_or_default();
    // shortcut: bash's glob sorts by the locale's collation; bytes here (names are a-z 0-9 -: the same but for - in en_US)
    names.sort();
    let now = r.sh.now() as f64;
    let key = |s: &[u8]| awk::fmt(awk::num(s));
    let mut o = B::new();
    for ch in names {
        let f = cd.join(format!("{}.tsv", s(&ch)));
        if !f.is_file() || !valid_name(&ch) {
            continue;
        }
        let d = crate::nf::read(&f).unwrap_or_default();
        let (mut nn, mut nl, mut an): (std::collections::HashMap<String, i64>, std::collections::HashMap<String, f64>, std::collections::HashSet<String>) = Default::default();
        let mut m: Vec<Vec<&[u8]>> = Vec::new();
        for l in lines(&d) {
            let x: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if !digits(fd(&x, 0)) || x.len() < 5 {
                continue;
            }
            match fd(&x, 1) {
                b"nudge" => {
                    *nn.entry(key(fd(&x, 5))).or_default() += 1;
                    nl.insert(key(fd(&x, 5)), awk::num(fd(&x, 0)));
                    continue;
                }
                b"say" | b"reply" => {}
                _ => continue,
            }
            m.push(x.clone());
            if fd(&x, 1) == b"reply" {
                an.insert(key(fd(&x, 5)));
            }
            if fd(&x, 1) == b"say" && crate::office::split_said(fd(&x, 4)) {
                an.insert(m.len().to_string());
            }
        }
        for (i, x) in m.iter().enumerate() {
            let is = (i + 1).to_string();
            let by: &[u8] = if !fd(x, 2).is_empty() { fd(x, 2) } else { fd(x, 3) };
            let w = if by.is_empty() { 600.0 } else { idle as f64 };
            let t = awk::num(fd(x, 0));
            if fd(x, 1) != b"say" || an.contains(&is) || now - t < w || (!by.is_empty() && env("KIT_RS_AS_BASH").is_empty() && (told_only(fd(x, 4)) || said_on_card(r, x))) || index_of(&dc, &bb!(" ", card_no(fd(x, 4)), " ")).is_some() {
                continue;
            }
            let r1 = nl.get(&is).is_some_and(|&v| now - v < w);
            let d = now - t;
            let ago = if d < 60.0 { "剛剛".to_string() } else if d < 3600.0 { format!("{} 分鐘前", awk::fmt(awk::int(d / 60.0))) } else if d < 86400.0 { format!("{} 小時前", awk::fmt(awk::int(d / 3600.0))) } else { format!("{} 天前", awk::fmt(awk::int(d / 86400.0))) };
            o.extend_from_slice(&bb!(ch, [US], is, [US], fd(x, 0), [US], fd(x, 4), [US], if r1 { "1" } else { "0" }, [US], n(nn.get(&is).copied().unwrap_or(0)), [US], ago, [US], by, "\n"));
        }
    }
    o
}
/// (#365 action 4) an agent's words in a channel that ask no one anything: told, not a question left unanswered
fn told_only(x: &[u8]) -> bool {
    x.starts_with("（通知".as_bytes()) || !["？", "?", "嗎", "請", "誰", "幫", "麻煩", "要不要", "想問"].iter().any(|w| crate::sh::index_of(x, w.as_bytes()).is_some())
}
/// (#693) an agent's question that names its card ("[#ch #N] ..."), another cell's words on that card since: answered there, not left
/// (the card is patrolled itself). Nudged five times with eight cells' answers on the card
fn said_on_card(r: &Run, x: &[&[u8]]) -> bool {
    let no = card_no(fd(x, 4));
    if no == b"-" || fd(x, 3).is_empty() {
        return false;
    }
    let d = crate::nf::read(r.td.join(format!("{}.tsv", s(&no)))).unwrap_or_default();
    let on = lines(&d).into_iter().any(|l| {
        let y: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let who = match fd(&y, 1) {
            b"reply" => fd(&y, 3),
            b"hc" => fd(&y, 5), // its cell column is who it was sent to
            _ => return false,
        };
        !who.is_empty() && who != fd(x, 3) && awk::num(fd(&y, 0)) >= awk::num(fd(x, 0))
    });
    on
}
/// CHAN_AWK's cn: "[#ch #N] ..." its N, else -
fn card_no(x: &[u8]) -> B {
    if let Some(r) = x.strip_prefix(b"[#") {
        let k = r.iter().take_while(|&&c| c != b']' && c != b' ').count();
        if k > 0 && r[k..].starts_with(b" #") {
            let q = &r[k + 2..];
            let d = q.iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 0 && q.get(d) == Some(&b']') {
                return q[..d].to_vec();
            }
        }
    }
    b"-".to_vec()
}

/// --nudge: each channel question to its lead (nudged twice: the supervisor), each card to who should move it, through kit task say
fn nudge(r: &mut Run, idle: i64, out: &[u8]) -> i32 {
    let ttl = n(idle * 60);
    std::env::set_var("TELL_TTL", s(&ttl));
    let (ob, bok) = r.sh.boss();
    let co = chan_scan(r, idle * 60);
    for l in lines(&co) {
        let f = rd(l, 8);
        let (ch, id, x, rr, nd) = (&f[0], &f[1], &f[3], &f[4], &f[5]);
        if rr != b"0" {
            continue;
        }
        let cl = chan_lead(r, ch);
        let (mut a, mut w) = (cl.clone(), bb!("巡邏：#", ch, " 的問題還沒回：", x, "（回：kit channel reply ", ch, " ", id, " '…'）"));
        if n10(nd) >= 2 && bok {
            a = ob.clone();
            w = bb!("巡邏：#", ch, " 的問題 #", id, " 提醒 ", cl, " ", nd, " 次都沒動（", x, "），請改派或決定");
        }
        if r.chan_add(ch, b"nudge", &w, id).is_err() {
            continue;
        }
        let t = r.sh.agent_tab_in(&a, ch);
        match t {
            Some(t) if r.hc_here() && r.sh.tell_tier("digest", &t, &w, Some(&bb!("chan:", ch, ":", id)), Some(&s(&ttl))) => r.say(bb!("#", ch, " 的問題 #", id, "：提醒 ", a, "（", t, "）")),
            _ => r.warn(bb!("#", ch, " 的問題 #", id, "：沒送到 ", a)),
        }
    }
    if out.iter().all(|&c| c == b'\n') {
        return 0;
    }
    let mut last = 0;
    let stop = super::all::stopped(r.sh); // (#962)
    for l in lines(out) {
        let f = rd(l, 12);
        let (id, why, x, z, rr, nd, my) = (&f[0], &f[1], &f[3], &f[4], &f[5], &f[6], &f[8]);
        if rr != b"0" || why == b"ask" {
            last = 0;
            continue;
        }
        if stop.as_ref().is_some_and(|x| x.holds(r.sh, id, &crate::nf::read(r.td.join(format!("{}.tsv", s(id)))).unwrap_or_default(), if my.contains(&b',') || my.contains(&b'|') { b"" } else { my })) {
            last = 0;
            continue;
        }
        let key = bb!("task:", id, ":patrol");
        // (#748) an idle card: its actions waiting on nothing named, so its owner knows what to finish or wait (the card's line
        // is still known by the words before them)
        let q = if why == b"idle" && !my.is_empty() { bb!("巡邏：", z, "，現在卡在哪？（行動 ", my, " 沒在等什麼：做完、drop，或加 --wait／--after）") } else { bb!("巡邏：", z, "，現在卡在哪？") };
        if matches!(why.as_slice(), b"act" | b"overdue") && (crate::card::unbound_management(my, b"") || r.sh.management_redirect(my).is_some()) {
            continue;
        }
        last = if why == b"meet" {
            let (m, ags) = match my.iter().position(|&c| c == b'|') {
                Some(i) => (my[..i].to_vec(), my[i + 1..].to_vec()),
                None => (my.clone(), my.clone()),
            };
            let mut go = || -> R<()> {
                r.task_n(id)?;
                r.notice(&q, &ags)?;
                let al: Vec<B> = ags.split(|&c| c == b',').filter(|g| !g.is_empty()).map(|g| g.to_vec()).collect();
                let (_, ml) = r.meet_send(x, &al, "", false);
                r.say(bb!("任務 #", r.tn, " 會議 #", m, " 再問一次：", x));
                r.say(ml);
                Ok(())
            };
            match go() {
                Ok(()) => 0,
                Err(Stop::Die(_, m)) => {
                    r.warn(m);
                    1
                }
                Err(_) => 1,
            }
        } else if let Some(m) = matches!(why.as_slice(), b"act" | b"overdue").then(|| crate::office::machine_off(r.sh, my)).flatten() {
            // (#693, #1265: a laptop asleep, its cell asked twice, then the supervisor told it does not move) no one there to answer:
            // on the card, once a day; off over a day: the supervisor, once a day
            let w = bb!("巡邏：", z, "，", my, " 那台（", m, "）連不上，連上了再問");
            let ago = r.task_n(id).ok().and_then(|_| lines(&r.data()).filter_map(|l| { let (f, ok) = fields(l); (ok && f[1] == b"notice" && f[4] == w.as_slice()).then(|| r.sh.now() - n10(f[0])) }).last());
            if ago.is_some_and(|t| t < 86400) {
                last = 0;
                continue;
            }
            let c = if ago.is_some_and(|t| t < 2 * 86400) && bok { r.say_sub(&key, &[id, b"--to", &ob, &bb!("巡邏：", z, "，", my, " 那台（", m, "）連不上超過一天，請改派或決定")], true) } else { 0 };
            if r.notice(&w, b"").is_ok() { c } else { 1 }
        } else if matches!(why.as_slice(), b"unreachable" | b"no_agent" | b"goal_overdue") && bok {
            r.say_sub(&key, &[id, b"--to", &ob, &q], true)
        } else if matches!(why.as_slice(), b"act" | b"overdue") && !my.is_empty() && !crate::office::tab_states(&[&s(my)]).ends_with(b"\tlive\n") && bok {
            r.say_sub(&key, &[id, b"--to", &ob, &q], true)
        } else if n10(nd) >= 2 && bok && matches!(why.as_slice(), b"act" | b"overdue") && crate::relaunch::state_of(r.sh, my).is_some_and(|s| s == b"working") {
            0 // (#693: a chat cell at work on its line handed over as not moving, twice in two days) at work now: looked at again next patrol
        } else if n10(nd) >= 2 && bok {
            let who: &[u8] = if my.is_empty() || why == b"idle" { "接的人".as_bytes() } else { my };
            r.say_sub(&key, &[id, b"--to", &ob, &bb!("巡邏：#", id, " 提醒 ", who, " ", nd, " 次都沒動（", z, "：", x, "），請改派或決定")], true)
        } else if matches!(why.as_slice(), b"act" | b"overdue" | b"user") && !my.is_empty() {
            r.say_sub(&key, &[id, b"--to", my, &q], true)
        } else {
            r.say_sub(&key, &[id, &q], true)
        };
    }
    last
}

/// chan_lead NAME : its lead=, else the first of its agents=, else the supervisor
fn chan_lead(r: &Run, ch: &[u8]) -> B {
    let k = crate::Kit { conf: r.sh.conf.clone(), now: 0.0 };
    crate::office::chan_lead(&k, r.sh, ch)
}

#[cfg(test)]
mod t {
    #[test]
    fn layout_mods() {
        let d = std::env::temp_dir().join(format!("kit-layout-mods-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        for m in ["kit", "toast"] {
            crate::nf::create_dir_all(d.join("mods").join(m)).unwrap();
            crate::nf::write(d.join("mods").join(m).join("main.js"), "").unwrap();
        }
        crate::nf::create_dir_all(d.join("mods/trend/.view")).unwrap(); // a folder left without its main.js still counts as gone
        crate::nf::create_dir_all(d.join("layouts")).unwrap();
        crate::nf::write(d.join("layouts/a.json"), r#"{"id":"root","children":[{"id":"k","content":{"mod":"kit"}},{"id":"t","content":{"mod":"trend","props":{"role":"toggle"}}},{"id":"p","children":[{"id":"t2","content":{"mod":"trend"}}]},{"content":{"mod":"toast{\"title\":\"x\"}"}}]}"#).unwrap();
        crate::nf::write(d.join("layouts/b.json"), r#"{"id":"root","content":{"mod":"kit"}}"#).unwrap();
        crate::nf::write(d.join("layouts/c.json.bak"), r#"{"content":{"mod":"gone"}}"#).unwrap();
        assert_eq!(super::layout_mods_missing(&d), vec![(b"a.json".to_vec(), b"trend".to_vec())]);
        let _ = crate::nf::remove_dir_all(&d);
    }

    #[test]
    fn tabs_named_after_their_agent() {
        // (#601) herdr-app ls: an unnamed tab (its place, 9), one named after its program and one with it in brackets get their cell's agent; a name a
        // person gave, a tab of two cells, a cell with no agent, and one already named so stay
        let ls = r#"{"spaces": [{"name": "w", "tabs": [
          {"id": "ta", "name": "9", "terminals": [{"terminal": "t1", "app": "claude-code"}]},
          {"id": "tb", "name": "Claude Code", "terminals": [{"terminal": "t2", "app": "claude-code"}]},
          {"id": "tc", "name": "qt-app 桌面", "terminals": [{"terminal": "t3", "app": "claude-code"}]},
          {"id": "td", "name": "4", "terminals": [{"terminal": "t4", "app": "claude-code"}, {"terminal": "t5", "app": null}]},
          {"id": "te", "name": "5", "terminals": [{"terminal": "t6", "app": null}]},
          {"id": "tf", "name": "boss", "terminals": [{"terminal": "t7", "app": "claude-code"}]},
          {"id": "tg", "name": "herdr-design（Claude Code）", "terminals": [{"terminal": "t8", "app": "claude-code"}]},
          {"id": "th", "name": "boss (Claude Code)", "terminals": [{"terminal": "t9", "app": "claude-code"}]}]}]}"#;
        let lv = crate::json::Doc::parse(ls.as_bytes()).unwrap().leaves();
        let role = |t: &[u8]| match t { b"t1" => Some(b"herdr-kit-architecture".to_vec()), b"t2" => Some(b"security".to_vec()), b"t3" => Some(b"qt-app".to_vec()), b"t4" => Some(b"boss".to_vec()), b"t7" => Some(b"boss".to_vec()), b"t8" => Some(b"herdr-design".to_vec()), b"t9" => Some(b"boss".to_vec()), _ => None };
        let got: Vec<(String, String)> = super::tab_renames(&lv, role).into_iter().map(|(a, b)| (s(&a), s(&b))).collect();
        assert_eq!(got, vec![("ta".into(), "herdr-kit-architecture".into()), ("tb".into(), "security".into()), ("tg".into(), "herdr-design".into()), ("th".into(), "boss".into())]);
    }

    #[test]
    fn disk_folders_to_clear() {
        // (#785) df -Pk: the available and the size; cargo's targets not built since then, not .ci's, not a folder of the
        // same name without cargo's tag, not one built since
        let o = b"Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 482797652 427874248 1048576 100% /System/Volumes/Data\n";
        assert_eq!(super::df_parse(o), Some((1048576, 482797652)));
        assert_eq!(super::df_parse(b"Filesystem 1024-blocks\n"), None);
        let d = std::env::temp_dir().join(format!("kit-disk-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        let tag = b"Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by cargo.\n";
        for t in ["a/target", "b-wt/x/target", ".ci/c/target", "e/target"] {
            crate::nf::create_dir_all(d.join(t).join("debug/deps")).unwrap();
            crate::nf::write(d.join(t).join("CACHEDIR.TAG"), tag).unwrap();
        }
        crate::nf::create_dir_all(d.join("f/target/debug")).unwrap();
        crate::nf::write(d.join("f/target/CACHEDIR.TAG"), b"Signature: 8a477f597d28d172789f06886806bc55\n").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        let mut v = Vec::new();
        super::stale_targets(&d, 3, later, &mut v);
        v.sort();
        assert_eq!(v, vec![d.join("a/target"), d.join("b-wt/x/target"), d.join("e/target")]);
        let mut v = Vec::new();
        super::stale_targets(&d, 3, std::time::SystemTime::now() - std::time::Duration::from_secs(3600), &mut v);
        assert!(v.is_empty());
        let _ = crate::nf::remove_dir_all(&d);
    }

    #[test]
    fn a_weekly_limit_resets_on_its_day() {
        // 2026-12-15 06:49 Taipei (22:49 UTC the 14th); the weekly limit's "Dec 16, 2pm (UTC)": 2026-12-16 14:00 UTC
        let since = 1797288594;
        assert_eq!(super::reset_at(b"Dec 16, 2pm (UTC)", since), Some(1797429600));
        assert_eq!(super::reset_at(b"2pm (UTC)", since), Some(1797256800 + 86400));
        // a day in January seen in December: next year's
        assert_eq!(super::reset_at(b"Jan 2, 1am (UTC)", since), Some(1798851600));
        assert_eq!(super::days_from_civil(1970, 1, 1), 0);
        assert_eq!(super::civil_year(super::days_from_civil(2026, 12, 31)), 2026);
        // (#601) the limit's screen, on every machine (Windows' patrol too)
        let lim = "  ⎿ You've hit your weekly limit · resets Dec 16, 2pm (UTC)\n\n❯ \n";
        assert_eq!(super::limit_screen(lim.as_bytes()), Some(b"Dec 16, 2pm (UTC)".to_vec()));
        assert_eq!(super::limit_screen(format!("{lim}⏺ 好了\n").as_bytes()), None);
        // (#809 12/20: win-build/t18 had gone on, still 停擺 an hour later) Claude on Windows draws ●
        assert_eq!(super::limit_screen(format!("{lim}● 前兩輪因為額度用完被打斷\n").as_bytes()), None);
        assert_eq!(super::limit_screen(format!("{lim}                ● high · /effort\n").as_bytes()), Some(b"Dec 16, 2pm (UTC)".to_vec()));
        assert_eq!(super::limit_screen("What do you want to do?\n❯ 1. Stop and wait for limit to reset\n".as_bytes()), Some(Vec::new()));
        assert_eq!(super::reset_at(b"2pm (UTC)", since), super::reset_at(b"2pm (GMT)", since));
    }
    use super::*;
    #[test]
    fn a_running_cells_deleted_folder_is_made_again() {
        let d = std::env::temp_dir().join(format!("kit-gone-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        for (t, pid) in [("t1", "11"), ("t2", "22")] {
            crate::nf::create_dir_all(d.join("tabs").join(t)).unwrap();
            crate::nf::write(d.join("tabs").join(t).join("tab.tsv"), format!("agent\treviewer\ndir\t{}\npid\t{pid}\n", d.join(format!("w{t}")).display())).unwrap();
        }
        let got = dir_gone(&d.join("tabs"), |t| t.ends_with(b"pid\t11\n"));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, b"t1".to_vec());
        assert!(d.join("wt1").is_dir() && !d.join("wt2").exists());
        assert!(dir_gone(&d.join("tabs"), |_| true).iter().all(|x| x.0 == b"t2".to_vec()));
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn an_old_question_just_taken_is_not_put_back() {
        // (t10v on 76653122) asked 20 minutes ago, taken now: a patrol running then leaves it to the one answering;
        // one left half answered 20 minutes ago goes back
        let d = std::env::temp_dir().join(format!("kit-take-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        crate::nf::create_dir_all(&d).unwrap();
        let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(1200);
        for q in ["q1", ".taking-q2"] {
            crate::nf::write(d.join(q), "x\n").unwrap();
            crate::nf::File::options().write(true).open(d.join(q)).unwrap().set_modified(ago).unwrap();
        }
        assert!(crate::pend_ans::take(&d, b"q1").is_some());
        assert_eq!(put_back(&d), vec![b"q2".to_vec()]);
        assert!(d.join(".taking-q1").exists() && !d.join("q1").exists() && d.join("q2").exists());
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn review_moved() {
        // (#275) review-moved: whose it was and whom kit gave it; a line of before (card, action) the reviewer's and the backup's
        let m = moved_rows(b"12\t3\tm1/t3\tt9\n7\t1\n\nx\t1\n", b"t3", b"qa");
        assert_eq!(m, vec![(b"12".to_vec(), b"3".to_vec(), b"m1/t3".to_vec(), b"t9".to_vec()), (b"7".to_vec(), b"1".to_vec(), b"t3".to_vec(), b"qa".to_vec())]);
        // the owners of the open actions: given on, done (and given on after: still done); the card done: none
        let c = "1\tnew\ta\tt1\t卡\t\n2\tact\ta\tt1\t審 x\t|t3\n3\tact\ta\tt1\t自己的\t\n4\tact\ta\tt1\t第三\t|t2\n5\tgive\t\t\t審 x\t1|t9\n6\tactdone\ta\tt1\t第三\t3\n7\tgive\t\t\t第三\t3|t5\n";
        let o = open_owners(c.as_bytes()).unwrap();
        assert_eq!(o.into_iter().collect::<Vec<_>>(), vec![(1, b"t9".to_vec())]);
        assert!(open_owners(format!("{c}8\tset\ta\tt1\tdone\tstate\n").as_bytes()).is_none());
    }
    #[test]
    fn read_us() {
        assert_eq!(rd(b"1\x1f2\x1f", 3), vec![b"1".to_vec(), b"2".to_vec(), b"".to_vec()]);
        assert_eq!(rd(b"1\x1f2\x1f3\x1f", 2), vec![b"1".to_vec(), b"2\x1f3\x1f".to_vec()]);
        assert_eq!(rd(b"1\x1f2\x1f", 2), vec![b"1".to_vec(), b"2".to_vec()]);
        assert_eq!(rd(b"1\x1f\x1f", 2), vec![b"1".to_vec(), b"".to_vec()]);
        assert_eq!(card_no("[#ops #12] 開工：x".as_bytes()), b"12".to_vec());
        assert_eq!(card_no(b"[#ops] x"), b"-".to_vec());
    }
    #[test]
    fn pr_checks_judged() {
        let h = "3328e69aa0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5";
        let run = |n: &str, st: &str, c: &str| format!(r#"{{"__typename":"CheckRun","completedAt":"","conclusion":"{c}","detailsUrl":"https://x/1","name":"{n}","startedAt":"","status":"{st}","workflowName":"CI"}}"#);
        let ctx = |n: &str, st: &str| format!(r#"{{"__typename":"StatusContext","context":"{n}","startedAt":"","state":"{st}","targetUrl":""}}"#);
        let j = |cs: &[String]| format!(r#"{{"headRefOid":"{h}","statusCheckRollup":[{}]}}"#, cs.join(",")).into_bytes();
        let st = |cs: &[String], sha: &str| pr_state(&j(cs), sha.as_bytes());
        // all green; SKIPPED and NEUTRAL count as green; a status that passed too
        assert_eq!(st(&[run("build", "COMPLETED", "SUCCESS"), run("test", "COMPLETED", "SUCCESS")], "3328e69"), Some(PrChecks::Green));
        assert_eq!(st(&[run("a", "COMPLETED", "SKIPPED"), run("b", "COMPLETED", "NEUTRAL"), ctx("c", "SUCCESS")], "3328E69AA"), Some(PrChecks::Green));
        // one still running or queued, a status pending: not yet
        assert_eq!(st(&[run("build", "COMPLETED", "SUCCESS"), run("test", "IN_PROGRESS", "")], "3328e69"), Some(PrChecks::Wait));
        assert_eq!(st(&[run("test", "QUEUED", "")], "3328e69"), Some(PrChecks::Wait));
        assert_eq!(st(&[ctx("ci", "PENDING")], "3328e69"), Some(PrChecks::Wait));
        // no checks yet: not yet
        assert_eq!(st(&[], "3328e69"), Some(PrChecks::Wait));
        assert_eq!(pr_state(format!(r#"{{"headRefOid":"{h}"}}"#).as_bytes(), b"3328e69"), Some(PrChecks::Wait));
        // a red one (others still running): red, named
        assert_eq!(st(&[run("build", "COMPLETED", "FAILURE"), run("test", "IN_PROGRESS", "")], "3328e69"), Some(PrChecks::Red("build（FAILURE）".into())));
        assert_eq!(st(&[run("a", "COMPLETED", "CANCELLED"), ctx("b", "ERROR")], "3328e69"), Some(PrChecks::Red("a（CANCELLED）、b（ERROR）".into())));
        // the head moved: the new head, whatever the checks
        assert_eq!(st(&[run("build", "COMPLETED", "SUCCESS")], "1234567"), Some(PrChecks::Moved(h.into())));
        // not gh's JSON: nothing
        assert_eq!(pr_state(b"error", b"3328e69"), None);
        assert_eq!(pr_state(b"{}", b"3328e69"), None);
    }
    #[test]
    fn pr_keys() {
        assert_eq!(pr_key(b"pr/jay-w/agent.kit/12@3328e69"), Some((&b"jay-w/agent.kit"[..], &b"12"[..], &b"3328e69"[..])));
        for k in [&b"pr/12@3328e69"[..], b"pr/o/r/012@3328e69", b"pr/o/r/12@332", b"pr/o/r/12@xyz1234", b"pr/o/r/x/12@3328e69", b"pr/o/.r/12@3328e69", b"pr/-o/r/12@3328e69", b"pr/o/r/12", b"3328e69"] {
            assert_eq!(pr_key(k), None, "{}", s(k));
        }
        assert_eq!(super::super::ev::pr_short(b"pr/o/r/12@3328e69aa0b1"), b"pr/o/r/12@3328e69".to_vec());
    }
    #[test]
    fn rca_not_on_jaywait_or_held() {
        for w in [&b"jaywait"[..], b"held", b"ask", b"timeup", b"unwired", b"splitx", b"assigned", b"repeat"] {
            assert!(rca_skip(w), "{}", s(w));
        }
        for w in [&b"idle"[..], b"act", b"overdue", b"meet", b"user", b"no_agent", b"unreachable", b"goal_overdue"] {
            assert!(!rca_skip(w), "{}", s(w));
        }
        // three cards of one channel, long ago, each only waiting on jay or held: no root-cause card, nothing kept
        let d = crate::os::mktemp_d("kit-rca-test").unwrap();
        let td = d.join("notes/tasks");
        crate::nf::create_dir_all(&td).unwrap();
        for n in 1..=3 {
            crate::nf::write(td.join(format!("{n}.tsv")), format!("1\tnew\t\t\t卡 {n}\tqt-app\n1\ttake\tdev\tt7\t\t\n")).unwrap();
        }
        let sh = Sh::new(d.clone());
        let mut r = Run::new(&sh, true, true);
        let out = "1\x1fjaywait\x1f1\x1f要你決定\n2\x1fheld\x1f1\x1f停著\n3\x1fjaywait\x1f1\x1f要你按\n";
        assert_eq!(rca(&mut r, out.as_bytes()), 0);
        assert!(!td.join("rca.tsv").exists() && !td.join("4.tsv").exists());
        crate::nf::remove_dir_all(&d).unwrap();
    }
}

/// check_answer : P's --check run now; passed: answered 做好了 from check, what it found; Err: why not (a partial one: its progress)
pub(crate) fn check_answer(r: &mut Run, p: &crate::pending::Item) -> Result<B, B> {
    crate::pend_ans::pend_check(r, p)?;
    if r.kit_sub(&[b"pending", b"answer", &p.id, b"--", "做好了".as_bytes()], &[("KIT_ANSWER_FROM", b"check"), ("-KIT_TASKS_HERE", b"")], false, false) != 0 {
        return Err("檢查過了，答「做好了」卻沒成功".as_bytes().to_vec());
    }
    Ok(if p.chkwhat.is_empty() { "做好了".as_bytes().to_vec() } else { p.chkwhat.clone() })
}
