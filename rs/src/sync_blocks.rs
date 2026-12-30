//! kit sync's "only through kit" (unix/kit's block_scan, block_plan, sync_blocks): the skills, MCP and plugins the tools load
//! that are neither kit's nor the company's, turned off in each tool's own settings (files never deleted or moved);
//! blocked.tsv keeps what kit wrote and what was there before, put back once the item is kit's or the company's.
//! block-plan prints the plan (a reader); sync-blocks (KIT_PLAN: that plan) writes. What bash says there in json.awk's,
//! yaml.awk's or a subshell's own way (a settings file json.awk cannot read, a yaml with an error, a list kit cannot add to)
//! kit-rs says in its own words, with bash's exit code (json_edit's stop: 5) and files.
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::claude::{json_str, Edit};
use crate::items::State;
use crate::json::Doc;
use crate::llm::{does, Llm};
use crate::sync_files::{bp, cat, chomp, env, is_dir, records, Paths, R, TOML_BEGIN, TOML_END};
use std::io::Write;
use std::process::{Command, Stdio};

const C: &str = "sync-blocks";
const KS: &[u8] = b"\x1c";

fn glob_skills(dir: &[u8]) -> Vec<(B, B)> {
    // DIR/*/SKILL.md that are files: (the skill's folder, its name), sorted as the shell does (bytes)
    let mut v: Vec<B> = crate::nf::read_dir(bp(dir)).map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.first() != Some(&b'.')).collect()).unwrap_or_default();
    v.sort();
    let j = crate::sh::join;
    v.into_iter().filter(|n| is_file(&j(&j(dir, n), b"SKILL.md"))).map(|n| (j(dir, &n), n)).collect()
}
/// the admin's folders (only an admin can write them): Claude's, Codex's (Windows: kit.ps1's AdminClaude, AdminCodex)
fn admin_claude() -> Vec<B> {
    if cfg!(windows) { vec![b"C:\\Program Files\\ClaudeCode".to_vec()] } else { vec![b"/Library/Application Support/ClaudeCode".to_vec(), b"/etc/claude-code".to_vec()] }
}
fn admin_codex() -> Vec<B> {
    if !cfg!(windows) {
        return vec![b"/etc/codex".to_vec()];
    }
    let pd = std::env::var_os("ProgramData").filter(|v| !v.is_empty()).map(|v| v.into_encoded_bytes()).unwrap_or(b"C:\\ProgramData".to_vec());
    vec![crate::sh::join(&pd, b"OpenAI\\Codex")]
}
fn doc(f: &[u8]) -> Option<Doc> {
    if !is_file(f) {
        return None;
    }
    crate::nf::read(bp(f)).ok().and_then(|d| Doc::parse(&d).ok())
}
/// json_keys FILE PATH (keys joined by TAB)
fn keys(f: &[u8], path: &[u8]) -> Vec<B> {
    doc(f).and_then(|d| d.keys(path, b"\t")).map(|k| crate::sh::lines(&k).map(|x| x.to_vec()).collect()).unwrap_or_default()
}
/// $(json_get FILE PATH [SEP])
fn jget(f: &[u8], path: &[u8], sep: &[u8]) -> B {
    doc(f).and_then(|d| d.get(path, sep)).map(chomp).unwrap_or_default()
}
/// toml_mcp_names FILE
pub(crate) fn toml_mcp_names(f: &[u8]) -> Vec<B> {
    let d = crate::nf::read(bp(f)).unwrap_or_default();
    let mut s = false;
    let mut o = Vec::new();
    for l in records(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if l == TOML_BEGIN {
            s = true;
        }
        if l == TOML_END {
            s = false;
            continue;
        }
        if s {
            continue;
        }
        let t = l.iter().position(|c| !b" \t".contains(c)).unwrap_or(l.len());
        let Some(r) = l[t..].strip_prefix(b"[mcp_servers.") else { continue };
        let mut e = r.len();
        while e > 0 && b" \t".contains(&r[e - 1]) {
            e -= 1;
        }
        let r = &r[..e];
        let Some(n) = r.strip_suffix(b"]") else { continue };
        if n.contains(&b']') || n.contains(&b'.') {
            continue;
        }
        o.push(n.iter().copied().filter(|&c| c != b'"').collect());
    }
    o
}
/// toml_tables FILE PREFIX
fn toml_tables(f: &[u8], p: &[u8]) -> Vec<B> {
    let d = crate::nf::read(bp(f)).unwrap_or_default();
    let mut s = false;
    let mut o = Vec::new();
    let pre = cat(&[b"[", p, b"."]);
    for l in records(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if l == TOML_BEGIN {
            s = true;
        }
        if l == TOML_END {
            s = false;
            continue;
        }
        if s {
            continue;
        }
        let t = l.iter().position(|c| !b" \t".contains(c)).unwrap_or(l.len());
        let Some(r) = l[t..].strip_prefix(&pre[..]) else { continue };
        // sub(/\][ \t]*(#.*)?$/, "")
        let mut x = r.to_vec();
        for i in 0..r.len() {
            if r[i] != b']' {
                continue;
            }
            let mut j = i + 1;
            while j < r.len() && b" \t".contains(&r[j]) {
                j += 1;
            }
            if j == r.len() || r[j] == b'#' {
                x = r[..i].to_vec();
                break;
            }
        }
        o.push(x.into_iter().filter(|&c| c != b'"').collect());
    }
    o
}
/// sub(/[ \t]*(#.*)?$/, "", s)
fn cut_comment(s: &[u8]) -> &[u8] {
    for i in 0..=s.len() {
        let mut j = i;
        while j < s.len() && b" \t".contains(&s[j]) {
            j += 1;
        }
        if j == s.len() || s[j] == b'#' {
            return &s[..i];
        }
    }
    s
}
fn norm(s: &[u8]) -> B {
    let s = &s[..s.iter().position(|&c| c == b'#').unwrap_or(s.len())];
    s.iter().copied().filter(|c| !b" \t\"".contains(c)).collect()
}
fn lead(l: &[u8]) -> &[u8] {
    &l[l.iter().position(|c| !b" \t".contains(c)).unwrap_or(l.len())..]
}
#[allow(unused_assignments)]
/// toml_enabled FILE TABLE [VALUE] : read (None: no such table; Some(value or none)), or the file with it set (None: no such table)
fn toml_enabled(f: &[u8], t: &[u8], set: Option<&[u8]>) -> Option<B> {
    let d = crate::nf::read(bp(f)).ok().filter(|_| is_file(f))?;
    let want = norm(&cat(&[b"[", t, b"]"]));
    let v = set.unwrap_or(b"");
    let (mut intab, mut kb, mut did, mut found) = (false, false, false, false);
    let mut cur = B::new();
    let mut hold: Vec<&[u8]> = Vec::new();
    let mut o = B::new();
    let put = |o: &mut B, s: &[u8]| {
        if set.is_some() {
            o.extend_from_slice(s);
            o.push(b'\n');
        }
    };
    macro_rules! flush {
        () => {
            if intab && set.is_some() && !did && v != b"none" {
                o.extend_from_slice(&cat(&[b"enabled = ", v, b"\n"]));
            }
            if intab {
                did = true;
            }
            for h in hold.drain(..) {
                put(&mut o, h);
            }
        };
    }
    for r in records(&d) {
        let l = r.strip_suffix(b"\r").unwrap_or(r);
        if l == TOML_BEGIN {
            flush!();
            intab = false;
            kb = true;
            put(&mut o, r);
            continue;
        }
        if l == TOML_END {
            kb = false;
            put(&mut o, r);
            continue;
        }
        if kb {
            put(&mut o, r);
            continue;
        }
        if lead(l).first() == Some(&b'[') {
            flush!();
            intab = norm(l) == want;
            found |= intab;
            put(&mut o, r);
            continue;
        }
        let ll = lead(l);
        if intab && ll.starts_with(b"enabled") && lead(&ll[7..]).first() == Some(&b'=') {
            let x = lead(&lead(&ll[7..])[1..]);
            cur = cut_comment(x).to_vec();
            if set.is_some() {
                did = true;
                if v != b"none" {
                    o.extend_from_slice(&cat(&[b"enabled = ", v, b"\n"]));
                }
            }
            continue;
        }
        if intab && ll.is_empty() {
            hold.push(r);
            continue;
        }
        if intab {
            for h in hold.drain(..) {
                put(&mut o, h);
            }
            put(&mut o, r);
            continue;
        }
        put(&mut o, r);
    }
    flush!();
    if !found {
        return None;
    }
    Some(if set.is_some() { o } else if cur.is_empty() { b"none".to_vec() } else { cur })
}
fn unq(s: &[u8]) -> &[u8] {
    let mut s = lead(s);
    while s.last().is_some_and(|c| b" \t\r".contains(c)) {
        s = &s[..s.len() - 1];
    }
    if s.len() >= 2 && ((s[0] == b'"' && s[s.len() - 1] == b'"') || (s[0] == b'\'' && s[s.len() - 1] == b'\'')) {
        return &s[1..s.len() - 1];
    }
    s
}
fn blank_or_comment(r: &[u8]) -> bool {
    // /^[ \t]*(#.*)?\r?$/
    let l = lead(r);
    l.is_empty() || l == b"\r" || l[0] == b'#'
}
fn dash(r: &[u8]) -> bool {
    // /^[ \t]*-[ \t]/
    let l = lead(r);
    l.len() >= 2 && l[0] == b'-' && b" \t".contains(&l[1])
}
/// yaml_list_add FILE KEY VALUE : the new bytes; None: kit cannot (bash's die, in a subshell there: said, not done)
fn yaml_list_add(d: &[u8], k: &[u8], v: &[u8]) -> Option<B> {
    let kc = cat(&[k, b":"]);
    let rs = records(d);
    if !rs.iter().any(|l| l.starts_with(&kc)) {
        let mut o = d.to_vec();
        if !o.is_empty() && o.last() != Some(&b'\n') {
            o.push(b'\n');
        }
        o.extend_from_slice(&cat(&[k, b": [", v, b"]\n"]));
        return Some(o);
    }
    let (mut st, mut ind, mut eol): (u8, B, &[u8]) = (0, B::new(), b"");
    let mut hold: Vec<&[u8]> = Vec::new();
    let mut o = B::new();
    let pl = |o: &mut B, s: &[u8]| {
        o.extend_from_slice(s);
        o.push(b'\n');
    };
    for r in rs {
        if st == 1 && dash(r) {
            for h in hold.drain(..) {
                pl(&mut o, h);
            }
            ind = r[..r.iter().position(|&c| c == b'-').unwrap_or(r.len())].to_vec();
            pl(&mut o, r);
            continue;
        }
        if st == 1 && blank_or_comment(r) {
            hold.push(r);
            continue;
        }
        if st == 1 {
            pl(&mut o, &cat(&[&ind, b"- ", v, eol]));
            for h in hold.drain(..) {
                pl(&mut o, h);
            }
            st = 2;
        }
        if st == 0 && r.starts_with(&kc) {
            eol = if r.last() == Some(&b'\r') { b"\r" } else { b"" };
            let rest = &r[kc.len()..];
            if lead(rest).first() == Some(&b'[') {
                if !rest.contains(&b']') {
                    return None;
                }
                let a = r.iter().position(|&c| c == b'[')?;
                let b = r.iter().position(|&c| c == b']')?;
                let inner = if b > a { &r[a + 1..b] } else { &b""[..] };
                let mid = if lead(inner).is_empty() { v.to_vec() } else { cat(&[inner, b", ", v]) };
                pl(&mut o, &cat(&[&r[..a + 1], &mid, &r[b..]]));
                st = 2;
                continue;
            }
            if !blank_or_comment(rest) {
                return None;
            }
            st = 1;
            ind = b"  ".to_vec();
            pl(&mut o, r);
            continue;
        }
        pl(&mut o, r);
    }
    if st == 1 {
        pl(&mut o, &cat(&[&ind, b"- ", v, eol]));
        for h in hold.drain(..) {
            pl(&mut o, h);
        }
    }
    if st == 0 {
        return None;
    }
    Some(o)
}
/// yaml_list_rm FILE KEY VALUE : the new bytes
fn yaml_list_rm(d: &[u8], k: &[u8], v: &[u8]) -> B {
    let kc = cat(&[k, b":"]);
    let (mut st, mut kept, mut gone) = (0u8, false, false);
    let mut key: &[u8] = b"";
    let mut buf = B::new();
    let mut o = B::new();
    let pl = |o: &mut B, s: &[u8]| {
        o.extend_from_slice(s);
        o.push(b'\n');
    };
    for r in records(d) {
        if st == 1 && dash(r) {
            let x = lead(r);
            let x = lead(&x[1..]);
            // sub(/[ \t]+#.*$/, "")
            let mut e = x.len();
            for i in 0..x.len() {
                if b" \t".contains(&x[i]) && lead(&x[i..]).first() == Some(&b'#') {
                    e = i;
                    break;
                }
            }
            if unq(&x[..e]) == v {
                gone = true;
                continue;
            }
            kept = true;
            buf.extend_from_slice(&cat(&[r, b"\n"]));
            continue;
        }
        if st == 1 && blank_or_comment(r) {
            buf.extend_from_slice(&cat(&[r, b"\n"]));
            continue;
        }
        if st == 1 {
            if kept || !gone {
                pl(&mut o, key);
            }
            o.extend_from_slice(&buf);
            buf.clear();
            st = 2;
        }
        if st == 0 && r.starts_with(&kc) {
            let rest = &r[kc.len()..];
            let lr = lead(rest);
            if lr.first() == Some(&b'[') && lr[1..].contains(&b']') {
                let a = r.iter().position(|&c| c == b'[').unwrap_or(0);
                let b = r.iter().position(|&c| c == b']').unwrap_or(r.len());
                let inner = if b > a { &r[a + 1..b] } else { &b""[..] };
                let mut s = B::new();
                if !inner.is_empty() {
                    for it in inner.split(|&c| c == b',') {
                        let u = unq(it);
                        if u != v && !u.is_empty() {
                            if !s.is_empty() {
                                s.extend_from_slice(b", ");
                            }
                            s.extend_from_slice(u);
                        }
                    }
                }
                if !s.is_empty() || unq(inner).is_empty() {
                    pl(&mut o, &cat(&[&r[..a + 1], &s, &r[b..]]));
                }
                st = 2;
                continue;
            }
            st = 1;
            key = r;
            continue;
        }
        pl(&mut o, r);
    }
    if st == 1 {
        if kept || !gone {
            pl(&mut o, key);
        }
        o.extend_from_slice(&buf);
    }
    o
}

struct Scan<'a> {
    p: &'a Paths,
    st: &'a State,
    rows: Vec<[B; 8]>,
}
impl Scan<'_> {
    /// blk CLASS KIND NAME SCOPE DIR PATH TOOL...
    fn blk(&mut self, c: &[u8], k: &[u8], n: &[u8], s: &[u8], d: &[u8], p: &[u8], tools: &[&[u8]]) {
        let mut g = B::new();
        for &t in tools {
            if t.is_empty() {
                continue;
            }
            let pp = self.p;
            let j = crate::sh::join;
            let mcp_json = p.ends_with(b"/.mcp.json") || (cfg!(windows) && p.ends_with(b"\\.mcp.json"));
            g = match (Llm::of(t), k) {
                (Some(Llm::Claude), b"skill") => if s == b"folder" { j(d, b".claude/settings.local.json") } else { j(&pp.claude_dir, b"settings.json") },
                (Some(Llm::Claude), b"mcp") => if mcp_json { j(d, b".claude/settings.local.json") } else { j(&pp.claude_dir, b"settings.json") },
                (Some(Llm::Claude), b"plugin") => j(&pp.claude_dir, b"settings.json"),
                (Some(Llm::Codex), b"skill" | b"plugin") => j(&pp.codex_dir, b"config.toml"),
                (Some(Llm::Codex), b"mcp") => p.to_vec(),
                (Some(Llm::Omp), b"skill") => j(&pp.omp_dir, b"config.yml"),
                (Some(Llm::Omp), b"mcp") => j(&pp.omp_dir, b"mcp.json"),
                (Some(Llm::Omp), b"plugin") => b"omp".to_vec(),
                (Some(Llm::Claude | Llm::Codex | Llm::Omp) | None, _) => g,
            };
            let dd = if d.is_empty() { b"-".to_vec() } else { d.to_vec() };
            self.rows.push([c.to_vec(), t.to_vec(), k.to_vec(), n.to_vec(), s.to_vec(), dd, p.to_vec(), g.clone()]);
        }
    }
    fn kit_if(&self, kind: &[u8], n: &[u8]) -> &'static [u8] {
        if self.st.get(kind, n).is_empty() {
            b"other"
        } else {
            b"kit"
        }
    }
}

/// block_dirs : the folders looked at
fn block_dirs(p: &Paths, conf: &[u8]) -> Vec<B> {
    let mut v: Vec<B> = crate::sync_codex::dirs_registered(conf);
    let hd = env("KIT_HOOK_DIR");
    if !hd.is_empty() {
        let o = Command::new("git").arg("-C").arg(bp(&hd)).args(["rev-parse", "--show-toplevel"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
        match o {
            // (Windows: git says C:/x; kit.ps1's Full-Path makes it C:\x, as the folder is named everywhere else)
            Ok(o) if o.status.success() => v.extend(crate::sh::lines(&o.stdout).map(|x| if cfg!(windows) { x.strip_suffix(b"\r").unwrap_or(x).iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect() } else { x.to_vec() })),
            _ => v.push(hd),
        }
    }
    let bl = crate::nf::read(bp(&cat(&[conf, b"/blocked.tsv"]))).unwrap_or_default();
    for l in records(&bl) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() >= 5 && f[4] != b"-" {
            v.push(f[4].to_vec());
        }
        if f.len() < 5 {
            v.push(B::new());
        }
    }
    let h = std::fs::canonicalize(bp(&p.home)).map(|x| crate::sync_files::pb(&x)).unwrap_or(p.home.clone());
    let mut o: Vec<B> = Vec::new();
    for d in v {
        if d.iter().all(|c| b" \t".contains(c)) || o.contains(&d) {
            continue;
        }
        o.push(d);
    }
    o.into_iter().filter(|d| is_dir(d) && *d != h && *d != p.home && d != b"/").collect()
}

/// the skills kit itself put in this folder: a tab's own (`<conf>/tabs/<id>`, its tab.tsv's items). A cell opened right in
/// that folder has it looked at like any other, and its role's skills were turned off as nobody's
fn tab_skills(conf: &[u8], d: &[u8]) -> Vec<B> {
    let real = |x: &std::path::Path| std::fs::canonicalize(x).ok();
    let tabs = real(&bp(&crate::sh::join(conf, b"tabs")));
    if tabs.is_none() || real(&bp(d)).and_then(|x| x.parent().map(|y| y.to_path_buf())) != tabs {
        return Vec::new();
    }
    crate::run::tab_items(d).into_iter().filter(|i| i.0 == b"skill").map(|i| i.1).collect()
}

/// block_scan's rows (CLASS TOOL KIND NAME SCOPE DIR PATH TARGET)
fn scan(p: &Paths, st: &State) -> Vec<[B; 8]> {
    let tc: &[u8] = if p.has_codex() { b"codex" } else { b"" };
    let to: &[u8] = if p.has_omp() { b"omp" } else { b"" };
    let mut s = Scan { p, st, rows: Vec::new() };
    for (d, n) in glob_skills(&crate::sh::join(&p.claude_dir, b"skills")) {
        let c = s.kit_if(b"skill", &n);
        s.blk(c, b"skill", &n, b"account", b"", &d, &[b"claude", to]);
    }
    let strip = |x: B| -> B { x.into_iter().filter(|&c| c != b'"').collect() };
    let org = strip(jget(&p.claude_json, b"oauthAccount.organizationUuid", b""));
    let typ = strip(jget(&p.claude_json, b"oauthAccount.organizationType", b""));
    let sy = crate::sh::join(&p.claude_dir, b"skills/synced");
    let mut sd: Vec<B> = crate::nf::read_dir(bp(&sy)).map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.first() != Some(&b'.')).collect()).unwrap_or_default();
    sd.sort();
    for b in sd {
        let d = crate::sh::join(&sy, &b);
        let f = crate::sh::join(&d, b"manifest.json");
        if !is_file(&f) {
            continue;
        }
        let admin = !org.is_empty() && b.starts_with(&cat(&[&org, b"_"])) && (crate::sh::index_of(&typ, b"team").is_some() || crate::sh::index_of(&typ, b"enterprise").is_some());
        let lv = doc(&f).map(|x| x.leaves()).unwrap_or_default();
        let (mut o, mut a): (Vec<B>, Vec<(B, B, B)>) = (Vec::new(), Vec::new());
        for l in crate::sh::lines(&lv) {
            let fs: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if fs.len() < 3 || fs[0] != b"skills" || (fs[2] != b"name" && fs[2] != b"source") {
                continue;
            }
            let mut v = fs.get(3).copied().unwrap_or(b"");
            v = v.strip_prefix(b"\"").unwrap_or(v);
            v = v.strip_suffix(b"\"").unwrap_or(v);
            if !o.iter().any(|x| x == fs[1]) {
                o.push(fs[1].to_vec());
            }
            a.retain(|(i, k, _)| !(i == fs[1] && k == fs[2]));
            a.push((fs[1].to_vec(), fs[2].to_vec(), v.to_vec()));
        }
        for i in o {
            let get = |k: &[u8]| a.iter().find(|(x, y, _)| *x == i && y == k).map(|t| t.2.clone()).unwrap_or_default();
            // read -r n src (IFS TAB): blanks around taken off
            let line = cat(&[&get(b"name"), b"\t", &get(b"source")]);
            let line: &[u8] = &line[line.iter().position(|&c| c != b'\t').unwrap_or(line.len())..];
            let (n, src) = match line.iter().position(|&c| c == b'\t') {
                Some(t) => {
                    let mut r = &line[t + 1..];
                    while r.first() == Some(&b'\t') {
                        r = &r[1..];
                    }
                    while r.last() == Some(&b'\t') {
                        r = &r[..r.len() - 1];
                    }
                    (line[..t].to_vec(), r.to_vec())
                }
                None => (line.to_vec(), B::new()),
            };
            if n.is_empty() {
                continue;
            }
            let c: &[u8] = if src.starts_with(b"anthropic") || admin { b"company" } else { b"other" };
            s.blk(c, b"skill", &n, b"account", b"", &crate::sh::join(&d, &n), &[b"claude"]);
        }
    }
    for m in admin_claude() {
        let m = &m[..];
        for (d, n) in glob_skills(&crate::sh::join(m, b".claude/skills")) {
            s.blk(b"company", b"skill", &n, b"account", b"", &d, &[b"claude"]);
        }
        let f = crate::sh::join(m, b"managed-mcp.json");
        if is_file(&f) {
            for n in keys(&f, b"mcpServers") {
                s.blk(b"company", b"mcp", &n, b"account", b"", &f, &[b"claude"]);
            }
        }
    }
    for dir in std::iter::once(crate::sh::join(&p.codex_dir, b"skills/.system")).chain(admin_codex().iter().map(|m| crate::sh::join(m, b"skills"))) {
        for (d, n) in glob_skills(&dir) {
            s.blk(b"company", b"skill", &n, b"account", b"", &d, &[tc, to]);
        }
    }
    for (d, n) in glob_skills(&crate::sh::join(&p.codex_dir, b"skills")) {
        s.blk(b"other", b"skill", &n, b"account", b"", &d, &[tc, to]);
    }
    for (d, n) in glob_skills(&crate::sh::join(&p.home, b".agents/skills")) {
        let c = s.kit_if(b"skill.agents", &n);
        s.blk(c, b"skill", &n, b"account", b"", &d, &[tc, to]);
    }
    for (d, n) in glob_skills(&crate::sh::join(&p.omp_dir, b"skills")) {
        s.blk(b"other", b"skill", &n, b"account", b"", &d, &[to]);
    }
    if is_file(&p.claude_json) {
        for n in keys(&p.claude_json, b"mcpServers") {
            let c = s.kit_if(b"mcp", &n);
            s.blk(c, b"mcp", &n, b"account", b"", &p.claude_json, &[b"claude", to]);
        }
    }
    for f in admin_codex().iter().flat_map(|m| [crate::sh::join(m, b"managed_config.toml"), crate::sh::join(m, b"config.toml")]) {
        let f = &f[..];
        if is_file(f) {
            for n in toml_mcp_names(f) {
                s.blk(b"company", b"mcp", &n, b"account", b"", f, &[tc]);
            }
        }
    }
    let cfg = crate::sh::join(&p.codex_dir, b"config.toml");
    if is_file(&cfg) {
        for n in toml_mcp_names(&cfg) {
            s.blk(b"other", b"mcp", &n, b"account", b"", &cfg, &[tc]);
        }
    }
    let om = crate::sh::join(&p.omp_dir, b"mcp.json");
    if is_file(&om) {
        for n in keys(&om, b"mcpServers") {
            let c = s.kit_if(b"mcp.omp", &n);
            s.blk(c, b"mcp", &n, b"account", b"", &om, &[to]);
        }
    }
    // plugins
    let f = crate::sh::join(&p.claude_dir, b"plugins/installed_plugins.json");
    if is_file(&f) {
        let kc = plugin_kits(st, b"claude");
        for n in keys(&f, b"plugins") {
            let c: &[u8] = match n.strip_suffix(b"@kit") {
                Some(x) if kc.iter().any(|k| k == x) => b"kit",
                _ => b"other",
            };
            s.blk(c, b"plugin", &n, b"account", b"", &f, &[b"claude"]);
        }
    }
    if !tc.is_empty() && is_file(&cfg) {
        for n in toml_tables(&cfg, b"plugins") {
            let c: &[u8] = match n.strip_suffix(b"@kit") {
                Some(x) if !st.get(b"plugin.codex", x).is_empty() => b"kit",
                _ => b"other",
            };
            s.blk(c, b"plugin", &n, b"account", b"", &cfg, &[b"codex"]);
        }
    }
    let f = crate::sh::join(&p.home, b".omp/plugins/installed_plugins.json");
    if !to.is_empty() && is_file(&f) && crate::sh::in_path("omp").is_some() {
        let lv = doc(&f).map(|x| x.leaves()).unwrap_or_default();
        for n in keys(&f, b"plugins") {
            let off = crate::sh::lines(&lv).any(|l| {
                let fs: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                fs.len() >= 5 && fs[0] == b"plugins" && fs[1] == &n[..] && fs[2] == b"1" && fs[3] == b"enabled" && fs[4] == b"false"
            });
            if off {
                continue;
            }
            let c: &[u8] = match n.strip_suffix(b"@kit") {
                Some(x) if !st.get(b"plugin.omp", x).is_empty() => b"kit",
                _ => b"other",
            };
            s.blk(c, b"plugin", &n, b"account", b"", &f, &[b"omp"]);
        }
    }
    for d in block_dirs(p, &p.conf) {
        let tracked: Vec<B> = Command::new("git")
            .arg("-C")
            .arg(bp(&d))
            .args(["ls-files", "--", ".claude/skills", ".agents/skills", ".codex/skills", ".omp/skills", ".mcp.json", ".codex/config.toml", ".omp/mcp.json"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| crate::sh::lines(&o.stdout).map(|x| x.to_vec()).collect())
            .unwrap_or_default();
        let tr = |k: &[u8]| tracked.iter().any(|x| x == k);
        let own = tab_skills(&p.conf, &d);
        for (sub, kk, ts) in [(&b".claude"[..], &b"skill"[..], [&b"claude"[..], to]), (b".agents", b"skill.agents", [tc, to]), (b".codex", b"", [tc, b""]), (b".omp", b"", [to, b""])] {
            for (sd, n) in glob_skills(&crate::sh::join(&crate::sh::join(&d, sub), b"skills")) {
                let k = cat(&[sub, b"/skills/", &n, b"/SKILL.md"]);
                let c: &[u8] = if !kk.is_empty() && !st.get(&cat(&[b"dir:", &d, b":", kk]), &n).is_empty() || sub == b".claude" && own.contains(&n) {
                    b"kit"
                } else if tr(&k) {
                    b"company"
                } else {
                    b"other"
                };
                s.blk(c, b"skill", &n, b"folder", &d, &sd, &ts);
            }
        }
        let f = crate::sh::join(&d, b".mcp.json");
        if is_file(&f) {
            for n in keys(&f, b"mcpServers") {
                let c: &[u8] = if !st.get(&cat(&[b"dir:", &d, b":mcp"]), &n).is_empty() {
                    b"kit"
                } else if tr(b".mcp.json") {
                    b"company"
                } else {
                    b"other"
                };
                s.blk(c, b"mcp", &n, b"folder", &d, &f, &[b"claude", to]);
            }
        }
        let f = crate::sh::join(&d, b".codex/config.toml");
        if is_file(&f) {
            for n in toml_mcp_names(&f) {
                let c: &[u8] = if tr(b".codex/config.toml") { b"company" } else { b"other" };
                s.blk(c, b"mcp", &n, b"folder", &d, &f, &[tc]);
            }
        }
        let f = crate::sh::join(&d, b".omp/mcp.json");
        if is_file(&f) {
            for n in keys(&f, b"mcpServers") {
                let c: &[u8] = if tr(b".omp/mcp.json") { b"company" } else { b"other" };
                s.blk(c, b"mcp", &n, b"folder", &d, &f, &[to]);
            }
        }
        if is_file(&p.claude_json) {
            // (Windows: the folder as Claude writes it too, with /; kit.ps1's)
            let mut pks = vec![d.clone()];
            if cfg!(windows) && d.contains(&b'\\') {
                pks.push(d.iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect());
            }
            let mut seen: Vec<B> = Vec::new();
            for pk in pks {
                for n in keys(&p.claude_json, &cat(&[b"projects\t", &pk, b"\tmcpServers"])) {
                    if !seen.contains(&n) {
                        seen.push(n.clone());
                        s.blk(b"other", b"mcp", &n, b"folder", &d, &p.claude_json, &[b"claude"]);
                    }
                }
            }
        }
    }
    s.rows
}
/// plugin_kits TOOL
pub(crate) fn plugin_kits(st: &State, t: &[u8]) -> Vec<B> {
    let d = crate::nf::read(&st.0).unwrap_or_default();
    let tk = cat(&[b"plugin.", t]);
    let mut o: Vec<B> = Vec::new();
    for l in records(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let k = f[0];
        if k == &tk[..] || (k.starts_with(b"dir:") && k.ends_with(&cat(&[b":", &tk]))) {
            o.push(f.get(1).copied().unwrap_or(b"").to_vec());
        }
        if does(t, Llm::mcp_as_plugin) && (k == b"mcp.claude" || (k.starts_with(b"dir:") && k.ends_with(b":mcp.claude"))) {
            o.push(f.get(2).copied().unwrap_or(b"").to_vec());
        }
    }
    let mut u: Vec<B> = Vec::new();
    for x in o {
        if !u.contains(&x) {
            u.push(x);
        }
    }
    u
}
/// block_plan's rows: TOOL KIND NAME SCOPE DIR PATH TARGET
fn plan(rows: &[[B; 8]]) -> Vec<[B; 7]> {
    let keep: Vec<(&B, &B, &B)> = rows.iter().filter(|r| r[0] != b"other").map(|r| (&r[1], &r[2], &r[3])).collect();
    let mut seen: Vec<(&B, &B, &B, &B)> = Vec::new();
    let mut o = Vec::new();
    for r in rows {
        if r[0] != b"other" || keep.contains(&(&r[1], &r[2], &r[3])) {
            continue;
        }
        let u = (&r[1], &r[2], &r[3], &r[7]);
        if seen.contains(&u) {
            continue;
        }
        seen.push(u);
        o.push([r[1].clone(), r[2].clone(), r[3].clone(), r[4].clone(), r[5].clone(), r[6].clone(), r[7].clone()]);
    }
    o
}

/// kit-rs block-plan : block_plan's lines
pub fn plan_main() -> i32 {
    let p = Paths::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let mut o = B::new();
    for r in plan(&scan(&p, &st)) {
        o.extend_from_slice(&r.join(&b'\t'));
        o.push(b'\n');
    }
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(&o).and_then(|_| so.flush());
    0
}

// ---------- sync_blocks ----------
struct W<'a> {
    st: &'a State,
    ck: Ck,
}
fn say_line(p: &Paths, t: &[u8], k: &[u8], n: &[u8], path: &[u8]) -> B {
    let tn = Llm::of(t).map_or(t, |l| l.said().as_bytes());
    let hp = crate::sh::join(&p.home, b"");
    let pp = match path.strip_prefix(&hp[..]) {
        Some(r) => cat(&[b"~", &hp[hp.len() - 1..], r]), // (~/, Windows: ~\, kit.ps1's)
        None => path.to_vec(),
    };
    cat(&[b"  ", tn, b" ", k, b" ", n, "（".as_bytes(), &pp, "）".as_bytes()])
}
fn json_strs(f: &[u8], path: &[u8]) -> Vec<B> {
    let Some(d) = doc(f) else { return Vec::new() };
    let k: Vec<&[u8]> = path.split(|&c| c == b'.').collect();
    let lv = d.leaves();
    crate::sh::lines(&lv)
        .filter_map(|l| {
            let fs: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            (fs.len() == k.len() + 2 && fs[..k.len()] == k[..] && fs[fs.len() - 1].first() == Some(&b'"')).then(|| fs[fs.len() - 1].to_vec())
        })
        .collect()
}
impl W<'_> {
    fn ks(n: &[&[u8]]) -> B {
        n.join(KS)
    }
    /// block_was TOOL KIND NAME TARGET
    fn was(&mut self, t: &[u8], k: &[u8], n: &[u8], g: &[u8]) -> B {
        let base = g.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(g);
        let v: B = match (Llm::of(t), k) {
            (Some(Llm::Claude), b"skill") => jget(g, &Self::ks(&[b"skillOverrides", n]), KS),
            (Some(Llm::Claude), b"mcp") if base == b"settings.json" => {
                let x: B = jget(g, b"deniedMcpServers", b"").into_iter().filter(|c| !b" \t\r\n".contains(c)).collect();
                if crate::sh::index_of(&x, &cat(&[b"{\"serverName\":", &json_str(n), b"}"])).is_some() { b"has".to_vec() } else { B::new() }
            }
            (Some(Llm::Claude), b"mcp") => if json_strs(g, b"disabledMcpjsonServers").contains(&json_str(n)) { b"has".to_vec() } else { B::new() },
            (Some(Llm::Claude), b"plugin") => jget(g, &Self::ks(&[b"enabledPlugins", n]), KS),
            (Some(Llm::Codex), b"mcp") => toml_enabled(g, &cat(&[b"mcp_servers.", n]), None).unwrap_or_default(),
            (Some(Llm::Codex), b"plugin") => toml_enabled(g, &cat(&[b"plugins.", n]), None).unwrap_or_default(),
            (Some(Llm::Omp), b"skill") => if self.ck.yget(g, b"disabledExtensions").iter().any(|x| *x == cat(&[b"skill:", n])) { b"has".to_vec() } else { B::new() },
            (Some(Llm::Omp), b"mcp") => if json_strs(g, b"disabledServers").contains(&json_str(n)) { b"has".to_vec() } else { B::new() },
            (Some(Llm::Claude | Llm::Codex | Llm::Omp) | None, _) => B::new(),
        };
        if v.is_empty() { b"none".to_vec() } else { v }
    }
    /// block_json FILE OP PATH [VALUE]
    fn bjson(&self, g: &[u8], op: &[u8], path: &[u8], val: Option<&[u8]>) -> R<()> {
        if !is_file(g) {
            self.st.set(b"made", g, Some(b"1"));
        }
        let ops = match val {
            Some(v) => cat(&[op, b"\t", path, b"\t", v, b"\n"]),
            None => cat(&[op, b"\t", path, b"\n"]),
        };
        Edit { f: bp(g), code: crate::claude::STOP }.apply_sep(&ops, KS) // (json_edit: a file it cannot edit stops kit)
    }
    fn prune(&self, g: &[u8], path: &[u8]) -> R<()> {
        if !is_file(g) {
            return Ok(());
        }
        let v: B = jget(g, path, b"").into_iter().filter(|c| !b" \n".contains(c)).collect();
        if v == b"[]" || v == b"{}" {
            Edit { f: bp(g), code: crate::claude::STOP }.apply(&cat(&[b"del\t", path, b"\n"]))?;
        }
        Ok(())
    }
    fn toml_set(&self, g: &[u8], t: &[u8], v: &[u8]) -> bool {
        match toml_enabled(g, t, Some(v)) {
            Some(n) => crate::sync_files::block_write(g, &n).is_ok(),
            None => false,
        }
    }
    fn omp_plugin(&self, a: &[&[u8]]) -> bool {
        // plugin_run omp plugin ...
        let (ok, said) = crate::os::run_both(a, None).unwrap_or((false, B::new()));
        if ok {
            return true;
        }
        let said = chomp(said);
        let ls: Vec<&[u8]> = said.split(|&c| c == b'\n').filter(|l| l.iter().any(|c| !b" \t".contains(c))).collect();
        let tail: B = ls[ls.len().saturating_sub(2)..].iter().flat_map(|l| cat(&[l, b" "])).collect();
        let h = cat(&[a[0], b" ", a[1], b" ", a[2], b" ", a[3]]);
        let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", &h, " 沒成功：".as_bytes(), &tail, b"\n"]));
        false
    }
    /// block_do TOOL KIND NAME TARGET NEW : false when it could not
    fn bdo(&mut self, t: &[u8], k: &[u8], n: &[u8], g: &[u8], new: bool) -> R<bool> {
        let base = g.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(g); // (Windows: ~\.claude\settings.json)
        match (Llm::of(t), k) {
            (Some(Llm::Claude), b"skill") => {
                if jget(g, &Self::ks(&[b"skillOverrides", n]), KS) != b"\"off\"" {
                    self.bjson(g, b"set", &Self::ks(&[b"skillOverrides", n]), Some(b"\"off\""))?;
                }
            }
            (Some(Llm::Claude), b"mcp") if base == b"settings.json" => {
                if self.was(t, k, n, g) != b"has" {
                    self.bjson(g, b"addjson", b"deniedMcpServers", Some(&cat(&[b"{\"serverName\":", &json_str(n), b"}"])))?;
                }
            }
            (Some(Llm::Claude), b"mcp") => {
                if self.was(t, k, n, g) != b"has" {
                    self.bjson(g, b"addstr", b"disabledMcpjsonServers", Some(n))?;
                }
            }
            (Some(Llm::Claude), b"plugin") => {
                if jget(g, &Self::ks(&[b"enabledPlugins", n]), KS) != b"false" {
                    self.bjson(g, b"set", &Self::ks(&[b"enabledPlugins", n]), Some(b"false"))?;
                }
            }
            (Some(Llm::Codex), b"skill") => {}
            (Some(Llm::Codex), b"mcp" | b"plugin") => {
                let tb = cat(&[if k == b"mcp" { &b"mcp_servers."[..] } else { b"plugins." }, n]);
                if toml_enabled(g, &tb, None).as_deref() != Some(b"false") {
                    return Ok(self.toml_set(g, &tb, b"false"));
                }
            }
            (Some(Llm::Omp), b"skill") => {
                if self.was(t, k, n, g) != b"has" {
                    if !is_file(g) {
                        self.st.set(b"made", g, Some(b"1"));
                    }
                    let v = cat(&[b"skill:", n]);
                    let d = crate::nf::read(bp(g)).unwrap_or_default();
                    let Some(x) = yaml_list_add(&d, b"disabledExtensions", &v) else {
                        let _ = std::io::stderr().lock().write_all(&cat(&["kit: 看不懂 ".as_bytes(), g, " 的 disabledExtensions，請自己把 ".as_bytes(), &v, " 加進去\n".as_bytes()]));
                        return Ok(false);
                    };
                    // tmp + rename as bash's yaml_list_add: a crash mid-write never leaves a list with the block gone
                    crate::sync_files::clear_tmp(&bp(g), b".tmp.");
                    let tmp = bp(&cat(&[g, format!(".tmp.{}", std::process::id()).as_bytes()]));
                    let put = crate::nf::write(&tmp, &x).and_then(|_| crate::nf::rename(&tmp, bp(g))).is_ok();
                    if put {
                        crate::sync_files::wrote();
                    }
                    let (l, _) = crate::check::yaml(g, &x, false);
                    if !put || !crate::sync_mcp::yget(&l, b"disabledExtensions").contains(&v) {
                        let _ = std::io::stderr().lock().write_all(&cat(&["kit: 加進 ".as_bytes(), g, " 的 disabledExtensions 沒成功，請自己把 ".as_bytes(), &v, " 加進去\n".as_bytes()]));
                        return Ok(false);
                    }
                }
            }
            (Some(Llm::Omp), b"mcp") => {
                if self.was(t, k, n, g) != b"has" {
                    self.bjson(g, b"addstr", b"disabledServers", Some(n))?;
                }
            }
            (Some(Llm::Omp), b"plugin") => {
                if new {
                    return Ok(self.omp_plugin(&[b"omp", b"plugin", b"disable", b"--scope", b"user", n]));
                }
            }
            (Some(Llm::Claude | Llm::Codex | Llm::Omp) | None, _) => {}
        }
        Ok(true)
    }
    /// block_undo TOOL KIND NAME TARGET PREV : false when it could not
    fn undo(&mut self, t: &[u8], k: &[u8], n: &[u8], g: &[u8], pv: &[u8]) -> R<bool> {
        if g != b"omp" && !is_file(g) {
            return Ok(true);
        }
        let base = g.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(g);
        match (Llm::of(t), k) {
            (Some(Llm::Claude), b"skill") | (Some(Llm::Claude), b"plugin") => {
                let (top, off): (&[u8], &[u8]) = if k == b"skill" { (b"skillOverrides", b"\"off\"") } else { (b"enabledPlugins", b"false") };
                if jget(g, &Self::ks(&[top, n]), KS) != off {
                    return Ok(true);
                }
                if pv == b"none" {
                    self.bjson(g, b"del", &Self::ks(&[top, n]), None)?;
                    self.prune(g, top)?;
                } else {
                    self.bjson(g, b"set", &Self::ks(&[top, n]), Some(pv))?;
                }
            }
            (Some(Llm::Claude), b"mcp") if base == b"settings.json" => {
                if pv != b"has" {
                    self.bjson(g, b"rmjson", b"deniedMcpServers", Some(&cat(&[b"{\"serverName\":", &json_str(n), b"}"])))?;
                    self.prune(g, b"deniedMcpServers")?;
                }
            }
            (Some(Llm::Claude), b"mcp") => {
                if pv != b"has" {
                    self.bjson(g, b"rmstr", b"disabledMcpjsonServers", Some(n))?;
                    self.prune(g, b"disabledMcpjsonServers")?;
                }
            }
            (Some(Llm::Codex), b"skill") => {}
            (Some(Llm::Codex), b"mcp" | b"plugin") => {
                let tb = cat(&[if k == b"mcp" { &b"mcp_servers."[..] } else { b"plugins." }, n]);
                if toml_enabled(g, &tb, None).as_deref() == Some(b"false") {
                    self.toml_set(g, &tb, pv);
                }
            }
            (Some(Llm::Omp), b"skill") => {
                if pv != b"has" && is_file(g) {
                    let d = crate::nf::read(bp(g)).unwrap_or_default();
                    let n2 = yaml_list_rm(&d, b"disabledExtensions", &cat(&[b"skill:", n]));
                    crate::sync_files::clear_tmp(&bp(g), b".tmp.");
                    let tmp = bp(&cat(&[g, format!(".tmp.{}", std::process::id()).as_bytes()]));
                    if crate::nf::write(&tmp, &n2).is_ok() && crate::nf::rename(&tmp, bp(g)).is_ok() {
                        crate::sync_files::wrote();
                    }
                }
                let empty = std::fs::metadata(bp(g)).map(|m| m.len() == 0).unwrap_or(true);
                if empty && !self.st.get(b"made", g).is_empty() {
                    let _ = crate::nf::remove_file(bp(g));
                    self.st.del(b"made", g);
                }
            }
            (Some(Llm::Omp), b"mcp") => {
                if pv != b"has" {
                    self.bjson(g, b"rmstr", b"disabledServers", Some(n))?;
                    self.prune(g, b"disabledServers")?;
                }
            }
            (Some(Llm::Omp), b"plugin") => {
                if crate::sh::in_path("omp").is_none() {
                    return Ok(true);
                }
                if !self.omp_plugin(&[b"omp", b"plugin", b"enable", b"--scope", b"user", n]) {
                    return Ok(false);
                }
            }
            (Some(Llm::Claude | Llm::Codex | Llm::Omp) | None, _) => {}
        }
        if g.ends_with(b".json") {
            drop_made(self.st, g);
        }
        if g.ends_with(b"/.claude/settings.local.json") || (cfg!(windows) && g.ends_with(b"\\.claude\\settings.local.json")) {
            if !is_file(g) {
                let _ = crate::nf::remove_dir(bp(&g[..g.len() - b"/settings.local.json".len()]));
            }
        }
        Ok(true)
    }
}
/// still_there PATH NAME
fn still_there(p: &[u8], n: &[u8]) -> bool {
    p.is_empty() || is_dir(p) || (is_file(p) && crate::nf::read(bp(p)).is_ok_and(|d| crate::sh::index_of(&d, n).is_some()))
}

/// kit-rs sync-blocks (KIT_PLAN: block_plan's rows)
pub fn sync_main() -> i32 {
    match sync_run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

/// read -r a b c ... (IFS TAB): fields, the last one the rest; tabs around each taken off
pub(crate) fn read_tab(l: &[u8], n: usize) -> Vec<B> {
    let mut r = l;
    let mut o = Vec::new();
    for i in 0..n {
        while r.first() == Some(&b'\t') {
            r = &r[1..];
        }
        if i == n - 1 {
            let mut x = r;
            while x.last() == Some(&b'\t') {
                x = &x[..x.len() - 1];
            }
            o.push(x.to_vec());
            break;
        }
        match r.iter().position(|&c| c == b'\t') {
            Some(t) => {
                o.push(r[..t].to_vec());
                r = &r[t + 1..];
            }
            None => {
                o.push(r.to_vec());
                r = b"";
            }
        }
    }
    o
}

/// blocked.tsv's rows (read -r, IFS TAB, 8 fields)
fn old_rows(bf: &[u8]) -> Vec<Vec<B>> {
    let old_s = chomp(crate::nf::read(bp(bf)).unwrap_or_default());
    if old_s.is_empty() { Vec::new() } else { old_s.split(|&c| c == b'\n').map(|l| read_tab(l, 8)).collect() }
}
/// what bash would do its own way, on PLAN's rows and blocked.tsv's: a settings file json.awk cannot read, a yaml with an
/// error (said), a list kit cannot add to: Err before anything is written
fn odd(plan: &[Vec<B>], old: &[Vec<B>], ck: &mut Ck) -> R<()> {
    for r in plan.iter().chain(old.iter()) {
        let g = r.get(6).cloned().unwrap_or_default();
        if g.ends_with(b".json") && is_file(&g) && doc(&g).is_none() {
            return Err(C);
        }
        if r[1] == b"skill" && does(&r[0], Llm::blocks_in_yaml) {
            ck.yget(&g, b"disabledExtensions");
            let d = crate::nf::read(bp(&g)).unwrap_or_default();
            if is_file(&g) && yaml_list_add(&d, b"disabledExtensions", b"x").is_none() {
                return Err(C);
            }
        }
    }
    if !ck.err.is_empty() {
        return Err(C);
    }
    Ok(())
}
/// sync_blocks "" (kit uninstall): true when kit-rs's sync-blocks would say 3 on blocked.tsv as it is
pub(crate) fn blocked_odd(conf: &[u8]) -> bool {
    odd(&[], &old_rows(&cat(&[conf, b"/blocked.tsv"])), &mut Ck::from_env()).is_err()
}
/// drop_made FILE : a JSON file kit made that is empty again goes away
pub(crate) fn drop_made(st: &State, g: &[u8]) {
    if st.get(b"made", g).is_empty() {
        return;
    }
    if is_file(g) && crate::nf::read(bp(g)).map(|d| d.into_iter().filter(|c| !b" \t\r\n".contains(c)).collect::<B>() == b"{}").unwrap_or(false) {
        let _ = crate::nf::remove_file(bp(g));
        let _ = crate::nf::remove_file(bp(&cat(&[g, b".kit-backup"])));
        st.del(b"made", g);
    }
    if !is_file(g) {
        st.del(b"made", g);
    }
}

fn sync_run() -> R<()> {
    let p = Paths::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let plan_s = env("KIT_PLAN");
    let plan: Vec<Vec<B>> = crate::sh::lines(&plan_s).map(|l| read_tab(l, 7)).filter(|r| !r[0].is_empty()).collect();
    let bf = crate::sh::join(&p.conf, b"blocked.tsv");
    let old = old_rows(&bf);
    // (a settings JSON json.awk cannot read: json_edit's words and stop, Edit's; a list kit cannot add to: said, that row
    // kept for next time, as bash's subshell; a yaml error: said, after)
    let ck = Ck::from_env();
    let _ = crate::nf::create_dir_all(bp(&p.conf));
    let mut w = W { st: &st, ck };
    let has = |t: &[u8], k: &[u8], n: &[u8], g: &[u8]| plan.iter().any(|r| r[0] == t && r[1] == k && r[2] == n && r.get(6).map(|x| &x[..]) == Some(g));
    let mut out = B::new();
    let (mut new, mut back, mut gone) = (B::new(), B::new(), B::new());
    // blocked.tsv kept true as it goes (a crash, or bash after it, still knows what was there before kit turned it off):
    // a new row written before kit turns it off, an old one taken out once put back; the last write in bash's order
    let mut cur: Vec<B> = old.iter().filter(|r| !r[0].is_empty()).map(|r| r.join(&b'\t')).collect();
    let keep = |cur: &[B]| {
        crate::sync_files::clear_tmp(&bp(&bf), b".rs");
        let t = bp(&cat(&[&bf, format!(".rs{}", std::process::id()).as_bytes()]));
        let d: B = cur.iter().flat_map(|l| cat(&[l, b"\n"])).collect();
        if crate::nf::write(&t, &d).and_then(|_| crate::nf::rename(&t, bp(&bf))).is_ok() {
            crate::sync_files::wrote();
        }
    };
    for r in &old {
        if r.len() < 8 || r[0].is_empty() {
            continue;
        }
        let (t, k, n, pth, g, v) = (&r[0], &r[1], &r[2], &r[5], &r[6], &r[7]);
        if has(t, k, n, g) {
            continue;
        }
        // (from here on, written: an edit that fails is that row's, kept for next time as bash does, never a 3)
        if w.undo(t, k, n, g, v).unwrap_or(false) {
            let j = r.join(&b'\t');
            cur.retain(|x| *x != j);
            keep(&cur);
            let l = cat(&[&say_line(&p, t, k, n, pth), b"\n"]);
            if still_there(pth, n) {
                back.extend_from_slice(&l);
            } else {
                gone.extend_from_slice(&l);
            }
        } else {
            out.extend_from_slice(&cat(&[&r.join(&b'\t'), b"\n"]));
        }
    }
    for r in &plan {
        let (t, k, n, pth, g) = (&r[0], &r[1], &r[2], &r[5], &r[6]);
        let prev = old.iter().find(|o| o.len() >= 8 && o[0] == *t && o[1] == *k && o[2] == *n && o[6] == *g).map(|o| o[7].clone());
        let v = match prev {
            Some(v) => {
                if !w.bdo(t, k, n, g, false).unwrap_or(false) {
                    continue;
                }
                v
            }
            None => {
                let v = w.was(t, k, n, g);
                let j = cat(&[&r[..7].join(&b'\t'), b"\t", &v]);
                cur.push(j.clone());
                keep(&cur);
                if !w.bdo(t, k, n, g, true).unwrap_or(false) {
                    cur.retain(|x| *x != j);
                    continue;
                }
                new.extend_from_slice(&cat(&[&say_line(&p, t, k, n, pth), b"\n"]));
                v
            }
        };
        out.extend_from_slice(&cat(&[&r[..7].join(&b'\t'), b"\t", &v, b"\n"]));
    }
    if out.is_empty() {
        let _ = crate::nf::remove_file(bp(&bf));
    } else {
        crate::sync_files::clear_tmp(&bp(&bf), b".rs");
        let t = bp(&cat(&[&bf, format!(".rs{}", std::process::id()).as_bytes()]));
        match crate::nf::write(&t, &out).and_then(|_| crate::nf::rename(&t, bp(&bf))) {
            Ok(()) => crate::sync_files::wrote(),
            Err(e) => {
                let _ = crate::nf::remove_file(&t);
                let _ = writeln!(std::io::stderr(), "kit: 寫不進 {}：{e}", String::from_utf8_lossy(&bf));
            }
        }
    }
    crate::sync_files::said(&mut w.ck);
    let say = |m: B| {
        if env("QUIET").is_empty() {
            let mut so = std::io::stdout().lock();
            let _ = so.write_all(&cat(&[&m, b"\n"])).and_then(|_| so.flush());
        }
    };
    if !new.is_empty() {
        say(cat(&["kit：這些不是 kit 放的、也不是公司的，已經讓工具不載入（檔案沒動）：\n".as_bytes(), &new, "要用的話收進 kit：有原本網址的用  kit collect <網址>，沒有的用  kit new skill <名字> --from <資料夾>，再  kit add。被擋下的都列在  kit list --json  的 blocked。".as_bytes()]));
    }
    if !back.is_empty() {
        say(cat(&["kit：這些現在是 kit 的或公司的，不再擋：\n".as_bytes(), back.strip_suffix(b"\n").unwrap_or(&back)]));
    }
    if !gone.is_empty() {
        say(cat(&["kit：這些已經刪掉了，不用再擋：\n".as_bytes(), gone.strip_suffix(b"\n").unwrap_or(&gone)]));
    }
    Ok(())
}

#[cfg(test)]
mod t {
    #[test]
    fn yaml_lists() {
        assert_eq!(super::yaml_list_add(b"a: 1\n", b"k", b"v").unwrap(), b"a: 1\nk: [v]\n");
        assert_eq!(super::yaml_list_add(b"k: [x]\n", b"k", b"v").unwrap(), b"k: [x, v]\n");
        assert_eq!(super::yaml_list_add(b"k:\n  - x\nb: 1\n", b"k", b"v").unwrap(), b"k:\n  - x\n  - v\nb: 1\n");
        assert!(super::yaml_list_add(b"k: [x\n", b"k", b"v").is_none());
        assert_eq!(super::yaml_list_rm(b"k: [x, v]\n", b"k", b"v"), b"k: [x]\n");
        assert_eq!(super::yaml_list_rm(b"k:\n  - v\nb: 1\n", b"k", b"v"), b"b: 1\n");
    }
    #[test]
    fn toml_enabled() {
        let f = std::env::temp_dir().join(format!("kit-te-{}", std::process::id()));
        crate::nf::write(&f, "[mcp_servers.a]\ncommand = \"x\"\n\n[other]\n").unwrap();
        let fb = f.as_os_str().as_encoded_bytes().to_vec();
        assert_eq!(super::toml_enabled(&fb, b"mcp_servers.a", None).unwrap(), b"none");
        assert_eq!(super::toml_enabled(&fb, b"mcp_servers.a", Some(b"false")).unwrap(), b"[mcp_servers.a]\ncommand = \"x\"\nenabled = false\n\n[other]\n");
        assert!(super::toml_enabled(&fb, b"mcp_servers.b", None).is_none());
        let _ = crate::nf::remove_file(&f);
    }
}
