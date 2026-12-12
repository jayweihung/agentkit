//! kit sync's plugins (unix/kit's sync_plugins, names on stdin): kit's copy of each (the folders' too, plugin_copy), kit's
//! marketplace (plugin_market), each tool installing or uninstalling them with its own plugin command (plugin_install,
//! plugin_uninstall: Claude and omp; Codex uninstalls), what Codex put in kit's config.toml block moved out (codex_keep),
//! a copy no tool or folder has any more taken away. The names as bash's for takes them (split, globbed), machine.yaml's
//! errors said where bash reads it, a folder kit place put an agent in read as dir_items reads it. Worked out first: a
//! plugin Codex is to install or still asks to trust (codex_plugin_trust: signed approvals, Codex's app-server) is exit 3.
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use crate::sync_files::{bp, cat, chomp, env, is_dir, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};

const C: &str = "sync-plugins";

pub(crate) fn plain(n: &[u8]) -> bool {
    !n.is_empty() && n[0] != b'-' && !n.iter().any(|c| b" \t\n*?[".contains(c))
}
/// what bash said on stderr there (yaml errors), said
fn said(e: &[u8]) {
    if !e.is_empty() {
        let _ = std::io::stderr().lock().write_all(e);
    }
}
fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
fn os(b: &[u8]) -> std::ffi::OsString {
    unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) }.to_os_string()
}
fn quiet(c: &mut Command) -> bool {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}
/// plugin_run TOOL ARGS... (DIR: run there): its words kept; not done: said, with its last two lines
pub(crate) fn run_tool(dir: Option<&[u8]>, a: &[&[u8]]) -> bool {
    // PLUGIN_SAID=$("$@" 2>&1): both streams in one, as they come
    let mut c = Command::new("sh");
    c.arg("-c").arg("exec \"$@\" 2>&1").arg("sh").args(a.iter().map(|x| os(x))).stdin(Stdio::null());
    if let Some(d) = dir {
        c.current_dir(bp(d));
    }
    let o = c.stderr(Stdio::null()).stdout(Stdio::piped()).output();
    let (ok, said) = match o {
        Ok(o) => (o.status.success(), o.stdout),
        Err(_) => (false, cat(&[a[0], b": command not found\n"])),
    };
    if ok {
        return true;
    }
    let said = chomp(said);
    let ls: Vec<&[u8]> = said.split(|&c| c == b'\n').filter(|l| l.iter().any(|c| !b" \t".contains(c))).collect();
    let tail: B = ls[ls.len().saturating_sub(2)..].iter().flat_map(|l| cat(&[l, b" "])).collect();
    let mut h = cat(&[a[0], b" ", a[1], b" "]);
    if let Some(x) = a.get(2) {
        h.extend_from_slice(x);
    }
    if let Some(x) = a.get(3).filter(|x| !x.is_empty()) {
        h.extend_from_slice(&cat(&[b" ", x]));
    }
    warn(&cat(&[&h, " 沒成功：".as_bytes(), &tail]));
    false
}
pub(crate) fn chmod_gw(p: &[u8]) {
    let _ = Command::new("chmod").args(["-R", "go-w"]).arg(bp(p)).stdin(Stdio::null()).stderr(Stdio::null()).status();
}

/// plugin_market NAMES : kit's marketplace lists them
pub(crate) fn market(st: &State, r: &[u8], names: &[B]) -> bool {
    let mut c: Vec<B> = Vec::new();
    let mut ds: Vec<B> = vec![cat(&[r, b"/kit-mcp"])];
    let mut more: Vec<B> = std::fs::read_dir(bp(r))
        .map(|rd| rd.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.starts_with(b"kit-mcp-")).map(|n| cat(&[r, b"/", &n])).collect())
        .unwrap_or_default();
    more.sort();
    ds.extend(more);
    for d in ds {
        if crate::check::is_file(&cat(&[&d, b"/.claude-plugin/plugin.json"])) {
            let b = d.rsplit(|&c| c == b'/').next().unwrap_or(b"").to_vec();
            c.push(cat(&[b"{\"name\":\"", &b, b"\",\"source\":\"./", &b, b"\"}"]));
        }
    }
    let mut a: Vec<B> = Vec::new();
    for n in names {
        let h = st.get(b"plugin", n);
        let v = if h.is_empty() { B::new() } else { cat(&[b",\"version\":\"", &h, b"\""]) };
        c.push(cat(&[b"{\"name\":\"", n, b"\",\"source\":\"./", n, b"\"", &v, b"}"]));
        a.push(cat(&[b"{\"name\":\"", n, b"\",\"source\":{\"source\":\"local\",\"path\":\"./", n, b"\"},\"policy\":{\"installation\":\"AVAILABLE\",\"authentication\":\"ON_INSTALL\"},\"category\":\"Productivity\"}"]));
    }
    if std::fs::create_dir_all(bp(&cat(&[r, b"/.claude-plugin"]))).is_err() || std::fs::create_dir_all(bp(&cat(&[r, b"/.agents/plugins"]))).is_err() {
        return false;
    }
    crate::sync_files::put_whole(&bp(&cat(&[r, b"/.claude-plugin/marketplace.json"])), &cat(&[b"{\"name\":\"kit\",\"owner\":{\"name\":\"kit\"},\"plugins\":[", &c.join(&b','), b"]}\n"])).is_ok()
        && crate::sync_files::put_whole(&bp(&cat(&[r, b"/.agents/plugins/marketplace.json"])), &cat(&[b"{\"name\":\"kit\",\"interface\":{\"displayName\":\"kit\"},\"plugins\":[", &a.join(&b','), b"]}\n"])).is_ok()
}

/// kit-rs sync-plugins (the wanted plugin names on stdin)
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::fallback(c),
    }
}

fn run() -> R<()> {
    use std::io::Read;
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let mut si = B::new();
    std::io::stdin().read_to_end(&mut si).map_err(|_| "sync-odd")?;
    let si = chomp(si);
    // (printf '%s\n' "$names" | grep -qxF -- "$n", "$all" the same: the lines as given)
    let lines: Vec<B> = si.split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
    let r = cat(&[&p.conf, b"/plugins"]);
    // dir_plugin_names (in all=$(…): its errors said first)
    let mut dn: Vec<B> = Vec::new();
    for d in crate::sync_codex::dirs_registered(&p.conf) {
        if !is_dir(&d) {
            continue;
        }
        for x in crate::sync_dirs::dir_items(&mut ck, &p.conf, &d)? {
            if let Some(n) = x.strip_prefix(b"plugin:") {
                if !dn.iter().any(|y| y == n) {
                    dn.push(n.to_vec());
                }
            }
        }
    }
    let e_dirs = std::mem::take(&mut ck.err);
    let all_lines: Vec<B> = lines.iter().chain(dn.iter()).cloned().collect();
    let all = crate::check::bash_words(&all_lines.join(&b'\n'));
    let words = |k: &[u8]| crate::check::bash_words(&st.list(k).join(&b'\n'));
    if all_lines.iter().all(|x| x.is_empty()) && st.list(b"plugin").is_empty() {
        said(&e_dirs);
        return Ok(());
    }
    let tools: Vec<&str> = ["claude", "codex", "omp"].into_iter().filter(|t| crate::sh::in_path(t).is_some()).collect();
    // plugin_copy's plan: (name, source folder, its hash, find_item's errors) to copy; the hashes after
    let mut copies: Vec<(B, B, B, B)> = Vec::new();
    let mut after: Vec<(B, B)> = st.list(b"plugin").into_iter().map(|n| (n.clone(), st.get(b"plugin", &n))).collect();
    for n in &all {
        let have = st.get(b"plugin", n);
        if !have.is_empty() && !crate::sync_files::takes(&st, b"plugin", n) {
            continue;
        }
        let f = ck.find_item(b"plugin", n)?;
        let e = std::mem::take(&mut ck.err);
        let Some(f) = f else {
            copies.push((n.clone(), B::new(), B::new(), e));
            continue;
        };
        let d = f.strip_suffix(b"/.claude-plugin/plugin.json").unwrap_or(&f).to_vec();
        let h = crate::sync_skills::dir_hash(&bp(&d));
        if !after.iter().any(|(x, _)| x == n) {
            after.push((n.clone(), h.clone()));
        } else if let Some(e) = after.iter_mut().find(|(x, _)| x == n) {
            e.1 = h.clone();
        }
        copies.push((n.clone(), d, h, e));
    }
    // Codex installing one (its hooks to trust: codex_plugin_trust, plugin_signed), or one it still asks to trust: bash's
    if tools.contains(&"codex") {
        for (n, h) in &after {
            if !lines.contains(n) {
                continue;
            }
            let pend = crate::check::is_file(&cat(&[&p.conf, b"/notes/pending/codex-hooks-", n]));
            if st.get(b"plugin.codex", n) != *h || pend {
                return Err(C);
            }
        }
    }
    said(&e_dirs);
    for (n, d, h, e) in &copies {
        said(e);
        if d.is_empty() {
            warn(&cat(&[b"plugin ", n, b" not found in any source"]));
            continue;
        }
        let dst = cat(&[&r, b"/", n]);
        if *h == st.get(b"plugin", n) && is_dir(&dst) {
            continue;
        }
        // copied next to it and renamed: a crash leaves the old copy or the new one, never half of one (kit's hash would
        // say it is the source's)
        crate::sync_files::clear_copies(&bp(&r)); // (a crash's: an older run's pid)
        let tmp = cat(&[&r, b"/.", n, format!(".kit-rs{}", std::process::id()).as_bytes()]);
        let ok = std::fs::create_dir_all(bp(&r)).is_ok()
            && {
                let _ = std::fs::remove_dir_all(bp(&tmp));
                quiet(Command::new("cp").arg("-R").arg(bp(d)).arg(bp(&tmp)))
            }
            && {
                let _ = Command::new("find").arg(bp(&tmp)).args(["(", "-name", "__pycache__", "-o", "-name", "*.py[co]", ")", "-prune", "-exec", "rm", "-rf", "{}", "+"]).stdin(Stdio::null()).status();
                chmod_gw(&tmp);
                let _ = std::fs::remove_dir_all(bp(&dst));
                std::fs::rename(bp(&tmp), bp(&dst)).is_ok()
            };
        if !ok {
            warn(&cat(&["沒辦法複製外掛 ".as_bytes(), n, " 到 ".as_bytes(), &r]));
            let _ = std::fs::remove_dir_all(bp(&tmp));
            let _ = std::fs::remove_dir_all(bp(&dst));
            continue;
        }
        st.set(b"plugin", n, Some(h));
        say(&cat(&[b"  plugin ", n, " → ".as_bytes(), &r]));
    }
    if !market(&st, &r, &st.list(b"plugin")) {
        warn(&cat(&["沒辦法寫 kit 的外掛清單（".as_bytes(), &r, "）".as_bytes()]));
        return Ok(());
    }
    for t in &tools {
        let tk = cat(&[b"plugin.", t.as_bytes()]);
        for n in words(b"plugin") {
            if !lines.contains(&n) {
                continue;
            }
            let h = st.get(b"plugin", &n);
            if st.get(&tk, &n) == h {
                continue;
            }
            let id = cat(&[&n, b"@kit"]);
            let ok = match *t {
                "claude" => {
                    run_tool(None, &[b"claude", b"plugin", b"marketplace", b"add", &r, b"--scope", b"user"])
                        && run_tool(None, &[b"claude", b"plugin", b"marketplace", b"update", b"kit"])
                        && run_tool(None, &[b"claude", b"plugin", b"install", &id, b"--scope", b"user"])
                        && {
                            let _ = quiet(Command::new("claude").args([os(b"plugin"), os(b"update"), os(&id), os(b"--scope"), os(b"user"), os(b"-y")]));
                            chmod_gw(&cat(&[&p.claude_dir, b"/plugins/cache/kit/", &n]));
                            true
                        }
                }
                "omp" => {
                    (quiet(Command::new("omp").args(["plugin", "marketplace", "update", "kit"])) || run_tool(None, &[b"omp", b"plugin", b"marketplace", b"add", &r]))
                        && run_tool(None, &[b"omp", b"plugin", b"install", &id, b"--scope", b"user", b"--force"])
                }
                _ => continue, // (Codex installing: bash's, checked above; never here)
            };
            if ok {
                st.set(&tk, &n, Some(&h));
                say(&cat(&[b"  plugin ", &n, " → ".as_bytes(), t.as_bytes()]));
            }
        }
        for n in words(&tk) {
            if lines.contains(&n) {
                continue;
            }
            let id = cat(&[&n, b"@kit"]);
            let ok = match *t {
                "claude" => run_tool(None, &[b"claude", b"plugin", b"uninstall", &id, b"--scope", b"user"]),
                "codex" => run_tool(None, &[b"codex", b"plugin", b"remove", &id]),
                _ => run_tool(None, &[b"omp", b"plugin", b"uninstall", &id, b"--scope", b"user"]),
            };
            if ok {
                st.del(&tk, &n);
                say(&cat(&[b"  removed plugin ", &n, " ← ".as_bytes(), t.as_bytes()]));
            }
        }
    }
    let cache = cat(&[&p.claude_dir, b"/plugins/cache/kit"]);
    if is_dir(&cache) {
        chmod_gw(&cache);
    }
    // codex plugin puts its tables at the end of config.toml, inside kit's block: out of it now, quietly
    if p.has_codex() {
        let cfg = cat(&[&p.codex_dir, b"/config.toml"]);
        let lastf = cat(&[&p.conf, b"/codex-block.toml"]);
        let last = std::fs::read(bp(&lastf)).ok().filter(|_| crate::check::is_file(&lastf));
        let new = chomp(last.clone().unwrap_or_default());
        if let Some(n) = crate::sync_codex::keep(&cfg, last.as_deref(), &new) {
            let _ = crate::sync_files::block_write(&cfg, &n); // (written already: a failure here is left for next time, never a 3)
        }
    }
    for n in words(b"plugin") {
        if all_lines.contains(&n) {
            continue;
        }
        if crate::items::name_out(&n) {
            warn(&cat(&["state.tsv 裡的 plugin「".as_bytes(), &n, "」不是 plugin 的名字（空的、.、.. 或有 /），沒有刪（".as_bytes(), &r, "）".as_bytes()])); // (rm -rf would reach out)
            continue;
        }
        if [&b"claude"[..], b"codex", b"omp"].iter().all(|t| st.get(&cat(&[b"plugin.", t]), &n).is_empty()) {
            let _ = std::fs::remove_dir_all(bp(&cat(&[&r, b"/", &n])));
            st.del(b"plugin", &n);
            let _ = std::fs::remove_file(bp(&cat(&[&p.conf, b"/notes/pending/codex-hooks-", &n])));
        }
    }
    market(&st, &r, &st.list(b"plugin"));
    Ok(())
}
