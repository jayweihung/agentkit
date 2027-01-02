//! kit tab show ID --json, kit agents --json, kit agent NAME add|rm|delete (#291): the bytes, files and exit codes of unix/kit's
//! cmd_tab show, cmd_agents, cmd_agent and agent_delete (kit agents, kit agent: their bash went, #357; a source or kit.yaml it
//! cannot read is said, exit 1).

use crate::check::{is_file, real_dir, yaml, Ck};
use crate::llm::{does, Llm};
use crate::sh::{self, json_s, lines, put, B};
use std::path::{Path, PathBuf};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    sh::p(b)
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn tab_null(s: &[u8]) -> B {
    if s.is_empty() {
        b"null".to_vec()
    } else {
        json_s(s)
    }
}
/// the stop of a command: "kit: M" on stderr (and, --json, its error on stdout), exit 1
pub(crate) fn die(json: bool, code: &str, m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        put(false, &cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
    }
    1
}

/// fm_of FILE : yaml.awk's frontmatter lines, and whether it read them all (its exit 0)
pub(crate) fn fm_of(f: &[u8]) -> (Vec<B>, bool) {
    match crate::nf::read(bp(f)) {
        Ok(d) => {
            let (l, e) = yaml(f, &d, true);
            (l, e.is_none())
        }
        Err(_) => (Vec::new(), false),
    }
}
/// fm_val FM KEY : KEY's values
pub(crate) fn fm_val(fm: &[B], k: &[u8]) -> Vec<B> {
    let (a, b) = (cat(&[k, b"\t"]), cat(&[k, b"[]\t"]));
    fm.iter().filter_map(|l| if l.starts_with(&a) { Some(l[a.len()..].to_vec()) } else if l.starts_with(&b) { Some(l[b.len()..].to_vec()) } else { None }).collect()
}
/// json_arr : ["a", "b"] of the values not empty
fn json_arr(v: &[B]) -> B {
    let x: Vec<B> = v.iter().filter(|x| !x.is_empty()).map(|x| json_s(x)).collect();
    cat(&[b"[", &x.join(&b", "[..]), b"]"])
}

/// the folder a tab ran in, kit's own for it (dir_root: the nearest at or above it with .agentkit, not / or home), empty: none; None: DIR is not a whole path
pub(crate) fn tab_folder(dir: &[u8]) -> Option<B> {
    if cfg!(windows) {
        return Some(tab_folder_win(dir));
    }
    if dir.is_empty() {
        return Some(B::new());
    }
    if !dir.starts_with(b"/") {
        return None; // (a relative one: tab.tsv written wrong)
    }
    let Some(d) = real_dir(dir) else { return Some(B::new()) };
    let home = env("HOME");
    let h = real_dir(&home).unwrap_or(home);
    let d0 = d.clone();
    let mut a = d;
    while a != b"/" && a != h {
        if is_file(&cat(&[&a, b"/.agentkit"])) {
            return Some(a);
        }
        a = match a.iter().rposition(|&c| c == b'/') {
            Some(0) => b"/".to_vec(),
            Some(i) => a[..i].to_vec(),
            None => break,
        };
    }
    // (the folder itself home or /: dir_root gives it, tab_folder looks there)
    Some(if is_file(&cat(&[&d0, b"/.agentkit"])) { d0 } else { B::new() })
}
/// (Windows) kit.ps1's Tab-Folder: none, or not a folder: no folder's own; Dir-Root: the nearest one with .agentkit up to the
/// drive's root or home, else the folder itself if it has one
fn tab_folder_win(dir: &[u8]) -> B {
    if dir.is_empty() || !bp(dir).is_dir() {
        return B::new();
    }
    let d = real_dir(dir).unwrap_or_else(|| dir.to_vec());
    let home = env("HOME");
    let h = real_dir(&home).unwrap_or(home);
    let mut a = bp(&d);
    while let Some(p) = a.parent().filter(|p| !p.as_os_str().is_empty() && sh::pb(&a) != h).map(|p| p.to_path_buf()) {
        if a.join(".agentkit").is_file() {
            return sh::pb(&a);
        }
        a = p;
    }
    if is_file(&cat(&[&d, b"/.agentkit"])) { d } else { B::new() }
}
/// dir_lines DIR : its .agentkit's (not:)kind:name lines, each once
fn dir_lines(d: &[u8], marks: bool) -> Vec<B> {
    let Ok(x) = crate::nf::read(bp(&cat(&[d, b"/.agentkit"]))) else { return Vec::new() };
    let mut v: Vec<B> = Vec::new();
    for l in lines(&x) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let r = if marks { l } else { l.strip_prefix(b"not:").unwrap_or(l) };
        let kinds: &[&[u8]] = if marks { &[b"agent:", b"tool:"] } else { &[b"rule:", b"skill:", b"mcp:", b"plugin:"] };
        let ok = kinds.iter().any(|k| r.starts_with(k) && r.len() > k.len() && !r[k.len()..].contains(&b' '));
        if ok && (marks || !v.contains(&l.to_vec())) {
            v.push(l.to_vec());
        }
    }
    v
}
/// cksum's first number of S (placed_copy's name)
fn placed_copy(conf: &Path, d: &[u8]) -> PathBuf {
    conf.join("placed").join(format!("{}.md", crate::list::cksum(d).0))
}
/// dir_items DIR : what the folder has: the placed agent's (less the ones you took out), then what you added; None: a source line kit cannot read
pub(crate) fn dir_items(ck: &mut Ck, conf: &Path, d: &[u8]) -> Option<Vec<B>> {
    let dl = dir_lines(d, false);
    let nots: Vec<B> = dl.iter().filter_map(|l| l.strip_prefix(b"not:").map(|x| x.to_vec())).collect();
    let own: Vec<B> = dl.iter().filter(|l| !l.starts_with(b"not:")).cloned().collect();
    let mut v: Vec<B> = Vec::new();
    // placed_file: the agent kit place put there (its file, else kit's copy)
    let ag = dir_lines(d, true).into_iter().find_map(|l| l.strip_prefix(b"agent:").map(|x| x.to_vec()));
    if let Some(a) = ag {
        let mut f = ck.find_item(b"agent", &a).ok()?.filter(|f| fm_of(f).1);
        if f.is_none() {
            let c = placed_copy(conf, d);
            f = c.is_file().then(|| sh::pb(&c));
        }
        if let Some(f) = f {
            let fm = fm_of(&f).0;
            for (k, key) in [(&b"rule"[..], &b"rules"[..]), (b"skill", b"skills"), (b"mcp", b"mcp"), (b"plugin", b"plugins")] {
                for x in fm_val(&fm, key) {
                    for n in x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()) {
                        if ck.find_item(k, n).ok()?.is_some() {
                            let i = cat(&[k, b":", n]);
                            if !nots.contains(&i) {
                                v.push(i);
                            }
                        }
                    }
                }
            }
        }
    }
    v.extend(own);
    let mut o: Vec<B> = Vec::new();
    for x in v {
        if !x.iter().all(|c| matches!(c, b' ' | b'\t')) && !o.contains(&x) {
            o.push(x);
        }
    }
    Some(o)
}
/// tab_kinds : kind:name lines (one : only) as JSON objects, not escaped (as bash's)
fn tab_kinds(v: &[B]) -> B {
    let mut o = B::new();
    for l in v {
        let f: Vec<&[u8]> = l.split(|&c| c == b':').collect();
        if f.len() == 2 {
            o.extend_from_slice(&cat(&[if o.is_empty() { b"" } else { b", " }, b"{\"kind\": \"", f[0], b"\", \"name\": \"", f[1], b"\"}"]));
        }
    }
    o
}
/// IFS=TAB read -r A B C (runs of tabs one, none at the ends)
fn read3(l: &[u8]) -> [B; 3] {
    let mut o: [B; 3] = Default::default();
    let mut s = &l[l.iter().take_while(|&&c| c == b'\t').count()..];
    for (k, x) in o.iter_mut().enumerate() {
        if k == 2 {
            let e = s.len() - s.iter().rev().take_while(|&&c| c == b'\t').count();
            *x = s[..e].to_vec();
            break;
        }
        let e = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        *x = s[..e].to_vec();
        s = &s[e..];
        s = &s[s.iter().take_while(|&&c| c == b'\t').count()..];
    }
    o
}

pub(crate) const TUSE: &str = "用法：kit tab list [--json] | kit tab show <分頁> [--json] | kit tab bind <agent> [--tab <分頁>] | kit tab resume <分頁> [--json] | kit tab rm <分頁>... | kit tab keep [<分頁>...]";
const NOT_INIT: &str = "還沒設定：先打  kit init <網址或資料夾>";

/// tab_ok ID : its message when not a tab id (letters, digits, . _ -, 1 to 64, not first . or -)
pub(crate) fn tab_bad(x: &[u8]) -> Option<B> {
    if x.is_empty() || x[0] == b'.' || x[0] == b'-' || !x.iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)) {
        return Some(cat(&["分頁名稱只能有英文字母、數字、. _ -（不能用 . 或 - 開頭）：".as_bytes(), x]));
    }
    (x.len() > 64).then(|| cat(&["分頁名稱太長（最多 64 個字）：".as_bytes(), x]))
}
/// tab_get TABDIR KEY : its first KEY line's value
fn tget(d: &[u8], key: &[u8]) -> B {
    lines(d)
        .find_map(|l| {
            let mut f = l.split(|&c| c == b'\t');
            (f.next() == Some(key)).then(|| f.next().unwrap_or(b"").to_vec())
        })
        .unwrap_or_default()
}
/// tab_alive : its pid= runs (kill -0); Windows: kit.ps1's Tab-Alive, a pid given to another process since is not the tab's
/// tool (its start= differs; not known: taken as running, kit tab keep does not take it away)
pub(crate) fn tab_alive(d: &[u8]) -> bool {
    let p = tget(d, b"pid");
    if cfg!(windows) {
        if p.is_empty() || !p.iter().all(u8::is_ascii_digit) || !crate::pending::alive(&p) {
            return false;
        }
        let (s, n) = (tget(d, b"start"), sh::proc_start(&p));
        return s.is_empty() || n.is_empty() || n == s;
    }
    let live = p == b"0" || crate::pending::alive(&p);
    #[cfg(target_os = "macos")]
    let live = crate::ps_mac::tab_live(&p, live);
    live
}
fn say(json: bool, m: &[u8]) {
    if env("QUIET").is_empty() {
        put(json, &cat(&[m, b"\n"]));
    }
}

/// kit tab show|rm|keep|SUB ARGS (cmd_tab, but list, bind, resume): its exit code
pub fn tab_main(sub: &[u8], a: &[B]) -> i32 {
    let mut json = false;
    let mut ids: Vec<&B> = Vec::new();
    for x in a {
        if x == b"--json" {
            json = true;
        } else if x.starts_with(b"-") {
            return die(false, "usage", TUSE.as_bytes());
        } else if let Some(m) = tab_bad(x) {
            return die(false, "usage", &m);
        } else {
            ids.push(x);
        }
    }
    sh::json_out(json);
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return die(json, "not_init", NOT_INIT.as_bytes());
    }
    let tabs = k.conf.join("tabs");
    let sh0 = sh::Sh::new(k.conf.clone());
    match sub {
        b"show" => {}
        b"rm" => {
            if ids.is_empty() {
                return die(json, "usage", TUSE.as_bytes());
            }
            let mut n = 0;
            for id in ids {
                let t = tabs.join(bp(id));
                let d = crate::nf::read(t.join("tab.tsv"));
                if t.is_dir() && crate::nf::remove_dir_all(&t).is_ok() {
                    d.iter().for_each(|d| sh0.tab_was(id, d));
                    crate::run::untrust_cell(id);
                    crate::swap::closed(&sh0, id);
                    crate::sync_dirs::close_trust(t.as_os_str().as_encoded_bytes()); // (#601) what kit open's open_trust gave it
                    n += 1;
                }
            }
            say(json, format!("kit：清掉 {n} 個分頁").as_bytes());
            return 0;
        }
        b"keep" => {
            // every other tab whose tool no longer runs goes
            let mut v: Vec<B> = crate::nf::read_dir(&tabs).map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| !x.starts_with(b".")).collect()).unwrap_or_default();
            v.sort();
            let mut n = 0;
            for id in v {
                let t = tabs.join(bp(&id));
                let d = crate::nf::read(t.join("tab.tsv"));
                if !t.is_dir() || ids.iter().any(|x| **x == id) || d.as_ref().is_ok_and(|d| tab_alive(d)) {
                    continue;
                }
                if crate::nf::remove_dir_all(&t).is_ok() {
                    d.iter().for_each(|d| sh0.tab_was(&id, d));
                    crate::run::untrust_cell(&id);
                    crate::swap::closed(&sh0, &id);
                    crate::sync_dirs::close_trust(t.as_os_str().as_encoded_bytes());
                    n += 1;
                }
            }
            say(json, format!("kit：清掉 {n} 個分頁").as_bytes());
            return 0;
        }
        _ => return die(json, "usage", TUSE.as_bytes()),
    }
    if ids.len() != 1 {
        return die(json, "usage", TUSE.as_bytes());
    }
    // (#386: one that ended: the tab its agent runs in now, whose "tab" says which: CI's notices ask so)
    let id = &sh0.now_tab(ids[0]);
    let td = tabs.join(bp(id));
    let Ok(d) = crate::nf::read(td.join("tab.tsv")) else {
        if td.join("tab.tsv").is_file() {
            return die(json, "error", &cat(&["讀不到 ".as_bytes(), &sh::pb(&td.join("tab.tsv"))]));
        }
        return die(json, "no_tab", &cat(&["沒有分頁 ".as_bytes(), id, "（kit open --tab 開過、還沒清掉的才有）".as_bytes()]));
    };
    let get = |key: &[u8]| tget(&d, key);
    let (ver, api) = crate::tabs::version_api();
    let mut ck = Ck::from_env();
    let bad = |ck: &Ck| die(json, "bad_yaml", &cat(&[&ck.bad(), "（這次什麼都沒改）".as_bytes()]));
    let Ok(acct) = ck.wanted() else { return bad(&ck) };
    let dir = get(b"dir");
    let Some(fo) = tab_folder(&dir) else {
        return die(json, "error", &cat(&["分頁 ".as_bytes(), id, " 記的資料夾不是完整路徑：".as_bytes(), &dir, "（tab.tsv 寫壞了？）".as_bytes()]));
    };
    let fi = if fo.is_empty() { Vec::new() } else {
        match dir_items(&mut ck, &k.conf, &fo) {
            Some(v) => v,
            None => return bad(&ck),
        }
    };
    put(true, &std::mem::take(&mut ck.err)); // (a source's yaml error: said, the rest shown)
    let (tool, ag) = (get(b"tool"), get(b"agent"));
    let items: Vec<[B; 3]> = lines(&d)
        .filter_map(|l| {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            (f[0] == b"item").then(|| read3(&cat(&[f.get(1).copied().unwrap_or(b""), b"\t", f.get(2).copied().unwrap_or(b""), b"\t", f.get(3).copied().unwrap_or(b"")])))
        })
        .filter(|x| !x[0].is_empty())
        .collect();
    let below = |kd: &[u8], nm: &[u8]| -> &'static [u8] {
        let kn = cat(&[kd, b":", nm]);
        if acct.contains(&kn) { b"account" } else if fi.contains(&kn) { b"folder" } else { b"" }
    };
    if !json {
        let mut o = B::new();
        let q = !env("QUIET").is_empty();
        let mut sy = |m: B| if !q { o.extend_from_slice(&cat(&[&m, b"\n"])) };
        sy(cat(&["分頁 ".as_bytes(), id, "：".as_bytes(), &tool, &if ag.is_empty() { B::new() } else { cat(&["，從 agent ".as_bytes(), &ag, " 開".as_bytes()]) }, "，在 ".as_bytes(), &dir]));
        sy("這個分頁的（只有它有，分頁關掉就清掉）：".as_bytes().to_vec());
        for [kd, nm, from] in &items {
            let b = below(kd, nm);
            sy(cat(&[b"  ", kd, b" ", nm, &if from == b"agent" { cat(&["（".as_bytes(), &ag, " 帶的）".as_bytes()]) } else { B::new() }, if b.is_empty() { b"" } else { "（下面一層也有，開的時候不帶）".as_bytes() }]));
        }
        let lst = |o: &mut B, v: &[B]| for x in v.iter().filter(|x| !x.iter().all(|c| matches!(c, b' ' | b'\t'))) { o.extend_from_slice(&cat(&[b"  ", x, b"\n"])) };
        if !fo.is_empty() {
            if !q {
                o.extend_from_slice(&cat(&[&fo, " 的（kit add --dir 改）：\n".as_bytes()]));
            }
            lst(&mut o, &fi);
        }
        if !q {
            o.extend_from_slice("整個帳號的（kit add 改）：\n".as_bytes());
        }
        lst(&mut o, &acct);
        put(false, &o);
        return 0;
    }
    let mut out = B::new();
    for [kd, nm, from] in &items {
        let restart = !(kd == b"skill" && does(&tool, Llm::reads_new_skills));
        if !out.is_empty() {
            out.push(b',');
        }
        out.extend_from_slice(&cat(&[b"\n  {\"kind\": ", &json_s(kd), b", \"name\": ", &json_s(nm), b", \"from\": ", &json_s(from), b", \"below\": ", &tab_null(below(kd, nm)), b", \"restart\": ", if restart { &b"true"[..] } else { &b"false"[..] }, b"}"]));
    }
    let made = get(b"made");
    let live = tab_alive(&d);
    let o = cat(&[
        b"{\"kit\": ", &json_s(&ver), b", \"api\": ", &json_s(&api), b", \"tab\": ", &json_s(id), b", \"tool\": ", &tab_null(&tool), b", \"agent\": ", &tab_null(&ag),
        b", \"dir\": ", &tab_null(&dir), b", \"made\": ", if made.is_empty() { b"0" } else { &made }, b", \"live\": ", if live { &b"true"[..] } else { &b"false"[..] }, b",\n \"items\": [", &out,
        if out.is_empty() { b"" } else { b"\n " }, b"],\n \"folder\": {\"dir\": ", &tab_null(&fo), b", \"items\": [", &tab_kinds(&fi), b"]},\n \"account\": [", &tab_kinds(&acct), b"]}\n",
    ]);
    put(false, &o);
    0
}

/// claude_session PID DIR's id: what the status line kept, ~/.claude/sessions/<pid>.json, the daemon's roster, else the newest
/// transcript of its folder changed since it started; None: none (or not a valid id)
pub(crate) fn claude_sid(conf: &Path, pid: i64, dir: &[u8]) -> Option<B> {
    let cd = crate::hooks::claude_dir();
    let (mut sid, mut cwd) = (B::new(), B::new());
    if let Some(j) = crate::hooks::claude_record_in(conf, pid.to_string().as_bytes()).and_then(|f| crate::nf::read(f).ok()) {
        sid = crate::hooks::str_of(b"session", &j);
        cwd = crate::hooks::unjs(&crate::hooks::str_of(b"cwd", &j));
    }
    if sid.is_empty() {
        if let Ok(j) = crate::nf::read(cd.join(format!("sessions/{pid}.json"))) {
            sid = crate::hooks::str_of(b"sessionId", &j);
            cwd = crate::hooks::unjs(&crate::hooks::str_of(b"cwd", &j));
        }
    }
    if sid.is_empty() {
        if let Ok(j) = crate::nf::read(cd.join("daemon/roster.json")) {
            let mut w: std::collections::BTreeMap<B, [B; 4]> = std::collections::BTreeMap::new();
            for (k, v) in sh::leaves(&j) {
                if k.len() == 3 && k[0] == b"workers" {
                    let i = match k[2].as_slice() { b"pid" => 0, b"replPid" => 1, b"sessionId" => 2, b"cwd" => 3, _ => continue };
                    w.entry(k[1].clone()).or_default()[i] = v.into_iter().filter(|&c| c != b'"').collect();
                }
            }
            let ps = pid.to_string().into_bytes();
            let hits: Vec<&[B; 4]> = w.values().filter(|x| x[0] == ps || x[1] == ps).collect();
            if let Some(x) = hits.first() {
                sid = x[2].clone();
                cwd = crate::hooks::unjs(&x[3]);
            }
        }
    }
    if cwd.is_empty() {
        cwd = dir.to_vec();
    }
    if sid.is_empty() && !cwd.is_empty() {
        let name: B = cwd.iter().map(|&c| if c.is_ascii_alphanumeric() { c } else { b'-' }).collect();
        let d = cd.join("projects").join(bp(&name));
        let e = sh::cmd_out("ps", &["-o", "etime=", "-p", &pid.to_string()]).unwrap_or_default();
        let e: B = e.into_iter().filter(|c| !c.is_ascii_whitespace()).collect();
        if d.is_dir() && !e.is_empty() {
            let p: Vec<i64> = e.split(|&c| c == b'-' || c == b':').map(|x| sh::s(x).parse().unwrap_or(0)).collect();
            let secs = match p.len() { 4 => p[0] * 86400 + p[1] * 3600 + p[2] * 60 + p[3], 3 => p[0] * 3600 + p[1] * 60 + p[2], 2 => p[0] * 60 + p[1], _ => 0 };
            let mins = secs / 60 + 2;
            let mut best: Option<(std::time::SystemTime, B)> = None;
            for x in crate::nf::read_dir(&d).into_iter().flatten().flatten() {
                let nm = x.file_name().into_encoded_bytes();
                let Ok(m) = x.metadata() else { continue };
                let Ok(t) = m.modified() else { continue };
                if !nm.ends_with(b".jsonl") || t.elapsed().map_or(0, |a| a.as_secs() as i64) >= mins * 60 {
                    continue;
                }
                if best.as_ref().is_none_or(|b| t > b.0 || (t == b.0 && nm < b.1)) {
                    best = Some((t, nm));
                }
            }
            if let Some((_, nm)) = best {
                sid = nm[..nm.len() - 6].to_vec();
            }
        }
    }
    (!sid.is_empty() && sid.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')).then_some(sid)
}

/// cp -Rn SRC/. DST/ : what DST does not have yet (its own kept). LINKS: a link in it made again there; not: files and folders
/// alone, none through a link of DST's either
fn copy_n(src: &Path, dst: &Path, links: bool) {
    for e in crate::nf::read_dir(src).into_iter().flatten().flatten() {
        let (s, d) = (e.path(), dst.join(e.file_name()));
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !d.exists() && crate::nf::create_dir(&d).is_err() {
                continue;
            }
            if if links { d.is_dir() } else { std::fs::symlink_metadata(&d).is_ok_and(|m| m.is_dir()) } {
                copy_n(&s, &d, links);
            }
        } else if !links && !ft.is_file() {
        } else if std::fs::symlink_metadata(&d).is_err() {
            #[cfg(unix)]
            if ft.is_symlink() {
                if let Ok(t) = std::fs::read_link(&s) {
                    let _ = std::os::unix::fs::symlink(t, &d);
                }
                continue;
            }
            let _ = crate::nf::copy(&s, &d);
        }
    }
}

/// where the cells of role AG keep their memory
pub(crate) fn memory_of(conf: &Path, ag: &[u8]) -> PathBuf {
    conf.join("memory").join(bp(ag))
}
/// (#476) the roles whose names approval lists match (setup-install, app-ci): /etc/qt-roles' second field of each line not a
/// comment (and KIT_QT_ROLES's file, more of them: tests), and always server-root, reviewer, security: the agent files are in a
/// shared repo, a machine without qt-roles (the Mac) renaming one would rename it for home too
pub(crate) fn locked_roles() -> Vec<B> {
    let mut v: Vec<B> = [&b"server-root"[..], b"reviewer", b"security"].iter().map(|x| x.to_vec()).collect();
    for f in [b"/etc/qt-roles".to_vec(), env("KIT_QT_ROLES")] {
        if f.is_empty() {
            continue;
        }
        for l in lines(&crate::nf::read(bp(&f)).unwrap_or_default()) {
            let mut w = l.split(|c| c.is_ascii_whitespace()).filter(|x| !x.is_empty());
            if let (Some(a), Some(b)) = (w.next(), w.next()) {
                if !a.starts_with(b"#") {
                    v.push(b.to_vec());
                }
            }
        }
    }
    v
}
/// every file under A is under B too, the same bytes (a link: the same target): only then is A safe to drop (copy_n keeps B's
/// own where both have one, t1h on 4bb21d39: a same-named file with other contents would be lost)
fn covered(a: &Path, b: &Path) -> bool {
    let Ok(rd) = crate::nf::read_dir(a) else { return false };
    rd.flatten().all(|e| {
        let (s, d) = (e.path(), b.join(e.file_name()));
        match e.file_type() {
            Ok(t) if t.is_dir() => covered(&s, &d),
            Ok(t) if t.is_symlink() => std::fs::read_link(&s).ok().is_some_and(|x| std::fs::read_link(&d).ok() == Some(x)),
            Ok(_) => std::fs::symlink_metadata(&d).is_ok_and(|m| m.is_file()) && crate::nf::read(&s).ok().is_some_and(|x| crate::nf::read(&d).ok() == Some(x)),
            Err(_) => false,
        }
    })
}
/// (#476) the sources' agents renamed (an agents/<new>.md with was: [old, …]) followed on this machine: each tab bound to an old
/// name bound to the new; memory/<old> moved to memory/<new> (merged when that is there: the new one's files win, the old gone
/// once all are in), a tab's memory line on it pointed at the new. Again: nothing to do. Each tab moved: (tab, old, new)
pub(crate) fn follow_was(conf: &Path) -> Vec<(B, B, B)> {
    let mut ck = Ck::from_env();
    let (mut map, mut have): (Vec<(B, B)>, Vec<B>) = (Vec::new(), Vec::new());
    for d in ck.src_dirs().unwrap_or_default() {
        for f in crate::check::glob(&d, "agents", ".md", "") {
            let to = f.rsplit(|&c| c == b'/').next().and_then(|x| x.strip_suffix(b".md")).unwrap_or(b"").to_vec();
            let (fm, ok) = fm_of(&f);
            have.push(to.clone());
            if !ok || !sh::valid_name(&to) {
                continue;
            }
            for w in fm_val(&fm, b"was") {
                // (the first source with an old name has it, as find_item)
                if sh::valid_name(&w) && w != to && !map.iter().any(|x| x.0 == w) {
                    map.push((w, to.clone()));
                }
            }
        }
    }
    map.retain(|x| !have.contains(&x.0)); // (an agent made again under an old name keeps its tabs)
    let locked = locked_roles();
    map.retain(|(o, n)| {
        let l = locked.contains(o) || locked.contains(n);
        if l {
            put(true, &cat(&["kit: agent ".as_bytes(), n, " 寫了 was: ".as_bytes(), o, "，但這是核准清單認的角色名（/etc/qt-roles）：這台綁 ".as_bytes(), o, " 的格和記憶不搬\n".as_bytes()]));
        }
        !l
    });
    let mut moved = Vec::new();
    if map.is_empty() {
        return moved;
    }
    let mem = conf.join("memory");
    for (o, n) in &map {
        let (mo, mn) = (mem.join(bp(o)), mem.join(bp(n)));
        if !mo.is_dir() {
            continue;
        }
        if !mn.exists() && crate::nf::rename(&mo, &mn).is_ok() {
            continue;
        }
        if mn.is_dir() {
            copy_n(&mo, &mn, true);
            if covered(&mo, &mn) {
                let _ = crate::nf::remove_dir_all(&mo);
            } else {
                put(true, &cat(&["kit: 記憶 ".as_bytes(), &sh::pb(&mo), " 有跟 ".as_bytes(), &sh::pb(&mn), " 同名、內容不同的檔：新的留著，舊資料夾也留著沒刪，自己看過再合\n".as_bytes()]));
            }
        }
    }
    let sh0 = sh::Sh::new(conf.to_path_buf());
    let Ok(rd) = crate::nf::read_dir(conf.join("tabs")) else { return moved };
    for e in rd.flatten() {
        let id = e.file_name().into_encoded_bytes();
        let Ok(d) = crate::nf::read(e.path().join("tab.tsv")) else { continue };
        let (ag, m) = (tget(&d, b"agent"), tget(&d, b"memory"));
        for (o, n) in &map {
            if m == sh::pb(&mem.join(bp(o))) {
                sh0.tab_set(&id, b"memory", &sh::pb(&mem.join(bp(n))));
            }
            if ag == *o && sh0.tab_set(&id, b"agent", n) {
                moved.push((id.clone(), o.clone(), n.clone()));
            }
        }
    }
    // (#150) a tab that ended on an old name (tabs/.was): its agent's tab now takes what is still sent to it (Sh::moves)
    let wf = conf.join("tabs/.was");
    if let Ok(d) = crate::nf::read(&wf) {
        let o: B = lines(&d)
            .flat_map(|l| match l.iter().position(|&c| c == b'\t') {
                Some(i) => sh::cat(&[&l[..=i], map.iter().find(|x| x.0 == l[i + 1..]).map_or(&l[i + 1..], |x| &x.1[..]), b"\n"]),
                None => sh::cat(&[l, b"\n"]),
            })
            .collect();
        if o != d {
            let _ = crate::nf::write(&wf, o);
        }
    }
    moved
}

/// kit tab bind AGENT [--tab ID] : its exit code
pub fn tab_bind_main(a: &[B]) -> i32 {
    let use_ = "用法：kit tab bind <agent> [--tab <分頁>]".as_bytes();
    let Some(ag) = a.first() else { return die(false, "usage", use_) };
    let mut id = env("KIT_TAB");
    if id.is_empty() {
        id = env("HC_TERMINAL_ID");
    }
    match a.get(1).map(|x| x.as_slice()) {
        Some(b"--tab") => {
            if a.len() != 3 {
                return die(false, "usage", use_);
            }
            id = a[2].clone();
        }
        None | Some(b"") => {}
        _ => return die(false, "usage", use_),
    }
    if id.is_empty() {
        return die(false, "no_tab", "不知道是哪一格：在 Herdr 的格子裡跑，或用 --tab 指定".as_bytes());
    }
    if let Some(m) = tab_bad(&id) {
        return die(false, "usage", &m);
    }
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return die(false, "not_init", NOT_INIT.as_bytes());
    }
    let mut ck = Ck::from_env();
    let found = if sh::valid_name(ag) {
        match ck.find_item(b"agent", ag) {
            Ok(f) => f.is_some(),
            Err(_) => return die(false, "bad_yaml", &cat(&[&ck.bad(), "（這次什麼都沒改）".as_bytes()])),
        }
    } else {
        false
    };
    if !ck.err.is_empty() {
        return die(false, "bad_yaml", &cat(&[&ck.bad(), "（這次什麼都沒改）".as_bytes()]));
    }
    if !found {
        return die(false, "no_agent", &cat(&["找不到 agent ".as_bytes(), ag, "（打 kit agents 看有哪些）".as_bytes()]));
    }
    // the agent above this kit, its folder, its Claude conversation (worked out first: bash's own way, nothing written yet)
    let mut sets: Vec<(&[u8], B)> = Vec::new();
    if let Some((pid, tool)) = sh::agent_pid(crate::hooks::kit_pid()) {
        let cwd = sh::proc_cwd(pid.to_string().as_bytes());
        sets.push((b"tool", tool.as_bytes().to_vec()));
        sets.push((b"pid", pid.to_string().into_bytes()));
        sets.push((b"dir", cwd.clone()));
        if does(tool.as_bytes(), Llm::session_kept) {
            if let Some(x) = claude_sid(&k.conf, pid, &cwd) {
                sets.push((b"session", x));
            }
        }
    }
    if let Some((k, v)) = sets.iter().find(|(_, v)| v.contains(&b'\n')) {
        return die(false, "error", &cat(&["這個 agent 的 ".as_bytes(), k, " 有換行：".as_bytes(), &sh::esc(v), "；tab.tsv 一行記一個值，記不進去：換個沒有換行的資料夾再開（這次什麼都沒改）".as_bytes()]));
    }
    let sh0 = sh::Sh::new(k.conf.clone());
    let t = sh0.tab_dir(&id);
    if crate::nf::create_dir_all(&t).is_err() {
        return die(false, "error", &cat(&["沒辦法建立 ".as_bytes(), &sh::pb(&t)]));
    }
    if !t.join("tab.tsv").is_file() {
        let _ = crate::nf::write(t.join("tab.tsv"), format!("agent\t\nmade\t{}\n", sh0.now()));
    }
    // (moved: how many times the tab went from one agent to another, or from one nobody can read. What is in its own memory folder
    // by then is none of the new one's, in this bind or any later: swap.rs memory, sync.rs standing)
    let mut moved = sh0.tab_get(&id, b"moved");
    if !crate::swap::role_now(&sh0, &id).is_ok_and(|w| w.is_empty() || w == *ag) {
        moved = (sh::n10(&moved) + 1).to_string().into_bytes();
        if !sh0.tab_set(&id, b"moved", &moved) {
            return die(false, "error", &cat(&["寫不進 ".as_bytes(), &sh::pb(&t.join("tab.tsv")), "（這次什麼都沒改）".as_bytes()]));
        }
    }
    let m = memory_of(&k.conf, ag);
    if crate::nf::create_dir_all(&m).is_err() {
        return die(false, "error", &cat(&["沒辦法建立 ".as_bytes(), &sh::pb(&m)]));
    }
    // the tab's memory joins the agent's: the agent's own files win, the tab keeps its copy. Not what it learnt as another agent
    if moved.is_empty() && std::fs::symlink_metadata(t.join("memory")).is_ok_and(|x| x.is_dir()) {
        copy_n(&t.join("memory"), &m, false);
    }
    // (the agent last: all that reads where its memory is goes by it, and one cut off here is still the last agent's)
    for (key, v) in sets.iter().map(|(k, v)| (*k, v.clone())).chain([(&b"memory"[..], sh::pb(&m)), (b"agent", ag.to_vec())]) {
        if !sh0.tab_set(&id, key, &v) {
            return die(false, "error", &cat(&["寫不進 ".as_bytes(), &sh::pb(&t.join("tab.tsv")), "：還沒換成 ".as_bytes(), ag, "，再跑一次".as_bytes()]));
        }
    }
    // (#485) the agent's rules, skills, MCP and plugins into the tab, as kit open gives them (a tab bound later had none)
    let ch = crate::run::follow_roles(&k.conf).into_iter().find(|(t, _)| *t == id).map(|x| x.1).unwrap_or_default();
    say(false, &cat(&["kit：分頁 ".as_bytes(), &id, " 現在是 ".as_bytes(), ag, "：進度和要你同意的事記在 ".as_bytes(), ag, " 下，重開也還在；這格的 Claude 下次開起來用 ".as_bytes(), ag, " 的記憶".as_bytes()]));
    if !ch.is_empty() {
        say(false, &cat(&["kit：照 ".as_bytes(), ag, " 放進這格：".as_bytes(), &ch, "（要重開才讀得到的，Kit 面板等它停下來會重開）".as_bytes()]));
    }
    0
}

/// kit tab resume TAB [--json] : its exit code
/// (#348 action 2) how far apart two resumes may be and still be in a row
const RESUME_ROW: i64 = 1800;
/// resume-fail's count, 0 when its last typing is RESUME_ROW seconds old (or the line is not "<n>\t<epoch>")
fn resume_count(f: &[u8], now: i64) -> i64 {
    let mut it = f.trim_ascii().split(|&c| c == b'\t');
    let (c, at) = (it.next().unwrap_or(b""), it.next().unwrap_or(b""));
    if c.is_empty() || at.is_empty() || !c.iter().all(u8::is_ascii_digit) || !at.iter().all(u8::is_ascii_digit) || now - sh::n10(at) >= RESUME_ROW {
        return 0;
    }
    sh::n10(c)
}
/// (#348 action 2) the patrol: each tab with a resume-fail whose agent runs again (live) counts from 0 (the file gone)
#[cfg_attr(not(unix), allow(dead_code))] // (the patrol is unix's)
pub(crate) fn resume_fail_clear(sh0: &crate::sh::Sh) {
    let Ok(rd) = crate::nf::read_dir(sh0.conf.join("tabs")) else { return };
    for e in rd.flatten() {
        let f = e.path().join("resume-fail");
        let id = e.file_name();
        let Some(id) = id.to_str() else { continue };
        if f.is_file() && crate::office::tab_states(&[id]).ends_with(b"\tlive\n") {
            let _ = crate::nf::remove_file(&f);
        }
    }
}
pub fn tab_resume_main(a: &[B]) -> i32 {
    let use_ = "用法：kit tab resume <分頁> [--claude] [--json]".as_bytes();
    let (mut json, mut claude, mut id) = (false, false, None::<&B>);
    for x in a {
        if x == b"--json" {
            json = true;
        } else if x == b"--claude" {
            claude = true; // (#1430) one that ran Codex since: back to the Claude conversation it had
        } else if x.starts_with(b"-") || id.is_some() {
            return die(false, "usage", use_);
        } else {
            id = Some(x);
        }
    }
    let Some(id) = id else { return die(false, "usage", use_) };
    sh::json_out(json);
    if sh::far_tab(id) {
        let i = id.iter().position(|&c| c == b'/').unwrap_or(0);
        return die(json, "usage", &cat(&["kit tab resume 只接這台的分頁：到那台跑（hc exec --on ".as_bytes(), &id[..i], " -- kit tab resume ".as_bytes(), &id[i + 1..], "）".as_bytes()]));
    }
    if let Some(m) = tab_bad(id) {
        return die(json, "usage", &m);
    }
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return die(json, "not_init", NOT_INIT.as_bytes());
    }
    let sh0 = sh::Sh::new(k.conf.clone());
    let t = sh0.tab_dir(id);
    let d = crate::nf::read(t.join("tab.tsv")).unwrap_or_default();
    let (tool, mut sid) = (tget(&d, b"tool"), tget(&d, b"session"));
    if !t.join("tab.tsv").is_file() {
        return die(json, "no_tab", &cat(&["沒有分頁 ".as_bytes(), id, "（kit open --tab 開過、還沒清掉的才有）".as_bytes()]));
    }
    if !tool.is_empty() && !does(&tool, Llm::reopened_by_kit) && !(claude && does(&tool, Llm::stands_in) && crate::run::conv_file(&crate::sync_files::Paths::from_env(), &sid).is_some()) {
        return die(json, "no_session", &cat(&["分頁 ".as_bytes(), id, " 上次開的是 ".as_bytes(), &tool, "，kit 只接回 Claude 的對話：自己在那一格打 kit open ".as_bytes(), &tool, " --tab-env HC_TERMINAL_ID，再用 ".as_bytes(), &tool, " 自己的方式接回".as_bytes()]));
    }
    let ok = |x: &[u8]| !x.is_empty() && x.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-');
    let hc = sh0.hc_path().is_some();
    if !ok(&sid) && hc {
        // none kept: the --resume <id> its program, or the tab itself, was started with (hc get)
        let (_, o, _) = sh0.hc(&[b"get", id, b"--json"]);
        let (mut s, mut p): ([B; 2], [bool; 2]) = Default::default();
        for (kk, v) in sh::leaves(&o) {
            let w = if kk.first().is_some_and(|x| x == b"argv") { 0 } else if kk.len() >= 2 && kk[0] == b"foreground" && kk[1] == b"argv" { 1 } else { continue };
            let v: B = v.into_iter().filter(|&c| c != b'"').collect();
            if p[w] {
                s[w] = v.clone();
            }
            p[w] = v == b"--resume" || v == b"-r";
        }
        sid = if !s[1].is_empty() { s[1].clone() } else { s[0].clone() };
    }
    if !ok(&sid) {
        return die(json, "no_session", &cat(&["kit 沒記到分頁 ".as_bytes(), id, " 的 Claude 對話（kit 0.32.7 以前開的，或不是 kit open 開的）：自己在那一格打 kit open claude --tab-env HC_TERMINAL_ID -- --resume，從清單挑".as_bytes()]));
    }
    if !hc {
        return die(json, "unreachable", &cat(&["這台沒有 hc：沒辦法在分頁 ".as_bytes(), id, " 打字".as_bytes()]));
    }
    // (#348 action 2, not KIT_RS_AS_BASH) Claude at its which-account prompt there: nothing typed (an Enter picks its first
    // choice, Exit: back to the shell, typed again, 12/12 eight times), jay asked; 3 times typed and still not running: stopped,
    // the supervisor told (resume-fail: how many typed since it last ran)
    let nb = env("KIT_RS_AS_BASH").is_empty();
    // (#1124) hc send --force goes in whatever runs there: not into a window onto root's agent, nor where hc cannot say
    let (known, o, _) = sh0.hc(&[b"get", id, b"--json"]);
    if crate::relaunch::window(&sh::leaves(&o)) {
        return die(json, "live", &cat(&["分頁 ".as_bytes(), id, " 現在是直接對 root 打字的分頁：kit 不在那裡打字".as_bytes()]));
    }
    if nb && crate::task_w::patrol::acct_screen(&sh0.hc(&[b"read", id, b"--lines", b"0"]).1) {
        let asked = crate::task_w::patrol::acct_ask_once(&sh0, id);
        return die(json, "account", &cat(&["分頁 ".as_bytes(), id, " 的 Claude 停在換帳號的提示：不打字（Enter 會選到 Exit 掉回 shell），".as_bytes(), if asked { "掛了題等站長選帳號".as_bytes() } else { "題沒掛成：請站長自己 hc attach 那格選帳號".as_bytes() }]));
    }
    let ff = t.join("resume-fail");
    let st = crate::office::tab_states(&[&sh::s(id)]);
    if st.ends_with(b"\tlive\n") {
        let _ = crate::nf::remove_file(&ff);
        return die(json, "live", &cat(&["分頁 ".as_bytes(), id, " 的 agent 還在跑：不用接回".as_bytes()]));
    }
    if st.ends_with(b"\tgone\n") {
        return die(json, "not_found", &cat(&["Herdr 沒有分頁 ".as_bytes(), id, "，或它的程式已結束、沒留下 shell：打不了字。要開新的一格接回這個對話：kit open claude -- --resume ".as_bytes(), &sid]));
    }
    if !known {
        return die(json, "unreachable", &cat(&["問不到分頁 ".as_bytes(), id, " 現在在跑什麼（hc get 失敗）：先不打字".as_bytes()]));
    }
    let mut line = cat(&[b"kit open claude --tab-env HC_TERMINAL_ID -- --resume ", &sid]);
    let dir = tget(&d, b"dir");
    // in the folder it last ran in, not wherever the tab's shell is (#223)
    #[cfg(windows)]
    {
        // kit.ps1's: [IO.Path]::IsPathRooted, not the home folder (trailing / \ off both), and Windows PowerShell 5.1's line (no &&)
        let tr = |x: &[u8]| -> B { let mut x = x.to_vec(); while x.last().is_some_and(|c| *c == b'/' || *c == b'\\') { x.pop(); } x };
        let rooted = dir.first().is_some_and(|c| *c == b'/' || *c == b'\\') || dir.get(1) == Some(&b':');
        if rooted && tr(&dir) != tr(&env("HOME")) && std::fs::metadata(bp(&dir)).is_ok_and(|m| m.is_dir()) {
            // (' and the quotes PowerShell takes for it, ‘ ’ ‚ ‛ (E2 80 98-9B): each doubled, as kit.ps1's -replace)
            let mut q = B::new();
            let mut i = 0;
            while i < dir.len() {
                let n = if dir[i] == b'\'' { 1 } else if dir[i..].len() >= 3 && dir[i] == 0xE2 && dir[i + 1] == 0x80 && (0x98..=0x9B).contains(&dir[i + 2]) { 3 } else { 0 };
                if n > 0 {
                    q.extend_from_slice(&dir[i..i + n]);
                    q.extend_from_slice(&dir[i..i + n]);
                    i += n;
                } else {
                    q.push(dir[i]);
                    i += 1;
                }
            }
            line = cat(&[b"Set-Location -LiteralPath '", &q, b"'; if ($?) { ", &line, b" }"]);
        }
    }
    #[cfg(unix)]
    if dir.starts_with(b"/") && dir != env("HOME") && std::fs::metadata(bp(&dir)).is_ok_and(|m| m.is_dir()) {
        let q: B = dir.iter().flat_map(|&c| if c == b'\'' { b"'\\''".to_vec() } else { vec![c] }).collect();
        line = cat(&[b"cd '", &q, b"' && ", &line]);
    }
    // resume-fail: "<times typed>\t<when last>"; typed over RESUME_ROW seconds ago: not in a row (a kit update, a restart:
    // each resume that worked counts from 0 again; the patrol also takes it away when it sees the tab live, resume_fail_clear)
    let now = sh0.now();
    let nf = if nb { resume_count(&crate::nf::read(&ff).unwrap_or_default(), now) } else { 0 };
    if nf >= 3 {
        let (ob, ok) = sh0.boss();
        if nf == 3 && ok {
            let to = sh0.agent_tab(&ob).unwrap_or_else(|| ob.clone());
            let m = cat(&["[接回] 分頁 ".as_bytes(), id, " 連續接回 3 次都沒接上（Claude 開起來又掉回 shell），kit 不再自動接回：請看那格（hc read ".as_bytes(), id, "）處理；那格的 agent 跑起來後 kit 重新算".as_bytes()]);
            if sh0.tell_tier("digest", &to, &m, Some(&cat(&[b"resume:", id])), None) {
                let _ = crate::nf::write(&ff, format!("4\t{now}\n"));
            }
        }
        return die(json, "stuck", &cat(&["分頁 ".as_bytes(), id, " 連續接回 3 次都沒接上：不再打字，交給主管 ".as_bytes(), &ob]));
    }
    let sent = {
        let mut c = std::process::Command::new(sh0.hc_path().unwrap());
        c.args(["send", "--force"]).arg(bp(id)).arg(bp(&line)).env_remove("HC_TERMINAL_ID");
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
    };
    if sent && nb {
        let _ = crate::nf::write(&ff, format!("{}\t{now}\n", nf + 1));
    }
    if !sent {
        return die(json, "unreachable", &cat(&["打不進分頁 ".as_bytes(), id, "（hc send 失敗）：自己在那一格打 ".as_bytes(), &line]));
    }
    if json {
        let (ver, api) = crate::tabs::version_api();
        put(false, &cat(&[b"{\"kit\": ", &json_s(&ver), b", \"api\": ", &json_s(&api), b", \"tab\": ", &json_s(id), b", \"tool\": \"claude\", \"session\": ", &json_s(&sid), b", \"typed\": ", &json_s(&line), b"}\n"]));
    } else {
        say(false, &cat(&["kit：在分頁 ".as_bytes(), id, " 打了 ".as_bytes(), &line]));
    }
    0
}

/// git_state DIR FILE : new, changed, "" or no-git
fn git_state(d: &[u8], f: &[u8]) -> B {
    let g = |a: &[&[u8]]| {
        let mut c = std::process::Command::new("git");
        c.arg("-C").arg(bp(d));
        for x in a {
            c.arg(bp(x));
        }
        c.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()
    };
    if !g(&[b"rev-parse", b"--git-dir"]).is_some_and(|o| o.status.success()) {
        return b"no-git".to_vec();
    }
    let o = g(&[b"status", b"--porcelain", b"--untracked-files=all", b"--", f]).map(|o| o.stdout).unwrap_or_default();
    let mut x: B = lines(&o).map(|l| l[..l.len().min(2)].to_vec()).collect::<Vec<_>>().join(&b'\n');
    while x.last() == Some(&b'\n') {
        x.pop();
    }
    if x.is_empty() {
        B::new()
    } else if x == b"??" || x.starts_with(b"A") {
        b"new".to_vec()
    } else {
        b"changed".to_vec()
    }
}
/// fm_body FILE : the lines after the frontmatter (CR taken off), its new lines at the end gone
fn fm_body(f: &[u8]) -> B {
    let d = crate::nf::read(bp(f)).unwrap_or_default();
    let (mut c, mut o) = (0, B::new());
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if c >= 2 {
            o.extend_from_slice(l);
            o.push(b'\n');
        } else if l == b"---" {
            c += 1;
        }
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    o
}

/// (#492) the agents whose tools.only lets them do nothing to a card (stop::can_mark): they see none, answer on none
pub(crate) fn blind_agents() -> Vec<B> {
    agents_with(|only| !crate::stop::can_mark(only))
}
/// (#1149) the agents whose tools.only lets them say nothing on a card (kit-task's reply is enough): no meeting asks them
pub(crate) fn mute_agents() -> Vec<B> {
    agents_with(|only| !crate::stop::can_mark(only) && !only.split(|&c| c == b',').any(|t| t.trim_ascii() == b"mcp__kit-task__reply"))
}
/// (#693) the agents whose tools.only names no shell: no gh, no git, and of files only those kept on a card
pub(crate) fn shell_less() -> Vec<B> {
    agents_with(|only| !only.trim_ascii().is_empty() && !only.split(|&c| c == b',').any(|t| matches!(t.trim_ascii(), b"Bash" | b"PowerShell")))
}
/// the agents of this machine's sources whose tools.only (a,b,…; none: empty) is so
fn agents_with(so: impl Fn(&[u8]) -> bool) -> Vec<B> {
    let mut ck = Ck::from_env();
    let all = ck.available().unwrap_or_default();
    let mut names = all.iter().filter_map(|x| x.strip_prefix(b"agent:")).map(<[u8]>::to_vec).collect::<Vec<_>>();
    names.retain(|n| ck.find_item(b"agent", n).ok().flatten().is_some_and(|f| so(&fm_val(&fm_of(&f).0, b"tools.only").join(&b','))));
    names
}

/// kit agents --json | --open --json : 0, 1 (its error said)
pub fn agents_main(a: &[B]) -> i32 {
    let json = a.iter().any(|x| x == b"--json");
    if a.len() == 2 && json && a.iter().any(|x| x == b"--open") {
        let (ver, _) = crate::tabs::version_api();
        put(false, &crate::open::open_json(&ver));
        return 0;
    }
    sh::json_out(json);
    if !(a.len() == 1 && json) {
        return die(json, "usage", "用法：kit agents --json | kit agents --open --json".as_bytes());
    }
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return die(true, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    let (ver, _) = crate::tabs::version_api();
    let mut ck = Ck::from_env();
    let Ok(items) = ck.available() else { return die(true, "bad_yaml", &ck.bad()) };
    let of = |p: &[u8]| -> Vec<B> { items.iter().filter_map(|x| x.strip_prefix(p).map(|y| y.to_vec())).collect() };
    let home = env("HOME");
    let dir_or = |v: &str, d: &[u8]| { let x = env(v); if x.is_empty() { d.to_vec() } else { x } };
    let has = |d: B, c: &str| std::fs::metadata(bp(&d)).is_ok_and(|m| m.is_dir()) || sh::in_path(c).is_some();
    let mut tools = b"\"claude\"".to_vec();
    if has(dir_or("CODEX_HOME", &cat(&[&home, b"/.codex"])), "codex") {
        tools.extend_from_slice(b", \"codex\"");
    }
    if has(dir_or("PI_CODING_AGENT_DIR", &cat(&[&home, b"/.omp/agent"])), "omp") || std::fs::metadata(bp(&cat(&[&home, b"/.omp"]))).is_ok_and(|m| m.is_dir()) {
        tools.extend_from_slice(b", \"omp\"");
    }
    let mut o = cat(&[
        b"{\n  \"kit\": ", &json_s(&ver), b",\n  \"tools\": [", &tools, b"],\n  \"available\": {\"rule\": ", &json_arr(&of(b"rule:")), b", \"skill\": ", &json_arr(&of(b"skill:")),
        b", \"mcp\": ", &json_arr(&of(b"mcp:")), b", \"plugin\": ", &json_arr(&of(b"plugin:")), b"},\n  \"agents\": [",
    ]);
    let mut first = true;
    for n in of(b"agent:") {
        let Ok(Some(f)) = ck.find_item(b"agent", &n) else { continue };
        let i = f.windows(8).rposition(|w| w == b"/agents/").unwrap_or(f.len());
        let d = f[..i].to_vec();
        let fm = fm_of(&f).0;
        let st = git_state(&d, &cat(&[b"agents/", &n, b".md"]));
        if !first {
            o.push(b',');
        }
        first = false;
        let base = d.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(b"").to_vec(); // (Windows: Split-Path -Leaf)
        let f: B = if cfg!(windows) { f.iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect() } else { f }; // (Windows: Find-Item's, Join-Path's \)
        let desc = fm_val(&fm, b"description").into_iter().next().unwrap_or_default();
        o.extend_from_slice(&cat(&[
            b"\n    {\"name\": ", &json_s(&n), b", \"description\": ", &json_s(&desc), b", \"source\": ", &json_s(&base), b", \"path\": ", &json_s(&f), b", \"git\": ", &json_s(&st),
            b",\n     \"rules\": ", &json_arr(&fm_val(&fm, b"rules")), b", \"skills\": ", &json_arr(&fm_val(&fm, b"skills")), b", \"mcp\": ", &json_arr(&fm_val(&fm, b"mcp")),
            b", \"plugins\": ", &json_arr(&fm_val(&fm, b"plugins")), b", \"tools_only\": ", &json_arr(&fm_val(&fm, b"tools.only")), b", \"tools_deny\": ", &json_arr(&fm_val(&fm, b"tools.deny")),
            // #570: the channels its cells sit in (the first its own), listed there even while none is open
            b", \"channels\": ", &json_arr(&fm_val(&fm, b"channels")),
            // #570: the machine its cells run on (Herdr's left column opens it in that machine's space); none: wherever it's placed
            b", \"machine\": ", &json_s(&fm_val(&fm, b"machine").into_iter().next().unwrap_or_default()),
            // #581: the name people see (Herdr's left column, Agents panel, tab name), e.g. 產業情報員; none: "" (show name)
            b", \"title\": ", &json_s(&fm_val(&fm, b"title").into_iter().next().unwrap_or_default()),
            // #613: on_demand: true, a role something opens when it needs it (the Gerrit panel its gerrit): not listed while none is open
            b", \"on_demand\": ", if fm_val(&fm, b"on_demand").first().is_some_and(|v| v == b"true") { &b"true"[..] } else { &b"false"[..] },
            b",\n     \"prompt\": ", &json_s(&fm_body(&f)), b"}",
        ]));
    }
    if !ck.err.is_empty() {
        return die(true, "bad_yaml", &ck.bad());
    }
    o.extend_from_slice(b"\n  ]\n}\n");
    put(false, &o);
    0
}

/// take_lock : one kit at a time changes the sources (kit agent) or the tools' files (kit init, add, rm): $KIT_CONF/sync.lock, waited for; Err: busy (said)
/// sync.lock.rs: this kit's pid once it has kit's lock: it dies holding it (a crash, SIGKILL), the next kit takes the lock
/// away (lock_dead) instead of every kit waiting 10 minutes. Every way the lock is let go (let_go, on_stop, the panic hook)
/// takes the mark away first: a mark left behind could name a pid gone while the next kit holds the lock
pub(crate) fn lock_mark(l: &Path) {
    #[cfg(unix)]
    {
        let m = l.with_file_name("sync.lock.rs");
        if let Ok(c) = std::ffi::CString::new(sh::pb(&m)) {
            let old = MARK.swap(c.into_raw(), std::sync::atomic::Ordering::SeqCst);
            if !old.is_null() {
                drop(unsafe { std::ffi::CString::from_raw(old) });
            }
        }
        let _ = crate::nf::write(&m, format!("{}\n", std::process::id()));
    }
    #[cfg(not(unix))]
    let _ = l;
}
/// lock_dead LOCK : its sync.lock.rs names a process no longer running (a kit killed holding it): taken away, true. The mark
/// is renamed first, so of two kits that see it only one takes the lock away; a mark of a live kit put back. No mark (a kit
/// before it wrote one, Windows): false, the callers' own rule (older than 10 minutes) is left
pub(crate) fn lock_dead(l: &Path) -> bool {
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(p: i32, s: i32) -> i32;
        }
        let m = l.with_file_name("sync.lock.rs");
        let pid = |f: &Path| crate::nf::read_to_string(f).ok().and_then(|x| x.trim().parse::<i32>().ok()).filter(|&p| p > 1);
        let Some(p) = pid(&m) else { return false };
        // (EPERM: running, as another user)
        if unsafe { kill(p, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(1) {
            return false;
        }
        let t = l.with_file_name(format!("sync.lock.rs.{}", std::process::id()));
        // a mark older than the lock is not its holder's (left by a kit before this rule): it goes, the lock stays
        let mt = |f: &Path| f.metadata().and_then(|x| x.modified()).ok();
        if mt(&m).zip(mt(l)).is_some_and(|(a, b)| a < b) {
            if crate::nf::rename(&m, &t).is_ok() {
                let _ = crate::nf::remove_file(&t);
            }
            return false;
        }
        if crate::nf::rename(&m, &t).is_err() {
            return false;
        }
        if pid(&t) != Some(p) {
            let _ = crate::nf::rename(&t, &m);
            return false;
        }
        let _ = crate::nf::remove_file(&t);
        crate::nf::remove_dir(l).is_ok()
    }
    #[cfg(not(unix))]
    {
        let _ = l;
        false
    }
}
/// lock_stale LOCK OLD : a lock left behind taken away, true: its sync.lock.rs names a dead process (lock_dead), or OLD (the
/// caller's 10 minutes, looked at again here, in turn: another may have just taken it) and no live kit's mark, or past an hour
/// whatever its mark says (a pid reused after a reboot). Every taker goes through it, so a mark never outlives its lock (#372)
pub(crate) fn lock_stale(l: &Path, old: bool) -> bool {
    #[cfg(unix)]
    {
        // takers queue on the lock's folder itself: no file of its own left (a queue file removed would let two lock different ones)
        let Ok(f) = crate::nf::File::open(l.parent().unwrap_or(Path::new("."))) else { return false };
        if f.try_lock().is_err() {
            return false;
        }
        let r = stale_gone(l, old);
        // said, not left to the close: a child another thread is starting holds the descriptor too until its exec
        let _ = f.unlock();
        r
    }
    #[cfg(not(unix))]
    stale_gone(l, old)
}
fn stale_gone(l: &Path, old: bool) -> bool {
    if lock_dead(l) {
        return true;
    }
    let age = l.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs());
    old && age > 600 && (age > 3600 || !mark_live(l)) && {
        let _ = crate::nf::remove_file(l.with_file_name("sync.lock.rs"));
        crate::nf::remove_dir(l).is_ok()
    }
}
/// mark_live LOCK : its sync.lock.rs names a running process
fn mark_live(l: &Path) -> bool {
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(p: i32, s: i32) -> i32;
        }
        let p = crate::nf::read_to_string(l.with_file_name("sync.lock.rs")).ok().and_then(|x| x.trim().parse::<i32>().ok()).filter(|&p| p > 1);
        p.is_some_and(|p| unsafe { kill(p, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(1))
    }
    #[cfg(not(unix))]
    {
        let _ = l;
        false
    }
}
/// kit's lock let go (its sync.lock.rs first): as let_go
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn lock_free(l: &Path) {
    let_go(l)
}
pub(crate) fn take_lock(conf: &Path) -> Result<Option<PathBuf>, i32> {
    if !env("KIT_LOCKED").is_empty() || crate::nf::create_dir_all(conf).is_err() {
        return Ok(None);
    }
    let l = conf.join("sync.lock");
    let max: i64 = sh::s(&env("KIT_LOCK_WAIT")).parse().unwrap_or(60);
    let mut i = 0;
    while crate::nf::create_dir(&l).is_err() {
        let old = l.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600);
        if lock_stale(&l, old) {
            continue;
        }
        i += 1;
        if i > max {
            return Err(die(false, "busy", &cat(&["另一個 kit 正在跑（".as_bytes(), &sh::pb(&l), "），等它跑完再試一次".as_bytes()])));
        }
        if i == 3 {
            put(true, "kit: 等另一個 kit 跑完…\n".as_bytes());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    hold(&l);
    lock_mark(&l);
    Ok(Some(l))
}
/// let_held_go : the lock this kit took (take_lock: HELD), if any, given back: before a process::exit, which runs no Drop
pub(crate) fn let_held_go() {
    let p = HELD.load(std::sync::atomic::Ordering::SeqCst);
    if !p.is_null() {
        let l = sh::p(unsafe { std::ffi::CStr::from_ptr(p) }.to_bytes()).to_path_buf();
        let_go(&l);
    }
}
/// let_go LOCK : the lock taken (take_lock) given back
pub(crate) fn let_go(l: &Path) {
    let p = HELD.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
    if !p.is_null() {
        drop(unsafe { std::ffi::CString::from_raw(p) });
    }
    let m = MARK.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
    if !m.is_null() {
        drop(unsafe { std::ffi::CString::from_raw(m) });
    }
    let _ = crate::nf::remove_file(l.with_file_name("sync.lock.rs"));
    let _ = crate::nf::remove_dir(l);
}
// ---- the lock given back when kit-rs is stopped (Ctrl-C, kill) or panics (panic = "abort": no Drop then), as bash's on_exit
static HELD: std::sync::atomic::AtomicPtr<std::ffi::c_char> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static MARK: std::sync::atomic::AtomicPtr<std::ffi::c_char> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
#[cfg(unix)]
extern "C" {
    fn rmdir(p: *const std::ffi::c_char) -> i32;
    fn unlink(p: *const std::ffi::c_char) -> i32;
    fn _exit(c: i32) -> !;
    fn signal(sig: i32, h: usize) -> usize;
}
/// the mark lock_mark wrote taken away (a signal handler's too: nothing but unlink)
#[cfg(unix)]
pub(crate) fn unmark() {
    let m = MARK.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
    if !m.is_null() {
        unsafe { unlink(m) };
    }
}
#[cfg(unix)]
extern "C" fn on_stop(s: i32) {
    unmark();
    let p = HELD.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
    if !p.is_null() {
        unsafe { rmdir(p) };
    }
    unsafe { _exit(128 + s) }
}
pub(crate) fn hold(l: &Path) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            let m = MARK.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
            if !m.is_null() {
                let c = unsafe { std::ffi::CString::from_raw(m) };
                let _ = crate::nf::remove_file(sh::p(c.as_bytes()));
            }
            let p = HELD.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
            if !p.is_null() {
                let c = unsafe { std::ffi::CString::from_raw(p) };
                let _ = crate::nf::remove_dir(sh::p(c.as_bytes()));
            }
            prev(i)
        }));
        // (INT, TERM, HUP; one ignored when kit started stays ignored, as in bash; one a part of kit-rs already traps (tool.rs's
        // traps(), push_send's: noted, kit-rs ends 130 the usual way, the Lock's Drop gives it back) stays theirs)
        #[cfg(unix)]
        for s in [2, 15, 1] {
            unsafe {
                let was = signal(s, on_stop as *const () as usize);
                if was != 0 {
                    signal(s, was);
                }
            }
        }
    });
    if let Ok(c) = std::ffi::CString::new(sh::pb(l)) {
        HELD.store(c.into_raw(), std::sync::atomic::Ordering::SeqCst);
    }
}

/// kit agent NAME add|rm KIND ITEM | kit agent NAME delete : its exit code
/// the folder separator kit's words use (Windows: kit.ps1's Join-Path)
const SEP: &[u8] = if cfg!(windows) { b"\\" } else { b"/" };
pub fn agent_main(a: &[B]) -> i32 {
    let k = crate::Kit::from_env();
    let lock = match take_lock(&k.conf) {
        Ok(l) => l,
        Err(c) => return c,
    };
    let c = agent_run(&k, a);
    if let Some(l) = lock {
        let_go(&l);
    }
    c
}

fn agent_run(k: &crate::Kit, a: &[B]) -> i32 {
    let say = |m: &[u8]| {
        if env("QUIET").is_empty() {
            put(false, &cat(&[m, b"\n"]));
        }
    };
    let need = || if k.conf.join("machine.yaml").is_file() { None } else { Some(die(false, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes())) };
    let mut ck = Ck::from_env();
    let tail = |ck: &mut Ck, d: &[u8], what: &str| {
        let ks = { let x = env("AGENTKIT_SOURCES"); if x.is_empty() { cat(&[&env("HOME"), SEP, b"agentkit"]) } else { x } };
        let kr = real_dir(&ks).unwrap_or_else(|| ks.clone());
        // (Windows: kit.ps1's, a trailing / or \ off before its \)
        let tr = |x: &[u8]| -> B { let mut x = x.to_vec(); while cfg!(windows) && x.last().is_some_and(|c| *c == b'/' || *c == b'\\') { x.pop(); } x };
        let d2 = cat(&[d, SEP]);
        if d2.starts_with(&cat(&[&tr(&ks), SEP])) || d2.starts_with(&cat(&[&tr(&kr), SEP])) {
            put(true, &cat(&["kit: 這個檔案在 kit 自己同步用的資料夾（".as_bytes(), &ks, "）裡：沒送出前，kit sync 可能沒辦法更新它；最好在你自己 clone 的來源改\n".as_bytes()]));
        }
        let m = sh::pb(&ck.machine);
        let ap = ck.yget(&m, b"approvals");
        if !ap.join(&b'\n').is_empty() {
            put(true, format!("kit: 這台只用簽過的版本（approvals）：{what}的要送出、合併、再簽過，這台才會用到\n").as_bytes());
        }
    };
    let src_of = |f: &[u8]| -> B {
        let i = f.windows(8).rposition(|w| w == cat(&[SEP, b"agents", SEP]).as_slice()).unwrap_or(f.len());
        f[..i].to_vec()
    };
    let base = |d: &[u8]| d.rsplit(|&c| c == SEP[0]).next().unwrap_or(b"").to_vec();
    // (Windows: the file as kit.ps1's Find-Item has it, Join-Path's: its / made \)
    let win = |f: B| -> B { if cfg!(windows) { f.into_iter().map(|c| if c == b'/' { b'\\' } else { c }).collect() } else { f } };
    if a.len() == 2 && a[1] == b"delete" {
        if let Some(c) = need() {
            return c;
        }
        let n = &a[0];
        if !sh::valid_name(n) {
            return die(false, "usage", &cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), n]));
        }
        let Ok(f) = ck.find_item(b"agent", n) else { return die(false, "bad_yaml", &ck.bad()) };
        let Some(f) = f.map(win) else { return die(false, "not_found", &cat(&["找不到 agent ".as_bytes(), n, "（打 kit agents 看有哪些）".as_bytes()])) };
        if !ck.err.is_empty() {
            return die(false, "bad_yaml", &ck.bad());
        }
        let d = src_of(&f);
        let rel = cat(&[b"agents/", n, b".md"]);
        let git = |x: &[&[u8]], quiet: bool| {
            let mut c = std::process::Command::new("git");
            c.arg("-C").arg(bp(&d));
            for y in x {
                c.arg(bp(y));
            }
            c.stdin(std::process::Stdio::null());
            if quiet {
                c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            }
            c.status().is_ok_and(|s| s.success())
        };
        if git(&[b"ls-files", b"--error-unmatch", &rel], true) {
            if !git(&[b"rm", b"-q", b"--", &rel], false) {
                return die(false, "error", &cat(&["沒刪掉 ".as_bytes(), &f, "（git rm 失敗）".as_bytes()]));
            }
            say(&cat(&["agent ".as_bytes(), n, "：刪掉了 ".as_bytes(), &f, "（還沒送出：打  kit push --to ".as_bytes(), &base(&d), "；送出前要拿回來：git -C ".as_bytes(), &d, b" checkout HEAD -- agents/", n, ".md）".as_bytes()]));
        } else {
            if crate::nf::remove_file(bp(&f)).is_err() && is_file(&f) {
                return die(false, "error", &cat(&["沒刪掉 ".as_bytes(), &f]));
            }
            say(&cat(&["agent ".as_bytes(), n, "：刪掉了 ".as_bytes(), &f, "（還沒送出過，git 裡沒有）".as_bytes()]));
        }
        tail(&mut ck, &d, "刪");
        return 0;
    }
    if a.len() == 3 && a[1] == b"rename" {
        if let Some(c) = need() {
            return c;
        }
        let (n, to) = (&a[0], &a[2]);
        for x in [n, to] {
            if !sh::valid_name(x) {
                return die(false, "usage", &cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), x]));
            }
        }
        let locked = locked_roles();
        if let Some(x) = [n, to].into_iter().find(|x| locked.contains(*x)) {
            return die(false, "locked", &cat(&[x, " 是核准清單認的角色名（/etc/qt-roles；server-root、reviewer、security 每台都算：home 的 setup-install、app-ci、kit-root-wake 認這些名字），不能改名，也不能改成它（這次什麼都沒改）".as_bytes()]));
        }
        let Ok(f) = ck.find_item(b"agent", n) else { return die(false, "bad_yaml", &ck.bad()) };
        let Some(f) = f.map(win) else { return die(false, "not_found", &cat(&["找不到 agent ".as_bytes(), n, "（打 kit agents 看有哪些）".as_bytes()])) };
        let Ok(there) = ck.find_item(b"agent", to) else { return die(false, "bad_yaml", &ck.bad()) };
        if !ck.err.is_empty() {
            return die(false, "bad_yaml", &ck.bad());
        }
        if let Some(t) = there.map(win) {
            return die(false, "exists", &cat(&["已經有 agent ".as_bytes(), to, "（".as_bytes(), &t, "）：換個名字，或先刪掉它（這次什麼都沒改）".as_bytes()]));
        }
        let (fm, ok) = fm_of(&f);
        if !ok {
            return die(false, "error", &cat(&[&f, " 開頭的 --- 區塊讀不懂，沒改（打 kit check 看哪裡錯）".as_bytes()]));
        }
        let d = src_of(&f);
        let nf = cat(&[&d, SEP, b"agents", SEP, to, b".md"]);
        let (rel, nrel) = (cat(&[b"agents/", n, b".md"]), cat(&[b"agents/", to, b".md"]));
        let git = |x: &[&[u8]], quiet: bool| {
            let mut c = std::process::Command::new("git");
            c.arg("-C").arg(bp(&d)).args(x.iter().map(|y| bp(y))).stdin(std::process::Stdio::null());
            if quiet {
                c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            }
            c.status().is_ok_and(|s| s.success())
        };
        let moved = if git(&[b"ls-files", b"--error-unmatch", &rel], true) { git(&[b"mv", b"--", &rel, &nrel], false) } else { crate::nf::rename(bp(&f), bp(&nf)).is_ok() };
        if !moved {
            return die(false, "error", &cat(&["沒改成 ".as_bytes(), &f, " → ".as_bytes(), &nf]));
        }
        // was: the names it had before (a name it takes back leaves the list), each tab and memory still on one moves (follow_was)
        let mut was: Vec<B> = Vec::new();
        for x in fm_val(&fm, b"was").into_iter().chain([n.clone()]) {
            if !x.is_empty() && x != *to && !was.contains(&x) {
                was.push(x);
            }
        }
        if fm_set(&nf, b"name", to).is_err() || fm_set_list(&nf, b"was", &was.join(&b", "[..])).is_err() {
            return die(false, "error", &cat(&["改了檔名，但沒辦法改 ".as_bytes(), &nf, " 的 name、was".as_bytes()]));
        }
        let moved = follow_was(&k.conf);
        say(&cat(&["agent ".as_bytes(), n, " 改名成 ".as_bytes(), to, "：".as_bytes(), &nf, format!("（這台 {} 格跟著改；別台 kit sync 時跟著改；還沒送出：打  kit push --to ", moved.len()).as_bytes(), &base(&d), "）".as_bytes()]));
        tail(&mut ck, &d, "改");
        return 0;
    }
    if a.len() != 4 {
        return die(false, "error", "用法：kit agent <名字> add|rm rule|skill|mcp|plugin <東西> | kit agent <名字> delete | kit agent <舊名> rename <新名>".as_bytes());
    }
    if let Some(c) = need() {
        return c;
    }
    let (n, verb, kd, item) = (&a[0], &a[1], &a[2], &a[3]);
    if verb != b"add" && verb != b"rm" {
        return die(false, "error", "用法：kit agent <名字> add|rm rule|skill|mcp|plugin <東西>".as_bytes());
    }
    let key: &[u8] = match kd.as_slice() {
        b"rule" => b"rules",
        b"skill" => b"skills",
        b"mcp" => b"mcp",
        b"plugin" => b"plugins",
        _ => return die(false, "error", "種類只能是 rule、skill、mcp、plugin".as_bytes()),
    };
    let Ok(f) = ck.find_item(b"agent", n) else { return die(false, "bad_yaml", &ck.bad()) };
    let Some(f) = f.map(win) else { return die(false, "error", &cat(&["找不到 agent ".as_bytes(), n, "（打 kit list 看有哪些）".as_bytes()])) };
    let data = crate::nf::read(bp(&f)).unwrap_or_default();
    let l1 = data.split(|&c| c == b'\n').next().unwrap_or(b"");
    if l1.iter().filter(|&&c| c != b'\r').copied().collect::<B>() != b"---" {
        return die(false, "error", &cat(&[&f, " 沒有開頭的 --- 區塊".as_bytes()]));
    }
    let (fm, ok) = fm_of(&f);
    if !ok {
        return die(false, "error", &cat(&[&f, " 開頭的 --- 區塊讀不懂，沒改（打 kit check 看哪裡錯）".as_bytes()]));
    }
    // printf '%s\n' "$cur" ($(fm_val …): its new lines at the end gone): its lines
    let mut cs = fm_val(&fm, key).join(&b'\n');
    while cs.last() == Some(&b'\n') {
        cs.pop();
    }
    let cl: Vec<B> = cs.split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
    let has = cl.contains(item);
    let new: Vec<B> = if verb == b"add" {
        let Ok(it) = ck.find_item(kd, item) else { return die(false, "bad_yaml", &ck.bad()) };
        if it.is_none() {
            return die(false, "error", &cat(&["找不到 ".as_bytes(), kd, b":", item, "（kit 的來源裡沒有）".as_bytes()]));
        }
        if has {
            if !ck.err.is_empty() {
                return die(false, "bad_yaml", &ck.bad());
            }
            say(&cat(&[b"agent ", n, " 已經有 ".as_bytes(), kd, b":", item]));
            return 0;
        }
        cl.iter().chain(std::iter::once(item)).filter(|x| !x.iter().all(|c| matches!(c, b' ' | b'\t'))).cloned().collect()
    } else {
        if !has {
            if !ck.err.is_empty() {
                return die(false, "bad_yaml", &ck.bad());
            }
            say(&cat(&[b"agent ", n, " 本來就沒有 ".as_bytes(), kd, b":", item]));
            return 0;
        }
        cl.iter().filter(|x| *x != item && !x.iter().all(|c| matches!(c, b' ' | b'\t'))).cloned().collect()
    };
    if !ck.err.is_empty() {
        return die(false, "bad_yaml", &ck.bad());
    }
    let val: B = new.join(&b',').iter().flat_map(|&c| if c == b',' { b", ".to_vec() } else { vec![c] }).collect();
    if fm_set_list(&f, key, &val).is_err() {
        return die(false, "error", &cat(&["沒辦法改 ".as_bytes(), &f]));
    }
    let d = src_of(&f);
    say(&cat(&["agent ".as_bytes(), n, "：".as_bytes(), if verb == b"add" { "加上".as_bytes() } else { "拿掉".as_bytes() }, b" ", kd, b":", item, "（改了 ".as_bytes(), &f, "，還沒送出：打  kit push --to ".as_bytes(), &base(&d), "）".as_bytes()]));
    tail(&mut ck, &d, "改");
    0
}

/// fm_set_list FILE KEY "a, b" : KEY: [a, b] in the file's frontmatter (block lists replaced, added if missing); its mode as mktemp's
fn fm_set_list(f: &[u8], key: &[u8], v: &[u8]) -> std::io::Result<()> {
    fm_set(f, key, &cat(&[b"[", v, b"]"]))
}
/// fm_set FILE KEY VAL : KEY: VAL in the file's frontmatter, as fm_set_list
fn fm_set(f: &[u8], key: &[u8], val: &[u8]) -> std::io::Result<()> {
    let d = crate::nf::read(bp(f))?;
    let kc = cat(&[key, b":"]);
    let (mut o, mut eol, mut infm, mut skip, mut done, mut held) = (B::new(), B::new(), false, false, false, B::new());
    let blank_c = |l: &[u8]| {
        let t = &l[l.iter().take_while(|&&c| c == b' ' || c == b'\t').count()..];
        t.is_empty() || t[0] == b'#'
    };
    for (i, raw) in lines(&d).enumerate() {
        let (l, cr): (&[u8], &[u8]) = match raw.strip_suffix(b"\r") {
            Some(x) => (x, b"\r"),
            None => (raw, b""),
        };
        if i == 0 {
            eol = cr.to_vec();
        }
        if i == 0 && l == b"---" {
            infm = true;
            o.extend_from_slice(&cat(&[raw, b"\n"]));
            continue;
        }
        if infm && skip {
            if blank_c(l) {
                held.extend_from_slice(&cat(&[raw, b"\n"]));
                continue;
            }
            if l.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                held.clear();
                continue;
            }
            skip = false;
            o.append(&mut held);
        }
        if infm && l == b"---" {
            if !done {
                o.extend_from_slice(&cat(&[&kc, b" ", &val, &eol, b"\n"]));
            }
            done = true;
            infm = false;
            o.extend_from_slice(&cat(&[raw, b"\n"]));
            continue;
        }
        if infm && l.starts_with(&kc) {
            o.extend_from_slice(&cat(&[&kc, b" ", &val, &eol, b"\n"]));
            done = true;
            if blank_c(&l[kc.len()..]) {
                skip = true;
            }
            continue;
        }
        o.extend_from_slice(&cat(&[raw, b"\n"]));
    }
    if cfg!(windows) && !d.ends_with(b"\n") {
        o.pop(); // (kit.ps1's Fm-SetList: no new line at the end when the file had none)
    }
    let dir = Path::new(std::ffi::OsStr::new(&*sh::s(f))).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let tmp = dir.join(format!("{}.kit.{}", sh::s(f).rsplit('/').next().unwrap_or("x"), std::process::id()));
    {
        use std::io::Write;
        let mut op = crate::nf::OpenOptions::new();
        op.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut op, 0o600);
        let mut w = op.open(&tmp)?;
        w.write_all(&o)?;
    }
    crate::nf::rename(&tmp, bp(f)).inspect_err(|_| {
        let _ = crate::nf::remove_file(&tmp);
    })
}

#[cfg(all(test, unix))]
mod lock_t {
    use super::lock_stale;
    use std::time::{Duration, SystemTime};
    // a pid no longer running: a child waited for
    fn dead() -> u32 {
        let mut c = std::process::Command::new("true").spawn().unwrap();
        let p = c.id();
        c.wait().unwrap();
        p
    }
    fn age(f: &std::path::Path, s: u64) {
        let t = SystemTime::now() - Duration::from_secs(s);
        crate::nf::File::open(f).unwrap().set_modified(t).unwrap();
    }
    #[test]
    fn stale_lock_taken_with_its_mark_first() {
        let d = crate::os::mktemp_d("kit-lock-t").unwrap();
        let (l, m) = (d.join("sync.lock"), d.join("sync.lock.rs"));
        // old lock, dead holder's mark (t1h on 6405f9c): taken, the mark with it; the next taker's fresh lock (no mark yet) is not
        crate::nf::create_dir(&l).unwrap();
        crate::nf::write(&m, format!("{}\n", dead())).unwrap();
        age(&l, 1200);
        age(&m, 1190);
        assert!(lock_stale(&l, true));
        assert!(!l.exists() && !m.exists());
        crate::nf::create_dir(&l).unwrap();
        assert!(!lock_stale(&l, false));
        assert!(l.is_dir());
        // a dead mark older than the lock is not its holder's: the mark goes, the lock stays
        crate::nf::write(&m, format!("{}\n", dead())).unwrap();
        age(&m, 60);
        assert!(!lock_stale(&l, false));
        assert!(l.is_dir() && !m.exists());
        // a dead holder's mark, newer than the lock: taken
        crate::nf::write(&m, format!("{}\n", dead())).unwrap();
        assert!(lock_stale(&l, false));
        assert!(!l.exists() && !m.exists());
        // old, but a live kit's mark: kept
        crate::nf::create_dir(&l).unwrap();
        crate::nf::write(&m, format!("{}\n", std::process::id())).unwrap();
        age(&l, 1200);
        assert!(!lock_stale(&l, true));
        assert!(l.is_dir() && m.is_file());
        // old, no mark (a kit before marks, Windows): taken
        crate::nf::remove_file(&m).unwrap();
        assert!(lock_stale(&l, true));
        assert!(!l.exists());
        // over an hour, its mark's pid alive (taken by another program after a reboot): taken anyway
        crate::nf::create_dir(&l).unwrap();
        crate::nf::write(&m, format!("{}\n", std::process::id())).unwrap();
        age(&l, 4000);
        assert!(lock_stale(&l, true));
        assert!(!l.exists() && !m.exists());
        // old but just made again (the caller's OLD from before another took it, t1h on 848f6d3): kept
        crate::nf::create_dir(&l).unwrap();
        assert!(!lock_stale(&l, true));
        assert!(l.is_dir());
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn many_takers_one_holder() {
        // 16 kits at once, each sure the old lock is stale (OLD true), each then taking it: one mkdir wins, a round
        let d = crate::os::mktemp_d("kit-lock-m").unwrap();
        let l = d.join("sync.lock");
        for _ in 0..30 {
            let _ = crate::nf::remove_dir(&l);
            crate::nf::create_dir(&l).unwrap();
            crate::nf::write(d.join("sync.lock.rs"), format!("{}\n", dead())).unwrap();
            age(&l, 1200);
            let go = std::sync::Arc::new(std::sync::Barrier::new(16));
            let won: usize = (0..16)
                .map(|_| {
                    let (l, go) = (l.clone(), go.clone());
                    std::thread::spawn(move || {
                        go.wait();
                        lock_stale(&l, true);
                        crate::nf::create_dir(&l).is_ok() as usize
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|h| h.join().unwrap())
                .sum();
            assert_eq!(won, 1);
        }
        let _ = crate::nf::remove_dir_all(&d);
    }
}
