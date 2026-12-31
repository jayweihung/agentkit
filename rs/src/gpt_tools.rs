//! (#1508) before GPT is let into a cell: Codex itself, on the screen it will have there, says which tools it has. Its screen
//! has some that neither config/read nor codex exec shows (codex_tui), run outside the sandbox: fence.rs shuts them with a hook,
//! and here one of them is really called, to see it refused. A tool kit does not know: GPT is not let in.
//! It is started with the arguments the cell's GPT gets; other than those only which model server (one of kit's own on this
//! machine: no login used, nothing sent anywhere), its first words, no history kept and no asking about a newer Codex.
use crate::json::Doc;
use crate::sh::{cat, B};
use std::io::{Read, Write};
use std::path::Path;

/// what Codex 0.180.0 has with kit's arguments: in the model's hands, and (TOOLS) by way of its exec
const HANDS: [&str; 12] = [
    "functions.exec", "functions.wait", "functions.request_user_input_async", "functions.send_message_to_user_async", "functions.list_agent_models", "clock.sleep",
    "collaboration.followup_task", "collaboration.interrupt_agent", "collaboration.list_agents", "collaboration.send_message", "collaboration.spawn_agent", "collaboration.wait_agent",
];
const TOOLS: [&str; 10] = [
    "apply_patch", "clock__curr_time", "exec_command", "list_mcp_resource_templates", "list_mcp_resources", "message_user__request_user_input", "read_mcp_resource", "view_image", "web__run", "write_stdin",
];
/// of those, what is left with a role that has only MCP tools (mcp_gate.rs, OFF): no file, no shell, no other agent; WEB: for a role that has the web
const HANDS_ONLY: [&str; 2] = ["functions.exec", "functions.wait"];
const WEB: &str = "web__run";
const TOOLS_ONLY: [&str; 4] = ["list_mcp_resource_templates", "list_mcp_resources", "message_user__request_user_input", "read_mcp_resource"];
/// the ones fence.rs shuts, and the one of them that is called (it only lists)
pub(crate) const SCREEN: &str = "mcp__codex_tui__";
const TRIED: &str = "mcp__codex_tui__list_threads";

/// what Codex said it has
#[derive(Debug, PartialEq, Default)]
pub(crate) struct Has {
    pub hands: Vec<String>,
    pub tools: Vec<String>,
    /// what came of calling TRIED; empty: it is not there
    pub tried: String,
}
/// HAS is what kit knows (ONLY: for a role with only MCP tools, and whether the web is one it must have), the tools of SERVERS aside, and the screen's own are refused by the hook that says SAYS
pub(crate) fn known(has: &Has, servers: &[B], says: &str, only: Option<bool>) -> Result<(), String> {
    // (Codex writes a name's other signs as _)
    let of: Vec<String> = servers.iter().map(|n| format!("mcp__{}__", n.iter().map(|&c| if c.is_ascii_alphanumeric() { c as char } else { '_' }).collect::<String>())).collect();
    let (hands, tools) = if only.is_some() { (&HANDS_ONLY[..], &TOOLS_ONLY[..]) } else { (&HANDS[..], &TOOLS[..]) };
    let odd = has.hands.iter().find(|t| !hands.contains(&t.as_str())).or_else(|| has.tools.iter().find(|t| !t.starts_with(SCREEN) && !tools.contains(&t.as_str()) && !(only == Some(true) && *t == WEB) && !of.iter().any(|o| t.starts_with(o))));
    if let Some(t) = odd {
        return Err(format!("Codex 多了 kit 不認得的工具 {t}，不確定它在不在沙箱裡，不換（多半是 Codex 更新了，要改 kit）"));
    }
    if has.hands.is_empty() || has.tools.is_empty() {
        return Err("Codex 沒說它有哪些工具，不換".into());
    }
    if only == Some(true) && !has.tools.iter().any(|t| t == WEB) {
        return Err("Codex 沒有網頁那支工具，這個角色少了它做不了事，不換".into());
    }
    match has.tools.iter().any(|t| t.starts_with(SCREEN)) {
        true if !has.tried.contains(says) => Err("Codex 畫面自己那組工具（讀別的對話、建工作樹）沒有被擋下，不換".into()),
        _ => Ok(()),
    }
}
/// of ARGS, the ones that say how Codex is set up: its -c and -m
pub(crate) fn settings(args: &[B]) -> Vec<B> {
    let (mut v, mut i) = (Vec::new(), 0);
    while i < args.len() {
        if matches!(args[i].as_slice(), b"-c" | b"-m" | b"--model") && i + 1 < args.len() {
            v.extend_from_slice(&args[i..i + 2]);
            i += 1;
        }
        i += 1;
    }
    v
}

#[cfg(not(unix))]
pub(crate) fn asked(_: &Path, _: &[B], _: &Path) -> Result<Has, String> {
    Err("這個平台還沒有辦法問 Codex 有哪些工具，不換".into())
}
/// where kit listens for it: any port free. KIT_ASK_PORT=N: the first free of the 40 from N (the tests: a sandbox of the CI's lets
/// a program reach no other). Who asks there has to have the key all the same
#[cfg(unix)]
fn listen() -> std::io::Result<std::net::TcpListener> {
    let from = std::env::var("KIT_ASK_PORT").ok().and_then(|v| v.parse::<u16>().ok()).filter(|&n| (1024..65000).contains(&n));
    let bind = |p: u16| std::net::TcpListener::bind(("127.0.0.1", p));
    from.map_or_else(|| bind(0), |n| (n..n + 40).find_map(|p| bind(p).ok()).ok_or_else(|| std::io::ErrorKind::AddrInUse.into()))
}
/// what CODEX has in DIR, opened with the settings of ARGS
#[cfg(unix)]
pub(crate) fn asked(codex: &Path, args: &[B], dir: &Path) -> Result<Has, String> {
    use std::time::{Duration, Instant};
    let io = |e: std::io::Error| format!("問不了 Codex 有哪些工具：{e}");
    let l = listen().map_err(io)?;
    l.set_nonblocking(true).map_err(io)?;
    let port = l.local_addr().map_err(io)?.port();
    let mut r = [0u8; 24];
    crate::nf::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut r)).map_err(io)?;
    let key = crate::rootd::hex(&r);
    let first = format!("kit-tools-{}", &key[..12]);
    let mut c = std::process::Command::new(codex);
    c.args(settings(args).iter().map(|a| crate::sh::p(a)));
    c.args(["-c", "check_for_update_on_startup=false", "-c", "history.persistence=\"none\"", "-c", "model_provider=\"kit_ask\"", "-c"]);
    c.arg(format!("model_providers.kit_ask={{name=\"OpenAI\", base_url=\"http://127.0.0.1:{port}/v1\", wire_api=\"responses\", env_key=\"KIT_ASK\"}}")).arg(&first);
    for (k, _) in std::env::vars_os().filter(|(k, _)| k.to_str().is_none_or(|k| crate::fence::secret_env(k) || k.starts_with("HC_"))) {
        c.env_remove(k);
    }
    // (by the name OpenAI: Codex has web__run only then. What it has only with a login is not seen here: it has none)
    // (KIT_TAB no tab's name: kit's own hooks in it are not to take this for the cell's agent, nor look for one above it)
    c.env("KIT_TAB", ".").env("KIT_ASK", &key).env("NO_PROXY", "127.0.0.1").env("no_proxy", "127.0.0.1").env("TERM", "xterm-256color").current_dir(dir);
    let term = crate::claude_token::pty::open([40, 120, 0, 0])?;
    term.on(&mut c)?;
    let mut ch = c.spawn().map_err(io)?;
    let crate::claude_token::pty::Term { master, slave } = term;
    drop((c, slave));
    // (it asks its terminal where the cursor is and what kind it is, and waits for that)
    let mut to = master.try_clone().map_err(io)?;
    let mut from = master;
    // (a folder it does not trust yet: it asks that first, and says nothing to the model; the answer is the user's)
    let trust = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = trust.clone();
    std::thread::spawn(move || {
        let (mut b, mut all) = ([0u8; 8192], vec![]);
        while let Ok(n) = from.read(&mut b) {
            // (its words may be drawn one by one, the spaces between them only moved over)
            if all.len() < 65536 {
                all.extend_from_slice(&b[..n]);
                let mut t = crate::claude_token::pty::plain(&all);
                t.retain(|c| !c.is_ascii_whitespace());
                if t.windows(15).any(|x| x == b"Trustthisfolder") {
                    seen.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            let has = |w: &[u8]| b[..n].windows(w.len()).any(|x| x == w);
            let a: &[(&[u8], &[u8])] = &[(b"\x1b[6n", b"\x1b[1;1R"), (b"\x1b[c", b"\x1b[?1;2c")];
            if n == 0 || a.iter().filter(|(q, _)| has(q)).any(|(_, a)| to.write_all(a).is_err()) {
                break;
            }
        }
    });
    let end = Instant::now() + Duration::from_secs(60);
    let mut thread = None;
    let r = loop {
        match l.accept() {
            Ok((c, _)) => {
                let (id, has) = serve(c, &key, &first);
                thread = id.or(thread);
                if let Some(h) = has {
                    break Ok(h);
                }
            }
            Err(_) if trust.load(std::sync::atomic::Ordering::Relaxed) => {
                break Err(format!("Codex 還沒信任這個資料夾（{}），停在問要不要信任，不換；信任要使用者自己按", dir.display()))
            }
            Err(_) if Instant::now() > end => break Err("Codex 沒說它有哪些工具（等了一分鐘），不換".to_string()),
            Err(_) => match ch.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                _ => break Err("Codex 沒說它有哪些工具就結束了，不換".to_string()),
            },
        }
    };
    let _ = (ch.kill(), ch.wait());
    // (the conversation it made of this)
    if let Some(t) = thread {
        let n = || std::process::Stdio::null();
        let _ = std::process::Command::new(codex).args(["delete", "--force", &t]).current_dir(dir).stdin(n()).stdout(n()).stderr(n()).status();
    }
    r
}
/// what the model has it run: every name, and one of the screen's own called
#[cfg(unix)]
fn js() -> String {
    format!("const n=ALL_TOOLS.map(t=>t.name);let s='';if(n.includes('{TRIED}')){{try{{await tools.{TRIED}({{}});s='open'}}catch(e){{s=String(e)}}}}text(JSON.stringify({{names:n,tried:s}}))")
}
/// one request to that model (KEY: its login). The conversation that began with FIRST: its id; told to run js(), and once it has, what
/// it said. Any other (Codex has a title made on the side): a word
#[cfg(unix)]
fn serve(mut c: std::net::TcpStream, key: &str, first: &str) -> (Option<String>, Option<Has>) {
    let Some((head, body)) = request(&mut c) else { return (None, None) };
    let of = |k: &str| head.lines().find_map(|l| l.split_once(':').filter(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.trim().to_string()));
    if !head.starts_with("POST ") || of("authorization") != Some(format!("Bearer {key}")) {
        let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        return (None, None);
    }
    let l = crate::sh::leaves(&body);
    let ours = l.iter().any(|(k, v)| k.first().is_some_and(|x| x == b"input") && k.last().is_some_and(|x| x == b"text") && crate::hook::json_unq(v) == first.as_bytes());
    let id = if ours { of("thread-id").filter(|t| t.len() == 36 && t.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')) } else { None };
    if let Some(h) = ours.then(|| said(&l)).flatten() {
        return (id, Some(h));
    }
    let item = match ours {
        true => cat(&[br#"{"type":"custom_tool_call","id":"c1","call_id":"c1","namespace":"functions","name":"exec","input":"#, &crate::sh::json_s(js().as_bytes()), b"}"]),
        false => br#"{"type":"message","role":"assistant","id":"m1","content":[{"type":"output_text","text":"kit"}]}"#.to_vec(),
    };
    let done = br#"{"type":"response.completed","response":{"id":"r1","usage":{"input_tokens":1,"output_tokens":1,"total_tokens":2,"input_tokens_details":null,"output_tokens_details":null}}}"#;
    let o = cat(&[b"event: response.created\ndata: {\"type\":\"response.created\",\"response\":{\"id\":\"r1\"}}\n\nevent: response.output_item.done\ndata: {\"type\":\"response.output_item.done\",\"item\":", &item, b"}\n\nevent: response.completed\ndata: ", done, b"\n\n"]);
    let _ = c.write_all(&cat(&[format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", o.len()).as_bytes(), &o]));
    (id, None)
}
#[cfg(unix)]
fn request(c: &mut std::net::TcpStream) -> Option<(String, B)> {
    c.set_nonblocking(false).ok()?;
    c.set_read_timeout(Some(std::time::Duration::from_secs(10))).ok()?;
    let (mut b, mut buf) = (B::new(), [0u8; 16384]);
    let at = loop {
        let n = c.read(&mut buf).ok().filter(|&n| n > 0)?;
        b.extend_from_slice(&buf[..n]);
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if b.len() > 65536 {
            return None;
        }
    };
    let head = String::from_utf8_lossy(&b[..at]).into_owned();
    let len = head.to_ascii_lowercase().lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
    if len > 32 << 20 {
        return None;
    }
    while b.len() < at + len {
        let n = c.read(&mut buf).ok().filter(|&n| n > 0)?;
        b.extend_from_slice(&buf[..n]);
    }
    Some((head, b[at..].to_vec()))
}
/// of a request that carries the answer to that call (its leaves L): what Codex has
#[cfg(unix)]
fn said(l: &[(Vec<B>, B)]) -> Option<Has> {
    let s = |b: &[u8]| String::from_utf8_lossy(&crate::hook::json_unq(b)).into_owned();
    let at = l.iter().find(|(k, v)| matches!(&k[..], [a, _, t] if a == b"input" && t == b"type") && s(v) == "custom_tool_call_output")?.0[1].clone();
    // (none that is that object: nothing said, which known refuses)
    let o = l.iter().filter(|(k, _)| k.len() > 2 && k[1] == at && k[2] == b"output").map(|(_, v)| crate::hook::json_unq(v)).find(|t| t.starts_with(b"{\"names\":"));
    let mut h = Has::default();
    for (k, v) in o.iter().filter(|o| Doc::parse(o).is_ok()).flat_map(|o| crate::sh::leaves(o)) {
        match k.first().map(|k| &k[..]) {
            Some(b"names") => h.tools.push(s(&v)),
            Some(b"tried") => h.tried = s(&v),
            _ => {}
        }
    }
    // input.N {type: additional_tools, tools: [{type: namespace, name, tools: [{name}]} | {type, name}]}
    let get = |p: &[&[u8]]| l.iter().find(|(k, _)| k.iter().map(|x| &x[..]).eq(p.iter().copied())).map(|x| s(&x.1));
    for (k, v) in l {
        let k: Vec<&[u8]> = k.iter().map(|x| &x[..]).collect();
        match k[..] {
            [b"input", i, b"tools", g, b"tools", _, b"name"] => h.hands.push(format!("{}.{}", get(&[b"input", i, b"tools", g, b"name"]).unwrap_or_default(), s(v))),
            [b"input", i, b"tools", g, b"type"] if s(v) != "namespace" => h.hands.push(get(&[b"input", i, b"tools", g, b"name"]).unwrap_or_else(|| s(v))),
            [b"tools", g, b"type"] => h.hands.push(get(&[b"tools", g, b"name"]).unwrap_or_else(|| s(v))),
            _ => {}
        }
    }
    Some(h)
}

#[cfg(test)]
mod t {
    use super::*;
    fn has(hands: &[&str], tools: &[&str], tried: &str) -> Has {
        let v = |x: &[&str]| x.iter().map(|x| x.to_string()).collect();
        Has { hands: v(hands), tools: v(tools), tried: tried.into() }
    }
    #[test]
    fn only_what_kit_knows() {
        let ok = |h: &Has| known(h, &[b"kit-ping".to_vec()], "NO-SAYS-KIT", None).is_ok();
        assert!(ok(&has(&["functions.exec"], &["exec_command", "mcp__kit_ping__ping", "mcp__codex_tui__create_worktree"], "Error: NO-SAYS-KIT")));
        assert!(ok(&has(&["functions.exec"], &["exec_command"], "")), "a Codex without the screen's own");
        for (w, h) in [
            ("not refused", has(&["functions.exec"], &["exec_command", "mcp__codex_tui__list_threads"], "open")),
            ("the one that is tried is not there, others are", has(&["functions.exec"], &["exec_command", "mcp__codex_tui__create_worktree"], "")),
            ("the screen's own by another name", has(&["functions.exec"], &["exec_command", "mcp__codex_screen__create_worktree"], "NO-SAYS-KIT")),
            ("a server that is not let", has(&["functions.exec"], &["exec_command", "mcp__trial__x"], "NO-SAYS-KIT")),
            ("a new one of Codex's", has(&["functions.exec"], &["exec_command", "worktree_create"], "NO-SAYS-KIT")),
            ("a new one in the model's hands", has(&["functions.exec", "computer.use"], &["exec_command"], "")),
            ("nothing said", has(&[], &[], "NO-SAYS-KIT")),
        ] {
            assert!(!ok(&h), "{w}");
        }
        let only = |t: &[&str], web| known(&has(&["functions.exec"], t, ""), &[b"site".to_vec()], "x", Some(web)).is_ok();
        assert!(only(&["mcp__site__a", "web__run"], true) && only(&["mcp__site__a"], false));
        assert!(!only(&["mcp__site__a", "web__run"], false) && !only(&["mcp__site__a"], true) && !only(&["exec_command", "web__run"], true));
    }
    #[cfg(unix)]
    #[test]
    fn what_codex_sends() {
        let b = br#"{"input":[{"type":"additional_tools","role":"developer","tools":[{"type":"namespace","name":"functions","tools":[{"name":"exec"},{"name":"wait"}]},{"type":"web_search"}]},{"type":"message","role":"user","content":[{"type":"input_text","text":"kit-tools-1"}]},{"type":"custom_tool_call","name":"exec","input":"{\"names\":[\"no\"]}"},{"type":"custom_tool_call_output","output":[{"type":"input_text","text":"Script completed"},{"type":"input_text","text":"{\"names\":[\"a\",\"b\"],\"tried\":\"x \\\"y\\\"\"}"}]}]}"#;
        assert_eq!(said(&crate::sh::leaves(b)), Some(has(&["functions.exec", "functions.wait", "web_search"], &["a", "b"], "x \"y\"")));
        assert_eq!(said(&crate::sh::leaves(br#"{"input":[{"type":"message"}]}"#)), None);
    }
}
