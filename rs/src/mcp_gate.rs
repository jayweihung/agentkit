//! (#1508) a role with tool limits given to GPT: kit mcp-gate TAB SERVER is the only MCP server Codex is told of for it (stdio),
//! and passes on two things to the server the role names, "list the tools" and "call one", for the tools the role may use.
//! It runs outside Codex's sandbox, so nothing GPT can write is believed: the role is the mark's (ctx/gpt-swap), its limits
//! and the server's address are read from kit's sources. The token stays here (link.rs; to curl on its stdin): never in an
//! argument, a file, or a word said. Before GPT is let in, proof asks Codex itself which tools it has: these, no more, no fewer.
//! So far: roles with tools.deny of MCP tools only, servers over https that kit link signs in to. Any other: not swapped.
use crate::json::Doc;
use crate::mcp_task::{live, raw, unstr};
use crate::sh::{cat, json_s, Sh, B};
use std::io::{BufRead, Write};

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}
fn plain(x: &[u8]) -> bool {
    !x.is_empty() && x.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c))
}
fn words(fm: &[B], k: &[u8]) -> Vec<B> {
    crate::agents::fm_val(fm, k).iter().flat_map(|l| crate::awk::words(l).into_iter().map(<[u8]>::to_vec).collect::<Vec<_>>()).collect()
}
/// a role's frontmatter FM has limits
pub(crate) fn limited(fm: &[B]) -> bool {
    fm.iter().any(|l| l.starts_with(b"tools"))
}
/// why the limits in FM cannot be kept with GPT, or nothing: any it does not know
pub(crate) fn can(fm: &[B]) -> Result<(), String> {
    let key = |l: &B| {
        let k = l.split(|&c| c == b'\t').next().unwrap_or_default();
        k.strip_suffix(b"[]").unwrap_or(k).to_vec()
    };
    if let Some(k) = fm.iter().map(key).find(|k| k.starts_with(b"tools") && k != b"tools.deny") {
        return Err(format!("角色檔的 {} 在 GPT 那邊還守不住", s(&k)));
    }
    let has = words(fm, b"mcp");
    match crate::agents::fm_val(fm, b"tools.deny").iter().find(|d| tool_of(d).is_none_or(|(n, _)| !has.contains(&n))) {
        Some(d) => Err(format!("不能用 {} 這條限制，GPT 那邊還守不住", s(d))),
        None => Ok(()),
    }
}
/// mcp__SERVER__TOOL, one tool by its whole name
fn tool_of(d: &[u8]) -> Option<(B, B)> {
    let r = d.strip_prefix(b"mcp__")?;
    let i = r.windows(2).position(|w| w == b"__").filter(|&i| i > 0)?;
    let (n, t) = (&r[..i], &r[i + 2..]);
    (plain(n) && plain(t)).then(|| (n.to_vec(), t.to_vec()))
}
/// the frontmatter of ROLE in kit's sources
fn fm(role: &[u8]) -> Option<Vec<B>> {
    let f = crate::check::Ck::from_env().find_item(b"agent", role).ok().flatten()?;
    let (l, ok) = crate::agents::fm_of(&f);
    ok.then_some(l)
}
/// ROLE's servers that go through here (its file not read: none may); None: no role or one with no limits, whose servers are
/// fence.mcp's alone
pub(crate) fn servers(role: &[u8]) -> Option<Vec<B>> {
    if role.is_empty() {
        return None;
    }
    let Some(f) = fm(role) else { return Some(vec![]) };
    limited(&f).then(|| words(&f, b"mcp").into_iter().filter(|n| Gate::of(role, n).is_ok()).collect())
}
/// how Codex is told of SERVER for tab ID: this kit, by its whole path
pub(crate) fn command(id: &[u8], server: &[u8]) -> Option<Vec<B>> {
    let me = std::env::current_exe().map(live).ok()?;
    Some(vec![crate::sh::pb(&me), b"mcp-gate".to_vec(), id.to_vec(), server.to_vec()])
}
/// the same as the fields of its mcp_servers table
pub(crate) fn fields(id: &[u8], server: &[u8]) -> Option<Vec<(B, B)>> {
    let c = command(id, server)?;
    let args: Vec<B> = c[1..].iter().map(|x| json_s(x)).collect();
    Some(vec![(b"command".to_vec(), json_s(&c[0])), (b"args".to_vec(), cat(&[b"[", &args.join(&b", "[..]), b"]"]))])
}
/// and as Codex's own argument, for a look before kit open is there to write all of them
pub(crate) fn setting(id: &[u8], server: &[u8]) -> Vec<B> {
    let f = fields(id, server).unwrap_or_default().into_iter().map(|(k, v)| cat(&[&k, b"=", &v])).collect::<Vec<_>>();
    vec![b"-c".to_vec(), cat(&[b"mcp_servers.", &crate::sync_codex::toml_key(server), b"={", &f.join(&b", "[..]), b"}"])]
}
/// what Codex says its server SERVER is (KEYS under mcp_servers.SERVER, their values) is that command to the letter, with
/// nothing beside it but what narrows it
pub(crate) fn is_ours(id: &[u8], server: &[u8], said: &[(Vec<B>, B)]) -> bool {
    let Some(c) = command(id, server) else { return false };
    let mut want: Vec<(Vec<B>, B)> = vec![(vec![b"command".to_vec()], json_s(&c[0]))];
    want.extend(c[1..].iter().enumerate().map(|(i, x)| (vec![b"args".to_vec(), (i + 1).to_string().into_bytes()], json_s(x))));
    let more = |k: &[B], v: &[u8]| match k[0].as_slice() {
        b"enabled" => v == b"true",
        b"environment_id" => v == b"\"local\"",
        b"default_tools_approval_mode" | b"disabled_tools" => true,
        _ => v == b"null",
    };
    want.iter().all(|w| said.contains(w)) && said.iter().all(|x| want.contains(x) || more(&x.0, &x.1))
}

struct Gate {
    name: String,
    url: String,
    deny: Vec<B>,
}
impl Gate {
    fn of(role: &[u8], server: &[u8]) -> Result<Gate, String> {
        let n = s(server);
        let f = fm(role).ok_or(format!("讀不到 {} 的角色檔", s(role)))?;
        can(&f)?;
        if !plain(server) || !words(&f, b"mcp").iter().any(|x| x == server) {
            return Err(format!("{} 的角色檔沒有 MCP「{n}」", s(role)));
        }
        let y = crate::check::Ck::from_env().find_item(b"mcp", server).ok().flatten().ok_or(format!("沒有叫 {n} 的 MCP"))?;
        let (l, e) = crate::sync_mcp::yl(&y);
        let one = |k: &[u8]| s(&crate::sync_mcp::yget(&l, k).into_iter().next().unwrap_or_default());
        let (url, help) = (one(b"url"), one(b"headers_helper"));
        // (the token kit link keeps is the one of its own name: another's would go to this address)
        if e.is_some() || one(b"type") != "http" || help.split_whitespace().ne(["kit", "link", "header", &n]) || l.iter().any(|x| x.starts_with(b"headers\t") || x.starts_with(b"headers.")) {
            return Err(format!("MCP「{n}」不是用 kit link 登入的網址，GPT 還接不了"));
        }
        crate::link::origin(&n, &url)?;
        let bad = |c: char| c.is_control() || c.is_whitespace() || "\"\\${}[]".contains(c);
        if url.contains(bad) {
            return Err(format!("看不懂 MCP「{n}」的網址"));
        }
        let deny = crate::agents::fm_val(&f, b"tools.deny").iter().filter_map(|d| tool_of(d)).filter(|(m, _)| m == server).map(|(_, t)| t).collect();
        Ok(Gate { name: n, url, deny })
    }
    fn lets(&self, tool: &[u8]) -> bool {
        plain(tool) && !self.deny.iter().any(|d| d == tool)
    }
    /// METHOD with PARAMS (JSON) asked of the server: its answer. Err: a word with nothing of the token, the address or what it said
    fn ask(&self, method: &str, params: &[u8]) -> Result<Doc, String> {
        let none = || format!("{} 還沒連結（kit link {}）", self.name, self.name);
        let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"{method}\",\"params\":{}}}", s(&line(params)));
        let mut tok = crate::link::token(&self.name, None).map_err(|_| none())?.ok_or_else(none)?;
        for again in [true, false] {
            // (no address it is sent on to is followed: curl does not, by itself)
            let (code, b) = crate::link::post_json(&self.url, &body, &tok, 120).map_err(|_| format!("連不上 {}", self.name))?;
            match code {
                200 => return Doc::parse(&b).map_err(|_| format!("看不懂 {} 的回答", self.name)),
                401 if again => tok = crate::link::token(&self.name, Some(&tok)).map_err(|_| none())?.ok_or_else(none)?,
                _ => return Err(format!("{} 回 HTTP {code}", self.name)),
            }
        }
        Err(none())
    }
    /// the server's tools the role may use: (name, the tool as the server has it)
    fn tools(&self) -> Result<Vec<(B, B)>, String> {
        let (mut v, mut at) = (Vec::new(), b"{}".to_vec());
        for _ in 0..20 {
            let d = self.ask("tools/list", &at)?;
            for t in d.items(b"result.tools", b".").ok_or_else(|| format!("{} 沒有給工具清單", self.name))? {
                let n = Doc::parse(&t).ok().and_then(|t| unstr(&raw(&t, b"name")?)).unwrap_or_default().into_bytes();
                if self.lets(&n) {
                    v.push((n, line(&t)));
                }
            }
            match raw(&d, b"result.nextCursor").filter(|c| c.starts_with(b"\"") && c.len() > 2) {
                Some(c) => at = cat(&[b"{\"cursor\":", &c, b"}"]),
                None => return Ok(v),
            }
        }
        Err(format!("{} 的工具清單沒有完", self.name))
    }
    /// the answer to one message of Codex's; None: it asks for none
    fn answer(&self, l: &[u8]) -> Option<B> {
        let d = Doc::parse(l).ok()?;
        let id = raw(&d, b"id")?;
        let m = raw(&d, b"method").and_then(|v| unstr(&v))?;
        let said = |k: &[u8], v: &[u8]| Some(cat(&[b"{\"jsonrpc\":\"2.0\",\"id\":", &line(&id), b",\"", k, b"\":", v, b"}"]));
        let no = |m: &str| cat(&[b"{\"content\":[{\"type\":\"text\",\"text\":", &json_s(m.as_bytes()), b"}],\"isError\":true}"]);
        match m.as_str() {
            "initialize" => {
                let v = raw(&d, b"params.protocolVersion").filter(|v| unstr(v).is_some()).unwrap_or(b"\"2025-06-18\"".to_vec());
                said(b"result", &cat(&[b"{\"protocolVersion\":", &v, b",\"capabilities\":{\"tools\":{}},\"serverInfo\":{\"name\":\"kit mcp-gate\",\"version\":\"1\"}}"]))
            }
            "ping" => said(b"result", b"{}"),
            "tools/list" => match self.tools() {
                Ok(v) => said(b"result", &cat(&[b"{\"tools\":[", &v.into_iter().map(|x| x.1).collect::<Vec<_>>().join(&b','), b"]}"])),
                Err(e) => said(b"error", &cat(&[b"{\"code\":-32000,\"message\":", &json_s(e.as_bytes()), b"}"])),
            },
            "tools/call" => {
                let n = raw(&d, b"params.name").and_then(|n| unstr(&n)).unwrap_or_default();
                if !self.lets(n.as_bytes()) {
                    return said(b"result", &no("kit：這個角色不能用這支工具"));
                }
                let a = raw(&d, b"params.arguments").filter(|a| a.starts_with(b"{")).unwrap_or(b"{}".to_vec());
                match self.ask("tools/call", &cat(&[b"{\"name\":", &json_s(n.as_bytes()), b",\"arguments\":", &a, b"}"])) {
                    Ok(r) => match (raw(&r, b"result"), raw(&r, b"error")) {
                        (Some(x), _) => said(b"result", &line(&x)),
                        (_, Some(x)) => said(b"error", &line(&x)),
                        _ => said(b"result", &no(&format!("看不懂 {} 的回答", self.name))),
                    },
                    Err(e) => said(b"result", &no(&e)),
                }
            }
            _ => said(b"error", b"{\"code\":-32601,\"message\":\"no such method\"}"),
        }
    }
}
/// JSON on one line (a new line in it is between two values: in a string it is written \n)
fn line(v: &[u8]) -> B {
    v.iter().map(|&c| if c == b'\n' || c == b'\r' { b' ' } else { c }).collect()
}

/// kit mcp-gate TAB SERVER
pub fn main(a: &[B]) -> i32 {
    let [id, server] = a else {
        eprintln!("用法：kit mcp-gate <分頁> <MCP>（kit 換成 GPT 時自己用的）");
        return 2;
    };
    let sh = Sh::new(crate::Kit::from_env().conf);
    let g = crate::swap::role_now(&sh, id).and_then(|r| Gate::of(&r, server));
    let g = match g {
        Ok(g) => g,
        Err(e) => {
            eprintln!("kit mcp-gate: {e}");
            return 1;
        }
    };
    let mut out = std::io::stdout().lock();
    for l in std::io::stdin().lock().split(b'\n').map_while(Result::ok) {
        if let Some(r) = g.answer(&l) {
            if out.write_all(&cat(&[&r, b"\n"])).and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
    0
}

/// TOOLS (Codex's own list of what it has) are the ones ROLE may use of its servers, no more and no fewer
pub(crate) fn proof(role: &[u8], tools: &[String]) -> Result<(), String> {
    let Some(mine) = servers(role) else { return Ok(()) };
    // (Codex writes a name's other signs as _)
    let as_said = |n: &[u8]| -> String { n.iter().map(|&c| if c.is_ascii_alphanumeric() { c as char } else { '_' }).collect() };
    let mut want: Vec<String> = Vec::new();
    for n in &mine {
        want.extend(Gate::of(role, n)?.tools()?.iter().map(|(t, _)| as_said(&cat(&[b"mcp__", n, b"__", t]))));
    }
    let have: Vec<String> = tools.iter().filter(|t| t.starts_with("mcp__") && !t.starts_with(crate::gpt_tools::SCREEN)).map(|t| as_said(t.as_bytes())).collect();
    if let Some(x) = have.iter().find(|x| !want.contains(x)) {
        return Err(format!("Codex 多了這個角色不能用的工具 {x}，不換"));
    }
    match want.iter().find(|x| !have.contains(x)) {
        Some(x) => Err(format!("Codex 少了 {x}，不換")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn limits_it_knows() {
        let f = |l: &[&str]| can(&l.iter().map(|x| x.as_bytes().to_vec()).collect::<Vec<_>>()).is_ok();
        assert!(f(&["mcp[]\tsite", "tools.deny[]\tmcp__site__b"]));
        assert_eq!(servers(b"no-such-role"), Some(vec![]));
        for bad in ["tools.only[]\tRead", "tools.deny[]\tBash", "tools.deny[]\tmcp__site__*", "tools.deny[]\tmcp__site", "tools.deny[]\tmcp__other__b", "tools.seen_urls[]\tmcp__site__b", "tools.new\t1", "tools\tx"] {
            assert!(!f(&["mcp[]\tsite", "tools.deny[]\tmcp__site__b", bad]), "{bad}");
        }
    }
    #[test]
    fn its_own_command_to_the_letter() {
        let c = command(b"t1", b"site").unwrap();
        let k = |x: &[&str]| x.iter().map(|x| x.as_bytes().to_vec()).collect::<Vec<B>>();
        let mut l = vec![(k(&["command"]), json_s(&c[0])), (k(&["args", "1"]), b"\"mcp-gate\"".to_vec()), (k(&["args", "2"]), b"\"t1\"".to_vec()), (k(&["args", "3"]), b"\"site\"".to_vec()), (k(&["enabled"]), b"true".to_vec()), (k(&["cwd"]), b"null".to_vec())];
        assert!(is_ours(b"t1", b"site", &l));
        assert!(!is_ours(b"t2", b"site", &l) && !is_ours(b"t1", b"other", &l));
        for x in [(k(&["env", "A"]), b"\"b\"".to_vec()), (k(&["url"]), b"\"https://x\"".to_vec()), (k(&["args", "4"]), b"\"x\"".to_vec()), (k(&["cwd"]), b"\"/x\"".to_vec()), (k(&["command"]), b"\"/x\"".to_vec())] {
            l.push(x);
            assert!(!is_ours(b"t1", b"site", &l));
            l.pop();
        }
    }
}
