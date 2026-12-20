//! (#831) a page on the internet that a site kept from an agent's WebFetch, curl or wget (401, 403, 429, 503, a challenge page,
//! no answer in time): Claude's PostToolUse and PostToolUseFailure hook (kit task stopcheck --mid) says to use web_page.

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

#[cfg(test)]
mod t {
    use super::*;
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
