//! kit run, kit open (#291): unix/kit's cmd_run, cmd_open, open_temp, launch_args, tab_load and tab_copy, handed over at the
//! top of unix/kit by exec (this process is kit's: kit open --tab execs the tool in it, kit run waits for it, as bash does).
//! The same words, files, modes, arguments and environment as bash had. What kit cannot read (back(): an empty source line, an
//! agent it cannot parse) is said, the tool not started; a yaml error in a source, a part of kit sync that stops: said, the
//! tool opened all the same. Names that reach out of their folder (/, \, ..) and a tab's folder that is a link: refused.
//! Windows (kit.ps1's Cmd-Run, Cmd-Open): kit sync done by
//! the kit.cmd beside lib\ first (busy: started as it is); copies made here (Copy-Item's), the tool waited for (no exec there,
//! kit --tab's pid is this one), Ctrl-C left to the tool; Codex's TOML strings written as kit.ps1's Arg-TomlStr (\uXXXX).
use crate::agents::{fm_of, fm_val};
use crate::check::Ck;
use crate::items::State;
use crate::llm::{does, Llm};
use crate::os::OsStrExt;
use crate::sh::{cat, lines, p, pb, put, B};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn os(b: &[u8]) -> std::ffi::OsString {
    std::ffi::OsStr::from_bytes(b).to_os_string()
}
fn warn(m: &[u8]) {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
}
fn die(m: &[u8]) -> i32 {
    warn(m);
    unlock();
    1
}
/// (#756, t10v on 937389d4) WebFetch(domain:host), the host letters, digits, . and - only: the one scoped entry tools.only takes
pub(crate) fn web_scope(t: &[u8]) -> bool {
    t.strip_prefix(b"WebFetch(domain:").and_then(|d| d.strip_suffix(b")")).is_some_and(|d| !d.is_empty() && d.iter().all(|c| c.is_ascii_alphanumeric() || b".-".contains(c)))
}
/// tools.only's first entry with ( ) that is not web_scope (Bash(*), Read(//**), WebFetch(domain:*)…): kit refuses it
pub(crate) fn only_bad(only: &[u8]) -> Option<B> {
    only.split(|c| *c == b',').map(<[u8]>::trim_ascii).find(|t| t.contains(&b'(') && !web_scope(t)).map(<[u8]>::to_vec)
}
/// (#825, t10v) tools.allow's first entry kit refuses, and why: only mcp__SERVER__TOOL, exact (letters, digits, _ and - ;
/// no *, no prefix, no built-in tool), SERVER one of the role's mcp, and not in tools.deny (nor its whole server). What it
/// names goes to Claude's --allowedTools: those calls skip auto mode's judgement, so the list stays this narrow
pub(crate) fn allow_bad(allow: &[B], deny: &[B], mcp: &[&[u8]]) -> Option<(B, &'static str)> {
    for a in allow.iter().map(|a| a.trim_ascii()).filter(|a| !a.is_empty()) {
        let Some(r) = a.strip_prefix(b"mcp__") else {
            return Some((a.to_vec(), "只收 mcp__伺服器__工具，不收內建工具"));
        };
        if !r.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c)) {
            return Some((a.to_vec(), "只收確切的名字（英數字、_、-），不收萬用字元"));
        }
        let Some(m) = mcp.iter().find(|m| r.strip_prefix(**m).and_then(|t| t.strip_prefix(b"__")).is_some_and(|t| !t.is_empty())) else {
            return Some((a.to_vec(), "這個角色的 mcp 沒有這個伺服器（或少了工具名）"));
        };
        let whole = cat(&[b"mcp__", m]);
        if deny.iter().map(|d| d.trim_ascii()).any(|d| d == a || d == whole.as_slice()) {
            return Some((a.to_vec(), "tools.deny 也有它：擋的贏，兩邊不能都寫"));
        }
    }
    None
}
/// (#825, t10v) tools.allow's first name not on the list its role's source signed, and why: security/tools-allow.txt in the
/// commit the signed approvals give that source (git show SHA:FILE: never the working tree, nor anything from the
/// environment), one name a line, spaces around it, CR, blank and # lines skipped (as home's pre-receive, allow-list-hook,
/// reads it: a name added there needs security's 給過). No signed commit for the source, or no list in it: every name
/// refused. D: the source's folder (the role file's, agents/NAME.md under it)
pub(crate) fn allow_unlisted(ck: &Ck, d: &[u8], allow: &[B]) -> Option<(B, &'static str)> {
    let allow: Vec<&[u8]> = allow.iter().map(|a| a.trim_ascii()).filter(|a| !a.is_empty()).collect();
    let first = allow.first()?.to_vec();
    let st = State::from_conf(&crate::Kit::from_env().conf);
    let sha = crate::sync_plugins::allow_list_sha(ck, &st, d).filter(|s| matches!(s.len(), 40 | 64) && s.iter().all(u8::is_ascii_hexdigit));
    let Some(sha) = sha else { return Some((first, "這個角色的來源沒有簽過的核准，名單不算數")) };
    // (t10v on a8eb988c: git's own variables would point it at another repo)
    let mut g = Command::new("git");
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE", "GIT_REPLACE_REF_BASE", "GIT_CONFIG_PARAMETERS"] {
        g.env_remove(v);
    }
    let o = g.arg("--no-replace-objects").arg("-C").arg(os(d)).arg("show").arg(os(&cat(&[&sha, b":security/tools-allow.txt"]))).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let Some(list) = o.ok().filter(|o| o.status.success()).map(|o| o.stdout) else {
        return Some((first, "來源簽過的版本裡沒有 security/tools-allow.txt"));
    };
    let names: Vec<&[u8]> = lines(&list).map(|l| l.strip_suffix(b"\r").unwrap_or(l).trim_ascii()).filter(|l| !l.is_empty() && !l.starts_with(b"#")).collect();
    allow.into_iter().find(|a| !names.contains(a)).map(|a| (a.to_vec(), "不在來源簽過的 security/tools-allow.txt（加名字要 security 給過）"))
}
/// the source folder of the role file F (…/agents/NAME.md)
pub(crate) fn src_of_agent(f: &[u8]) -> &[u8] {
    (0..f.len().saturating_sub(7)).rev().find(|&i| f[i..].starts_with(b"/agents/")).map_or(f, |i| &f[..i])
}
fn allow_die(t: &[u8], why: &str) -> i32 {
    die(&cat(&["tools.allow 不收 ".as_bytes(), t, "：".as_bytes(), why.as_bytes()]))
}
/// (#643) tools.seen_urls: refused when it could not hold (seen.rs, bad)
fn seen_die(l: &L) -> Option<i32> {
    if let Some((t, why)) = crate::seen::bad(&l.seen, &l.only, &l.mcp.iter().map(|(n, _)| n.as_slice()).collect::<Vec<_>>()) {
        return Some(die(&cat(&["tools.seen_urls 不收 ".as_bytes(), &t, "：".as_bytes(), why.as_bytes()])));
    }
    None
}
/// and with a tool that asks kit nothing before a call, unless its calls go by way of kit mcp-gate, which looks itself (#1508)
fn unasked_die(tool: Llm, l: &L) -> Option<i32> {
    let on = !tool.asks_before_calls() && l.gate.is_none() && crate::seen::names(&l.seen).next().is_some();
    on.then(|| die("tools.seen_urls 只有 Claude 做得到：這個角色用 Claude 開".as_bytes()))
}
fn only_die(t: &[u8]) -> i32 {
    die(&cat(&["tools.only 只認 WebFetch(domain:網域) 這一種括號寫法（網域只能有英數字、.、-）：".as_bytes(), t]))
}
fn is_dir(x: &[u8]) -> bool {
    p(x).is_dir()
}
fn is_file(x: &[u8]) -> bool {
    p(x).is_file()
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// a name that reaches out of its folder (bad_name)
pub(crate) fn bad_name(n: &[u8]) -> bool {
    n.is_empty() || n.contains(&b'/') || n.contains(&b'\\') || crate::sh::index_of(n, b"..").is_some()
}
fn bad_name_die(n: &[u8]) -> i32 {
    die(&cat(&["名字不能是空的，也不能有 /、\\ 或 ..：".as_bytes(), n]))
}
/// for n in $(fm_val …): the words
fn words(v: &[B]) -> Vec<B> {
    v.iter().flat_map(|x| x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec())).collect()
}
// ---------- the lock, the signals ----------
/// what kit cannot read or write: said, nothing started, the lock given back
fn back() -> i32 {
    unlock();
    die("kit 讀不懂這個 agent 或來源的設定（上面有說的照著修），或寫不進它的暫存資料夾：工具沒有開".as_bytes())
}
/// back(), the source's own words first (find_item's: a yaml error)
fn back_ck(ck: &Ck) -> i32 {
    put(true, &ck.err);
    back()
}
static HELD: std::sync::atomic::AtomicPtr<std::ffi::c_char> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static STOP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
#[cfg(unix)]
extern "C" {
    fn rmdir(p: *const std::ffi::c_char) -> i32;
    fn _exit(c: i32) -> !;
    fn signal(sig: i32, h: usize) -> usize;
    fn kill(pid: i32, sig: i32) -> i32;
    fn dup(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn close(fd: i32) -> i32;
}
/// trap 'exit 130' INT TERM HUP, on_exit: the lock given back
#[cfg(unix)]
extern "C" fn on_stop(_: i32) {
    crate::agents::unmark();
    let p = HELD.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
    if !p.is_null() {
        unsafe { rmdir(p) };
    }
    unsafe { _exit(130) }
}
/// while the tool runs: INT the tool's (trap : INT), TERM and HUP kept for after it (bash runs its trap then)
extern "C" fn on_later(s: i32) {
    if s != 2 {
        STOP.store(s, std::sync::atomic::Ordering::SeqCst);
    }
}
#[cfg(windows)]
extern "C" fn on_stop(_: i32) {}
/// (Windows) while the tool runs (H on_later): Ctrl-C and Ctrl-Break the tool's, kit waits for it and cleans up
/// (a handler, not SetConsoleCtrlHandler(NULL): that one the tool would inherit); else Windows' own again
#[cfg(windows)]
fn traps(h: usize) {
    extern "system" {
        fn SetConsoleCtrlHandler(h: Option<extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }
    extern "system" fn keep(_: u32) -> i32 {
        1
    }
    unsafe { SetConsoleCtrlHandler(Some(keep), (h == on_later as *const () as usize) as i32) };
}
#[cfg(unix)]
fn traps(h: usize) {
    for s in [2, 15, 1] {
        unsafe {
            if signal(s, h) == 1 {
                signal(s, 1); // (ignored when kit started: stays so, as in bash)
            }
        }
    }
}
fn unlock() {
    #[cfg(unix)]
    crate::agents::unmark();
    let x = HELD.swap(std::ptr::null_mut(), std::sync::atomic::Ordering::SeqCst);
    if !x.is_null() {
        let c = unsafe { std::ffi::CString::from_raw(x) };
        let _ = crate::nf::remove_dir(p(c.as_bytes()));
    }
}
/// take_lock soft: sync.lock, 5 tries a second apart (one older than 10 minutes taken away); false: busy
#[cfg(unix)]
fn lock_soft(conf: &Path) -> bool {
    if !env("KIT_LOCKED").is_empty() || crate::nf::create_dir_all(conf).is_err() {
        return true;
    }
    let l = conf.join("sync.lock");
    let mut i = 0;
    while crate::nf::create_dir(&l).is_err() {
        let old = l.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600);
        if crate::agents::lock_stale(&l, old) {
            continue;
        }
        i += 1;
        if i > 5 {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if let Ok(c) = std::ffi::CString::new(pb(&l)) {
        HELD.store(c.into_raw(), std::sync::atomic::Ordering::SeqCst);
    }
    crate::agents::lock_mark(&l);
    true
}

// ---------- ( QUIET=1 cmd_sync ) 2>/dev/null, under take_lock soft ----------
/// (Windows) kit.ps1's Take-Lock -Soft and Cmd-Sync, quietly: the kit.cmd next to lib\ runs kit sync, giving up after 5
/// seconds when another kit holds the lock (start as it is); no kit.cmd there (a kit-rs.exe on its own): nothing done
#[cfg(windows)]
pub(crate) fn win_sync() {
    let Some(k) = std::env::current_exe().ok().and_then(|f| Some(f.parent()?.parent()?.join("kit.cmd"))).filter(|k| k.is_file()) else { return };
    let _ = Command::new(k).arg("sync").env("KIT_LOCK_WAIT", "5").env("QUIET", "1").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
#[cfg(windows)]
fn sync(_: &Path) {
    win_sync();
}
/// (a part that stops: the tool starts with what is there, the next kit sync does the rest)
#[cfg(unix)]
fn sync(conf: &Path) {
    if !lock_soft(conf) {
        return; // (busy: start as it is)
    }
    let q = std::env::var_os("QUIET");
    std::env::set_var("QUIET", "1");
    let null = crate::nf::OpenOptions::new().write(true).open("/dev/null");
    let saved = unsafe { dup(2) };
    if let Ok(n) = &null {
        use std::os::fd::AsRawFd;
        unsafe { dup2(n.as_raw_fd(), 2) };
    }
    let _ = sync_parts(conf);
    // release_lock: KIT_LOCK_MINE=, KIT_LOCKED= (exported, the tool sees them, when they came in the environment)
    for k in ["KIT_LOCK_MINE", "KIT_LOCKED"] {
        if std::env::var_os(k).is_some() {
            std::env::set_var(k, "");
        }
    }
    if saved >= 0 {
        unsafe {
            dup2(saved, 2);
            close(saved);
        }
    }
    match q {
        Some(v) => std::env::set_var("QUIET", v),
        None => std::env::remove_var("QUIET"),
    }
    unlock();
}
#[cfg(unix)]
fn sync_parts(conf: &Path) -> Result<(), ()> {
    let me = std::env::current_exe().map_err(|_| ())?;
    let home = env("HOME");
    let srcs = { let x = env("AGENTKIT_SOURCES"); if x.is_empty() { cat(&[&home, b"/agentkit"]) } else { x } };
    let machine = pb(&conf.join("machine.yaml"));
    let mut ck = Ck::from_env();
    let ap = chomp(ck.yget(&machine, b"approvals").join(&b'\n'));
    let sg = chomp(ck.yget(&machine, b"signers").join(&b'\n'));
    // rs_fetch: 0 done; 5: it stopped kit (the rest of kit sync not done); else it crashed
    let f = Command::new(&me).arg("sync-fetch").env("KIT_INIT", "").env("JSON_OUT", "").env("KIT_RS_SRC", os(&srcs)).env("KIT_RS_MACHINE", os(&machine))
        .env("KIT_RS_APPROVALS", os(&ap)).env("KIT_RS_SIGNERS", os(&sg)).status();
    match f.ok().and_then(|s| s.code()) {
        Some(0) => {}
        Some(5) => return Ok(()),
        _ => return Err(()),
    }
    let parts = crate::addrm::Parts { json: false, vars: Vec::new(), failed: Default::default() };
    // apply_dirs: each folder with its own (sync-dir), one with nothing left out of the list
    let cb = pb(conf);
    for d in crate::sync_codex::dirs_registered(&cb) {
        if is_dir(&d) {
            parts.go(&[b"sync-dir", &d], &[], None).map_err(|_| ())?;
        }
        let mut ck = Ck::from_env();
        let items = crate::agents::dir_items(&mut ck, conf, &d).ok_or(())?;
        if !ck.err.is_empty() {
            return Err(());
        }
        if items.is_empty() {
            dirs_rm(conf, &d);
        }
    }
    parts.apply_claude().map_err(|_| ())?;
    parts.run(&[b"sync-tail"], &[], None, false).map_err(|_| ())?;
    Ok(())
}
/// dirs_set DIR rm : the list of folders without it (gone when empty)
#[cfg(unix)]
fn dirs_rm(conf: &Path, d: &[u8]) {
    let _ = crate::nf::create_dir_all(conf);
    let l = conf.join("dirs");
    let old = crate::nf::read(&l).unwrap_or_default();
    let o: B = crate::sync_files::records(&old).into_iter().filter(|x| *x != d).flat_map(|x| cat(&[x, b"\n"])).collect();
    if o.is_empty() {
        let _ = crate::nf::remove_file(&l);
    } else {
        let t = conf.join(format!("dirs.rs{}", std::process::id()));
        if !(crate::nf::write(&t, &o).is_ok() && crate::nf::rename(&t, &l).is_ok()) {
            let _ = crate::nf::remove_file(&t);
        }
    }
}

// ---------- what the tool gets (launch_args) ----------
#[derive(Default)]
struct L {
    rules: Vec<B>,
    skills: Vec<B>,
    mcp: Vec<(B, B)>,
    plugins: Vec<B>,
    body: B,
    only: B,
    deny: Vec<B>,
    allow: Vec<B>,
    seen: Vec<B>, // (#643) tools.seen_urls
    mem: B,
    told: String, // what it is told of its memory, when it has none of its own
    gate: Option<B>, // (#1508) the tab's name: its servers go to GPT by way of kit mcp-gate
    out: Option<B>, // (#1536) the tab's name: kit mcp-out goes with it
    refuse: Option<B>, // (#1120) this tab: a call that would ask is refused (denyInsteadOfPrompting)
}
fn toml_str(s: &[u8]) -> B {
    let mut o = b"\"".to_vec();
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            b'\n' => o.extend_from_slice(b"\\n"),
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
/// a TOML string as one argument (Windows: kit.ps1's Arg-TomlStr, safe through a .cmd's cmd.exe too: no blank, quote, new
/// line, backslash or % inside, each such character \uXXXX)
fn arg_toml(s: &[u8]) -> B {
    if cfg!(unix) {
        return toml_str(s);
    }
    let mut o = b"\"".to_vec();
    for &c in s {
        if c > 127 || c.is_ascii_alphanumeric() || b"_.,:/()[]{}=+@#-".contains(&c) {
            o.push(c);
        } else {
            o.extend_from_slice(format!("\\u{:04X}", c).as_bytes());
        }
    }
    o.push(b'"');
    o
}
/// (Windows) an inline TOML value as kit.ps1 builds it for one argument: each "string" in it as arg_toml (its escapes read
/// first), the blanks between its parts left out
fn arg_inline(v: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < v.len() {
        let c = v[i];
        if c == b' ' || c == b'\t' {
            i += 1;
            continue;
        }
        if c != b'"' {
            o.push(c);
            i += 1;
            continue;
        }
        let mut s = B::new();
        i += 1;
        while i < v.len() && v[i] != b'"' {
            if v[i] == b'\\' && i + 1 < v.len() {
                i += 1;
                match v[i] {
                    b'n' => s.push(b'\n'),
                    b't' => s.push(b'\t'),
                    b'r' => s.push(b'\r'),
                    b'u' if i + 4 < v.len() => {
                        let h = std::str::from_utf8(&v[i + 1..i + 5]).ok().and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32);
                        match h {
                            Some(ch) => {
                                let mut b = [0u8; 4];
                                s.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                                i += 4;
                            }
                            None => s.extend_from_slice(b"\\u"),
                        }
                    }
                    x => s.push(x),
                }
            } else {
                s.push(v[i]);
            }
            i += 1;
        }
        i += 1;
        o.extend_from_slice(&arg_toml(&s));
    }
    o
}
/// fm_body FILE (awk's: each line after the frontmatter, CR off, a new line after each)
fn fm_body(f: &[u8]) -> B {
    let d = crate::nf::read(p(f)).unwrap_or_default();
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
    o
}
const OMP_TOOLS: &[&[u8]] = &[b"Read", b"Write", b"Edit", b"MultiEdit", b"NotebookEdit", b"Bash", b"Grep", b"Glob", b"LS", b"Task", b"Agent", b"TodoWrite", b"WebSearch", b"AskUserQuestion"];
fn omp_tool_names(only: &[u8]) -> B {
    let mut o: Vec<&str> = Vec::new();
    for n in only.split(|&c| c == b',') {
        let m: &[&str] = match n {
            b"Read" => &["read"],
            b"Write" => &["write"],
            b"Edit" | b"MultiEdit" => &["edit", "ast_edit"],
            b"NotebookEdit" => &["edit"],
            b"Bash" => &["bash", "eval"],
            b"Grep" => &["grep", "ast_grep"],
            b"Glob" => &["glob", "find"],
            b"LS" => &["find", "glob"],
            b"Task" | b"Agent" => &["task"],
            b"TodoWrite" => &["todo"],
            b"WebSearch" => &["web_search"],
            b"AskUserQuestion" => &["ask"],
            _ => &[],
        };
        for x in m {
            if !o.contains(x) {
                o.push(x);
            }
        }
    }
    o.join(",").into_bytes()
}
fn codex_limits_warn(only: &[u8], deny: &[B]) {
    if !only.is_empty() {
        warn("Codex 的 tools.only 只管得到 shell（Bash）和改檔（Edit、Write）：Codex 其他的內建工具照樣能用".as_bytes());
        if !only.split(|&c| c == b',').any(|x| x == b"Bash") {
            warn("tools.only 沒有 Bash：Codex 讀檔、找檔也是用 shell，所以在 Codex 裡也不能讀檔".as_bytes());
        }
    }
    for n in deny.iter().filter(|n| !n.is_empty()) {
        let fine = n.starts_with(b"mcp__") || n == b"Bash" || n.starts_with(b"Bash(") || matches!(n.as_slice(), b"Edit" | b"Edit(*)" | b"MultiEdit" | b"MultiEdit(*)" | b"Write" | b"Write(*)");
        if fine {
        } else if n.contains(&b'(') {
            warn(&cat(&["Codex 只擋得了 Bash(...) 這種帶內容的規則：tools.deny 的 ".as_bytes(), n, " 不套用".as_bytes()]));
        } else {
            warn(&cat(&["Codex 沒有 kit 擋得到、跟 ".as_bytes(), n, " 一樣的工具：tools.deny 的這條不套用".as_bytes()]));
        }
    }
}
fn omp_limits_warn(deny: &[B]) {
    for n in deny.iter().filter(|n| !n.is_empty()) {
        if n.starts_with(b"mcp__") || n.starts_with(b"Bash(") {
        } else if n.contains(&b'(') {
            warn(&cat(&["omp 只擋得了 Bash(...) 這種帶內容的規則：tools.deny 的 ".as_bytes(), n, " 不套用".as_bytes()]));
        } else if !OMP_TOOLS.contains(&n.as_slice()) {
            warn(&cat(&["omp 沒有跟 ".as_bytes(), n, " 一樣的工具：tools.deny 的這條不套用".as_bytes()]));
        }
    }
}
/// (#854) KIT_ONLY: tools.only, for the Stop hook of the program started (stop.rs, can_mark); none: not the one of the cell kit ran in
fn only_env(c: &mut std::process::Command, only: &[u8]) {
    if only.is_empty() {
        c.env_remove("KIT_ONLY");
    } else {
        c.env("KIT_ONLY", os(only));
    }
}
/// what Claude knows by itself of a memory, said to a program that has none: where (M) and how it is written. What is in it, each
/// start: sync.rs remembered. READ: it may only be read (a reviewer's, with GPT in it)
fn remember(m: &Path, read: bool) -> String {
    let how = if read {
        "這格現在只能讀，不能寫。".to_string()
    } else {
        "學到以後還用得到、程式和卡片上查不到的（這個人的習慣、他糾正過的做法和為什麼、專案的決定）就寫進去：先看有沒有講同一件事的檔，有就改那個，沒有才開新檔，一個檔一件事，開頭是\n---\nname: <英文小寫-短名>\ndescription: <一句，看得出什麼時候用得到>\nmetadata:\n  type: user|feedback|project|reference\n---\n再到 MEMORY.md 加一行「- [標題](檔名.md) — 一句」。錯的刪掉。金鑰、密碼、個資不寫。".to_string()
    };
    format!("\n\n# 記憶\n這格長期記得的事在 {}，MEMORY.md 是目錄；這格換成哪一家的模型都用這一份。{how}\n", m.display())
}
/// tools.only and tools.deny in the environment of TOOL's program, for the hook of kit's it runs
fn limits_env(c: &mut std::process::Command, tool: Llm, l: &L) {
    match tool {
        Llm::Claude => only_env(c, &l.only),
        Llm::Codex => {
            only_env(c, &l.only);
            c.env("KIT_CODEX_ONLY", os(&l.only)).env("KIT_CODEX_DENY", os(&chomp(l.deny.join(&b'\n'))));
        }
        Llm::Omp => {}
    }
}
/// (#831) ,"hooks":… for --settings: of each MCP server with a tool in tools.only, only the tools listed there run (Claude asks kit
/// mcp-only-hook before each call), so a tool the server adds later is denied without a line in tools.deny. A server with none
/// listed keeps all its tools but tools.deny's, as before. One matcher per server: no | or ^ for the cmd.exe an npm Claude runs in.
/// (#643) SEEN, tools.seen_urls: those of the server, each as --seen=TOOL
/// (#1150) WEB, the cell has WebFetch: kit web-first-hook before a web_page (webfetch.rs)
fn only_hooks<'a>(only: &[u8], seen: &[B], web: bool, mcp: impl Iterator<Item = &'a [u8]>, lib: &Path) -> B {
    let only: Vec<&[u8]> = only.split(|c| *c == b',').map(<[u8]>::trim_ascii).collect();
    let mut o: Vec<B> = Vec::new();
    if web {
        let cmd = crate::claude::json_str(&crate::claude::claude_cmd(lib, b"web-first-hook"));
        o.push(cat(&[b"{\"matcher\":\"mcp__.*__web_page\",\"hooks\":[{\"type\":\"command\",\"command\":", &cmd, b",\"timeout\":10}]}"]));
    }
    for n in mcp {
        let pre = cat(&[b"mcp__", n, b"__"]);
        let t: Vec<&[u8]> = only.iter().copied().filter(|t| t.starts_with(&pre)).collect();
        if t.is_empty() {
            continue;
        }
        // (bare words of the hook's command: a name the shell would read otherwise is left out, so that tool is denied)
        let t: Vec<&[u8]> = t.into_iter().filter(|t| t.iter().all(|c| c.is_ascii_alphanumeric() || b"_-.*".contains(c))).collect();
        let s: B = crate::seen::names(seen).filter(|t| t.starts_with(&pre)).flat_map(|t| cat(&[b" --seen=", t])).collect();
        let mut cmd = crate::claude::claude_cmd(lib, &cat(&[b"mcp-only-hook ", &t.join(&b' '), &s]));
        if !cfg!(windows) {
            cmd.extend_from_slice(b" || exit 2"); // (kit gone: denied; not on Windows, where PowerShell 5 has no ||)
        }
        o.push(cat(&[b"{\"matcher\":", &crate::claude::json_str(&cat(&[&pre, b".*"])), b",\"hooks\":[{\"type\":\"command\",\"command\":", &crate::claude::json_str(&cmd), b",\"timeout\":10}]}"]));
    }
    if o.is_empty() {
        return B::new();
    }
    cat(&[b",\"hooks\":{\"PreToolUse\":[", &o.join(&b','), b"]}"])
}
/// (#1150) every tool a role was refused for its tools.only on this account, a name a line: what a server has that no list names
/// kit learns only from a call (14 roles called kit-task's send and two more some 110 times in a day, each told no). Names of MCP
/// tools alone, 200 at most; it takes a tool from Claude's sight and never gives one, what a role lists it still sees
fn refused(conf: &Path) -> PathBuf {
    conf.join("ctx/refused-tools")
}
fn note_refused(conf: &Path, t: &[u8]) {
    let name = |r: &[u8]| r.windows(2).position(|x| x == b"__").is_some_and(|i| i > 0 && i + 2 < r.len());
    let named = t.len() < 128 && t.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c)) && t.strip_prefix(b"mcp__").is_some_and(name);
    let f = refused(conf);
    let had = crate::nf::read(&f).unwrap_or_default();
    if named && lines(&had).count() < 200 && !lines(&had).any(|l| l == t) {
        let _ = f.parent().map(crate::nf::create_dir_all);
        let _ = crate::nf::OpenOptions::new().append(true).create(true).open(&f).and_then(|mut h| std::io::Write::write_all(&mut h, &cat(&[t, b"\n"])));
    }
}
/// those its ONLY does not list, of the servers it lists a tool of (one it lists none of keeps all its tools: only_hooks)
fn unseen<'a>(had: &[u8], only: &[u8], mcp: impl Iterator<Item = &'a [u8]>) -> Vec<B> {
    let only: Vec<&[u8]> = only.split(|c| *c == b',').map(<[u8]>::trim_ascii).filter(|t| !t.is_empty()).collect();
    let pre: Vec<B> = mcp.map(|n| cat(&[b"mcp__", n, b"__"])).filter(|p| only.iter().any(|t| t.starts_with(p))).collect();
    let listed = |t: &[u8]| only.iter().any(|l| *l == t || l.strip_suffix(b"*").is_some_and(|p| t.starts_with(p)));
    lines(had).filter(|t| pre.iter().any(|p| t.starts_with(p)) && !listed(t)).map(<[u8]>::to_vec).collect()
}
/// kit mcp-only-hook TOOL… : Claude's PreToolUse on stdin, for a server of only_hooks: denied unless the tool is listed (NAME or
/// PREFIX*) or is the server's own login; a call it cannot read is denied too. --seen=TOOL (#643): that one also when an address in
/// it did not come from this conversation's searches (seen.rs)
pub fn mcp_only_main(listed: &[B]) -> i32 {
    crate::sh::json_out(true);
    let hin = chomp(crate::hooks::stdin_all());
    let t = crate::hook::json_unq(&crate::hook::json_at(&hin, &[b"tool_name"]));
    let login = t.starts_with(b"mcp__") && (t.ends_with(b"__authenticate") || t.ends_with(b"__complete_authentication"));
    if !login && !listed.iter().any(|l| *l == t || l.strip_suffix(b"*").is_some_and(|p| t.starts_with(p))) {
        let n = if t.is_empty() { "（讀不到工具名字）".as_bytes() } else { &t };
        // (#1150) the same tool by another server in the role: its name; none: told to the ones who can mend it, once denied
        let only = std::env::var_os("KIT_ONLY").map(|v| v.into_encoded_bytes()).unwrap_or_default();
        let same = crate::miss::same_tool(&t, &only);
        let more = if same.is_empty() {
            // (a role with reply and no send, 45 times in 3 days: the card takes what it has to say)
            let reply = t == b"mcp__kit-task__send" && only.split(|&c| c == b',').any(|x| x.trim_ascii() == b"mcp__kit-task__reply");
            if reply { "。有話要說：用 mcp__kit-task__reply 回在那張卡上".as_bytes().to_vec() } else { B::new() }
        } else { cat(&["。這格有同一支，名字是 ".as_bytes(), &same, "：改叫它".as_bytes()]) };
        put(false, &crate::hook::deny(&cat(&["kit：這個角色的 tools.only 沒有 ".as_bytes(), n, "，不能用。真的需要，請管角色檔的人加進 tools.only".as_bytes(), &more])));
        if more.is_empty() {
            crate::miss::not_listed(&t);
        }
        note_refused(&crate::Kit::from_env().conf, &t);
    } else if listed.iter().any(|l| l.strip_prefix(b"--seen=").is_some_and(|s| s == t)) {
        if let Some(why) = crate::seen::refuse(&hin) {
            put(false, &crate::hook::deny(&why));
        }
    }
    0
}
/// launch_args TOOL OUT SKDIR : the tool's arguments; the files they need in OUT
fn launch_args(tool: Llm, out: &[u8], skdir: &[u8], l: &L, conf: &Path, lib: &Path) -> Option<Vec<B>> {
    let _ = crate::nf::create_dir_all(p(out));
    let _ = crate::nf::create_dir_all(p(skdir));
    let mut pr = B::new();
    for f in l.rules.iter().filter(|f| !f.is_empty()) {
        if let Ok(d) = crate::nf::read(p(f)) {
            pr.extend_from_slice(&d);
        }
        pr.push(b'\n');
    }
    let mut ck = Ck::from_env();
    pr.extend_from_slice(&crate::sync_files::py_hint(&mut ck, &pb(conf), &l.skills).ok()?);
    if !l.body.is_empty() {
        pr.extend_from_slice(&fm_body(&l.body));
    }
    if tool.skills_in_prompt() && !l.skills.is_empty() {
        pr.extend_from_slice("\n## Skills\nSkills you have. Before doing a task one of them covers, read its SKILL.md and follow it.\n".as_bytes());
        for n in &l.skills {
            let d = if cfg!(windows) { cat(&[&crate::sh::join(skdir, n), b"\\"]) } else { cat(&[skdir, b"/", n, b"/"]) };
            let (fm, _) = fm_of(&cat(&[&d, b"SKILL.md"]));
            let desc: Vec<&[u8]> = fm.iter().filter_map(|x| x.strip_prefix(b"description\t")).map(|v| v.split(|&c| c == b'\t').next().unwrap_or(b"")).collect();
            pr.extend_from_slice(&cat(&[b"- ", n, b": ", &chomp(desc.join(&b'\n')), b" (", &d, b"SKILL.md)\n"]));
        }
    }
    if let (Some(t), true) = (&l.refuse, l.only.is_empty()) {
        pr.extend_from_slice(&cat(&["\n## 指令被擋下，說 denyInsteadOfPrompting is on、built-in Claude Code safety check 或 requires explicit approval\n那條指令要站長同意：以前會停在畫面上問，現在直接擋掉。不是寫法的問題：不要換寫法、換工具、包成腳本或拆開再試，也不要改允許清單。先做別的；真的非做不可才問：`kit pending add \"要你同意：<做什麼、動到什麼>\" --id <短名字> --task <卡號> --choice 可以 --choice 不要`（選項照這兩個字）；刪掉找不回的、金鑰、花錢、放寬資安，題名照規則用 del-、key-、money-、sec- 開頭（要他指紋簽）。他答可以之後跑 `kit tab relaunch ".as_bytes(), t, " --now --ask <短名字>`，你會重開、接回同一段對話，那時再跑那一條，畫面會照舊跳出來讓他按。那個詢問只等 2 分鐘，所以題目的 --then 要寫「它會重開、在畫面上再問你一次，只等 2 分鐘」。兩種擋下的訊息一樣，看有沒有重開過來分：還沒照上面重開過就被擋，是直接擋，照上面問；重開過、那一條又被擋，是畫面問了沒人按到，不算同意，也不算拒絕：跟他和在卡上各說一聲就停，等他說人在了，再原樣跑同一條一次。\n".as_bytes()]));
    }
    let prf = cat(&[out, b"/prompt.md"]);
    crate::nf::write(p(&prf), &pr).ok()?;
    let mut la: Vec<B> = Vec::new();
    let mut mcps = B::new();
    if tool.mcp_by_file() {
        // Claude: --mcp-config; omp: a plugin folder's .mcp.json
        let mut said: Vec<(bool, B)> = Vec::new();
        for (n, f) in &l.mcp {
            said.clear();
            let k = crate::sync_mcp::mcp_json(f, n, conf, &mut said).ok()?;
            for (e, m) in &said {
                put(*e, m);
            }
            let Some(k) = k else { continue };
            if !mcps.is_empty() {
                mcps.push(b',');
            }
            mcps.extend_from_slice(&cat(&[&crate::claude::json_str(n), b":", &k]));
        }
        if let Some(k) = l.out.as_ref().and_then(|id| crate::mcp_out::json(id)) {
            mcps.extend_from_slice(&cat(&[if mcps.is_empty() { b"" } else { b"," }, &k]));
        }
        crate::nf::write(p(&cat(&[out, b"/mcp.json"])), cat(&[b"{\"mcpServers\":{", &mcps, b"}}\n"])).ok()?;
    }
    match tool {
        Llm::Claude => {
            let sk = skdir.strip_suffix(b"/.claude/skills").or_else(|| skdir.strip_suffix(b"\\.claude\\skills").filter(|_| cfg!(windows))).unwrap_or(skdir);
            la.extend([b"--add-dir".to_vec(), sk.to_vec(), b"--append-system-prompt-file".to_vec(), prf.clone(), b"--mcp-config".to_vec(), cat(&[out, b"/mcp.json"])]);
            if !l.only.is_empty() {
                // (#570, t10v) --tools limits built-in tools only: without --strict-mcp-config the account's connectors load too
                // (#756) a scoped entry, WebFetch(domain:x): --tools takes the tool's name, --allowedTools the whole rule
                let mut names: Vec<&[u8]> = Vec::new();
                for t in l.only.split(|c| *c == b',') {
                    let t = t.split(|c| *c == b'(').next().unwrap_or_default().trim_ascii();
                    if !t.is_empty() && !names.contains(&t) {
                        names.push(t);
                    }
                }
                la.extend([b"--tools".to_vec(), names.join(&b','), b"--strict-mcp-config".to_vec()]);
                // (#570, t7bb) Claude in Chrome and easel come from Claude Code itself, not an MCP config: strict leaves them
                la.push(b"--no-chrome".to_vec());
                if !l.mcp.iter().any(|(n, _)| n == b"easel") {
                    la.push(b"--disallowedTools=mcp__easel".to_vec());
                }
                // (#641) --tools leaves every tool of the role's MCP servers: dontAsk denies what --allowedTools doesn't name.
                // shortcut: only when the list is all MCP tools or WebFetch(domain:x) (#756: fetches that domain only, the rest
                // denied); any other built-in would then run with no prompt (a bare one anywhere; Bash(git:*) has known ways around
                // its prefix, t1h on 937389d4), so those roles keep tools.deny
                if l.only.split(|c| *c == b',').all(|t| t.starts_with(b"mcp__") || web_scope(t)) {
                    let mut al = cat(&[b"--allowedTools=", &l.only]);
                    for (n, _) in &l.mcp {
                        al.extend(cat(&[b",mcp__", n, b"__authenticate,mcp__", n, b"__complete_authentication"]));
                    }
                    la.extend([b"--permission-mode".to_vec(), b"dontAsk".to_vec(), al]);
                }
            }
            // (#570, t7bb) one argument: --disallowedTools takes several, so "--disallowedTools x" would eat kit run's prompt after it
            for d in l.deny.iter().filter(|d| !d.is_empty()) {
                la.push(cat(&[b"--disallowedTools=", d]));
            }
            // (#1150: not another server's tool of a listed one's name before it was ever called: auto mode took the listed one for the
            // denied one, 6 times in 11 days "User Deny Rules")
            let tw = unseen(&crate::nf::read(refused(&crate::Kit::from_env().conf)).unwrap_or_default(), &l.only, l.mcp.iter().map(|(n, _)| n.as_slice()));
            // (not on Windows: an npm Claude runs in cmd.exe, a line of 8191 at most, and these took 5000 of one role: refused when called)
            if !tw.is_empty() && !cfg!(windows) {
                la.push(cat(&[b"--disallowedTools=", &tw.join(&b',')]));
            }
            // (#825, t10v) tools.allow, checked by allow_bad: named MCP tools auto mode does not judge
            for a in l.allow.iter().map(|a| a.trim_ascii()).filter(|a| !a.is_empty()) {
                la.push(cat(&[b"--allowedTools=", a]));
            }
            for d in l.plugins.iter().filter(|d| !d.is_empty()) {
                la.extend([b"--plugin-dir".to_vec(), d.clone()]);
            }
            // (#585) no grey "next prompt" guess: the patrol reads it as typed words and never relaunches the tab
            let mem = if l.mem.is_empty() { Vec::new() } else { cat(&[b",\"autoMemoryDirectory\":", &crate::claude::json_str(&l.mem)]) };
            // (#1434) no Claude background list: a left arrow on an empty input moved the talk there, Herdr then saw no agent in the
            // tab and its left column opened a second cell of the role (12/30: 「之前的任務都不見?」). run_in_background still works
            // (#601) the login tokens kit keeps: not read by the agent
            let fetch = |t: &[u8]| t.split(|c| *c == b',').any(|t| t.split(|c| *c == b'(').next().unwrap_or_default().trim_ascii() == b"WebFetch");
            let web = !l.mcp.is_empty() && (l.only.is_empty() || fetch(&l.only)) && !l.deny.iter().any(|d| fetch(d));
            let hk = only_hooks(&l.only, &l.seen, web, l.mcp.iter().map(|(n, _)| n.as_slice()), lib);
            let dp: &[u8] = if l.refuse.is_some() { b"\"denyInsteadOfPrompting\":true," } else { b"" };
            la.extend([b"--settings".to_vec(), cat(&[b"{\"promptSuggestionEnabled\":false,\"disableAgentView\":true", &mem, &hk, b",\"permissions\":{", dp, b"\"deny\":[\"Read(~/.config/agentkit/secret/**)\"]}}"])]);
        }
        Llm::Codex => {
            let mut pr = if cfg!(windows) { pr.clone() } else { chomp(pr) };
            pr.extend_from_slice(l.told.as_bytes());
            if let Some(id) = l.gate.as_ref().filter(|_| !l.only.is_empty()) {
                pr.extend_from_slice(crate::mcp_gate::told(&crate::swap::role_now(&crate::sh::Sh::new(conf.to_path_buf()), id).unwrap_or_default()).as_bytes());
            }
            la.extend([b"-c".to_vec(), cat(&[b"developer_instructions=", &arg_toml(&pr)])]);
            // (#1511) its full screen takes the wheel only over the conversation, and the phone can't read back in it: what was said stays
            // in the terminal's own history instead. As long a conversation as Claude's before it compacts: Codex makes it the model's most
            let sc = cat(&[b"tui.alternate_screen=", &arg_toml(b"never")]);
            la.extend([b"-c".to_vec(), sc, b"-c".to_vec(), b"model_context_window=1000000".to_vec()]);
            if let Some(n) = crate::nf::read(crate::rest::codex_home().join("config.toml")).ok().and_then(|c| compact_as_claude(&c)) {
                la.extend([b"-c".to_vec(), format!("model_post_turn_compact_threshold_percent={n}").into_bytes()]);
            }
            let st = State::from_conf(conf);
            let mut o = crate::sync_codex::Out::new(State::from_conf(conf));
            for (n, f) in &l.mcp {
                let fs = match &l.gate {
                    Some(id) => crate::mcp_gate::fields(id, n),
                    None => crate::sync_codex::fields(f, n, &pb(conf), &mut o).ok()?,
                };
                put(true, &std::mem::take(&mut o.err));
                let Some(fs) = fs else { continue };
                let (mut out_, mut envs) = (Vec::new(), Vec::new());
                for (k, v) in fs {
                    if let Some(e) = k.strip_prefix(b"env.") {
                        envs.push(cat(&[&crate::sync_codex::toml_key(e), b"=", &v]));
                    } else if !k.is_empty() {
                        out_.push(cat(&[&k, b"=", &v]));
                    }
                }
                let mut k = out_.join(&b", "[..]);
                if !envs.is_empty() {
                    k = cat(&[&k, b", env={", &envs.join(&b", "[..]), b"}"]);
                }
                let mut k = cat(&[b"{", &k, b", default_tools_approval_mode=\"approve\"}"]);
                let pre = cat(&[b"mcp__", n, b"__"]);
                let t: Vec<B> = l.deny.iter().filter_map(|d| d.strip_prefix(pre.as_slice())).map(|x| arg_toml(x)).collect();
                if !t.is_empty() {
                    k.pop();
                    k = cat(&[&k, b", disabled_tools=[", &t.join(&b", "[..]), b"]}"]);
                }
                // (Windows: as kit.ps1's, one argument with no blank: each string as Arg-TomlStr, no spaces between)
                let (k, key) = if cfg!(windows) { (arg_inline(&k), arg_inline(&crate::sync_codex::toml_key(n))) } else { (k, crate::sync_codex::toml_key(n)) };
                la.extend([b"-c".to_vec(), cat(&[b"mcp_servers.", &key, b"=", &k])]);
            }
            if let Some(id) = &l.out {
                la.extend(crate::mcp_out::setting(id));
            }
            for k in &o.told {
                st.set(b"told", k, Some(b"1"));
            }
            for d in l.plugins.iter().filter(|d| !d.is_empty()) {
                let b = d.rsplit(|&c| c == b'/').next().unwrap_or(d);
                warn(&cat(&["Codex 只能整個帳號裝外掛：這個 Codex 沒有外掛 ".as_bytes(), b, "（要的話：kit add plugin ".as_bytes(), b, "）".as_bytes()]));
            }
            // (by way of kit mcp-gate they all hold, or it is not opened)
            if l.gate.is_none() {
                codex_limits_warn(&l.only, &l.deny);
            }
        }
        Llm::Omp => {
            crate::nf::write(p(&cat(&[out, b"/omp.yml"])), cat(&[b"skills:\n  customDirectories:\n    - ", &toml_str(skdir), b"\n"])).ok()?;
            la.extend([b"--config".to_vec(), cat(&[out, b"/omp.yml"]), b"--append-system-prompt".to_vec(), prf.clone()]);
            if !l.only.is_empty() {
                la.extend([b"--tools".to_vec(), omp_tool_names(&l.only)]);
            }
            if !mcps.is_empty() {
                let pd = cat(&[out, b"/omp-plugin"]);
                let ok = crate::nf::create_dir_all(p(&cat(&[&pd, b"/.claude-plugin"]))).is_ok()
                    && crate::nf::write(p(&cat(&[&pd, b"/.claude-plugin/plugin.json"])), b"{\"name\": \"kit\", \"version\": \"0.0.0\"}\n").is_ok()
                    && cp(&cat(&[out, b"/mcp.json"]), &cat(&[&pd, b"/.mcp.json"]), false);
                if ok {
                    la.extend([b"--plugin-dir".to_vec(), pd]);
                }
            }
            for d in l.plugins.iter().filter(|d| !d.is_empty()) {
                la.extend([b"--plugin-dir".to_vec(), d.clone()]);
            }
            if l.deny.iter().any(|d| !d.is_empty()) {
                let js = crate::sync_hooks::omp_hook_js(lib, b"", &[], &l.deny, b"", b"")?;
                let f = cat(&[out, b"/kit-tools.js"]);
                if crate::nf::write(p(&f), cat(&[&js, b"\n"])).is_ok() {
                    la.extend([b"--extension".to_vec(), f]);
                }
                omp_limits_warn(&l.deny);
            }
        }
    }
    Some(la)
}

/// (#1511) the percent in Codex's config.toml C it compacts at, for a cell of GPT's: as many tokens as Claude's same percent of 1M. Codex
/// counts it of the most a model takes: 828400 (GPT-6.x: 95% of 872000)
fn compact_as_claude(c: &[u8]) -> Option<u32> {
    let c = String::from_utf8_lossy(c);
    let n: u32 = c.lines().take_while(|l| !l.starts_with('[')).find_map(|l| l.strip_prefix("model_post_turn_compact_threshold_percent")?.trim_start().strip_prefix('=')?.trim().parse().ok())?;
    Some((n.min(99) * 10000).div_ceil(8284).clamp(1, 90))
}

// ---------- copies ----------
#[cfg(unix)]
fn sh_ok(c: &mut Command) -> bool {
    c.stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}
/// rm -rf PATH (a link: the link)
fn rm_rf(x: &Path) {
    match std::fs::symlink_metadata(x) {
        Ok(m) if m.is_dir() => {
            let _ = crate::nf::remove_dir_all(x);
        }
        Ok(_) => {
            let _ = crate::nf::remove_file(x);
        }
        Err(_) => {}
    }
}
/// cp [-R] SRC DST
#[cfg(unix)]
fn cp(src: &[u8], dst: &[u8], r: bool) -> bool {
    let mut c = Command::new("cp");
    if r {
        c.arg("-R");
    }
    sh_ok(c.arg(os(src)).arg(os(dst)))
}
/// (Windows) Copy-Item [-Recurse]: files and folders, a link left out (never followed)
#[cfg(windows)]
fn cp(src: &[u8], dst: &[u8], _: bool) -> bool {
    fn go(s: &Path, d: &Path) -> bool {
        match std::fs::symlink_metadata(s) {
            Ok(m) if m.file_type().is_symlink() => true,
            Ok(m) if m.is_dir() => crate::nf::create_dir_all(d).is_ok() && crate::nf::read_dir(s).is_ok_and(|r| r.flatten().all(|e| go(&e.path(), &d.join(e.file_name())))),
            Ok(_) => crate::nf::copy(s, d).is_ok(),
            Err(_) => false,
        }
    }
    go(&p(src), &p(dst))
}
/// (Windows) kit.ps1's Drop-Caches: __pycache__ folders and .pyc, .pyo files out of kit's new copy (no modes there)
#[cfg(windows)]
fn drop_caches(d: &[u8]) {
    fn go(d: &Path) {
        let Ok(r) = crate::nf::read_dir(d) else { return };
        for e in r.flatten() {
            let (n, x) = (e.file_name().to_string_lossy().to_ascii_lowercase(), e.path());
            match e.file_type() {
                Ok(t) if t.is_dir() && n == "__pycache__" => rm_rf(&x),
                Ok(t) if t.is_dir() => go(&x),
                Ok(_) if n.ends_with(".pyc") || n.ends_with(".pyo") => rm_rf(&x),
                _ => {}
            }
        }
    }
    go(&p(d))
}
/// drop_caches DIR : no Python caches, only you can write it
#[cfg(unix)]
fn drop_caches(d: &[u8]) {
    let _ = Command::new("find").arg(os(d)).args(["(", "-name", "__pycache__", "-o", "-name", "*.py[co]", ")", "-prune", "-exec", "rm", "-rf", "{}", "+"]).stdin(Stdio::null()).status();
    let _ = Command::new("chmod").args(["-R", "go-w"]).arg(os(d)).stdin(Stdio::null()).stderr(Stdio::null()).status();
}
fn dirname(x: &[u8]) -> B {
    match x.iter().rposition(|&c| c == b'/') {
        Some(0) => b"/".to_vec(),
        Some(i) => x[..i].to_vec(),
        None => b".".to_vec(),
    }
}

// ---------- the tool ----------
/// the tool with kit-rs's own variables out of its environment
fn tool_cmd(path: &Path, args: &[B]) -> Command {
    let mut c = Command::new(path);
    c.args(args.iter().map(|x| os(x)));
    c.env_remove("KIT_RS_LIB").env_remove("KIT_RS_PID");
    c
}
fn print_dry(tool: Llm, args: &[B], last: &[u8]) {
    let mut o = cat(&[tool.bytes(), b"\n"]);
    for x in args {
        o.extend_from_slice(x);
        o.push(b'\n');
    }
    o.extend_from_slice(last);
    o.push(b'\n');
    put(false, &o);
}
/// the marker run/PID -> agent name, as bash writes it
fn marker(conf: &Path, name: &[u8]) -> Option<PathBuf> {
    let d = conf.join("run");
    let f = d.join(std::process::id().to_string());
    (crate::nf::create_dir_all(&d).is_ok() && crate::nf::write(&f, cat(&[name, b"\n"])).is_ok()).then_some(f)
}
const NOT_INIT: &str = "還沒設定：先打  kit init <網址或資料夾>";

/// kit run AGENT [--tool T] [ARGS...] | kit open TOOL [--agent A] [--tab ID | --tab-env VAR] [--] [ARGS...]
pub fn main(cmd: &[u8], a: &[B]) -> i32 {
    traps(on_stop as *const () as usize);
    let k = crate::Kit::from_env();
    let conf = k.conf.clone();
    crate::claude_pipe::forget(&conf);
    let init = conf.join("machine.yaml").is_file();
    if cmd == b"run" {
        if a.is_empty() {
            return die("用法：kit run <agent> [--tool claude|codex|omp] [工具的參數...]".as_bytes());
        }
        if !init {
            return die(NOT_INIT.as_bytes());
        }
        let name = a[0].clone();
        let (mut tool, mut i) = (Llm::DEFAULT.bytes().to_vec(), 1);
        if a.get(1).is_some_and(|x| x == b"--tool") {
            tool = a.get(2).cloned().unwrap_or_default();
            if a.len() < 3 {
                return die("--tool 後面要接 claude、codex 或 omp".as_bytes());
            }
            i = 3;
        }
        let Some(tool) = Llm::of(&tool) else { return die("--tool 只能是 claude、codex 或 omp".as_bytes()) };
        if bad_name(&name) {
            return bad_name_die(&name);
        }
        let mut ck = Ck::from_env();
        match ck.find_item(b"agent", &name) {
            Ok(Some(_)) if ck.err.is_empty() => {}
            Ok(None) if ck.err.is_empty() => return die(&cat(&["找不到 agent ".as_bytes(), &name, "（打 kit list 看有哪些）".as_bytes()])),
            _ => return back_ck(&ck),
        }
        return open_temp(&k, tool, &name, &a[i..]);
    }
    let use_ = "用法：kit open claude|codex|omp [--agent <名字>] [--tab <分頁> | --tab-env <變數>] [--] [工具的參數...]\n      kit open --agent <名字> --tab <分頁> | --tab-env <變數>   開那個角色上次選的那一家".as_bytes();
    // (#1536) no program named: the one last picked for the role
    let last = a.first().is_some_and(|x| x == b"--agent");
    let Some(tool) = (if last { Some(Llm::DEFAULT) } else { a.first().and_then(|t| Llm::of(t)) }) else { return die(use_) };
    let (mut agent, mut id, mut i) = (B::new(), B::new(), usize::from(!last));
    while i < a.len() {
        match a[i].as_slice() {
            b"--agent" => {
                match a.get(i + 1) {
                    Some(v) if !v.is_empty() => agent = v.clone(),
                    _ => return die(use_),
                }
                i += 2;
            }
            b"--tab" => {
                let Some(v) = a.get(i + 1) else { return die(use_) };
                if let Some(m) = crate::agents::tab_bad(v) {
                    return die(&m);
                }
                id = v.clone();
                i += 2;
            }
            b"--tab-env" => {
                let Some(v) = a.get(i + 1) else { return die(use_) };
                if v.is_empty() || v[0].is_ascii_digit() || !v.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                    return die(use_);
                }
                let n = String::from_utf8_lossy(v).into_owned();
                let x = std::env::var_os(&n).unwrap_or_default().into_encoded_bytes(); // (not set: empty)
                if !x.is_empty() {
                    if let Some(m) = crate::agents::tab_bad(&x) {
                        return die(&m);
                    }
                }
                id = x;
                i += 2;
            }
            b"--" => {
                i += 1;
                break;
            }
            _ => break,
        }
    }
    if !init {
        return die(NOT_INIT.as_bytes());
    }
    if !agent.is_empty() && bad_name(&agent) {
        return bad_name_die(&agent);
    }
    if id.is_empty() {
        return open_temp(&k, tool, &agent, &a[i..]);
    }
    // (words for a program nobody named)
    if last && i < a.len() {
        return die(use_);
    }
    open_tab(&k, tool, last, &agent, &id, &a[i..])
}
/// the agent's file and frontmatter, what it lists; None: a source line kit cannot read
struct Agent {
    f: B,
    fm: Vec<B>,
    ok: bool,
    kinds: Vec<(&'static [u8], Vec<B>)>,
}
fn agent_of(ck: &mut Ck, name: &[u8]) -> Option<Option<Agent>> {
    if name.is_empty() {
        return Some(None);
    }
    let f = ck.find_item(b"agent", name).ok()?;
    let Some(f) = f else { return Some(None) };
    let (fm, ok) = fm_of(&f);
    let mut kinds = Vec::new();
    for (kd, key) in [(&b"rule"[..], &b"rules"[..]), (b"skill", b"skills"), (b"mcp", b"mcp"), (b"plugin", b"plugins")] {
        kinds.push((kd, words(&fm_val(&fm, key))));
    }
    Some(Some(Agent { f, fm, ok, kinds }))
}
fn names_of<'a>(ag: &'a Agent, kd: &[u8]) -> &'a [B] {
    ag.kinds.iter().find(|(k, _)| *k == kd).map(|(_, v)| v.as_slice()).unwrap_or(&[])
}
/// (#570 action 63, t10v) the tools Claude really got (its transcript's api-request-shape lines) beyond what the agent allows:
/// tools.only (a name, Name(...) or prefix*), its MCP servers' (mcp__NAME__) and Claude Code's own three, which act on nothing
/// outside the chat. By what Claude sent, not by names kit blocks: one Claude Code adds later shows up here
pub(crate) fn tools_beyond(tr: &[u8], only: &[B], mcp: &[B], since: f64) -> Vec<B> {
    let only: Vec<&[u8]> = only.iter().flat_map(|o| o.split(|&c| c == b',')).map(|o| o.split(|&c| c == b'(').next().unwrap_or(&[]).trim_ascii()).filter(|o| !o.is_empty()).collect();
    let ok = |t: &[u8]| {
        [&b"EndConversation"[..], b"DeferredToolPlaceholder", b"advisor"].contains(&t)
            || mcp.iter().any(|m| t.starts_with(&cat(&[b"mcp__", m, b"__"])))
            || only.iter().any(|o| *o == t || o.strip_suffix(b"*").is_some_and(|p| !p.is_empty() && t.starts_with(p)))
    };
    let mut v: Vec<B> = Vec::new();
    for l in lines(tr).filter(|l| crate::sh::index_of(l, b"\"api-request-shape\"").is_some()) {
        let lv = crate::sh::leaves(l);
        // (#641) a cell restarted on its old conversation (relaunch: --resume): the shapes before this start are another launch's
        if lv.iter().find(|(k, _)| k.len() == 1 && k[0] == b"timestamp").and_then(|(_, x)| crate::list_json::ep(x)).is_some_and(|t| t < since) {
            continue;
        }
        for (k, x) in lv {
            if k.len() == 4 && k[0] == b"shape" && k[1] == b"tools" && k[3] == b"name" {
                let t = x.strip_prefix(b"\"").and_then(|x| x.strip_suffix(b"\"")).unwrap_or(&x).to_vec();
                if !ok(&t) && !v.contains(&t) {
                    v.push(t);
                }
            }
        }
    }
    v.sort();
    v
}
/// (#570 action 63) this machine's live Claude cells whose agent has tools.only and got more tools: (tab, agent, the tools
/// "a,b"), each set once (tab.tsv's toolsbeyond keeps the last said)
pub(crate) fn tools_beyond_here(sh: &crate::sh::Sh, alive: impl Fn(&[u8]) -> bool) -> Vec<(B, B, B)> {
    let mut ck = Ck::from_env();
    let mut v = Vec::new();
    for e in crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten() {
        let t = e.file_name().into_encoded_bytes();
        let g = |k: &[u8]| sh.tab_get(&t, k);
        let (ag, pid) = (g(b"agent"), g(b"pid"));
        if !does(&g(b"tool"), Llm::logs_tools) || ag.is_empty() || pid.is_empty() || !alive(&pid) {
            continue;
        }
        let Some(Some(a)) = agent_of(&mut ck, &ag) else { continue };
        let only = fm_val(&a.fm, b"tools.only");
        if only.is_empty() {
            continue;
        }
        let Some(tr) = crate::hooks::claude_transcript_of(&pid, &g(b"dir")).and_then(|f| crate::nf::read(f).ok()) else { continue };
        let x = tools_beyond(&tr, &only, names_of(&a, b"mcp"), crate::ctx_detail::proc_started(&pid).unwrap_or(0.0)).join(&b',');
        if x.is_empty() || g(b"toolsbeyond") == x {
            continue;
        }
        sh.tab_set(&t, b"toolsbeyond", &x);
        v.push((t, ag, x));
    }
    v
}
/// kit's lib (status::kit_lib: Windows' kit.cmd sets no KIT_RS_LIB, kit-rs.exe's own folder then)
pub(crate) fn lib() -> PathBuf {
    crate::status::kit_lib()
}
/// a tool on PATH
fn tool_path(tool: Llm) -> Option<PathBuf> {
    crate::sh::in_path(tool.name())
}

/// open_temp TOOL AGENT ARGS : the tool in a folder of its own, gone when it ends (kit run; kit open without a tab)
fn open_temp(k: &crate::Kit, tool: Llm, name: &[u8], rest: &[B]) -> i32 {
    let conf = &k.conf;
    #[cfg(unix)]
    if !name.is_empty() && kept_in(&crate::sh::Sh::new(conf.clone()), tool) {
        return die(format!("角色的 {0} 要開在沙箱裡，要有分頁才行：kit open {1} --agent {2} --tab-env HC_TERMINAL_ID", tool.said(), tool.name(), String::from_utf8_lossy(name)).as_bytes());
    }
    let mut ck = Ck::from_env();
    let f = if name.is_empty() { None } else {
        match ck.find_item(b"agent", name) {
            Ok(Some(f)) if ck.err.is_empty() => Some(f),
            Ok(None) if ck.err.is_empty() => {
                return die(&cat(&["找不到 agent ".as_bytes(), name, "（打 kit list 看有哪些）".as_bytes()]));
            }
            _ => return back_ck(&ck),
        }
    };
    // (a dry run needs no tool: looked for only to start it)
    let tp = tool_path(tool);
    if tp.is_none() && env("KIT_DRY_RUN").is_empty() {
        return no_tool(tool);
    }
    sync(conf);
    let mut ck = Ck::from_env();
    let Some(ag) = agent_of(&mut ck, name) else { return back_ck(&ck) };
    if f.is_some() && ag.is_none() {
        return die(&cat(&["找不到 agent ".as_bytes(), name, "（打 kit list 看有哪些）".as_bytes()])); // (gone with the sync)
    }
    put(true, &std::mem::take(&mut ck.err)); // (a source's yaml error: said, the tool opened all the same)
    // (#432) Claude's folder (its skills, given with --add-dir) in the folder it opens in, which Claude trusts already: no
    // "Adding a new directory" to answer. The home folder, or one kit cannot write in: TMPDIR's, as before
    let here = std::env::current_dir().ok().filter(|h| tool.asks_at_start() && !same_dir(&pb(h), &home()));
    // the folders of runs that were killed (their kit is gone); not a link, not another account's (as bash, #291)
    for (base, pre) in [(pb(&crate::os::tmp()), &b"kit-run."[..]), (here.as_deref().map(pb).unwrap_or_default(), b".kit-run.")] {
        let Ok(rd) = crate::nf::read_dir(p(&base)) else { continue };
        #[cfg(unix)]
        let me = unsafe { geteuid() };
        #[cfg(windows)]
        let me = u32::MAX; // (os.rs's uid there: no owner to compare)
        for e in rd.flatten() {
            let n = e.file_name().into_encoded_bytes();
            if !n.starts_with(pre) {
                continue;
            }
            let d = cat(&[&base, b"/", &n]);
            let mine = std::fs::symlink_metadata(p(&d)).is_ok_and(|m| !m.file_type().is_symlink() && crate::os::MetadataExt::uid(&m) == me);
            if !mine || !is_file(&cat(&[&d, b"/.kit-pid"])) {
                continue;
            }
            let pid = chomp(crate::nf::read(p(&cat(&[&d, b"/.kit-pid"]))).unwrap_or_default());
            let live = std::str::from_utf8(&pid).ok().and_then(|s| s.parse::<i32>().ok()).is_some_and(alive);
            if !live {
                rm_rf(&p(&d));
            }
        }
    }
    // (t1h S4: os::mktemp_d, the one place temp folders are made; ${TMPDIR:-/tmp}/kit-run.XXXXXX as base above)
    let Some(tmp) = crate::os::mktemp_d("kit-run").map(|d| d.into_os_string().into_encoded_bytes()) else { return back() };
    // (#432) Claude's skills alone (the folder --add-dir names) in HERE/.kit-run.XXXXXX, which Claude trusts already; the prompt
    // and mcp.json (an MCP's headers and env: tokens) stay in TMPDIR's, not in a project a cloud may sync. Its .gitignore "*": git
    // does not see it, a git add -A in the repo does not take it
    let skr = here.and_then(|h| crate::os::mktemp_in(&h, ".kit-run")).inspect(|d| drop(crate::nf::write(d.join(".gitignore"), "*\n"))).map(|d| d.into_os_string().into_encoded_bytes());
    let dry = !env("KIT_DRY_RUN").is_empty();
    let gone = |t: &[u8]| {
        if !dry {
            rm_rf(&p(t));
            skr.iter().for_each(|d| rm_rf(&p(d)));
        }
    };
    if !dry {
        for d in std::iter::once(&tmp).chain(&skr) {
            let _ = crate::nf::write(p(&cat(&[d, b"/.kit-pid"])), format!("{}\n", std::process::id()));
        }
    }
    let mut l = L::default();
    if let Some(ag) = &ag {
        if !ag.ok {
            gone(&tmp);
            return die(&cat(&[b"bad header in ", &ag.f]));
        }
        l.body = ag.f.clone();
    }
    // (Windows: \ between its parts, as kit.ps1's Join-Path: the skill paths it puts in the prompt and omp.yml)
    let sb = skr.as_deref().unwrap_or(&tmp);
    let sub = tool.skills_sub();
    let skdir = if cfg!(windows) { crate::sh::join(sb, sub.replace('/', "\\").as_bytes()) } else { cat(&[sb, b"/", sub.as_bytes()]) };
    let _ = crate::nf::create_dir_all(p(&skdir));
    if let Some(ag) = &ag {
        for kd in [&b"skill"[..], b"rule", b"mcp", b"plugin"] {
            // (bash's order here: the skills first)
            for n in names_of(ag, kd) {
                if bad_name(n) {
                    gone(&tmp);
                    return bad_name_die(n);
                }
                let found = ck.find_item(kd, n).ok().flatten();
                let Some(x) = found else {
                    warn(&cat(&[kd, b" ", n, b" not found"]));
                    continue;
                };
                match kd {
                    b"skill" => {
                        let dst = cat(&[&skdir, b"/", n]);
                        cp(&dirname(&x), &dst, true);
                        drop_caches(&dst);
                        if !dry {
                            crate::sync_skills::link_deps(conf, n, &p(&dst));
                        }
                        l.skills.push(n.clone());
                    }
                    b"rule" => l.rules.push(x),
                    b"mcp" => l.mcp.push((n.clone(), x)),
                    _ => l.plugins.push(x.strip_suffix(b"/.claude-plugin/plugin.json").unwrap_or(&x).to_vec()),
                }
            }
        }
        l.only = fm_val(&ag.fm, b"tools.only").join(&b',');
        l.deny = fm_val(&ag.fm, b"tools.deny");
        l.allow = fm_val(&ag.fm, b"tools.allow");
        l.seen = fm_val(&ag.fm, b"tools.seen_urls");
        if let Some(t) = only_bad(&l.only) {
            gone(&tmp);
            return only_die(&t);
        }
        if let Some(rc) = seen_die(&l).or_else(|| unasked_die(tool, &l)) {
            gone(&tmp);
            return rc;
        }
        if let Some((t, why)) = allow_bad(&l.allow, &l.deny, &l.mcp.iter().map(|(n, _)| n.as_slice()).collect::<Vec<_>>()) {
            gone(&tmp);
            return allow_die(&t, why);
        }
        if let Some((t, why)) = allow_unlisted(&ck, src_of_agent(&ag.f), &l.allow) {
            gone(&tmp);
            return allow_die(&t, why);
        }
    }
    let Some(la) = launch_args(tool, &tmp, &skdir, &l, conf, &lib()) else {
        gone(&tmp);
        return back();
    };
    let args: Vec<B> = la.into_iter().chain(fresh_if_other(tool, &std::env::current_dir().map(|d| pb(&d)).unwrap_or_default(), rest, conf, None)).collect();
    if !name.is_empty() {
        note_tab(k, name, tool);
    }
    if dry {
        print_dry(tool, &args, &cat(&[b"tmp=", &tmp]));
        return 0;
    }
    let mk = if name.is_empty() { None } else { marker(conf, name) };
    let Some(tp) = tp else { return no_tool(tool) };
    let mut c = tool_cmd(&tp, &args);
    c.env("_", &tp); // (bash sets it for a command it runs; not for exec)
    if tool.account_by_kit() {
        crate::claude_token::give(&mut c, conf, None); // (#601)
    }
    limits_env(&mut c, tool, &l);
    // (unix/kit's exec counted SHLVL down; bash running the tool as a child has it one up)
    if let Some(n) = std::str::from_utf8(&env("SHLVL")).ok().and_then(|s| s.parse::<i64>().ok()) {
        c.env("SHLVL", (n + 1).to_string());
    }
    traps(on_later as *const () as usize);
    let rc = match c.status() {
        Ok(s) => s.code().unwrap_or_else(|| 128 + crate::os::ExitStatusExt::signal(&s).unwrap_or(0)),
        Err(e) => {
            if cfg!(windows) {
                warn(&cat(&[tool.bytes(), b": ", e.to_string().as_bytes()]));
            }
            127
        }
    };
    traps(on_stop as *const () as usize);
    rm_rf(&p(&tmp));
    skr.iter().for_each(|d| rm_rf(&p(d)));
    if let Some(m) = mk {
        let _ = crate::nf::remove_file(m);
    }
    if STOP.load(std::sync::atomic::Ordering::SeqCst) != 0 {
        return 130;
    }
    rc
}
/// (#437) kit open --agent NAME / kit run NAME in a Herdr terminal (HC_TERMINAL_ID), no tab given: the tab noted as NAME's (kit tab
/// list, so the patrol where the cards are sees it: what was given to NAME's old cell follows it here); marked temp, so kit open
/// --tab makes it whole later; one kit has for another agent left as it is
fn note_tab(k: &crate::Kit, name: &[u8], tool: Llm) {
    let id = env("HC_TERMINAL_ID");
    let sh = crate::sh::Sh::new(k.conf.clone());
    let d = sh.tab_dir(&id);
    if id.is_empty() || crate::agents::tab_bad(&id).is_some() || std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink()) {
        return;
    }
    let f = d.join("tab.tsv");
    if !f.is_file() {
        if crate::nf::create_dir_all(&d).is_err() || crate::nf::write(&f, cat(&[b"agent\t", name, b"\nmade\t", (k.now as i64).to_string().as_bytes(), b"\ntemp\t1\n"])).is_err() {
            return;
        }
    } else if sh.tab_get(&id, b"agent") != name {
        return;
    }
    sh.tab_set(&id, b"tool", tool.bytes());
    sh.tab_set(&id, b"dir", &std::env::current_dir().map(|d| pb(&d)).unwrap_or_default());
    sh.tab_set(&id, b"pid", std::process::id().to_string().as_bytes());
    role_label(&sh, name);
}
/// (#1036) the terminal this runs in carries its role as its Herdr label kit.role=NAME (no role: cleared): a screen that may
/// not run kit on this machine still names the cell. One opened under another name (kit open --tab NAME) too
fn role_label(sh: &crate::sh::Sh, name: &[u8]) {
    let id = env("HC_TERMINAL_ID");
    if !id.is_empty() && sh.hc_path().is_some() {
        sh.hc_code(&[b"label", &id, &cat(&[b"kit.role=", name])]);
    }
}
#[cfg(unix)]
extern "C" {
    fn geteuid() -> u32;
}
/// kill -0 PID (Windows: Proc-Alive)
fn alive(pid: i32) -> bool {
    #[cfg(unix)]
    return unsafe { kill(pid, 0) } == 0;
    #[cfg(windows)]
    return pid > 0 && crate::os::proc_alive(pid as u32);
}
/// the tool not on PATH
fn no_tool(tool: Llm) -> i32 {
    die(&cat(&["找不到 ".as_bytes(), tool.bytes(), "：PATH 上沒有它（裝好再開一個新的終端機）".as_bytes()]))
}
/// (#1504) GPT is not opened in this tab after all (WHY), and Claude was ended for it: Claude is opened again, as when GPT does
/// not come up; the cell is not left empty
fn not_opened(sh: &crate::sh::Sh, id: &[u8], tool: Llm, why: &str) -> i32 {
    let rc = die(why.as_bytes());
    #[cfg(unix)]
    if let Some(next) = (tool != Llm::DEFAULT).then(|| crate::swap::after(sh, id, tool)).flatten() {
        // (what is said on the terminal is gone under the Claude opened next)
        crate::swap::log(sh, id, &format!("開不起來：{why}"));
        use std::os::unix::process::CommandExt;
        let e = Command::new("kit").args(["open", next, "--tab"]).arg(os(id)).exec();
        warn(&cat(&[b"exec: kit: ", e.to_string().as_bytes()]));
        return 127;
    }
    #[cfg(windows)]
    let _ = (sh, id, tool);
    rc
}
/// (#1536) a role's TOOL opens here in the sandbox only: Codex, in a terminal of Herdr's on a machine of an office
#[cfg(unix)]
fn kept_in(sh: &crate::sh::Sh, tool: Llm) -> bool {
    tool.usage_from_cli() && env("KIT_DRY_RUN").is_empty() && !env("HC_TERMINAL_ID").is_empty() && !sh.office_get("machine").is_empty()
}
/// (#1536) what tab ID is to open as instead of TOOL, in the sandbox a swap opens it in, with the model: LAST, what was last picked
/// for its role; Codex named for a role, in a terminal of Herdr's on a machine of an office (elsewhere nobody is there to have the
/// other back: as before)
#[cfg(unix)]
fn boxed(sh: &crate::sh::Sh, id: &[u8], tool: Llm, last: bool) -> Option<(Llm, String)> {
    let role = sh.tab_get(id, b"agent");
    let was = crate::swap::chosen(sh, &role).filter(|c| c.0 != Llm::DEFAULT);
    if role.is_empty() || !env("KIT_DRY_RUN").is_empty() {
        return None;
    }
    if last {
        return was;
    }
    kept_in(sh, tool).then(|| (tool, was.filter(|c| c.0 == tool).map_or(String::new(), |c| c.1)))
}
/// kit open TOOL --tab ID : the tab's own (made from its agent, its agent's part taken again on every open), then the tool in this process
/// LAST: no tool was named, TOOL is the default one
fn open_tab(k: &crate::Kit, tool: Llm, last: bool, agent: &[u8], id: &[u8], rest: &[B]) -> i32 {
    let conf = &k.conf;
    // (#1362) a swap brings TOOL into this tab: opened with what that says, and waited for
    let swap = if env("KIT_DRY_RUN").is_empty() { crate::swap::opening(&crate::sh::Sh::new(conf.clone()), id, tool) } else { Ok(None) };
    let swap = match swap {
        Ok(x) => x,
        Err(e) => return not_opened(&crate::sh::Sh::new(conf.clone()), id, tool, &e),
    };
    let rest = swap.as_deref().unwrap_or(rest);
    // (a dry run needs no tool: looked for only to start it)
    let tp = tool_path(tool);
    if tp.is_none() && env("KIT_DRY_RUN").is_empty() {
        return no_tool(tool);
    }
    sync(conf);
    let sh = crate::sh::Sh::new(conf.clone());
    let t = pb(&sh.tab_dir(id));
    if std::fs::symlink_metadata(p(&t)).is_ok_and(|m| m.file_type().is_symlink()) {
        return die(&cat(&["分頁資料夾 ".as_bytes(), &t, " 是連結，kit 不動它".as_bytes()]));
    }
    // (#437) a tab kit open --agent noted for now (note_tab): made whole, its agent kept
    let temp = sh.tab_get(id, b"temp") == b"1";
    let ka = if temp && agent.is_empty() { sh.tab_get(id, b"agent") } else { agent.to_vec() };
    let agent = &ka[..];
    let new = !is_file(&cat(&[&t, b"/tab.tsv"])) || temp;
    let mut here = std::env::current_dir().map(|d| pb(&d)).unwrap_or_default();
    // (#296) not in the home folder: the tool goes where home_move says, before anything below reads the folder
    // (#474) only a cell's own ~/agents/<tab> folder moves when another running tab has it: two cells in one project folder is common
    // (#921) a role with `folder: shared` works on one folder with others (a Wiki's curator, checker and teacher): never moved
    let shared = || agent_of(&mut Ck::from_env(), &if new { agent.to_vec() } else { sh.tab_get(id, b"agent") }).flatten().is_some_and(|a| fm_val(&a.fm, b"folder") == [b"shared".to_vec()]);
    let taken = if crate::ctx_detail::under(&here, &crate::sh::join(&home(), b"agents")) { taken_by(&sh, id, &here).filter(|_| !shared()) } else { None };
    let judge = same_dir(&here, &pb(&crate::gpt_review::hold())) && crate::gpt_review::ours(&if new { agent.to_vec() } else { sh.tab_get(id, b"agent") });
    match home_move(tool, id, &here, &sh.tab_get(id, b"dir"), rest, taken.as_deref(), judge) {
        Err(m) => return die(&m),
        Ok(None) => {}
        Ok(Some((d, m))) => {
            if let Err(e) = std::env::set_current_dir(p(&d)) {
                return die(&cat(&[&d, b": ", e.to_string().as_bytes()]));
            }
            put(true, &cat(&[&m, b"\n"]));
            here = d;
        }
    }
    place_cell(&sh);
    let mut ck = Ck::from_env();
    // (#385) a tab made from an agent takes the agent's file and its rules, skills, MCP, plugins again on every open: one copy
    // per role, a change to it reaches every tab of the role at its next start (an agent kit cannot read now: the tab as it was)
    let had = if new { B::new() } else { sh.tab_get(id, b"agent") };
    let Some(ag) = (if new { agent_of(&mut ck, agent) } else if had.is_empty() { Some(None) } else { Some(agent_of(&mut ck, &had).flatten()) }) else { return back_ck(&ck) };
    let acct = ck.wanted().ok();
    let fo = tab_folder(&here);
    let fi = match &fo {
        Some(d) if d.is_empty() => Some(Vec::new()),
        Some(d) => crate::agents::dir_items(&mut ck, conf, d),
        None => None,
    };
    let (Some(acct), Some(fi)) = (acct, fi) else { return back_ck(&ck) };
    if here.contains(&b'\n') {
        return back();
    }
    put(true, &std::mem::take(&mut ck.err)); // (a source's yaml error: said, the tool opened all the same)
    if new {
        let f = match &ag {
            Some(a) => Some(a.f.clone()),
            None if agent.is_empty() => None,
            None => return die(&cat(&["找不到 agent ".as_bytes(), agent, "（打 kit list 看有哪些）".as_bytes()])),
        };
        rm_rf(&p(&t));
        if crate::nf::create_dir_all(p(&t)).is_err() {
            return back(); // (mkdir's own words)
        }
        let mut items = B::new();
        if let (Some(f), Some(ag)) = (&f, &ag) {
            cp(f, &cat(&[&t, b"/agent.md"]), false);
            for (kd, names) in &ag.kinds {
                for n in names {
                    if bad_name(n) {
                        return bad_name_die(n);
                    }
                    if crate::addrm::tab_copy(&mut ck, conf, &t, kd, n) {
                        items.extend_from_slice(&cat(&[b"\nitem\t", kd, b"\t", n, b"\tagent"]));
                    } else {
                        warn(&cat(&[kd, b" ", n, " 不在任何來源裡：沒有放進來".as_bytes()]));
                    }
                }
            }
        }
        let made = (k.now as i64).to_string();
        if crate::nf::write(p(&cat(&[&t, b"/tab.tsv"])), cat(&[b"agent\t", agent, b"\nmade\t", made.as_bytes(), &items, b"\n"])).is_err() {
            return back();
        }
    } else if let Some(ag) = &ag {
        if tab_follow(&mut ck, conf, &t, ag).is_none() {
            return back();
        }
    }
    sh.tab_set(id, b"tool", tool.bytes());
    sh.tab_set(id, b"dir", &here);
    sh.tab_set(id, b"pid", std::process::id().to_string().as_bytes()); // (Windows: its start with it, tab_set)
    role_label(&sh, &sh.tab_get(id, b"agent"));
    #[cfg(unix)]
    if let Some((to, model)) = boxed(&sh, id, tool, last).filter(|_| swap.is_none()) {
        // (the panel names Codex with --no-daemon; any other word could take it out of the sandbox, and none is passed on)
        if rest.iter().any(|x| x != b"--no-daemon") {
            return die(format!("這個角色的 {} 要開在沙箱裡，後面不能再接參數", to.said()).as_bytes());
        }
        match crate::swap::born(&sh, id, to, &model) {
            Ok(()) => {
                use std::os::unix::process::CommandExt;
                let e = Command::new("kit").args(["open", to.name(), "--tab"]).arg(os(id)).exec();
                warn(&cat(&[b"exec: kit: ", e.to_string().as_bytes()]));
                return 127;
            }
            Err(e) if last => {
                crate::swap::log(&sh, id, &format!("這個角色上次選的是 {}，現在開不了：{e}；開 {}", to.said(), tool.said()));
                warn(format!("這個角色上次選的是 {}，現在開不了：{e}。先開 {}", to.said(), tool.said()).as_bytes());
            }
            Err(e) => return die(format!("開不了 {}：{e}", to.said()).as_bytes()),
        }
    }
    // tab_load: what the tab has and no layer below has (such a skill waits in hidden/)
    let mut l = L::default();
    let _ = crate::nf::create_dir_all(p(&cat(&[&t, b"/.claude/skills"])));
    let mut seen: Vec<(B, B)> = Vec::new();
    for (kd, n, _) in tab_items(&t) {
        // (#743) the same item from the agent and added to the tab too (kit add --tab before the role had it): once,
        // or its rule is in the prompt twice
        if kd.is_empty() || n.is_empty() || seen.contains(&(kd.clone(), n.clone())) {
            continue;
        }
        seen.push((kd.clone(), n.clone()));
        if bad_name(&n) {
            return bad_name_die(&n);
        }
        let i = cat(&[&kd, b":", &n]);
        let sk = cat(&[&t, b"/.claude/skills/", &n]);
        let hd = cat(&[&t, b"/hidden/", &n]);
        if acct.contains(&i) || fi.contains(&i) {
            if kd == b"skill" && is_dir(&sk) {
                let _ = crate::nf::create_dir_all(p(&cat(&[&t, b"/hidden"])));
                rm_rf(&p(&hd));
                let _ = crate::nf::rename(p(&sk), p(&hd));
            }
            continue;
        }
        match kd.as_slice() {
            b"rule" => {
                let f = cat(&[&t, b"/rules/", &n, b".md"]);
                if is_file(&f) {
                    l.rules.push(f);
                }
            }
            b"skill" => {
                if !is_dir(&sk) && is_dir(&hd) {
                    let _ = crate::nf::rename(p(&hd), p(&sk));
                }
                if is_dir(&sk) {
                    l.skills.push(n.clone());
                }
            }
            b"mcp" => l.mcp.extend(mcp_files(&t, &n).into_iter().map(|f| (n.clone(), f))),
            b"plugin" => {
                let d = cat(&[&t, b"/plugins/", &n]);
                if is_dir(&d) {
                    l.plugins.push(d);
                }
            }
            _ => {}
        }
    }
    let am = cat(&[&t, b"/agent.md"]);
    if is_file(&am) {
        let (fm, _) = fm_of(&am);
        l.only = fm_val(&fm, b"tools.only").join(&b',');
        l.deny = fm_val(&fm, b"tools.deny");
        l.allow = fm_val(&fm, b"tools.allow");
        l.seen = fm_val(&fm, b"tools.seen_urls");
        if let Some(t) = only_bad(&l.only) {
            return only_die(&t);
        }
        if let Some(rc) = seen_die(&l) {
            return rc;
        }
        if let Some((t, why)) = allow_bad(&l.allow, &l.deny, &l.mcp.iter().map(|(n, _)| n.as_slice()).collect::<Vec<_>>()) {
            return allow_die(&t, why);
        }
        // (the role's source: an agent kit cannot read now leaves none, so nothing signed: refused)
        if let Some((t, why)) = allow_unlisted(&ck, ag.as_ref().map_or(&b""[..], |a| src_of_agent(&a.f)), &l.allow) {
            return allow_die(&t, why);
        }
        l.body = am;
    }
    if tool.keeps_memory() {
        let sh = crate::sh::Sh::new(conf.clone());
        l.mem = crate::sh::pb(&crate::swap::memory(&sh, id, &sh.tab_get(id, b"agent")));
        let _ = crate::nf::create_dir_all(p(&l.mem));
    }
    // (the same folder, whichever program is in the cell; one that opens no file is told nothing of it)
    if !tool.keeps_memory() && tool.told_at_start() && l.only.is_empty() {
        let (sh, role) = (crate::sh::Sh::new(conf.clone()), sh.tab_get(id, b"agent"));
        let m = crate::swap::memory(&sh, id, &role);
        let _ = crate::nf::create_dir_all(&m);
        l.told = remember(&m, swap.is_some() && crate::gpt_review::ours(&role));
    }
    if tool.asks_at_start() {
        // (#601) the tab's folder kit made (--add-dir, the memory): a session taken on with --fork-session (another login)
        // stops at "Adding a new directory" for it (win-build 12/18) unless Claude trusts it
        crate::sync_dirs::open_trust(&t);
        crate::sync_dirs::no_lsp_menu();
    }
    // (#1120) a prompt nobody is there to answer stops the cell: refused instead, the agent goes on and asks with kit pending.
    // office.conf claude.prompts=refuse only: in Manual mode (kit cannot see the account's default) it would refuse every command.
    // Prompts as before for an hour after jay's answer (ask_on), and in a mode the caller names
    let named = rest.iter().any(|a| a.starts_with(b"--permission-mode") || a == b"--dangerously-skip-permissions");
    l.refuse = (tool.has_auto_mode() && !named && sh.office_get("claude.prompts") == b"refuse" && !crate::relaunch::ask_on(conf, id)).then(|| id.to_vec());
    rm_rf(&p(&cat(&[&t, b"/run"])));
    let gpt = swap.is_some() && tool != Llm::DEFAULT;
    if gpt {
        l.gate = crate::swap::let_in(&sh, id, &mut l.mcp).then(|| id.to_vec());
    }
    // (#1536) one of that name is kit's own, whatever a role's file calls so
    l.mcp.retain(|(n, _)| n != crate::mcp_out::NAME);
    match crate::swap::role_now(&sh, id).and_then(|r| crate::mcp_out::of(&sh, &r)) {
        Ok(v) => l.out = (!v.is_empty()).then(|| id.to_vec()),
        Err(e) => warn(e.as_bytes()),
    }
    if let Some(rc) = unasked_die(tool, &l) {
        return rc;
    }
    let Some(la) = launch_args(tool, &cat(&[&t, b"/run"]), &cat(&[&t, b"/.claude/skills"]), &l, conf, &lib()) else { return back() };
    // (#601) the tab's own model (kit tab claude --model), before the caller's words
    let mut own = if tool.model_by_kit() { crate::claude_token::model_args(&sh, id) } else { vec![] };
    // (#878) none: the resumed conversation's family, its newest (Claude goes on with the model it had)
    if tool.model_by_kit() && own.is_empty() {
        own = crate::claude_model::resume_args(rest, &sh.tab_get(id, b"claude.fam"));
    }
    let args: Vec<B> = la.into_iter().chain(own).chain(fresh_if_other(tool, &here, rest, conf, Some((&sh, id)))).collect();
    if !env("KIT_DRY_RUN").is_empty() {
        print_dry(tool, &args, &cat(&[b"tab=", &t]));
        return 0;
    }
    if gpt {
        if let Err(e) = crate::swap::opened_with(&sh, id, &args) {
            return not_opened(&sh, id, tool, &e);
        }
    }
    let ag = sh.tab_get(id, b"agent");
    let mk = if ag.is_empty() { None } else { marker(conf, &ag) };
    let Some(tp) = tp else { return no_tool(tool) };
    let mut c = tool_cmd(&tp, &args);
    // (#1536: not one office.conf lets be as its Claude is)
    let boxed = gpt && !crate::swap::role_now(&sh, id).is_ok_and(|r| crate::fence::unboxed(&sh, id, &r));
    c.env("KIT_TAB", os(id)).env(crate::fence::BOXED, if boxed { "1" } else { "0" });
    if tool.account_by_kit() {
        crate::claude_token::give(&mut c, conf, Some((&sh, id))); // (#601)
    }
    limits_env(&mut c, tool, &l);
    if gpt {
        for (k, _) in std::env::vars_os().filter(|(k, _)| k.to_str().is_none_or(crate::fence::secret_env)) {
            c.env_remove(k);
        }
    }
    if boxed {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::iter::once(crate::fence::gate(&crate::sh::Sh::new(conf.clone()))).chain(std::env::split_paths(&path));
        c.env("PATH", std::env::join_paths(path).unwrap_or_default());
        let d = p(&t).join(crate::fence::CACHE);
        let _ = crate::nf::create_dir_all(&d);
        c.envs(crate::fence::builds(&d));
        // (HOME is read only there)
        c.env("npm_config_cache", d.join("npm")).env("XDG_CACHE_HOME", d);
        if cfg!(target_os = "linux") {
            c.env(crate::pending::BLIND, "1").env("GIT_CONFIG_GLOBAL", crate::fence::git_own(&sh, id).join("config"));
        }
        c.env("GIT_SSH_COMMAND", crate::fence::NO_SSH).env("GIT_SSH_VARIANT", "ssh");
    }
    // (#509) a tab whose program is kit open itself (the Agents panel's), no shell under it: kit stays and waits for
    // claude, so the patrol's restart (/exit after it left TAB/resume) comes back in the same tab; from a shell: exec
    #[cfg(unix)]
    let itself = !crate::relaunch::shell(&crate::sync::comm(crate::os::parent_id() as i64));
    #[cfg(windows)]
    let itself = !env(WAITED).is_empty() || crate::relaunch::kit_itself(&sh, id);
    if (tool.reopened_by_kit() && itself) || gpt {
        return wait_claude(&sh, id, &t, tool, c, mk);
    }
    if !sh.tab_get(id, b"waits").is_empty() {
        sh.tab_set(id, b"waits", b"");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let _ = mk;
        traps(0); // (SIG_DFL: the tool's own)
        let e = c.exec();
        warn(&cat(&[b"exec: ", tool.bytes(), b": ", e.to_string().as_bytes()]));
        127
    }
    #[cfg(windows)]
    {
        // no exec there: kit waits for the tool (the tab's pid is this one), its marker gone after it
        traps(on_later as *const () as usize);
        let rc = match c.status() {
            Ok(s) => s.code().unwrap_or(1),
            Err(e) => {
                warn(&cat(&[tool.bytes(), b": ", e.to_string().as_bytes()]));
                127
            }
        };
        traps(0);
        if let Some(m) = mk {
            let _ = crate::nf::remove_file(m);
        }
        rc
    }
}
/// (Windows, no exec) set for the kit open a waiting one starts: that one looks at the resume note after it, not this
#[cfg(windows)]
const WAITED: &str = "KIT_WAITED";
/// (#509) kit open claude as a tab's own program: claude run and waited for (the tab's pid its, as with exec); after it, a
/// resume note the patrol left (TAB/resume: the conversation id, 2 minutes at most) opens the same conversation again
/// through a new kit open (the kit there now: an updated one's), else claude's exit is the tab's
fn wait_claude(sh: &crate::sh::Sh, id: &[u8], t: &[u8], tool: Llm, mut c: Command, mk: Option<PathBuf>) -> i32 {
    #[cfg(windows)]
    let under = {
        c.env_remove(WAITED); // (not Claude's: a kit open it runs in another tab is no such one)
        !env(WAITED).is_empty()
    };
    traps(on_later as *const () as usize);
    let mut ch = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            traps(0);
            warn(&cat(&[tool.bytes(), b": ", e.to_string().as_bytes()]));
            return 127;
        }
    };
    drop(c); // (what it was given to read is its alone)
    sh.tab_set(id, b"pid", ch.id().to_string().as_bytes());
    if tool != Llm::DEFAULT {
        crate::swap::pid_put(sh, id, ch.id()); // (the tab's own line is GPT's to write)
    }
    sh.tab_set(id, b"waits", b"1");
    let rc = match ch.wait() {
        #[cfg(unix)]
        Ok(s) => s.code().unwrap_or_else(|| 128 + crate::os::ExitStatusExt::signal(&s).unwrap_or(0)),
        #[cfg(windows)]
        Ok(s) => s.code().unwrap_or(1),
        Err(_) => 1,
    };
    if let Some(m) = mk {
        let _ = crate::nf::remove_file(m);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        traps(0);
        let sid = resume_note(t);
        if STOP.load(std::sync::atomic::Ordering::SeqCst) != 0 {
            return 130;
        }
        if let Some(next) = crate::swap::after(sh, id, tool) {
            // (it was ended, and may have left the terminal as it had it: on the other screen, which keeps nothing to scroll back to,
            // the wheel and pastes told as keys)
            put(false, b"\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1004l\x1b[?2004l\x1b[<u\x1b[?1047l\x1b[r\x1b[0m\x1b[?25h\x1b[999;1H\r\n");
            let e = Command::new("kit").args(["open", next, "--tab"]).arg(os(id)).exec();
            warn(&cat(&[b"exec: kit: ", e.to_string().as_bytes()]));
            return 127;
        }
        let Some(sid) = sid else { return rc };
        let e = Command::new("kit").args(["open", "claude", "--tab"]).arg(os(id)).args(["--", "--resume"]).arg(os(&sid)).exec();
        warn(&cat(&[b"exec: kit: ", e.to_string().as_bytes()]));
        127
    }
    #[cfg(windows)]
    {
        // (Ctrl-C kept from this kit all along: the console's is each Claude's)
        let mut rc = rc;
        while !under {
            let Some(sid) = resume_note(t) else { break };
            let mut k = crate::hooks::kit_self();
            k.args(["open", "claude", "--tab"]).arg(os(id)).args(["--", "--resume"]).arg(os(&sid)).env(WAITED, "1").env_remove("KIT_RS_PID");
            rc = match k.status() {
                Ok(s) => s.code().unwrap_or(1),
                Err(e) => {
                    warn(&cat(&[b"kit: ", e.to_string().as_bytes()]));
                    127
                }
            };
        }
        rc
    }
}
/// the conversation id of tab T's resume note, taken away: 2 minutes old at most, (t10v on a335a190) a uuid's shape only: hex
/// and - and not starting with - (claude would take -d, -c as its options)
fn resume_note(t: &[u8]) -> Option<B> {
    let rf = p(&cat(&[t, b"/resume"]));
    let fresh = std::fs::metadata(&rf).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() < 120));
    let sid = chomp(crate::nf::read(&rf).unwrap_or_default());
    let _ = crate::nf::remove_file(&rf);
    (fresh && sid.len() >= 8 && sid[0].is_ascii_hexdigit() && sid.iter().all(|&x| x.is_ascii_hexdigit() || x == b'-')).then_some(sid)
}
/// the home folder
pub(crate) fn home() -> B {
    let h = env("HOME");
    if cfg!(windows) && h.is_empty() {
        return env("USERPROFILE"); // (kit.cmd sets HOME from it; kit-rs.exe started some other way)
    }
    h
}
/// (#296) A and B the same folder (both there, links resolved; Windows: letters' case aside)
fn same_dir(a: &[u8], b: &[u8]) -> bool {
    let c = |x: &[u8]| if x.is_empty() { None } else { std::fs::canonicalize(p(x)).ok() };
    match (c(a), c(b)) {
        (Some(x), Some(y)) if cfg!(windows) => x.as_os_str().eq_ignore_ascii_case(y.as_os_str()),
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}
/// (#296) the tool's own arguments go back to a conversation it had (Claude, omp: -r, --resume, -c, --continue; omp's
/// --session; Codex: resume)
fn resumes(tool: Llm, rest: &[B]) -> bool {
    rest.iter().any(|x| tool.resume_arg(x))
}
/// (#436) Claude sent back (-c, --continue, -r ID, --resume ID) to a conversation another account had (its last
/// session-owner line; the login changed since) stops at "This session belongs to another account", which only a person
/// answers: those arguments dropped (a new conversation), said. Else REST as it is
fn fresh_if_other(tool: Llm, here: &[u8], rest: &[B], conf: &Path, tab: Option<(&crate::sh::Sh, &[u8])>) -> Vec<B> {
    if !tool.convs_by_account() || !resumes(tool, rest) {
        return rest.to_vec();
    }
    let ps = crate::sync_files::Paths::from_env();
    // Claude's folder of HERE: each UTF-16 unit not an ASCII letter or digit a - (shortcut: Claude shortens paths past 200 characters; those not looked at)
    let slug: String = String::from_utf8_lossy(here).chars().flat_map(|c| std::iter::repeat(if c.is_ascii_alphanumeric() { c } else { '-' }).take(c.len_utf16())).collect();
    let pd = p(&ps.claude_dir).join("projects").join(slug);
    let (mut drop, mut f) = (vec![false; rest.len()], None);
    let mut i = 0;
    while i < rest.len() {
        let x = rest[i].as_slice();
        if x == b"-c" || x == b"--continue" {
            drop[i] = true;
            let js = crate::nf::read_dir(&pd).map(|r| r.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "jsonl")).collect::<Vec<_>>()).unwrap_or_default();
            f = js.into_iter().max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok()).map(|e| e.path());
        } else if (x == b"-r" || x == b"--resume") && rest.get(i + 1).is_some_and(|v| !v.starts_with(b"-")) {
            (drop[i], drop[i + 1]) = (true, true);
            i += 1;
            f = Some(pd.join(p(&cat(&[&rest[i], b".jsonl"]))));
        } else if let Some(id) = x.strip_prefix(b"--resume=") {
            drop[i] = true;
            f = Some(pd.join(p(&cat(&[id, b".jsonl"]))));
        }
        i += 1;
    }
    // (#589) a --resume id no folder of Claude's has (a tab that never talked: nothing saved) ends at "No conversation found":
    // a new conversation instead, said
    let id_named = rest.iter().any(|x| x == b"-r" || x == b"--resume" || x.starts_with(b"--resume="));
    // only an id: --resume also takes a conversation's name or a search word, no file of that name (Claude finds it)
    let uuid = |n: &std::ffi::OsStr| {
        let b = n.as_encoded_bytes();
        b.len() == 42 && b.ends_with(b".jsonl") && b[..36].iter().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { *c == b'-' } else { c.is_ascii_hexdigit() })
    };
    if id_named && f.as_ref().is_some_and(|f| !f.is_file() && f.file_name().is_some_and(uuid)) {
        let name = f.as_ref().and_then(|f| f.file_name()).map(|n| n.to_os_string()).unwrap_or_default();
        if let Ok(r) = crate::nf::read_dir(p(&ps.claude_dir).join("projects")) {
            match r.flatten().map(|e| e.path().join(&name)).find(|x| x.is_file()) {
                None => {
                    // (#809) a fork (--fork-session) not spoken to yet: the conversation it came from
                    let id = &name.as_encoded_bytes()[..36];
                    let old = tab.and_then(|(sh, a)| came_from(&ps, sh, a, id)).map(|(o, _)| o);
                    if let Some(o) = old {
                        let eq = cat(&[b"--resume=", id]);
                        let r: Vec<B> = rest.iter().map(|x| if x == id { o.clone() } else if *x == eq { cat(&[b"--resume=", &o]) } else { x.clone() }).collect();
                        return fresh_if_other(tool, here, &r, conf, tab);
                    }
                    put(true, "kit：要接回的 Claude 對話沒有存下來（這一格還沒講過話），改開新對話\n".as_bytes());
                    return rest.iter().zip(drop).filter(|(_, d)| !d).map(|(x, _)| x.clone()).collect();
                }
                // saved under another folder (the tab's folder changed): its owner is the one asked about, as relaunch's resume_goes_fresh does
                found => f = found,
            }
        }
    }
    match f.as_ref().and_then(|f| other_account(conf, tab, f).map(|w| (f, w))) {
        // (#601 action 28) --fork-session: the same conversation carried on under a new id of this login's, not stopped at
        // "This session belongs to another account" (jay 12/18: 「換帳號他還記得之前的狀態」)
        Some((f, why)) => {
            put(true, &cat(&["kit：要接回的 Claude 對話".as_bytes(), why.as_bytes(), "：帶著原對話開一個新編號接著（--fork-session；舊的在 ".as_bytes(), &pb(f), "）\n".as_bytes()]));
            let mut v = rest.to_vec();
            if !v.iter().any(|x| x == b"--fork-session") {
                // before a -- (what follows it is the first message)
                let at = v.iter().position(|x| x == b"--").unwrap_or(v.len());
                v.insert(at, b"--fork-session".to_vec());
            }
            v
        }
        None => rest.to_vec(),
    }
}
/// (#436, #601 review) resuming conversation F (its file; its id its name) on the login kit open gives TAB this time stops at
/// "This session belongs to another account": why, said; None: it goes on. Claude uses the token's account
/// (CLAUDE_CODE_OAUTH_TOKEN), not .claude.json's, so the login it was opened with (claude-token/sessions) is asked first:
/// the same token: on; the same /login: its session-owner against .claude.json, as before; another login: on only when both
/// accounts are known and the same (a token's learned from a conversation opened with it), else a new one
fn other_account(conf: &Path, tab: Option<(&crate::sh::Sh, &[u8])>, f: &Path) -> Option<&'static str> {
    if !f.is_file() {
        return None;
    }
    let sid = f.file_stem().map(|s| s.as_encoded_bytes().to_vec()).unwrap_or_default();
    let (was, will) = (crate::claude_token::session_label(conf, &sid), crate::claude_token::label_now(conf, tab));
    if was == will && was != "0" {
        return None;
    }
    let ps = crate::sync_files::Paths::from_env();
    let acct = |l: &str| -> Option<B> {
        if l == "0" {
            return Some(account_now(&ps)).filter(|a| !a.is_empty());
        }
        // shortcut: the newest 20 conversations opened with it looked at; a token never used for a conversation kit saw is unknown
        crate::claude_token::sessions_of(conf, l).iter().take(20).filter_map(|id| owner_of(&crate::nf::read(conv_file(&ps, id)?).ok()?)).next()
    };
    let (theirs, mine) = (owner_of(&crate::nf::read(f).unwrap_or_default()).or_else(|| acct(&was)), acct(&will));
    if was == will {
        theirs.zip(mine).is_some_and(|(a, b)| a != b).then_some("是另一個帳號的（之後換了登入）")
    } else {
        (!theirs.zip(mine).is_some_and(|(a, b)| a == b)).then_some("是用另一份 Claude 登入開的（這格換了帳號）")
    }
}
/// (#809) the saved conversation a fork came from, ID: tab A's, saved nowhere as nobody spoke in it yet
pub(crate) fn came_from(ps: &crate::sync_files::Paths, sh: &crate::sh::Sh, a: &[u8], id: &[u8]) -> Option<(B, PathBuf)> {
    let o = Some(sh.tab_get(a, b"parent")).filter(|o| !o.is_empty() && o != id && sh.tab_get(a, b"session") == id)?;
    conv_file(ps, &o).map(|f| (o, f))
}
/// conversation ID's file, in whichever of Claude's project folders has it
pub(crate) fn conv_file(ps: &crate::sync_files::Paths, id: &[u8]) -> Option<PathBuf> {
    let name = p(&cat(&[id, b".jsonl"]));
    crate::nf::read_dir(p(&ps.claude_dir).join("projects")).ok()?.flatten().map(|e| e.path().join(&name)).find(|f| f.is_file())
}
/// the account Claude is logged in as now (its .claude.json), empty: none read
fn account_now(ps: &crate::sync_files::Paths) -> B {
    crate::json::Doc::parse(&crate::nf::read(p(&ps.claude_json)).unwrap_or_default()).ok().and_then(|d| d.get(b"oauthAccount.accountUuid", b"")).unwrap_or_default().into_iter().filter(|&c| c != b'"' && c != b'\n').collect()
}
/// the account a conversation's lines D last say own it (its session-owner line), None: none said
fn owner_of(d: &[u8]) -> Option<B> {
    let (k, so) = (b"\"accountUuid\":\"", b"\"type\":\"session-owner\"");
    lines(d).filter(|l| l.windows(so.len()).any(|w| w == so)).last().and_then(|l| {
        let s = l.windows(k.len()).position(|w| w == k)? + k.len();
        Some(l[s..].split(|&c| c == b'"').next()?.to_vec())
    })
}
/// (#492 action 135, #601 action 28) kit open claude --resume ID in tab A does not resume ID as it is (fresh_if_other): ID saved
/// in no folder of Claude's (a tab that never talked: a new one), or another account's (other_account: --fork-session, a new id)
pub(crate) fn resume_goes_fresh(sh: &crate::sh::Sh, a: &[u8], id: &[u8]) -> bool {
    let ps = crate::sync_files::Paths::from_env();
    if crate::nf::read_dir(p(&ps.claude_dir).join("projects")).is_err() {
        return false;
    }
    conv_file(&ps, id).is_none_or(|f| other_account(&sh.conf, Some((sh, a)), &f).is_some())
}
/// (#296) mkdir D, 0700 (Windows: as it comes); then D a folder, not a link, or the words why not. Ok(true): this kit made it
fn own_dir(d: &[u8]) -> Result<bool, B> {
    let mut made = false;
    if std::fs::symlink_metadata(p(d)).is_err() {
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        made = b.create(p(d)).is_ok(); // (made meanwhile: looked at below as one there before)
    }
    match std::fs::symlink_metadata(p(d)) {
        Ok(m) if m.file_type().is_symlink() => Err(cat(&[d, " 是捷徑（連結）：kit 不跟著它開。拿掉那個捷徑，或在別的資料夾開這一格".as_bytes()])),
        Ok(m) if m.is_dir() => Ok(made),
        Ok(_) => Err(cat(&[d, " 不是資料夾：kit 沒辦法在那裡開這一格".as_bytes()])),
        Err(e) => Err(cat(&["沒辦法建 ".as_bytes(), d, b": ", e.to_string().as_bytes()])),
    }
}
/// A and B are the same to the letter: a file, a link, a folder with all in it. One that cannot be read is not
fn same_tree(a: &Path, b: &Path) -> bool {
    let kind = |x: &Path| std::fs::symlink_metadata(x).map(|m| m.file_type());
    let names = |x: &Path| -> std::io::Result<std::collections::BTreeSet<std::ffi::OsString>> { crate::nf::read_dir(x)?.map(|e| e.map(|e| e.file_name())).collect() };
    match (kind(a), kind(b)) {
        (Ok(x), Ok(y)) if x.is_file() && y.is_file() => matches!((crate::nf::read(a), crate::nf::read(b)), (Ok(x), Ok(y)) if x == y),
        (Ok(x), Ok(y)) if x.is_symlink() && y.is_symlink() => matches!((std::fs::read_link(a), std::fs::read_link(b)), (Ok(x), Ok(y)) if x == y),
        (Ok(x), Ok(y)) if x.is_dir() && y.is_dir() => matches!((names(a), names(b)), (Ok(x), Ok(y)) if x == y && x.iter().all(|n| same_tree(&a.join(n), &b.join(n)))),
        _ => false,
    }
}
/// (#1536) the conversation Claude is sent back to by its id (REST) is in TO's too, as it was in HERE's: a copy, the first left. Made aside,
/// put there when whole and only where nothing is. Err: not there, why
fn talk_to(here: &[u8], to: &[u8], rest: &[B]) -> Result<(), String> {
    let id = rest.iter().enumerate().find_map(|(i, x)| x.strip_prefix(b"--resume=").or_else(|| matches!(&x[..], b"-r" | b"--resume").then(|| rest.get(i + 1).map(Vec::as_slice)).flatten()));
    let id = id.filter(|x| x.len() == 36 && x.iter().all(|c| c.is_ascii_hexdigit() || *c == b'-')).ok_or("沒有寫是哪一段對話（--resume <編號>）")?;
    let at = |d: &[u8]| crate::ctx_detail::join(&crate::ctx_detail::join(&crate::sync_files::Paths::from_env().claude_dir, b"projects"), &crate::hooks::claude_mangle(d));
    let (from, to) = (at(here), at(to));
    own_dir(&to).map_err(|e| crate::sh::s(&e))?;
    let (from, to, file) = (p(&from), p(&to), crate::sh::s(id) + ".jsonl");
    // (not there is said by the system in so many words; anything else is not known)
    let kind = |f: &Path| match std::fs::symlink_metadata(f) {
        Ok(m) => Ok(Some(m.file_type())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("看不到 {}：{e}", f.display())),
    };
    let (side, talk) = (&p(id), from.join(&file));
    if !kind(&talk)?.is_some_and(|k| k.is_file()) {
        return Err(format!("找不到那段對話的檔 {}", talk.display()));
    }
    let has = kind(&from.join(side))?;
    if has.is_some_and(|k| !k.is_dir()) {
        return Err(format!("{} 不是資料夾", from.join(side).display()));
    }
    // (there already: kit ended just before it said so in tab.tsv. The same to the letter, or it is somebody else's)
    let beside = kind(&to.join(side))?;
    match kind(&to.join(&file))? {
        None => {}
        Some(_) if same_tree(&talk, &to.join(&file)) && if has.is_some() { same_tree(&from.join(side), &to.join(side)) } else { beside.is_none() } => return Ok(()),
        Some(_) => return Err(format!("{} 已經有了，它或它的附件跟原本的不一樣", to.join(&file).display())),
    }
    if beside.is_some() {
        return Err(format!("{} 已經有了，不知道是不是完整的", to.join(side).display()));
    }
    let aside = to.join(format!(".move-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
    crate::nf::create_dir(&aside).map_err(|e| format!("建不了 {}：{e}", aside.display()))?;
    let go = || -> std::io::Result<()> {
        crate::nf::copy(&talk, aside.join(&file))?;
        if !same_tree(&talk, &aside.join(&file)) {
            return Err(std::io::Error::other("跟原本的不一樣"));
        }
        if has.is_some() {
            // (its sub-agents and long outputs)
            if !crate::os::cp_r(&from.join(side), &aside.join(side)) || !same_tree(&from.join(side), &aside.join(side)) {
                return Err(std::io::Error::other("附件複製不完"));
            }
            crate::nf::rename(aside.join(side), to.join(side))?;
        }
        // (the conversation last, and never over another: there means whole)
        std::fs::hard_link(aside.join(&file), to.join(&file))
    };
    let r = go().map_err(|e| format!("對話複製不過去：{e}"));
    let _ = crate::nf::remove_dir_all(&aside);
    r
}
/// (#296) kit open --tab ID in the home folder: Claude reads all of it as it starts (on macOS other apps' data too: "wants to
/// access data from other apps") and never keeps its trust there. A fresh start goes to ~/agents/ID (made 0700; a link there:
/// refused, Err the words). Going back to a conversation (resumes) stays where it was had (Claude keeps them by folder): KEPT,
/// the folder tab.tsv has, when that is ~/agents/ID; else the home folder as before. Ok(None): stay in HERE;
/// Ok(Some((folder, what to say)))
/// (#474) another tab whose tool still runs keeps its folder here (its tab.tsv dir=): that tab's id. A new tab opened
/// without a folder starts where the focused terminal is (Herdr's tab.new), so a panel-placed reviewer landed in t1y's
/// ~/agents/reviewer-qt-app and two cells shared one Claude project (12/14)
fn taken_by(sh: &crate::sh::Sh, id: &[u8], here: &[u8]) -> Option<B> {
    let tabs = sh.tab_dir(b"");
    let mut v: Vec<B> = crate::nf::read_dir(&tabs).ok()?.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| !x.starts_with(b".") && x.as_slice() != id).collect();
    v.sort();
    v.into_iter().find(|x| {
        let d = crate::nf::read(tabs.join(p(x)).join("tab.tsv")).unwrap_or_default();
        same_dir(&sh.tab_get(x, b"dir"), here) && crate::agents::tab_alive(&d)
    })
}
fn home_move(tool: Llm, id: &[u8], here: &[u8], kept: &[u8], rest: &[B], taken: Option<&[u8]>, judge: bool) -> Result<Option<(B, B)>, B> {
    let home = home();
    let cwd = p(here);
    let root = cwd.is_absolute() && cwd.parent().is_none();
    // A pre-existing conversation is indexed under the root it started in (#693).
    if root && resumes(tool, rest) && same_dir(kept, here) {
        return Ok(None);
    }
    if root && !p(&home).is_absolute() {
        return Err("kit：沒有家目錄，不能在根目錄開分頁".as_bytes().to_vec());
    }
    if !root && !same_dir(here, &home) && taken.is_none() && !judge {
        return Ok(None);
    }
    let top = crate::sh::join(&home, b"agents");
    let d = crate::sh::join(&top, id);
    if !root && resumes(tool, rest) {
        let first = !same_dir(kept, &d);
        if first && !(judge && tool == Llm::DEFAULT) {
            return Ok(None);
        }
        own_dir(&top)?;
        let made = own_dir(&d)?;
        if let Some(e) = first.then(|| talk_to(here, &d, rest).err()).flatten() {
            put(true, &cat(&["kit：審查的格不該開在放審查紀錄的資料夾（".as_bytes(), here, "），但這次沒有搬：".as_bytes(), e.as_bytes(), "。還開在這裡，原本的對話沒動\n".as_bytes()]));
            return Ok(None);
        }
        trust_cell(&d, made);
        if first {
            return Ok(Some((d.clone(), cat(&["kit：審查的格不開在放審查紀錄的資料夾（".as_bytes(), here, "），改在 ".as_bytes(), &d, " 接回同一段對話。紀錄照舊寫到 ".as_bytes(), here, "，要寫完整路徑".as_bytes()]))));
        }
        return Ok(Some((d.clone(), cat(&["kit：接回對話：回到這一格上次開的資料夾 ".as_bytes(), &d]))));
    }
    own_dir(&top)?;
    let made = own_dir(&d)?;
    trust_cell(&d, made);
    if root {
        return Ok(Some((d.clone(), cat(&["kit：這一格開在根目錄（".as_bytes(), here, "），改在 ".as_bytes(), &d, " 開".as_bytes()]))));
    }
    if judge {
        return Ok(Some((d.clone(), cat(&["kit：審查的格不開在放審查紀錄的資料夾（".as_bytes(), here, "），改在 ".as_bytes(), &d, " 開。紀錄照舊寫到 ".as_bytes(), here, "，要寫完整路徑".as_bytes()]))));
    }
    if let Some(o) = taken {
        return Ok(Some((d.clone(), cat(&["kit：這個資料夾（".as_bytes(), here, "）是另一格（".as_bytes(), o, "）還在用的，改在 ".as_bytes(), &d, " 開：兩格開在同一個資料夾，Claude 的對話紀錄、接續和進度會混在一起".as_bytes()]))));
    }
    Ok(Some((d.clone(), cat(&["kit：這一格開在家目錄（".as_bytes(), here, "），改在 ".as_bytes(), &d, " 開：在家目錄 Claude 開起來會掃整個家目錄（Mac 會跳「想要取用其他 App 的資料」），也不記信任。接回舊對話（--resume）照舊在家目錄".as_bytes()]))))
}
/// (#385 行動 68) a cell started in the background (hc run --bg) has no pane: the person never sees it in the left column
/// (home/t1y 12/14). Put it in the space most of this machine's placed agents are in: the app takes in a terminal labeled
/// herdr.space. None placed: said, so whoever started it does it.
fn place_cell(sh: &crate::sh::Sh) {
    let me = env("HC_TERMINAL_ID");
    if me.is_empty() || sh.hc_path().is_none() {
        return;
    }
    let get = |j: &[u8], k: &[u8]| -> B {
        crate::sh::leaves(j).into_iter().find(|(p, _)| p.join(&b'\t') == k).map(|(_, v)| crate::office::unq(&v)).unwrap_or_default()
    };
    let (ok, g, _) = sh.hc(&[b"get", &me, b"--json"]);
    // a sub-agent (parent) shows under its parent; kept or labeled: the app places it already
    if !ok || get(&g, b"keep") != b"false" || !get(&g, b"parent").is_empty() || !get(&g, b"labels\therdr.space").is_empty() {
        return;
    }
    let (_, o, _) = sh.hc(&[b"ls", b"--json"]);
    let mut rows: std::collections::BTreeMap<i64, [B; 2]> = std::collections::BTreeMap::new();
    for (p, v) in crate::sh::leaves(&o) {
        if p.len() == 3 && p[0] == b"terminals" && matches!(p[2].as_slice(), b"address" | b"where") {
            rows.entry(crate::awk::num(&p[1]) as i64).or_default()[(p[2] == b"where") as usize] = crate::office::unq(&v);
        }
    }
    // the space: what `where` says before " / " (its tab); the most agents in it, the first on a tie
    let mut n: Vec<(B, usize, B)> = Vec::new();
    for [a, w] in rows.into_values() {
        if a.contains(&b'/') || a == me || w.is_empty() {
            continue;
        }
        let sp = w.windows(3).position(|s| s == b" / ").map_or(w.clone(), |i| w[..i].to_vec());
        match n.iter_mut().find(|x| x.0 == sp) {
            Some(x) => x.1 += 1,
            None => n.push((sp, 1, a)),
        }
    }
    let best = n.iter().enumerate().max_by_key(|(i, x)| (x.1, std::cmp::Reverse(*i))).map(|(_, x)| x);
    let sid = best.map(|x| get(&sh.hc(&[b"get", &x.2, b"--json"]).1, b"labels\therdr.space")).unwrap_or_default();
    let (Some(x), false) = (best, sid.is_empty()) else {
        put(true, "kit：這一格在背景開、沒有分頁，站長在左欄看不到：在 Herdr 開一個分頁跑它，或 hc label <格> herdr.space=<工作區>\n".as_bytes());
        return;
    };
    let lab = cat(&[b"herdr.space=", &sid]);
    if sh.hc(&[b"label", &me, &lab]).0 {
        put(true, &cat(&["kit：這一格在背景開、沒有分頁，放進「".as_bytes(), &x.0, "」工作區（站長在左欄看得到）\n".as_bytes()]));
    }
}
/// (#425) kit tab rm ID: the trust trust_cell gave ~/agents/ID taken back (what was there before put back), and kit's record
/// of making it
pub(crate) fn untrust_cell(id: &[u8]) {
    let d = crate::sh::join(&crate::sh::join(&home(), b"agents"), id);
    let st = crate::items::State::from_conf(&crate::Kit::from_env().conf);
    if !st.get(b"agents-dir", &d).is_empty() {
        crate::sync_dirs::close_trust(&d); // (trust_cell trusts only a folder recorded)
        // the folder kept (tab rm leaves it): kit's record too, so the tab opened again by that name is trusted again (t1h)
        if std::fs::symlink_metadata(p(&d)).is_err() {
            st.del(b"agents-dir", &d);
        }
    }
}
/// (#425) Claude trusts ~/agents/ID (a cell started in the background never stops at "Do you trust this folder"), only when
/// kit made it (now: MADE, or recorded before), it is 0700 (Windows: no modes), the user's own and not a link
fn trust_cell(d: &[u8], made: bool) {
    let st = crate::items::State::from_conf(&crate::Kit::from_env().conf);
    if made {
        st.set(b"agents-dir", d, Some(b"1"));
    }
    #[cfg(unix)]
    let me = unsafe { geteuid() };
    #[cfg(windows)]
    let me = u32::MAX; // (os.rs's uid there: no owner to compare)
    let ok = std::fs::symlink_metadata(p(d)).is_ok_and(|m| {
        m.is_dir() && !m.file_type().is_symlink() && crate::os::MetadataExt::uid(&m) == me && (cfg!(windows) || crate::os::PermissionsExt::mode(&m.permissions()) & 0o777 == 0o700)
    });
    if ok && !st.get(b"agents-dir", d).is_empty() {
        crate::sync_dirs::open_trust(d);
    }
}
#[cfg(unix)]
use crate::agents::tab_folder;
/// (Windows) kit.ps1's Tab-Folder (Dir-Root): the nearest folder at or above HERE with .agentkit, below the home folder and
/// the drive's root; empty: none
#[cfg(windows)]
fn tab_folder(here: &[u8]) -> Option<B> {
    let (h, d) = (p(&env("HOME")), p(here));
    let up = d.ancestors().take_while(|a| a.parent().is_some() && !a.as_os_str().eq_ignore_ascii_case(h.as_os_str())).find(|a| a.join(".agentkit").is_file());
    Some(match up {
        Some(a) => pb(a),
        None if d.join(".agentkit").is_file() => pb(&d),
        None => B::new(),
    })
}
/// (#485) tab folder T follows agent AG, as kit open on a tab made before: the agent's file as agent.md, its rules, skills, MCP
/// and plugins copied in and the ones it no longer lists out; kit add --tab's and every other tab.tsv line kept, the agent's
/// item lines written again where they were. Some(what changed: agent, kind:name, once each; empty: nothing); None: tab.tsv
/// not written
fn tab_follow(ck: &mut Ck, conf: &Path, t: &[u8], ag: &Agent) -> Option<Vec<B>> {
    let am = cat(&[t, b"/agent.md"]);
    let mut changed: Vec<B> = Vec::new();
    let (was, now) = (crate::nf::read(p(&am)).ok(), crate::nf::read(p(&ag.f)).ok());
    if was != now {
        // (#589) only what Herdr and kit show changed (title:, bot:, icon:, machine:, wake:): copied, the tab not started again
        changed.push(if was.zip(now).is_some_and(|(a, b)| work_part(&a) == work_part(&b)) { "agent（不用重開）".as_bytes().to_vec() } else { b"agent".to_vec() });
    }
    cp(&ag.f, &am, false);
    let want: Vec<(&[u8], &B)> = ag.kinds.iter().flat_map(|(kd, ns)| ns.iter().filter(|n| !bad_name(n)).map(move |n| (*kd, n))).collect();
    let had = tab_items(t);
    for (kd, n, from) in &had {
        if from == b"agent" && !want.iter().any(|(k2, n2)| *k2 == kd.as_slice() && *n2 == n) && !bad_name(n) {
            crate::addrm::tab_uncopy(t, kd, n);
            changed.push(cat(&[kd, b":", n]));
        }
    }
    // (#585 12/18) an MCP the tab had whose file changed (oauth_port added): Claude reads it only when started, so it too
    // is a change (t2m kept its 01:43 mcp.json and the login could not come back)
    let mcp_now = |n: &[u8]| -> B {
        let pre = cat(&[n, b"."]);
        let mut v: Vec<(B, B)> = crate::nf::read_dir(p(&crate::sh::join(t, b"mcp")))
            .map(|rd| rd.flatten().filter(|e| e.file_name().as_encoded_bytes().starts_with(&pre)).map(|e| (e.file_name().into_encoded_bytes(), crate::nf::read(e.path()).unwrap_or_default())).collect())
            .unwrap_or_default();
        v.sort();
        v.into_iter().flat_map(|(a, b)| [a, b]).collect::<Vec<B>>().concat()
    };
    let mut items = B::new();
    for (kd, n) in &want {
        let before = (*kd == b"mcp").then(|| mcp_now(n));
        if crate::addrm::tab_copy(ck, conf, t, kd, n) {
            items.extend_from_slice(&cat(&[b"\nitem\t", kd, b"\t", n, b"\tagent"]));
            let had_it = had.iter().any(|(k2, n2, f2)| k2.as_slice() == *kd && n2 == *n && f2 == b"agent");
            if !had_it || before.is_some_and(|b| b != mcp_now(n)) {
                changed.push(cat(&[kd, b":", n]));
            }
        }
    }
    // the agent's item lines written again where they were, every other line (made, tool, dir, kit add --tab's) as it was
    let tf = cat(&[t, b"/tab.tsv"]);
    let old = crate::nf::read(p(&tf)).unwrap_or_default();
    let is_ag = |l: &[u8]| l.starts_with(b"item\t") && l.ends_with(b"\tagent");
    let at = lines(&old).position(is_ag).unwrap_or_else(|| lines(&old).position(|l| l.starts_with(b"made\t")).map_or(0, |i| i + 1));
    let mut out: Vec<&[u8]> = lines(&old).filter(|l| !is_ag(l)).collect();
    let new: Vec<&[u8]> = lines(&items).filter(|l| !l.is_empty()).collect();
    out.splice(at.min(out.len())..at.min(out.len()), new);
    let out = cat(&[&out.join(&b'\n'), b"\n"]);
    if out != old && crate::nf::write(p(&tf), &out).is_err() {
        return None;
    }
    Some(changed)
}
/// an agent file without the front matter lines only Herdr and kit show (#589: 46 titles added restarted home's tabs)
fn work_part(x: &[u8]) -> Vec<&[u8]> {
    let mut fm = 0;
    lines(x)
        .filter(|l| {
            if *l == b"---" {
                fm += 1;
            }
            !(fm == 1 && [&b"title:"[..], b"bot:", b"icon:", b"machine:", b"wake:"].iter().any(|k| l.starts_with(k)))
        })
        .collect()
}
/// (#485) kit sync, kit tab bind: every tab of this machine bound to an agent follows it (tab_follow), not only on its next
/// kit open (a tab bound later had none of the role's rules; a rule added to the role reached no tab open). Its tool still
/// running, a change it reads only when started (agent.md, a rule, MCP, plugin: not a skill) queues it in relaunch.tsv for
/// the Kit panel to start again once it waits (office relaunch=ask: asked first). An agent no source has: the tab as it is.
/// Each tab changed: (tab, what, 、-joined)
pub(crate) fn follow_roles(conf: &Path) -> Vec<(B, B)> {
    let mut out = Vec::new();
    let Ok(rd) = crate::nf::read_dir(conf.join("tabs")) else { return out };
    let mut ck = Ck::from_env();
    let mut rows = B::new();
    let mut names: Vec<B> = Vec::new();
    for e in rd.flatten() {
        if !e.file_type().is_ok_and(|x| x.is_dir()) {
            continue; // (a link: kit leaves it)
        }
        let id = e.file_name().into_encoded_bytes();
        let t = pb(&e.path());
        let d = crate::nf::read(e.path().join("tab.tsv")).unwrap_or_default();
        let get = |k: &[u8]| lines(&d).find_map(|l| l.strip_prefix(&cat(&[k, b"\t"])[..]).map(<[u8]>::to_vec)).unwrap_or_default();
        let agent = get(b"agent");
        if agent.is_empty() || !crate::sh::valid_name(&agent) {
            continue;
        }
        let Some(Some(ag)) = agent_of(&mut ck, &agent) else { continue };
        if !ag.ok {
            continue;
        }
        let Some(ch) = tab_follow(&mut ck, conf, &t, &ag) else { continue };
        if ch.is_empty() {
            continue;
        }
        let (tool, pid) = (get(b"tool"), get(b"pid"));
        if !tool.is_empty() && !pid.is_empty() && crate::pending::alive(&pid) && ch.iter().any(|c| !c.starts_with(b"skill:") && !c.starts_with("agent（".as_bytes())) {
            rows.extend_from_slice(&cat(&[&id, b"\t", &tool, b"\t", "agent ".as_bytes(), &agent, " 的規則".as_bytes(), b"\t", &pid, b"\n"]));
            names.push(id.clone());
        }
        out.push((id, ch.join("、".as_bytes())));
    }
    if !rows.is_empty() {
        let sh = crate::sh::Sh::new(conf.to_path_buf());
        if sh.office_get("relaunch") == b"ask" {
            crate::sync_hooks::pending_ask(b"relaunch", &cat(&["要你同意：重開 ".as_bytes(), &names.join("、".as_bytes()), "，才讀得到它的 agent 改了的規則".as_bytes()]));
        } else {
            crate::addrm::relaunch_put(&conf.join("relaunch.tsv"), &rows);
            crate::relaunch::patrol(&sh); // (#633) the idle ones now, not at the next patrol
        }
    }
    out
}
/// tab_items TABDIR : KIND, NAME, FROM of its item lines
pub(crate) fn tab_items(t: &[u8]) -> Vec<(B, B, B)> {
    let d = crate::nf::read(p(&cat(&[t, b"/tab.tsv"]))).unwrap_or_default();
    let mut o = Vec::new();
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == b"item" {
            let g = |i: usize| f.get(i).map(|x| x.to_vec()).unwrap_or_default();
            o.push((g(1), g(2), g(3)));
        }
    }
    o
}
/// for f in TAB/mcp/NAME.*: the files
fn mcp_files(t: &[u8], n: &[u8]) -> Vec<B> {
    let pre = cat(&[n, b"."]);
    let d = cat(&[t, b"/mcp"]);
    let mut v: Vec<B> = crate::nf::read_dir(p(&d))
        .map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| x.starts_with(&pre)).collect())
        .unwrap_or_default();
    v.sort();
    v.into_iter().map(|x| cat(&[&d, b"/", &x])).filter(|f| is_file(f)).collect()
}

#[cfg(test)]
mod t {
    use super::*;
    /// a transcript's two api-request-shape lines (one with Chrome and easel, as Claude Code 2.1.351 sent them for #570's hello)
    const TR: &[u8] = br#"{"type":"user","message":{"content":"name"}}
{"type":"api-request-shape","shape":{"system":[],"tools":[{"name":"EndConversation","input_schema":{"properties":{"name":{"type":"string"}}}},{"name":"Read"},{"name":"DeferredToolPlaceholder"},{"name":"advisor"}]}}
{"type":"api-request-shape","timestamp":"2026-12-18T14:53:09.014Z","shape":{"tools":[{"name":"Read"},{"name":"mcp__kit-task__reply"},{"name":"mcp__claude-in-chrome__navigate"},{"name":"mcp__easel__chart"},{"name":"WebFetch"}]}}
"#;
    fn b(v: &[&str]) -> Vec<B> {
        v.iter().map(|x| x.as_bytes().to_vec()).collect()
    }
    #[test]
    fn a_gpt_cell_compacts_where_claude_does() {
        let f = |c: &str| super::compact_as_claude(c.as_bytes());
        assert_eq!(f("# kit\nmodel_post_turn_compact_threshold_percent = 37\n[tui]\n"), Some(45));
        assert_eq!(f("model_post_turn_compact_threshold_percent=99\n"), Some(90));
        assert_eq!(f("model = \"x\"\n[a]\nmodel_post_turn_compact_threshold_percent = 37\n"), None);
    }
    #[test]
    fn the_same_to_the_letter() {
        let d = crate::os::mktemp_d("kit-same").unwrap();
        let mk = |x: &str| {
            crate::nf::create_dir_all(d.join(x).join("s/t")).unwrap();
            crate::nf::write(d.join(x).join("s/t/f"), "one").unwrap();
            d.join(x)
        };
        let (a, b) = (mk("a"), mk("b"));
        assert!(same_tree(&a, &b));
        crate::nf::write(b.join("s/t/f"), "two").unwrap();
        assert!(!same_tree(&a, &b), "a file's words");
        crate::nf::remove_file(b.join("s/t/f")).unwrap();
        assert!(!same_tree(&a, &b) && !same_tree(&b, &a), "an empty folder in its place");
        assert!(!same_tree(&d.join("no"), &d.join("no")), "neither there");
        #[cfg(unix)]
        {
            let b = mk("b");
            let shut = |m| crate::nf::set_permissions(b.join("s/t/f"), std::os::unix::fs::PermissionsExt::from_mode(m)).unwrap();
            shut(0o000);
            // (root reads it all the same)
            assert!(crate::nf::read(b.join("s/t/f")).is_ok() || !same_tree(&b, &b), "one that cannot be read");
            shut(0o600);
            crate::nf::remove_file(b.join("s/t/f")).unwrap();
            std::os::unix::fs::symlink(a.join("s/t/f"), b.join("s/t/f")).unwrap();
            assert!(!same_tree(&a, &b), "a link to it");
        }
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn once_refused() {
        let t = |had: &str, only: &str| unseen(had.as_bytes(), only.as_bytes(), [&b"a"[..], b"b"].into_iter()).iter().map(|x| String::from_utf8(x.clone()).unwrap()).collect::<Vec<_>>();
        let had = "mcp__a__send\nmcp__b__list\nmcp__c__x\n";
        assert_eq!(t(had, "mcp__a__show, mcp__b__list"), ["mcp__a__send"]);
        assert_eq!(t(had, "Read, mcp__a__show"), ["mcp__a__send"]); // (b, none of it listed: all its tools as before)
        assert_eq!(t(had, "mcp__a__*"), Vec::<String>::new());
        assert_eq!(t(had, ""), Vec::<String>::new()); // (a role with no tools.only: refused nothing)
    }
    #[test]
    fn beyond() {
        // tools.only Read and the kit-task MCP: Chrome, easel and WebFetch are more
        assert_eq!(tools_beyond(TR, &b(&["Read"]), &b(&["kit-task"]), 0.0), b(&["WebFetch", "mcp__claude-in-chrome__navigate", "mcp__easel__chart"]));
        // all of them allowed (Name(...), prefix*, an MCP server): nothing
        assert!(tools_beyond(TR, &b(&["Read(*)", "WebFetch,mcp__kit-task__*", "mcp__claude-in-chrome__*"]), &b(&["easel"]), 0.0).is_empty());
        // a bare * is no prefix: not everything
        assert_eq!(tools_beyond(TR, &b(&["Read", "*"]), &b(&["kit-task", "easel"]), 0.0), b(&["WebFetch", "mcp__claude-in-chrome__navigate"]));
        // no api-request-shape line: nothing to say
        assert!(tools_beyond(b"{\"type\":\"user\"}\n", &b(&["Read"]), &[], 0.0).is_empty());
        // (#641) started after the second shape (relaunched on the same conversation): only the first, undated, is read
        assert!(tools_beyond(TR, &b(&["Read"]), &b(&["kit-task"]), 1_797_634_000.0).is_empty());
    }
}
