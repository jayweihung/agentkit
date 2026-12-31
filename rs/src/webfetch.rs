//! (#831) a page on the internet that a site kept from an agent's WebFetch, curl or wget (401, 403, 429, 503, a challenge page,
//! no answer in time): Claude's PostToolUse and PostToolUseFailure hook (kit task stopcheck --mid) says to use web_page.
//! And the other way (#1150): web_page has so many pages a day for every cell, so an agent with WebFetch tries that first (kit
//! web-first-hook, Claude's PreToolUse; run.rs adds it).

use crate::card::B;
use crate::hook::{json_at, json_unq};
use crate::sh::{cat, index_of};

/// the page the hook's input HIN says was kept back; none: something else, or one of our own hosts
pub(crate) fn blocked(hin: &[u8]) -> Option<B> {
    let s = |p: &[&[u8]]| json_unq(&json_at(hin, p));
    let failed = s(&[b"hook_event_name"]) == b"PostToolUseFailure";
    let has = |t: &[u8], w: &[&str]| w.iter().any(|w| index_of(t, w.as_bytes()).is_some());
    let (u, kept) = match &s(&[b"tool_name"])[..] {
        b"WebFetch" => {
            let t = s(&[b"tool_response", b"result"]);
            let kept = if failed {
                // (not one refused here: permissions, stopped by its person)
                has(&s(&[b"error"]).to_ascii_lowercase(), &["timeout", "timed out", "etimedout", "econnreset", "econnaborted", "socket hang up", "status code 401", "status code 403", "status code 429", "status code 503"])
            } else {
                matches!(&json_at(hin, &[b"tool_response", b"code"])[..], b"401" | b"403" | b"429" | b"503") || t.len() < 1500 && has(&t, CHALLENGE)
            };
            (s(&[b"tool_input", b"url"]), kept)
        }
        b"Bash" => {
            let c = s(&[b"tool_input", b"command"]);
            if !c.split(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))).any(|w| w == b"curl" || w == b"wget") {
                return None;
            }
            let t = if failed { s(&[b"error"]) } else { cat(&[&s(&[b"tool_response", b"stdout"]), b"\n", &s(&[b"tool_response", b"stderr"])]) };
            // (401: more often a key of one's own that is missing)
            let kept = ["403", "429", "503"].iter().any(|n| ["returned error: ", "ERROR ", "HTTP/2 ", "HTTP/1.1 "].iter().any(|b| has(&t, &[&format!("{b}{n}")])))
                || has(&t, &["curl: (28)", "curl: (56)"])
                || has(&t, CHALLENGE);
            (url_in(&c)?, kept)
        }
        _ => return None,
    };
    (kept && outside(&u)).then_some(u)
}
const CHALLENGE: &[&str] = &["Just a moment...", "Enable JavaScript and cookies to continue", "Verify you are human", "cf-challenge"];

/// the first https:// address in the command C
fn url_in(c: &[u8]) -> Option<B> {
    let u = &c[index_of(c, b"https://")?..];
    Some(u[..u.iter().position(|b| b.is_ascii_whitespace() || b"\"'`|;<>)\\".contains(b)).unwrap_or(u.len())].to_vec())
}
/// U is https on the internet: not this machine, a private address, a name with no dot
fn outside(u: &[u8]) -> bool {
    let Some(r) = u.strip_prefix(b"https://") else { return false };
    let h = r.split(|b| matches!(b, b'/' | b'?' | b'#')).next().unwrap_or(b"");
    let h = h.rsplit(|&b| b == b'@').next().unwrap_or(b"");
    let h = String::from_utf8_lossy(h.split(|&b| b == b':').next().unwrap_or(b"")).to_ascii_lowercase();
    h.contains('.') && h.parse::<std::net::Ipv4Addr>().is_err() && ![".local", ".internal", ".localhost"].iter().any(|e| h.ends_with(e))
}
/// what the agent is told about U
pub(crate) fn hint(u: &[u8]) -> B {
    cat(&[
        u,
        " 擋了直接抓（或逾時）。有 web_page 工具就用它抓同一個網址，它會改走代理和瀏覽器；沒有這個工具就換公開來源，或在卡上派給 fact-checker。web_page 說是 robots 或付費牆就停，不要繞。".as_bytes(),
    ])
}

/// kit web-first-hook: Claude's PreToolUse on stdin, before a web_page of a cell that has WebFetch
pub fn first_main() -> i32 {
    crate::sh::json_out(true);
    let hin = crate::hooks::stdin_all();
    if let Some(why) = first(&hin, &logs(&hin)) {
        crate::sh::put(false, &crate::hook::deny(&why));
    }
    0
}
/// this conversation's record; in a subagent, the subagent's own (beside it: SESSION/subagents/agent-ID.jsonl). None: not read
fn logs(hin: &[u8]) -> Option<B> {
    use crate::os::OsStrExt as _;
    let f = json_unq(&json_at(hin, &[b"transcript_path"]));
    let id = json_unq(&json_at(hin, &[b"agent_id"]));
    let f = if id.is_empty() {
        f
    } else {
        if !id.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c)) {
            return None;
        }
        cat(&[f.strip_suffix(b".jsonl")?, b"/subagents/agent-", &id, b".jsonl"])
    };
    crate::nf::read(std::path::Path::new(std::ffi::OsStr::from_bytes(&f))).ok()
}
/// why the web_page call HIN waits: LOG has no WebFetch of its page yet. Let through: a PDF (WebFetch reads no words there), the next
/// part of a page (offset), a record that cannot be read, a second call for the page, and an agent the record says has no WebFetch
/// (#693, 12/31: Claude Code gives it to few cells now, and the others were refused each page once)
fn first(hin: &[u8], log: &Option<B>) -> Option<B> {
    let i = |k: &[u8]| json_unq(&json_at(hin, &[b"tool_input", k]));
    let page = |u: B| u.split(|&c| c == b'#').next().unwrap_or(b"").to_vec();
    let u = page(i(b"url"));
    let off = i(b"offset");
    let path = u.split(|&c| c == b'?').next().unwrap_or(b"").to_ascii_lowercase();
    if !json_unq(&json_at(hin, &[b"tool_name"])).ends_with(b"__web_page") || !outside(&u) || !matches!(&off[..], b"" | b"0" | b"null") || path.ends_with(b".pdf") {
        return None;
    }
    let me = json_unq(&json_at(hin, &[b"tool_use_id"]));
    let log = log.as_ref()?;
    // (the tools it was last sent with; the quotes of a text in the line are escaped)
    let sent = log.split(|&c| c == b'\n').rev().find(|l| l.starts_with(b"{\"type\":\"api-request-shape\"") && index_of(l, b"\"tools\":[{\"name\":").is_some());
    if sent.is_some_and(|l| index_of(l, b"\"name\":\"WebFetch\"").is_none()) {
        return None;
    }
    for l in log.split(|&c| c == b'\n') {
        if index_of(l, b"\"tool_use\"").is_none() || index_of(l, b"\"WebFetch\"").is_none() && index_of(l, b"__web_page\"").is_none() {
            continue;
        }
        let v = crate::sh::leaves(l);
        let of = |n: &[u8], k: &[&[u8]]| v.iter().find(|(p, _)| p.len() == 3 + k.len() && p[0] == b"message" && p[1] == b"content" && p[2] == n && p[3..].iter().zip(k).all(|(a, b)| a == b)).map(|x| json_unq(&x.1)).unwrap_or_default();
        for (p, x) in v.iter().filter(|(p, _)| p.len() == 4 && p[0] == b"message" && p[1] == b"content" && p[3] == b"name") {
            let t = json_unq(x);
            if (t == b"WebFetch" || t.ends_with(b"__web_page") && of(&p[2], &[b"id"]) != me) && page(of(&p[2], &[b"input", b"url"])) == u {
                return None;
            }
        }
    }
    Some("kit：這一頁先用 WebFetch 抓。web_page 每天的頁數是全部的格共用的，只留給 WebFetch 被擋（403）、逾時或讀不出字的頁：真的這樣再叫一次 web_page 就會過。沒有 WebFetch 這支工具的話，也是再叫一次就好。派工給子代理時照這個順序寫，不要兩支並列".into())
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn webfetch_first() {
        let h = |inp: &str| format!(r#"{{"hook_event_name":"PreToolUse","tool_name":"mcp__a-web__web_page","tool_use_id":"me","tool_input":{inp}}}"#).into_bytes();
        let l = |n: &str, id: &str, u: &str| format!(r#"{{"type":"assistant","message":{{"role":"assistant","content":[{{"type":"text","text":"x"}},{{"type":"tool_use","id":"{id}","name":"{n}","input":{{"url":"{u}","prompt":"p"}}}}]}}}}"#) + "\n";
        let (x, y) = (r#"{"url":"https://a.example/x"}"#, "https://a.example/x");
        let no = |i: &str, log: &str| first(&h(i), &Some(log.as_bytes().to_vec())).is_some();
        assert!(no(x, ""));
        assert!(no(x, &l("mcp__a-web__web_page", "me", y))); // (this very call, written down already)
        assert!(no(x, &l("WebFetch", "1", "https://a.example/other")));
        assert!(no(x, &format!(r#"{{"type":"user","message":{{"content":"\"tool_use\" \"WebFetch\" {y}"}}}}"#)));
        assert!(no(r#"{"url":"https://a.example/x","offset":0}"#, ""));
        assert!(!no(x, &l("WebFetch", "1", y)));
        assert!(!no(x, &l("WebFetch", "1", "https://a.example/x#part")));
        assert!(!no(x, &l("mcp__a-web__web_page", "1", y))); // (refused once)
        assert!(!no(r#"{"url":"https://a.example/x","offset":9000}"#, ""));
        assert!(!no(r#"{"url":"https://a.example/x.PDF?d=1"}"#, ""));
        assert!(!no(r#"{"url":"https://box.internal/x"}"#, ""));
        assert!(first(&h(x), &None).is_none());
        // (#693) no WebFetch among the tools it was last sent with: let through at once
        let sh = |t: &str| format!(r#"{{"type":"api-request-shape","shape":{{"system":[{{"type":"text","text":"\"name\":\"WebFetch\""}}],"tools":[{{"name":"Read"}}{t}]}}}}"#) + "\n";
        let wf = r#",{"name":"WebFetch"}"#;
        assert!(!no(x, &sh("")));
        assert!(no(x, &sh(wf)));
        assert!(!no(x, &(sh(wf) + &sh(""))));
        assert!(no(x, &(sh("") + &sh(wf))));
    }
    fn b(j: &str) -> Option<String> {
        blocked(j.as_bytes()).map(|u| String::from_utf8(u).unwrap())
    }
    #[test]
    fn kept_from_webfetch() {
        let f = |r: &str| format!(r#"{{"hook_event_name":"PostToolUse","tool_name":"WebFetch","tool_input":{{"url":"https://a.example/x","prompt":"p"}},"tool_response":{r}}}"#);
        let u = Some("https://a.example/x".to_string());
        assert_eq!(b(&f(r#"{"bytes":0,"code":403,"codeText":"Forbidden","result":"The server returned HTTP 403 Forbidden."}"#)), u);
        assert_eq!(b(&f(r#"{"bytes":9,"code":200,"result":"The page only says \"Just a moment...\""}"#)), u);
        assert_eq!(b(&f(r#"{"bytes":9,"code":200,"result":"An article about HTTP 403"}"#)), None);
        assert_eq!(b(&f(r#"{"bytes":0,"code":404,"result":"not found"}"#)), None);
        assert_eq!(b(&f(r#"{"code":403}"#).replace("a.example", "10.0.0.5")), None);
        let e = |m: &str| format!(r#"{{"hook_event_name":"PostToolUseFailure","tool_name":"WebFetch","tool_input":{{"url":"https://a.example/x"}},"error":"{m}"}}"#);
        assert_eq!(b(&e("timeout of 60000ms exceeded")), u);
        assert_eq!(b(&e("Request failed with status code 403")), u);
        assert_eq!(b(&e("Request failed with status code 404")), None);
        assert_eq!(b(&e("Permission to use WebFetch has been denied")), None);
    }
    #[test]
    fn kept_from_curl() {
        let f = |c: &str, o: &str| format!(r#"{{"hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{{"command":"{c}"}},"tool_response":{{"stdout":"{o}","stderr":""}}}}"#);
        assert_eq!(b(&f("curl -sI 'https://a.example/x?y=1' | head", "HTTP/2 403 \\nserver: x")), Some("https://a.example/x?y=1".into()));
        assert_eq!(b(&f("curl -sI https://a.example/x", "HTTP/2 200")), None);
        assert_eq!(b(&f("cat curl.txt # https://a.example/x", "HTTP/2 403")), None);
        assert_eq!(b(&f("curl -s https://box.internal/x", "HTTP/2 403")), None);
        let e = r#"{"hook_event_name":"PostToolUseFailure","tool_name":"Bash","tool_input":{"command":"curl -fsS https://a.example/"},"error":"Exit code 22\ncurl: (22) The requested URL returned error: 404"}"#;
        assert_eq!(b(e), None);
        assert_eq!(b(&e.replace("404", "429")), Some("https://a.example/".into()));
        assert_eq!(b(&e.replace("(22)", "(28)")), Some("https://a.example/".into()));
    }
}
