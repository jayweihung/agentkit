//! kit sync's version record (unix/kit's ver_record, ver_targets, ver_scan's working-tree ids, mtimes): after kit wrote the
//! tools' files, state.tsv's "ver" lines ("dir:<folder>:ver" for a folder's own) for what each tool has now, as bash writes
//! them. Git is asked what bash asks it (ls-tree, ls-files, diff, hash-object). A path git quotes is no item's (bash's key()
//! reads it as one starting with "), a changed item's path split and globbed as bash's -- $dp; an empty source line: exit 3.
use crate::card::B;
use crate::check::Ck;
use crate::sync_dirs::{bp, dir_items, dirs_registered, words};
use crate::sync_files::{records, Paths, BEGIN_MARK, TOML_BEGIN};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};

type R<T> = Result<T, &'static str>;
const DIRS: [&str; 5] = ["rules", "skills", "mcp", "agents", "plugins"];

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn has(s: &[u8], t: &[u8]) -> bool {
    crate::sh::index_of(s, t).is_some()
}
/// git -C DIR ARGS... (stdin: IN), its output; None: it failed
fn git(d: &[u8], a: &[&str], input: Option<&[u8]>) -> Option<B> {
    let mut c = Command::new("git");
    c.arg("-C").arg(bp(d)).args(a).stderr(Stdio::null()).stdout(Stdio::piped());
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut ch = c.spawn().ok()?;
    if let Some(i) = input {
        use std::io::Write;
        let mut si = ch.stdin.take()?;
        let i = i.to_vec();
        std::thread::spawn(move || {
            let _ = si.write_all(&i);
        });
    }
    let o = ch.wait_with_output().ok()?;
    o.status.success().then_some(o.stdout)
}
/// git -C DIR ARGS < IN: what it printed, whether it failed or not (none: it could not be run)
fn git_any(d: &[u8], a: &[&str], input: &[u8]) -> B {
    let mut c = Command::new("git");
    c.arg("-C").arg(bp(d)).args(a).stderr(Stdio::null()).stdout(Stdio::piped()).stdin(Stdio::piped());
    let Ok(mut ch) = c.spawn() else { return B::new() };
    if let Some(mut si) = ch.stdin.take() {
        let i = input.to_vec();
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = si.write_all(&i);
        });
    }
    ch.wait_with_output().map(|o| o.stdout).unwrap_or_default()
}
/// git's lines, split on tabs (a path git quoted starts with ": key() takes it for no item's, as bash's awk does)
fn glines(o: &[u8]) -> Vec<Vec<B>> {
    records(o).into_iter().map(|l| l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect()).collect()
}

/// VER_KEY's key(P): its kind:name and its path in the item's folder ("" for a one-file item); None: not part of an item
fn key(p: &[u8]) -> Option<(B, B)> {
    let a: Vec<&[u8]> = p.split(|&c| c == b'/').collect();
    let n = a.len();
    let (k, rel): (B, B) = if n == 2 && a[0] == b"rules" && a[1].ends_with(b".md") {
        (cat(&[b"rule:", &a[1][..a[1].len() - 3]]), B::new())
    } else if n == 2 && a[0] == b"agents" && a[1].ends_with(b".md") {
        (cat(&[b"agent:", &a[1][..a[1].len() - 3]]), B::new())
    } else if n == 2 && a[0] == b"mcp" && a[1].ends_with(b".yaml") {
        (cat(&[b"mcp:", &a[1][..a[1].len() - 5]]), B::new())
    } else if n >= 3 && (a[0] == b"skills" || a[0] == b"plugins") {
        let kind: &[u8] = if a[0] == b"skills" { b"skill:" } else { b"plugin:" };
        (cat(&[kind, a[1]]), p[(a[0].len() + a[1].len() + 2).min(p.len())..].to_vec())
    } else {
        return None;
    };
    let ds = rel == b".DS_Store" || rel.ends_with(b"/.DS_Store");
    let pyc = rel.starts_with(b"__pycache__/") || has(&rel, b"/__pycache__/") || rel.ends_with(b".pyc") || rel.ends_with(b".pyo");
    (!ds && !pyc).then_some((k, rel))
}

/// ver_scan DIR, the part ver_record reads: each item's working-tree id (wtid)
fn wtids(d: &[u8]) -> R<HashMap<B, B>> {
    Ok(ver_scan(d, false)?.into_iter().map(|(k, v)| (k, v.w)).collect())
}
/// ver_scan's line for an item: its id (v: the remote's, or the working tree's when dirty), wtid (w), and the last commit that
/// changed it: date, n (how many changed it that day), commit (none when dirty), message
#[derive(Default)]
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) struct Ver {
    pub v: B,
    pub w: B,
    pub date: B,
    pub n: usize,
    pub commit: B,
    pub dirty: bool,
    pub msg: B,
}
/// ver_scan DIR : a Ver per item of the source DIR (LOG: git log read for the last commits; kit sync needs only the ids)
pub(crate) fn ver_scan(d: &[u8], log: bool) -> R<HashMap<B, Ver>> {
    let dirs: Vec<&str> = DIRS.to_vec();
    let qa = |a: &[&str]| -> Vec<String> { ["-c", "core.quotePath=false"].iter().chain(a).chain(["--"].iter()).chain(dirs.iter()).map(|s| s.to_string()).collect() };
    let run = |a: Vec<String>| -> Option<B> { git(d, &a.iter().map(|s| s.as_str()).collect::<Vec<_>>(), None) };
    let g = git(d, &["rev-parse", "-q", "--verify", "HEAD"], None).is_some();
    let mut rows: Vec<(u8, B, B)> = Vec::new(); // (R|I|W, blob, path)
    let mut dirty: HashSet<B> = HashSet::new();
    let mut wt: Vec<B> = Vec::new();
    let mut lg = B::new();
    if g {
        let mut rf = "HEAD".to_string();
        if let Some(u) = git(d, &["rev-parse", "-q", "--verify", "@{upstream}"], None) {
            let u = String::from_utf8_lossy(&u).trim_end().to_string();
            if git(d, &["merge-base", "--is-ancestor", "HEAD", &u], None).is_some() {
                rf = u;
            }
        }
        for f in glines(&run(qa(&["ls-tree", "-r", &rf])).unwrap_or_default()) {
            let m: Vec<&[u8]> = f[0].split(|&c| c == b' ').collect();
            rows.push((b'R', m.get(2).map(|x| x.to_vec()).unwrap_or_default(), f.get(1).cloned().unwrap_or_default()));
        }
        for f in glines(&run(qa(&["ls-files", "-s"])).unwrap_or_default()) {
            let m: Vec<&[u8]> = f[0].split(|&c| c == b' ').collect();
            rows.push((b'I', m.get(1).map(|x| x.to_vec()).unwrap_or_default(), f.get(1).cloned().unwrap_or_default()));
        }
        let mut ch = run(qa(&["diff", "--name-only", "--relative", "HEAD"])).unwrap_or_default();
        ch.extend(run(qa(&["ls-files", "-o", "--exclude-standard"])).unwrap_or_default());
        for f in glines(&ch) {
            if let Some((k, _)) = key(&f[0]) {
                dirty.insert(k);
            }
        }
        let mut dp: Vec<String> = Vec::new();
        for k in &dirty {
            // awk -F: $1, $2 (a name with : in it: its first part, as bash's)
            let f: Vec<&[u8]> = k.split(|&c| c == b':').collect();
            let n = String::from_utf8_lossy(f.get(1).copied().unwrap_or(b"")).into_owned();
            dp.push(match f[0] {
                b"rule" => format!("rules/{n}.md"),
                b"agent" => format!("agents/{n}.md"),
                b"mcp" => format!("mcp/{n}.yaml"),
                x => format!("{}s/{n}", String::from_utf8_lossy(x)),
            });
        }
        dp.sort();
        if !dp.is_empty() {
            let mut a: Vec<String> = ["-c", "core.quotePath=false", "ls-files", "-co", "--exclude-standard", "--"].iter().map(|s| s.to_string()).collect();
            // ($dp unquoted: bash splits and globs it, against the files where kit runs)
            a.extend(crate::check::bash_words(dp.join("\n").as_bytes()).iter().map(|w| String::from_utf8_lossy(w).into_owned()));
            for f in glines(&run(a).unwrap_or_default()) {
                wt.push(f[0].clone());
            }
            wt.sort();
            wt.dedup();
        }
        if log {
            // (no core.quotePath: a path git quotes is no item's)
            let mut a = vec!["log", "--format=%x01%H%x09%cd%x09%s", "--date=short", "--name-only", "--relative", rf.as_str(), "--"];
            a.extend(dirs.iter());
            lg = git_any(d, &a, b"");
        }
    } else {
        // cd DIR && find rules skills mcp agents plugins -type f | LC_ALL=C sort
        fn walk(base: &std::path::Path, rel: &[u8], out: &mut Vec<B>) {
            let Ok(rd) = std::fs::read_dir(base.join(bp(rel))) else { return };
            for e in rd.flatten() {
                let Ok(t) = e.file_type() else { continue };
                let r = cat(&[rel, b"/", &e.file_name().into_encoded_bytes()]);
                if t.is_dir() {
                    walk(base, &r, out);
                } else if t.is_file() {
                    out.push(r);
                }
            }
        }
        for x in DIRS {
            let p = bp(&cat(&[d, b"/", x.as_bytes()]));
            if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) {
                walk(&bp(d), x.as_bytes(), &mut wt);
            } else if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file()) {
                wt.push(x.as_bytes().to_vec());
            }
        }
        // (find's lines: a name with a new line is two of them, sorted as such)
        wt = wt.iter().flat_map(|p| p.split(|&c| c == b'\n').map(|x| x.to_vec())).collect();
        wt.sort();
    }
    let wt2: Vec<B> = wt.into_iter().filter(|p| bp(&cat(&[d, b"/", p])).is_file()).collect();
    if !wt2.is_empty() {
        // git hash-object | paste - wt2 | awk -F'\t' '{ print "W\t" $1 "\t" $2 }': what git gave (none past where it stopped), the path up to a tab
        let inp: B = wt2.iter().flat_map(|p| cat(&[p, b"\n"])).collect();
        let h = git_any(d, &["hash-object", "--stdin-paths"], &inp);
        let h: Vec<&[u8]> = records(&h);
        for (i, p) in wt2.into_iter().enumerate() {
            let b = h.get(i).map(|x| x[..x.iter().position(|&c| c == b'\t').unwrap_or(x.len())].to_vec()).unwrap_or_default();
            rows.push((b'W', b, p[..p.iter().position(|&c| c == b'\t').unwrap_or(p.len())].to_vec()));
        }
    }
    // one-file items: their blob's; a skill's or plugin's: the blob of its listing ("blob REL" lines, as the rows come)
    let mut id: HashMap<(u8, B), B> = HashMap::new();
    let mut ks: HashSet<B> = HashSet::new();
    let mut order: Vec<(u8, B)> = Vec::new();
    let mut ls: HashMap<(u8, B), B> = HashMap::new();
    for (t, b, p) in &rows {
        let Some((k, rel)) = key(p) else { continue };
        ks.insert(k.clone());
        if rel.is_empty() {
            id.insert((*t, k), b[..b.len().min(8)].to_vec());
        } else {
            let e = ls.entry((*t, k.clone())).or_insert_with(|| {
                order.push((*t, k));
                B::new()
            });
            e.extend_from_slice(&cat(&[b, b" ", &rel, b"\n"]));
        }
    }
    if !order.is_empty() {
        // a folder of its own, as mktemp -d makes one (a new name, 0700): never one already there, nor its links followed
        let Some(tmp) = crate::os::mktemp_d("kit-ver") else { return Err(NO_TMP) };
        let mut inp = B::new();
        for (i, o) in order.iter().enumerate() {
            let f = tmp.join(format!("l{}", i + 1));
            let _ = std::fs::write(&f, &ls[o]);
            inp.extend_from_slice(&cat(&[f.as_os_str().as_encoded_bytes(), b"\n"]));
        }
        let h = git_any(b".", &["hash-object", "--no-filters", "--stdin-paths"], &inp);
        let _ = std::fs::remove_dir_all(&tmp);
        // (awk's getline x < hf past its end: x as it was; shortcut: bash's x starts as the last line of its log or dirty file,
        // here empty: the same unless git hashes some of kit's own temporary files and not the others)
        let (h, mut x) = (records(&h), &b""[..]);
        for (i, o) in order.into_iter().enumerate() {
            x = h.get(i).copied().unwrap_or(x);
            id.insert(o, x[..x.len().min(8)].to_vec());
        }
    }
    // the last commit that changed each item (the newest first: git log's order), how many that day
    let mut last: HashMap<B, (B, B, B, usize)> = HashMap::new(); // (commit, date, message, n)
    let mut seen: HashMap<B, B> = HashMap::new();
    let (mut cm, mut cd, mut ms): (B, B, B) = Default::default();
    for x in records(&lg) {
        if let Some(r) = x.strip_prefix(b"\x01") {
            let mut c = r.split(|&c| c == b'\t');
            cm = c.next().unwrap_or(b"").to_vec();
            cd = c.next().unwrap_or(b"").to_vec();
            ms = x.get((cm.len() + cd.len() + 3).min(x.len())..).unwrap_or(b"").to_vec();
            continue;
        }
        let Some((k, _)) = key(x) else { continue };
        if seen.get(&k) == Some(&cm) {
            continue;
        }
        seen.insert(k.clone(), cm.clone());
        match last.get_mut(&k) {
            None => {
                last.insert(k, (cm.clone(), cd.clone(), ms.clone(), 1));
            }
            Some(l) if l.1 == cd => l.3 += 1,
            _ => {}
        }
    }
    let mut w = HashMap::new();
    for k in ks {
        let dt = g && dirty.contains(&k);
        let get = |t: u8| id.get(&(t, k.clone())).cloned().unwrap_or_default();
        let (v, wi) = if !g || dt { (get(b'W'), get(b'W')) } else { (get(b'R'), get(b'I')) };
        let (commit, date, msg, n) = last.remove(&k).unwrap_or_default();
        w.insert(k, Ver { v, w: wi, date, n, commit: if dt { B::new() } else { commit }, dirty: dt, msg });
    }
    Ok(w)
}

/// ver_targets : what each tool has from kit, (verkind, tool:kind:name, mark, file)
fn targets(ck: &mut Ck, p: &Paths, st: &[u8]) -> R<Vec<[B; 4]>> {
    let (cx, om) = (p.has_codex(), p.has_omp());
    let pr = crate::sh::join(&p.conf, b"plugins");
    let mut o: Vec<[B; 4]> = Vec::new();
    for l in records(st) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let (f2, f3) = (f.get(1).copied().unwrap_or(b""), f.get(2).copied().unwrap_or(b""));
        let (mut k, mut s): (&[u8], &[u8]) = (f[0], b"");
        if let Some(r) = f[0].strip_prefix(b"dir:") {
            let i = r.iter().rposition(|&c| c == b':');
            match i {
                Some(i) => {
                    s = &r[..i];
                    k = &r[i + 1..];
                }
                None => {
                    // match() found nothing: RSTART 0, k the whole of it, s ""
                    k = r;
                }
            }
        }
        let v = if s.is_empty() { b"ver".to_vec() } else { cat(&[b"dir:", s, b":ver"]) };
        let mut out = |t: &[u8], kk: &[u8], m: &[u8], path: B| o.push([v.clone(), cat(&[t, b":", kk, b":", f2]), m.to_vec(), path]);
        match k {
            b"skill" => out(b"claude", b"skill", f3, cat(&[&if s.is_empty() { crate::sh::join(&p.claude_dir, b"skills") } else { crate::sh::join(s, b".claude/skills") }, b"/", f2])),
            b"skill.agents" => {
                let path = cat(&[&if s.is_empty() { crate::sh::join(&p.home, b".agents/skills") } else { crate::sh::join(s, b".agents/skills") }, b"/", f2]);
                if cx {
                    out(b"codex", b"skill", f3, path.clone());
                }
                if om {
                    out(b"omp", b"skill", f3, path);
                }
            }
            b"mcp" => {
                out(b"claude", b"mcp", b"=", if s.is_empty() { p.claude_json.clone() } else { crate::sh::join(s, b".mcp.json") });
                if !s.is_empty() && om {
                    out(b"omp", b"mcp", b"=", crate::sh::join(s, b".mcp.json"));
                }
            }
            b"mcp.omp" if s.is_empty() => out(b"omp", b"mcp", b"=", crate::sh::join(&p.omp_dir, b"mcp.json")),
            b"mcp.claude" if s.is_empty() => out(b"claude", b"mcp", b"=", cat(&[&pr, b"/", f3, b"/.mcp.json"])),
            b"plugin.claude" | b"plugin.codex" | b"plugin.omp" => out(&k[7..], b"plugin", f3, cat(&[&pr, b"/", f2])),
            _ => {}
        }
    }
    let w = ck.wanted()?;
    let of = |pre: &[u8]| -> Vec<B> { w.iter().filter_map(|x| x.strip_prefix(pre).map(|y| y.to_vec())).collect() };
    for n in words(&of(b"rule:"))? {
        o.push([b"ver".to_vec(), cat(&[b"claude:rule:", &n]), b"=".to_vec(), crate::sh::join(&p.claude_dir, b"CLAUDE.md")]);
        if cx {
            o.push([b"ver".to_vec(), cat(&[b"codex:rule:", &n]), b"=".to_vec(), crate::sh::join(&p.codex_dir, b"AGENTS.md")]);
        }
        if om {
            o.push([b"ver".to_vec(), cat(&[b"omp:rule:", &n]), b"=".to_vec(), crate::sh::join(&p.omp_dir, b"AGENTS.md")]);
        }
    }
    if cx {
        for n in words(&of(b"mcp:"))? {
            o.push([b"ver".to_vec(), cat(&[b"codex:mcp:", &n]), b"=".to_vec(), crate::sh::join(&p.codex_dir, b"config.toml")]);
        }
    }
    let marked = |f: &[u8], m: &[u8]| std::fs::read(bp(f)).is_ok_and(|d| has(&d, m));
    for d in dirs_registered(&p.conf) {
        if !bp(&d).is_dir() {
            continue;
        }
        let v = cat(&[b"dir:", &d, b":ver"]);
        for k in words(&dir_items(ck, &p.conf, &d)?)? {
            let n = &k[k.iter().position(|&c| c == b':').map_or(0, |i| i + 1)..];
            if k.starts_with(b"rule:") {
                let (c, a) = (crate::sh::join(&d, b"CLAUDE.md"), crate::sh::join(&d, b"AGENTS.md"));
                if marked(&c, BEGIN_MARK) {
                    o.push([v.clone(), cat(&[b"claude:rule:", n]), b"=".to_vec(), c]);
                }
                if !marked(&a, BEGIN_MARK) {
                    continue;
                }
                if cx {
                    o.push([v.clone(), cat(&[b"codex:rule:", n]), b"=".to_vec(), a.clone()]);
                }
                if om {
                    o.push([v.clone(), cat(&[b"omp:rule:", n]), b"=".to_vec(), a]);
                }
            } else if k.starts_with(b"mcp:") {
                let t = crate::sh::join(&d, b".codex/config.toml");
                if marked(&t, TOML_BEGIN) {
                    o.push([v.clone(), cat(&[b"codex:mcp:", n]), b"=".to_vec(), t]);
                }
            }
        }
    }
    Ok(o)
}

fn ver_row(f0: &[u8]) -> bool {
    f0 == b"ver" || (f0.starts_with(b"dir:") && f0.ends_with(b":ver") && f0.len() >= 8)
}

/// ver_record
fn record() -> R<()> {
    let p = Paths::from_env();
    let stf = bp(&crate::sh::join(&p.conf, b"state.tsv"));
    let Ok(st) = std::fs::read(&stf) else { return Ok(()) };
    let mut ck = Ck::from_env();
    let mut old: HashMap<(B, B), B> = HashMap::new();
    let mut any_old = false;
    for l in records(&st) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if ver_row(f[0]) {
            any_old = true;
            let k = (f[0].to_vec(), f.get(1).map(|x| x.to_vec()).unwrap_or_default());
            old.insert(k, f.get(2).map(|x| x.to_vec()).unwrap_or_default()); // (awk's: the last one)
        }
    }
    let first = !any_old;
    // (a folder kit sync left as it is, a link out of it: its files not written, its ver lines kept as they were; t1h's review)
    let skip: HashSet<B> = dirs_registered(&p.conf).into_iter().filter(|d| bp(d).is_dir() && crate::sync_dirs::links_out(d).is_some()).map(|d| cat(&[b"dir:", &d, b":ver"])).collect();
    let rows: Vec<[B; 4]> = targets(&mut ck, &p, &st)?.into_iter().filter(|r| !skip.contains(&r[0])).collect();
    // what each item's version is: its source's working tree (the first source that has it), rules and MCP: kit's copy
    let mut w: HashMap<B, B> = HashMap::new();
    for d in ck.src_dirs_pub()? {
        for (k, v) in wtids(&d)? {
            w.entry(k).or_insert(v);
        }
    }
    let store = crate::sh::join(&p.conf, b"store");
    for (sub, ext, kind) in [(&b"rules"[..], &b".md"[..], &b"rule"[..]), (b"mcp", b".yaml", b"mcp")] {
        let mut fs: Vec<B> = std::fs::read_dir(bp(&cat(&[&store, b"/", sub]))).into_iter().flatten().flatten()
            .map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.ends_with(ext) && n.first() != Some(&b'.')).collect();
        fs.sort();
        for n in fs {
            let f = cat(&[&store, b"/", sub, b"/", &n]);
            if !bp(&f).is_file() {
                continue;
            }
            let Some(h) = git(b".", &["hash-object", "--", &String::from_utf8_lossy(&f)], None) else { continue };
            let base = &n[..n.iter().rposition(|&c| c == b'.').unwrap_or(n.len())];
            w.insert(cat(&[kind, b":", base]), h[..h.len().min(8)].to_vec());
        }
    }
    crate::sync_files::said(&mut ck);
    let mut mt: HashMap<B, i64> = HashMap::new();
    if first {
        use crate::os::MetadataExt;
        for r in &rows {
            if let Ok(m) = std::fs::symlink_metadata(bp(&r[3])) {
                mt.insert(r[3].clone(), m.mtime());
            }
        }
    }
    let now = crate::sh::Sh::new(crate::Kit::from_env().conf).now();
    let mut done: HashSet<(B, B)> = HashSet::new();
    let mut new = B::new();
    for [v, t, m, f] in rows {
        if !done.insert((v.clone(), t.clone())) {
            continue;
        }
        let k = &t[t.iter().position(|&c| c == b':').map_or(0, |i| i + 1)..];
        let Some(wk) = w.get(k).filter(|x| !x.is_empty()) else { continue };
        if let Some(o) = old.get(&(v.clone(), t.clone())) {
            let of: Vec<&[u8]> = o.split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|x| !x.is_empty()).collect();
            if (m == b"=" && of.first().copied() == Some(wk.as_slice())) || (m != b"=" && of.get(2).copied().unwrap_or(b"") == m.as_slice()) {
                new.extend_from_slice(&cat(&[&v, b"\t", &t, b"\t", o, b"\n"]));
                continue;
            }
        }
        let at = mt.get(&f).copied().filter(|_| first).unwrap_or(now);
        new.extend_from_slice(&cat(&[&v, b"\t", &t, b"\t", wk, b" ", at.to_string().as_bytes(), b" ", &m, b"\n"]));
    }
    let mut out = B::new();
    for l in records(&st) {
        let f0 = &l[..l.iter().position(|&c| c == b'\t').unwrap_or(l.len())];
        if !ver_row(f0) {
            out.extend_from_slice(&cat(&[l, b"\n"]));
        }
    }
    out.extend_from_slice(&new);
    for l in records(&st) {
        if skip.contains(&l[..l.iter().position(|&c| c == b'\t').unwrap_or(l.len())]) {
            out.extend_from_slice(&cat(&[l, b"\n"]));
        }
    }
    if !crate::items::State(stf.clone()).put(&out) {
        crate::sync_files::stop(&cat(&["沒辦法寫 ".as_bytes(), &crate::sh::pb(&stf)])); // (bash: mktemp || die)
    }
    Ok(())
}

/// a temporary folder ver_record cannot make: nothing recorded, as bash's mktemp -d || return 0
const NO_TMP: &str = "no-tmp";
/// kit-rs ver-record : 0 done; 3: bash's (nothing written)
pub fn main() -> i32 {
    match record() {
        Ok(()) | Err(NO_TMP) => 0,
        Err(c) => crate::task_w::fallback(c),
    }
}
