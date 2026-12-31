//! kit sync's instruction files (unix/kit's apply_rules: set_rules, rules_body, py_hint, item_file) and the block writers
//! they and Codex's config.toml share (replace_block, replace_top_block, toml_user): the same bytes bash's awk writes.
//! Worked out in memory first: what it cannot read is said (exit 1) before anything is written.
use crate::card::B;
use crate::check::{is_file, Ck};
use crate::items::State;
use std::path::{Path, PathBuf};

pub(crate) type R<T> = Result<T, &'static str>;

pub(crate) fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
pub(crate) fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
pub(crate) fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
pub(crate) fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
pub(crate) fn is_dir(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_dir())
}
/// $(...): the new lines at its end taken off
pub(crate) fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}

pub const BEGIN_MARK: &[u8] = b"<!-- agentkit:begin (managed by kit, do not edit) -->";
pub const END_MARK: &[u8] = b"<!-- agentkit:end -->";
pub const TOML_BEGIN: &[u8] = b"# agentkit:begin (managed by kit, do not edit)";
pub const TOML_END: &[u8] = b"# agentkit:end";
pub const TOP_BEGIN: &[u8] = b"# agentkit:top:begin (managed by kit, do not edit)";
pub const TOP_END: &[u8] = b"# agentkit:top:end";

/// unix/kit's paths: KIT_CONF, CLAUDE_DIR, CLAUDE_JSON, CODEX_DIR, OMP_DIR, AGENTS_SKILLS
pub struct Paths {
    pub home: B,
    pub conf: B,
    pub claude_dir: B,
    pub claude_json: B,
    pub codex_dir: B,
    pub omp_dir: B,
}
impl Paths {
    pub fn from_env() -> Paths {
        let home = env("HOME");
        let conf = pb(&crate::Kit::from_env().conf);
        let cd = env("CLAUDE_CONFIG_DIR");
        let j = crate::sh::join;
        let (claude_dir, claude_json) = if cd.is_empty() { (j(&home, b".claude"), j(&home, b".claude.json")) } else { (cd.clone(), j(&cd, b".claude.json")) };
        let ch = env("CODEX_HOME");
        let codex_dir = if ch.is_empty() { j(&home, b".codex") } else { ch };
        let od = env("PI_CODING_AGENT_DIR");
        let omp_dir = if od.is_empty() { j(&home, b".omp/agent") } else { od };
        Paths { home, conf, claude_dir, claude_json, codex_dir, omp_dir }
    }
    pub fn has_codex(&self) -> bool {
        is_dir(&self.codex_dir) || crate::sh::in_path("codex").is_some()
    }
    pub fn has_omp(&self) -> bool {
        is_dir(&self.omp_dir) || is_dir(&crate::sh::join(&self.home, b".omp")) || crate::sh::in_path("omp").is_some()
    }
}

/// awk's records: lines without their new line (one at the very end makes none)
pub(crate) fn records(d: &[u8]) -> Vec<&[u8]> {
    if d.is_empty() {
        return Vec::new();
    }
    let d = d.strip_suffix(b"\n").unwrap_or(d);
    d.split(|&c| c == b'\n').collect()
}
fn plain_of(l: &[u8]) -> (&[u8], bool) {
    match l.strip_suffix(b"\r") {
        Some(p) => (p, true),
        None => (l, false),
    }
}
/// KIT_BLOCK as the awk takes it: CRLF made LF, a new line at its end, LF made CRLF in a CRLF file
fn block_body(body: &[u8], cr: bool) -> B {
    let mut b = B::new();
    let mut i = 0;
    while i < body.len() {
        if body[i] == b'\r' && body.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        b.push(body[i]);
        i += 1;
    }
    if !b.is_empty() && b.last() != Some(&b'\n') {
        b.push(b'\n');
    }
    if cr {
        let mut o = B::new();
        for c in b {
            if c == b'\n' {
                o.push(b'\r');
            }
            o.push(c);
        }
        b = o;
    }
    b
}
/// the keys kit writes in the top block of Codex's config.toml, one line each
pub(crate) const TOP_KEYS: [&[u8]; 2] = [b"project_root_markers", b"model_post_turn_compact_threshold_percent"];
/// (#693) Codex takes a key it removes out with the comment lines over it: the top block's end, when that key was the first one
/// under it (approvals_reviewer, 12/31: kit did not touch the file any more, and read all of it as its own). The end put back
/// after kit's own keys
pub(crate) fn top_closed(d: B) -> B {
    let l: Vec<&[u8]> = records(&d).into_iter().map(|r| plain_of(r).0).collect();
    let Some(i) = l.iter().position(|x| *x == TOP_BEGIN).filter(|&i| !l[i..].contains(&TOP_END)) else { return d };
    let own = |x: &[u8]| TOP_KEYS.iter().any(|k| x.strip_prefix(*k).is_some_and(|r| r.trim_ascii_start().starts_with(b"=")));
    let n = i + 1 + l[i + 1..].iter().take_while(|x| own(x)).count();
    let r = records(&d);
    let end = cat(&[TOP_END, if plain_of(r[i]).1 { b"\r" } else { b"" }]);
    cat(&[&[&r[..n], &[&end], &r[n..]].concat().join(&b'\n'), b"\n"])
}
/// replace_block's awk (top: replace_top_block's): the new bytes, or None (a begin without an end)
pub(crate) fn block_text(d: &[u8], b: &[u8], e: &[u8], body: &[u8], top: bool) -> Option<B> {
    let (mut skip, mut after, mut crlf) = (false, false, false);
    let mut lines: Vec<(&[u8], &[u8])> = Vec::new();
    for r in records(d) {
        let (l, c) = plain_of(r);
        crlf |= c;
        if l == b {
            skip = true;
            continue;
        }
        if l == e {
            skip = false;
            after = top;
            continue;
        }
        if after {
            after = false;
            if l.is_empty() {
                continue;
            }
        }
        if !skip {
            lines.push((r, l));
        }
    }
    if skip {
        return None;
    }
    let cr: &[u8] = if crlf { b"\r" } else { b"" };
    let body = block_body(body, crlf);
    let mut o = B::new();
    if top {
        if !body.is_empty() {
            o.extend_from_slice(&cat(&[b, cr, b"\n", &body, e, cr, b"\n"]));
            if !lines.is_empty() {
                o.extend_from_slice(&cat(&[cr, b"\n"]));
            }
        }
        for (r, _) in &lines {
            o.extend_from_slice(&cat(&[r, b"\n"]));
        }
    } else {
        while lines.last().is_some_and(|(_, l)| l.is_empty()) {
            lines.pop();
        }
        for (r, _) in &lines {
            o.extend_from_slice(&cat(&[r, b"\n"]));
        }
        if !body.is_empty() {
            if !lines.is_empty() {
                o.extend_from_slice(&cat(&[cr, b"\n"]));
            }
            o.extend_from_slice(&cat(&[b, cr, b"\n", &body, e, cr, b"\n"]));
        }
    }
    Some(o)
}
/// what replace_block will do with FILE: None (nothing: no file and no block), Some(Err(warning)), Some(Ok(new bytes))
pub(crate) fn block_plan(f: &[u8], b: &[u8], e: &[u8], body: &[u8], top: bool) -> Option<Result<B, B>> {
    let d = match crate::nf::read(bp(f)) {
        Ok(d) if is_file(f) => if b == TOP_BEGIN { top_closed(d) } else { d },
        _ if body.is_empty() => return None,
        _ => B::new(),
    };
    Some(block_text(&d, b, e, body, top).ok_or_else(|| {
        let more = if top { "：kit 不動這個檔案，請手動修好\n" } else { "：kit 不動這個檔案，請手動修好（刪掉開始那行，或補上結束那行）\n" };
        cat(&[b"kit: ", f, " 裡有 kit 的開始標記，但找不到結束標記（".as_bytes(), e, b"\xef\xbc\x89", more.as_bytes()])
    }))
}
/// file_real FILE : FILE, or the file its links point at (each followed; 40 at most)
pub(crate) fn file_real(p: &Path) -> PathBuf {
    let mut f = p.to_path_buf();
    for _ in 0..40 {
        if !std::fs::symlink_metadata(&f).is_ok_and(|m| m.file_type().is_symlink()) {
            break;
        }
        let Ok(l) = std::fs::read_link(&f) else { break };
        f = if l.is_absolute() { l } else { f.parent().map(|d| d.join(&l)).unwrap_or(l) };
    }
    f
}
/// made over a minute ago (another kit-rs still at it is left alone)
fn stale(e: &std::fs::DirEntry) -> bool {
    std::fs::symlink_metadata(e.path()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 60)
}
/// a crash's leftovers: in DIR, each folder or file named "." NAME ".kit-rs" PID (kit-rs's copies of a skill or plugin) made over a
/// minute ago; its pid differs each run, so a later one never reuses the name. Only that form, nothing else touched
pub(crate) fn clear_copies(dir: &Path) {
    /// the newest change in it, all the way down (a big copy still going writes deep in it, not at its top); links not followed
    fn newest(p: &Path) -> Option<std::time::SystemTime> {
        let m = std::fs::symlink_metadata(p).ok()?;
        let mut t = m.modified().ok()?;
        if m.is_dir() {
            for e in crate::nf::read_dir(p).ok()?.flatten() {
                t = t.max(newest(&e.path())?);
            }
        }
        Some(t)
    }
    let Ok(rd) = crate::nf::read_dir(dir) else { return };
    for e in rd.flatten() {
        let n = e.file_name().into_encoded_bytes();
        let Some(i) = n.windows(7).rposition(|w| w == b".kit-rs") else { continue };
        // (a part it cannot read: not known to be old, left)
        let old = newest(&e.path()).and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 60);
        if n.first() == Some(&b'.') && i > 1 && n.len() > i + 7 && n[i + 7..].iter().all(u8::is_ascii_digit) && old {
            let p = e.path();
            let _ = if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) { crate::nf::remove_dir_all(&p) } else { crate::nf::remove_file(&p) };
        }
    }
}
/// a crash's leftovers next to FILE: its name, MID (kit-rs's: ".kit.rs", ".rs", ".tmp."), then a pid, made over a minute ago;
/// nothing else touched
pub(crate) fn clear_tmp(f: &Path, mid: &[u8]) {
    let (Some(d), Some(b)) = (f.parent(), f.file_name()) else { return };
    let pre = cat(&[b.as_encoded_bytes(), mid]);
    let d = if d.as_os_str().is_empty() { Path::new(".") } else { d };
    let Ok(rd) = crate::nf::read_dir(d) else { return };
    for e in rd.flatten() {
        let n = e.file_name().into_encoded_bytes();
        if n.len() > pre.len() && n.starts_with(&pre) && n[pre.len()..].iter().all(u8::is_ascii_digit) && e.file_type().is_ok_and(|t| t.is_file()) && stale(&e) {
            let _ = crate::nf::remove_file(e.path());
        }
    }
}
/// bash's die in a kit sync part: "kit: M" said, kit stops (5: unix/kit's rs_sync ends 1, does not do the part again)
pub(crate) fn stop(m: &[u8]) -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
    crate::agents::let_held_go(); // (kit's lock, if this kit holds it: process::exit runs no Drop)
    std::process::exit(5)
}
/// FILE's new bytes, whole: a temporary file next to the real one (a link followed: dotfiles), its permissions, renamed onto
/// it; a crash leaves the file as it was or as written, never half
pub(crate) fn put_whole(p: &Path, data: &[u8]) -> std::io::Result<()> {
    let rp = file_real(p);
    clear_tmp(&rp, b".kit.rs");
    let t = PathBuf::from(format!("{}.kit.rs{}", rp.display(), std::process::id()));
    crate::nf::write(&t, data)?;
    if let Ok(m) = std::fs::metadata(&rp) {
        let _ = crate::nf::set_permissions(&t, m.permissions());
    }
    crate::nf::rename(&t, &rp).inspect_err(|_| {
        let _ = crate::nf::remove_file(&t);
    })?;
    wrote();
    Ok(())
}
/// the tests' crash point: with KIT_TEST=1 and KIT_RS_TEST_PANIC_AFTER=N, kit-rs killed right after it wrote its N-th file
/// (SIGKILL: nothing cleaned up, as a crash leaves it; never read otherwise). Not a panic: panic = "abort" dumps core, and a
/// crash reporter (apport) took about 2 s for each, minutes of the tests (#357)
pub(crate) fn wrote() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    if std::env::var_os("KIT_TEST").is_some_and(|v| v == "1") {
        if let Some(n) = std::env::var("KIT_RS_TEST_PANIC_AFTER").ok().and_then(|v| v.parse::<usize>().ok()) {
            if N.fetch_add(1, Ordering::SeqCst) + 1 == n {
                eprintln!("KIT_RS_TEST_PANIC_AFTER={n}: a test's crash");
                #[cfg(unix)]
                {
                    extern "C" {
                        fn kill(pid: i32, sig: i32) -> i32;
                    }
                    unsafe { kill(std::process::id() as i32, 9) };
                }
                std::process::abort();
            }
        }
    }
}
/// replace_block's write: the same bytes: nothing; empty: the file gone (a link: the file it points at emptied); else
/// put_whole. Err: it could not.
pub(crate) fn block_write(f: &[u8], new: &[u8]) -> R<()> {
    let p = bp(f);
    let old = crate::nf::read(&p).ok();
    if old.as_deref() == Some(new) {
        return Ok(());
    }
    if old.is_none() && new.is_empty() {
        return Ok(());
    }
    let link = std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
    if new.is_empty() && !link {
        let _ = crate::nf::remove_file(&p);
        wrote();
        return Ok(());
    }
    if let Some(d) = file_real(&p).parent() {
        crate::nf::create_dir_all(d).map_err(|_| "not-written")?;
    }
    put_whole(&p, new).map_err(|_| "not-written") // (block_put says it; uninstall, sync_blocks: their own)
}

/// block_write for kit sync's parts: a file it cannot write said in kit-rs's words and left as it was (bash's replace_block:
/// mktemp's or the shell's own words, then it goes on); false: not written
pub(crate) fn block_put(f: &[u8], new: &[u8]) -> bool {
    block_write(f, new).is_ok() || {
        cant_write(f);
        false
    }
}
/// kit-rs run with arguments unix/kit never gives, or a stdin it cannot read: said, exit 1
pub(crate) fn bad_call(part: &str) -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().lock().write_all(format!("kit: kit-rs {part}：參數或輸入不對（unix/kit 不會這樣叫它）\n").as_bytes());
    crate::agents::let_held_go();
    std::process::exit(1)
}
/// stdin, whole (bad_call when it cannot be read)
pub(crate) fn read_in(part: &str, si: &mut B) {
    use std::io::Read;
    if std::io::stdin().read_to_end(si).is_err() {
        bad_call(part)
    }
}
/// approvals_broken : machine.yaml has an approvals line its value cannot be read from (written wrong): never taken as no
/// approvals (the sources' newest then, unsigned); bash's too. The line as install.sh finds it (NULs out, for UTF-16):
/// ^[^A-Za-z0-9#]*approvals["']?[[:space:]]*: (a BOM, indented, quoted, a space before the colon)
pub(crate) fn approvals_broken(machine: &[u8], approvals: &[u8]) -> bool {
    approvals.is_empty() && key_broken(machine, b"approvals")
}
/// machine.yaml has a KEY: line (indented, quoted, a space before the colon, UTF-16) whether or not yget read its value
pub(crate) fn key_broken(machine: &[u8], key: &[u8]) -> bool {
    crate::nf::read(bp(machine)).is_ok_and(|d| {
            let d: B = d.into_iter().filter(|&c| c != 0).collect();
            d.split(|&c| c == b'\n').any(|l| {
                let l = &l[l.iter().position(|c| c.is_ascii_alphanumeric() || *c == b'#').unwrap_or(l.len())..];
                l.strip_prefix(key).is_some_and(|r| {
                    let r = r.strip_prefix(b"\"").or_else(|| r.strip_prefix(b"'")).unwrap_or(r);
                    r.iter().find(|c| !b" \t\r\x0b\x0c".contains(c)) == Some(&b':')
                })
            })
        })
}
pub(crate) const APPROVALS_BROKEN: &str = "machine.yaml 的 approvals 讀不出值（那一行寫壞了？）：不換來源的版本；修好 machine.yaml 再 kit sync";
/// and before machine.yaml is written again (write_machine leaves such a line out: no approvals from then on)
pub(crate) const APPROVALS_BROKEN_W: &str = "machine.yaml 的 approvals 讀不出值（那一行寫壞了？）：先不改 machine.yaml（重寫會弄丟那一行）；修好它再試";
/// a file kit sync could not write, said (it goes on, the file as it was)
pub(crate) fn cant_write(f: &[u8]) {
    use std::io::Write;
    let _ = std::io::stderr().lock().write_all(&cat(&["kit: 沒辦法寫 ".as_bytes(), f, "（資料夾或檔案不能寫）：這次沒有改它\n".as_bytes()]));
}

/// toml_user FILE : FILE without kit's blocks (what the user wrote), lines
pub(crate) fn toml_user(f: &[u8]) -> Vec<B> {
    let d = top_closed(crate::nf::read(bp(f)).unwrap_or_default());
    let mut s = false;
    let mut o = Vec::new();
    for l in records(&d) {
        if l == TOML_BEGIN || l == TOP_BEGIN {
            s = true;
        }
        if !s {
            o.push(l.to_vec());
        }
        if l == TOML_END || l == TOP_END {
            s = false;
        }
    }
    o
}

/// takes KIND NAME : this sync brings the source's newest of something this machine already has
pub(crate) fn takes(st: &State, k: &[u8], n: &[u8]) -> bool {
    let only = env("ONLY");
    if !only.is_empty() {
        return only == cat(&[k, b":", n]);
    }
    !env("ALL").is_empty() && st.get(b"held", &cat(&[k, b":", n])).is_empty()
}
/// item_file rule|mcp NAME : kit's copy in store/ (the source's copied there when this sync takes it); None: no source has it
pub(crate) fn item_file(ck: &mut Ck, st: &State, conf: &[u8], k: &[u8], n: &[u8]) -> R<Option<B>> {
    let p = ck.find_item(k, n)?;
    said(ck); // (machine.yaml's errors: bash says them at each find_item)
    store_copy(st, conf, k, n, p, false)
}
/// what Ck read with an error (yaml.awk's words), said now
pub(crate) fn said(ck: &mut Ck) {
    use std::io::Write;
    if !ck.err.is_empty() {
        let _ = std::io::stderr().lock().write_all(&std::mem::take(&mut ck.err));
    }
}
/// $(item_file KIND NAME 2>/dev/null): its errors not said (machine.yaml's; the store copy failing: the source's file)
pub(crate) fn item_file_q(ck: &mut Ck, st: &State, conf: &[u8], k: &[u8], n: &[u8]) -> R<Option<B>> {
    let p = ck.find_item(k, n)?;
    ck.err.clear();
    store_copy(st, conf, k, n, p, true)
}
pub(crate) fn store_copy(st: &State, conf: &[u8], k: &[u8], n: &[u8], p: Option<B>, quiet: bool) -> R<Option<B>> {
    let Some(p) = p else { return Ok(None) };
    let base = p.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(b"");
    let sub: &[u8] = if k == b"rule" { b"rules" } else { k };
    let j = crate::sh::join;
    let s = j(&j(&j(conf, b"store"), sub), base);
    if !is_file(&s) || takes(st, k, n) {
        let sp = bp(&s);
        let tmp = PathBuf::from(format!("{}.{}", sp.display(), std::process::id()));
        let ok = sp.parent().is_some_and(|d| crate::nf::create_dir_all(d).is_ok()) && crate::nf::copy(bp(&p), &tmp).is_ok() && crate::nf::rename(&tmp, &sp).is_ok();
        if !ok {
            let _ = crate::nf::remove_file(&tmp);
            if !quiet {
                // (bash: mkdir's or cp's words too)
                use std::io::Write;
                let to = if cfg!(windows) { j(&j(conf, b"store"), sub) } else { cat(&[conf, b"/store"]) }; // (kit.ps1: the kind's folder)
                let _ = std::io::stderr().lock().write_all(&cat(&["kit: 沒辦法複製 ".as_bytes(), k, b" ", n, " 到 ".as_bytes(), &to, b"\n"]));
            }
            if !is_file(&s) {
                return Ok(Some(p));
            }
        }
    }
    Ok(Some(s))
}

/// py_hint SKILL... : the line for the instructions block, when kit has a venv for one of these skills
pub(crate) fn py_hint(ck: &mut Ck, conf: &[u8], skills: &[B]) -> R<B> {
    for n in skills {
        if !is_dir(&cat(&[conf, b"/pydeps/", n, b"/venv"])) {
            continue;
        }
        let Some(p) = ck.find_item(b"skill", n)? else { continue };
        let d = &p[..p.iter().rposition(|&c| c == b'/').unwrap_or(0)];
        let st = cat(&[conf, b"/pydeps/", n]);
        let req = cat(&[d, b"/requirements.txt"]);
        let vpy: &[u8] = if cfg!(windows) { b"/venv/Scripts/python.exe" } else { b"/venv/bin/python" }; // (kit.ps1's Venv-Python)
        let py = std::fs::metadata(bp(&cat(&[&st, vpy]))).is_ok_and(|m| {
            use crate::os::PermissionsExt;
            m.permissions().mode() & 0o111 != 0
        });
        let same = || crate::nf::read(bp(&req)).ok().is_some_and(|a| crate::nf::read(bp(&cat(&[&st, b"/.kit-src/requirements.txt"]))).ok() == Some(a));
        if is_file(&req) && py && same() {
            return Ok("- skill 資料夾裡有 `.venv`（kit 裝的 Python 套件）時，執行那個 skill 的 Python 程式要用它自己的 python：`<skill 資料夾>/.venv/bin/python`（Windows：`<skill 資料夾>\\.venv\\Scripts\\python.exe`），不要另外 pip install。\n".as_bytes().to_vec());
        }
    }
    Ok(B::new())
}

/// rules_body import|inline : the text for the instructions file (warnings in err)
pub(crate) fn rules_body(ck: &mut Ck, st: &State, conf: &[u8], rules: &[B], import: bool, err: &mut B) -> R<B> {
    let mut o = B::new();
    for n in rules {
        if n.is_empty() {
            continue;
        }
        let Some(p) = item_file(ck, st, conf, b"rule", n)? else {
            err.extend_from_slice(&cat(&[b"kit: rule ", n, b" not found in any source\n"]));
            continue;
        };
        if import {
            let mut e = B::new();
            for &c in &p {
                if c == b' ' {
                    e.push(b'\\');
                }
                e.push(if cfg!(windows) && c == b'\\' { b'/' } else { c }); // (Windows: Claude reads @C:/…, kit.ps1's)
            }
            o.extend_from_slice(&cat(&[b"@", &e, b"\n"]));
        } else {
            let d = crate::nf::read(bp(&p)).unwrap_or_default();
            o.extend_from_slice(&cat(&[b"<!-- rule: ", n, b" -->\n", &d]));
            if !d.is_empty() && d.last() != Some(&b'\n') {
                o.push(b'\n');
            }
        }
    }
    Ok(o)
}

/// kit-rs sync-rules (WANTED on stdin: apply_rules's): the account's CLAUDE.md, Codex's and omp's AGENTS.md
pub fn rules_main() -> i32 {
    match rules_run() {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

fn rules_run() -> R<()> {
    use std::io::Write;
    let p = Paths::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&bp(&p.conf));
    let mut si = B::new();
    read_in("sync-rules", &mut si);
    let si = chomp(si);
    let pick = |k: &[u8]| -> Vec<B> { si.split(|&c| c == b'\n').filter_map(|l| l.strip_prefix(k).map(|x| x.to_vec())).collect() };
    let (rules, skills) = (pick(b"rule:"), pick(b"skill:"));
    // py_hint $(... skill names): bash splits and globs them
    let skills = crate::check::bash_words(&skills.join(&b'\n'));
    let hint = py_hint(&mut ck, &p.conf, &skills)?;
    said(&mut ck);
    let mut files: Vec<(B, bool)> = vec![(crate::sh::join(&p.claude_dir, b"CLAUDE.md"), true)];
    if p.has_codex() {
        files.push((crate::sh::join(&p.codex_dir, b"AGENTS.md"), false));
    }
    if p.has_omp() {
        files.push((crate::sh::join(&p.omp_dir, b"AGENTS.md"), false));
    }
    let mut err = B::new();
    let mut writes = Vec::new();
    for (f, import) in files {
        let body = chomp(cat(&[&rules_body(&mut ck, &st, &p.conf, &rules, import, &mut err)?, &hint]));
        match block_plan(&f, BEGIN_MARK, END_MARK, &body, false) {
            None => {}
            Some(Err(w)) => err.extend_from_slice(&w),
            Some(Ok(n)) => writes.push((f, n)),
        }
    }
    said(&mut ck);
    let _ = std::io::stderr().lock().write_all(&err);
    for (f, n) in writes {
        block_put(&f, &n);
    }
    Ok(())
}

#[cfg(test)]
mod t {
    use super::{block_text, top_closed};
    #[test]
    fn a_top_block_codex_took_the_end_of() {
        let b = "# agentkit:top:begin (managed by kit, do not edit)";
        let k = "model_post_turn_compact_threshold_percent = 60";
        let go = |x: String| String::from_utf8(top_closed(x.into_bytes())).unwrap();
        // (as codex-cli 0.180.0 left it, approvals_reviewer removed: a key of the user's own right under kit's)
        assert_eq!(go(format!("{b}\n{k}\nmodel = \"m\"\n\n[tui]\nx = 1\n")), format!("{b}\n{k}\n# agentkit:top:end\nmodel = \"m\"\n\n[tui]\nx = 1\n"));
        assert_eq!(go(format!("{b}\r\n{k}\r\n\r\n[tui]\r\n")), format!("{b}\r\n{k}\r\n# agentkit:top:end\r\n\r\n[tui]\r\n"));
        let whole = format!("{b}\n{k}\n# agentkit:top:end\n\nmodel = \"m\"\n");
        assert_eq!(go(whole.clone()), whole);
        assert_eq!(go("model = \"m\"\n".into()), "model = \"m\"\n");
    }
    #[test]
    fn blocks() {
        let b = b"B";
        let e = b"E";
        assert_eq!(block_text(b"x\n\n", b, e, b"r", false).unwrap(), b"x\n\nB\nr\nE\n");
        assert_eq!(block_text(b"x\nB\nold\nE\n", b, e, b"", false).unwrap(), b"x\n");
        assert_eq!(block_text(b"x\r\n", b, e, b"r\n", false).unwrap(), b"x\r\n\r\nB\r\nr\r\nE\r\n");
        assert!(block_text(b"B\nx\n", b, e, b"r", false).is_none());
        assert_eq!(block_text(b"B\nk\nE\n\nt\n", b, e, b"n", true).unwrap(), b"B\nn\nE\n\nt\n");
        assert_eq!(block_text(b"B\nk\nE\n\nt\n", b, e, b"", true).unwrap(), b"t\n");
    }
}
