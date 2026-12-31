//! tools.seen_urls (#643): the MCP tools of a role that may hand over only web addresses its own searches gave back. A role that
//! reads strangers' pages all day can be talked into making an address up, and one made up can carry out what it read. Claude asks
//! kit mcp-only-hook before each call (run.rs, only_hooks); GPT's calls go by way of kit mcp-gate, which asks here itself (#1508).
//! Here is what is said of the addresses in it.
use crate::card::B;
use crate::hook::json_unq;
use crate::sh::leaves;
use std::collections::HashSet;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn has(s: &[u8], x: &[u8]) -> bool {
    s.windows(x.len()).any(|w| w == x)
}

/// tools.seen_urls' first entry kit refuses, and why: only mcp__SERVER__TOOL, exact, of a server in the role's mcp and one tools.only
/// opens (else no hook asks), and WebSearch in tools.only (else no address was ever seen)
pub(crate) fn bad(seen: &[B], only: &[u8], mcp: &[&[u8]]) -> Option<(B, &'static str)> {
    let only: Vec<&[u8]> = only.split(|c| *c == b',').map(<[u8]>::trim_ascii).collect();
    for t in names(seen) {
        if !t.strip_prefix(b"mcp__").is_some_and(|r| has(r, b"__") && r.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c))) {
            return Some((t.to_vec(), "只收確切的 mcp__伺服器__工具（英數字、_、-）"));
        }
        if !mcp.iter().any(|m| t.starts_with(&cat(&[b"mcp__", m, b"__"]))) {
            return Some((t.to_vec(), "這個角色的 mcp 沒有這個伺服器"));
        }
        if !only.iter().any(|o| *o == t || o.strip_suffix(b"*").is_some_and(|p| p.starts_with(b"mcp__") && t.starts_with(p))) {
            return Some((t.to_vec(), "tools.only 沒有它"));
        }
        if !only.contains(&&b"WebSearch"[..]) {
            return Some((t.to_vec(), "tools.only 沒有 WebSearch，沒有搜尋結果可以比"));
        }
    }
    None
}
pub(crate) fn names(seen: &[B]) -> impl Iterator<Item = &[u8]> {
    seen.iter().map(|t| t.trim_ascii()).filter(|t| !t.is_empty())
}

/// HIN: PreToolUse's JSON. Why the call is denied; None: every address in it is, byte for byte, one WebSearch gave back in this
/// conversation (or there is none in it). An address: any string link says has one (//host/x is one to a page that shows it)
pub(crate) fn refuse(hin: &[u8]) -> Option<B> {
    // (Claude lets the call through when a hook is over its time, 10 s: denied before that)
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(8));
        crate::sh::put(false, &crate::hook::deny("kit：這段對話的紀錄太久沒讀完，核不了網址，這次先不能交。等一下再交一次；一直這樣就在回覆裡說一聲".as_bytes()));
        std::process::exit(0);
    });
    unseen(hin, || log_of(hin).map(|l| searched(&l)))
}

/// the same for a call GPT makes with ARGS (JSON) in its conversation THREAD: what Codex itself wrote down that its search gave back
pub(crate) fn refuse_gpt(args: &[u8], thread: &str) -> Option<B> {
    let hin = cat(&[b"{\"tool_input\":", args, b"}"]);
    let ask = || unseen(&hin, || codex_log(thread).map(|l| searched_gpt(&l, thread)));
    // (Codex writes the search down as it goes on: one just made may not be there yet)
    ask().and_then(|_| {
        std::thread::sleep(std::time::Duration::from_secs(1));
        ask()
    })
}

/// why the addresses in HIN's tool_input may not be handed over; GOT: those its searches gave back (None: cannot be read)
fn unseen(hin: &[u8], got: impl Fn() -> Option<HashSet<B>>) -> Option<B> {
    let mut urls: Vec<B> = Vec::new();
    for (p, v) in leaves(hin).iter().filter(|(p, _)| p.first().is_some_and(|k| k == b"tool_input")) {
        let c = ctl(v);
        let v = json_unq(v);
        if p.iter().any(|k| link(&json_unq(k))) {
            return Some("kit：網址只能放在值裡，不能當欄位名稱".into());
        }
        // (json_unq again: an address written \u0068ttps:\/\/ inside a JSON text)
        if link(&v) || link(&json_unq(&v)) {
            match inner(&v).filter(|_| !c) {
                Some(u) => urls.extend(u),
                None => return Some("kit：有網址時，交的要是一段正確的 JSON（雙引號、結尾沒有多的逗號），前後不要有別的字。改好再交一次".into()),
            }
        }
    }
    if urls.is_empty() {
        return None;
    }
    let Some(got) = got() else {
        return Some("kit：讀不到這段對話的紀錄，核不了網址，先不能交。在回覆裡說一聲，請管 kit 的人看".into());
    };
    let u = urls.into_iter().find(|u| !got.contains(u))?;
    let u: String = String::from_utf8_lossy(&u).chars().take(300).collect();
    Some(cat(&["kit：交的網址要在這段對話的搜尋結果裡出現過，這個沒有：".as_bytes(), u.as_bytes(), "。照 WebSearch 結果裡的網址原樣交（一個字都不改、自己一欄，不跟別的字寫在一起）；沒搜尋到的就拿掉那一筆，再交一次".as_bytes()]))
}

/// S has an address in it as a browser reads one: // (\ is / there), or https: with one / or none after it ("HTTPS: how it
/// works" is a title)
fn link(s: &[u8]) -> bool {
    let l = s.to_ascii_lowercase();
    s.windows(2).any(|w| w.iter().all(|c| matches!(c, b'/' | b'\\'))) || [&b"http:"[..], b"https:"].iter().any(|k| l.windows(k.len() + 1).any(|w| w.starts_with(k) && !w.ends_with(b" ")))
}
/// S, a JSON string as written, has \b or \f in it: json_unq reads them as the letters b and f, so an address with one would
/// pass as one seen, and carry a mark out
fn ctl(s: &[u8]) -> bool {
    let mut i = 0;
    while i + 1 < s.len() {
        if s[i] == b'\\' {
            if matches!(s[i + 1], b'b' | b'f') {
                return true;
            }
            i += 1;
        }
        i += 1;
    }
    false
}

/// the strings with an address in one argument, V: V itself, or those of the JSON it is (a ``` fence around it as the server takes
/// it off). None: neither, so the server could read another address in it than kit does
fn inner(v: &[u8]) -> Option<Vec<B>> {
    let mut t = v.trim_ascii();
    if t.starts_with(b"```") {
        t = &t[t.iter().position(|c| *c == b'\n')? + 1..];
        t = t.strip_suffix(b"```").unwrap_or(t).trim_ascii();
    }
    if !matches!(t.first(), Some(b'{' | b'[')) {
        return (!v.iter().any(|c| c.is_ascii_whitespace() || b"{[\"\\".contains(c))).then(|| vec![v.to_vec()]);
    }
    crate::json::Doc::parse(t).ok()?;
    let mut o = Vec::new();
    for (p, x) in leaves(t) {
        if p.iter().any(|k| link(&json_unq(k))) {
            return None;
        }
        let c = ctl(&x);
        let x = json_unq(&x);
        if link(&x) {
            if c {
                return None;
            }
            o.push(x);
        }
    }
    Some(o)
}

/// transcript_path's file, read
fn log_of(hin: &[u8]) -> Option<B> {
    use crate::os::OsStrExt as _;
    let f = leaves(hin).into_iter().find(|(p, _)| p.len() == 1 && p[0] == b"transcript_path").map(|x| json_unq(&x.1)).filter(|f| !f.is_empty())?;
    crate::nf::read(std::path::Path::new(std::ffi::OsStr::from_bytes(&f))).ok()
}

/// the addresses WebSearch gave back in LOG, Claude's own record of the conversation (one JSON a line): of each call to it, the url
/// fields of its result. Not what the model wrote, not its summary of the search, not another tool's answer
fn searched(log: &[u8]) -> HashSet<B> {
    let mut calls: HashSet<B> = HashSet::new();
    let mut got = HashSet::new();
    let is = |l: &[(Vec<B>, B)], p: &[&[u8]], v: &[u8]| l.iter().any(|(q, x)| q.len() == p.len() && q.iter().zip(p).all(|(a, b)| a == b) && json_unq(x) == v);
    for line in log.split(|c| *c == b'\n') {
        let (call, back) = (has(line, b"\"WebSearch\""), has(line, b"\"toolUseResult\""));
        if !call && !back {
            continue;
        }
        let l = leaves(line);
        // message.content.N.KEY
        let part = |p: &[B], k: &[u8]| p.len() == 4 && p[0] == b"message" && p[1] == b"content" && p[3] == k;
        if call && is(&l, &[b"type"], b"assistant") {
            for (p, x) in l.iter().filter(|(p, _)| part(p, b"id")) {
                if is(&l, &[b"message", b"content", &p[2], b"type"], b"tool_use") && is(&l, &[b"message", b"content", &p[2], b"name"], b"WebSearch") {
                    calls.insert(json_unq(x));
                }
            }
        } else if back && is(&l, &[b"type"], b"user") {
            let ids: Vec<B> = l.iter().filter(|(p, _)| part(p, b"tool_use_id")).map(|x| json_unq(&x.1)).collect();
            if !ids.is_empty() && ids.iter().all(|i| calls.contains(i)) {
                // toolUseResult.results.N.content.M.url
                let url = |p: &[B]| p.len() == 6 && p[0] == b"toolUseResult" && p[1] == b"results" && p[3] == b"content" && p[5] == b"url";
                got.extend(l.iter().filter(|(p, _)| url(p)).map(|x| json_unq(&x.1)));
            }
        }
    }
    got
}

/// Codex's own record of the conversation THREAD, read
fn codex_log(thread: &str) -> Option<B> {
    if thread.len() < 32 || !thread.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
        return None;
    }
    let end = format!("-{thread}.jsonl");
    let mut at = vec![crate::rest::codex_home().join("sessions")];
    // (sessions/YEAR/MONTH/DAY)
    for _ in 0..3 {
        at = at.iter().filter_map(|d| crate::nf::read_dir(d).ok()).flat_map(|r| r.flatten().map(|e| e.path())).collect();
    }
    let f = at.iter().filter_map(|d| crate::nf::read_dir(d).ok()).flat_map(|r| r.flatten()).find(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("rollout-") && n.ends_with(&end)))?;
    crate::nf::read(&f.path()).ok()
}

/// the addresses a search gave back in LOG, Codex's record of THREAD (one JSON a line): the url of each result it numbers as one a
/// search found. Not a page GPT opened (turn0view0: it may name any), not its words, not another tool's answer
fn searched_gpt(log: &[u8], thread: &str) -> HashSet<B> {
    let mut got = HashSet::new();
    for line in log.split(|c| *c == b'\n').filter(|l| has(l, b"\"web.search\"")) {
        let l = leaves(line);
        let at = |p: &[&[u8]]| l.iter().find(|(q, _)| q.len() == p.len() && q.iter().zip(p).all(|(a, b)| a == b)).map(|(_, x)| json_unq(x));
        let is = |p: &[&[u8]], v: &str| at(p).is_some_and(|x| x == v.as_bytes());
        if !is(&[b"type"], "event_msg") || !is(&[b"payload", b"type"], "item_completed") || !is(&[b"payload", b"thread_id"], thread) || !is(&[b"payload", b"item", b"type"], "Extension") || !is(&[b"payload", b"item", b"kind"], "web.search") {
            continue;
        }
        // payload.item.results.N.url
        for (p, x) in l.iter().filter(|(p, _)| p.len() == 5 && p[0] == b"payload" && p[1] == b"item" && p[2] == b"results" && p[4] == b"url") {
            if at(&[b"payload", b"item", b"results", &p[3], b"ref_id"]).is_some_and(|r| found(&r)) {
                got.insert(json_unq(x));
            }
        }
    }
    got
}
/// turn3search11, or the like of a search for papers, news, films
fn found(r: &[u8]) -> bool {
    let num = |s: &[u8]| s.iter().take_while(|c| c.is_ascii_digit()).count();
    r.strip_prefix(b"turn").filter(|r| num(r) > 0).map(|r| &r[num(r)..]).is_some_and(|r| {
        [&b"search"[..], b"academia", b"news", b"youtube"].iter().any(|k| r.strip_prefix(*k).is_some_and(|n| !n.is_empty() && num(n) == n.len()))
    })
}
