//! (#492 §5) kit office patrol restarts this machine's agents that a kit change needs restarted (relaunch.tsv: kit add / rm,
//! kit run), the way the Kit mod does it (herdr-jay mods/kit relaunch.js, context.js): only while it waits (idle, done) at an
//! empty prompt; its own quit (/exit, then Enter for Claude's menu); its shell back; the resume line it printed checked against
//! the conversation it had; then kit tab resume types it (the same conversation, through kit open: the tab keeps its copy).
//! Only a Claude in a tab kit open started (tabs/<tab>/tab.tsv), only this machine's: never another machine's tab (no hc exec
//! there; office relaunch-run is not on peer.rs's list, so no other machine can ask for it). Never one with a background
//! shell (Claude's run_in_background, Monitor: its shell-snapshots shells under it) or setup test, install-hold swap, ci-heavy
//! under it; at a prompt (a permission, the trust question, AskUserQuestion) or with words in its input box; root's
//! (server-root, /root); or whenever something can't be read (not sure: not restarted). No "restart it after N minutes":
//! it waits for the agent to stop. A tab at most once an hour; a try that failed is never tried again for that program
//! (kit status lists it red). One stopped at its usage limit (#809) is different: it does nothing more on that login, so a move
//! onto a token with room waits for no background work (install-hold swap alone), words in its box are kept and the box
//! emptied, it is tried again every 5 minutes, and once moved it is told to go on until it does (go_on, keep). Who does it (the Kit mod not at the same tab): kit status --json lists the rows this patrol
//! owns with "by": "patrol" and no "tool" (the Kit mod's relaunchFromKit skips a row without one); the others as before. On unless office.conf relaunch.patrol=off; on macOS by
//! default only claude-token's rows and the tabs kit open itself runs in (scope), the Kit mod in the window does the others
//! (relaunch.patrol=on: all of them). Windows: the same code (hc, the processes under it from Toolhelp and their
//! command lines, kit tab resume's PowerShell line).
use crate::llm::{does, Llm};
use crate::sh::{cat, json_s, leaves, n10, p, s, Sh, B};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

const HOUR: i64 = 3600;
/// (#589) runs at once on a machine
const AT_ONCE: usize = 2;
/// a run's lock taken under 5 minutes ago (older: its run gone wrong, taken away), its run (LOCK/pid; no number
/// in it: being written, taken as there) still there (#492
/// 12/26: two runs went away, their two locks kept the fifteen after them waiting 8 minutes)
pub(crate) fn fresh(lk: &std::path::Path) -> bool {
    crate::nf::read(lk.join("pid")).map_or(true, |x| self::s(&x).trim().parse::<u32>().is_err() || crate::pending::alive(x.trim_ascii())) && lk.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 300)
}
/// what under it means it must not be closed now: Claude's Bash and Monitor shells (run_in_background left running), and
/// the long jobs that must not be cut (setup test, install-hold swap, ci-heavy)
pub(crate) const MARKS: [&str; 5] = ["shell-snapshots", "ci-heavy", "install-hold", "setup test", "setup-test"];

/// one tab's line in relaunch/<tab>: the program listed (pid), since when (its first look), what it needs; the last try (at,
/// the program it was at, ok | fail | skip | doing, its words); why it waits now
#[derive(Default, Clone, PartialEq)]
pub(crate) struct St {
    pub pid: B,
    pub since: i64,
    pub what: B,
    pub at: i64,
    pub tpid: B,
    pub res: B,
    pub rwhy: B,
    pub why: B,
}

fn dir(sh: &Sh) -> PathBuf {
    sh.conf.join("relaunch")
}
pub(crate) fn load(sh: &Sh, a: &[u8]) -> St {
    let d = crate::nf::read(dir(sh).join(p(a))).unwrap_or_default();
    let l = d.split(|&c| c == b'\n').next().unwrap_or(b"");
    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
    let g = |i: usize| f.get(i).map(|x| x.to_vec()).unwrap_or_default();
    St { pid: g(0), since: n10(&g(1)), what: g(2), at: n10(&g(3)), tpid: g(4), res: g(5), rwhy: g(6), why: g(7) }
}
fn save(sh: &Sh, a: &[u8], st: &St) {
    let d = dir(sh);
    let _ = crate::nf::create_dir_all(&d);
    let w = |x: &[u8]| -> B { x.iter().map(|&c| if matches!(c, b'\t' | b'\n' | b'\r') { b' ' } else { c }).collect() };
    let l = cat(&[&st.pid, b"\t", st.since.to_string().as_bytes(), b"\t", &w(&st.what), b"\t", st.at.to_string().as_bytes(), b"\t", &st.tpid, b"\t", &st.res, b"\t", &w(&st.rwhy), b"\t", &w(&st.why), b"\n"]);
    let (f, t) = (d.join(p(a)), d.join(format!(".{}.{}", s(a), std::process::id())));
    if crate::nf::write(&t, &l).and_then(|_| crate::nf::rename(&t, &f)).is_err() {
        let _ = crate::nf::remove_file(&t);
    }
}
pub(crate) fn lock(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!("{}.lock", s(a)))
}
/// (#492 actions 144, 145) relaunch/.now-TAB: its program's pid, a restart asked for now (kit tab relaunch TAB --now: jay, or
/// the tab itself). Not held back by the hour, a failed try, its subagents at work or the Kit mod's "you are in that tab";
/// a prompt, words in its box, background shells, not idle still hold it. Gone once a try starts (one try per asking)
fn now_path(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!(".now-{}", s(a)))
}
pub(crate) fn asked_now(sh: &Sh, a: &[u8], pid: &[u8]) -> bool {
    !pid.is_empty() && crate::nf::read(now_path(sh, a)).is_ok_and(|x| x.trim_ascii() == pid)
}
const PARKED: &str = "它接在 Claude 的背景工作清單上：打 /exit 只會退回清單、關不掉。要到那一格自己關掉再接回";
/// (#1434) program PID shows a session of Claude's background list
fn parked(tool: &[u8], pid: &[u8]) -> bool {
    does(tool, Llm::parks_jobs) && !pid.is_empty() && pid.iter().all(u8::is_ascii_digit) && crate::hooks::claude_parked(pid) != *pid
}
/// swap.rs's, and A's row no longer here: a window's Kit mod would quit GPT, and Claude be back
fn renew(sh: &Sh, a: &[u8], tool: &[u8], now: bool) -> Result<&'static str, String> {
    let r = crate::swap::renew(sh, a, now)?;
    crate::addrm::relaunch_put(&sh.conf.join("relaunch.tsv"), &cat(&[a, b"\t", tool, b"\t-\t999999999\n"]));
    Ok(r)
}
const TUSE: &str = "用法：kit tab relaunch <分頁> [--now [--ask <站長答過的題名>]]";
/// kit tab relaunch TAB [--now]: TAB (a tab of this machine kit open started) put in relaunch.tsv, its own reason kept when
/// listed; --now: asked for now (now_path). Who restarts it is as before (this patrol, or the Kit mod in the window)
pub fn tab_main(a: &[B]) -> i32 {
    let die = |m: &str| {
        crate::sh::put(true, format!("kit: {m}\n").as_bytes());
        1
    };
    if crate::fence::caller_is_sandboxed() {
        return die(crate::fence::BOXED_TAB_CONTROL);
    }
    let (t, now, ask) = match a {
        [t] => (t, false, None),
        [t, f] if f == b"--now" => (t, true, None),
        [t, f, g, id] if f == b"--now" && g == b"--ask" && !id.is_empty() => (t, true, Some(id)),
        _ => return die(TUSE),
    };
    if let Some(m) = crate::agents::tab_bad(t) {
        return die(&s(&m));
    }
    let sh = Sh::new(crate::Kit::from_env().conf);
    if !sh.tab_dir(t).join("tab.tsv").is_file() {
        return die(&format!("這台沒有 {} 這一格（kit open 開的格才排得了重開）", s(t)));
    }
    let tool = sh.tab_get(t, b"tool");
    let Some(pid) = live_pid(&sh, t) else {
        return die(&format!("{} 的程式不在了，不用重開", s(t)));
    };
    // (#1466: it said queued, and nobody ever restarts one shown out of Claude's background list) said now, nothing queued
    if parked(&tool, &pid) && get(&sh, t).is_none_or(|g| !at_lim(&g, &screen(&sh, t))) {
        return die(&format!("{} {}（claude agents --json 看是哪一段，claude stop <那段> 會留著對話），沒有排", s(t), PARKED));
    }
    if ask.is_none() && crate::swap::gpt_in(&sh, t) {
        return match crate::swap::renews(&sh, t).and_then(|()| renew(&sh, t, &tool, now)) {
            Ok(m) => {
                crate::sh::put(false, format!("kit：{} {m}\n", s(t)).as_bytes());
                0
            }
            Err(e) => die(&format!("{}：{e}", s(t))),
        };
    }
    if let Some(id) = ask {
        if !does(&tool, Llm::has_auto_mode) || sh.root_cell(t) {
            return die("--ask 只給這台 kit open 開的 Claude 格");
        }
        if cfg!(windows) && crate::pending::needs_sign(id) {
            return die(&format!("{} 是要簽章的題，Windows 這台驗不了簽章：請 Mac 或 Linux 那台的格做這件事", s(id)));
        }
        let Ok(r) = answered(&sh, t, id) else {
            return die(&format!("問不到放任務卡那台（{}），不知道站長答了沒：等一下再跑一次", s(&sh.office_get("tasks"))));
        };
        let Some((_, said)) = r else {
            return die(&format!("一天內站長沒有對 {} 答「可以」（要 {} 自己掛的題；要簽章的題還要驗得過簽章）：先 kit pending add 問他", s(id), s(t)));
        };
        if crate::nf::create_dir_all(dir(&sh)).and_then(|_| crate::nf::write(ask_path(&sh.conf, t), cat(&[format!("{}\t", sh.now()).as_bytes(), &pid, b"\t0\t0\t", id, b"\t", &said, b"\n"]))).is_err() {
            return die("寫不了 relaunch/ 的記號");
        }
    }
    let f = sh.conf.join("relaunch.tsv");
    let old = crate::nf::read(&f).unwrap_or_default();
    let had = crate::sync_files::records(&old).into_iter().find_map(|l| {
        let x: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        (x.first() == Some(&t.as_slice()) && x.get(3).map(|p| p.trim_ascii()) == Some(pid.as_slice())).then(|| x.get(2).unwrap_or(&&b""[..]).to_vec())
    });
    let what = had.filter(|w| !w.is_empty()).unwrap_or_else(|| "kit tab relaunch 排的".as_bytes().to_vec());
    crate::addrm::relaunch_put(&f, &cat(&[t, b"\t", &tool, b"\t", &what, b"\t", &pid, b"\n"]));
    if now && crate::nf::create_dir_all(dir(&sh)).and_then(|_| crate::nf::write(now_path(&sh, t), cat(&[&pid, b"\n"]))).is_err() {
        return die("寫不了 relaunch/ 的記號");
    }
    patrol(&sh); // (#633) idle (or --now) restarted there and then, not at the next patrol; held: the patrol tries again
    // (a Mac's patrol leaves these to the window: where none is open, nothing would come of it)
    let who = if mine(&sh, t, &tool, &what) { "" } else { "。這台的巡邏不做這種重開（office.conf 的 relaunch.patrol），等 Herdr 視窗的 Kit 面板做；視窗沒開就不會動" };
    crate::sh::put(false, format!("kit：排了重開 {}{}{who}\n", s(t), if now { "（現在：不等你離開那格、不等子 agent 做完；停在提示上、輸入框有字或有背景 shell 還是不動）" } else { "（閒著才重開）" }).as_bytes());
    0
}

// ---------- (#1120) a command jay's answer allows: prompts as before for that restart ----------
/// relaunch/.ask-TAB: when, the program's pid then, when it was last told to go on, how often, the question, his answer
fn ask_path(conf: &Path, a: &[u8]) -> PathBuf {
    conf.join("relaunch").join(format!(".ask-{}", s(a)))
}
/// how long after it was asked for a start of TAB prompts instead of refusing (seconds)
const ASK: i64 = 3600;
/// TAB started now prompts as it did before (kit tab relaunch TAB --now --ask ID within the hour). Not a looser setting: what
/// asked then asks now, and only jay answers a prompt
pub(crate) fn ask_on(conf: &Path, a: &[u8]) -> bool {
    crate::nf::read(ask_path(conf, a)).is_ok_and(|d| (0..=ASK).contains(&(crate::Kit::from_env().now as i64 - n10(d.split(|&c| c == b'\t').next().unwrap_or(b"")))))
}
/// what jay said yes to: his last answer (App or phone, not one a default gave) to question ID that tab A itself asked, within a
/// day, if it is YES → the question, the answer. Anything else he answered: None, as not answered (t9). One a signature is
/// needed for (del-, sec-…, pending::needs_sign): only with a good one (t9: ask_go tells the agent he said so, and auto mode
/// takes that for his word; anyone here can write a row)
const YES: [&str; 2] = ["可以", "同意"];
/// the cards (and so the questions) on another machine (tasks=): A's rows are there too, under <this machine>/A. That machine is
/// asked, by this one: a message a tab here could write is never taken for one. Err: it could not be asked (not: not answered)
fn answered(sh: &Sh, a: &[u8], id: &[u8]) -> Result<Option<(B, B)>, ()> {
    let d = crate::nf::read(sh.conf.join("decisions.log")).unwrap_or_default();
    let mut r: Vec<Vec<B>> = d.split(|&c| c == b'\n').map(|l| l.split(|&c| c == b'\t').map(<[u8]>::to_vec).collect::<Vec<B>>()).filter(|f| f.get(5).is_some_and(|t| t == a)).collect();
    let (on, me) = (sh.office_get("tasks"), sh.office_get("machine"));
    if !on.is_empty() && on != me {
        r.extend(far_rows(&crate::task_w::far::far_pend_one(sh, id), &cat(&[&me, b"/", a])).ok_or(())?);
    }
    Ok(said(&r, id, sh.now(), &mut |m, g| pinned(m, g)))
}
/// the answers to tab TAB's questions in a kit pending --json J of the cards' machine, as rows of decisions.log; TAB is
/// <machine>/<tab>, the whole of it the same: that machine's own t2 is not this one's. None: J is not one
fn far_rows(j: &[u8], tab: &[u8]) -> Option<Vec<Vec<B>>> {
    let mut m = std::collections::BTreeMap::<i64, std::collections::HashMap<B, B>>::new();
    let l = leaves(j);
    if !l.iter().any(|(k, _)| k.first().is_some_and(|x| x == b"answered")) {
        return None;
    }
    for (k, v) in l {
        if let [x, i, f] = &k[..] {
            if x == b"answered" {
                m.entry(n10(i)).or_default().insert(f.clone(), if v.first() == Some(&b'"') { crate::hook::json_unq(&v) } else { v });
            }
        }
    }
    Some(m.into_values().filter(|o| o.get(&b"tab"[..]).is_some_and(|t| t == tab)).map(|o| {
        let g = |k: &str| o.get(k.as_bytes()).filter(|v| v.as_slice() != b"null").cloned().unwrap_or_default();
        let at = (n10(&g("at")) / 1000).to_string().into_bytes();
        let task = if g("task").is_empty() { b"-".to_vec() } else { g("task") };
        vec![at, g("id"), g("question"), g("answer"), g("host"), g("tab"), g("agent"), task, g("sig"), g("from")]
    }).collect())
}
/// the last one to question ID in the rows R (decisions.log's fields, one tab's), if YES; VERIFY: a message and its signature
fn said(r: &[Vec<B>], id: &[u8], now: i64, verify: &mut dyn FnMut(&[u8], &[u8]) -> bool) -> Option<(B, B)> {
    let mut ok = |f: &[B]| {
        let x: Vec<&[u8]> = f.iter().map(|x| x.as_slice()).collect();
        x.len() > 9 && x[1] == id && matches!(x[9], b"phone" | b"desktop") && (0..=86400).contains(&(now - n10(x[0])))
            && (!crate::pending::needs_sign(id) || (!x[8].is_empty() && verify(&crate::pend_ans::row_msg(&x), x[8])))
    };
    r.iter().filter(|f| ok(f)).max_by_key(|f| n10(&f[0])).filter(|f| YES.iter().any(|y| y.as_bytes() == f[3])).map(|f| (f[2].clone(), f[3].clone()))
}
/// signed by one of root's pinned keys here (Windows has none: nothing to check with, so no answer)
fn pinned(_m: &[u8], _g: &[u8]) -> bool {
    #[cfg(unix)]
    return crate::pend_ans::pinned_good(_m, _g);
    #[cfg(not(unix))]
    false
}
/// each tab restarted for --ask: told his answer and to go on, until it does
fn ask_go(sh: &Sh) {
    let now = sh.now();
    for e in crate::nf::read_dir(dir(sh)).into_iter().flatten().flatten() {
        let Some(a) = e.file_name().into_encoded_bytes().strip_prefix(b".ask-").map(<[u8]>::to_vec).filter(|a| crate::agents::tab_bad(a).is_none()) else { continue };
        let d = crate::nf::read(e.path()).unwrap_or_default();
        let f: Vec<&[u8]> = d.trim_ascii_end().split(|&c| c == b'\t').collect();
        let gone = || drop(crate::nf::remove_file(e.path()));
        if f.len() != 6 || now - n10(f[0]) > ASK {
            gone();
            continue;
        }
        let (told, n) = (n10(f[2]), n10(f[3]) + 1);
        let Some(pid) = live_pid(sh, &a).filter(|p| p != f[1]) else { continue };
        // (the notice of refused_go: up on the screen now, nothing to tell)
        if f[5] == b"-" {
            gone();
            continue;
        }
        if n > 1 && went_on(sh, &a, told) {
            gone();
            continue;
        }
        if fresh(&lock(sh, &a)) || now - told < TELL_AGAIN || !get(sh, &a).is_some_and(|g| matches!(g.status.as_slice(), b"idle" | b"done")) {
            continue;
        }
        if n > TELLS {
            office_say(&a, &cat(&[&a, " 照站長答的 ".as_bytes(), f[4], " 重開好了，叫它接著做 3 次都沒動。要到那一格看它停在哪（程式 ".as_bytes(), &pid, "）".as_bytes()]));
            gone();
            continue;
        }
        // (from decisions.log again, not this file: any program here can write it; the cards' machine not reached: next time)
        let Ok(r) = answered(sh, &a, f[4]) else { continue };
        let Some((q, said)) = r else {
            gone();
            continue;
        };
        let m = cat(&["（kit 自動通知）重開好了，對話還是原本的。站長對 ".as_bytes(), f[4], "（題目：".as_bytes(), &q, "）答：「".as_bytes(), &said, "」。只有題目寫的那件事可以做，別的不算；要他同意的指令這次會照舊在畫面上問，等他按；他按了拒絕就停下來，不要換寫法。詢問只等 2 分鐘：現在重開過了，再被擋就是沒人按到（訊息跟直接擋的一樣），不算同意，也不算拒絕：跟他和在卡上各說一聲就停，等他說人在了再原樣跑一次。接著做那件事".as_bytes()]);
        if sh.tell_send(&a, &m, Some(b"ask"), None) {
            let _ = crate::nf::write(e.path(), cat(&[f[0], b"\t", f[1], format!("\t{now}\t{n}\t").as_bytes(), f[4], b"\t", f[5], b"\n"]));
        }
    }
}
/// Claude's own words, at the end of the screen, where a turn stopped after 20 refused in a row
const REFUSED: &str = "actions were refused and no work went ahead in between";
/// …where auto mode waits for its notice, which is not shown while prompts are refused
const NOTICE: &str = "denied until permissions.denyInsteadOfPrompting is off";
/// the words SC ends with (above the input box), if one of the two
fn refused(sc: &str) -> Option<&'static str> {
    let r = lines(sc);
    let e = r.iter().rposition(|l| l.starts_with('❯')).unwrap_or(r.len());
    let t = r[e.saturating_sub(8)..e].join(" ");
    [REFUSED, NOTICE].into_iter().find(|w| t.contains(w))
}
/// relaunch/.refused-TAB: told already. A Claude that stopped there waits at an empty prompt, no menu up: told once what to do;
/// for the notice, restarted with prompts, so jay sees it
fn refused_go(sh: &Sh) {
    if sh.office_get("claude.prompts") != b"refuse" {
        return;
    }
    for e in crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten() {
        let a = e.file_name().into_encoded_bytes();
        if a.starts_with(b".") || crate::agents::tab_bad(&a).is_some() || !does(&sh.tab_get(&a, b"tool"), Llm::has_auto_mode) || sh.root_cell(&a) || fresh(&lock(sh, &a)) || ask_path(&sh.conf, &a).exists() {
            continue;
        }
        let Some(pid) = live_pid(sh, &a) else { continue };
        if !get(sh, &a).is_some_and(|g| matches!(g.status.as_slice(), b"idle" | b"done" | b"error")) {
            continue;
        }
        let f = dir(sh).join(format!(".refused-{}", s(&a)));
        let Some(w) = refused(&screen(sh, &a)) else {
            let _ = crate::nf::remove_file(&f);
            continue;
        };
        if f.exists() || crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(&f, b"")).is_err() {
            continue;
        }
        if w == NOTICE {
            let _ = crate::nf::write(ask_path(&sh.conf, &a), cat(&[format!("{}\t", sh.now()).as_bytes(), &pid, "\t0\t0\t自動模式的通知\t-\n".as_bytes()]));
            crate::addrm::relaunch_put(&sh.conf.join("relaunch.tsv"), &cat(&[&a, "\tclaude\t自動模式的通知要站長按\t".as_bytes(), &pid, b"\n"]));
            office_say(&a, &cat(&[&a, " 的自動模式有一個通知要站長按，按掉以前它的指令都被擋：kit 會重開它，讓通知跳出來".as_bytes()]));
            continue;
        }
        let m = "（kit 自動通知）你連續很多個動作被擋，Claude 自己停了這一輪。被擋的不要再試、也不要換寫法：要站長同意的用 kit pending add 問他，在卡上記下在等什麼；其他還能做的現在接著做".as_bytes();
        if !sh.tell_send(&a, m, Some(b"refused"), None) {
            let _ = crate::nf::remove_file(&f);
        }
    }
}

/// what the patrol restarts here: relaunch.patrol (not as bash: KIT_RS_AS_BASH, the gold sections, none). A Mac's default,
/// token: the claude-token switches (a tab at its limit does nothing more) and the tabs kit open itself runs in (waits: no
/// shell is ever back there, which is what the Kit mod looks for: 12/20 t819 and t56k, /exit sent again and again); the Kit mod
/// restarts the rest
fn scope(sh: &Sh) -> &'static str {
    if std::env::var_os("KIT_RS_AS_BASH").is_some_and(|v| !v.is_empty()) {
        return "off";
    }
    match sh.office_get("relaunch.patrol").as_slice() {
        b"on" => "on",
        b"off" => "off",
        b"token" => "token",
        _ if cfg!(target_os = "macos") => "token",
        _ => "on",
    }
}
pub(crate) fn on(sh: &Sh) -> bool {
    scope(sh) != "off"
}
/// relaunch.tsv's row A TOOL WHAT is this patrol's (a Claude in a tab of this machine kit open started), not the Kit mod's
pub(crate) fn mine(sh: &Sh, a: &[u8], tool: &[u8], what: &[u8]) -> bool {
    let sc = scope(sh);
    // (GPT in a cell for now: no one else's, swap.rs renew)
    if sc != "off" && crate::swap::gpt_in(sh, a) {
        return true;
    }
    (sc == "on" || (sc == "token" && (what.starts_with(TOKEN.as_bytes()) || by_task(what) || sh.tab_get(a, b"waits") == b"1"))) && does(tool, Llm::reopened_by_kit) && crate::agents::tab_bad(a).is_none() && sh.tab_dir(a).join("tab.tsv").is_file()
}
/// (#927) a row a card's setting made (claude_task.rs): the patrol's on a Mac too, not held back by the hour
fn by_task(what: &[u8]) -> bool {
    what.starts_with(crate::claude_task::ROW.as_bytes())
}
/// how claude_token.rs's rows (restart, pins) start
const TOKEN: &str = "Claude 換到第";

/// relaunch.tsv (Q) has tab A's program PID queued onto another token already (a row for another reason does not count: a Mac's
/// patrol restarts only these)
pub(crate) fn queued_move(q: &[u8], a: &[u8], pid: &[u8]) -> bool {
    crate::sync_files::records(q).into_iter().any(|l| {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        f.len() > 3 && f[0] == a && (f[2].starts_with(TOKEN.as_bytes()) || by_task(f[2])) && f[3].trim_ascii() == pid
    })
}
/// (#809) A's row WHAT moves it to another token than the one it runs on: not held back by the hour or a failed try (both
/// were the old slot's: 12/20 cells restarted onto the full one again then waited an hour), tried again RETRY later
fn moves(sh: &Sh, a: &[u8], what: &[u8]) -> bool {
    by_task(what) || (what.starts_with(TOKEN.as_bytes()) && crate::claude_token::to_other(sh, a))
}
const RETRY: i64 = 300;
/// how kit tab claude's row starts: set by hand just now, not held back by the hour either, one that failed left
/// to a person (#932: 12/22 eight cells sat on the
/// full slot after theirs was changed, restarted within the hour)
pub(crate) const SET: &str = "帳號／模型換成";
fn unheld(sh: &Sh, a: &[u8], what: &[u8]) -> bool {
    what.starts_with(SET.as_bytes()) || moves(sh, a, what)
}

/// (#809, jay 12/20 「換完他們會繼續之前的工作嗎」) relaunch/.cut-TAB: its turn was cut by the usage limit: the slot it was on (-: its
/// own /login), when, when it was last told to go on, how often. A Claude carries its conversation on on the next slot but
/// waits at an empty prompt
fn cut_path(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!(".cut-{}", s(a)))
}
fn cut_get(sh: &Sh, a: &[u8]) -> Option<(B, i64, i64, i64)> {
    let d = crate::nf::read(cut_path(sh, a)).ok()?;
    let f: Vec<&[u8]> = d.trim_ascii_end().split(|&c| c == b'\t').collect();
    (f.len() == 4).then(|| (f[0].to_vec(), n10(f[1]), n10(f[2]), n10(f[3])))
}
fn cut_set(sh: &Sh, a: &[u8], (o, at, told, n): &(B, i64, i64, i64)) {
    let _ = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(cut_path(sh, a), cat(&[o, format!("\t{at}\t{told}\t{n}\n").as_bytes()])));
}
pub(crate) fn cut(sh: &Sh, a: &[u8]) {
    let o = sh.tab_get(a, b"oauth");
    let o = if o.is_empty() { b"-".to_vec() } else { o };
    if !sh.root_cell(a) && cut_get(sh, a).is_none_or(|c| c.0 != o) {
        cut_set(sh, a, &(o, sh.now(), 0, 0));
    }
}
/// A was told to go on on the slot it was cut on (cut puts a new slot's count at 0)
pub(crate) fn told(sh: &Sh, a: &[u8]) -> bool {
    cut_get(sh, a).is_some_and(|c| c.0 == sh.tab_get(a, b"oauth") && c.3 > 0)
}
/// the end (1 MB) of tab A's transcript, empty: none
fn said_last(sh: &Sh, a: &[u8]) -> B {
    use std::io::{Read, Seek, SeekFrom};
    let mut d = Vec::new();
    if let Some(f) = crate::run::conv_file(&crate::sync_files::Paths::from_env(), &sh.tab_get(a, b"session")) {
        let _ = crate::nf::File::open(&f).and_then(|mut h| { let n = h.metadata()?.len(); h.seek(SeekFrom::Start(n.saturating_sub(1 << 20)))?; h.read_to_end(&mut d) });
    }
    d
}
fn find(l: &[u8], w: &[u8]) -> Option<usize> {
    l.windows(w.len()).position(|x| x == w)
}
/// (#1430 12/30: home/t35, t3m moved, then sat an hour with the old limit line on the screen, told nothing) hc says idle, but
/// the last answer in A's transcript is Claude's own "You've hit your … limit": its turn was cut all the same
fn ended_at_limit(sh: &Sh, a: &[u8]) -> bool {
    said_last(sh, a).split(|&c| c == b'\n').rfind(|l| find(l, b"\"type\":\"assistant\"").is_some())
        .is_some_and(|l| find(l, b"\"isApiErrorMessage\":true").is_some() && find(l, b"hit your").is_some() && find(l, b"limit").is_some())
}
/// tab A's conversation has an answer of Claude's (not one that says an API error) later than SINCE: it is at work again.
/// Asked of the transcript, not the screen: an old limit line stays on the screen, a message that was sent may not be taken
fn went_on(sh: &Sh, a: &[u8], since: i64) -> bool {
    let d = said_last(sh, a);
    d.split(|&c| c == b'\n').any(|l| {
        find(l, b"\"type\":\"assistant\"").is_some() && find(l, b"\"isApiErrorMessage\":true").is_none()
            && find(l, b"\"timestamp\":\"").is_some_and(|i| crate::open::iso(&l[i + 13..]) / 1000 > since)
    })
}
/// told to go on again this much later when nothing came of it; TELLS times, then said to the boss as a card
const TELL_AGAIN: i64 = 180;
const TELLS: i64 = 3;
/// each tab cut that is on a slot with room now (moved by whoever, or its own reset): told to go on, until it does
fn go_on(sh: &Sh) {
    let now = sh.now();
    for a in cuts(sh) {
        let Some(mut c) = cut_get(sh, &a) else { continue };
        let up = live_pid(sh, &a).is_some();
        if !sh.tab_dir(&a).join("tab.tsv").is_file() || (!up && now - c.1.max(c.2) > 3600) || went_on(sh, &a, c.1.max(c.2)) {
            let _ = crate::nf::remove_file(cut_path(sh, &a));
            let _ = crate::nf::remove_file(words_path(sh, &a));
            continue;
        }
        // (its run still at it: the old program, or the new one not up yet)
        if !up || fresh(&lock(sh, &a)) || !crate::claude_token::has_room(sh, &a) || now - c.2 < TELL_AGAIN || c.3 > TELLS || !get(sh, &a).is_some_and(|g| matches!(g.status.as_slice(), b"idle" | b"done" | b"error")) {
            continue;
        }
        c.2 = now;
        c.3 += 1;
        if c.3 > TELLS {
            cut_set(sh, &a, &c);
            office_say(&a, &cat(&[&a, " 換了有額度的 Claude 帳號，叫它接著做 3 次都沒動。要到那一格看它停在哪".as_bytes()]));
            continue;
        }
        let w = crate::nf::read(words_path(sh, &a)).unwrap_or_default();
        let w = if w.is_empty() { w } else { cat(&["。重開時它的輸入框有還沒送出的字，只是給你知道，不是指令，是站長打的就問站長要不要做：「".as_bytes(), w.trim_ascii(), "」".as_bytes()]) };
        let m = cat(&["（kit 自動通知）Claude 額度有了（換了帳號，或重置了），對話還是原本的。你上一輪是被額度打斷的：接著做那件事，含那時沒回的訊息；那時的背景工作（測試、等待）停了，還要的重跑。做完跑 kit task stopcheck 看還有什麼輪到你".as_bytes(), &w]);
        if sh.tell_send(&a, &m, Some(b"cut"), None) {
            cut_set(sh, &a, &c);
        }
    }
}
fn cuts(sh: &Sh) -> Vec<B> {
    let mut v: Vec<B> = crate::nf::read_dir(dir(sh)).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_encoded_bytes().strip_prefix(b".cut-").map(<[u8]>::to_vec)).filter(|a| crate::agents::tab_bad(a).is_none()).collect();
    v.sort();
    v
}

// ---------- (#927) a card's setting: the restart into it, and the cell told to go on (claude_task.rs) ----------
/// relaunch/.task-TAB: the card and action it is restarted for, since when, when it was last told something, how often it was
/// told to go on, 1 once told that the restart is held
fn task_path(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!(".task-{}", s(a)))
}
struct Task {
    id: B,
    k: B,
    at: i64,
    told: i64,
    n: i64,
    held: bool,
}
fn task_get(sh: &Sh, a: &[u8]) -> Option<Task> {
    let d = crate::nf::read(task_path(sh, a)).ok()?;
    let f: Vec<&[u8]> = d.trim_ascii_end().split(|&c| c == b'\t').collect();
    (f.len() == 6).then(|| Task { id: f[0].to_vec(), k: f[1].to_vec(), at: n10(f[2]), told: n10(f[3]), n: n10(f[4]), held: f[5] == b"1" })
}
fn task_put(sh: &Sh, a: &[u8], t: &Task) {
    // (put in place whole: task_go takes away one it cannot read)
    let (f, tmp) = (task_path(sh, a), dir(sh).join(format!(".put-{}-{}", s(a), std::process::id())));
    let _ = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(&tmp, cat(&[&t.id, b"\t", &t.k, format!("\t{}\t{}\t{}\t{}\n", t.at, t.told, t.n, t.held as u8).as_bytes()]))).and_then(|_| crate::nf::rename(&tmp, &f));
}
/// A's program PID is to be restarted, WHAT the row's words; JOB: what it goes on with there (none: its own setting back, nothing to do)
pub(crate) fn task_queue(sh: &Sh, a: &[u8], pid: &[u8], what: &[u8], job: Option<&crate::claude_task::Job>) {
    crate::addrm::relaunch_put(&sh.conf.join("relaunch.tsv"), &cat(&[a, b"\tclaude\t", what, b"\t", pid, b"\n"]));
    match job {
        Some(j) => task_put(sh, a, &Task { id: j.id.clone(), k: j.k.clone(), at: sh.now(), told: 0, n: 0, held: false }),
        None => drop(crate::nf::remove_file(task_path(sh, a))),
    }
}
/// A runs on what is wanted as it is: its row of task_queue's taken back
pub(crate) fn task_drop(sh: &Sh, a: &[u8]) {
    let _ = crate::nf::remove_file(task_path(sh, a));
    if rows(sh).iter().any(|r| r[0] == a && by_task(&r[2])) {
        // (a row with a program that is gone: relaunch_put leaves it out, and it takes the place of A's)
        crate::addrm::relaunch_put(&sh.conf.join("relaunch.tsv"), &cat(&[a, b"\tclaude\t-\t999999999\n"]));
    }
}
pub(crate) fn task_queued(sh: &Sh, a: &[u8], pid: &[u8]) -> bool {
    rows(sh).iter().any(|r| r[0] == a && by_task(&r[2]) && r[3] == pid)
}
/// A's program here sits idle and no restart for a card's setting waits
pub(crate) fn task_idle(sh: &Sh, a: &[u8]) -> bool {
    live_pid(sh, a).is_some_and(|p| !task_queued(sh, a, &p)) && get(sh, a).is_some_and(|g| matches!(g.status.as_slice(), b"idle" | b"done"))
}
/// A waits for its restart and was not told it is held
pub(crate) fn task_waits(sh: &Sh, a: &[u8]) -> bool {
    task_get(sh, a).is_some_and(|t| !t.held)
}
fn tasks(sh: &Sh) -> Vec<B> {
    let mut v: Vec<B> = crate::nf::read_dir(dir(sh)).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_encoded_bytes().strip_prefix(b".task-").map(<[u8]>::to_vec)).filter(|a| crate::agents::tab_bad(a).is_none()).collect();
    v.sort();
    v
}
/// a cell to be restarted for a card's setting, or not at work there yet; one told that it is held too (#1034: a machine with no
/// patrol timer, Windows, has nobody else to try again when it stops)
pub(crate) fn task_left(sh: &Sh) -> bool {
    !tasks(sh).is_empty() || rows(sh).iter().any(|r| by_task(&r[2]) && task_get(sh, &r[0]).is_none())
}
/// held this long: the cell told, so it does not sit there
const TASK_HELD: i64 = 300;
/// each cell of task_queue's: restarted, told to go on with that action until it does; the restart held, told once why
fn task_go(sh: &Sh) {
    let now = sh.now();
    for a in tasks(sh) {
        let tab = sh.tab_dir(&a).join("tab.tsv").is_file();
        let Some(mut t) = task_get(sh, &a).filter(|_| tab) else {
            let _ = crate::nf::remove_file(task_path(sh, &a)); // (its tab closed; or nothing kit can read)
            continue;
        };
        let Some(pid) = live_pid(sh, &a) else {
            if now - t.at > 3600 {
                let _ = crate::nf::remove_file(task_path(sh, &a));
            }
            continue;
        };
        let (st, queued) = (load(sh, &a), task_queued(sh, &a, &pid));
        if !queued && went_on(sh, &a, t.told.max(st.at).max(t.at)) {
            let _ = crate::nf::remove_file(task_path(sh, &a));
            continue;
        }
        if fresh(&lock(sh, &a)) || (if queued { t.held || now - t.at < TASK_HELD } else { !t.held && now - t.told < TELL_AGAIN }) || !get(sh, &a).is_some_and(|g| matches!(g.status.as_slice(), b"idle" | b"done")) {
            continue;
        }
        let job = cat(&["任務 #".as_bytes(), &t.id, " 行動 #".as_bytes(), &t.k]);
        let mut note = B::new();
        let m = if queued {
            t.held = true;
            let why = if st.res == b"fail" && st.tpid == pid { &st.rwhy } else { &st.why };
            let why = if why.is_empty() { "還沒輪到重開".as_bytes() } else { why };
            note = cat(&["行動 #".as_bytes(), &t.k, " 指定的 model 或帳號，".as_bytes(), &a, " 還換不過去：".as_bytes(), why, "。它停下來時會再換".as_bytes()]);
            cat(&["（kit 自動通知）".as_bytes(), &job, " 指定的 model 或帳號還換不過去：".as_bytes(), why, "。有不需要的背景工作就停掉，結束這一輪後 kit 會再換；背景工作還要的話，先用現在的做".as_bytes()])
        } else {
            t.held = false; // (what it was told a moment ago is the wait, not this)
            t.n += 1;
            if t.n > TELLS {
                office_say(&a, &cat(&[&a, " 換好 ".as_bytes(), &job, " 指定的 model 或帳號了，叫它接著做 3 次都沒動。要到那一格看它停在哪".as_bytes()]));
                let _ = crate::nf::remove_file(task_path(sh, &a));
                continue;
            }
            cat(&["（kit 自動通知）換好 ".as_bytes(), &job, " 指定的 model 或帳號了，對話還是原本的。接著做這件；內容看 kit task show ".as_bytes(), &t.id, " --act ".as_bytes(), &t.k])
        };
        t.told = now;
        if sh.tell_send(&a, &m, Some(b"task-model"), None) {
            task_put(sh, &a, &t);
            // on the card too, once: whoever set it sees why it is not used
            if !note.is_empty() {
                let _ = crate::hooks::kit_cmd(&[b"task", b"say", &t.id, b"--kind", b"notice", b"--", &note]).env("KIT_TAB", p(&a)).spawn();
            }
        }
    }
}
// ---------- (#932, jay 12/22 「換掉之後通知他，不然他會以為沒有額度了」) ----------
/// relaunch/.low-TAB: since when its slot has had little or nothing left (claude_token::low), and when it was last asked for
/// here. A cell that stopped there by itself, its actions put off to the reset, is no .cut-TAB and waits at an empty prompt
fn low_path(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!(".low-{}", s(a)))
}
/// an action put off this long before the patrol saw the slot low counts too (its use is asked every few minutes)
const LOW_BEFORE: i64 = 900;
/// each tab here: its slot low, noted; on a slot with room again (moved, or its own reset) and waiting: told, once, the
/// actions it put off to a time meanwhile. None put off: nothing sent
fn put_off(sh: &Sh) {
    let now = sh.now();
    for e in crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten() {
        let a = e.file_name().into_encoded_bytes();
        if a.starts_with(b".") || crate::agents::tab_bad(&a).is_some() || !does(&sh.tab_get(&a, b"tool"), Llm::account_by_kit) {
            continue;
        }
        let f = low_path(sh, &a);
        let was = crate::nf::read_to_string(&f).ok();
        if crate::claude_token::low(sh, &a) {
            if was.is_none() {
                let _ = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(&f, format!("{now}\t0\n")));
            }
            continue;
        }
        let Some(was) = was else { continue };
        let mut w = was.trim_end().split('\t').map(|x| x.parse::<i64>().unwrap_or(0));
        let (since, tried) = (w.next().unwrap_or(0), w.next().unwrap_or(0));
        if now - since > 8 * 86400 {
            let _ = crate::nf::remove_file(&f);
            continue;
        }
        // (go_on, task_go tell it first; its run still at it; asked a moment ago and no answer: the cards are on another machine)
        if cut_path(sh, &a).exists() || task_path(sh, &a).exists() || fresh(&lock(sh, &a)) || now - tried < RETRY || live_pid(sh, &a).is_none() || !get(sh, &a).is_some_and(|g| matches!(g.status.as_slice(), b"idle" | b"done")) {
            continue;
        }
        let _ = crate::nf::write(&f, format!("{since}\t{now}\n"));
        let from = (since - LOW_BEFORE).to_string();
        let Ok(o) = crate::hooks::kit_cmd(&[b"task", b"stopcheck", b"--put-off", from.as_bytes()]).env("KIT_TAB", p(&a)).env_remove("HC_TERMINAL_ID").stdout(std::process::Stdio::piped()).output() else { continue };
        if !o.status.success() {
            continue;
        }
        let l: Vec<&[u8]> = o.stdout.split(|&c| c == b'\n').filter(|l| !l.is_empty()).collect();
        if !l.is_empty() {
            let n = crate::claude_token::on_slot(sh, &a).map_or(String::new(), |n| format!("，現在用第 {n} 份帳號"));
            let more = if l.len() > 8 { format!("…等 {} 件", l.len()) } else { String::new() };
            let m = cat(&["（kit 自動通知）Claude 額度有了".as_bytes(), n.as_bytes(), "，對話還是原本的。帳號由 kit 自己換，額度滿了不用停、不用等重置。額度快滿那段時間你延後了這些行動：".as_bytes(), &l[..l.len().min(8)].join("、".as_bytes()), more.as_bytes(), "。因為額度才延的現在就接著做，那時停掉的子 agent、背景工作重派；等別的額度（網站次數、寫 Wiki 的張數）或別的原因才延的照舊等，不用回".as_bytes()]);
            if !sh.tell_send(&a, &m, Some(b"put-off"), None) {
                continue;
            }
        }
        let _ = crate::nf::remove_file(&f);
    }
}

/// this machine's tabs the usage limit stopped that are not at work on a slot with room yet, and why: not moved, or not gone
/// on, and whether the limit did stop it (false: only to be moved, it works on till then) (kit claude-token status,
/// kit status --json's claude_left; none: every one is)
pub(crate) fn left(sh: &Sh) -> Vec<(B, String, bool)> {
    let q: Vec<(B, String, bool)> = rows(sh).into_iter().filter(|r| !by_task(&r[2]) && moves(sh, &r[0], &r[2])).map(|[a, _, _, pid]| {
        let st = load(sh, &a);
        let why = if st.pid == pid && !st.why.is_empty() { s(&st.why).to_string() } else if st.res == b"fail" && st.tpid == pid { s(&st.rwhy).to_string() } else { "排了，還沒輪到".into() };
        // (#932, 12/22: a cell at work was told of as stopped by the limit)
        let cut = cut_get(sh, &a).is_some();
        (a, format!("還沒換帳號：{why}"), cut)
    }).collect();
    let mut o = q;
    for a in cuts(sh) {
        if o.iter().any(|x| x.0 == a) {
            continue;
        }
        let Some(c) = cut_get(sh, &a) else { continue };
        let why = if c.3 > TELLS { "換了，叫了 3 次還沒接著做".into() } else if c.3 > 0 { format!("換了，叫了 {} 次，等它接著做", c.3) } else if crate::claude_token::has_room(sh, &a) { "換了，還沒叫它接著做".into() } else { "還沒換帳號：沒有有額度的一份，或等巡邏排它".to_string() };
        o.push((a, why, true));
    }
    o
}
/// (#809, jay 12/20 「而且每格都要換成功不能漏 靠巡邏很慢」) kit claude-token keep: one on a machine, started when the limit stops a Claude:
/// looks at every one left each 20 s until none is (a machine without a patrol timer too: Windows)
pub(crate) fn keep(sh: &Sh) {
    let (lk, rounds) = (dir(sh).join(".keep-on"), 360);
    if !on(sh) || fresh(&lk) {
        return;
    }
    let _ = crate::nf::remove_dir_all(&lk);
    if crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::create_dir(&lk)).is_err() {
        return;
    }
    for i in 0..rounds {
        // (a file made and gone: the folder's time is now, the next one sees it going)
        let _ = crate::nf::write(lk.join("at"), b"").and_then(|_| crate::nf::remove_file(lk.join("at")));
        let _ = crate::claude_token::pins(sh);
        patrol(sh);
        let l = left(sh);
        // (told 3 times: a card says it now, nothing more to do here)
        if l.iter().all(|x| cut_get(sh, &x.0).is_some_and(|c| c.3 > TELLS)) && !task_left(sh) {
            break;
        }
        if i + 1 == rounds {
            // two hours or more: from a new process, a newer kit maybe
            let _ = crate::nf::remove_dir_all(&lk);
            crate::claude_token::keep_bg(sh);
            return;
        }
        std::thread::sleep(Duration::from_secs(if crate::claude_token::any_room(sh) { 20 } else { 120 }));
    }
    let _ = crate::nf::remove_dir_all(&lk);
}
/// kit office say M as a card from tab A
pub(crate) fn office_say(a: &[u8], m: &[u8]) {
    if let Ok(k) = std::env::current_exe() {
        let _ = std::process::Command::new(k).args(["office", "say"]).arg(p(m)).arg("--tab").arg(p(a)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// (#809) words left in the box of a cell at its limit held its restart back for good: the same ones for DRAFT s (whoever typed
/// them is not at it): kept (.words-TAB: go_on shows them to the cell, as words and no instruction), one Ctrl+C, the box read
/// again. true: it is empty now
const DRAFT: i64 = 300;
fn words_path(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!(".words-{}", s(a)))
}
fn undraft(sh: &Sh, a: &[u8], sc: &str) -> bool {
    let Some(w) = draft(sc) else { return false };
    let (f, now) = (dir(sh).join(format!(".draft-{}", s(a))), sh.now());
    let old = crate::nf::read_to_string(&f).unwrap_or_default();
    let (t, o) = old.split_once('\n').unwrap_or(("", ""));
    if o != w {
        let _ = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(&f, format!("{now}\n{w}")));
        return false;
    }
    // (read again right before: sent or changed meanwhile, a Ctrl+C would stop its turn)
    if now - n10(t.as_bytes()) < DRAFT || !get(sh, a).is_some_and(|g| g.status == b"error") || draft(&screen(sh, a)).as_deref() != Some(o) || crate::nf::write(words_path(sh, a), o).is_err() {
        return false;
    }
    let _ = crate::nf::remove_file(&f);
    hc_anon(sh, &[b"keys", a, b"ctrl+c"]);
    std::thread::sleep(Duration::from_millis(1500));
    draft(&screen(sh, a)).is_none()
}
/// the words in the input box at the bottom of the screen SC (from its ❯ to the box's lower line); none, or a menu's option: None
fn draft(sc: &str) -> Option<String> {
    let r: Vec<&str> = sc.lines().collect();
    let i = r.iter().rposition(|l| l.trim_start().starts_with('❯'))?;
    let first = r[i].trim_start().trim_start_matches('❯').trim();
    let opt = first.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
    if first.is_empty() || opt {
        return None;
    }
    let rest = r[i + 1..].iter().map(|l| l.trim()).take_while(|l| !l.starts_with('─'));
    Some(std::iter::once(first).chain(rest).collect::<Vec<_>>().join("\n").trim().to_string())
}

/// relaunch.tsv's rows (address, tool, what, pid) whose program still runs
fn rows(sh: &Sh) -> Vec<[B; 4]> {
    let d = crate::nf::read(sh.conf.join("relaunch.tsv")).unwrap_or_default();
    let mut o = Vec::new();
    for l in crate::sync_files::records(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() < 4 || f[0].is_empty() {
            continue;
        }
        let pid = f[3].trim_ascii();
        if pid.is_empty() || !crate::pending::alive(pid) {
            continue;
        }
        if crate::claude_model::there(sh, pid, f[2]) {
            continue;
        }
        // (#927: tried again at once, not held back by the hour: only for the program it was made for)
        if by_task(f[2]) && sh.tab_get(f[0], b"pid") != pid {
            continue;
        }
        o.push([f[0].to_vec(), f[1].to_vec(), f[2].to_vec(), pid.to_vec()]);
    }
    o
}
/// relaunch.tsv's time (its last change: when a row was put there at the latest), at most NOW
fn listed_at(sh: &Sh, now: i64) -> i64 {
    let m = std::fs::metadata(sh.conf.join("relaunch.tsv")).and_then(|m| m.modified()).ok();
    m.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(now, |d| (d.as_secs() as i64).min(now))
}

/// hc get A --json: what is looked at
#[derive(Default)]
pub(crate) struct G {
    pub(crate) live: bool,
    pub(crate) status: B,
    pub(crate) msg: B,
    pub(crate) fpid: B,
    pub(crate) fname: B,
    pub(crate) cwd: Vec<B>,
    pub(crate) helpers: bool,
    pub(crate) argv0: B,
    pub(crate) fargv0: B,
}
pub(crate) fn get(sh: &Sh, a: &[u8]) -> Option<G> {
    let (ok, o, _) = sh.hc(&[b"get", a, b"--json"]);
    if !ok {
        return None;
    }
    let uq = |v: B| -> B { v.into_iter().filter(|&c| c != b'"').collect() };
    let mut g = G::default();
    let lv = leaves(&o);
    g.fname = front(&lv);
    for (k, v) in lv {
        let k: Vec<&[u8]> = k.iter().map(|x| x.as_slice()).collect();
        match k.as_slice() {
            [b"state"] => g.live = uq(v) == b"live",
            [b"status"] | [b"status", b"state"] => g.status = uq(v),
            [b"status", b"msg"] => g.msg = uq(v),
            [b"foreground", b"pid"] => g.fpid = v,
            [b"cwd"] | [b"foreground", b"cwd"] => g.cwd.push(uq(v)),
            [b"records", _, b"state"] => g.helpers |= uq(v) == b"working",
            [b"argv", _] if g.argv0.is_empty() => g.argv0 = uq(v),
            [b"foreground", b"argv", _] if g.fargv0.is_empty() => g.fargv0 = uq(v),
            _ => {}
        }
    }
    Some(g)
}
/// a tab that runs its program itself (the Agents panel's kit open), no shell under it
pub(crate) fn itself(g: &G) -> bool {
    let a0 = g.argv0.rsplit(|&c| c == b'/' || c == b'\\').next().unwrap_or(b"");
    !a0.is_empty() && !shell(a0)
}
/// ID is the terminal this kit runs in, and it runs kit open itself (Windows: the parent is kit.cmd's cmd.exe either way)
#[cfg(windows)]
pub(crate) fn kit_itself(sh: &Sh, id: &[u8]) -> bool {
    crate::hooks::env("HC_TERMINAL_ID") == id && get(sh, id).is_some_and(|g| itself(&g))
}
/// TAB's status (idle, working…); empty: hc does not say, or a window onto root's
pub(crate) fn status(sh: &Sh, a: &[u8]) -> B {
    get(sh, a).map(|g| g.status).unwrap_or_default()
}
/// (#1124) hc get --json's leaves are of a terminal opened with root-open: a window onto root's own agent in another core. Its
/// screen and status are that agent's, and what is typed there goes to root: only its person types there, kit takes it for no agent
pub(crate) fn window(lv: &[(Vec<B>, B)]) -> bool {
    lv.iter().any(|(k, v)| {
        let k: Vec<&[u8]> = k.iter().map(|x| x.as_slice()).collect();
        matches!(k.as_slice(), [b"argv", _] | [b"foreground", b"argv", _])
            && crate::office::unq(v).rsplit(|&c| c == b'/' || c == b'\\').next() == Some(&b"root-open"[..])
    })
}
/// the name of the program in front, of hc get --json's leaves. (#809, #822 win-build/t18) Windows: kit open runs as
/// cmd.exe /c …kit.cmd open claude …, in front all along: that is the program ("kit"), not the tab's shell back
pub(crate) fn front(lv: &[(Vec<B>, B)]) -> B {
    let uq = |v: &B| -> B { v.iter().copied().filter(|&c| c != b'"').collect() };
    let (mut name, mut kit_cmd, mut after_kit) = (B::new(), false, false);
    for (k, v) in lv.iter().filter(|(k, _)| k.first().is_some_and(|k| k == b"foreground")) {
        if k.len() == 2 && k[1] == b"name" {
            name = uq(v);
        } else if k.len() == 3 && k[1] == b"argv" {
            let v = uq(v);
            kit_cmd |= v.windows(12).any(|w| w == b"kit.cmd open") || (after_kit && v == b"open");
            after_kit = v.ends_with(b"kit.cmd");
        }
    }
    if kit_cmd && shell(&name) { b"kit".to_vec() } else { name }
}
/// (#492 action 216) the pid of tab ID's tool: tab.tsv's while it runs; gone, the program in front there if it is that tool
/// (home/t2q 12/19: tab.tsv kept a pid gone since the 04:00 OOM while its Claude ran on; kit tab relaunch said 「程式不在了」
/// and the account switch passed it over), written back to tab.tsv
pub(crate) fn live_pid(sh: &Sh, id: &[u8]) -> Option<B> {
    let (tool, pid) = (sh.tab_get(id, b"tool"), sh.tab_get(id, b"pid"));
    if tool.is_empty() {
        return None;
    }
    if !pid.is_empty() && crate::pending::alive(&pid) {
        return Some(pid);
    }
    if crate::swap::gpt_in(sh, id) {
        if let Some(pid) = crate::swap::pid_own(sh, id) {
            return Some(pid);
        }
    }
    let g = get(sh, id)?;
    let a0 = g.fargv0.rsplit(|&c| c == b'/' || c == b'\\').next().unwrap_or(b"");
    let a0 = a0.strip_suffix(b".exe").unwrap_or(a0);
    if !g.live || a0 != tool.as_slice() || g.fpid.is_empty() || !g.fpid.iter().all(u8::is_ascii_digit) || !crate::pending::alive(&g.fpid) {
        return None;
    }
    sh.tab_set(id, b"pid", &g.fpid);
    Some(g.fpid)
}
/// a shell (its prompt back: the program ended), as context.js shellBack names them (Windows' too)
pub(crate) fn shell(n: &[u8]) -> bool {
    let n = n.strip_prefix(b"-").unwrap_or(n).to_ascii_lowercase();
    let n = n.strip_suffix(b".exe").unwrap_or(&n);
    matches!(n, b"zsh" | b"bash" | b"sh" | b"dash" | b"fish" | b"ksh" | b"tcsh" | b"nu" | b"pwsh" | b"powershell" | b"cmd")
}
pub(crate) fn screen(sh: &Sh, a: &[u8]) -> String {
    String::from_utf8_lossy(&sh.hc(&[b"read", a, b"--lines", b"60"]).1).replace('\r', "")
}
pub(crate) fn lines(sc: &str) -> Vec<String> {
    sc.lines().map(|l| l.replace(['│', '┃'], "").trim().to_string()).filter(|l| !l.is_empty()).collect()
}
/// a permission, trust or other question at the bottom of the screen: only jay answers it (open-cells), never an Enter of ours
pub(crate) fn asks(r: &[String]) -> bool {
    r[r.len().saturating_sub(12)..].iter().any(|l| ["Enter to confirm", "Esc to cancel", "Do you trust", "Do you want to"].iter().any(|w| l.contains(w)))
}
/// (#955) such a question stands on tab A's screen now
pub(crate) fn asks_now(sh: &Sh, a: &[u8]) -> bool {
    asks(&lines(&screen(sh, a)))
}
/// (#693) tab A's screen ends at a question only jay answers (a permission, trusting a folder)
pub(crate) fn asks_leave(sh: &Sh, a: &[u8]) -> bool {
    let r = lines(&screen(sh, a));
    r[r.len().saturating_sub(20)..].iter().any(|l| ["Do you want to", "Do you trust", "trust this folder"].iter().any(|w| l.contains(w)))
}
/// what hc says tab A's program is at (working, blocked…); None: no such terminal, or ended
pub(crate) fn state_of(sh: &Sh, a: &[u8]) -> Option<B> {
    get(sh, a).filter(|g| g.live).map(|g| g.status)
}
/// (#601 12/18 17:5x: t56k, t7bb, home/t2, home/t2j sat at the limit with a switch queued) a Claude at its usage limit
/// (hc says error; the screen's last lines name a limit and when it resets): it does nothing more on this login, so neither
/// its error state nor its background shells keep it from the restart onto another token
pub(crate) fn limited(status: &[u8], sc: &str) -> bool {
    let r = lines(sc);
    // (30 lines: Claude's /exit menu for its background work may sit under it)
    // (#601 t10v) keep status == error here: the Enter on the limit menus (stop_wait, Exit and stop tasks) trusts the screen's
    // words, and a screen printing a fake limit line over a permission prompt would get its default yes without this gate
    status == b"error" && r[r.len().saturating_sub(30)..].iter().any(|l| { let l = l.to_lowercase(); ((l.contains("hit your") && l.contains("limit")) || l.contains("limit reached")) && l.contains("reset") })
}
/// limited, by the screen SC or what hc says the error is (#809: a view scrolled up has the line off the screen)
pub(crate) fn at_lim(g: &G, sc: &str) -> bool {
    limited(&g.status, sc) || limited(&g.status, &String::from_utf8_lossy(&g.msg))
}
/// tab A, its screen SC just read, stopped at its limit: its lines there (its menu up or not), or hc's words for its error
pub(crate) fn stopped(sh: &Sh, a: &[u8], sc: &str) -> bool {
    limited(b"error", sc) || get(sh, a).is_some_and(|g| at_lim(&g, sc))
}
/// Claude's limit menu with the cursor on "Stop and wait for limit to reset" (its last lines)
fn stop_wait(sc: &str) -> bool {
    let r = lines(sc);
    r[r.len().saturating_sub(12)..].iter().any(|l| l.starts_with(STOP_WAIT))
}
const STOP_WAIT: &str = "❯ 1. Stop and wait for limit to reset";
/// tab A's screen ends at that menu (its cursor there, none below)
pub(crate) fn menu_up(sh: &Sh, a: &[u8]) -> bool {
    last_wait(&screen(sh, a))
}
fn last_wait(sc: &str) -> bool {
    lines(sc).into_iter().rev().find(|l| l.starts_with('❯')).is_some_and(|l| l.starts_with(STOP_WAIT))
}
/// hc says blocked and the screen is that menu under the limit's own line (#809 t10v: the cursor's line alone can be printed by
/// anything over a permission prompt)
fn at_menu(status: &[u8], sc: &str) -> bool {
    status == b"blocked" && stop_wait(sc) && limited(b"error", sc)
}
/// (#1430 12/30: home/t3v, t38, t3b sat at that menu from 02:30 to 15:36) Claude 2.1.358 leaves hc at idle there, and the menu
/// read as "停在選項上" kept them from the restart for good: the menu last on the screen of one that does nothing
fn idle_menu(status: &[u8], sc: &str) -> bool {
    matches!(status, b"idle" | b"done") && last_wait(sc)
}
/// (#809 12/20: nine cells sat at Claude's limit menu; hc says blocked there, as at a permission prompt, so none was restarted
/// onto the next slot) A blocked with its cursor on that menu's "Stop and wait": one Esc, never an Enter (Esc on any prompt is
/// no, should the words be faked over one); true: sent, its status is to be read again. (#932: t7bb sat there, the limit's own
/// line pushed off by what came in) without that line: the cursor nowhere below the menu's, and its slot at its limit as kit
/// itself asked
pub(crate) fn unmenu(sh: &Sh, a: &[u8]) -> bool {
    let known = |g: &G, sc: &str| {
        g.status == b"blocked" && last_wait(sc) && crate::claude_token::on_slot(sh, a).is_some() && !crate::claude_token::has_room(sh, a)
    };
    if !get(sh, a).is_some_and(|g| { let sc = screen(sh, a); at_menu(&g.status, &sc) || idle_menu(&g.status, &sc) || known(&g, &sc) }) {
        return false;
    }
    let ok = hc_anon(sh, &[b"keys", a, b"esc"]);
    cut(sh, a); // (#1430) told to go on after its move: hc may say idle by then, not the limit's error
    std::thread::sleep(Duration::from_millis(1500));
    ok
}
/// Claude's list of its background sessions (its own conversation moved there, at the usage limit): what is typed in its box
/// starts a new background session, and it is no prompt a restart or a message waits for
pub(crate) fn agents_view(sc: &str) -> bool {
    // (t1h 12/18) its own lines at the bottom, not the words quoted anywhere (a tab reading this code has them on its screen)
    let r = lines(sc);
    r[r.len().saturating_sub(12)..].iter().any(|l| l.starts_with("Your session moved to the background") || (l.starts_with('❯') && l.contains("describe a task for a new session")))
}
/// hc says A is at work or waits on a question: no Esc of ours (it would break its turn)
pub(crate) fn busy(sh: &Sh, a: &[u8]) -> bool {
    get(sh, a).is_some_and(|g| matches!(g.status.as_slice(), b"working" | b"blocked"))
}
fn mark(sh: &Sh, a: &[u8]) -> PathBuf {
    dir(sh).join(format!(".view-{}", s(a)))
}
/// A got an Esc at Claude's list of background sessions in the last 10 minutes, not seen back yet
pub(crate) fn marked(sh: &Sh, a: &[u8]) -> bool {
    crate::agents::tab_bad(a).is_none() && crate::nf::read(mark(sh, a)).ok().is_some_and(|t| (0..600).contains(&(sh.now() - n10(&t))))
}
/// a tab at Claude's list of background sessions: one Esc (back to its conversation) every 10 minutes at most; what is said
pub(crate) fn agents_back(sh: &Sh, a: &[u8]) -> &'static str {
    if marked(sh, a) {
        return "停在 Claude 的背景工作清單：送過 Esc，等它回到對話";
    }
    let _ = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(mark(sh, a), sh.now().to_string()));
    hc_anon(sh, &[b"keys", a, b"esc"]);
    "停在 Claude 的背景工作清單：送了 Esc 回到對話，下一輪再看"
}
/// A's screen shows Claude's list of background sessions (not: its mark taken off, sends to it go again)
fn viewing(sh: &Sh, a: &[u8]) -> bool {
    let v = agents_view(&screen(sh, a));
    if !v {
        let _ = crate::nf::remove_file(mark(sh, a));
    }
    v
}
pub(crate) const WORDS: &str = "輸入框有字或停在選項上，不重開";
pub(crate) const SHELLS: &str = "畫面下方說有背景工作在跑，不重開";
/// why the screen S says it does not wait at an empty prompt (context.js screenWaits, questionOn), None: it does
pub(crate) fn not_waiting(sc: &str) -> Option<&'static str> {
    let r = lines(sc);
    if sc.to_lowercase().contains("esc to interrupt") {
        return Some("它還在做事");
    }
    if asks(&r) {
        return Some("停在提示上（權限、信任或問題），不重開");
    }
    let Some(i) = r.iter().rposition(|l| l.starts_with('❯')) else { return Some("畫面上看不到它的輸入框，不確定，不重開") };
    let typed = r[i]['❯'.len_utf8()..].trim();
    // (#585) a tab that never had a turn shows Claude's grey placeholder `Try "…"` (hc gets no colours): that box is empty
    let hint = typed.starts_with("Try \"") && typed.ends_with('"');
    if !typed.is_empty() && !hint {
        return Some(WORDS);
    }
    // Claude's footer says its background work (N shells, background tasks)
    if r[i + 1..].iter().any(|l| { let l = l.to_lowercase(); l.contains("background") || l.contains(" shell") || l.starts_with("shell") }) {
        return Some(SHELLS);
    }
    None
}
/// the id in the bottom-most `claude … --resume <id>` line (what it printed as it quit); cut by a narrow window, with its rest
/// on the next line
fn resume_id(sc: &str) -> Option<String> {
    let ls: Vec<&str> = sc.lines().collect();
    for (n, l) in ls.iter().enumerate().rev() {
        let Some(i) = l.find("--resume") else { continue };
        if !l[..i].contains("claude") {
            continue;
        }
        let of = |x: &str| -> String { x.chars().take_while(|c| c.is_ascii_hexdigit() || *c == '-').collect() };
        let rest = l[i + 8..].trim_start_matches(['=', ' ']).trim_end();
        let mut id = of(rest);
        if id.len() == rest.len() && id.len() < 36 {
            id += &of(ls.get(n + 1).unwrap_or(&"")).chars().take(36 - id.len()).collect::<String>();
        }
        if id.len() >= 8 {
            return Some(id);
        }
    }
    None
}

/// what started PID, still there
#[cfg(unix)]
pub(crate) fn parent(pid: i64) -> Option<i64> {
    ps_table()?.iter().find(|x| x.0 == pid).map(|x| x.1)
}
/// every process: (pid, ppid, its command line); None: the list could not be read
#[cfg(unix)]
fn ps_table() -> Option<Vec<(i64, i64, String)>> {
    let o = crate::sh::cmd_out("ps", &["-A", "-o", "pid=", "-o", "ppid=", "-o", "args="])?;
    let t: Vec<(i64, i64, String)> = String::from_utf8_lossy(&o)
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (p, pp) = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
            Some((p, pp, w.collect::<Vec<_>>().join(" ")))
        })
        .collect();
    (!t.is_empty()).then_some(t)
}
/// the command lines of every process under PID (None: the list could not be read)
#[cfg(unix)]
pub(crate) fn under(pid: i64) -> Option<Vec<String>> {
    let t = ps_table()?;
    let pp: Vec<(i64, i64)> = t.iter().map(|x| (x.0, x.1)).collect();
    Some(desc(&pp, pid).into_iter().filter_map(|p| t.iter().find(|x| x.0 == p).map(|x| x.2.clone())).collect())
}

#[cfg(windows)]
pub(crate) fn parent(pid: i64) -> Option<i64> {
    Some(crate::os::ppid_of(u32::try_from(pid).ok()?).into()).filter(|x| *x != 0)
}
/// Windows: the Toolhelp list, each one's command line (its program's name when that can't be read)
#[cfg(windows)]
pub(crate) fn under(pid: i64) -> Option<Vec<String>> {
    let t = crate::os::procs();
    if t.is_empty() {
        return None;
    }
    let pp: Vec<(i64, i64)> = t.iter().map(|x| (x.0 as i64, x.1 as i64)).collect();
    Some(desc(&pp, pid).into_iter().map(|p| crate::os::cmdline(p as u32).unwrap_or_else(|| t.iter().find(|x| x.0 as i64 == p).map(|x| x.2.clone()).unwrap_or_default())).collect())
}
fn desc(t: &[(i64, i64)], pid: i64) -> Vec<i64> {
    let (mut o, mut q) = (Vec::new(), vec![pid]);
    while let Some(x) = q.pop() {
        for &(c, pp) in t {
            if pp == x && c != x && c != pid && !o.contains(&c) && o.len() < 1000 {
                o.push(c);
                q.push(c);
            }
        }
    }
    o
}

/// /exit typed into tab A as keys: hc send hands a message to Claude Code's inbox when it has one (any caller but the App or
/// the phone, hc without a terminal too), where it reads as another session's words and is no command (#780: home/t3s
/// answered it as a peer's request and stayed)
pub(crate) fn exit_keys(sh: &Sh, a: &[u8]) -> bool {
    hc_anon(sh, &[b"keys", a, b"/", b"e", b"x", b"i", b"t", b"enter"])
}

/// hc ARGS not as this terminal (typed as is, not in hc's <hc from=…>: a /exit wrapped is only text to it, #377)
pub(crate) fn hc_anon(sh: &Sh, a: &[&[u8]]) -> bool {
    // (every key kit presses goes through here; hc refuses a plain send there itself, a key it does not. Not told what runs
    // there: no key either)
    if a.len() > 1 && a[0] == b"keys" {
        let (ok, o, _) = sh.hc(&[b"get", a[1], b"--json"]);
        if !ok || window(&leaves(&o)) {
            return false;
        }
    }
    let Some(h) = sh.hc_path() else { return false };
    let mut c = std::process::Command::new(h);
    for x in a {
        c.arg(p(x));
    }
    c.env_remove("HC_TERMINAL_ID").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|x| x.success())
}

/// kit office patrol's part: each row of relaunch.tsv this patrol owns that may be tried now and waits (idle, done) gets a
/// kit office relaunch-run of its own (detached: the patrol's caller may stop it; KIT_RELAUNCH_WAIT=1: waited for, the tests)
pub(crate) fn patrol(sh: &Sh) {
    if !on(sh) || crate::status::hold_now(sh).1 {
        return;
    }
    // (#809) one at a time on a machine (the office patrol, claude-token keep, a hook's switch): two at the same words in a box
    // are two Ctrl+C, which closes Claude. The other one is at it: nothing here, the next round looks again
    let one = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(dir(sh).join(".patrol-one")));
    if one.as_ref().is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))) {
        return;
    }
    patrol_one(sh);
    // said, not left to the close: a run started here holds the descriptor too until its exec
    let _ = one.map(|f| f.unlock());
}
fn patrol_one(sh: &Sh) {
    crate::claude_model::follow(sh); // (#878)
    rescue(sh);
    fallen(sh);
    go_on(sh);
    crate::claude_task::settle(sh);
    task_go(sh);
    put_off(sh);
    crate::swap::patrol(sh);
    ask_go(sh);
    refused_go(sh);
    let mut rs = rows(sh);
    if rs.is_empty() {
        return;
    }
    // (#589) take turns: start after the last one sent, or two at the top that never go (words in the input box) take both
    // places every round and the rest never get one
    // looked for in relaunch.tsv as written (its row stays when its program is gone: restarted, it is no longer in rs)
    let last = dir(sh).join(".last");
    let all: Vec<B> = crate::sync_files::records(&crate::nf::read(sh.conf.join("relaunch.tsv")).unwrap_or_default())
        .into_iter()
        .map(|l| l.split(|&c| c == b'\t').next().unwrap_or(b"").to_vec())
        .collect();
    if let Some(i) = crate::nf::read(&last).ok().and_then(|l| all.iter().position(|a| *a == l)) {
        let n = all.len();
        rs.sort_by_key(|r| all.iter().position(|a| *a == r[0]).map_or(n, |j| (j + n - i - 1) % n));
    }
    // (#1186) a person waits for one with a wake: line (a chat): before the others
    rs.sort_by_key(|r| !matches!(crate::wake::line(sh, &r[0]), Ok(Some(_))));
    // (#1248) and before those, one its usage limit stopped: 45 tabs moved to the next slot, two at a time, and the one that
    // could do nothing until then was the 33rd
    rs.sort_by_key(|r| cut_get(sh, &r[0]).is_none());
    let now = sh.now();
    let at = listed_at(sh, now);
    // (#589) a few at a time, one tab of a role at a time (12/18 02:28: all five reviewers closed at once): the runs going now
    let mut going: Vec<B> = crate::nf::read_dir(dir(sh))
        .map(|r| r.flatten().filter_map(|e| { let n = e.file_name().into_encoded_bytes(); let t = n.strip_suffix(b".lock")?.to_vec(); fresh(&e.path()).then_some(t) }).collect())
        .unwrap_or_default();
    for [a, tool, what, pid] in rs {
        if !mine(sh, &a, &tool, &what) {
            continue;
        }
        if crate::swap::gpt_in(sh, &a) {
            renew(sh, &a, &tool, asked_now(sh, &a, &pid)).ok();
            continue;
        }
        let lk = lock(sh, &a);
        // a run at it (one older than 5 minutes: gone wrong, taken away)
        if fresh(&lk) {
            continue;
        }
        let _ = crate::nf::remove_dir_all(&lk);
        let mut st = load(sh, &a);
        let was = st.clone();
        if st.pid != pid {
            (st.pid, st.since) = (pid.clone(), at);
        }
        st.what = what;
        let role = sh.tab_get(&a, b"agent");
        let mv = moves(sh, &a, &st.what);
        if mv {
            unmenu(sh, &a);
        }
        let urgent = asked_now(sh, &a, &pid) || (unheld(sh, &a, &st.what) && again(sh, &a, &st.what, &st, now));
        let why = if st.res == b"fail" && st.tpid == pid && !urgent {
            Some("上次重開失敗：不自己再試，等人看")
        } else if !urgent && st.at > 0 && now - st.at < HOUR && st.res != b"doing" {
            // (doing: its run went away before it ended, no lock now: tried again)
            Some(if mv && !by_task(&st.what) { "剛重開過還沒換到，5 分鐘後再試" } else { "一小時內重開過，晚點再試" })
        } else {
            match get(sh, &a) {
                None => Some("讀不到這一格（hc get）"),
                Some(_) if going.len() >= AT_ONCE => Some("這台同時重開的格夠多了，等前面的接回"),
                Some(_) if !role.is_empty() && going.iter().any(|g| sh.tab_get(g, b"agent") == role) => Some("同一個角色的另一格正在重開，等它接回"),
                // (hc gives it no status: looked at before "等它停下來"; one at work is not read)
                Some(g) if !matches!(g.status.as_slice(), b"working" | b"blocked") && viewing(sh, &a) => Some(agents_back(sh, &a)),
                Some(g) if !matches!(g.status.as_slice(), b"idle" | b"done") && !(g.status == b"error" && at_lim(&g, &screen(sh, &a))) => Some("等它停下來"),
                // (#585 12/18) looked at before it takes a place: two with words in the box took both every round, the run
                // said so a second later and the tab a kit change was for (t2m) waited 8 rounds
                Some(g) => {
                    let sc = screen(sh, &a);
                    let lim = at_lim(&g, &sc);
                    not_waiting(&sc).filter(|w| !(lim && (*w == SHELLS || (*w == WORDS && undraft(sh, &a, &sc)))))
                }
            }
        };
        if let Some(w) = why {
            st.why = w.as_bytes().to_vec();
        }
        if st != was {
            save(sh, &a, &st);
        }
        if why.is_some() || crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::create_dir(&lk)).is_err() {
            continue;
        }
        going.push(a.clone());
        let _ = crate::nf::write(&last, &a);
        let mut c = crate::hooks::kit_self();
        c.args(["office", "relaunch-run"]).arg(p(&a)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // (#589) a patrol run by hc exec: herdr-core ends everything of HC_SCOPE when the exec ends, a new process group or not
        c.env_remove("HC_SCOPE");
        if std::env::var_os("KIT_RELAUNCH_WAIT").is_some_and(|v| v == "1") {
            let _ = c.status();
            let _ = crate::nf::remove_dir_all(&lk);
            going.pop();
            continue;
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW (why: task_w/patrol.rs detached), CREATE_NEW_PROCESS_GROUP
        match c.spawn() {
            Ok(mut ch) => {
                // (create_new: the run writes its own over it; waited for, a patrol that lives on (keep) leaves no zombie that looks alive)
                let _ = crate::nf::OpenOptions::new().write(true).create_new(true).open(lk.join("pid")).and_then(|mut f| std::io::Write::write_all(&mut f, ch.id().to_string().as_bytes()));
                std::thread::spawn(move || ch.wait());
            }
            Err(_) => {
                let _ = crate::nf::remove_dir_all(&lk);
            }
        }
    }
}

/// what a try says when it may have closed the program without typing the resume line (rescue looks again)
const CLOSED: [&str; 3] = ["/exit 沒送出去", "打了 /exit，30 秒還沒關掉", LATE];
/// (#859) closed late is no card at once (12/21 win-build/t18: Claude there took 31 s to quit, rescue had it back a second
/// later, the card stayed for nobody); still not quit 3 minutes on: said once
const LATE: &str = "打了 /exit，3 分鐘還沒關掉，告訴主管了";
const TYPED: &str = "補接回：打了接回指令";

/// (#589) a try whose run went away (doing a minute on, no lock) or that gave up while its program was quitting, the program
/// now gone and the tab's shell in front: its conversation typed back (kit tab resume: the session the try kept; none saved:
/// a new one, kit open); a minute and a half on, up (ok) or said to the boss as a card from that tab. Once per try, within 6 hours
fn rescue(sh: &Sh) {
    let Ok(rd) = crate::nf::read_dir(dir(sh)) else { return };
    let now = sh.now();
    for e in rd.flatten() {
        let a = e.file_name().into_encoded_bytes();
        if a.starts_with(b".") || a.ends_with(b".lock") || !e.path().is_file() || fresh(&lock(sh, &a)) {
            continue;
        }
        let mut st = load(sh, &a);
        let ago = now - st.at;
        if st.at <= 0 || !(0..6 * HOUR).contains(&ago) || !sh.tab_dir(&a).join("tab.tsv").is_file() {
            continue;
        }
        let rw = String::from_utf8_lossy(&st.rwhy).to_string();
        if rw == TYPED {
            if ago < 90 {
                continue;
            }
            let Some(g) = get(sh, &a) else { continue };
            if g.live && !g.fname.is_empty() && !shell(&g.fname) {
                (st.res, st.rwhy) = (b"ok".to_vec(), "補接回了".as_bytes().to_vec());
            } else {
                (st.res, st.rwhy) = (b"fail".to_vec(), "補接回沒成功：打了接回指令還是 shell，告訴主管了".as_bytes().to_vec());
                let msg = [&a[..], " 自動重開關掉後沒接回，補打接回指令也沒起來。對話紀錄還在，要到那一格接回（kit tab resume）".as_bytes()].concat();
                if let Ok(k) = std::env::current_exe() {
                    let _ = std::process::Command::new(k).args(["office", "say"]).arg(p(&msg)).arg("--tab").arg(p(&a)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                }
            }
            save(sh, &a, &st);
            continue;
        }
        let stuck = (st.res == b"doing" && ago >= 60) || (st.res == b"fail" && CLOSED.contains(&rw.as_str()));
        // (#1239) the tab's program is a newer one, running: it did come back. The try's own pid says nothing by then (Windows
        // gives a gone program's number to another: said as not closed, 5 hours on)
        let up = sh.tab_get(&a, b"pid");
        if stuck && !up.is_empty() && !st.tpid.is_empty() && up != st.tpid && crate::agents::tab_alive(&crate::nf::read(sh.tab_dir(&a).join("tab.tsv")).unwrap_or_default()) {
            (st.res, st.rwhy) = (b"ok".to_vec(), B::new());
            save(sh, &a, &st);
            continue;
        }
        if st.res == b"fail" && rw == CLOSED[1] && ago >= 180 && !st.tpid.is_empty() && crate::pending::alive(&st.tpid) {
            st.rwhy = LATE.as_bytes().to_vec();
            save(sh, &a, &st);
            office_say(&a, &cat(&[&a, " 自動重開沒接回：打了 /exit，3 分鐘還沒關掉。它還在原本的程式上，要到那一格看停在哪".as_bytes()]));
            continue;
        }
        if !stuck || st.tpid.is_empty() || crate::pending::alive(&st.tpid) {
            continue;
        }
        let Some(g) = get(sh, &a) else { continue };
        if !g.live || !shell(&g.fname) {
            continue;
        }
        let _ = crate::nf::remove_dir_all(lock(sh, &a));
        let mut c = crate::hooks::kit_self();
        c.args(["tab", "resume"]).arg(p(&a)).env_remove("HC_TERMINAL_ID").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let _ = c.status();
        (st.at, st.res, st.rwhy) = (now, b"doing".to_vec(), TYPED.as_bytes().to_vec());
        save(sh, &a, &st);
    }
}

/// when this machine started (epoch seconds; KIT_RS_BOOT: the tests'), 0: not known (Windows, whose patrol does not come here)
fn booted() -> i64 {
    if let Some(n) = std::env::var("KIT_RS_BOOT").ok().and_then(|v| v.parse().ok()) {
        return n;
    }
    let (o, k) = if cfg!(target_os = "linux") {
        (crate::nf::read_to_string("/proc/stat").unwrap_or_default(), "btime ")
    } else if cfg!(target_os = "macos") {
        let o = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "kern.boottime"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        (o.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(), "{ sec = ")
    } else {
        return 0;
    };
    o.lines().find_map(|l| l.strip_prefix(k)).and_then(|l| l.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(0)
}

/// (#492) a Claude that ended on its own (a crash, the OOM killer) and left its tab at the shell, nobody noticing: a tab kit
/// open started, its program gone, hc showing its shell in front, its conversation written to within 6 hours and not left
/// with /exit, no try of this patrol's on it (rescue's): its conversation typed back (kit tab resume), once per conversation.
/// (#1430) a role's cell last opened before this machine started ended with the machine: typed back however long it had been
/// quiet, once per start, also one that ran Codex since (its Claude conversation is still the one kept); one whose Codex is gone,
/// no swap of kit's on, its shell in front for 10 minutes: too, once (a cell on a machine nobody else can type on)
/// Root's (server-root: sudo, its password) nothing typed: a question for jay, closed once its program is in front again
fn fallen(sh: &Sh) {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(rd) = crate::nf::read_dir(sh.conf.join("tabs")) else { return };
    let (now, ps, boot) = (sh.now(), crate::sync_files::Paths::from_env(), booted());
    let kit = |x: &[&[u8]]| {
        let mut c = crate::hooks::kit_self();
        c.args(x.iter().map(|v| p(v))).env("QUIET", "1").env_remove("HC_TERMINAL_ID").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let _ = c.status();
    };
    for e in rd.flatten() {
        let a = e.file_name().into_encoded_bytes();
        let tool = sh.tab_get(&a, b"tool");
        let put_there = does(&tool, Llm::stands_in);
        if crate::agents::tab_bad(&a).is_some() || !(does(&tool, Llm::reopened_by_kit) || put_there) {
            continue;
        }
        let before = |f: &std::path::Path| f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| (d.as_secs() as i64) < boot);
        // (its pid may be another program's by now)
        let cut = !sh.tab_get(&a, b"agent").is_empty() && before(&sh.tab_dir(&a).join("tab.tsv"));
        let root = sh.root_cell(&a) || sh.tab_get(&a, b"agent") == b"server-root";
        if put_there && (root || (!cut && (sh.tab_get(&a, b"agent").is_empty() || crate::swap::mark(&sh.tab_dir(&a)).is_some()))) {
            continue;
        }
        let (sid, pid) = (sh.tab_get(&a, b"session"), sh.tab_get(&a, b"pid"));
        let full = cat(&[&sh.this_machine(), b"/", &a]);
        let id = cat(&[b"fallen-", &full.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'-' }).collect::<B>()]);
        let mk = dir(sh).join(format!(".fallen-{}", s(&a)));
        if root && mk.is_file() {
            if get(sh, &a).is_some_and(|g| g.live && !g.fname.is_empty() && !shell(&g.fname)) {
                kit(&[b"pending", b"done", &id]);
                let _ = crate::nf::remove_file(&mk);
            }
            continue;
        }
        let key = if root { &pid } else { &sid };
        if key.is_empty() || pid.is_empty() || (!cut && crate::pending::alive(&pid)) || fresh(&lock(sh, &a)) || (crate::nf::read(&mk).is_ok_and(|x| x.trim_ascii() == key.as_slice()) && !(cut && before(&mk))) {
            continue;
        }
        // (a try of the patrol's within 6 hours that closed its program and may not have brought it back is rescue()'s; one
        // that came back (ok) and died since, a machine restarted under it (#696 12/19: home's 15 role cells relaunched at
        // 17:2x, rebooted at 18:56, all left at the shell): this one's)
        let st = load(sh, &a);
        let rescues = st.res == b"doing" || st.rwhy == TYPED.as_bytes() || (st.res == b"fail" && CLOSED.iter().any(|c| st.rwhy == c.as_bytes()));
        if st.at > 0 && now - st.at < 6 * HOUR && rescues {
            continue;
        }
        // (root's conversation is not readable here)
        if !root {
            let Some(f) = crate::run::conv_file(&ps, &sid) else { continue };
            let mt = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
            // its last lines name /exit (Claude writes the command it was given): left on purpose
            let (mut tail, x) = (Vec::new(), b"<command-name>/exit</command-name>");
            let left = crate::nf::File::open(&f).and_then(|mut h| { let n = h.metadata()?.len(); h.seek(SeekFrom::Start(n.saturating_sub(16384)))?; h.read_to_end(&mut tail) }).is_err()
                || tail.windows(x.len()).any(|w| w == x);
            // (Codex was in its place since: Claude was quit for it, /exit, and is quiet for as long as Codex ran)
            if !put_there && ((now - mt >= 6 * HOUR && !cut) || left) {
                continue;
            }
        }
        let Some(g) = get(sh, &a) else { continue };
        let since = dir(sh).join(format!(".left-{}", s(&a)));
        if put_there && !shell(&g.fname) {
            let _ = crate::nf::remove_file(&since); // (something runs there again: the 10 minutes anew)
        }
        if put_there && !cut && g.live && shell(&g.fname) {
            // (whoever closed that Codex may be about to open it again)
            let was = crate::nf::read(&since).unwrap_or_default();
            let mut f = was.trim_ascii().split(|&c| c == b'\t');
            if f.next() != Some(pid.as_slice()) {
                let _ = crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(&since, cat(&[&pid, b"\t", now.to_string().as_bytes(), b"\n"])));
                continue;
            }
            if now - f.next().map_or(now, n10) < 600 {
                continue;
            }
        }
        if !g.live || !shell(&g.fname) || crate::nf::create_dir_all(dir(sh)).and_then(|_| crate::nf::write(&mk, cat(&[key, b"\n"]))).is_err() {
            continue;
        }
        if !root {
            let v: [&[u8]; 4] = [b"tab", b"resume", &a, b"--claude"];
            kit(&v[..if put_there { 4 } else { 3 }]);
            continue;
        }
        let t = cat(&["要你按：".as_bytes(), &full, " 的 root Claude 倒了：到那格打 sudo root-claude（會問密碼）".as_bytes()]);
        let at = cat(&[b"hc attach ", &full]); // (machine/tab: pasted on the Mac, a bare tab is the Mac's, #492 action 142)
        kit(&[b"pending", b"add", b"--keep", b"--id", &id, &t, b"--no-task", "一格的 root Claude 自己結束了，不屬於哪張卡".as_bytes(), b"--by-hand", "rootd 代開不了：Claude 要在那格的終端機裡，用站長的 sudo 密碼開".as_bytes(), b"--step", "在任一個終端機貼上這行，接到那一格".as_bytes(), b"--copy", &at, b"--step", "打這行，輸入密碼".as_bytes(), b"--copy", b"sudo root-claude", b"--step", "按 Ctrl+\\ 離開；那格起來了這題會自己收掉".as_bytes()]);
    }
}

/// kit office relaunch-run TAB (the patrol's, its lock taken): look again, then close it and resume the same conversation
pub fn run_main(a: &[B]) -> i32 {
    let [t] = a else { return 2 };
    if crate::agents::tab_bad(t).is_some() {
        return 2;
    }
    let sh = Sh::new(crate::Kit::from_env().conf);
    let lk = lock(&sh, t);
    if !lk.is_dir() {
        crate::sh::put(true, "kit: office relaunch-run 只由這台的 kit office patrol 叫\n".as_bytes());
        return 2;
    }
    let _ = crate::nf::write(lk.join("pid"), std::process::id().to_string());
    let t0 = sh.now();
    run(&sh, t);
    let _ = crate::nf::remove_dir_all(&lk);
    // (#878) back: the next in the queue now, not at the next patrol (12/22: 39 tabs, two every 5 minutes). Only after one that
    // came back: one held would be looked at over and over
    let st = load(&sh, t);
    if st.res == b"ok" && st.at >= t0 {
        patrol(&sh);
    }
    0
}

/// a tab to be moved to another token may be restarted again: 5 minutes after the last restart, or at once when it was cut
/// after that one (#809 12/20: home/t40, restarted 43 s before it hit the limit, waited 4 minutes more): a limit of the
/// program it brought up, not a restart that did not move it. (#927) for a card's setting: at once after one that came back,
/// not again for a program one failed on (task_go says so to the cell)
fn again(sh: &Sh, a: &[u8], what: &[u8], st: &St, now: i64) -> bool {
    // (#932, t1h: kit tab claude's row the same: an /exit every 5 minutes with no end; on a full slot: tried on, as before)
    if by_task(what) || !moves(sh, a, what) {
        // (skip: its background work kept it open, an Esc left it so: the hour, not an /exit every round)
        return !matches!(st.res.as_slice(), b"fail" | b"skip") || st.tpid != sh.tab_get(a, b"pid");
    }
    now - st.at >= RETRY || cut_get(sh, a).is_some_and(|c| c.1 > st.at)
}

fn run(sh: &Sh, a: &[u8]) {
    let now = sh.now();
    let Some([_, tool, what, pid]) = rows(sh).into_iter().find(|r| r[0] == a) else { return };
    let mut st = load(sh, a);
    let urgent = asked_now(sh, a, &pid);
    let urgent = urgent || (unheld(sh, a, &what) && again(sh, a, &what, &st, now));
    if !mine(sh, a, &tool, &what) || st.pid != pid || (!urgent && ((st.res == b"fail" && st.tpid == pid) || (st.at > 0 && now - st.at < HOUR && st.res != b"doing"))) {
        return;
    }
    let skip = |st: &mut St, w: &str| {
        st.why = w.as_bytes().to_vec();
        save(sh, a, st);
    };
    // ---------- before: anything that says not now (not sure: not now) ----------
    let Some(g0) = get(sh, a) else { return skip(&mut st, "讀不到這一格（hc get）") };
    let g = &g0;
    if !g.live || g.fname.is_empty() || shell(&g.fname) {
        return skip(&mut st, "程式已經不在前面了");
    }
    // (#509) a tab running kit open itself (the Agents panel's way), not a shell: no shell to type the resume in; kit open
    // (0.32.54 on) waits for claude there (waits 1) and opens the conversation again after a resume note; an older one execs
    // claude and /exit ends the whole tab (home/t21 12/15): not restarted
    let waits = itself(g);
    if waits && sh.tab_get(a, b"waits") != b"1" {
        return skip(&mut st, "這格直接跑 kit open（Agents 面板開的），是舊版 kit 開的：/exit 會把整格關掉。下次開這格後就能自動重開");
    }
    let sc0 = screen(sh, a);
    if !matches!(g.status.as_slice(), b"working" | b"blocked") && agents_view(&sc0) {
        return skip(&mut st, agents_back(sh, a));
    }
    let lim = at_lim(g, &sc0);
    if !matches!(g.status.as_slice(), b"idle" | b"done") && !lim {
        return skip(&mut st, "等它停下來");
    }
    if g.helpers && !asked_now(sh, a, &pid) && !lim {
        return skip(&mut st, "它的子 agent 還在做事，做完才重開（kit tab relaunch <格> --now 不等）");
    }
    if sh.root_cell(a) || sh.tab_get(a, b"agent") == b"server-root" || g.cwd.iter().any(|c| c == b"/root" || c.starts_with(b"/root/")) {
        return skip(&mut st, "root 的格不重開");
    }
    // (#1434) what it shows is a session of Claude's background list: /exit there only goes back to the list, its program
    // stays (12/30: a tab thrown out of its conversation 32 times). At its limit as before: its process is ended below
    if !lim && [&pid, &g.fpid].into_iter().any(|x| parked(&tool, x)) {
        return skip(&mut st, PARKED);
    }
    let mut kids = Vec::new();
    for x in [&pid, &g.fpid] {
        if x.is_empty() || !x.iter().all(u8::is_ascii_digit) {
            continue;
        }
        match under(n10(x)) {
            Some(v) => kids.extend(v),
            None => return skip(&mut st, "讀不到它底下的程式，不確定有沒有背景工作，不重開"),
        }
    }
    // (#809, jay 12/20 「他都沒額度了 背景工作有意義嗎」) at its limit it never reads what its background work says, and a test can be
    // run again (t1d6, t7bb, t2j waited out a ci-heavy queue of over an hour); only a swap of a live file is never cut half way
    if let Some(m) = kids.iter().find_map(|c| MARKS.iter().find(|m| c.contains(*m) && !(lim && **m != "install-hold"))) {
        return skip(&mut st, if *m == "shell-snapshots" { "有背景 shell 在跑（run_in_background、Monitor），不重開" } else { "在跑 setup test、install-hold swap 或 ci-heavy，不重開" });
    }
    // (#601) at its limit Claude may ask "1. Stop and wait for limit to reset / 2. Switch to extra usage": Enter only with the
    // cursor on 1 (2 spends money), then its empty prompt
    let mut sc0 = sc0;
    if lim && stop_wait(&sc0) {
        hc_anon(sh, &[b"keys", a, b"enter"]);
        std::thread::sleep(Duration::from_millis(1500));
        sc0 = screen(sh, a);
    }
    if let Some(w) = not_waiting(&sc0).filter(|w| !(*w == SHELLS && lim)) {
        return skip(&mut st, w);
    }
    // (#809 12/20) nothing kept by that pid: the id the SessionStart hook noted in this tab
    let own = || Some(sh.tab_get(a, b"session")).filter(|x| !x.is_empty() && x.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')));
    let Some(sid) = crate::agents::claude_sid(&sh.conf, n10(&pid), &sh.tab_get(a, b"dir")).or_else(own) else { return skip(&mut st, "找不到它的對話 id") };
    if lim || (moves(sh, a, &what) && ended_at_limit(sh, a)) {
        cut(sh, a);
    }
    // ---------- a try from here: once an hour; a failed one not again for this program ----------
    (st.at, st.tpid, st.res, st.rwhy, st.why) = (now, pid.clone(), b"doing".to_vec(), B::new(), B::new());
    save(sh, a, &st);
    let _ = crate::nf::remove_file(now_path(sh, a));
    let end = |st: &mut St, res: &str, w: &str| {
        (st.res, st.rwhy) = (res.as_bytes().to_vec(), w.as_bytes().to_vec());
        save(sh, a, st);
        // (t1h on d37e76c3) a failed try after /exit leaves the tab without its agent (a shell, a menu): said to the boss as a
        // card from that tab (kit office say), not only red in kit status
        if res == "fail" && !CLOSED.contains(&w) { // (#859 those: rescue's, below)
            office_say(a, &cat(&[a, " 自動重開沒接回：".as_bytes(), w.as_bytes(), "。對話紀錄還在，要到那一格接回（kit tab resume）或選完選單".as_bytes()]));
        }
    };
    let note = sh.tab_dir(a).join("resume");
    if waits && crate::nf::write(&note, &sid).is_err() {
        return end(&mut st, "fail", "寫不了接回記號，沒有關");
    }
    let end = |st: &mut St, res: &str, w: &str| {
        let _ = crate::nf::remove_file(&note);
        end(st, res, w)
    };
    // (#589) hc send may say it failed when the program quit as it was typed (home/t1d 12/18: failed 02:28:07, gone 02:28:09):
    // what counts is whether it went, watched below; not sent and still there: failed
    let had = sh.tab_get(a, b"pid"); // (#1245: the row's may be kit open's, the old Claude then no new one)
    let sent = exit_keys(sh, a);
    let mut t0 = Instant::now();
    let (mut entered, mut ended) = (false, false);
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let g = get(sh, a);
        // (#509) kit open waited: a new claude in the same tab is the conversation back. The one kit open notes (tab.tsv pid),
        // not hc's program in front: that is kit open itself, the same pid throughout (#801: t819 back in 2 s, said not back)
        let np = sh.tab_get(a, b"pid");
        if waits && np != pid && np != had && !np.is_empty() && crate::pending::alive(&np) && g.as_ref().is_some_and(|x| x.live) {
            return end(&mut st, "ok", "");
        }
        if !waits && g.as_ref().is_some_and(|g| shell(&g.fname)) {
            break;
        }
        if g.as_ref().is_some_and(|g| !g.live) {
            return end(&mut st, "fail", "關掉後那一格沒有留下 shell，沒有打接回指令");
        }
        // Claude's menu after /exit: its background work (Esc keeps it: not restarted), its feedback question (yours), else Enter
        if sent && !entered && t0.elapsed() >= Duration::from_millis(1500) && g.as_ref().is_some_and(|x| x.fpid == g0.fpid) {
            let sc = screen(sh, a);
            // (#601) at its usage limit its background work is stuck as it is: Enter on 1. Exit and stop tasks (only under the cursor)
            if sc.contains("Background work is running") && lim && lines(&sc).iter().any(|l| l.trim_start().starts_with("❯ 1. Exit and stop tasks")) {
                hc_anon(sh, &[b"keys", a, b"enter"]);
                entered = true;
                continue;
            }
            if sc.contains("Background work is running") {
                hc_anon(sh, &[b"keys", a, b"esc"]);
                return end(&mut st, "skip", "它還有背景工作：按了 Esc 留下，沒有重開");
            }
            if sc.contains("Send feedback") && sc.contains("Not now") {
                return end(&mut st, "fail", "停在 Claude 的問題回報選單：要人選");
            }
            // (t10v on d37e76c3) between the check and /exit it may have got a message and asked something: an Enter then is jay's Yes
            if asks(&lines(&sc)) {
                return end(&mut st, "fail", "打了 /exit 後停在權限、信任或問題提示上：要人選，沒有按 Enter");
            }
            hc_anon(sh, &[b"keys", a, b"enter"]);
            entered = true;
        }
        if t0.elapsed() > Duration::from_secs(if waits { 60 } else { 30 }) {
            // (#601) at its limit with background work, Claude 2.1.352 takes /exit as one more message and keeps the full
            // login (12/18: eight /exit typed, still there): once, its process is ended, the same wait then for kit open
            if sent && lim && !ended && g.as_ref().is_some_and(|x| x.fpid == g0.fpid) {
                if crate::swap::mark(&sh.tab_dir(a)).is_some() {
                    return end(&mut st, "skip", "這格是別家的程式代著（kit tab use），不照它寫的程式編號關"); // (tab.tsv is that one's to write)
                }
                end_proc(if waits && crate::pending::alive(&had) { &had } else { &pid }); // (Claude's, not the one in front: a tab kit open runs in itself would close with it, #801)
                (ended, t0) = (true, Instant::now());
                continue;
            }
            return end(&mut st, "fail", if !sent { "/exit 沒送出去" } else if waits { "打了 /exit，60 秒還沒在同一格接回" } else { "打了 /exit，30 秒還沒關掉" });
        }
    }
    // (#492 action 135) a tab that never talked prints no resume line; one whose login changed prints another id: kit open
    // then starts a new conversation as its role (never talked) or carries the old one on under a new id (another login:
    // --fork-session, #601 action 28; the SessionStart hook notes the new id as the tab's session), so the shell in front is enough
    let fresh = crate::run::resume_goes_fresh(sh, a, &sid);
    // (#1068 home/t4c 12/24: said another conversation's 2 s after /exit, its own line there when looked at) the line may
    // come after the shell is in front: read again for 5 s
    let (mut seen, t0) = (resume_id(&screen(sh, a)), Instant::now());
    while !fresh && !(ended && seen.is_none()) && seen.as_ref().is_none_or(|r| r.as_bytes() != sid.as_slice()) && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(500));
        seen = resume_id(&screen(sh, a));
    }
    match seen {
        _ if fresh => {}
        // (#601) ended by kit (end_proc), it may print no resume line: the conversation kit read before (sid) is typed back
        None if ended => {}
        None => return end(&mut st, "fail", "畫面上找不到它印的接回指令，沒有打"),
        Some(r) if r.as_bytes() != sid.as_slice() => {
            let own = String::from_utf8_lossy(&sid).chars().take(8).collect::<String>();
            return end(&mut st, "fail", &format!("畫面上的接回指令（{}）不是原本那個對話（{own}），沒有打", r.chars().take(8).collect::<String>()));
        }
        _ => {}
    }
    if sh.tab_get(a, b"session") != sid {
        sh.tab_set(a, b"session", &sid);
    }
    if let Err(w) = new_holder(sh, a) {
        return end(&mut st, "fail", w);
    }
    if crate::agents::tab_resume_main(&[a.to_vec(), b"--json".to_vec()]) != 0 {
        return end(&mut st, "fail", "接回指令沒打進去（kit tab resume）");
    }
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_secs(1));
        if get(sh, a).is_some_and(|g| g.live && !g.fname.is_empty() && !shell(&g.fname)) {
            return end(&mut st, "ok", "");
        }
    }
    end(&mut st, "fail", "接回的程式沒有起來（還是 shell）")
}

/// (#1362) TAB, its agent gone and its shell in front, in a PTY host of an older hc that takes orders from a program in a sandbox
/// (GPT in for Claude could type into any terminal there): the shell ended, for hc to open the kept terminal again, same address,
/// in the host it has now. Only a cell with a role; not one with terminals of its own opened from it (they would end with it),
/// nor with anything of root's under its shell. Err: no shell came back, or not in a host that refuses
fn new_holder(sh: &Sh, a: &[u8]) -> Result<(), &'static str> {
    if !cfg!(unix) || sh.tab_get(a, b"agent").is_empty() || sh.maybe_root(a) {
        return Ok(());
    }
    // (its shell's pid, kept and nothing else in front; what opened it)
    let look = |a: &[u8]| -> Option<(i64, bool, B)> {
        let (ok, o, _) = sh.hc(&[b"get", a, b"--json"]);
        let l = leaves(&o);
        let v = |k: &[&[u8]]| l.iter().find(|(x, _)| x.iter().map(|x| x.as_slice()).eq(k.iter().copied())).map(|(_, v)| crate::office::unq(v)).unwrap_or_default();
        let (pid, front) = (n10(&v(&[b"pid"])), n10(&v(&[b"foreground", b"pid"])));
        (ok && v(&[b"state"]) == b"live").then(|| (pid, v(&[b"keep"]) == b"true" && pid > 1 && pid == front && shell(&v(&[b"foreground", b"name"])), v(&[b"parent"])))
    };
    // (what the host PID is in says of sandboxed programs; None: not said)
    let refuses = |pid: i64| -> Option<bool> {
        let host = crate::sh::proc_ppid(pid);
        let (ok, o, _) = sh.hc(&[b"--json", b"server", b"status"]);
        let l = leaves(&o);
        let at = l.iter().find(|(k, v)| matches!(&k[..], [h, _, f] if h == b"holders" && f == b"pid") && n10(v) == host).map(|(k, _)| k[1].clone()).filter(|_| ok && host > 1)?;
        l.iter().find(|(k, _)| matches!(&k[..], [h, i, f] if h == b"holders" && *i == at && f == b"refuses_sandboxed")).map(|(_, v)| v.trim_ascii() == b"true")
    };
    let born = |pid: i64| crate::sh::cmd_out("ps", &["-o", "lstart=", "-p", &pid.to_string()]).filter(|x| !x.trim_ascii().is_empty());
    let Some((pid, true, _)) = look(a) else { return Ok(()) };
    let Some(b) = born(pid) else { return Ok(()) };
    if refuses(pid) != Some(false) || !own_all(pid) {
        return Ok(());
    }
    let (ok, o, _) = sh.hc(&[b"ls", b"--json"]);
    let mut all = leaves(&o).into_iter().filter(|(k, _)| matches!(&k[..], [t, _, f] if t == b"terminals" && f == b"address")).map(|(_, v)| crate::office::unq(&v));
    if !ok || all.any(|t| !t.contains(&b'/') && look(&t).is_none_or(|x| x.2 == a)) || !look(a).is_some_and(|x| x.1 && x.0 == pid) || born(pid).as_ref() != Some(&b) {
        return Ok(());
    }
    end_now(pid);
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(500));
        if let Some((new, true, _)) = look(a).filter(|x| x.0 != pid) {
            std::thread::sleep(Duration::from_millis(1500)); // (its prompt up)
            return if refuses(new) == Some(true) { Ok(()) } else { Err("那一格的 shell 換過了，但所在的 Herdr holder 還是擋不住沙箱，沒有打接回指令") };
        }
    }
    Err("換到新的 Herdr holder 時，那一格的 shell 20 秒沒有回來")
}
/// PID and every process under it are this account's (the list could not be read: not)
fn own_all(pid: i64) -> bool {
    let t: Vec<(i64, i64, i64)> = crate::sh::cmd_out("ps", &["-A", "-o", "pid=", "-o", "ppid=", "-o", "uid="])
        .unwrap_or_default()
        .split(|&c| c == b'\n')
        .filter_map(|l| {
            let w = crate::awk::words(l);
            (w.len() == 3).then(|| (n10(w[0]), n10(w[1]), n10(w[2])))
        })
        .collect();
    let uid = |p: i64| t.iter().find(|x| x.0 == p).map(|x| x.2);
    let me = uid(std::process::id() as i64);
    me.is_some() && uid(pid) == me && desc(&t.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>(), pid).into_iter().all(|p| uid(p) == me)
}
/// PID ended at once: an interactive shell goes on after a plain request
fn end_now(pid: i64) {
    #[cfg(unix)]
    if let Ok(n) = i32::try_from(pid) {
        extern "C" {
            fn kill(p: i32, s: i32) -> i32;
        }
        if n > 1 {
            unsafe { kill(n, 9) };
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}

/// kit status --json's relaunch rows (address, tool, what, pid): the Kit mod's as before (address, tool, what; as bash too:
/// KIT_RS_AS_BASH); this patrol's (mine) with no "tool" (the Kit mod's relaunchFromKit leaves a row without one) and "by":
/// "patrol", "since" (ms: how long it has been old), "why" (why it waits now) and "last" (its last try: at, result ok | fail
/// | skip | doing, why); and the ones whose try failed in the last day and whose program is gone (red until someone looks)
pub(crate) fn rows_json(sh: &Sh, rows: &[[B; 4]]) -> B {
    let old = std::env::var_os("KIT_RS_AS_BASH").is_some_and(|v| !v.is_empty());
    let mut o = B::new();
    let (now, mut seen) = (sh.now(), Vec::new());
    let at = listed_at(sh, now);
    let nul = |x: &[u8]| if x.is_empty() { b"null".to_vec() } else { json_s(x) };
    let last = |st: &St| -> B {
        if st.at <= 0 {
            return b"null".to_vec();
        }
        cat(&[b"{\"at\": ", st.at.to_string().as_bytes(), b"000, \"result\": ", &json_s(&st.res), b", \"why\": ", &nul(&st.rwhy), b"}"])
    };
    for [a, t, w, pid] in rows {
        if crate::claude_model::there(sh, pid, w) {
            continue;
        }
        if !o.is_empty() {
            o.extend_from_slice(b", ");
        }
        let urgent: &[u8] = if !old && asked_now(sh, a, pid) { b", \"now\": true" } else { b"" };
        if old || !mine(sh, a, t, w) {
            o.extend_from_slice(&cat(&[b"{\"address\": ", &json_s(a), b", \"tool\": ", &json_s(t), b", \"what\": ", &json_s(w), urgent, b"}"]));
            continue;
        }
        seen.push(a.clone());
        let st = load(sh, a);
        let same = st.pid == *pid;
        let since = if same && st.since > 0 { st.since } else { at };
        o.extend_from_slice(&cat(&[
            b"{\"address\": ", &json_s(a), b", \"what\": ", &json_s(w), b", \"by\": \"patrol\", \"since\": ", since.to_string().as_bytes(),
            b"000, \"why\": ", &nul(if same { st.why.as_slice() } else { &[] }), b", \"last\": ", &last(&st), urgent, b"}",
        ]));
    }
    if old {
        return o;
    }
    let mut gone: Vec<B> = crate::nf::read_dir(dir(sh)).into_iter().flatten().flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|n| !n.starts_with(b".") && !n.ends_with(b".lock") && !seen.contains(n)).collect();
    gone.sort();
    for a in gone {
        let st = load(sh, &a);
        if st.res != b"fail" || now - st.at > 86400 {
            continue;
        }
        if !o.is_empty() {
            o.extend_from_slice(b", ");
        }
        o.extend_from_slice(&cat(&[b"{\"address\": ", &json_s(&a), b", \"what\": ", &json_s(&st.what), b", \"by\": \"patrol\", \"since\": ", st.since.to_string().as_bytes(), b"000, \"why\": null, \"last\": ", &last(&st), b"}"]));
    }
    o
}

#[cfg(test)]
mod t {
    #[test]
    fn refused() {
        use super::{refused, NOTICE, REFUSED};
        let end = "\n\n────\n❯ \n────\n  Opus 5.5 · context 17%\n  ⏵⏵ auto mode on (shift+tab to cycle)\n";
        assert_eq!(refused(&format!("⏺ Bash(x)\n  20 actions were refused and no work went ahead in\n  between, so Claude stopped.{end}")), Some(REFUSED));
        assert_eq!(refused(&format!("  Calls that need the classifier are denied until\n  permissions.denyInsteadOfPrompting is off and the notice is answered.{end}")), Some(NOTICE));
        // said long before the end; typed in the box
        assert_eq!(refused(&format!("  20 actions were refused and no work went ahead in between\n{}{end}", "⏺ 做別的\n".repeat(9))), None);
        assert_eq!(refused("⏺ 好了\n❯ 20 actions were refused and no work went ahead in between\n"), None);
    }
    // (#1120) the questions on the cards' machine: jay's answer to a tab here read from that one's kit pending --json
    #[cfg(unix)]
    #[test]
    fn far_answers() {
        use super::{far_rows, said};
        // (a throwaway key's: what jay's phone signs, herdr-decision-v1 … cardhost)
        let key = b"BGSrJpLCmGOh/ozmtMw7uNk9fV8rjDrSt+eSDAYwvitSSaO1UJaooVJtkx++FzUC3qhA3kMzbO7/4GFAq/6z24w=";
        let sig = "MEQCIBYxSKJ6yljaJnkU0KZGRX1OllgDinulbTyPJKf30HVhAiAflZV19tjhq9tM/ixLJb+cnzh+iyX4BrCvb0TjmYNGFQ==";
        let row = |id: &str, tab: &str, ans: &str, sig: &str, at: i64| format!("{{\"id\": \"{id}\", \"question\": \"要你同意：刪掉舊的\", \"answer\": \"{ans}\", \"at\": {at}000, \"host\": \"cardhost\", \"tab\": \"{tab}\", \"agent\": null, \"signed\": true, \"task\": 1120, \"sig\": {}, \"from\": \"phone\", \"by\": null}}", if sig.is_empty() { "null".into() } else { format!("\"{sig}\"") });
        let ask = |id: &str, rows: &[String]| {
            let j = format!("{{\"pending\": [], \"answered\": [{}]}}\n", rows.join(", "));
            said(&far_rows(j.as_bytes(), b"hm/t2").unwrap(), id.as_bytes(), 1100, &mut |m, g| crate::pend_ans::dec_check(m, g, key) == 0).map(|(q, a)| String::from_utf8([q, b"|".to_vec(), a].concat()).unwrap())
        };
        let yes = Some("要你同意：刪掉舊的|可以".to_string());
        assert_eq!(ask("rm-x", &[row("rm-x", "hm/t2", "可以", "", 1000)]), yes);
        assert_eq!(ask("del-x", &[row("del-x", "hm/t2", "可以", sig, 1000)]), yes);
        // another machine's tab of that number, the cards' machine's own one, a longer name
        for t in ["cards1/t2", "t2", "xhm/t2", "hm/t22"] {
            assert_eq!(ask("rm-x", &[row("rm-x", t, "可以", "", 1000)]), None, "{t}");
        }
        // 不要, also after an earlier 可以 (the list is newest first)
        assert_eq!(ask("rm-x", &[row("rm-x", "hm/t2", "不要", "", 1050), row("rm-x", "hm/t2", "可以", "", 1000)]), None);
        // the signature: one letter of it, what it was signed for, none
        assert_eq!(ask("del-x", &[row("del-x", "hm/t2", "可以", &sig.replacen("YxS", "YxT", 1), 1000)]), None);
        assert_eq!(ask("del-x", &[row("del-x", "hm/t2", "同意", sig, 1000)]), None);
        assert_eq!(ask("del-x", &[row("del-x", "hm/t2", "可以", "", 1000)]), None);
        // not asked: not the same as no answer
        assert!(far_rows(b"", b"hm/t2").is_none() && far_rows(b"{\"error\": {\"code\": \"unreachable\"}}", b"hm/t2").is_none());
        assert!(far_rows(b"{\"pending\": [], \"answered\": []}", b"hm/t2").is_some_and(|r| r.is_empty()));
    }
    #[test]
    fn screens() {
        use super::{limited, not_waiting, resume_id};
        let idle = "⏺ 好了\n\n────\n❯ \n────\n  Opus 5.5 · context 17%\n  ⏵⏵ auto mode on (shift+tab to cycle)\n";
        assert_eq!(not_waiting(idle), None);
        assert!(not_waiting("────\n❯ 我在打字\n────\n").is_some());
        assert_eq!(not_waiting("────\n❯ Try \"write a test for <filepath>\"\n────\n"), None);
        assert!(not_waiting("Do you want to proceed?\n❯ 1. Yes\n  2. No\n\nEsc to cancel\n").is_some());
        assert!(not_waiting("❯ \n  · 2 shells · ↓ to manage\n").is_some());
        let lim = "  ⎿ You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n❯ \n  · 3 shells · ↓ to manage\n";
        assert!(limited(b"error", lim) && !limited(b"idle", lim) && !limited(b"error", "❯ \n"));
        assert!(!limited(b"error", "Autocompact is thrashing: the context refilled to the limit\n❯ \n"));
        assert!(limited(b"error", "  Usage limit reached · limit resets 10am (Asia/Taipei)\n") && limited(b"error", "  5-hour limit reached ∙ resets 3pm\n") && !limited(b"error", "the rate limit middleware resets the counter\n"));
        // (#601) its /exit menu for background work under the limit line: 16 lines down, still seen
        let menu = format!("{lim}Background work is running\n The following will stop when you exit:\n{}  ❯ 1. Exit and stop tasks\n    2. Move to background and exit\n    3. Stay\n  enter to confirm · esc to cancel\n", "  shell · a\n".repeat(9));
        assert!(limited(b"error", &menu) && super::lines(&menu).len() > 16);
        // (#601) its limit menu: Enter only on 1, never on 2 (extra usage costs money)
        let ask = "  Usage limit reached · limit resets 10am (Asia/Taipei)\n  ❯ 1. Stop and wait for limit to reset\n    2. Switch to extra usage\n";
        assert!(super::at_menu(b"blocked", ask) && !super::at_menu(b"blocked", "Do you want to proceed?\n❯ 1. Stop and wait for limit to reset\n  2. No\nEsc to cancel\n"));
        assert!(limited(b"error", ask) && super::stop_wait(ask) && !super::stop_wait(&ask.replace("❯ 1.", "  1.").replace("  2. Switch", "❯ 2. Switch")));
        // (#601) Claude's list of background sessions: by its header or by its box; a conversation that only names it is not it
        assert!(super::agents_view("  Your session moved to the background · enter to open · esc to return\n❯ describe a task for a new session\n"));
        assert!(super::agents_view("────\n❯ describe a task for a new session\n────\n") && !super::agents_view(idle) && !super::agents_view("⏺ 打 describe a task for a new session 就會開新的\n❯ \n"));
        // the words quoted in the middle of a conversation (a tab reading this code), its own box at the bottom
        let quoted = format!("  Your session moved to the background · enter to open\n{}⏺ 好\n────\n❯ \n────\n", "⏺ 讀 relaunch.rs\n".repeat(14));
        assert!(!super::agents_view(&quoted) && !super::agents_view("⏺ sc.contains(\"session moved to the background\")\n❯ \n"));
        assert!(not_waiting("✻ Working… (esc to interrupt)\n❯ \n").is_some());
        assert!(not_waiting("no prompt at all\n").is_some());
        // after /exit: a permission prompt that came up meanwhile is never Entered; Claude's menu or its /exit still in the box is
        let perm = "⏺ Bash(rm -rf build)\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n /exit\n Esc to cancel · Tab to amend\n";
        assert!(super::asks(&super::lines(perm)));
        assert!(super::asks(&super::lines("Do you trust the files in this folder?\n❯ 1. Yes, proceed\nEnter to confirm · Esc to exit\n")));
        assert!(!super::asks(&super::lines("────\n❯ /exit\n────\n  /exit   Exit the REPL\n")));
        assert_eq!(resume_id("bye\nResume this session with:\nclaude --resume 67cdd347-0fe2-4414-8197-d53016595ccb\n$ \n").as_deref(), Some("67cdd347-0fe2-4414-8197-d53016595ccb"));
        assert_eq!(resume_id("claude --resume\n$ kit open claude\n"), None);
        // a window narrower than the line; words after a whole id are not its rest
        assert_eq!(resume_id("claude --resume 67cdd347-0fe2-44\n14-8197-d53016595ccb\n$ \n").as_deref(), Some("67cdd347-0fe2-4414-8197-d53016595ccb"));
        assert_eq!(resume_id("claude --resume 67cdd347-0fe2-4414-8197-d53016595ccb\nabc\n").as_deref(), Some("67cdd347-0fe2-4414-8197-d53016595ccb"));
        assert!(super::shell(b"-zsh") && super::shell(b"pwsh.exe") && super::shell(b"bash") && !super::shell(b"claude"));
        assert_eq!(super::desc(&[(2, 1), (3, 2), (4, 9), (5, 3)], 1), vec![2, 3, 5]);
    }
}

/// end_proc PID : that program ended (unix SIGTERM: Claude keeps its conversation; Windows taskkill /F, with what runs under
/// it: PID is kit's there, Claude its child)
#[cfg(unix)]
pub(crate) fn kill(pid: i32, sig: i32) {
    extern "C" {
        #[link_name = "kill"]
        fn c_kill(p: i32, s: i32) -> i32;
    }
    // SAFETY: a number and a signal; a pid that is gone is an error nobody reads
    unsafe { c_kill(pid, sig) };
}
pub(crate) fn end_proc(pid: &[u8]) {
    let Some(n) = std::str::from_utf8(pid).ok().and_then(|x| x.trim().parse::<i32>().ok()).filter(|&n| n > 1) else { return };
    #[cfg(unix)]
    kill(n, 15);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &n.to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000).status();
    }
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn live_pid_uses_the_swapped_gpt_pid_when_tab_tsv_has_none() {
        let dir = crate::os::mktemp_d("kit-relaunch-gpt-pid").unwrap();
        let sh = crate::sh::Sh::new(dir.clone());
        let tab = format!("gpt{}", std::process::id());
        let tab_dir = sh.tab_dir(tab.as_bytes());
        crate::nf::create_dir_all(&tab_dir).unwrap();
        crate::nf::write(
            tab_dir.join("tab.tsv"),
            format!("agent\treviewer\ntool\tcodex\ndir\t{}\n", dir.display()),
        ).unwrap();
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let swap = dir.join("ctx/gpt-swap");
        crate::nf::create_dir_all(&swap).unwrap();
        crate::nf::write(
            swap.join(&tab),
            format!("in\tclaude\tcodex\t01a00000-0000-7000-8000-000000000001\t{}\tab12\treviewer\t{}\tGPT\n", sh.now(), dir.display()),
        ).unwrap();
        crate::nf::write(swap.join(format!(".pid-{tab}")), format!("{} {}\n", child.id(), std::process::id())).unwrap();
        assert_eq!(crate::swap::mark(&tab_dir).unwrap().step, "in");
        assert!(crate::swap::gpt_in(&sh, tab.as_bytes()));
        assert_eq!(super::parent(child.id() as i64), Some(std::process::id() as i64));

        let found = super::live_pid(&sh, tab.as_bytes());

        let _ = child.kill();
        let _ = child.wait();
        crate::nf::remove_dir_all(dir).unwrap();
        assert_eq!(found, Some(child.id().to_string().into_bytes()));
    }

    #[test]
    fn a_shell_with_anything_of_roots_under_it_is_not_ended() {
        // (one of this account's; not this test itself: ps is under it, and is root's on a Mac)
        let mut c = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let own = super::own_all(c.id() as i64);
        let _ = c.kill();
        let _ = c.wait();
        assert!(own);
        // (root's first process, and one that is not there)
        assert!(!super::own_all(1));
        assert!(!super::own_all(-5));
    }
}
