//! (#1508) a role with tool limits given to GPT: kit mcp-gate TAB SERVER is the only MCP server Codex is told of for it (stdio),
//! and passes on two things to the server the role names, "list the tools" and "call one", for the tools the role may use.
//! It runs outside Codex's sandbox, so nothing GPT can write is believed: the role is the mark's (ctx/gpt-swap), its limits
//! and the server's address are read from kit's sources. The token stays here (link.rs; to curl on its stdin): never in an
//! argument, a file, or a word said. Before GPT is let in, proof asks Codex itself which tools it has: these, no more, no fewer.
//! So far: roles with tools.deny of MCP tools only, or tools.only of MCP tools and the web (Codex's own are then off but the web's:
//! OFF, web; what is left is asked). Servers: over https that kit link signs in to; kit mcp-task; a Python script that asks curl (Run). Any other:
//! not swapped.
//! A role with no limits has a server of its own this way too (#1362), one over https that this machine is signed in to, when
//! office.conf's fence.gate names it; the rest of its servers stay shut with GPT, those of fence.mcp aside.
use crate::json::Doc;
use crate::mcp_task::{live, raw, unstr};
use crate::sh::{cat, json_s, Sh, B};
use std::cell::RefCell;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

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
    if let Some(k) = fm.iter().map(key).find(|k| k.starts_with(b"tools") && ![&b"tools.deny"[..], b"tools.only", b"tools.seen_urls"].contains(&k.as_slice())) {
        return Err(format!("角色檔的 {} 在 GPT 那邊還守不住", s(&k)));
    }
    let (has, only) = (words(fm, b"mcp"), crate::agents::fm_val(fm, b"tools.only"));
    if only.is_empty() && fm.iter().any(|l| key(l) == b"tools.only") {
        return Err("看不懂角色檔的 tools.only".into());
    }
    let odd = |d: &B| tool_of(d).is_none_or(|(n, _)| !has.contains(&n));
    // (with tools.only Codex has none of its own tools: one in tools.deny is not there to be shut)
    let deny = crate::agents::fm_val(fm, b"tools.deny");
    web_of(&only, &deny)?;
    if let Some((t, why)) = crate::seen::bad(&crate::agents::fm_val(fm, b"tools.seen_urls"), &only.join(&b','), &has.iter().map(|m| m.as_slice()).collect::<Vec<_>>()) {
        return Err(format!("tools.seen_urls 不收 {}：{why}", s(&t)));
    }
    match only.iter().find(|d| odd(d) && !d.starts_with(b"Web")).or_else(|| deny.iter().find(|d| odd(d) && (only.is_empty() || d.starts_with(b"mcp__") || d.contains(&b'*')))) {
        Some(d) => Err(format!("{} 這條限制，GPT 那邊還守不住", s(d))),
        None => Ok(()),
    }
}
/// what of the web a role with ONLY and DENY has: Codex has one tool for it, that searches and opens any page. So it is there for a
/// role with both WebSearch and WebFetch; WebFetch of some sites only, or without the search, is one it goes without (they come
/// back, to be told); a search that may open nothing cannot be kept
fn web_of(only: &[B], deny: &[B]) -> Result<(bool, Vec<B>), String> {
    let has = |l: &[B], x: &[u8]| l.iter().any(|d| d == x);
    let (find, open) = (has(only, b"WebSearch"), has(only, b"WebFetch"));
    if let Some(d) = only.iter().find(|d| d.starts_with(b"Web") && !(*d == b"WebSearch" || *d == b"WebFetch" || d.starts_with(b"WebFetch(domain:") && d.ends_with(b")"))) {
        return Err(format!("看不懂角色檔的 {}", s(d)));
    }
    if find && (!open || deny.iter().any(|d| d.starts_with(b"Web"))) {
        return Err("能搜尋、不能開網頁，這條限制 GPT 那邊還守不住".into());
    }
    Ok((find, if find { vec![] } else { only.iter().filter(|d| d.starts_with(b"Web")).cloned().collect() }))
}
fn web_said(role: &[u8]) -> (bool, Vec<B>) {
    let f = fm(role).unwrap_or_default();
    web_of(&crate::agents::fm_val(&f, b"tools.only"), &crate::agents::fm_val(&f, b"tools.deny")).unwrap_or_default()
}
/// ROLE, one of those with tools.only, has Codex's web tool
pub(crate) fn web(role: &[u8]) -> bool {
    only(role) && web_said(role).0
}
/// ROLE has nothing but the MCP tools its file names, and the web's if it names them: no other of Codex's own, no file read
pub(crate) fn only(role: &[u8]) -> bool {
    !role.is_empty() && fm(role).is_some_and(|f| !crate::agents::fm_val(&f, b"tools.only").is_empty())
}
/// -c for a role of that kind: every tool of Codex's own that can be off is. Its answers, a class's work of 100,000 characters
/// among them, are not cut (LONG)
pub(crate) const OFF: [&str; 10] = [
    "features.shell_tool=false", "features.unified_exec=false", "features.view_image=false", "features.image_generation=false", "features.sleep_tool=false", "features.goals=false",
    "agents.enabled=false", "tool_output_token_limit=120000", "features.plugins=false", "features.apps=false",
];
pub(crate) const NO_WEB: &str = "web_search=\"disabled\"";
/// said to ROLE: what it has, what it goes without, how to have a long answer whole and see a picture in one
pub(crate) fn told(role: &[u8]) -> String {
    let (web, not) = web_said(role);
    let (has, no) = if web { ("和 web__run（WebSearch、WebFetch 都用它）", "") } else { ("", "、網頁搜尋") };
    let not = if not.is_empty() { String::new() } else { format!("這次也沒有 {}：要用到它的那一件做不了，照實說是沒有這支工具，不要說成查過、沒查到。", s(&not.join("、".as_bytes()))) };
    format!("\n\n# 工具\n你只有列出來的 MCP 工具{has}，沒有 shell、檔案{no}。{not}{LONG}")
}
const LONG: &str = "在 exec 裡叫它們；第一行一律寫 // @exec: {\"max_output_tokens\": 120000}，不然長的內容會被截掉。看到 truncated output 就是被截了，照這樣再叫一次。結果的 content 裡 type 是 image 的那幾塊，每塊用 image(那一塊) 交出來才看得到圖，用 text 只會是一串字。";
/// the models CODEX has, less the tools their own entries bring (apply_patch and a shell): where Codex is told to read them
pub(crate) fn models(sh: &Sh, codex: &Path) -> Result<PathBuf, String> {
    let no = |w: &str| format!("拿不到 Codex 的型號清單（{w}），不換");
    let o = Command::new(codex).args(["debug", "models"]).stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| no(&e.to_string()))?;
    let mut b = o.stdout;
    if !o.status.success() || Doc::parse(&b).ok().and_then(|d| d.items(b"models", b".")).is_none_or(|m| m.is_empty()) {
        return Err(no("codex debug models"));
    }
    for (k, v) in [("apply_patch_tool_type", "null"), ("experimental_supported_tools", "[]"), ("shell_type", "\"disabled\"")] {
        b = put_all(&b, k, v.as_bytes());
    }
    // (GPT may read it, not write it: fence.rs has ctx/ so)
    let (d, n) = (sh.conf.join("ctx/gpt-swap"), "models.json");
    if Doc::parse(&b).is_err() || crate::nf::create_dir_all(&d).is_err() || !crate::provider::write_record(&d, n, &b) {
        return Err(no("寫不了"));
    }
    Ok(d.join(n))
}
/// JSON B with every K's value made V. (`"K":` is not in any string of it: a quote there has a \ before it)
fn put_all(b: &[u8], k: &str, v: &[u8]) -> B {
    let k = format!("\"{k}\"").into_bytes();
    let (mut o, mut i) = (B::new(), 0);
    let blank = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        i
    };
    while i < b.len() {
        let c = blank(i + k.len());
        if !b[i..].starts_with(&k) || b.get(c) != Some(&b':') {
            o.push(b[i]);
            i += 1;
            continue;
        }
        o.extend(cat(&[&k, b":", v]));
        i = blank(c + 1);
        let (mut deep, mut quoted) = (0, false);
        while let Some(&c) = b.get(i) {
            match c {
                b'\\' if quoted => i += 1,
                b'"' => quoted = !quoted,
                _ if quoted => {}
                b'[' | b'{' => deep += 1,
                b',' | b']' | b'}' if deep == 0 => break,
                b']' | b'}' => deep -= 1,
                _ => {}
            }
            i += 1;
        }
    }
    o
}
/// mcp__SERVER__TOOL, one tool by its whole name
fn tool_of(d: &[u8]) -> Option<(B, B)> {
    let r = d.strip_prefix(b"mcp__")?;
    let i = r.windows(2).position(|w| w == b"__").filter(|&i| i > 0)?;
    let (n, t) = (&r[..i], &r[i + 2..]);
    (plain(n) && plain(t)).then(|| (n.to_vec(), t.to_vec()))
}
/// the frontmatter of ROLE in kit's sources
pub(crate) fn fm(role: &[u8]) -> Option<Vec<B>> {
    let f = crate::check::Ck::from_env().find_item(b"agent", role).ok().flatten()?;
    let (l, ok) = crate::agents::fm_of(&f);
    ok.then_some(l)
}
/// ROLE has limits, or its file cannot be read
pub(crate) fn held(role: &[u8]) -> bool {
    !role.is_empty() && fm(role).is_none_or(|f| limited(&f))
}
/// ROLE's servers that go through here (its file not read: none may); None: no role, or one with no limits and no server Gate::of
/// lets it have: its servers are fence.mcp's alone
pub(crate) fn servers(role: &[u8]) -> Option<Vec<B>> {
    if role.is_empty() {
        return None;
    }
    let Some(f) = fm(role) else { return Some(vec![]) };
    let v: Vec<B> = words(&f, b"mcp").into_iter().filter(|n| Gate::of(b"", role, n).is_ok_and(|g| g.some())).collect();
    (limited(&f) || !v.is_empty()).then_some(v)
}
/// a role with nothing but MCP tools has them all with GPT, or why one of its servers cannot be: with one gone it could not do its work
pub(crate) fn whole(role: &[u8]) -> Result<(), String> {
    if !only(role) {
        return Ok(());
    }
    let f = fm(role).unwrap_or_default();
    let t = crate::agents::fm_val(&f, b"tools.only");
    t.iter().filter_map(|d| tool_of(d)).try_for_each(|(n, _)| Gate::of(b"", role, &n).map(|_| ()))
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
    command(id, server).is_some_and(|c| is(&c, said))
}
/// the same of command C
pub(crate) fn is(c: &[B], said: &[(Vec<B>, B)]) -> bool {
    let mut want: Vec<(Vec<B>, B)> = vec![(vec![b"command".to_vec()], json_s(&c[0]))];
    want.extend(c[1..].iter().enumerate().map(|(i, x)| (vec![b"args".to_vec(), (i + 1).to_string().into_bytes()], json_s(x))));
    let more = |k: &[B], v: &[u8]| match k[0].as_slice() {
        b"enabled" => v == b"true",
        b"environment_id" => v == b"\"local\"",
        b"default_tools_approval_mode" | b"disabled_tools" | b"tool_timeout_sec" => true,
        _ => v == b"null",
    };
    want.iter().all(|w| said.contains(w)) && said.iter().all(|x| want.contains(x) || more(&x.0, &x.1))
}

/// where a server is
enum To {
    /// its address; signed in to by kit link
    Url(String),
    /// a program of this machine's, talked to on its stdin and stdout; how it is started, and it once it is
    Run(Box<dyn Fn() -> Command>, RefCell<Option<Kid>>),
}
struct Gate {
    name: String,
    to: To,
    deny: Vec<B>,
    only: Option<Vec<B>>,
    /// those that hand over only addresses its own searches found (tools.seen_urls)
    seen: Vec<B>,
}
impl Gate {
    /// SERVER as ROLE's cell ID may have it
    fn of(id: &[u8], role: &[u8], server: &[u8]) -> Result<Gate, String> {
        let n = s(server);
        let f = fm(role).ok_or(format!("讀不到 {} 的角色檔", s(role)))?;
        can(&f)?;
        if !plain(server) || !words(&f, b"mcp").iter().any(|x| x == server) {
            return Err(format!("{} 的角色檔沒有 MCP「{n}」", s(role)));
        }
        let only = crate::agents::fm_val(&f, b"tools.only");
        let mine = |k: &[B]| -> Vec<B> { k.iter().filter_map(|d| tool_of(d)).filter(|(m, _)| m == server).map(|(_, t)| t).collect() };
        let y = crate::check::Ck::from_env().find_item(b"mcp", server).ok().flatten().ok_or(format!("沒有叫 {n} 的 MCP"))?;
        let (l, e) = crate::sync_mcp::yl(&y);
        if e.is_some() {
            return Err(format!("看不懂 MCP「{n}」的設定"));
        }
        let to = if l.iter().any(|x| x.starts_with(b"command\t")) { run(id, &n, &l, &only)? } else { url(&n, &l)? };
        if !limited(&f) && !(matches!(to, To::Url(_)) && crate::fence::list(&Sh::new(crate::Kit::from_env().conf), "fence.gate").iter().any(|x| x == server) && crate::link::has(&n)) {
            return Err(format!("MCP「{n}」給沒有工具限制的角色，要是這台連結過的網址（kit link {n}）、也寫在 office.conf 的 fence.gate"));
        }
        Ok(Gate { name: n, to, deny: mine(&crate::agents::fm_val(&f, b"tools.deny")), only: (!only.is_empty()).then(|| mine(&only)), seen: mine(&crate::seen::names(&crate::agents::fm_val(&f, b"tools.seen_urls")).map(<[u8]>::to_vec).collect::<Vec<_>>()) })
    }
    /// it has a tool the role may use, as far as its file says
    fn some(&self) -> bool {
        self.only.as_ref().is_none_or(|o| o.iter().any(|t| self.lets(t)))
    }
    fn lets(&self, tool: &[u8]) -> bool {
        plain(tool) && !self.deny.iter().any(|d| d == tool) && self.only.as_ref().is_none_or(|o| o.iter().any(|x| x == tool))
    }
    /// METHOD with PARAMS (JSON) asked of the server: its answer. Err: a word with nothing of the token, the address or what it said
    fn ask(&self, method: &str, params: &[u8]) -> Result<Doc, String> {
        let url = match &self.to {
            To::Url(u) => u,
            To::Run(start, kid) => {
                let mut kid = kid.borrow_mut();
                let r = match kid.as_mut() {
                    Some(k) => k.ask(method, params),
                    None => Kid::start(start()).and_then(|k| kid.insert(k).ask(method, params)),
                };
                return r.map_err(|w| {
                    *kid = None; // (a new one for the next)
                    format!("{} {w}", self.name)
                });
            }
        };
        let none = || format!("{} 還沒連結（kit link {}）", self.name, self.name);
        let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"{method}\",\"params\":{}}}", s(&line(params)));
        let mut tok = crate::link::token(&self.name, None).map_err(|_| none())?.ok_or_else(none)?;
        for again in [true, false] {
            // (no address it is sent on to is followed: curl does not, by itself)
            let (code, b) = crate::link::post_json(url, &body, &tok, 120).map_err(|_| format!("連不上 {}", self.name))?;
            match code {
                200 => return Doc::parse(&b).map_err(|_| format!("看不懂 {} 的回答", self.name)),
                401 if again => tok = crate::link::token(&self.name, Some(&tok)).map_err(|_| none())?.ok_or_else(none)?,
                _ => return Err(format!("{} 回 HTTP {code}", self.name)),
            }
        }
        Err(none())
    }
    /// the server's tools the role may use: (name, the tool as the server has it). Not one it says is for a screen alone and no
    /// model's: Codex leaves that out of what it has too
    fn tools(&self) -> Result<Vec<(B, B)>, String> {
        let (mut v, mut at) = (Vec::new(), b"{}".to_vec());
        for _ in 0..20 {
            let d = self.ask("tools/list", &at)?;
            for t in d.items(b"result.tools", b".").ok_or_else(|| format!("{} 沒有給工具清單", self.name))? {
                let x = Doc::parse(&t).ok();
                let n = x.as_ref().and_then(|t| unstr(&raw(t, b"name")?)).unwrap_or_default().into_bytes();
                let seen = x.and_then(|t| t.items(b"_meta.ui.visibility", b".")).is_none_or(|v| v.iter().any(|x| x.trim_ascii() == b"\"model\""));
                if seen && self.lets(&n) {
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
                // (which conversation it is, is Codex's own word: _meta is no part of what GPT writes)
                if self.seen.iter().any(|t| t == n.as_bytes()) {
                    let thread = raw(&d, b"params._meta.threadId").and_then(|t| unstr(&t)).unwrap_or_default();
                    if let Some(why) = crate::seen::refuse_gpt(&a, &thread) {
                        return said(b"result", &no(&s(&why)));
                    }
                }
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
/// server N's address, from its lines L
fn url(n: &str, l: &[B]) -> Result<To, String> {
    let one = |k: &[u8]| s(&crate::sync_mcp::yget(l, k).into_iter().next().unwrap_or_default());
    let (url, help) = (one(b"url"), one(b"headers_helper"));
    // (the token kit link keeps is the one of its own name: another's would go to this address)
    if one(b"type") != "http" || help.split_whitespace().ne(["kit", "link", "header", n]) || l.iter().any(|x| x.starts_with(b"headers\t") || x.starts_with(b"headers.")) {
        return Err(format!("MCP「{n}」不是用 kit link 登入的網址，GPT 還接不了"));
    }
    crate::link::origin(n, &url)?;
    let bad = |c: char| c.is_control() || c.is_whitespace() || "\"\\${}[]".contains(c);
    if url.contains(bad) {
        return Err(format!("看不懂 MCP「{n}」的網址"));
    }
    Ok(To::Url(url))
}
/// server N that is a program, from its lines L, for cell ID with tools ONLY. Two kinds: this kit's own mcp-task; the system's
/// Python with one script. It runs in no sandbox: the script lies where no cell's GPT can write, and nothing else is looked for
/// beside it, in the folder it is started in or in PYTHON* (-I). Of what its file sets for it: the tutors' names, and the one that
/// says which few tools it opens (not the ones beside it: where it connects, which file its key is in)
fn run(id: &[u8], n: &str, l: &[B], only: &[B]) -> Result<To, String> {
    let get = |k: &[u8]| crate::sync_mcp::yget(l, k);
    let env = crate::sync_codex::map(l, b"env");
    let (cmd, args) = (get(b"command"), get(b"args"));
    let words: Vec<&[u8]> = cmd.iter().chain(&args).map(Vec::as_slice).collect();
    let no = |w: &str| Err(format!("MCP「{n}」{w}，GPT 還接不了"));
    let start: Box<dyn Fn() -> Command> = match words[..] {
        [b"kit", b"mcp-task"] if env.is_empty() => {
            let (me, id, only) = (std::env::current_exe().map(live).map_err(|e| e.to_string())?, id.to_vec(), only.join(&b','));
            Box::new(move || {
                let mut c = Command::new(&me);
                c.arg("mcp-task").env("KIT_TAB", crate::sh::p(&id)).env("KIT_ONLY", crate::sh::p(&only)).env_remove("HC_TERMINAL_ID");
                c
            })
        }
        [b"python3", f] => {
            let home = crate::run::home();
            let f = std::fs::canonicalize(crate::sh::p(&crate::sync_mcp::home(f, &home))).map_err(|_| format!("找不到 MCP「{n}」的程式"))?;
            if f.extension().is_none_or(|x| x != "py") || !f.is_file() || env.iter().any(|(k, _)| !k.starts_with(b"TUTOR_") && k != b"CHIEF_MCP_ONLY") {
                return no("不是 kit 認得的寫法");
            }
            if let Some(d) = crate::fence::gpt_writes(&Sh::new(crate::Kit::from_env().conf)).iter().find(|d| f.starts_with(d)) {
                return no(&format!("的程式在換成 GPT 的格寫得到的資料夾裡（{}）", d.display()));
            }
            let env: Vec<(B, B)> = env.into_iter().map(|(k, v)| (k, crate::sync_mcp::home(&v, &home))).collect();
            let id = id.to_vec();
            Box::new(move || {
                let mut c = Command::new("/usr/bin/python3");
                // (#1508) which cell asks, as a program of Claude's has it: what a cell did itself is no proof of its work
                c.arg("-I").arg(&f).env_clear().env("HOME", crate::sh::p(&home)).env("PATH", "/usr/bin:/bin").env("LANG", "C.UTF-8").env("HC_TERMINAL_ID", crate::sh::p(&id));
                c.envs(env.iter().map(|(k, v)| (crate::sh::p(k), crate::sh::p(v))));
                c
            })
        }
        _ => return no("不是 kit 認得的寫法"),
    };
    Ok(To::Run(start, RefCell::new(None)))
}
/// a server that is a program, at work
struct Kid {
    ch: std::process::Child,
    to: std::process::ChildStdin,
    said: mpsc::Receiver<B>,
    n: u32,
}
impl Kid {
    fn start(mut c: Command) -> Result<Kid, String> {
        c.current_dir("/").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut ch = c.spawn().map_err(|e| format!("開不起來：{e}"))?;
        let (Some(to), Some(from)) = (ch.stdin.take(), ch.stdout.take()) else { return Err("開不起來".into()) };
        let (tx, said) = mpsc::sync_channel(16);
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(from);
            loop {
                let mut l = B::new();
                // (as much as a web server's answer may be: link.rs)
                if !matches!((&mut r).take(32 << 20).read_until(b'\n', &mut l), Ok(n) if n > 0) || l.last() != Some(&b'\n') || tx.send(l).is_err() {
                    break;
                }
            }
        });
        let mut k = Kid { ch, to, said, n: 0 };
        k.ask("initialize", b"{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"kit\",\"version\":\"1\"}}")?;
        k.say(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}")?;
        Ok(k)
    }
    fn say(&mut self, l: &[u8]) -> Result<(), String> {
        self.to.write_all(&cat(&[l, b"\n"])).and_then(|()| self.to.flush()).map_err(|_| "自己結束了".to_string())
    }
    /// (whatever else it says, words of its own or something it asks for, is not an answer: dropped)
    fn ask(&mut self, method: &str, params: &[u8]) -> Result<Doc, String> {
        self.n += 1;
        let id = self.n.to_string();
        self.say(format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"{method}\",\"params\":{}}}", s(&line(params))).as_bytes())?;
        let end = Instant::now() + Duration::from_secs(120);
        loop {
            match self.said.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(l) => match Doc::parse(&l) {
                    Ok(d) if raw(&d, b"id").is_some_and(|x| x == id.as_bytes()) && raw(&d, b"method").is_none() => return Ok(d),
                    _ => {}
                },
                Err(mpsc::RecvTimeoutError::Timeout) => return Err("120 秒沒有回".into()),
                Err(_) => return Err("自己結束了".into()),
            }
        }
    }
}
impl Drop for Kid {
    fn drop(&mut self) {
        let _ = (self.ch.kill(), self.ch.wait());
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
    let g = crate::swap::role_now(&sh, id).and_then(|r| Gate::of(id, &r, server));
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
pub(crate) fn proof(id: &[u8], role: &[u8], tools: &[String]) -> Result<(), String> {
    let Some(mine) = servers(role) else { return Ok(()) };
    // (Codex writes a name's other signs as _)
    let as_said = |n: &[u8]| -> String { n.iter().map(|&c| if c.is_ascii_alphanumeric() { c as char } else { '_' }).collect() };
    let mut want: Vec<String> = Vec::new();
    for n in &mine {
        want.extend(Gate::of(id, role, n)?.tools()?.iter().map(|(t, _)| as_said(&cat(&[b"mcp__", n, b"__", t]))));
    }
    let have: Vec<String> = tools.iter().filter(|t| t.starts_with("mcp__") && !t.starts_with(crate::gpt_tools::SCREEN) && !t.starts_with(crate::mcp_out::AS_SAID)).map(|t| as_said(t.as_bytes())).collect();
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
        let web = |l: &[&str], d: &[&str]| web_of(&l.iter().map(|x| x.as_bytes().to_vec()).collect::<Vec<_>>(), &d.iter().map(|x| x.as_bytes().to_vec()).collect::<Vec<_>>());
        assert_eq!(web(&["mcp__site__a", "WebSearch", "WebFetch"], &[]), Ok((true, vec![])));
        assert_eq!(web(&["mcp__site__a", "WebFetch(domain:x.co)"], &["WebSearch"]), Ok((false, vec![b"WebFetch(domain:x.co)".to_vec()])));
        assert_eq!(web(&["mcp__site__a"], &[]), Ok((false, vec![])));
        assert!(web(&["WebSearch", "WebFetch"], &["WebFetch"]).is_err() && web(&["WebSearch", "WebFetch(domain:x.co)"], &[]).is_err());
        for bad in ["tools.only[]\tRead", "tools.only[]\tWebSearch", "tools.only[]\tWebFetchX", "tools.only[]\tWebFetch(x)", "tools.deny[]\tBash", "tools.deny[]\tmcp__site__*", "tools.deny[]\tmcp__site", "tools.deny[]\tmcp__other__b", "tools.seen_urls[]\tmcp__site__b", "tools.new\t1", "tools\tx"] {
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
