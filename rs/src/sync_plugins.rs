//! kit sync's plugins (unix/kit's sync_plugins, names on stdin): kit's copy of each (the folders' too, plugin_copy), kit's
//! marketplace (plugin_market), each tool installing or uninstalling them with its own plugin command (plugin_install,
//! plugin_uninstall: Claude and omp; Codex uninstalls), what Codex put in kit's config.toml block moved out (codex_keep),
//! a copy no tool or folder has any more taken away. The names as bash's for takes them (split, globbed), machine.yaml's
//! errors said where bash reads it, a folder kit place put an agent in read as dir_items reads it. Codex installing one:
//! its hooks trusted through Codex's app-server only when the version is the signed one (codex_plugin_trust, plugin_signed),
//! else a question for you.
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use crate::llm::Llm;
use crate::sync_files::{bp, cat, chomp, env, is_dir, Paths, R};
use std::io::Write;
use std::process::{Command, Stdio};


/// (kit uninstall's)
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
pub(crate) fn say(m: &[u8]) {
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
    run_said(dir, a).0
}
/// plugin_run, and what it said (PLUGIN_SAID)
fn run_said(dir: Option<&[u8]>, a: &[&[u8]]) -> (bool, B) {
    // PLUGIN_SAID=$("$@" 2>&1): both streams in one, as they come
    let (ok, said) = match crate::os::run_both(a, dir.map(bp).as_deref()) {
        Ok(x) => x,
        Err(_) => (false, cat(&[a[0], b": command not found\n"])),
    };
    let said = chomp(said);
    if ok {
        return (true, said);
    }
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
    (false, said)
}
pub(crate) fn chmod_gw(p: &[u8]) {
    if cfg!(windows) {
        return; // (no modes there)
    }
    let _ = Command::new("chmod").args(["-R", "go-w"]).arg(bp(p)).stdin(Stdio::null()).stderr(Stdio::null()).status();
}

/// plugin_market NAMES : kit's marketplace lists them
pub(crate) fn market(st: &State, r: &[u8], names: &[B]) -> bool {
    let mut c: Vec<B> = Vec::new();
    let mut ds: Vec<B> = vec![crate::sh::join(r, b"kit-mcp")];
    let mut more: Vec<B> = crate::nf::read_dir(bp(r))
        .map(|rd| rd.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.starts_with(b"kit-mcp-")).map(|n| cat(&[r, b"/", &n])).collect())
        .unwrap_or_default();
    more.sort();
    ds.extend(more);
    for d in ds {
        if crate::check::is_file(&crate::sh::join(&d, b".claude-plugin/plugin.json")) {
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
    if crate::nf::create_dir_all(bp(&crate::sh::join(r, b".claude-plugin"))).is_err() || crate::nf::create_dir_all(bp(&crate::sh::join(r, b".agents/plugins"))).is_err() {
        return false;
    }
    crate::sync_files::put_whole(&bp(&crate::sh::join(r, b".claude-plugin/marketplace.json")), &cat(&[b"{\"name\":\"kit\",\"owner\":{\"name\":\"kit\"},\"plugins\":[", &c.join(&b','), b"]}\n"])).is_ok()
        && crate::sync_files::put_whole(&bp(&crate::sh::join(r, b".agents/plugins/marketplace.json")), &cat(&[b"{\"name\":\"kit\",\"interface\":{\"displayName\":\"kit\"},\"plugins\":[", &a.join(&b','), b"]}\n"])).is_ok()
}

/// kit-rs sync-plugins (the wanted plugin names on stdin)
pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

fn run() -> R<()> {
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let mut si = B::new();
    crate::sync_files::read_in("sync-plugins", &mut si);
    let si = chomp(si);
    // (printf '%s\n' "$names" | grep -qxF -- "$n", "$all" the same: the lines as given)
    let lines: Vec<B> = si.split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
    let r = crate::sh::join(&p.conf, b"plugins");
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
    let tools: Vec<Llm> = Llm::ALL.into_iter().filter(|t| crate::sh::in_path(t.name()).is_some()).collect();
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
        let ok = crate::nf::create_dir_all(bp(&r)).is_ok()
            && {
                let _ = crate::nf::remove_dir_all(bp(&tmp));
                crate::os::cp_r(&bp(d), &bp(&tmp))
            }
            && {
                crate::os::drop_caches(&bp(&tmp));
                let _ = crate::nf::remove_dir_all(bp(&dst));
                crate::nf::rename(bp(&tmp), bp(&dst)).is_ok()
            };
        if !ok {
            warn(&cat(&["沒辦法複製外掛 ".as_bytes(), n, " 到 ".as_bytes(), &r]));
            let _ = crate::nf::remove_dir_all(bp(&tmp));
            let _ = crate::nf::remove_dir_all(bp(&dst));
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
        let tk = cat(&[b"plugin.", t.bytes()]);
        for n in words(b"plugin") {
            if !lines.contains(&n) {
                continue;
            }
            let h = st.get(b"plugin", &n);
            // installed: done, unless Codex still asks to trust its hooks and the version is signed by now
            if st.get(&tk, &n) == h && !(t.asks_hook_trust() && crate::check::is_file(&cat(&[&p.conf, b"/notes/pending/codex-hooks-", &n])) && signed(&mut ck, &st, &n)) {
                continue;
            }
            let id = cat(&[&n, b"@kit"]);
            let ok = match *t {
                Llm::Claude => {
                    run_tool(None, &[b"claude", b"plugin", b"marketplace", b"add", &r, b"--scope", b"user"])
                        && run_tool(None, &[b"claude", b"plugin", b"marketplace", b"update", b"kit"])
                        && run_tool(None, &[b"claude", b"plugin", b"install", &id, b"--scope", b"user"])
                        && {
                            let _ = quiet(Command::new("claude").args([os(b"plugin"), os(b"update"), os(&id), os(b"--scope"), os(b"user"), os(b"-y")]));
                            chmod_gw(&cat(&[&p.claude_dir, b"/plugins/cache/kit/", &n]));
                            true
                        }
                }
                Llm::Omp => {
                    (quiet(Command::new("omp").args(["plugin", "marketplace", "update", "kit"])) || run_tool(None, &[b"omp", b"plugin", b"marketplace", b"add", &r]))
                        && run_tool(None, &[b"omp", b"plugin", b"install", &id, b"--scope", b"user", b"--force"])
                }
                Llm::Codex => {
                    run_tool(None, &[b"codex", b"plugin", b"marketplace", b"add", &r]) && {
                        let (ok, said) = run_said(None, &[b"codex", b"plugin", b"add", &id]);
                        ok && {
                            codex_trust(&mut ck, &st, &p, &r, &n, &said);
                            true
                        }
                    }
                }
            };
            if ok {
                st.set(&tk, &n, Some(&h));
                say(&cat(&[b"  plugin ", &n, " → ".as_bytes(), t.bytes()]));
            }
        }
        for n in words(&tk) {
            if lines.contains(&n) {
                continue;
            }
            let id = cat(&[&n, b"@kit"]);
            let ok = match *t {
                Llm::Claude => run_tool(None, &[b"claude", b"plugin", b"uninstall", &id, b"--scope", b"user"]),
                Llm::Codex => run_tool(None, &[b"codex", b"plugin", b"remove", &id]),
                Llm::Omp => run_tool(None, &[b"omp", b"plugin", b"uninstall", &id, b"--scope", b"user"]),
            };
            if ok {
                st.del(&tk, &n);
                say(&cat(&[b"  removed plugin ", &n, " ← ".as_bytes(), t.bytes()]));
            }
        }
    }
    let cache = crate::sh::join(&p.claude_dir, b"plugins/cache/kit");
    if is_dir(&cache) {
        chmod_gw(&cache);
    }
    // codex plugin puts its tables at the end of config.toml, inside kit's block: out of it now, quietly
    if p.has_codex() {
        let cfg = crate::sh::join(&p.codex_dir, b"config.toml");
        let lastf = crate::sh::join(&p.conf, b"codex-block.toml");
        let last = crate::nf::read(bp(&lastf)).ok().filter(|_| crate::check::is_file(&lastf));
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
        if Llm::ALL.iter().all(|t| st.get(&cat(&[b"plugin.", t.bytes()]), &n).is_empty()) {
            let _ = crate::nf::remove_dir_all(bp(&cat(&[&r, b"/", &n])));
            st.del(b"plugin", &n);
            let _ = crate::nf::remove_file(bp(&cat(&[&p.conf, b"/notes/pending/codex-hooks-", &n])));
        }
    }
    market(&st, &r, &st.list(b"plugin"));
    Ok(())
}

/// plugin_signed NAME : the source's folder for it is what the signed approvals say (kit approve): this machine's approvals
/// (machine.yaml approvals=), else, on the computer that signs, the approvals and key kit approve remembered (signed by that
/// key); and nothing there changed since
fn signed(ck: &mut Ck, st: &State, n: &[u8]) -> bool {
    let Ok(Some(p)) = ck.find_item(b"plugin", n) else { return false };
    said(&std::mem::take(&mut ck.err));
    // ${p%/plugins/*}
    let d = if cfg!(windows) {
        // (kit.ps1's: four Split-Path -Parent from SRC\plugins\NAME\.claude-plugin\plugin.json)
        let Some(x) = bp(&p).ancestors().nth(4).map(crate::sh::pb) else { return false };
        x
    } else {
        let Some(i) = (0..p.len()).rev().find(|&i| p[i..].starts_with(b"/plugins/")) else { return false };
        p[..i].to_vec()
    };
    let Some(sha) = signed_sha(ck, st, &d) else { return false };
    let pl = cat(&[b"plugins/", n]);
    quiet(Command::new("git").arg("-C").arg(os(&d)).args([os(b"diff"), os(b"--quiet"), os(&sha), os(b"--"), os(&pl)]))
        && Command::new("git").arg("-C").arg(os(&d)).args([os(b"status"), os(b"--porcelain"), os(b"--"), os(&pl)]).stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| o.status.success() && o.stdout.is_empty())
}
/// the commit the signed approvals give the source in folder D: this machine's approvals (machine.yaml approvals=), else, on
/// the computer that signs, the approvals and key kit approve remembered; None: none signed for it
pub(crate) fn signed_sha(ck: &Ck, st: &State, d: &[u8]) -> Option<B> {
    let name = crate::check::src_name(d).to_vec();
    let m = ck.machine.as_os_str().as_encoded_bytes().to_vec();
    let mut q = Ck::from_env();
    let appr = q.yget(&m, b"approvals").join(&b'\n'); // ($(yget "$MACHINE" approvals 2>/dev/null))
    if crate::sync_files::approvals_broken(&m, &appr) {
        return None; // (an approvals line written wrong: nothing counts as signed)
    }
    if !appr.is_empty() {
        let sg = q.yget(&m, b"signers").join(&b'\n');
        crate::sync_src::approved_for(appr, sg, &name)
    } else {
        signed_here(st, &name)
    }
}
/// (#825) tools.allow's: signed_sha, and on a machine that holds only kit itself to signed versions (self_update_approvals=,
/// as home) that same signed list; its sources still sync as they are. Not for plugins (signed(): Codex's hook trust stays
/// jay's /hooks there, t2j and t10v on 779a7ae7). A line there kit cannot read: nothing signed
pub(crate) fn allow_list_sha(ck: &Ck, st: &State, d: &[u8]) -> Option<B> {
    let m = ck.machine.as_os_str().as_encoded_bytes().to_vec();
    let mut q = Ck::from_env();
    if !q.yget(&m, b"approvals").join(&b'\n').is_empty() || crate::sync_files::key_broken(&m, b"approvals") {
        return signed_sha(ck, st, d);
    }
    let su = q.yget(&m, b"self_update_approvals").join(&b'\n');
    if su.is_empty() {
        return if crate::sync_files::key_broken(&m, b"self_update_approvals") { None } else { signed_here(st, crate::check::src_name(d)) };
    }
    let sg = q.yget(&m, b"self_update_signers").join(&b'\n');
    crate::sync_src::approved_for(su, sg, crate::check::src_name(d))
}
/// plugin_signed's half with no approvals=: kit approve's list and key here, the list signed by that key; the commit for NAME
fn signed_here(st: &State, name: &[u8]) -> Option<B> {
    let f = crate::sh::join(&st.get(b"sign", b"approvals"), b"approved.txt");
    let k = st.get(b"sign", b"key");
    // (#297 H2 ①) signed through an agent (the Secure Enclave key): kit approve --key <the .pub> remembers the .pub itself
    let kp = if k.ends_with(b".pub") { k.clone() } else { cat(&[&k, b".pub"]) };
    if !(crate::check::is_file(&f) && crate::check::is_file(&cat(&[&f, b".sig"])) && !k.is_empty() && crate::check::is_file(&kp)) {
        return None;
    }
    let pubk = crate::nf::read(bp(&kp)).ok()?;
    let t = crate::sh::pb(&crate::os::mktemp_d("kit-signer")?);
    let s = crate::sh::join(&t, b"s");
    // (Windows: the key's CR off, as kit.ps1's TrimEnd; checked as status.rs checks a list: CR off, ssh-keygen through cmd)
    let pubk = if cfg!(windows) { pubk.trim_ascii_end().to_vec() } else { chomp(pubk) };
    let ok = crate::nf::write(bp(&s), cat(&[b"me namespaces=\"agentkit\" ", &pubk, b"\n"])).is_ok()
        && if cfg!(windows) { crate::status::sig_ok(&bp(&f), &s).is_some() } else { crate::nf::File::open(bp(&f)).is_ok_and(|fi| {
            Command::new("ssh-keygen").args([os(b"-Y"), os(b"verify"), os(b"-f"), os(&s), os(b"-I"), os(b"me"), os(b"-n"), os(b"agentkit"), os(b"-s"), os(&cat(&[&f, b".sig"]))]).stdin(fi).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|x| x.success())
        }) };
    let _ = crate::nf::remove_dir_all(bp(&t));
    if !ok {
        return None;
    }
    // awk -v n=NAME 'NF == 2 && $1 == n { print $2; exit }' (the file read again, as bash does)
    let d = crate::nf::read(bp(&f)).ok()?;
    let sha = d.split(|&c| c == b'\n').map(|l| if cfg!(windows) { l.strip_suffix(b"\r").unwrap_or(l) } else { l }).find_map(|l| {
        let x: Vec<&[u8]> = l.split(|c| b" \t".contains(c)).filter(|w| !w.is_empty()).collect();
        (x.len() == 2 && x[0] == name).then(|| x[1].to_vec())
    })?;
    (!sha.is_empty()).then_some(sha)
}
/// codex_hooks_untrusted NAME < LINES : "KEY":{"trusted_hash":..,"trusted_content_hash":..} for NAME@kit's hooks Codex does
/// not trust (untrusted or modified), joined by ,
fn untrusted(n: &[u8], a: &[u8]) -> B {
    let id = cat(&[b"\"pluginId\":\"", n, b"@kit\""]);
    let ix = |s: &[u8], t: &[u8]| crate::sh::index_of(s, t);
    let mut o: Vec<B> = Vec::new();
    for l in a.split(|&c| c == b'\n') {
        for p in split_on(l, b"{\"key\":").into_iter().skip(1) {
            if ix(p, &id).is_none() || (ix(p, b"\"trustStatus\":\"untrusted\"").is_none() && ix(p, b"\"trustStatus\":\"modified\"").is_none()) {
                continue;
            }
            let k = p.strip_prefix(b"\"").unwrap_or(p);
            let k = &k[..k.iter().position(|&c| c == b'"').unwrap_or(k.len())];
            let ch = b"\"currentHash\":\"";
            let h = match (0..p.len()).rev().find(|&i| p[i..].starts_with(ch)) {
                Some(i) => &p[i + ch.len()..],
                None => p,
            };
            let h = &h[..h.iter().position(|&c| c == b'"').unwrap_or(h.len())];
            let Some(sl) = h.iter().position(|&c| c == b'/') else { continue };
            if k.is_empty() {
                continue;
            }
            o.push(cat(&[b"\"", k, b"\":{\"trusted_hash\":\"", &h[..sl], b"\",\"trusted_content_hash\":\"", &h[sl + 1..], b"\"}"]));
        }
    }
    o.join(&b',')
}
fn split_on<'a>(s: &'a [u8], t: &[u8]) -> Vec<&'a [u8]> {
    let mut o = Vec::new();
    let (mut st, mut i) = (0, 0);
    while i + t.len() <= s.len() {
        if &s[i..i + t.len()] == t {
            o.push(&s[st..i]);
            i += t.len();
            st = i;
        } else {
            i += 1;
        }
    }
    o.push(&s[st..]);
    o
}
/// Codex's app-server, as bash's fifo talks to it: hooks/list (id 2); those PICK says of it (hooks.state's) trusted (config/batchWrite,
/// id 3) and hooks/list again (id 4); each answer waited for 30 s. The last hooks/list answer, or nothing
pub(crate) fn codex_hooks_trusted(home: &[u8], pick: &dyn Fn(&[u8]) -> B) -> B {
    use std::io::{BufRead, BufReader};
    let Some(codex) = crate::sh::in_path("codex") else { return B::new() };
    let Ok(mut ch) = Command::new(codex).arg("app-server").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return B::new() };
    let Some(mut inp) = ch.stdin.take() else { return B::new() };
    let out = ch.stdout.take();
    let (tx, rx) = std::sync::mpsc::channel::<B>();
    std::thread::spawn(move || {
        let Some(o) = out else { return };
        for l in BufReader::new(o).split(b'\n').map_while(Result::ok) {
            if tx.send(l).is_err() {
                return;
            }
        }
    });
    let mut got: Vec<B> = Vec::new();
    let wait = |i: u8, got: &mut Vec<B>| -> Option<B> {
        let pre = format!("{{\"id\":{i},");
        if let Some(l) = got.iter().find(|l| l.starts_with(pre.as_bytes())) {
            return Some(l.clone());
        }
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while let Some(left) = end.checked_duration_since(std::time::Instant::now()) {
            let Ok(l) = rx.recv_timeout(left) else { return None };
            got.push(l.clone());
            if l.starts_with(pre.as_bytes()) {
                return Some(l);
            }
        }
        None
    };
    let ver = crate::items::kit_version(&Ck::from_env().lib);
    let list = |i: u8| cat(&[format!("{{\"jsonrpc\":\"2.0\",\"id\":{i},\"method\":\"hooks/list\",\"params\":{{\"cwds\":[").as_bytes(), &crate::sh::json_s(home), b"]}}\n"]);
    let _ = inp.write_all(&cat(&[b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"kit\",\"version\":", &crate::sh::json_s(&ver), b"}}}\n{\"jsonrpc\":\"2.0\",\"method\":\"initialized\"}\n", &list(2)]));
    let first = wait(2, &mut got);
    let mut last = None;
    if first.is_some() {
        let w = pick(first.as_deref().unwrap_or_default());
        if !w.is_empty() {
            let _ = inp.write_all(&cat(&[b"{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"config/batchWrite\",\"params\":{\"edits\":[{\"keyPath\":\"hooks.state\",\"mergeStrategy\":\"upsert\",\"value\":{", &w, b"}}]}}\n"]));
            let _ = wait(3, &mut got);
            let _ = inp.write_all(&list(4));
            last = wait(4, &mut got);
        }
    }
    drop(inp);
    let _ = ch.kill();
    let _ = ch.wait();
    last.or(first).unwrap_or_default()
}
/// codex_plugin_trust NAME : after codex plugin add (SAID: what it said, naming Codex's copy): Codex trusts the hooks of a
/// signed version, the same as kit's copy; else (or Codex would not) a question for you
fn codex_trust(ck: &mut Ck, st: &State, p: &Paths, r: &[u8], n: &[u8], said_: &[u8]) {
    // (a CR at the end off: Codex on Windows says it with CRLF, kit.ps1's TrimEnd)
    let copy = said_.split(|&c| c == b'\n').map(|l| if cfg!(windows) { l.strip_suffix(b"\r").unwrap_or(l) } else { l }).filter_map(|l| l.strip_prefix(b"Installed plugin root: ")).last().map(|x| x.to_vec()).unwrap_or_default();
    if !copy.is_empty() {
        chmod_gw(&copy); // (Codex's copy, its hooks run from: no one else's to write)
    }
    let id = cat(&[b"codex-hooks-", n]);
    // (Windows has no diff: kit.ps1's Dir-Hash of both, which leaves the same caches out)
    let same = || if cfg!(windows) { let h = |x: &[u8]| crate::sync_skills::ps_dir_hash(&bp(x)); matches!((h(&crate::sh::join(r, n)), h(&copy)), (Some(a), Some(b)) if a == b) } else { quiet(Command::new("diff").args(["-rq", "-x", "__pycache__", "-x", "*.py[co]"]).arg(os(&cat(&[r, b"/", n]))).arg(os(&copy))) };
    if !signed(ck, st, n) || copy.is_empty() || !same() {
        crate::sync_hooks::pending_ask(&id, &cat(&["要你同意：外掛 ".as_bytes(), n, " 的 hook 在 Codex 打 /hooks 信任一次（這個版本沒有簽章，kit 不自己信任）".as_bytes()]));
        return;
    }
    let w = codex_hooks_trusted(&p.home, &|a| untrusted(n, a));
    if !w.is_empty() && untrusted(n, &w).is_empty() {
        let _ = crate::nf::remove_file(bp(&cat(&[&p.conf, b"/notes/pending/", &id])));
        say(&cat(&["  外掛 ".as_bytes(), n, " 的 hook：Codex 已信任（簽過的版本）".as_bytes()]));
        return;
    }
    crate::sync_hooks::pending_ask(&id, &cat(&["要你同意：外掛 ".as_bytes(), n, " 的 hook 在 Codex 打 /hooks 信任一次（kit 沒辦法讓 Codex 記住）".as_bytes()]));
}
