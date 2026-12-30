//! kit sync's MCP servers in a tool's JSON (unix/kit's sync_mcp_json FILE STATEKIND, names on stdin): each wanted MCP's yaml
//! (kit's copy in store/, item_file) made the tool's entry (mcp_json), set in FILE's mcpServers where it changed, the ones kit
//! put and no longer wanted taken out; one json_edit (claude.rs's Edit), mcpServers pruned when empty, state.tsv after.
//! As bash: the names as its for takes them (split, globbed), a yaml's errors said at each of bash's reads, a package kit
//! installed for one run from there (mcp_run), the store copy failing said (mkdir's and cp's words), an edit json.awk
//! refuses: its words, then kit stops (5).
use crate::card::B;
use crate::check::{is_file, yaml, Ck};
use crate::claude::{get_tr, json_str, Edit};
use crate::items::State;
use std::path::PathBuf;

type R<T> = Result<T, &'static str>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// lines of yaml.awk's output for FILE, and its error (bash says it at each read)
pub(crate) fn yl(f: &[u8]) -> (Vec<B>, Option<B>) {
    let data = crate::nf::read(bp(f)).unwrap_or_default();
    yaml(f, &data, false)
}
pub(crate) fn yget(l: &[B], key: &[u8]) -> Vec<B> {
    let k2 = cat(&[key, b"[]"]);
    l.iter()
        .filter_map(|x| {
            let t = x.iter().position(|&c| c == b'\t')?;
            (x[..t] == *key || x[..t] == *k2).then(|| x[t + 1..].to_vec())
        })
        .collect()
}
/// mcp_home: ${HOME} in it made this machine's home (Windows: ${USERPROFILE} too, kit.ps1's Mcp-Home)
pub(crate) fn home(x: &[u8], h: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < x.len() {
        if x[i..].starts_with(b"${HOME}") {
            o.extend_from_slice(h);
            i += 7;
        } else if cfg!(windows) && x[i..].starts_with(b"${USERPROFILE}") {
            o.extend_from_slice(h);
            i += 14;
        } else {
            o.push(x[i]);
            i += 1;
        }
    }
    o
}
/// mcp_map_json FILE KEY : ,"KEY":{..} when the yaml has that map
fn map_json(l: &[B], key: &[u8]) -> B {
    let p = cat(&[key, b"."]);
    let mut kv = Vec::new();
    for x in l {
        let t = x.iter().position(|&c| c == b'\t').unwrap_or(x.len());
        if !x[..t].starts_with(&p) {
            continue;
        }
        let k = x[p.len()..t].to_vec();
        let mut v = if t < x.len() { &x[t + 1..] } else { &b""[..] };
        while v.first() == Some(&b'\t') {
            v = &v[1..];
        }
        while v.last() == Some(&b'\t') {
            v = &v[..v.len() - 1];
        }
        kv.push((k, v.to_vec()));
    }
    if kv.is_empty() {
        return B::new();
    }
    let body: Vec<B> = kv.iter().map(|(k, v)| cat(&[&json_str(k), b":", &json_str(v)])).collect();
    cat(&[b",\"", key, b"\":{", &body.join(&b','), b"}"])
}

/// mcp_run FILE (the yaml's lines L, its error E said at each of bash's reads): the program, then its arguments; the
/// package kit installed for it (kit install-deps: mcp-deps/NAME) when it did
pub(crate) fn mcp_run(f: &[u8], l: &[B], e: &Option<B>, conf: &std::path::Path, out: &mut Vec<(bool, B)>) -> R<Vec<B>> {
    let said = |out: &mut Vec<(bool, B)>| {
        if let Some(e) = e {
            out.push((true, e.clone()));
        }
    };
    let h = env("HOME");
    let name = f.rsplit(|&c| c == b'/').next().unwrap_or(f);
    let name = name.strip_suffix(b".yaml").unwrap_or(name);
    // mcp_pkg: mcp_info's P line (yaml | mcp.awk), its fields kind package version argno bin first bad
    said(out);
    let mut ck = Ck::from_env();
    let info = ck.mcp_info(f, name, false)?;
    let pl = crate::sh::lines(&info).find(|x| x.starts_with(b"P\t")).map(|x| x[2..].to_vec()).unwrap_or_default();
    let pf: Vec<B> = pl.split(|&c| c == b'\t').map(|x| x.to_vec()).collect();
    let g = |i: usize| pf.get(i).cloned().unwrap_or_default();
    if !g(0).is_empty() {
        if let Some(x) = crate::list::installed_bin(conf, &[name.to_vec(), g(0), g(1), g(2), g(4)]) {
            let first = crate::awk::num(&g(5)) as i64;
            let mut run = Vec::new();
            if g(0) == b"npm" {
                run.push(b"node".to_vec());
            }
            run.push(x);
            said(out);
            let args = yget(l, b"args");
            // (while read a … <<EOF $(yget args) EOF: none is one empty line)
            let args = if args.is_empty() { vec![B::new()] } else { args };
            for (i, a) in args.iter().enumerate() {
                if i as i64 + 1 >= first {
                    run.push(home(a, &h));
                }
            }
            return Ok(run);
        }
    }
    said(out);
    said(out);
    Ok(yget(l, b"command").into_iter().take(1).chain(yget(l, b"args")).map(|x| home(&x, &h)).collect())
}

/// mcp_json FILE NAME : the tool's entry, or None (said in out, as bash's warn); the yaml's errors said where bash reads it
pub(crate) fn mcp_json(f: &[u8], _name: &[u8], conf: &std::path::Path, out: &mut Vec<(bool, B)>) -> R<Option<B>> {
    let (l, e) = yl(f);
    let said = |out: &mut Vec<(bool, B)>| {
        if let Some(e) = &e {
            out.push((true, e.clone()));
        }
    };
    said(out);
    let t = yget(&l, b"type").into_iter().next().filter(|t| !t.is_empty()).unwrap_or(b"stdio".to_vec());
    match &t[..] {
        b"http" | b"sse" => {
            said(out);
            let a = yget(&l, b"url").into_iter().next().unwrap_or_default();
            if a.is_empty() {
                out.push((true, cat(&[b"kit: ", f, b" has no url\n"])));
                return Ok(None);
            }
            said(out);
            // (#585 action 62) oauth_port: N, Claude Code's fixed OAuth callback port (oauth.callbackPort): a login sent back to a
            // port another program holds (49239, Tailscale on the Mac) never reaches the tab
            // a port 1-65535 written as a number (04762 is no JSON number, 70000 no port): anything else, none
            let port = yget(&l, b"oauth_port").into_iter().next().and_then(|x| std::str::from_utf8(&x).ok()?.trim().parse::<u16>().ok()).filter(|&p| p > 0);
            let oa = port.map_or(B::new(), |p| cat(&[b",\"oauth\":{\"callbackPort\":", p.to_string().as_bytes(), b"}"]));
            // (#679) headers_helper: a command Claude runs at each connect, its stdout a JSON object of headers (kit link header
            // <name> prints the Authorization it keeps refreshed): the token in no file Claude or kit writes, nor in argv
            let hh = yget(&l, b"headers_helper").into_iter().next().filter(|x| !x.is_empty()).map_or(B::new(), |x| cat(&[b",\"headersHelper\":", &json_str(&home(&x, &env("HOME")))]));
            return Ok(Some(cat(&[b"{\"type\":\"", &t, b"\",\"url\":", &json_str(&a), &map_json(&l, b"headers"), &hh, &oa, b"}"])));
        }
        b"stdio" => {}
        _ => {
            out.push((true, cat(&[b"kit: ", f, "：type 只能是 stdio、http 或 sse\n".as_bytes()])));
            return Ok(None);
        }
    }
    // run=$(mcp_run "$f"): its new lines at the end gone; cmd its first line, the arguments the rest (empty ones skipped)
    let run = chomp(mcp_run(f, &l, &e, conf, out)?.iter().flat_map(|x| cat(&[x, b"\n"])).collect());
    let mut ls = run.split(|&c| c == b'\n');
    let cmd = ls.next().unwrap_or(b"");
    if cmd.is_empty() {
        out.push((true, cat(&[b"kit: ", f, b" has no command\n"])));
        return Ok(None);
    }
    let mut args: Vec<B> = ls.filter(|a| !a.is_empty()).map(json_str).collect();
    let mut cmd = cmd.to_vec();
    if shim(&cmd) {
        // (Windows, kit.ps1's Mcp-Shim: a .cmd or .bat, npx and the like, runs through cmd /c)
        args.splice(0..0, [json_str(b"/c"), json_str(&cmd)]);
        cmd = b"cmd".to_vec();
    }
    said(out);
    Ok(Some(cat(&[b"{\"command\":", &json_str(&cmd), b",\"args\":[", &args.join(&b','), b"]", &map_json(&l, b"env"), b"}"])))
}

/// Windows (kit.ps1's Mcp-Shim): C, a program with no extension and not cmd, that runs through cmd /c: npx, npm, pnpm, pnpx,
/// yarn, bunx, or one whose first match on PATH is a .cmd or .bat
pub(crate) fn shim(c: &[u8]) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let lc = c.to_ascii_lowercase();
    let leaf = lc.rsplit(|&x| x == b'/' || x == b'\\').next().unwrap_or(&lc);
    if lc.contains(&b'\n') || matches!(&lc[..], b"cmd" | b"cmd.exe") || leaf.contains(&b'.') && !leaf.ends_with(b".") {
        return false;
    }
    if matches!(&lc[..], b"npx" | b"npm" | b"pnpm" | b"pnpx" | b"yarn" | b"bunx") {
        return true;
    }
    std::str::from_utf8(c).ok().and_then(crate::sh::in_path).is_some_and(|p| {
        let p = p.to_string_lossy().to_ascii_lowercase();
        p.ends_with(".cmd") || p.ends_with(".bat")
    })
}

/// what was worked out to be said, said in order (stderr's and stdout's) and gone from OUT
fn say_out(out: &mut Vec<(bool, B)>) {
    use std::io::Write;
    for (e, m) in out.drain(..) {
        if e {
            let _ = std::io::stderr().lock().write_all(&m);
        } else {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(&m).and_then(|_| o.flush());
        }
    }
}

/// kit-rs sync-mcp-json FILE STATEKIND (names on stdin; env ONLY, ALL, QUIET as bash has them)
pub fn main(a: &[B]) -> i32 {
    match run(a) {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

fn run(a: &[B]) -> R<()> {
    let [f, kind] = a else { crate::sync_files::bad_call("sync-mcp-json") };
    let mut si = B::new();
    crate::sync_files::read_in("sync-mcp-json", &mut si);
    sync(f, kind, &si)
}

/// sync_mcp_json FILE STATEKIND, the names (SI: as on its stdin)
pub(crate) fn sync(f: &[u8], kind: &[u8], si: &[u8]) -> R<()> {
    let k = crate::Kit::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&k.conf);
    let quiet = !env("QUIET").is_empty();
    let (only, all) = (env("ONLY"), env("ALL"));
    let names = crate::check::bash_words(si);
    let have = crate::check::bash_words(&st.list(kind).join(&b'\n'));
    // (printf '%s\n' "$names" | grep -qxF -- "$n": $names as on stdin, its new lines at the end gone)
    let mut si = si.to_vec();
    while si.last() == Some(&b'\n') {
        si.pop();
    }
    let lines: Vec<&[u8]> = si.split(|&c| c == b'\n').collect();
    let fp = bp(f);
    let cur: Option<crate::json::Doc> = crate::nf::read(&fp).ok().and_then(|d| crate::json::Doc::parse(&d).ok());
    let mut out: Vec<(bool, B)> = Vec::new();
    let say = |o: &mut Vec<(bool, B)>, m: B| {
        if !quiet {
            o.push((false, cat(&[&m, b"\n"])));
        }
    };
    let mut ops = B::new();
    let (mut sets, mut dels, mut skipped) = (Vec::new(), Vec::new(), Vec::new());
    for n in &names {
        // item_file mcp NAME: kit's copy in store/ (the source's when this sync takes it); machine.yaml's errors said
        let p = ck.find_item(b"mcp", n)?;
        if !ck.err.is_empty() {
            out.push((true, std::mem::take(&mut ck.err)));
        }
        let Some(p) = p else {
            out.push((true, cat(&[b"kit: mcp ", n, b" not found in any source\n"])));
            continue;
        };
        let base = p.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(b"");
        let cb = k.conf.as_os_str().as_encoded_bytes();
        let mut s = crate::sh::join(&crate::sh::join(cb, b"store/mcp"), base);
        let takes = if !only.is_empty() { only == cat(&[b"mcp:", n]) } else { !all.is_empty() && st.get(b"held", &cat(&[b"mcp:", n])).is_empty() };
        if !is_file(&s) || takes {
            let sp = bp(&s);
            let tmp = PathBuf::from(format!("{}.{}", sp.display(), std::process::id()));
            let ok = sp.parent().is_some_and(|d| crate::nf::create_dir_all(d).is_ok()) && crate::nf::copy(bp(&p), &tmp).is_ok() && crate::nf::rename(&tmp, &sp).is_ok();
            if !ok {
                let _ = crate::nf::remove_file(&tmp);
                // (mkdir's and cp's own words, as bash's: said now, in order)
                say_out(&mut out);
                let ok = |c: &mut std::process::Command| c.stdin(std::process::Stdio::null()).status().is_ok_and(|x| x.success());
                if let Some(d) = sp.parent().filter(|_| cfg!(unix)) {
                    if ok(std::process::Command::new("mkdir").arg("-p").arg(d)) && ok(std::process::Command::new("cp").arg(bp(&p)).arg(&tmp)) {
                        let _ = crate::nf::rename(&tmp, &sp);
                    }
                }
                let _ = crate::nf::remove_file(&tmp);
                let to = if cfg!(windows) { crate::sh::join(cb, b"store/mcp") } else { cat(&[cb, b"/store"]) }; // (kit.ps1: the kind's folder)
                out.push((true, cat(&["kit: 沒辦法複製 mcp ".as_bytes(), n, " 到 ".as_bytes(), &to, b"\n"])));
                if !is_file(&s) {
                    s = p.clone();
                }
            }
        }
        let Some(j) = mcp_json(&s, n, &k.conf, &mut out)? else { continue };
        let sum = if cfg!(windows) { crate::sha::hash16(&j).into_bytes() } else { crate::list::cksum(&j).0.to_string().into_bytes() }; // (Windows: kit.ps1's Text-Hash)
        let old = st.get(kind, n);
        if old == sum {
            continue;
        }
        if old.is_empty() && cur.as_ref().is_some_and(|d| d.get(&cat(&[b"mcpServers.", n]), b"").is_some()) {
            let key = cat(&[f, b"#mcp.", n]);
            if st.get(b"skipped", &key).is_empty() {
                out.push((true, cat(&[b"kit: ", f, " 已經有自己的 MCP ".as_bytes(), n, "，不是 kit 放的，kit 不動它（只提醒這一次）\n".as_bytes()])));
                skipped.push(key);
            }
            continue;
        }
        ops.extend_from_slice(&cat(&[b"set\tmcpServers.", n, b"\t", &j, b"\n"]));
        sets.push((n.clone(), sum));
        say(&mut out, cat(&[b"  mcp ", n, " → ".as_bytes(), f]));
    }
    for n in &have {
        if lines.contains(&n.as_slice()) {
            continue;
        }
        ops.extend_from_slice(&cat(&[b"del\tmcpServers.", n, b"\n"]));
        dels.push(n.clone());
        say(&mut out, cat(&[b"  removed mcp ", n, " ← ".as_bytes(), f]));
    }
    let ed = Edit { f: fp.clone(), code: crate::claude::STOP };
    // said, in bash's order; then written (json.awk refusing the edit: its words, kit stops as bash's die)
    say_out(&mut out);
    for key in &skipped {
        st.set(b"skipped", key, Some(b"1"));
    }
    if !ops.is_empty() {
        let d = crate::nf::read(&fp).unwrap_or_else(|_| b"{}\n".to_vec());
        if Edit::result(&d, &ops).is_none() {
            ed.refuse(&d, &ops, b"");
        }
        ed.apply(&ops)?;
        let v = get_tr(&fp, b"mcpServers", b" \n");
        if v == b"[]" || v == b"{}" {
            ed.apply(b"del\tmcpServers\n")?;
        }
        for (n, sum) in &sets {
            st.set(kind, n, Some(sum));
            st.del(b"skipped", &cat(&[f, b"#mcp.", n]));
        }
        for n in &dels {
            st.del(kind, n);
        }
    }
    Ok(())
}
