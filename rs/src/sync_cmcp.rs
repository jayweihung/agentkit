//! kit sync's MCP for Claude (apply_claude's part, unix/kit's claude_mcp_ok, claude_mcp_put, sync_mcp_json for ~/.claude.json,
//! mcp_vars_warn): a Claude new enough takes kit's MCP as kit's plugin kit-mcp (its .mcp.json, kit's marketplace, claude
//! plugin install), else they stay in ~/.claude.json. As bash: the names as its for takes them (split, globbed), a package
//! kit installed for one run from mcp-deps, machine.yaml's and an MCP yaml's errors said where bash says them (claude_mcp_put's
//! not: 2>/dev/null).
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, is_dir, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};

const MIN: &[u8] = b"2.1.330";

fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
/// ver_ge HAVE MIN
pub(crate) fn ver_ge(a: &[u8], b: &[u8]) -> bool {
    let x: Vec<f64> = a.split(|&c| c == b'.').map(crate::awk::num).collect();
    let y: Vec<f64> = b.split(|&c| c == b'.').map(crate::awk::num).collect();
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).copied().unwrap_or(0.0), y.get(i).copied().unwrap_or(0.0));
        if p > q {
            return true;
        }
        if p < q {
            return false;
        }
    }
    true
}
/// tool_version PROGRAM : what PROGRAM --version says (both streams), at most 4 KB, given up after KIT_PROBE_WAIT seconds
pub(crate) fn tool_version(p: &str) -> B {
    use std::io::Read;
    let wait = std::env::var("KIT_PROBE_WAIT").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(5.0);
    // (Windows: no sh; the program PATH and PATHEXT find, its stderr not read: its stdout)
    let mut c = if cfg!(windows) { let Some(x) = crate::sh::in_path(p) else { return B::new() }; let mut c = Command::new(x); c.arg("--version"); c } else { let mut c = Command::new("sh"); c.arg("-c").arg("exec \"$0\" --version 2>&1").arg(p); c };
    let Ok(mut ch) = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return B::new() };
    let out = ch.stdout.take();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = B::new();
        if let Some(mut o) = out {
            let _ = o.read_to_end(&mut b);
        }
        let _ = tx.send(b);
    });
    let got = rx.recv_timeout(std::time::Duration::from_secs_f64(wait.max(0.0))).unwrap_or_default();
    let _ = ch.kill();
    let _ = ch.wait();
    got.into_iter().take(4096).collect()
}
/// the first N(.N)+ in it
fn version_in(s: &[u8]) -> B {
    let mut i = 0;
    while i < s.len() {
        if s[i].is_ascii_digit() {
            let st = i;
            let mut j = i;
            let mut dots = 0;
            loop {
                while j < s.len() && s[j].is_ascii_digit() {
                    j += 1;
                }
                if j + 1 < s.len() && s[j] == b'.' && s[j + 1].is_ascii_digit() {
                    dots += 1;
                    j += 1;
                    continue;
                }
                break;
            }
            if dots > 0 {
                return s[st..j].to_vec();
            }
            i = j;
        } else {
            i += 1;
        }
    }
    B::new()
}

/// claude_mcp_ok : this machine's Claude takes kit's MCP as a plugin (told once when it is too old)
pub(crate) fn mcp_ok(p: &Paths, st: &State) -> bool {
    // (Windows: kit.ps1 keeps Claude's MCP in ~/.claude.json and a folder's .mcp.json, no kit-mcp plugin)
    if cfg!(windows) || crate::sh::in_path("claude").is_none() {
        return false;
    }
    let v = version_in(&tool_version("claude"));
    if !v.is_empty() && ver_ge(&v, MIN) {
        return true;
    }
    if !v.is_empty() && st.get(b"told", b"claude-mcp-json").is_empty() {
        warn(&cat(&[b"Claude Code ", &v, " 比 ".as_bytes(), MIN, " 舊：kit 的 MCP 照舊寫在 ".as_bytes(), &p.claude_json, "，改了要重開 Claude（更新 Claude 後 kit sync 會改成 kit 的外掛，打 /reload-plugins 就生效）（只提醒這一次）".as_bytes()]));
        st.set(b"told", b"claude-mcp-json", Some(b"1"));
    }
    false
}

/// claude_mcp_put OLDKIND FILE [DIR] : names -> kit's plugin for Claude (the account's kit-mcp, or DIR's kit-mcp-<cksum>,
/// installed with Claude's local scope there); false: not done (Claude keeps them the old way)
pub(crate) fn put(p: &Paths, st: &State, ck: &mut Ck, f: &[u8], names: &[B], dir: Option<&[u8]>) -> R<bool> {
    let dk = |k: &[u8]| dir.map_or(k.to_vec(), |d| cat(&[b"dir:", d, b":", k]));
    let pn: B = dir.map_or(b"kit-mcp".to_vec(), |d| format!("kit-mcp-{:x}", crate::list::cksum(d).0).into_bytes());
    let pn = pn.as_slice();
    let at = cat(&[pn, b"@kit"]);
    let (okk, kind) = (dk(b"mcp"), dk(b"mcp.claude"));
    let kind = kind.as_slice();
    let scope: &[u8] = if dir.is_some() { b"local" } else { b"user" };
    let mf = dir.map(crate::sync_dirs::claude_local);
    let r = crate::sh::join(&p.conf, b"plugins");
    let d = cat(&[&r, b"/", pn]);
    let mut body: Vec<(B, B)> = Vec::new();
    let cur = crate::nf::read(bp(f)).ok().filter(|_| is_file(f)).and_then(|x| crate::json::Doc::parse(&x).ok());
    for n in names {
        let Some(pth) = crate::sync_files::item_file_q(ck, st, &p.conf, b"mcp", n)? else { continue };
        let mut said = Vec::new();
        let Some(k) = crate::sync_mcp::mcp_json(&pth, n, &bp(&p.conf), &mut said)? else { continue };
        if st.get(&okk, n).is_empty() && cur.as_ref().is_some_and(|x| x.get(&cat(&[b"mcpServers.", n]), b"").is_some()) {
            let key = cat(&[f, b"#mcp.", n]);
            if st.get(b"skipped", &key).is_empty() {
                warn(&cat(&[f, " 已經有自己的 MCP ".as_bytes(), n, "，不是 kit 放的，kit 不動它（只提醒這一次）".as_bytes()]));
                st.set(b"skipped", &key, Some(b"1"));
            }
            continue;
        }
        body.push((n.clone(), k));
    }
    let ip = crate::sh::join(&p.claude_dir, b"plugins/installed_plugins.json");
    let on = crate::nf::read(bp(&ip)).is_ok_and(|x| crate::sh::index_of(&x, &cat(&[b"\"", &at, b"\""])).is_some());
    if body.is_empty() {
        if !on && st.list(kind).is_empty() && !is_dir(&d) {
            return Ok(true);
        }
        if on && !crate::sync_plugins::run_tool(dir, &[b"claude", b"plugin", b"uninstall", &at, b"--scope", scope]) {
            return Ok(false);
        }
        let _ = crate::nf::remove_dir_all(bp(&d));
        crate::sync_plugins::market(st, &r, &st.list(b"plugin"));
        for n in st.list(kind) {
            st.del(kind, &n);
        }
        if let Some(mf) = &mf {
            crate::sync_dirs::prune_empty(mf, &[b"enabledPlugins"]);
            crate::sync_dirs::drop_made(st, mf);
            if let Some(x) = bp(mf).parent() {
                let _ = crate::nf::remove_dir(x);
            }
        }
        return Ok(true);
    }
    let inner: Vec<B> = body.iter().map(|(n, k)| cat(&[b"\"", n, b"\":", k])).collect();
    let new = cat(&[b"{\"mcpServers\":{", &inner.join(&b','), b"}}"]);
    {
        if crate::nf::create_dir_all(bp(&crate::sh::join(&d, b".claude-plugin"))).is_err() || !crate::os::chmod(&bp(&d), 0o700) {
            return Ok(false);
        }
    }
    let mj = crate::sh::join(&d, b".mcp.json");
    if crate::nf::read(bp(&mj)).map(chomp).ok().as_deref() != Some(&new[..]) {
        let sum = crate::list::cksum(&new).0.to_string().into_bytes();
        let ok = crate::sync_files::put_whole(&bp(&mj), &cat(&[&new, b"\n"])).is_ok()
            && crate::sync_files::put_whole(&bp(&crate::sh::join(&d, b".claude-plugin/plugin.json")), &cat(&[b"{\"name\":\"", pn, b"\",\"version\":\"", &sum, b"\",\"description\":\"kit: MCP servers for Claude\"}\n"])).is_ok();
        if !ok {
            return Ok(false);
        }
        let ns: Vec<B> = body.iter().map(|(n, _)| n.clone()).collect();
        say(&cat(&[b"  mcp ", &ns.join(&b' '), " → claude（kit 的外掛 ".as_bytes(), pn, "：開著的 Claude 打 /reload-plugins 就生效）".as_bytes()]));
    }
    if !crate::sync_plugins::market(st, &r, &st.list(b"plugin")) {
        return Ok(false);
    }
    if !on {
        if let Some(mf) = &mf {
            if std::fs::symlink_metadata(bp(mf)).is_err() {
                st.set(b"made", mf, Some(b"1"));
            }
        }
        let rt = crate::sync_plugins::run_tool;
        let ok = rt(None, &[b"claude", b"plugin", b"marketplace", b"add", &r, b"--scope", b"user"])
            && rt(None, &[b"claude", b"plugin", b"marketplace", b"update", b"kit"])
            && rt(dir, &[b"claude", b"plugin", b"install", &at, b"--scope", scope])
            && {
                let mut c = Command::new("claude");
                c.args(["plugin", "update"]).arg(bp(&at)).args(["--scope", if dir.is_some() { "local" } else { "user" }, "-y"]);
                if let Some(x) = dir {
                    c.current_dir(bp(x));
                }
                let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                crate::sync_plugins::chmod_gw(&cat(&[&p.claude_dir, b"/plugins/cache/kit/", pn]));
                true
            };
        if !ok {
            let _ = crate::nf::remove_dir_all(bp(&d));
            crate::sync_plugins::market(st, &r, &st.list(b"plugin"));
            return Ok(false);
        }
    }
    for n in st.list(kind) {
        if !body.iter().any(|(x, _)| *x == n) {
            st.del(kind, &n);
        }
    }
    for (n, _) in &body {
        st.set(kind, n, Some(pn));
    }
    Ok(true)
}

/// kit-rs sync-claude-mcp (the wanted MCP names on stdin)
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

fn run() -> R<()> {
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    ck.lib.clone().ok_or("check-odd")?;
    let st = State::from_conf(&bp(&p.conf));
    let mut si = B::new();
    crate::sync_files::read_in("sync-claude-mcp", &mut si);
    let names = crate::check::bash_words(&si);
    let f = p.claude_json.clone();
    let ok = mcp_ok(&p, &st); // (Windows: never; no claude_mcp line there)
    if ok && put(&p, &st, &mut ck, &f, &names, None)? {
        crate::sync_mcp::sync(&f, b"mcp", b"")?;
    } else {
        crate::sync_mcp::sync(&f, b"mcp", &si)?;
        if !cfg!(windows) && !st.list(b"mcp.claude").is_empty() {
            put(&p, &st, &mut ck, &f, &[], None)?;
        }
    }
    #[cfg(unix)]
    st.set(b"claude_mcp", b"account", Some(if ok && st.list(b"mcp").is_empty() { b"plugin" } else { b"config" }));
    // mcp_vars_warn: machine.yaml's and the yaml's errors said where bash reads them
    let said = |ck: &mut Ck| {
        if !ck.err.is_empty() {
            let _ = std::io::stderr().lock().write_all(&std::mem::take(&mut ck.err));
        }
    };
    for n in &names {
        let fi = ck.find_item(b"mcp", n)?;
        said(&mut ck);
        let Some(fi) = fi else { continue };
        let o = ck.mcp_info(&fi, n, true)?;
        said(&mut ck);
        let vs: B = crate::sh::lines(&o).filter_map(|l| l.strip_prefix(b"V\t")).flat_map(|v| cat(&[v.split(|&c| c == b'\t').next().unwrap_or(b""), b"\n"])).collect();
        for v in crate::check::bash_words(&vs) {
            let set = std::env::var_os(crate::sync_files::bp(&v)).is_some_and(|x| !x.is_empty());
            let key = cat(&[b"var:", &v]);
            if set {
                if !st.get(b"told", &key).is_empty() {
                    st.del(b"told", &key);
                }
            } else if st.get(b"told", &key).is_empty() {
                warn(&cat(&[b"MCP ", n, " 要用環境變數 ".as_bytes(), &v, "，這台電腦還沒設定：設定好再重開 agent（只提醒這一次）".as_bytes()]));
                st.set(b"told", &key, Some(b"1"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod t {
    #[test]
    fn versions() {
        assert_eq!(super::version_in(b"2.1.335 (Claude Code)"), b"2.1.335");
        assert_eq!(super::version_in(b"v 10 and 1.0.0"), b"1.0.0");
        assert!(super::ver_ge(b"2.1.335", b"2.1.330") && !super::ver_ge(b"2.1.9", b"2.1.330") && super::ver_ge(b"3", b"2.1.330"));
    }
}
