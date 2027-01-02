//! (#1150) a source an agent cannot reach (a tool its role lacks, a server that does not answer, a sign-in refused, a *_source
//! that finds nothing, a server whose writes or pages are used up for the day), told to the ones who can mend it at once: seldom does the cell itself say so. Claude's PostToolUse,
//! PostToolUseFailure (kit task stopcheck --mid) and PreToolUse (kit mcp-only-hook) see each; 3 times by one cell (need()), or by
//! 2 cells, in 30 minutes: an action on office.conf's miss_task= for miss_agent=, once a day for the same thing on one machine.
//! miss_skip=TOOL,…: tools a role is meant not to have. No miss_task=: nothing is kept.

use crate::card::B;
use crate::hook::{json_at, json_unq};
use crate::sh::{cat, index_of, Sh};
use std::io::Write;

const WITHIN: i64 = 1800;
const AGAIN: i64 = 86400;

/// (what, why) of the call the hook's input HIN is the end of; none: it worked, or what failed is the agent's own to put right
fn failed(hin: &[u8]) -> Option<(B, &'static str)> {
    let s = |p: &[u8]| json_unq(&json_at(hin, &[p]));
    if s(b"hook_event_name") != b"PostToolUseFailure" {
        return None;
    }
    let (n, e) = (s(b"tool_name"), s(b"error"));
    let n = n.strip_prefix(b"mcp__")?.to_vec();
    let why = why(&n, &e)?;
    // (a server that is away or full: the server, whichever of its tools was asked)
    let what = if [NO_ANSWER, NO_SIGN_IN, FULL, NO_PAGES].contains(&why) { n[..index_of(&n, b"__").unwrap_or(n.len())].to_vec() } else { n };
    Some((what, why))
}
/// AGENT's place in a line of what is being told on now, of what could not be
const NOW: &[u8] = b"now";
const FAILED: &[u8] = b"failed";
const NOT_FOUND: &str = "找不到";
const NO_ANSWER: &str = "服務沒回";
const NO_SIGN_IN: &str = "登入被拒";
const FULL: &str = "今天的次數用完了";
const NO_PAGES: &str = "今天能讀的頁數用完了";
const BROKEN: &str = "檔案壞了打不開";
const GONE: &str = "登記的版本沒有留著";
const NOT_LISTED: &str = "角色沒開這支工具";
/// how often one cell must meet it in WITHIN: what trying again cannot mend, an agent tries once or twice and leaves
fn need(why: &str) -> usize {
    match why {
        BROKEN => 1,
        NOT_LISTED => 2,
        _ => 3,
    }
}
fn why(n: &[u8], e: &[u8]) -> Option<&'static str> {
    let e = String::from_utf8_lossy(e).to_ascii_lowercase();
    let e: String = e.chars().take(400).collect();
    let has = |w: &[&str]| w.iter().any(|w| e.contains(w));
    if has(&["write_quota: "]) {
        Some(FULL)
    } else if has(&["rate_limited: "]) && has(&["今天"]) {
        // (one that is only too fast goes by waiting: not told)
        Some(NO_PAGES)
    } else if has(&["rejected the credential", "unauthorized", "requires re-auth", "http 401"]) {
        Some(NO_SIGN_IN)
    } else if has(&["timed out", "逾時", "did not connect", "unreachable", "econnrefused", "econnreset", "fetch failed", "error posting to endpoint: <html>", "bad gateway", "service unavailable"]) && !has(&["not_found"]) {
        Some(NO_ANSWER)
    } else if n.ends_with(b"_source") && has(&["抽書的程序失敗", "filedataerror"]) {
        Some(BROKEN)
    } else if n.ends_with(b"_source") && has(&["檔案快照已經換掉"]) {
        // (#1150: the version a draft was written from, read by who checks it; hours went by with nobody told)
        Some(GONE)
    } else if n.ends_with(b"_source") && has(&["not_found"]) && !has(&["目次沒有", "有的是：", "登記的來源不是"]) {
        // (a chapter not in the book, a file not among the page's sources, a draft whose source another *_source reads: the
        // answer names the ones that are)
        Some(NOT_FOUND)
    } else {
        None
    }
}

/// after a tool call: kept, told on; what its cell is told then (empty: nothing)
pub(crate) fn after(sh: &Sh, tab: &[u8], agent: &[u8], hin: &[u8]) -> B {
    if sh.office_get("miss_task").is_empty() {
        return B::new();
    }
    failed(hin).map(|(what, why)| keep(sh, tab, agent, &what, why)).unwrap_or_default()
}
/// the tool T (mcp__SERVER__NAME) is not in the role's tools.only, ONLY: its name there by another server; none: kept, told on by
/// a kit of its own. After the deny is out, and no file read here: a hook that waits on one times out, and the tool runs
pub(crate) fn same_tool(t: &[u8], only: &[u8]) -> B {
    let name = |x: &[u8]| -> B { x.strip_prefix(b"mcp__").and_then(|r| index_of(r, b"__").map(|i| r[i + 2..].to_vec())).unwrap_or_default() };
    let n = name(t);
    only.split(|&c| c == b',').map(<[u8]>::trim_ascii).find(|x| !n.is_empty() && name(x) == n).unwrap_or_default().to_vec()
}
pub(crate) fn not_listed(t: &[u8]) {
    if t.starts_with(b"mcp__") {
        crate::task_w::patrol::detached(crate::hooks::kit_self().arg("source-miss").arg(os(t)));
    }
}

/// one line of source-miss.tsv: TIME TAB AGENT WHAT WHY, TIME "" now WHAT WHY as it is told on, then TIME "" "" WHAT WHY, or
/// TIME "" failed WHAT WHY where it could not be
fn rows(sh: &Sh) -> Vec<Vec<B>> {
    let d = crate::nf::read(sh.conf.join("source-miss.tsv")).unwrap_or_default();
    d.split(|&c| c == b'\n').map(|l| l.split(|&c| c == b'\t').map(<[u8]>::to_vec).collect::<Vec<B>>()).filter(|f| f.len() == 5).collect()
}
fn add(sh: &Sh, f: [&[u8]; 4]) {
    let p = sh.conf.join("source-miss.tsv");
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000) {
        let _ = crate::nf::rename(&p, sh.conf.join("source-miss.old.tsv"));
    }
    let l = cat(&[sh.now().to_string().as_bytes(), b"\t", &f.map(line).join(&b'\t'), b"\n"]);
    if let Ok(mut o) = crate::nf::OpenOptions::new().create(true).append(true).open(p) {
        let _ = o.write_all(&l);
    }
}
/// X on one line, without control characters
fn line(x: &[u8]) -> B {
    x.iter().map(|&c| if c < b' ' || c == 0x7f { b' ' } else { c }).collect()
}
fn at(f: &[B]) -> i64 {
    String::from_utf8_lossy(&f[0]).parse().unwrap_or(0)
}
fn keep(sh: &Sh, tab: &[u8], agent: &[u8], what: &[u8], why: &str) -> B {
    let tab = if tab.is_empty() { agent } else { tab };
    if tab.is_empty() {
        return B::new(); // (no cell of kit's)
    }
    add(sh, [tab, agent, what, why.as_bytes()]);
    let (all, now) = (rows(sh), sh.now());
    let same: Vec<&Vec<B>> = all.iter().filter(|f| f[3] == line(what) && f[4] == why.as_bytes()).collect();
    // (being told on now: two misses in the same seconds are one action)
    if same.iter().any(|f| f[1].is_empty() && f[2] != FAILED && now - at(f) < if f[2] == NOW { 60 } else { AGAIN }) {
        return B::new();
    }
    let near: Vec<&&Vec<B>> = same.iter().filter(|f| !f[1].is_empty() && now - at(f) < WITHIN).collect();
    if near.iter().filter(|f| f[1] == tab).count() < need(why) && near.iter().all(|f| f[1] == tab) {
        return B::new();
    }
    let mut cells: Vec<B> = Vec::new();
    for f in &near {
        let c = if f[2].is_empty() || f[2] == f[1] { f[1].clone() } else { cat(&[&f[2], "（".as_bytes(), &f[1], "）".as_bytes()]) };
        if !cells.contains(&c) {
            cells.push(c);
        }
    }
    // (none of the tool's own words: they may carry an address, a key, or what reads as an order to the one who gets the action)
    let m = sh.this_machine();
    let (head, end) = if why == FULL {
        ("存不進去：", "看次數被什麼用掉、要不要分開算或調，改好再請那格真的存一次，存得進去才算做完")
    } else if why == NO_PAGES {
        ("拿不到來源：", "看次數被誰用掉、有沒有重複扣、要不要分開算，改好再請那格真的抓一次，拿到才算做完")
    } else {
        ("拿不到來源：", "找出根因修好（別格管的派給它），再請那格真的抓一次，拿到才算做完")
    };
    let tx = cat(&[
        head.as_bytes(), &line(what), "（".as_bytes(), why.as_bytes(), "），".as_bytes(), &m, " 的 ".as_bytes(), &cells.join("、".as_bytes()),
        " 半小時內試了 ".as_bytes(), near.len().to_string().as_bytes(), " 次。原文在那格的對話紀錄。".as_bytes(), end.as_bytes(),
    ]);
    // (the card may be on another machine: seconds; the hook does not wait. Marked told only when it was)
    add(sh, [b"", NOW, what, why.as_bytes()]);
    let mut c = crate::hooks::kit_self();
    c.arg("source-miss").args([os(what), os(why.as_bytes()), os(&tx)]);
    crate::task_w::patrol::detached(&mut c);
    if why == FULL {
        return "今天的次數用完了，kit 正在報給負責修的人。要存的先放自己的資料夾，等次數重算再存；先做不用存的事，不要一直試".as_bytes().to_vec();
    }
    if why == NO_PAGES {
        return "今天能讀的頁數用完了，kit 正在報給負責修的人。今天不要再試；做不用讀外站的事，沒讀到的照實寫沒讀到".as_bytes().to_vec();
    }
    "這個來源拿不到，kit 正在報給負責修的人（萬一送不到，下次抓不到時會再報），修好會請你再抓一次。先做別的：不要猜編號一直試，也不要沒看到來源就自己寫".as_bytes().to_vec()
}
fn os(b: &[u8]) -> std::ffi::OsString {
    String::from_utf8_lossy(b).into_owned().into()
}

/// kit source-miss WHAT WHY TEXT: keep()'s other half, on its own: the action, then told on. kit source-miss TOOL: not_listed()'s
pub fn main(a: &[B]) -> i32 {
    let sh = Sh::new(crate::Kit::from_env().conf.clone());
    if let [t] = a {
        let what = t.strip_prefix(b"mcp__").unwrap_or(t);
        if !sh.office_get("miss_task").is_empty() && !sh.office_get("miss_skip").split(|&c| c == b',').any(|x| x.trim_ascii() == what) {
            let (tab, ag) = sh.here_tab();
            keep(&sh, &tab, &ag, what, NOT_LISTED);
        }
        return 0;
    }
    let [what, why, tx] = a else { return 2 };
    let (n, ag) = (sh.office_get("miss_task"), sh.office_get("miss_agent"));
    if n.is_empty() || !n.iter().all(u8::is_ascii_digit) {
        return 1;
    }
    // (neither: not marked, a miss after this one tries again)
    let ok = act(&sh, &n, &ag, tx, &cat(&[b"miss:", what]));
    add(&sh, [b"", if ok { b"" } else { FAILED }, what, why]);
    if ok { 0 } else { 1 }
}
/// TX, an action for the agent AG on card N, by kit itself; the card does not take it: said to its cell, once a KEY
pub(crate) fn act(sh: &Sh, n: &[u8], ag: &[u8], tx: &[u8], key: &[u8]) -> bool {
    if n.is_empty() || !n.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let mut c = crate::hooks::kit_self();
    c.args(["task", "act"]).args([os(n), os(tx)]).args(["--why", "kit 自動報的"]).env("QUIET", "1");
    if !ag.is_empty() {
        c.arg("--agent").arg(os(ag));
    }
    if c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) {
        return true;
    }
    let to = if ag.is_empty() { None } else { sh.agent_tab(ag) };
    to.is_some_and(|t| sh.tell_send(&t, &cat(&["[#".as_bytes(), n, "] 記不到卡上：".as_bytes(), tx]), Some(key), None))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn whys() {
        let w = |n: &str, e: &str| why(n.as_bytes(), e.as_bytes());
        assert_eq!(w("lib__repo_source", "Error executing tool repo_source: not_found: 只有領了的單能讀來源"), Some("找不到"));
        assert_eq!(w("lib__book_source", "Error executing tool book_source: not_found: 目次沒有「43」"), None);
        assert_eq!(w("lib__wiki_source", "Error executing tool wiki_source: not_found: 這頁登記的來源沒有「a.h」；有的是：a.c、b.c"), None);
        assert_eq!(w("lib__site_source", "Error executing tool site_source: not_found: 稿 12 登記的來源不是 site，是 book：用 book_source(book_id=34)。稿裡引用的外部網址可帶 url 讀：https://a.example/b"), None);
        assert_eq!(w("lib__wiki_source", "Error executing tool wiki_source: not_found: 沒有這頁，或這頁不能在這裡看"), Some("找不到"));
        assert_eq!(w("lib__site_source", "Error executing tool site_source: not_found: 章名文字剛好有逾時二字"), Some("找不到"));
        assert_eq!(w("lib__book_source", "Error executing tool book_source: 抽書的程序失敗（1）：FileDataError: Failed to open file"), Some("檔案壞了打不開"));
        assert_eq!(w("lib__repo_source", "Error executing tool repo_source: source_error: 這個來源只收 /net 底下的檔"), None);
        assert_eq!(w("lib__repo_source", "Error executing tool repo_source: source_error: 這個版本的檔案快照已經換掉了，等下一輪比對"), Some("登記的版本沒有留著"));
        assert_eq!(w("lib__page", "Error executing tool page: not_found"), None);
        assert_eq!(w("lib__page", "MCP server \"lib\" rejected the credential from its headersHelper"), Some("登入被拒"));
        assert_eq!(w("lib__page", "Error POSTing to endpoint: <html> <head><title>405 Not Allowed</title>"), Some("服務沒回"));
        assert_eq!(w("lib__site_source", "Error executing tool site_source: 逾時"), Some("服務沒回"));
        assert_eq!(w("lib__save", "Error POSTing to endpoint: {\"error\":\"write_quota: 今天一般的寫入已滿 540 次\"}"), Some("今天的次數用完了"));
        assert_eq!(w("lib__site_source", "Error executing tool site_source: rate_limited: 今天抓外站的次數用完了（每天 200 頁）"), Some("今天能讀的頁數用完了"));
        assert_eq!(w("lib__page", "Error executing tool page: rate_limited: 太快了，等 5 秒"), None);
        assert_eq!(w("lib__save", "Error executing tool save: bad_args: 要帶 page"), None);
    }
    /// two cells stopped by it in two different tools: the same thing, the server
    #[test]
    fn full_is_the_servers() {
        let h = |t: &str| format!(r#"{{"hook_event_name":"PostToolUseFailure","tool_name":"{t}","error":"write_quota: full"}}"#);
        for t in ["mcp__lib-write__save_page", "mcp__lib-write__enqueue"] {
            assert_eq!(failed(h(t).as_bytes()), Some((b"lib-write".to_vec(), "今天的次數用完了")));
        }
    }
}
