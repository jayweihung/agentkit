//! (#1362) /bin/ps is setuid: macOS refuses to start it inside a sandbox (a Codex kit opens runs its commands in one), and kit
//! no longer knew which cell it was in. The same columns then from the system's own calls, which a sandbox answers.
//! Only when ps could not be started: with it there, its words as ever.

use crate::sh::B;
use std::ffi::{c_char, c_int, c_void, CStr};

extern "C" {
    fn proc_listallpids(b: *mut c_void, n: c_int) -> c_int;
    fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, b: *mut c_void, n: c_int) -> c_int;
    fn sysctl(mib: *mut c_int, n: u32, old: *mut c_void, oldn: *mut usize, new: *mut c_void, newn: usize) -> c_int;
    fn devname(dev: i32, kind: u16) -> *const c_char;
    fn user_from_uid(uid: u32, nouser: c_int) -> *const c_char;
    fn ctime_r(t: *const i64, b: *mut c_char) -> *mut c_char;
    fn time(t: *mut i64) -> i64;
    fn getuid() -> u32;
    // (sandbox.h does not list these; every macOS has them in libSystem. OP null: is it in a sandbox at all)
    fn sandbox_check(pid: c_int, op: *const c_char, kind: c_int, ...) -> c_int;
    static SANDBOX_CHECK_NO_REPORT: c_int;
}
/// this process is in a sandbox, and one in which it may not write X: both, or no. X not there, or not known: no
pub(crate) fn self_may_not_write(x: &std::path::Path) -> bool {
    let (Some(up), Some(n)) = (x.parent().and_then(|u| std::fs::canonicalize(u).ok()), x.file_name()) else { return false };
    let Ok(x) = std::ffi::CString::new(crate::sh::pb(&up.join(n))) else { return false };
    let me = std::process::id() as c_int;
    // SAFETY: plain questions about a pid; the string outlives the calls
    unsafe { sandbox_check(me, std::ptr::null(), 0) == 1 && sandbox_check(me, c"file-write-data".as_ptr(), 1 | SANDBOX_CHECK_NO_REPORT, x.as_ptr()) == 1 }
}
/// (#1504) this account's processes in a sandbox that may write in OPEN and not in SHUT, both there: pid and name. A process
/// cannot leave its sandbox, nor say it is in another: nohup, setsid, another name change nothing here. Err: one is not there to ask
/// about
pub(crate) fn boxed(open: &std::path::Path, shut: &std::path::Path) -> Result<Vec<(i32, String)>, String> {
    let c = |x: &std::path::Path| std::fs::canonicalize(x).ok().and_then(|r| std::ffi::CString::new(crate::sh::pb(&r)).ok()).ok_or_else(|| format!("讀不到 {}，不知道 GPT 有沒有留下程式", x.display()));
    let (open, shut) = (c(open)?, c(shut)?);
    let op = c"file-write-data";
    // SAFETY: plain questions about a pid; the strings outlive the calls. 1: SANDBOX_FILTER_PATH, one path follows
    let may = |pid: i32, x: &std::ffi::CStr| unsafe { sandbox_check(pid, op.as_ptr(), 1 | SANDBOX_CHECK_NO_REPORT, x.as_ptr()) } == 0;
    let me = unsafe { getuid() };
    Ok(pids().into_iter().filter(|&x| x > 1).filter_map(|x| info(x).filter(|i| i.uid == me).map(|i| (x, i)))
        // SAFETY: as above, no path follows
        .filter(|&(x, _)| unsafe { sandbox_check(x, std::ptr::null(), 0) } == 1 && may(x, &open) && !may(x, &shut))
        .map(|(x, i)| (x, name_of(&i))).collect())
}

/// struct proc_bsdinfo (sys/proc_info.h)
#[repr(C)]
#[derive(Clone, Copy)]
struct Info {
    a: [u32; 3],
    pid: u32,
    ppid: u32,
    uid: u32,
    b: [u32; 6],
    comm: [u8; 16],
    name: [u8; 32],
    c: [u32; 3],
    tdev: u32,
    d: [u32; 2],
    start: u64,
    startu: u64,
}
const _: () = assert!(std::mem::size_of::<Info>() == 136);

fn info(pid: i32) -> Option<Info> {
    let mut i = std::mem::MaybeUninit::<Info>::zeroed();
    let n = std::mem::size_of::<Info>() as c_int;
    // SAFETY: flavor 3 is PROC_PIDTBSDINFO: at most n bytes into i, all of them plain numbers
    (unsafe { proc_pidinfo(pid, 3, 0, i.as_mut_ptr().cast(), n) } == n).then(|| unsafe { i.assume_init() })
}
/// this account's processes: pid, what started it, when, its name
pub(crate) fn mine() -> Vec<(i32, i32, i64, String)> {
    // SAFETY: no argument
    let me = unsafe { getuid() };
    pids().into_iter().filter(|&x| x > 1).filter_map(|x| info(x).filter(|i| i.uid == me).map(|i| (x, i.ppid as i32, i.start as i64, name_of(&i)))).collect()
}
fn name_of(i: &Info) -> String {
    let n: &[u8] = if i.name[0] == 0 { &i.comm } else { &i.name };
    String::from_utf8_lossy(n.split(|&c| c == 0).next().unwrap_or_default()).into_owned()
}
/// PID was started with WANT (NAME=value) in its environment: macOS gives all its words and all its environment
/// into this function's own memory; only whether that one is there leaves it. None: macOS does not show it (its own programs: sh, sleep), or
/// it has ended
pub(crate) fn told(pid: i32, want: &[u8]) -> Option<bool> {
    // (1, 49: CTL_KERN, KERN_PROCARGS2: how many words, the program, its words, its environment, each ended by a 0)
    let (mut mib, mut n) = ([1, 49, pid], 1usize << 20);
    let mut b = vec![0u8; n];
    // SAFETY: three numbers, and at most n bytes into b
    if unsafe { sysctl(mib.as_mut_ptr(), 3, b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } != 0 || n < 4 {
        return None;
    }
    let words = i32::from_ne_bytes(b[..4].try_into().ok()?) as usize;
    let d = &b[4..n.min(b.len())];
    let d = &d[d.iter().position(|&c| c == 0)?..];
    let d = &d[d.iter().position(|&c| c != 0)?..];
    let mut env = d.split(|&c| c == 0).skip(words).take_while(|x| !x.is_empty()).peekable();
    env.peek()?;
    Some(env.any(|x| x == want))
}
/// the folder PID is in
pub(crate) fn cwd(pid: i32) -> Option<std::path::PathBuf> {
    // struct proc_vnodepathinfo: two of a vnode_info (152 bytes) and a path (1024), the folder's first
    let mut b = [0u8; 2 * (152 + 1024)];
    // SAFETY: flavor 9 is PROC_PIDVNODEPATHINFO: at most that many bytes into b
    let n = unsafe { proc_pidinfo(pid, 9, 0, b.as_mut_ptr().cast(), b.len() as c_int) };
    let d = b[152..152 + 1024].split(|&c| c == 0).next()?;
    (n as usize == b.len() && !d.is_empty()).then(|| crate::sh::p(d).to_path_buf())
}
/// A Mac sandbox can deny kill(pid, 0) even for the caller's own live tab (#693).
pub(crate) fn tab_live(pid: &[u8], signal_ok: bool) -> bool {
    if signal_ok {
        return true;
    }
    let Ok(n) = crate::sh::s(pid).parse::<i32>() else { return false };
    // SAFETY: getuid takes no arguments. Only accept this account's exact PID.
    n > 0 && info(n).is_some_and(|i| i.pid == n as u32 && i.uid == unsafe { getuid() })
}
fn pids() -> Vec<i32> {
    // SAFETY: a null buffer asks for the count
    let n = unsafe { proc_listallpids(std::ptr::null_mut(), 0) }.max(0) as usize + 64;
    let mut v = vec![0i32; n];
    // SAFETY: the buffer is n pids long
    let got = unsafe { proc_listallpids(v.as_mut_ptr().cast(), (n * 4) as c_int) }.max(0) as usize;
    v.truncate(got.min(n));
    v.sort_unstable();
    v
}
/// the words a process was started with (KERN_PROCARGS2; its environment comes after them: never read)
fn argv(pid: i32) -> Option<Vec<B>> {
    let mut mib = [1, 49, pid];
    let mut n = 1usize << 20;
    let mut b = vec![0u8; n];
    // SAFETY: b is n bytes; sysctl writes how many it used back into n
    if unsafe { sysctl(mib.as_mut_ptr(), 3, b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } != 0 {
        return None;
    }
    b.truncate(n);
    words_of(&b)
}
fn words_of(b: &[u8]) -> Option<Vec<B>> {
    let argc = usize::try_from(i32::from_ne_bytes(b.get(..4)?.try_into().ok()?)).ok()?;
    let r = &b[4..];
    let r = &r[r.iter().position(|&c| c == 0)?..];
    let r = &r[r.iter().position(|&c| c != 0)?..];
    let v: Vec<B> = r.split(|&c| c == 0).take(argc).map(<[u8]>::to_vec).collect();
    (argc > 0 && v.len() == argc).then_some(v)
}
fn text(p: *const c_char) -> B {
    if p.is_null() {
        return B::new();
    }
    // SAFETY: the C library's own static string
    unsafe { CStr::from_ptr(p) }.to_bytes().to_vec()
}
fn etime(s: i64) -> String {
    let (d, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    match (d, h) {
        (0, 0) => format!("{m:02}:{s:02}"),
        (0, _) => format!("{h:02}:{m:02}:{s:02}"),
        _ => format!("{d:02}-{h:02}:{m:02}:{s:02}"),
    }
}
/// a process whose words cannot be read: its name in brackets, as ps shows it
fn shut(i: &Info) -> B {
    let n = i.comm.iter().position(|&c| c == 0).unwrap_or(16);
    [b"(", &i.comm[..n], b")"].concat()
}
fn col(k: &str, i: &Info) -> Option<B> {
    Some(match k {
        "pid" => i.pid.to_string().into_bytes(),
        "ppid" => i.ppid.to_string().into_bytes(),
        // SAFETY: both answer with a static string (or null)
        "user" => text(unsafe { user_from_uid(i.uid, 0) }),
        "tty" if i.tdev == u32::MAX => b"??".to_vec(),
        "tty" => text(unsafe { devname(i.tdev as i32, 0o020000) }),
        // SAFETY: a null pointer is allowed
        "etime" => etime((unsafe { time(std::ptr::null_mut()) } - i.start as i64).max(0)).into_bytes(),
        "lstart" => {
            let (t, mut b) = (i.start as i64, [0 as c_char; 32]);
            // SAFETY: ctime_r writes 26 bytes
            let mut v = text(unsafe { ctime_r(&t, b.as_mut_ptr()) });
            v.retain(|&c| c != b'\n');
            v
        }
        "comm" => argv(i.pid as i32).map_or_else(|| shut(i), |v| v[0].clone()),
        "args" | "command" => argv(i.pid as i32).map_or_else(|| shut(i), |v| v.join(&b' ')),
        _ => return None,
    })
}
/// what `ps ARGS` prints, columns apart by one space; None: an argument kit never gives it, or no such process
pub(crate) fn run(a: &[&str]) -> Option<B> {
    let (mut all, mut want, mut cols, mut heads) = (false, None::<Vec<i32>>, Vec::new(), false);
    let mut it = a.iter();
    while let Some(x) = it.next() {
        match *x {
            "-A" => all = true,
            "-ww" => {}
            "-p" => want = Some(it.next()?.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?),
            "-o" => {
                for k in it.next()?.split(',') {
                    heads |= !k.ends_with('=');
                    cols.push(k.trim_end_matches('='));
                }
            }
            _ => return None, // (-E above all: another program's environment)
        }
    }
    let list = match (all, want) {
        (true, None) => pids(),
        (false, Some(v)) => v,
        _ => return None, // (this terminal's own: kit never asks that)
    };
    let rows: Vec<Info> = list.into_iter().filter_map(info).collect();
    if rows.is_empty() {
        return None;
    }
    if cols.is_empty() {
        cols = vec!["pid", "tty", "etime", "comm"];
        heads = true;
    }
    let mut o = B::new();
    if heads {
        o.extend_from_slice(cols.join(" ").to_uppercase().as_bytes());
        o.push(b'\n');
    }
    for i in &rows {
        let v: Vec<B> = cols.iter().map(|k| col(k, i)).collect::<Option<_>>()?;
        o.extend_from_slice(&v.join(&b' '));
        o.push(b'\n');
    }
    Some(o)
}

#[cfg(test)]
mod t {
    use super::*;
    use crate::awk::words;

    #[test]
    fn tab_when_signal_probe_is_denied() {
        let me = std::process::id().to_string();
        assert!(tab_live(me.as_bytes(), false));
        assert!(!tab_live(b"999999999", false));
        assert!(!tab_live(b"-1", false));
        assert!(!tab_live(b"", false));
    }

    /// the system's own ps and this one say the same of processes that stay as they are
    #[test]
    fn as_ps_says() {
        let mut ch = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let me = std::process::id();
        for p in [ch.id(), me, crate::os::parent_id()] {
            let p = p.to_string();
            for k in ["pid", "ppid", "user", "tty", "lstart", "comm", "args", "command"] {
                let a = ["-ww", "-o", &format!("{k}="), "-p", &p];
                let o = std::process::Command::new("ps").args(a).env("LC_ALL", "C").output().unwrap();
                assert_eq!(words(&run(&a).unwrap()), words(&o.stdout), "{k} of {p}");
            }
        }
        let a = ["-A", "-o", "pid=", "-o", "ppid=", "-o", "args="];
        let all = run(&a).unwrap();
        let row = format!("{} {me} /bin/sleep 30", ch.id());
        assert!(all.split(|&c| c == b'\n').any(|l| l == row.as_bytes()));
        let _ = ch.kill();
        let _ = ch.wait();
        assert_eq!(run(&["-p", &ch.id().to_string()]), None);
        assert_eq!(run(&["-E", "-p", &me.to_string()]), None);
    }
    #[test]
    fn times_and_words() {
        assert_eq!([etime(5), etime(3725), etime(90061)], ["00:05", "01:02:05", "01-01:01:01"]);
        let b = [&2i32.to_ne_bytes()[..], b"/bin/x\0\0\0\0x\0-y\0SECRET=1\0"].concat();
        assert_eq!(words_of(&b).unwrap(), [b"x".to_vec(), b"-y".to_vec()]);
        assert_eq!(words_of(&b[..4]), None);
    }
}
