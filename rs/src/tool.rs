//! kit install-tool <name> [--min VERSION] in Rust (#291): unix/kit's cmd_install_tool, with tool_file, tool_have (prog_path,
//! clt_stub, tool_version), tool_picks, pkg_ok and tool_argv. A recipe (kit's own tools/<name>.yaml next to unix/kit, else a
//! source's) names the program (bin) and, per system, "manager package" pairs; kit runs its own command for each pair this
//! machine can use (brew, apt as root, winget, scoop, pip), in order, until one works. The same words, the same commands run
//! (with the terminal's stdin), the same exit codes. unix/kit hands it over at its top. Exit 0; 1: stopped (said); 130: a
//! signal (after the command it waited for, as bash's trap); 3 (nothing said or run): bash's. deps.rs (kit install-deps)
//! uses the helpers here (command -v, prog_path, running a command, the signals).
use crate::card::B;
use crate::check::Ck;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

const C: &str = "tool-odd";
const USAGE: &str = "用法：kit install-tool <程式名> [--min 版本]";

pub(crate) fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
pub(crate) fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
pub(crate) fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// say: stdout, unless QUIET
pub(crate) fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
/// warn, and die's words: "kit: M" on stderr
pub(crate) fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
pub(crate) fn is_file(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_file())
}

extern "C" {
    fn signal(sig: i32, h: usize) -> usize;
    fn kill(pid: i32, sig: i32) -> i32;
    fn access(path: *const std::os::raw::c_char, mode: i32) -> i32;
}
static INT: AtomicBool = AtomicBool::new(false);
extern "C" fn on_sig(_: i32) {
    INT.store(true, Ordering::SeqCst);
}
/// trap 'exit 130' INT TERM HUP: noted, acted on after the command kit waits for (bash runs its trap then); one ignored when
/// kit started stays ignored, as in bash
pub(crate) fn traps() {
    for s in [2, 15, 1] {
        unsafe {
            if signal(s, on_sig as *const () as usize) == 1 {
                signal(s, 1);
            }
        }
    }
}
/// a signal came (exit 130 once what it waited for is done)
pub(crate) fn stopped() -> bool {
    INT.load(Ordering::SeqCst)
}
/// [ -x FILE ] (access X_OK, as test does: a folder too)
pub(crate) fn is_x(p: &[u8]) -> bool {
    let c = std::ffi::CString::new(p.to_vec()).unwrap_or_default();
    unsafe { access(c.as_ptr(), 1) == 0 }
}

/// a command as bash runs it: what unix/kit gave kit-rs alone (KIT_RS_SH, KIT_RS_LIB) not passed on
pub(crate) fn cmd(prog: &[u8]) -> Command {
    let mut c = Command::new(bp(prog));
    c.env_remove("KIT_RS_SH").env_remove("KIT_RS_LIB");
    c
}
/// "$@" (in DIR: ( cd DIR && "$@" )): its words straight out, the terminal's stdin; true: it ended 0
pub(crate) fn run(argv: &[B], dir: Option<&[u8]>) -> bool {
    let mut c = cmd(&argv[0]);
    c.args(argv[1..].iter().map(|a| bp(a)));
    if let Some(d) = dir {
        c.current_dir(bp(d));
    }
    c.status().is_ok_and(|s| s.success())
}

/// bash's builtins and keywords (command -v says the name, not a path)
const BUILTINS: &[&str] = &[
    "alias", "bg", "bind", "break", "builtin", "caller", "case", "cd", "command", "compgen", "complete", "compopt", "continue", "coproc", "declare",
    "dirs", "disown", "do", "done", "echo", "elif", "else", "enable", "esac", "eval", "exec", "exit", "export", "false", "fc", "fg", "fi", "for",
    "function", "getopts", "hash", "help", "history", "if", "in", "jobs", "kill", "let", "local", "logout", "mapfile", "popd", "printf", "pushd",
    "pwd", "read", "readarray", "readonly", "return", "select", "set", "shift", "shopt", "source", "suspend", "test", "then", "time", "times",
    "trap", "true", "type", "typeset", "ulimit", "umask", "unalias", "unset", "until", "wait", "while",
];
/// NAME is one bash's command -v answers with the name itself: a builtin, a keyword, a function of unix/kit (KIT_RS_SH)
pub(crate) fn sh_word(n: &[u8]) -> bool {
    if BUILTINS.iter().any(|b| b.as_bytes() == n) {
        return true;
    }
    let me = std::fs::read(bp(&env("KIT_RS_SH"))).unwrap_or_default();
    me.split(|&c| c == b'\n').any(|l| {
        let l = &l[l.iter().position(|&c| c != b' ' && c != b'\t').unwrap_or(l.len())..];
        l.strip_prefix(n).is_some_and(|r| r.starts_with(b"()") || r.starts_with(b" ()"))
    })
}
/// command -v NAME (a program): bash's PATH search, the first executable there (not a folder), else the first file there
pub(crate) fn cmd_v(n: &[u8]) -> Option<B> {
    let path = env("PATH");
    let mut file = None;
    for d in path.split(|&c| c == b':') {
        let d: &[u8] = if d.is_empty() { b"." } else { d };
        let f = if d.ends_with(b"/") { cat(&[d, n]) } else { cat(&[d, b"/", n]) };
        let Ok(m) = std::fs::metadata(bp(&f)) else { continue };
        if m.is_dir() {
            continue;
        }
        if is_x(&f) {
            return Some(f);
        }
        file.get_or_insert(f);
    }
    file
}
/// tool_os: KIT_OS, else uname -s's (mac, windows, linux)
pub(crate) fn tool_os() -> B {
    static OS: std::sync::OnceLock<B> = std::sync::OnceLock::new();
    OS.get_or_init(|| {
        let k = env("KIT_OS");
        if !k.is_empty() {
            return k;
        }
        let u = Command::new("uname").arg("-s").stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
        let u = chomp(u);
        if u == b"Darwin" {
            b"mac".to_vec()
        } else if u.starts_with(b"MINGW") || u.starts_with(b"MSYS") || u.starts_with(b"CYGWIN") {
            b"windows".to_vec()
        } else {
            b"linux".to_vec()
        }
    })
    .clone()
}
/// clt_stub PATH : a Mac without the Command Line Tools, where /usr/bin/git and python3 only open an install window (KIT_CLT:
/// yes or no as bash keeps it, else xcode-select -p asked once)
fn clt_stub(p: &[u8]) -> bool {
    static CLT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if tool_os() != b"mac" || !(p == b"/usr/bin/git" || p == b"/usr/bin/python3") {
        return false;
    }
    *CLT.get_or_init(|| {
        let k = env("KIT_CLT");
        if !k.is_empty() {
            return k == b"no";
        }
        !cmd(b"xcode-select").arg("-p").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    })
}
/// prog_path NAME : the program NAME on PATH (a path from /), not the Mac's install stub
pub(crate) fn prog_path(n: &[u8]) -> Option<B> {
    let p = cmd_v(n)?;
    (p.first() == Some(&b'/') && !clt_stub(&p)).then_some(p)
}
fn ok_name(n: &[u8]) -> bool {
    !n.is_empty() && n[0] != b'-' && n.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
/// bin_ok : a program name, never a path
fn bin_ok(b: &[u8]) -> bool {
    !b.is_empty() && b[0].is_ascii_alphanumeric() && b.iter().all(|&c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
}
/// pkg_ok MANAGER PACKAGE : a plain package name for that manager (brew: @ too; scoop: main/, extras/, versions/ before it)
fn pkg_ok(m: &[u8], p: &[u8]) -> bool {
    let mut p = p;
    if m == b"scoop" {
        for b in [&b"main/"[..], b"extras/", b"versions/"] {
            if let Some(r) = p.strip_prefix(b) {
                p = r;
                break;
            }
        }
    }
    if p.is_empty() || !p[0].is_ascii_alphanumeric() || (m == b"apt" && (p.ends_with(b"-") || p.ends_with(b"+"))) {
        return false; // (apt-get install -y foo- removes foo, as root)
    }
    let extra: &[u8] = if m == b"brew" { b"@._+-" } else { b"._+-" };
    p.iter().all(|&c| c.is_ascii_alphanumeric() || extra.contains(&c))
}
/// KIT_PROBE_WAIT (5): a number sleep takes as bash's does; None: one bash's sleep reads its own way
fn probe_wait() -> Option<f64> {
    let w = env("KIT_PROBE_WAIT");
    if w.is_empty() {
        return Some(5.0);
    }
    let (a, b) = match w.iter().position(|&c| c == b'.') {
        Some(i) => (&w[..i], &w[i + 1..]),
        None => (&w[..], &b""[..]),
    };
    let ok = (!a.is_empty() || !b.is_empty()) && a.iter().chain(b).all(u8::is_ascii_digit);
    if ok {
        std::str::from_utf8(&w).ok()?.parse::<f64>().ok()
    } else {
        None
    }
}
/// tool_version PROGRAM : what PROGRAM --version says (both streams, stdin /dev/null), at most 4 KB; given up after
/// KIT_PROBE_WAIT seconds: it and what it started (its own process group) stopped, what it said by then kept
pub(crate) fn tool_version(p: &[u8]) -> B {
    use std::os::unix::process::CommandExt;
    let wait = probe_wait().unwrap_or(5.0);
    let mut c = cmd(b"sh");
    c.arg("-c").arg("exec \"$0\" --version 2>&1").arg(bp(p)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
    let Ok(mut ch) = c.spawn() else { return B::new() };
    let pid = ch.id() as i32;
    let mut out = ch.stdout.take();
    let got = std::sync::Arc::new(std::sync::Mutex::new(B::new()));
    let g2 = got.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = [0u8; 4096];
        if let Some(o) = out.as_mut() {
            loop {
                let n = match o.read(&mut b) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                let mut v = g2.lock().unwrap();
                v.extend_from_slice(&b[..n]);
                if v.len() >= 4096 {
                    break; // (head -c 4096 stops reading: the pipe closed)
                }
            }
        }
        drop(out);
        let _ = tx.send(());
    });
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(wait.max(0.0));
    while !matches!(ch.try_wait(), Ok(Some(_))) && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    unsafe {
        kill(-pid, 15);
    }
    let _ = ch.wait();
    // shortcut: a program that left the group and keeps the pipe open: what it said in 2 more seconds (bash's head waits on)
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
    let mut v = got.lock().unwrap().clone();
    v.truncate(4096);
    v
}
/// grep -oE '[0-9]+(\.[0-9]+)+' | head -n 1 (none for an output with a NUL: GNU grep's binary data)
pub(crate) fn first_ver(o: &[u8]) -> B {
    if o.contains(&0) {
        return B::new();
    }
    for l in o.split(|&c| c == b'\n') {
        let mut i = 0;
        while i < l.len() {
            if !l[i].is_ascii_digit() {
                i += 1;
                continue;
            }
            let st = i;
            while i < l.len() && l[i].is_ascii_digit() {
                i += 1;
            }
            let mut j = i;
            while j + 1 < l.len() && l[j] == b'.' && l[j + 1].is_ascii_digit() {
                j += 1;
                while j < l.len() && l[j].is_ascii_digit() {
                    j += 1;
                }
            }
            if j > i {
                return l[st..j].to_vec();
            }
        }
    }
    B::new()
}
/// $(id -u 2>/dev/null)
fn uid() -> B {
    chomp(cmd(b"id").arg("-u").stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default())
}
/// tool_argv install|upgrade|machine MANAGER PACKAGE : kit's own command
fn tool_argv(mode: &str, m: &[u8], p: &[u8]) -> Vec<B> {
    let w = |a: &[&[u8]]| a.iter().map(|x| x.to_vec()).collect::<Vec<B>>();
    let acc: &[u8] = b"--accept-source-agreements";
    let acp: &[u8] = b"--accept-package-agreements";
    match (mode, m) {
        ("install", b"brew") => w(&[b"brew", b"install", p]),
        ("upgrade", b"brew") => w(&[b"brew", b"upgrade", p]),
        (_, b"apt") => w(&[b"apt-get", b"install", b"-y", p]),
        ("install", b"pip") => w(&[b"python3", b"-m", b"pip", b"install", b"--user", b"--only-binary=:all:", p]),
        ("upgrade", b"pip") => w(&[b"python3", b"-m", b"pip", b"install", b"--user", b"--only-binary=:all:", b"--upgrade", p]),
        ("install", b"winget") => w(&[b"winget", b"install", b"--id", p, b"-e", b"--scope", b"user", acc, acp]),
        ("machine", b"winget") => w(&[b"winget", b"install", b"--id", p, b"-e", acc, acp]),
        ("upgrade", b"winget") => w(&[b"winget", b"upgrade", b"--id", p, b"-e", acc, acp]),
        ("install", b"scoop") => w(&[b"scoop", b"install", p]),
        ("upgrade", b"scoop") => w(&[b"scoop", b"update", p]),
        _ => Vec::new(),
    }
}

/// a recipe as bash reads it: its file, title, programs, the install.<os> lines
struct Recipe {
    f: B,
    title: B,
    bins: Vec<B>,
    lines: Vec<B>,
}
/// tool_file NAME : kit's own first (next to unix/kit), else a source's tools/NAME.yaml; Err: bash's (an error in a yaml)
fn tool_file(ck: &mut Ck, lib: &[u8], n: &[u8]) -> Result<Option<B>, ()> {
    if !ok_name(n) {
        return Ok(None);
    }
    for d in [cat(&[lib, b"/tools"]), cat(&[lib, b"/../tools"])] {
        let f = cat(&[&d, b"/", n, b".yaml"]);
        if is_file(&f) {
            return Ok(Some(f));
        }
    }
    if ck.machine.is_file() {
        for d in ck.src_dirs().map_err(|_| ())? {
            let f = cat(&[&d, b"/tools/", n, b".yaml"]);
            if !d.is_empty() && is_file(&f) {
                return Ok(Some(f));
            }
        }
    }
    if ck.err.is_empty() {
        Ok(None)
    } else {
        Err(())
    }
}
/// the words of $(yget ...) split as bash's for splits them (blanks, new lines)
fn words(v: &[B]) -> Vec<B> {
    v.join(&b'\n').split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect()
}
impl Recipe {
    /// None: bash's (a recipe it cannot read, a yaml error said each time it is read, a program name bash's for would glob or command -v answers
    /// with a name, a line past ASCII its glob patterns may read their own way)
    fn read(ck: &mut Ck, f: B, n: &[u8], os: &[u8]) -> Option<Recipe> {
        std::fs::read(bp(&f)).ok()?; // (one it cannot read: awk's own words)
        let title = ck.yget(&f, b"title").into_iter().next().filter(|t| !t.is_empty()).unwrap_or_else(|| n.to_vec());
        // bins=$(yget "$f" bin); [ -n "$bins" ] || bins=$1; for b in $bins
        let raw = chomp(ck.yget(&f, b"bin").join(&b'\n'));
        let bins = if raw.is_empty() { vec![n.to_vec()] } else { words(&[raw]) };
        let lines = ck.yget(&f, &cat(&[b"install.", os]));
        let odd = bins.iter().any(|b| b.iter().any(|c| b"*?[".contains(c)) || (bin_ok(b) && sh_word(b))) || lines.iter().any(|l| !l.is_ascii());
        (ck.err.is_empty() && !odd).then_some(Recipe { f, title, bins, lines })
    }
    /// tool_have : the version this machine has (empty: not there)
    fn have(&self) -> B {
        for b in &self.bins {
            if !bin_ok(b) {
                continue;
            }
            let Some(p) = prog_path(b) else { continue };
            let v = first_ver(&tool_version(&p));
            if !v.is_empty() {
                return v;
            }
        }
        B::new()
    }
    /// tool_picks : the "manager package" pairs this machine can use, in order
    fn picks(&self) -> Vec<(B, B)> {
        let mut o = Vec::new();
        for l in &self.lines {
            let w: Vec<&[u8]> = l.split(|c| *c == b' ' || *c == b'\t').filter(|w| !w.is_empty()).collect();
            if w.is_empty() || w.len() > 2 {
                continue;
            }
            let (m, p) = (w[0], w.get(1).copied().unwrap_or(b""));
            if !pkg_ok(m, p) {
                continue;
            }
            let ok = match m {
                b"brew" | b"scoop" | b"winget" => cmd_v(m).is_some(),
                b"apt" => uid() == b"0" && cmd_v(b"apt-get").is_some(),
                b"pip" => prog_path(b"python3").is_some(),
                _ => false,
            };
            if ok {
                o.push((m.to_vec(), p.to_vec()));
            }
        }
        o
    }
}

/// kit-rs install-tool ARGS
pub fn main(a: &[B]) -> i32 {
    traps();
    let die = |m: &[u8]| {
        warn(m);
        1
    };
    let (mut n, mut min, mut i) = (B::new(), B::new(), 0);
    while i < a.len() {
        let x = &a[i];
        if x == b"--min" {
            if i + 1 >= a.len() {
                return die("--min 後面要接版本".as_bytes());
            }
            min = a[i + 1].clone();
            i += 2;
            if min.is_empty() || !min.iter().all(|c| c.is_ascii_digit() || *c == b'.') {
                return die("--min 後面要接版本（像 18 或 3.10）".as_bytes());
            }
        } else if x.first() == Some(&b'-') {
            return die(USAGE.as_bytes());
        } else {
            if !n.is_empty() {
                return die(USAGE.as_bytes());
            }
            n = x.clone();
            i += 1;
        }
    }
    if n.is_empty() {
        return die(cat(&[USAGE.as_bytes(), "（打 kit tools 看有哪些）".as_bytes()]).as_slice());
    }
    // what bash reads its own way: its sleep's time, an awk -v with a backslash, no unix/kit beside kit-rs
    let lib = crate::status::kit_lib().into_os_string().into_encoded_bytes();
    let os = tool_os();
    if probe_wait().is_none() || os.contains(&b'\\') || lib.is_empty() {
        return crate::task_w::fallback(C);
    }
    let mut ck = Ck::from_env();
    let f = match tool_file(&mut ck, &lib, &n) {
        Ok(Some(f)) => f,
        Ok(None) => return die(&cat(&["kit 不知道怎麼裝 ".as_bytes(), &n, "（打 kit tools 看有哪些；要加就在來源倉放 tools/".as_bytes(), &n, ".yaml）".as_bytes()])),
        Err(()) => return crate::task_w::fallback(C),
    };
    let Some(r) = Recipe::read(&mut ck, f, &n, &os) else { return crate::task_w::fallback(C) };
    let t = r.title.clone();
    let mut h = r.have();
    if stopped() {
        return 130;
    }
    let mut mode = "install";
    if !h.is_empty() {
        if min.is_empty() || crate::sync_cmcp::ver_ge(&h, &min) {
            say(&cat(&["kit：這台已經有 ".as_bytes(), &t, b" ", &h]));
            return 0;
        }
        mode = "upgrade";
    }
    let picks = r.picks();
    if picks.is_empty() {
        let m = if min.is_empty() { B::new() } else { cat(&[b" ", &min, " 以上".as_bytes()]) };
        return die(&cat(&["這台沒有可以用的安裝方式：請自己裝 ".as_bytes(), &t, &m, "（".as_bytes(), &os, " 的裝法寫在 ".as_bytes(), &r.f, "）".as_bytes()]));
    }
    // each way in the recipe in turn, until one works (the installer reads the terminal)
    let (mut ok, mut last) = (false, B::new());
    for (m, p) in &picks {
        let argv = tool_argv(mode, m, p);
        say(&cat(&["kit：執行 ".as_bytes(), &argv.join(&b' ')]));
        if !env("KIT_DRY_RUN").is_empty() {
            return 0;
        }
        let done = run(&argv, None);
        if stopped() {
            return 130;
        }
        if done {
            ok = true;
            break;
        }
        if m == b"winget" && mode == "install" {
            let argv = tool_argv("machine", m, p);
            say(&cat(&["kit：winget 沒有只裝給這個帳號的版本，改成一般安裝：".as_bytes(), &argv.join(&b' ')]));
            let done = run(&argv, None);
            if stopped() {
                return 130;
            }
            if done {
                ok = true;
                break;
            }
        }
        last = m.clone();
        warn(&cat(&["用 ".as_bytes(), m, " 裝失敗（上面是它說的原因）".as_bytes()]));
    }
    if !ok {
        return die(&cat(&["安裝失敗：".as_bytes(), &t, " 的每一種裝法都沒有成功（最後是 ".as_bytes(), &last, "）".as_bytes()]));
    }
    h = r.have();
    if stopped() {
        return 130;
    }
    if h.is_empty() {
        return die(&cat(&["裝完了，但還是找不到 ".as_bytes(), &t, "：開一個新的終端機再試，或檢查 PATH".as_bytes()]));
    }
    if !min.is_empty() && !crate::sync_cmcp::ver_ge(&h, &min) {
        return die(&cat(&["裝完了，但 ".as_bytes(), &t, " 還是 ".as_bytes(), &h, "，不到 ".as_bytes(), &min, "：可能有別的舊版排在 PATH 前面".as_bytes()]));
    }
    say(&cat(&["kit：".as_bytes(), &t, b" ", &h, " 裝好了".as_bytes()]));
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_names() {
        assert_eq!(first_ver(b"v16.2.0\n"), b"16.2.0");
        assert_eq!(first_ver(b"abc 12 x\nPython 3.12.1 (x 4.5)"), b"3.12.1");
        assert_eq!(first_ver(b"12. 3"), b"");
        assert!(pkg_ok(b"brew", b"node@20") && !pkg_ok(b"apt", b"node@20") && pkg_ok(b"scoop", b"extras/x") && !pkg_ok(b"brew", b"a/b"));
        assert!(ok_name(b"node-x") && !ok_name(b"-x") && !ok_name(b"Node"));
        assert!(bin_ok(b"python3") && !bin_ok(b"/bin/sh") && !bin_ok(b".x"));
    }
}
