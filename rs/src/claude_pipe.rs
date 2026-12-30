//! (#1362) Claude's login through a pipe, read once and then empty, not in its environment, which any program of this account
//! reads for as long as it runs (a GPT cell in its sandbox too). Not said in Claude's own help, so a new version may drop it:
//! asked of each version once with a login that is none, and one that does not know it gets the variable as before, said on a
//! card and in kit claude-token status. While one tab here still runs the old way, office.conf's swap.sealed roles are not
//! swapped by themselves (swap.rs).
use crate::claude_token::{ENV, FD_ENV};
use crate::llm::{does, Llm};
use crate::sh::{s, Sh, B};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// what this very kit was started with, before main took both away: the login in its environment, the number of the file
static HERE: OnceLock<(bool, Option<i32>)> = OnceLock::new();
/// main's first step: seen, then gone for all kit runs
pub fn take() {
    let n = std::env::var(FD_ENV).ok();
    let _ = HERE.set((std::env::var_os(ENV).is_some_and(|v| !v.is_empty()), n.map(|n| n.trim().parse().unwrap_or(-1))));
    std::env::remove_var(ENV);
    std::env::remove_var(FD_ENV);
}

/// a login that is none, for asking
const NONE: &[u8] = b"sk-ant-oat01-kit-asks-whether-this-version-reads-a-pipe";

#[cfg(unix)]
extern "C" {
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}
#[cfg(unix)]
const F_GETFD: i32 = 1; // (macOS and Linux, as F_SETFD)
#[cfg(unix)]
const F_SETFD: i32 = 2;

fn words(sh: &Sh, key: &str) -> Vec<B> {
    sh.office_get(key).split(|c| b" ,".contains(c)).filter(|x| !x.is_empty()).map(<[u8]>::to_vec).collect()
}
/// office.conf's claude_token.pipe=: tabs, roles, or * for all, one no tab is kept for too
fn named(sh: &Sh, id: Option<&[u8]>) -> bool {
    let role = id.map(|id| sh.tab_get(id, b"agent")).filter(|r| !r.is_empty());
    words(sh, "claude_token.pipe").iter().any(|x| x == b"*" || id.is_some_and(|id| x == id) || role.as_ref() == Some(x))
}
/// T given to C through a pipe: only when the tab is named and C's program knows how; false: not, C is as it was
#[cfg(unix)]
pub(crate) fn give(c: &mut Command, sh: &Sh, id: Option<&[u8]>, t: &[u8]) -> bool {
    named(sh, id) && knows(sh, c.get_program().as_ref()) && pipe(c, t)
}
#[cfg(not(unix))]
pub(crate) fn give(_: &mut Command, _: &Sh, _: Option<&[u8]>, _: &[u8]) -> bool {
    false
}
/// T into a pipe whose reading end only C's program gets, its number in FD_ENV; false: no pipe
#[cfg(unix)]
fn pipe(c: &mut Command, t: &[u8]) -> bool {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::process::CommandExt;
    let Ok((r, mut w)) = std::io::pipe() else { return false };
    if w.write_all(t).is_err() {
        return false;
    }
    drop(w); // (its end: whoever reads gets the token, then nothing)
    c.env(FD_ENV, r.as_raw_fd().to_string());
    // (closed in every other program kit starts; R goes with C, so kit's own end closes when C is dropped)
    unsafe {
        c.pre_exec(move || match fcntl(r.as_raw_fd(), F_SETFD, 0) {
            -1 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
    true
}

/// a file of claude-token/, which a GPT cell cannot write (fence.rs): it would say who may read a login
fn kept(conf: &Path, name: &str) -> PathBuf {
    conf.join("claude-token").join(name)
}
fn keep(conf: &Path, name: &str, t: &str) {
    let f = kept(conf, name);
    let _ = crate::nf::create_dir_all(f.parent().unwrap_or(conf));
    let _ = crate::nf::write(f, t);
}
/// PROG's version reads its login from a pipe: asked once a version, kept in pipe-ok ("<the program, its size and time>\t<1|0>").
/// No answer: no, and asked again the next time
#[cfg(unix)]
fn knows(sh: &Sh, prog: &Path) -> bool {
    let find = || std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(prog)).find(|f| f.is_file());
    let Some(f) = (if prog.components().count() > 1 { Some(prog.to_path_buf()) } else { find() }).and_then(|f| std::fs::canonicalize(f).ok()) else { return false };
    let Ok(m) = f.metadata() else { return false };
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let key = format!("{} {} {at}", f.display(), m.len());
    let read = |n: &str| crate::nf::read_to_string(kept(&sh.conf, n)).unwrap_or_default();
    if let Some((_, r)) = read("pipe-ok").trim_end().rsplit_once('\t').filter(|x| x.0 == key) {
        return r == "1";
    }
    match ask(&sh.conf, &f) {
        Some(yes) => {
            keep(&sh.conf, "pipe-ok", &format!("{key}\t{}\n", yes as u8));
            if !yes {
                tell(sh, "這一版 Claude 不認得「登入走管子」");
            }
            yes
        }
        None => {
            if read("pipe-unsaid").trim_end() != key {
                keep(&sh.conf, "pipe-unsaid", &format!("{key}\n"));
                tell(sh, "問不出這一版 Claude 認不認得「登入走管子」（沒有回答，下次開格再問）");
            }
            false
        }
    }
}
/// claude-token/env-login/<pid>: the tab ("-": none) of each Claude kit opened with its login in its environment, a file each:
/// many are opened at once when the account changes
pub(crate) fn note_env(sh: &Sh, id: Option<&[u8]>) {
    keep(&sh.conf, &format!("env-login/{}", std::process::id()), &id.map_or("-".into(), s));
}
/// kit open's first step, whatever it opens: what this pid ran before (the cell's kit runs itself again when Claude ends) is over
pub(crate) fn forget(conf: &Path) {
    let _ = crate::nf::remove_file(kept(conf, &format!("env-login/{}", std::process::id())));
}
/// the tabs of those still running; the ended ones' files go
fn by_env(conf: &Path) -> Vec<B> {
    let mut v = Vec::new();
    for e in crate::nf::read_dir(kept(conf, "env-login")).into_iter().flatten().flatten() {
        if crate::pending::alive(&e.file_name().into_encoded_bytes()) {
            v.push(crate::nf::read(e.path()).unwrap_or_default());
        } else {
            let _ = crate::nf::remove_file(e.path());
        }
    }
    v
}
/// claude auth status with NONE in the pipe, in an empty home and no other variable: it says it is logged in by it
#[cfg(unix)]
fn ask(conf: &Path, f: &Path) -> Option<bool> {
    // (this account's own folder, not /tmp: nobody else can have made it first)
    let d = kept(conf, &format!("ask-{}", std::process::id()));
    let _ = crate::nf::remove_dir_all(&d);
    crate::nf::create_dir_all(&d).ok()?;
    let mut c = Command::new(f);
    c.args(["auth", "status"]).env_clear().env("HOME", &d).env("CLAUDE_CONFIG_DIR", &d).env("TMPDIR", &d).env("PATH", std::env::var_os("PATH").unwrap_or_default());
    c.current_dir(&d).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let r = pipe(&mut c, NONE).then(|| c.spawn().ok()).flatten().and_then(|mut ch| {
        let end = Instant::now() + Duration::from_secs(20);
        while ch.try_wait().ok()?.is_none() {
            if Instant::now() > end {
                let _ = ch.kill();
                let _ = ch.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let o = ch.wait_with_output().ok()?;
        o.status.code()?; // (killed: no answer)
        let o: String = s(&o.stdout).split_whitespace().collect();
        Some(o.contains("\"loggedIn\":true") && o.contains("\"oauth_token\""))
    });
    let _ = crate::nf::remove_dir_all(&d);
    r
}
/// said once a version, on office.conf's claude_token.card
#[cfg(unix)]
fn tell(sh: &Sh, what: &str) {
    let n = sh.office_get("claude_token.card");
    if !crate::sh::digits(&n) {
        return;
    }
    let mut c = crate::hooks::kit_self();
    c.args(["task", "say", &s(&n), &format!("kit：{what}，這台新開的 Claude 格先退回放在環境變數；哪幾格是舊做法看 kit claude-token status。還有舊做法的格時，office.conf 的 swap.sealed 列的角色不自動換 GPT")]);
    let _ = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// the tabs here whose Claude, running now, has a login of kit's in its environment: as noted when it was opened (a GPT cell
/// cannot write that), and the ones an earlier kit opened, as their tab says. "-": one in no tab
pub(crate) fn in_env(sh: &Sh) -> Vec<B> {
    let mut v: Vec<B> = crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|i| crate::agents::tab_bad(i).is_none()).collect();
    v.retain(|id| {
        does(&sh.tab_get(id, b"tool"), Llm::account_by_kit) && !sh.tab_get(id, b"oauth").is_empty() && sh.tab_get(id, b"oauth_pipe") != b"1" && Some(sh.tab_get(id, b"pid")).is_some_and(|p| !p.is_empty() && crate::pending::alive(&p))
    });
    v.extend(by_env(&sh.conf));
    v.sort();
    v.dedup();
    v
}
/// a role of office.conf's swap.sealed is not GPT's by itself while a login can still be read here
pub(crate) fn sealed(sh: &Sh, role: &[u8]) -> Result<(), String> {
    if !words(sh, "swap.sealed").iter().any(|x| x == role) {
        return Ok(());
    }
    // (a Claude in no tab gets a pipe only so)
    if !words(sh, "claude_token.pipe").iter().any(|x| x == b"*") {
        return Err(format!("office.conf 的 claude_token.pipe 不是 *，還有 Claude 的登入會放在環境變數，{} 先不換 GPT", s(role)));
    }
    match in_env(sh) {
        v if v.is_empty() => Ok(()),
        v => Err(format!("這台還有 {} 格 Claude 的登入放在環境變數（{}），{} 先不換 GPT", v.len(), s(&v.join("、".as_bytes())), s(role))),
    }
}

/// kit claude-token here [--files]: whether a login is in reach of what runs in this cell (a command, a hook, a server): never the login
pub(crate) fn here(conf: &Path, files: bool, say: &dyn Fn(&str)) -> i32 {
    let (env, fd) = HERE.get().copied().unwrap_or_default();
    say(&format!("登入在這個程式的環境裡：{}", if env { "有" } else { "沒有" }));
    #[cfg(unix)]
    let open = |n: i32| n > 2 && unsafe { fcntl(n, F_GETFD) } != -1;
    #[cfg(not(unix))]
    let open = |_: i32| false;
    say(&format!("登入的檔案代號：{}", match fd {
        None => "沒有給",
        Some(n) if open(n) => "給了，開著",
        Some(_) => "給了，沒開著",
    }));
    let mut bad = env || fd.is_some_and(open);
    if files {
        let (found, seen) = written(conf);
        say(&format!("登入寫在別的檔裡（Claude 的資料夾、暫存夾，一天內改過的 {seen} 個檔）：{}", if found.is_empty() { "沒有".to_string() } else { found.join("、") }));
        bad |= !found.is_empty();
    }
    bad as i32
}
/// the files outside secret/ that hold a slot's token, of those changed in the last day in Claude's folders and the temporary
/// ones: their paths, and how many were read
fn written(conf: &Path) -> (Vec<String>, usize) {
    let t = crate::claude_token::all(conf);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut todo: Vec<PathBuf> = [".claude", ".claude.json", ".cache", ".local/state", "Library/Caches"].iter().map(|x| home.join(x)).collect();
    todo.extend([crate::os::tmp(), "/tmp".into(), conf.join("tabs")]);
    let old = std::time::SystemTime::now() - Duration::from_secs(86400);
    let (mut found, mut n) = (Vec::new(), 0);
    while let Some(f) = todo.pop() {
        let Ok(m) = std::fs::symlink_metadata(&f) else { continue };
        if m.is_dir() || (m.is_symlink() && f == Path::new("/tmp")) {
            // (what a build or an install made is large and none of Claude's)
            let made = |n: &std::ffi::OsStr| ["target", "node_modules", ".git", "versions"].iter().any(|x| n == *x);
            todo.extend(crate::nf::read_dir(&f).into_iter().flatten().flatten().filter(|e| !made(&e.file_name())).map(|e| e.path()));
        } else if m.is_file() && m.len() < 256 << 20 && m.modified().is_ok_and(|x| x > old) {
            let Ok(d) = crate::nf::read(&f) else { continue };
            n += 1;
            if t.iter().any(|t| d.windows(t.len()).any(|w| w[0] == t[0] && w == &t[..])) {
                found.push(f.display().to_string());
            }
        }
    }
    found.sort();
    found.dedup();
    (found, n)
}
